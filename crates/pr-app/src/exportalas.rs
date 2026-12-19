//! Kijelölt képek exportja célmappába (#603), a PicasaPy `export/` csomagja szerint.
//! Felület nélküli motor, csak háttérszálról hívható. Ez az első szelet: beállítások,
//! fájlnevek, bájthű másolás, átméretezés, minőség. A szerkesztések beleégetése, a
//! célürítés, a film, a feliratátvitel, a vízjel és a párbeszéd a következő szeletek.

use image::codecs::jpeg::JpegEncoder;
use image::imageops;
use std::path::{Path, PathBuf};

/// A méretcsúszka hét fogása (PicasaPy `SIZE_PRESETS`).
pub const MERET_ELOBEALLITASOK: [u32; 7] = [320, 480, 640, 800, 1024, 1200, 1600];

/// A képminőség-legördülő öt tétele, a PicasaPy sorrendjében.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MinosegFokozat {
    #[default]
    Automatikus,
    Normal,
    Maximalis,
    Minimalis,
    Egyeni(u8),
}

impl MinosegFokozat {
    /// A mért JPEG-minőség; az egyéni csúszka 0-s állása 1-re emelkedik.
    pub fn minoseg(self) -> u8 {
        match self {
            Self::Automatikus | Self::Normal => 85,
            Self::Maximalis => 93,
            Self::Minimalis => 65,
            Self::Egyeni(ertek) => ertek.max(1),
        }
    }
    /// Az „Automatikus” külön jelző, nem szám (a forrás tábláit venné át).
    pub fn automatikus(self) -> bool {
        self == Self::Automatikus
    }
}

/// Az export párbeszéd beállításai: méretkorlát (`None` = eredeti), minőség,
/// sorszámozás, vízjel-szöveg és a film-mód.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Beallitasok {
    pub max_meret: Option<u32>,
    pub fokozat: MinosegFokozat,
    pub sorszamozas: bool,
    pub vizjel: Option<String>,
    pub film_teljes: bool,
}

/// Egy exportálandó elem; a szerkesztései a következő szeletben kerülnek bele.
#[derive(Clone, Debug)]
pub struct Elem {
    pub forras: PathBuf,
}

impl Elem {
    pub fn uj(forras: PathBuf) -> Self {
        Self { forras }
    }
}

/// A futás eredménye; az okok a hibásakkal párhuzamosak, a fajta a köteg hibája
/// (`destdir` vagy `write`, üresen nincs hiba).
#[derive(Debug, Default)]
pub struct Jelentes {
    pub kesz: Vec<PathBuf>,
    pub hibas: Vec<PathBuf>,
    pub okok: Vec<String>,
    pub hiba_fajta: &'static str,
}

fn kiterjesztes(ut: &Path) -> String {
    ut.extension()
        .map(|k| k.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Ütközésmentes célnév: `név.jpg`, `név-1.jpg`, `név-2.jpg`, ...
fn egyedi_cel(cel: &Path, torzs: &str, kiterjesztes: &str) -> PathBuf {
    let mut jelolt = cel.join(format!("{torzs}.{kiterjesztes}"));
    let mut sorszam = 1;
    while jelolt.exists() {
        jelolt = cel.join(format!("{torzs}-{sorszam}.{kiterjesztes}"));
        sorszam += 1;
    }
    jelolt
}

/// Elemek exportja a célmappába; egy elem hibája nem állítja le a többit.
pub fn exportal(elemek: &[Elem], cel: &Path, b: &Beallitasok) -> Jelentes {
    let mut jelentes = Jelentes::default();
    if std::fs::create_dir_all(cel).is_err() {
        jelentes.hiba_fajta = "destdir";
        jelentes.hibas = elemek.iter().map(|e| e.forras.clone()).collect();
        jelentes.okok = vec!["célmappa nem hozható létre".to_owned(); elemek.len()];
        return jelentes;
    }
    let szelesseg = elemek.len().to_string().len();
    for (index, elem) in elemek.iter().enumerate() {
        let elotag = if b.sorszamozas {
            format!("{:0szelesseg$}-", index + 1)
        } else {
            String::new()
        };
        match egy_elem(elem, cel, b, &elotag) {
            Ok(ut) => jelentes.kesz.push(ut),
            Err(ok) => {
                jelentes.hibas.push(elem.forras.clone());
                jelentes.okok.push(ok);
            }
        }
    }
    if !jelentes.hibas.is_empty() {
        jelentes.hiba_fajta = "write";
    }
    jelentes
}

fn egy_elem(elem: &Elem, cel: &Path, b: &Beallitasok, elotag: &str) -> Result<PathBuf, String> {
    let forras = &elem.forras;
    let torzs = format!(
        "{elotag}{}",
        forras
            .file_stem()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
    );
    let kiterj = kiterjesztes(forras);
    let vizjel = b.vizjel.as_deref().is_some_and(|szoveg| !szoveg.is_empty());
    let masolhato = (kiterj == "jpg" || kiterj == "jpeg") && b.max_meret.is_none() && !vizjel;
    if masolhato {
        // a sérült forrás így is hibás lesz, de a célba az eredeti bájtok mennek
        pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)?;
        let cel_ut = egyedi_cel(cel, &torzs, &kiterj);
        masol(forras, &cel_ut)?;
        return Ok(cel_ut);
    }
    let mut kep = pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)?;
    if let Some(max) = b.max_meret.filter(|max| *max >= 1) {
        let (szel, mag) = kep.dimensions();
        let leghosszabb = szel.max(mag);
        if leghosszabb > max {
            let arany = f64::from(max) / f64::from(leghosszabb);
            let uj = |oldal: u32| ((f64::from(oldal) * arany).round() as u32).max(1);
            kep = imageops::resize(&kep, uj(szel), uj(mag), imageops::FilterType::Triangle);
        }
    }
    let mut puffer = Vec::new();
    JpegEncoder::new_with_quality(&mut puffer, b.fokozat.minoseg())
        .encode_image(&kep)
        .map_err(|e| e.to_string())?;
    let cel_ut = egyedi_cel(cel, &torzs, "jpg");
    // ideiglenes fájlon át, hogy félkész célfájl ne maradjon
    let ideiglenes = cel_ut.with_extension("jpg.tmp");
    std::fs::write(&ideiglenes, puffer).map_err(|e| e.to_string())?;
    std::fs::rename(&ideiglenes, &cel_ut).map_err(|e| e.to_string())?;
    Ok(cel_ut)
}

/// Bájthű másolás az mtime megőrzésével.
fn masol(forras: &Path, cel: &Path) -> Result<(), String> {
    std::fs::copy(forras, cel).map_err(|e| e.to_string())?;
    if let Ok(ido) = std::fs::metadata(forras).and_then(|a| a.modified()) {
        if let Ok(fajl) = std::fs::File::options().write(true).open(cel) {
            let _ = fajl.set_modified(ido);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "exportalas_tesztek.rs"]
mod tesztek;
