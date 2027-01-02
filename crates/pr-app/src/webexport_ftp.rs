//! FTP-fiókok kezelése és jelszótárolása (#991, #5713).

#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::io::Write;
use std::path::PathBuf;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::process::Command;
#[cfg(target_os = "macos")]
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::beallitas_tar;
use crate::mappalista_nezet::TaroltErtek;

#[path = "webexport_ftp_kliens.rs"]
mod kliens;
#[cfg(test)]
pub(crate) use kliens::stream_masolas;
pub(crate) use kliens::FtpFeltolto;

/// Az FTP-fiókok leíróinak INI-kulcsa (`beallitasok.ini`).
pub(crate) const KULCS_FTP_FIOKOK: &str = "webexport/ftpAccounts";
/// A kiválasztott FTP-fiók azonosítója (`beallitasok.ini`).
pub(crate) const KULCS_KIVALASZTOTT_FTP: &str = "webexport/selectedFtpAccount";
/// A rendszer-kulcstár szolgáltatásneve.
const KULCSTAR_SZOLGALTATAS: &str = "PicaRust FTP";

/// Egy tárolt FTP-fiók nyilvános adatai (jelszót szándékosan nem tartalmaz).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FtpFiok {
    pub(crate) account_id: String,
    pub(crate) name: String,
    pub(crate) domain: String,
    pub(crate) user: String,
    pub(crate) root: String,
}

fn json_szoveg_ir(s: &str, ki: &mut String) {
    ki.push('"');
    for k in s.chars() {
        match k {
            '"' => ki.push_str("\\\""),
            '\\' => ki.push_str("\\\\"),
            '\n' => ki.push_str("\\n"),
            '\r' => ki.push_str("\\r"),
            '\t' => ki.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                ki.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => ki.push(c),
        }
    }
    ki.push('"');
}

fn fiokok_jsonba(fiokok: &[FtpFiok]) -> String {
    let mut ki = String::from("[");
    for (i, f) in fiokok.iter().enumerate() {
        if i > 0 {
            ki.push(',');
        }
        ki.push_str("{\"account_id\":");
        json_szoveg_ir(&f.account_id, &mut ki);
        ki.push_str(",\"name\":");
        json_szoveg_ir(&f.name, &mut ki);
        ki.push_str(",\"domain\":");
        json_szoveg_ir(&f.domain, &mut ki);
        ki.push_str(",\"user\":");
        json_szoveg_ir(&f.user, &mut ki);
        ki.push_str(",\"root\":");
        json_szoveg_ir(&f.root, &mut ki);
        ki.push('}');
    }
    ki.push(']');
    ki
}

