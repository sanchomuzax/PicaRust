//! Passzív FTP-feltöltő TCP-n keresztül, külső csomag nélkül (#991, #5713).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::FtpFiok;

/// A webexport helyi fájlfájának feltöltése FTP-n passzív módban, törlés nélkül.
pub(crate) struct FtpFeltolto {
    port: u16,
    idotullepes: Duration,
}

impl Default for FtpFeltolto {
    fn default() -> Self {
        Self {
            port: 21,
            idotullepes: Duration::from_secs(20),
        }
    }
}

impl FtpFeltolto {
    pub(crate) fn porttal(port: u16, idotullepes: Duration) -> Result<Self, String> {
        if port == 0 {
            return Err("Érvénytelen FTP-port.".to_owned());
        }
        Ok(Self { port, idotullepes })
    }

    /// A hibaszövegből a jelszó kimarad akkor is, ha a kiszolgáló visszaküldi.
    pub(crate) fn feltolt(
        &self,
        export_mappa: &Path,
        fiok: &FtpFiok,
        jelszo: &str,
    ) -> Result<usize, String> {
        self.feltolt_nyersen(export_mappa, fiok, jelszo)
            .map_err(|hiba| {
                if jelszo.is_empty() {
                    hiba
                } else {
                    hiba.replace(jelszo, "***")
                }
            })
    }

    fn feltolt_nyersen(
        &self,
        export_mappa: &Path,
        fiok: &FtpFiok,
        jelszo: &str,
    ) -> Result<usize, String> {
        if !export_mappa.is_dir() {
            return Err("A helyi webexport-mappa nem található.".to_owned());
        }
        if [
            fiok.domain.as_str(),
            fiok.user.as_str(),
            fiok.root.as_str(),
            jelszo,
        ]
        .iter()
        .any(|s| s.contains('\r') || s.contains('\n'))
        {
            return Err("Az FTP-fiók mezői nem tartalmazhatnak sortörést.".to_owned());
        }
        let mut fajlok = Vec::new();
        fajlok_gyujtese(export_mappa, export_mappa, &mut fajlok)?;
        fajlok.sort_by(|a, b| a.1.cmp(&b.1));

        let gyoker_szegmensek = tiszta_szegmensek(&fiok.root)?;
        let cimek: Vec<_> = (fiok.domain.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|h| format!("A kiszolgáló címe érvénytelen: {h}"))?
            .collect();
        let elso_cim = *cimek
            .first()
            .ok_or_else(|| "A kiszolgáló címe érvénytelen.".to_owned())?;
        let mut kapcsolat = TcpStream::connect_timeout(&elso_cim, self.idotullepes)
            .map_err(|h| format!("FTP-kapcsolat sikertelen: {h}"))?;
        let _ = kapcsolat.set_read_timeout(Some(self.idotullepes));
        let _ = kapcsolat.set_write_timeout(Some(self.idotullepes));
        let olvaso_stream = kapcsolat.try_clone().map_err(|h| h.to_string())?;
        let mut olvaso = BufReader::new(olvaso_stream);

        let (kod, uzenet) = valasz_olvas(&mut olvaso)?;
        if kod != 220 {
            return Err(format!("váratlan FTP-üdvözlés: {kod} {uzenet}"));
        }
        let (kod, uzenet) = parancs(&mut kapcsolat, &mut olvaso, &format!("USER {}", fiok.user))?;
        if kod == 331 {
            let (pkod, puzenet) = parancs(&mut kapcsolat, &mut olvaso, &format!("PASS {jelszo}"))?;
            if pkod != 230 && pkod != 202 {
                return Err(format!("sikertelen FTP-belépés: {pkod} {puzenet}"));
            }
        } else if kod != 230 {
            return Err(format!("sikertelen FTP-felhasználó: {kod} {uzenet}"));
        }
        let (tkod, tuzenet) = parancs(&mut kapcsolat, &mut olvaso, "TYPE I")?;
        if tkod != 200 {
            return Err(format!("TYPE I sikertelen: {tkod} {tuzenet}"));
        }

        gyokerbe_lep(&mut kapcsolat, &mut olvaso, &gyoker_szegmensek)?;
        for (teljes_ut, relativ) in &fajlok {
            let reszek: Vec<&str> = relativ.split('/').collect();
            if let Some((fajlnev, konyvtarak)) = reszek.split_last() {
                for konyvtar in konyvtarak {
                    mappa_be_vagy_letrehoz(&mut kapcsolat, &mut olvaso, konyvtar)?;
                }
                let adatok = std::fs::read(teljes_ut).map_err(|h| h.to_string())?;
                fajl_feltoltes(
                    &mut kapcsolat,
                    &mut olvaso,
                    &elso_cim,
                    self.idotullepes,
                    fajlnev,
                    &adatok,
                )?;
                gyokerbe_lep(&mut kapcsolat, &mut olvaso, &gyoker_szegmensek)?;
            }
        }
        let _ = parancs(&mut kapcsolat, &mut olvaso, "QUIT");
        Ok(fajlok.len())
    }
}

