//! A Képernyővédő forrásai és tárolt értékei (#996), a PicasaPy
//! `screensaver_controller.py` szerint. A lemezt csak a `beolvas` és a `mappa_forrasok`
//! éri, mindkettő háttérszálon fut.

use std::path::{Path, PathBuf};

use crate::beallitas_tar;
use crate::felulet_generalt::KepernyovedoForras;
use crate::AlbumElem;

pub(crate) const KULCS_FORRASOK: &str = "screensaver/sources";
pub(crate) const KULCS_KEPEK: &str = "screensaver/photoPaths";
pub(crate) const KULCS_HATAS: &str = "screensaver/effect";
pub(crate) const KULCS_MASODPERC: &str = "screensaver/seconds";
pub(crate) const KULCS_FELIRAT: &str = "screensaver/showCaptions";
pub(crate) const KULCS_TETLEN: &str = "screensaver/idleMinutes";
/// A hatások kulcsai a PicasaPy sorrendjében; a feliratok a felületen állnak.
pub(crate) const HATASOK: [&str; 5] = [
    "cut",
    "dissolve",
    "dissolveblack",
    "dissolvewhite",
    "kenburns",
];
pub(crate) const KIJELOLT_FORRAS: &str = "photos:selected";

/// A tárolt értékek; a források esetén a hiányzó kulcs az alap értéket jelenti.
#[derive(Clone)]
pub(crate) struct Tarolt {
    pub(crate) forrasok: Option<Vec<String>>,
    pub(crate) kepek: Vec<String>,
    pub(crate) hatas: String,
    pub(crate) masodperc: i32,
    pub(crate) felirat: bool,
    pub(crate) tetlen: i32,
}

impl Default for Tarolt {
    fn default() -> Self {
        Self {
            forrasok: None,
            kepek: Vec::new(),
            hatas: "dissolve".to_owned(),
            masodperc: 3,
            felirat: true,
            tetlen: 10,
        }
    }
}

/// Egy indexből olvasott mappa forrás; `gyoker` igaz, ha maga a figyelt gyökér.
#[derive(Clone)]
pub(crate) struct MappaForras {
    pub(crate) kulcs: String,
    pub(crate) nev: String,
    pub(crate) db: i32,
    pub(crate) gyoker: bool,
}

pub(crate) fn lista_kodol(elemek: &[String]) -> String {
    elemek
        .iter()
        .map(|elem| {
            elem.replace('%', "%25")
                .replace(' ', "%20")
                .replace(';', "%3B")
                .replace('\n', "%0A")
                .replace('\r', "%0D")
                // a beállításfájl olvasója a sor végi üres karaktereket levágja
                .replace('\t', "%09")
                .replace('\u{a0}', "%A0")
        })
        .collect::<Vec<_>>()
        .join(";")
}

pub(crate) fn lista_dekodol(ertek: &str) -> Vec<String> {
    ertek
        .split(';')
        .filter(|elem| !elem.is_empty())
        .map(|elem| {
            elem.replace("%20", " ")
                .replace("%3B", ";")
                .replace("%0A", "\n")
                .replace("%0D", "\r")
                .replace("%09", "\t")
                .replace("%A0", "\u{a0}")
                .replace("%25", "%")
        })
        .collect()
}

fn szam(ertek: Option<String>, alap: i32, also: i32, felso: i32) -> i32 {
    ertek
        .and_then(|ertek| ertek.trim().parse::<i32>().ok())
        .filter(|ertek| (also..=felso).contains(ertek))
        .unwrap_or(alap)
}

/// A beállításfájl értékeiből a tárolt állapot, a PicasaPy alapértékeivel.
pub(crate) fn taroltbol(ertekek: impl Fn(&str) -> Option<String>) -> Tarolt {
    Tarolt {
        forrasok: ertekek(KULCS_FORRASOK).map(|ertek| lista_dekodol(&ertek)),
        kepek: ertekek(KULCS_KEPEK)
            .map(|ertek| lista_dekodol(&ertek))
            .unwrap_or_default(),
        hatas: ertekek(KULCS_HATAS)
            .filter(|ertek| HATASOK.contains(&ertek.as_str()))
            .unwrap_or_else(|| "dissolve".to_owned()),
        masodperc: szam(ertekek(KULCS_MASODPERC), 3, 1, 30),
        felirat: ertekek(KULCS_FELIRAT).is_none_or(|ertek| matches!(ertek.trim(), "true" | "1")),
        tetlen: szam(ertekek(KULCS_TETLEN), 10, 1, 120),
    }
}

