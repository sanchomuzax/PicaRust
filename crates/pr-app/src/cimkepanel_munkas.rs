//! A címkék fájl- és INI-írása, valamint a kijelölés mappáinak írhatóságvizsgálata.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};

use crate::cimkepanel::{self, CimkeTarolasiTerv, KepCimkeAdat, KepCimkeValtozas};
use crate::munkasok::Eredmeny;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CimkeForras {
    pub sor: usize,
    pub ut: PathBuf,
    pub cimkek: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum CimkeMuvelet {
    Hozzaadas(String),
    Eltavolitas(String),
}

pub(crate) enum CimkeKeres {
    Frissites {
        azonosito: u64,
        kepek: Vec<CimkeForras>,
    },
    Mentes {
        azonosito: u64,
        kepek: Vec<CimkeForras>,
        muvelet: CimkeMuvelet,
    },
}

pub(crate) enum CimkeValasz {
    Frissites {
        azonosito: u64,
        kepek: Vec<KepCimkeAdat>,
    },
    Mentes {
        azonosito: u64,
        mentettek: Vec<(PathBuf, Vec<String>)>,
        hiba: Option<String>,
    },
}

/// A címkemunkás egyetlen szálon olvas és ír, az eredményeket a fő felület eredménysorára küldi.
#[derive(Clone)]
pub(crate) struct CimkeMunkas {
    ki: Sender<CimkeKeres>,
}

impl CimkeMunkas {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<CimkeKeres>();
        let inditas = std::thread::Builder::new()
            .name("picarust-cimkek".to_owned())
            .spawn(move || {
                while let Ok(keres) = be.recv() {
                    let valasz = match keres {
                        CimkeKeres::Frissites { azonosito, kepek } => CimkeValasz::Frissites {
                            azonosito,
                            kepek: kepek
                                .iter()
                                .map(|kep| kep_adat(kep, mappa_irhato(&kep.ut)))
                                .collect(),
                        },
                        CimkeKeres::Mentes {
                            azonosito,
                            kepek,
                            muvelet,
                        } => mentes(azonosito, &kepek, muvelet),
                    };
                    let _ = eredmeny_ki.send(Eredmeny::CimkePanel(valasz));
                }
            });
        if let Err(hiba) = inditas {
            crate::naplo(&format!("a címkemunkás szál nem indult el: {hiba}"));
        }
        Self { ki }
    }

    pub(crate) fn kuld(&self, keres: CimkeKeres) {
        let _ = self.ki.send(keres);
    }
}

fn kep_adat(forras: &CimkeForras, irhato: bool) -> KepCimkeAdat {
    KepCimkeAdat::uj(
        forras.sor,
        forras
            .ut
            .file_name()
            .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned())
            .as_str(),
        forras
            .ut
            .parent()
            .map_or_else(String::new, |ut| ut.to_string_lossy().into_owned())
            .as_str(),
        forras.cimkek.as_deref(),
        irhato,
    )
}

fn mappa_irhato(foto: &std::path::Path) -> bool {
    foto.parent()
        .and_then(|mappa| fs::metadata(mappa).ok())
        .is_some_and(|meta| !meta.permissions().readonly())
}

fn mentes(azonosito: u64, forrasok: &[CimkeForras], muvelet: CimkeMuvelet) -> CimkeValasz {
    let adatok: Vec<KepCimkeAdat> = forrasok
        .iter()
        .map(|kep| kep_adat(kep, mappa_irhato(&kep.ut)))
        .collect();
    let terv = match muvelet {
        CimkeMuvelet::Hozzaadas(beirt) => cimkepanel::beirt_hozzaadas_terve(&adatok, &beirt),
        CimkeMuvelet::Eltavolitas(cimke) => cimkepanel::eltavolitas_terve(&adatok, &cimke),
    };
    let mut mentettek = Vec::new();
    let mut hibak = Vec::new();
    for valtozas in terv.valtozasok {
        let Some(forras) = forrasok.iter().find(|kep| kep.sor == valtozas.sor) else {
            continue;
        };
        match kep_mentese(forras, &valtozas) {
            Ok(()) => mentettek.push((forras.ut.clone(), valtozas.utana)),
            Err(hiba) => hibak.push(format!("{}: {hiba}", forras.ut.display())),
        }
    }
    CimkeValasz::Mentes {
        azonosito,
        mentettek,
        hiba: (!hibak.is_empty()).then(|| hibak.join("\n")),
    }
}

fn kep_mentese(forras: &CimkeForras, valtozas: &KepCimkeValtozas) -> Result<(), String> {
    let iptc_sikerult = match &valtozas.tarolas {
        CimkeTarolasiTerv::JpegIptcElso { iptc_cimkek, .. } => {
            crate::kepalairas_mentes::cimkek_iptcbe_mentese(&forras.ut, iptc_cimkek)
                .unwrap_or(false)
        }
        CimkeTarolasiTerv::Ini { .. } => false,
    };
    let backuphash = crate::szerkeszto::aktualis_backuphash().map_err(|hiba| hiba.to_string())?;
    let ini = forras
        .ut
        .parent()
        .ok_or_else(|| "a képnek nincs szülőmappája".to_owned())?
        .join(".picasa.ini");
    let nev = forras
        .ut
        .file_name()
        .ok_or_else(|| "a képnek nincs fájlneve".to_owned())?
        .to_string_lossy();
    pr_ini::iras::dokumentum_frissit(&ini, true, |dokumentum| {
        let dokumentum = match valtozas.ini_modositas(iptc_sikerult) {
            Some(Some(ertek)) => dokumentum.ertek_beallitva(&nev, "keywords", ertek)?,
            Some(None) => dokumentum.kulcs_torolve(&nev, "keywords")?,
            None => dokumentum.clone(),
        };
        dokumentum.ertek_beallitva(&nev, "backuphash", &backuphash)
    })
    .map_err(|hiba| hiba.to_string())?;
    Ok(())
}