fn fajlok_gyujtese(
    gyoker: &Path,
    aktualis: &Path,
    ki: &mut Vec<(PathBuf, String)>,
) -> Result<(), String> {
    for bejegyzes in std::fs::read_dir(aktualis).map_err(|h| h.to_string())? {
        let bejegyzes = bejegyzes.map_err(|h| h.to_string())?;
        let ut = bejegyzes.path();
        let meta = std::fs::symlink_metadata(&ut).map_err(|h| h.to_string())?;
        if meta.file_type().is_symlink() {
            return Err("A webexport nem tartalmazhat szimbolikus hivatkozást.".to_owned());
        }
        if meta.is_dir() {
            fajlok_gyujtese(gyoker, &ut, ki)?;
        } else if meta.is_file() {
            let rel = ut
                .strip_prefix(gyoker)
                .map_err(|_| "A webexport egyik fájlneve nem biztonságos.".to_owned())?;
            let mut szegmensek = Vec::new();
            for resz in rel.components() {
                let s = resz.as_os_str().to_string_lossy();
                if s.is_empty() || s == "." || s == ".." || s.contains('\r') || s.contains('\n') {
                    return Err("A webexport egyik fájlneve nem biztonságos.".to_owned());
                }
                szegmensek.push(s.into_owned());
            }
            if szegmensek.is_empty() {
                return Err("A webexport egyik fájlneve nem biztonságos.".to_owned());
            }
            ki.push((ut, szegmensek.join("/")));
        }
    }
    Ok(())
}

fn tiszta_szegmensek(ut: &str) -> Result<Vec<String>, String> {
    let mut ki = Vec::new();
    for resz in ut.split('/').filter(|s| !s.is_empty()) {
        if resz == "." || resz == ".." || resz.contains('\r') || resz.contains('\n') {
            return Err("Az FTP gyökérmappájának útvonala érvénytelen.".to_owned());
        }
        ki.push(resz.to_owned());
    }
    Ok(ki)
}

fn parancs(
    stream: &mut TcpStream,
    olvaso: &mut BufReader<TcpStream>,
    szoveg: &str,
) -> Result<(u16, String), String> {
    stream
        .write_all(format!("{szoveg}\r\n").as_bytes())
        .map_err(|h| h.to_string())?;
    stream.flush().map_err(|h| h.to_string())?;
    valasz_olvas(olvaso)
}

fn valasz_olvas(olvaso: &mut BufReader<TcpStream>) -> Result<(u16, String), String> {
    let mut elso_kod: Option<u16> = None;
    let mut szoveg = String::new();
    loop {
        let mut sor = String::new();
        let n = olvaso.read_line(&mut sor).map_err(|h| h.to_string())?;
        if n == 0 {
            return Err("az FTP-kapcsolat váratlanul lezárult".to_owned());
        }
        let vagott = sor.trim_end_matches(&['\r', '\n'][..]);
        if !szoveg.is_empty() {
            szoveg.push('\n');
        }
        szoveg.push_str(vagott);
        let bajtok = vagott.as_bytes();
        if bajtok.len() >= 3 && bajtok[..3].iter().all(u8::is_ascii_digit) {
            let kod = vagott[..3].parse::<u16>().unwrap_or(0);
            if elso_kod.is_none() {
                elso_kod = Some(kod);
            }
            if bajtok.len() == 3 || (bajtok[3] == b' ' && elso_kod == Some(kod)) {
                return Ok((kod, szoveg));
            }
        }
    }
}