/// A figyelt gyökerek; lista híján a fő gyökér, mint máshol is.
pub(crate) fn figyelt_gyokerek(gyorstar: &Path, gyoker: &Path) -> Vec<String> {
    beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker)
}

/// A mappa források az indexből, csak olvasva, a PicasaPy `sorted_folder_rows` dátum
/// sorrendjében. A rejtett mappák és a képszám a Rejtett képek kapcsoló szerint látszanak,
/// az elérhetetlen kimarad. Index hiba esetén naplósor készül és `None` jön.
pub(crate) fn mappa_forrasok(gyorstar: &Path, gyokerek: &[String]) -> Option<Vec<MappaForras>> {
    let figyelt: Vec<PathBuf> = gyokerek.iter().map(PathBuf::from).collect();
    let rejtettek = beallitas_tar::ertek(gyorstar, beallitas_tar::KULCS_REJTETT_KEPEK)
        .is_some_and(|ertek| matches!(ertek.trim(), "true" | "1"));
    let sorok = pr_index::Index::megnyit_olvasasra(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .and_then(|index| index.mappa_rendezesi_sorok(rejtettek));
    let sorok = match sorok {
        Ok(sorok) => sorok,
        Err(hiba) => {
            crate::naplo(&format!("képernyővédő forráslista indexhiba: {hiba}"));
            return None;
        }
    };
    Some(
        pr_index::mappa_rendezes::rendezett_mappa_sorok(&sorok, "date", false)
            .into_iter()
            .filter(|sor| sor.kep_db > 0 && Path::new(&sor.ut).is_dir())
            .map(|sor| MappaForras {
                gyoker: figyelt.iter().any(|gyoker| gyoker == Path::new(&sor.ut)),
                kulcs: format!("folder:{}", sor.ut),
                nev: sor.nev,
                db: i32::try_from(sor.kep_db).unwrap_or(i32::MAX),
            })
            .collect(),
    )
}

/// Mentett választás híján a figyelt gyökerek jelöltek, ha a listában vannak, különben
/// minden mappa. Index hiba (`mappak` nélkül) esetén maguk a figyelt gyökerek.
pub(crate) fn alap_kulcsok(mappak: Option<&[MappaForras]>, gyokerek: &[String]) -> Vec<String> {
    let Some(mappak) = mappak else {
        return gyokerek.iter().map(|ut| format!("folder:{ut}")).collect();
    };
    let gyokeresek: Vec<String> = mappak
        .iter()
        .filter(|mappa| mappa.gyoker)
        .map(|mappa| mappa.kulcs.clone())
        .collect();
    if gyokeresek.is_empty() {
        mappak.iter().map(|mappa| mappa.kulcs.clone()).collect()
    } else {
        gyokeresek
    }
}

/// A választható források sorai: indexbeli mappák, felhasználói albumok, kijelölt képek.
pub(crate) fn sorok(
    albumok: &[AlbumElem],
    mappak: &[MappaForras],
    kivalasztott: &[String],
    kepek_db: usize,
) -> Vec<KepernyovedoForras> {
    let jelolt = |kulcs: &str| kivalasztott.iter().any(|sor| sor == kulcs);
    let mut sorok: Vec<KepernyovedoForras> = mappak
        .iter()
        .map(|mappa| KepernyovedoForras {
            kivalasztva: jelolt(&mappa.kulcs),
            kulcs: mappa.kulcs.clone().into(),
            nev: mappa.nev.clone().into(),
            db: mappa.db,
        })
        .collect();
    for album in albumok {
        let kulcs = format!("album:{}", album.token);
        // Csak felhasználói album kerülhet a források közé, beépített nem.
        if album.db > 0 && !album.token.is_empty() && !album.kulonleges {
            sorok.push(KepernyovedoForras {
                kivalasztva: jelolt(&kulcs),
                kulcs: kulcs.into(),
                nev: album.nev.clone(),
                db: album.db,
            });
        }
    }
    if kepek_db > 0 {
        sorok.push(KepernyovedoForras {
            kivalasztva: jelolt(KIJELOLT_FORRAS),
            kulcs: KIJELOLT_FORRAS.into(),
            nev: "Kijelölt képek".into(),
            db: i32::try_from(kepek_db).unwrap_or(i32::MAX),
        });
    }
    sorok
}