fn json_szoveg_olvas(it: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<String> {
    while matches!(it.peek(), Some(c) if c.is_whitespace()) {
        it.next();
    }
    if it.next() != Some('"') {
        return None;
    }
    let mut ki = String::new();
    while let Some(c) = it.next() {
        match c {
            '"' => return Some(ki),
            '\\' => match it.next()? {
                '"' => ki.push('"'),
                '\\' => ki.push('\\'),
                '/' => ki.push('/'),
                'n' => ki.push('\n'),
                'r' => ki.push('\r'),
                't' => ki.push('\t'),
                'u' => {
                    let mut hex = String::with_capacity(4);
                    for _ in 0..4 {
                        hex.push(it.next()?);
                    }
                    let kod = u32::from_str_radix(&hex, 16).ok()?;
                    ki.push(char::from_u32(kod)?);
                }
                mas => ki.push(mas),
            },
            egyeb => ki.push(egyeb),
        }
    }
    None
}

fn fiokok_jsonbol(nyers: &str) -> Vec<FtpFiok> {
    let mut it = nyers.chars().peekable();
    while matches!(it.peek(), Some(c) if c.is_whitespace()) {
        it.next();
    }
    if it.next() != Some('[') {
        return Vec::new();
    }
    let mut lista = Vec::new();
    loop {
        while matches!(it.peek(), Some(c) if c.is_whitespace() || *c == ',') {
            it.next();
        }
        if matches!(it.peek(), Some(']') | None) {
            break;
        }
        if it.next() != Some('{') {
            break;
        }
        let mut mezok = std::collections::HashMap::new();
        loop {
            while matches!(it.peek(), Some(c) if c.is_whitespace() || *c == ',') {
                it.next();
            }
            if matches!(it.peek(), Some('}') | None) {
                it.next();
                break;
            }
            let Some(kulcs) = json_szoveg_olvas(&mut it) else {
                return lista;
            };
            while matches!(it.peek(), Some(c) if c.is_whitespace()) {
                it.next();
            }
            if it.next() != Some(':') {
                return lista;
            }
            let Some(ertek) = json_szoveg_olvas(&mut it) else {
                return lista;
            };
            mezok.insert(kulcs, ertek);
        }
        if let (Some(id), Some(nev), Some(dom), Some(usr), Some(rt)) = (
            mezok.remove("account_id"),
            mezok.remove("name"),
            mezok.remove("domain"),
            mezok.remove("user"),
            mezok.remove("root"),
        ) {
            lista.push(FtpFiok {
                account_id: id,
                name: nev,
                domain: dom,
                user: usr,
                root: rt,
            });
        }
    }
    lista
}

/// Absztrakt titoktároló a rendszer kulcstárához és az egységtesztekhez.
pub(crate) trait TitokTar {
    fn jelszo_olvas(&self, szolgaltatas: &str, fiok: &str) -> Result<Option<String>, String>;
    fn jelszo_ment(&self, szolgaltatas: &str, fiok: &str, jelszo: &str) -> Result<(), String>;
    fn jelszo_torol(&self, szolgaltatas: &str, fiok: &str) -> Result<(), String>;
}

/// A platform rendszer-kulcstára; nem esik vissza nyílt fájlra.
pub(crate) struct RendszerKulcstar;

impl TitokTar for RendszerKulcstar {
    fn jelszo_olvas(&self, szolgaltatas: &str, fiok: &str) -> Result<Option<String>, String> {
        #[cfg(target_os = "linux")]
        {
            let kimenet = Command::new("secret-tool")
                .args(["lookup", "service", szolgaltatas, "account", fiok])
                .output()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if kimenet.status.success() {
                let ertek = String::from_utf8_lossy(&kimenet.stdout)
                    .trim_end_matches(&['\r', '\n'][..])
                    .to_owned();
                return Ok((!ertek.is_empty()).then_some(ertek));
            }
            if kimenet.status.code() == Some(1) {
                return Ok(None);
            }
            Err("A rendszer kulcstára nem érhető el.".to_owned())
        }
        #[cfg(target_os = "macos")]
        {
            let kimenet = Command::new("security")
                .args([
                    "find-generic-password",
                    "-s",
                    szolgaltatas,
                    "-a",
                    fiok,
                    "-w",
                ])
                .output()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if kimenet.status.success() {
                let ertek = String::from_utf8_lossy(&kimenet.stdout)
                    .trim_end_matches(&['\r', '\n'][..])
                    .to_owned();
                return Ok((!ertek.is_empty()).then_some(ertek));
            }
            Ok(None)
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = (szolgaltatas, fiok);
            Err("A rendszer kulcstára nem érhető el.".to_owned())
        }
    }

    fn jelszo_ment(&self, szolgaltatas: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            let cimke = format!("{szolgaltatas}: {fiok}");
            let mut gyerek = Command::new("secret-tool")
                .args([
                    "store",
                    "--label",
                    &cimke,
                    "service",
                    szolgaltatas,
                    "account",
                    fiok,
                ])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if let Some(mut stdin) = gyerek.stdin.take() {
                let _ = stdin.write_all(jelszo.as_bytes());
            }
            let statusz = gyerek
                .wait()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if statusz.success() {
                Ok(())
            } else {
                Err("A rendszer kulcstára nem érhető el.".to_owned())
            }
        }
        #[cfg(target_os = "macos")]
        {
            // a jelszó a parancsargumentum helyett a szabványos bemeneten megy be (`security -i`)
            let parancs = format!(
                "add-generic-password -U -s {} -a {} -w {}\n",
                macos_idezojelbe(szolgaltatas)?,
                macos_idezojelbe(fiok)?,
                macos_idezojelbe(jelszo)?,
            );
            let mut gyerek = Command::new("security")
                .arg("-i")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if let Some(mut bemenet) = gyerek.stdin.take() {
                bemenet
                    .write_all(parancs.as_bytes())
                    .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            }
            let statusz = gyerek
                .wait()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if statusz.success() {
                Ok(())
            } else {
                Err("A rendszer kulcstára nem érhető el.".to_owned())
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = (szolgaltatas, fiok, jelszo);
            Err("A rendszer kulcstára nem érhető el.".to_owned())
        }
    }

    fn jelszo_torol(&self, szolgaltatas: &str, fiok: &str) -> Result<(), String> {
        #[cfg(target_os = "linux")]
        {
            let statusz = Command::new("secret-tool")
                .args(["clear", "service", szolgaltatas, "account", fiok])
                .status()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if statusz.success() {
                Ok(())
            } else {
                Err("A mentett FTP-jelszó törlése sikertelen.".to_owned())
            }
        }
        #[cfg(target_os = "macos")]
        {
            let statusz = Command::new("security")
                .args(["delete-generic-password", "-s", szolgaltatas, "-a", fiok])
                .status()
                .map_err(|_| "A rendszer kulcstára nem érhető el.".to_owned())?;
            if statusz.success() || statusz.code() == Some(44) {
                Ok(())
            } else {
                Err("A mentett FTP-jelszó törlése sikertelen.".to_owned())
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = (szolgaltatas, fiok);
            Ok(())
        }
    }
}

pub(crate) fn van_vezerlo_karakter(ertek: &str) -> bool {
    ertek
        .chars()
        .any(|k| k.is_control() || matches!(k, '\u{2028}' | '\u{2029}'))
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn macos_idezojelbe(ertek: &str) -> Result<String, String> {
    if van_vezerlo_karakter(ertek) {
        return Err(
            "A kulcstárnak adott szöveg nem tartalmazhat sortörést vagy vezérlőkaraktert."
                .to_owned(),
        );
    }
    let mut ki = String::with_capacity(ertek.len() + 2);
    ki.push('"');
    for k in ertek.chars() {
        if k == '"' || k == '\\' {
            ki.push('\\');
        }
        ki.push(k);
    }
    ki.push('"');
    Ok(ki)
}

/// Beállítás-hordozó: valódi INI-mappa vagy írható teszttároló.
pub(crate) trait BeallitasForras {
    fn olvas(&self, kulcs: &str) -> Option<String>;
    fn ir(&self, kulcs: &'static str, ertek: Option<&str>) -> Result<(), String>;
}

/// A `beallitasok.ini` lemezalapú forrása (háttérszálról használandó).
pub(crate) struct IniBeallitasTar {
    gyorstar: PathBuf,
}

impl IniBeallitasTar {
    pub(crate) fn uj(gyorstar: PathBuf) -> Self {
        Self { gyorstar }
    }
}

impl BeallitasForras for IniBeallitasTar {
    fn olvas(&self, kulcs: &str) -> Option<String> {
        beallitas_tar::ertek(&self.gyorstar, kulcs)
    }

    fn ir(&self, kulcs: &'static str, ertek: Option<&str>) -> Result<(), String> {
        match ertek {
            Some(szoveg) => beallitas_tar::kiir(
                &self.gyorstar,
                &[(kulcs, TaroltErtek::Szoveg(szoveg.to_owned()))],
            ),
            None => beallitas_tar::kiir_es_torol(&self.gyorstar, &[], &[kulcs]),
        }
    }
}

fn uj_fiok_azonosito() -> String {
    static SZAMLALO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let n = SZAMLALO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("ftp-{ns:x}-{n:x}")
}

/// FTP-fiókok tárolása a `beallitasok.ini`-ben és jelszókezelése `TitokTar`-ban.
pub(crate) struct FtpFiokTar<'a> {
    beallitas: &'a dyn BeallitasForras,
    titok: &'a dyn TitokTar,
}

impl<'a> FtpFiokTar<'a> {
    pub(crate) fn uj(beallitas: &'a dyn BeallitasForras, titok: &'a dyn TitokTar) -> Self {
        Self { beallitas, titok }
    }

    pub(crate) fn listaz(&self) -> Vec<FtpFiok> {
        let Some(nyers) = self.beallitas.olvas(KULCS_FTP_FIOKOK) else {
            return Vec::new();
        };
        fiokok_jsonbol(&nyers)
    }

    pub(crate) fn kivalasztott_azonosito(&self) -> String {
        self.beallitas
            .olvas(KULCS_KIVALASZTOTT_FTP)
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn kivalasztott_fiok(&self) -> Option<FtpFiok> {
        let id = self.kivalasztott_azonosito();
        self.listaz().into_iter().find(|f| f.account_id == id)
    }

    pub(crate) fn kivalaszt(&self, azonosito: &str) -> Result<(), String> {
        if !self.listaz().iter().any(|f| f.account_id == azonosito) {
            return Err("A kiválasztott FTP-fiók nem található.".to_owned());
        }
        self.beallitas.ir(KULCS_KIVALASZTOTT_FTP, Some(azonosito))?;
        Ok(())
    }

    pub(crate) fn jelszo(&self, azonosito: &str) -> Result<Option<String>, String> {
        self.titok.jelszo_olvas(KULCSTAR_SZOLGALTATAS, azonosito)
    }

    pub(crate) fn ment(
        &self,
        fiok_id: &str,
        (nev, kiszolgalo, felhasznalo, gyoker): (&str, &str, &str, &str),
        jelszo: &str,
    ) -> Result<FtpFiok, String> {
        if [nev, kiszolgalo, felhasznalo, gyoker, jelszo]
            .iter()
            .any(|s| van_vezerlo_karakter(s))
        {
            return Err(
                "Az FTP-fiók mezői nem tartalmazhatnak sortörést vagy vezérlőkaraktert.".to_owned(),
            );
        }
        let nev = nev.trim();
        let kiszolgalo = kiszolgalo.trim();
        let felhasznalo = felhasznalo.trim();
        let gyoker = {
            let t = gyoker.trim();
            if t.is_empty() {
                "/"
            } else {
                t
            }
        };
        if nev.is_empty() || kiszolgalo.is_empty() || felhasznalo.is_empty() {
            return Err(
                "A fióknév, a kiszolgáló és a felhasználónév megadása kötelező.".to_owned(),
            );
        }
        if gyoker.split('/').any(|resz| resz == "." || resz == "..") {
            return Err("Az FTP gyökérmappájának útvonala érvénytelen.".to_owned());
        }

        let meglevok = self.listaz();
        let letezo = (!fiok_id.is_empty())
            .then(|| meglevok.iter().find(|f| f.account_id == fiok_id))
            .flatten()
            .cloned();
        let azonosito = letezo
            .as_ref()
            .map_or_else(uj_fiok_azonosito, |f| f.account_id.clone());

        if letezo.is_none() && jelszo.is_empty() {
            return Err("Új fiókhoz jelszó szükséges.".to_owned());
        }
        let elozo_jelszo = if letezo.is_some() {
            self.jelszo(&azonosito)?
        } else {
            None
        };
        if letezo.is_some()
            && jelszo.is_empty()
            && elozo_jelszo.as_deref().is_none_or(str::is_empty)
        {
            return Err("Az FTP-fiók mentett jelszava hiányzik.".to_owned());
        }

        let fiok = FtpFiok {
            account_id: azonosito.clone(),
            name: nev.to_owned(),
            domain: kiszolgalo.to_owned(),
            user: felhasznalo.to_owned(),
            root: gyoker.to_owned(),
        };
        if !jelszo.is_empty() {
            self.titok
                .jelszo_ment(KULCSTAR_SZOLGALTATAS, &azonosito, jelszo)?;
        }
        let mut uj_lista: Vec<FtpFiok> = meglevok
            .into_iter()
            .filter(|f| f.account_id != azonosito)
            .collect();
        uj_lista.push(fiok.clone());
        let json = fiokok_jsonba(&uj_lista);
        if let Err(hiba) = self.beallitas.ir(KULCS_FTP_FIOKOK, Some(&json)) {
            self.visszagorget_jelszo(&azonosito, letezo.is_some(), jelszo, elozo_jelszo);
            return Err(hiba);
        }
        Ok(fiok)
    }

    fn visszagorget_jelszo(
        &self,
        azonosito: &str,
        letezo_e: bool,
        uj_jelszo: &str,
        elozo_jelszo: Option<String>,
    ) {
        if uj_jelszo.is_empty() {
            return;
        }
        if letezo_e {
            if let Some(elozo) = elozo_jelszo {
                let _ = self
                    .titok
                    .jelszo_ment(KULCSTAR_SZOLGALTATAS, azonosito, &elozo);
            }
        } else {
            let _ = self.titok.jelszo_torol(KULCSTAR_SZOLGALTATAS, azonosito);
        }
    }

    pub(crate) fn torol(&self, azonosito: &str) -> Result<(), String> {
        let uj_lista: Vec<FtpFiok> = self
            .listaz()
            .into_iter()
            .filter(|f| f.account_id != azonosito)
            .collect();
        let json = fiokok_jsonba(&uj_lista);
        self.beallitas.ir(KULCS_FTP_FIOKOK, Some(&json))?;
        if self.kivalasztott_azonosito() == azonosito {
            self.beallitas.ir(KULCS_KIVALASZTOTT_FTP, None)?;
        }
        self.titok.jelszo_torol(KULCSTAR_SZOLGALTATAS, azonosito)
    }
}