fn gyokerbe_lep(
    stream: &mut TcpStream,
    olvaso: &mut BufReader<TcpStream>,
    szegmensek: &[String],
) -> Result<(), String> {
    let (kod, uz) = parancs(stream, olvaso, "CWD /")?;
    if !(200..300).contains(&kod) {
        return Err(format!("CWD / sikertelen: {kod} {uz}"));
    }
    for szegmens in szegmensek {
        mappa_be_vagy_letrehoz(stream, olvaso, szegmens)?;
    }
    Ok(())
}

fn mappa_be_vagy_letrehoz(
    stream: &mut TcpStream,
    olvaso: &mut BufReader<TcpStream>,
    mappa: &str,
) -> Result<(), String> {
    let (kod, _) = parancs(stream, olvaso, &format!("CWD {mappa}"))?;
    if (200..300).contains(&kod) {
        return Ok(());
    }
    let (mkod, muz) = parancs(stream, olvaso, &format!("MKD {mappa}"))?;
    if !(200..300).contains(&mkod) {
        return Err(format!("MKD {mappa} sikertelen: {mkod} {muz}"));
    }
    let (ckod, cuz) = parancs(stream, olvaso, &format!("CWD {mappa}"))?;
    if !(200..300).contains(&ckod) {
        return Err(format!("CWD {mappa} sikertelen: {ckod} {cuz}"));
    }
    Ok(())
}

fn pasv_cim(uzenet: &str, alap_cim: std::net::SocketAddr) -> Result<std::net::SocketAddr, String> {
    let nyito = uzenet
        .find('(')
        .ok_or_else(|| format!("érvénytelen PASV-válasz: {uzenet}"))?;
    let zaro = uzenet[nyito + 1..]
        .find(')')
        .ok_or_else(|| format!("érvénytelen PASV-válasz: {uzenet}"))?;
    let szamok: Vec<u16> = uzenet[nyito + 1..nyito + 1 + zaro]
        .split(',')
        .filter_map(|s| s.trim().parse::<u16>().ok())
        .collect();
    if szamok.len() != 6 || szamok.iter().any(|v| *v > 255) {
        return Err(format!("érvénytelen PASV-cím: {uzenet}"));
    }
    let port = (szamok[4] << 8) | szamok[5];
    let ip = std::net::Ipv4Addr::new(
        szamok[0] as u8,
        szamok[1] as u8,
        szamok[2] as u8,
        szamok[3] as u8,
    );
    if ip.is_unspecified() {
        Ok(std::net::SocketAddr::new(alap_cim.ip(), port))
    } else {
        Ok(std::net::SocketAddr::new(std::net::IpAddr::V4(ip), port))
    }
}

fn fajl_feltoltes(
    stream: &mut TcpStream,
    olvaso: &mut BufReader<TcpStream>,
    alap_cim: &std::net::SocketAddr,
    idotullepes: Duration,
    fajlnev: &str,
    adatok: &[u8],
) -> Result<(), String> {
    let (pkod, puz) = parancs(stream, olvaso, "PASV")?;
    if pkod != 227 {
        return Err(format!("PASV sikertelen: {pkod} {puz}"));
    }
    let adat_cim = pasv_cim(&puz, *alap_cim)?;
    let mut adat_kapcs = TcpStream::connect_timeout(&adat_cim, idotullepes)
        .map_err(|h| format!("FTP adatkapcsolat sikertelen: {h}"))?;
    let _ = adat_kapcs.set_write_timeout(Some(idotullepes));
    let (skod, suz) = parancs(stream, olvaso, &format!("STOR {fajlnev}"))?;
    if skod != 150 && skod != 125 {
        return Err(format!("STOR {fajlnev} sikertelen: {skod} {suz}"));
    }
    adat_kapcs.write_all(adatok).map_err(|h| h.to_string())?;
    adat_kapcs.flush().map_err(|h| h.to_string())?;
    drop(adat_kapcs);
    let (vkod, vuz) = valasz_olvas(olvaso)?;
    if vkod != 226 && vkod != 250 {
        return Err(format!("STOR befejezése sikertelen: {vkod} {vuz}"));
    }
    Ok(())
}
