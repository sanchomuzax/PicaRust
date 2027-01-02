//! Passzív FTP-feltöltő TCP-n keresztül, külső csomag nélkül (#991, #5713).

use std::io::{BufRead, BufReader, Read, Write};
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
        .any(|s| super::van_vezerlo_karakter(s))
        {
            return Err(
                "Az FTP-fiók mezői nem tartalmazhatnak sortörést vagy vezérlőkaraktert.".to_owned(),
            );
        }
        let mut fajlok = Vec::new();
        fajlok_gyujtese(export_mappa, export_mappa, &mut fajlok)?;
        fajlok.sort_by(|a, b| a.1.cmp(&b.1));

        let gyoker_szegmensek = tiszta_szegmensek(&fiok.root)?;
        let tiszta_host = fiok.domain.trim();
        let tiszta_host = tiszta_host
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(tiszta_host);
        let cimek: Vec<_> = (tiszta_host, self.port)
            .to_socket_addrs()
            .map_err(|h| format!("A kiszolgáló címe érvénytelen: {h}"))?
            .collect();
        let mut kapcsolat = Err("A kiszolgáló címe érvénytelen.".to_owned());
        for cim in &cimek {
            kapcsolat = TcpStream::connect_timeout(cim, self.idotullepes)
                .map(|k| (k, *cim))
                .map_err(|h| format!("FTP-kapcsolat sikertelen: {h}"));
            if kapcsolat.is_ok() {
                break;
            }
        }
        let (mut kapcsolat, elso_cim) = kapcsolat?;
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
                fajl_feltoltes(
                    &mut kapcsolat,
                    &mut olvaso,
                    &elso_cim,
                    self.idotullepes,
                    fajlnev,
                    teljes_ut,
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
    // a válasz címe nem megbízható: az adat ugyanahhoz a kiszolgálóhoz megy, mint a parancs
    Ok(std::net::SocketAddr::new(alap_cim.ip(), port))
}

fn epsv_cim(uzenet: &str, alap_cim: std::net::SocketAddr) -> Result<std::net::SocketAddr, String> {
    let nyito = uzenet
        .find('(')
        .ok_or_else(|| format!("érvénytelen EPSV-válasz: {uzenet}"))?;
    let zaro = uzenet[nyito + 1..]
        .find(')')
        .ok_or_else(|| format!("érvénytelen EPSV-válasz: {uzenet}"))?;
    let belso = &uzenet[nyito + 1..nyito + 1 + zaro];
    let elvalaszto = belso
        .chars()
        .next()
        .ok_or_else(|| format!("érvénytelen EPSV-válasz: {uzenet}"))?;
    let reszek: Vec<&str> = belso.split(elvalaszto).collect();
    if reszek.len() != 5 {
        return Err(format!("érvénytelen EPSV-válasz: {uzenet}"));
    }
    let port: u16 = reszek[3]
        .trim()
        .parse()
        .map_err(|_| format!("érvénytelen EPSV-port: {uzenet}"))?;
    Ok(std::net::SocketAddr::new(alap_cim.ip(), port))
}

fn fajl_feltoltes(
    stream: &mut TcpStream,
    olvaso: &mut BufReader<TcpStream>,
    alap_cim: &std::net::SocketAddr,
    idotullepes: Duration,
    fajlnev: &str,
    forras_ut: &Path,
) -> Result<(), String> {
    let adat_cim = if alap_cim.is_ipv6() {
        let (ekod, euz) = parancs(stream, olvaso, "EPSV")?;
        if ekod != 229 {
            return Err(format!("EPSV sikertelen: {ekod} {euz}"));
        }
        epsv_cim(&euz, *alap_cim)?
    } else {
        let (pkod, puz) = parancs(stream, olvaso, "PASV")?;
        if pkod != 227 {
            return Err(format!("PASV sikertelen: {pkod} {puz}"));
        }
        pasv_cim(&puz, *alap_cim)?
    };
    let mut adat_kapcs = TcpStream::connect_timeout(&adat_cim, idotullepes)
        .map_err(|h| format!("FTP adatkapcsolat sikertelen: {h}"))?;
    let _ = adat_kapcs.set_write_timeout(Some(idotullepes));
    let mut forras = std::fs::File::open(forras_ut).map_err(|h| h.to_string())?;
    let (skod, suz) = parancs(stream, olvaso, &format!("STOR {fajlnev}"))?;
    if skod != 150 && skod != 125 {
        return Err(format!("STOR {fajlnev} sikertelen: {skod} {suz}"));
    }
    stream_masolas(&mut forras, &mut adat_kapcs).map_err(|h| h.to_string())?;
    adat_kapcs.flush().map_err(|h| h.to_string())?;
    drop(adat_kapcs);
    let (vkod, vuz) = valasz_olvas(olvaso)?;
    if vkod != 226 && vkod != 250 {
        return Err(format!("STOR befejezése sikertelen: {vkod} {vuz}"));
    }
    Ok(())
}

/// Darabokban (legfeljebb 64 KiB pufferrel) másolja a forrást a célba, így a nagy film nem
/// kerül egyben a memóriába.
pub(crate) fn stream_masolas(forras: &mut dyn Read, cel: &mut dyn Write) -> std::io::Result<u64> {
    let mut puffer = [0_u8; 64 * 1024];
    let mut osszes = 0_u64;
    loop {
        let db = forras.read(&mut puffer)?;
        if db == 0 {
            return Ok(osszes);
        }
        cel.write_all(&puffer[..db])?;
        osszes = osszes.saturating_add(u64::try_from(db).unwrap_or(u64::MAX));
    }
}
