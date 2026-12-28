//! A diavetítés alatti csillagozás és forgatás háttérírása (.picasa.ini, #987).
//!
//! A dia `forgatas` mezője csak a még ki nem írt forgatás: a sikeres írás a tárolt képpontokba
//! kerül, az újradekódolt kép pedig az ini-ből kapja. Függő írás alatt a kép nem dekódolható,
//! a korábban kért dekódolás válasza pedig elavult.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;

use slint::ComponentHandle;

use super::DiavetitesKezelo;
use crate::diavetites::forgatott_pixelek;
use crate::felulet::csoportos_szerkesztes_felulet::jelek;
use crate::munkasok::Eredmeny;
use crate::{AppWindow, HibasavAllapot};

pub(super) enum IrasKeres {
    Csillag {
        ut: PathBuf,
    },
    Forgatas {
        ut: PathBuf,
        delta: i32,
        generacio: u64,
    },
}

/// A vetítés írásainak eseményei a főablak eredménycsatornáján.
pub(crate) enum IrasEredmeny {
    /// A rács csillaga a lemezírás előtt átváltott: a változott sorok frissítendők.
    RacsCsillag {
        ut: PathBuf,
        csillag: bool,
        sorok: Vec<usize>,
    },
    CsillagKesz {
        ut: PathBuf,
        eredmeny: Result<bool, IrasHiba>,
    },
    /// `Ok(None)`: a fájlhoz nem íródott forgatás (videó).
    ForgatasKesz {
        ut: PathBuf,
        delta: i32,
        generacio: u64,
        eredmeny: Result<Option<i32>, IrasHiba>,
    },
}

pub(crate) struct IrasHiba {
    mappa_letezik: bool,
    uzenet: String,
}

impl IrasHiba {
    fn uj(ut: &Path, uzenet: String) -> Self {
        Self {
            mappa_letezik: ut.parent().is_some_and(Path::is_dir),
            uzenet,
        }
    }

    /// Eltűnt mappánál csak napló, különben hibasáv.
    fn jelez(&self, app: &AppWindow) {
        if self.mappa_letezik {
            app.global::<HibasavAllapot>()
                .set_szoveg(self.uzenet.as_str().into());
        } else {
            crate::naplo(&format!("diavetítés írása: {}", self.uzenet));
        }
    }
}

/// Egy kép függő forgatásírásai.
#[derive(Default)]
struct ForgatasAllas {
    /// Minden kért forgatás lépteti; a korábban kért dekódolás ettől elavul.
    korszak: u64,
    fuggoben: u32,
}

/// Egy kép függő csillagírásai.
struct CsillagAllas {
    /// Az utolsó ismert lemezállapot: hibánál ide áll vissza, nem az épp látotthoz képest vált.
    lemez: bool,
    fuggoben: u32,
}

pub(super) struct HatterIro {
    ki: Option<Sender<IrasKeres>>,
    szal: Option<JoinHandle<()>>,
    inditasi_hiba: Option<String>,
    /// A vetítések között is megmarad: az írás a bezárás után is futhat.
    forgatasok: HashMap<PathBuf, ForgatasAllas>,
    csillagok: HashMap<PathBuf, CsillagAllas>,
}

impl Drop for HatterIro {
    fn drop(&mut self) {
        drop(self.ki.take());
        if let Some(szal) = self.szal.take() {
            if szal.join().is_err() {
                crate::naplo("a diavetítés írószála hibával állt le");
            }
        }
    }
}

impl HatterIro {
    pub(super) fn uj(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<IrasKeres>();
        let szal = std::thread::Builder::new()
            .name("diavetites-iras".into())
            .spawn(move || {
                for keres in be {
                    let valasz = vegrehajt(keres);
                    let _ = eredmeny_ki.send(Eredmeny::DiavetitesIras(valasz));
                }
            });
        let (szal, inditasi_hiba) = match szal {
            Ok(szal) => (Some(szal), None),
            Err(hiba) => (None, Some(hiba.to_string())),
        };
        Self {
            ki: Some(ki),
            szal,
            inditasi_hiba,
            forgatasok: HashMap::new(),
            csillagok: HashMap::new(),
        }
    }

    pub(super) fn kuld(&mut self, keres: IrasKeres) -> Result<(), String> {
        let forgatott = match &keres {
            IrasKeres::Forgatas { ut, .. } => Some(ut.clone()),
            IrasKeres::Csillag { .. } => None,
        };
        if self.ki.as_ref().is_none_or(|ki| ki.send(keres).is_err()) {
            let ok = self.inditasi_hiba.as_deref().unwrap_or("leállt");
            return Err(format!("A diavetítés írószála nem fut: {ok}"));
        }
        if let Some(ut) = forgatott {
            let allas = self.forgatasok.entry(ut).or_default();
            allas.korszak += 1;
            allas.fuggoben += 1;
        }
        Ok(())
    }

    pub(super) fn forgatas_fuggoben(&self, ut: &Path) -> bool {
        self.forgatasok
            .get(ut)
            .is_some_and(|allas| allas.fuggoben > 0)
    }

    pub(super) fn korszak(&self, ut: &Path) -> u64 {
        self.forgatasok.get(ut).map_or(0, |allas| allas.korszak)
    }

    /// Elküldött csillagírás; `lemez` az átváltás előtti állapot.
    pub(super) fn csillag_indul(&mut self, ut: &Path, lemez: bool) {
        let allas = self
            .csillagok
            .entry(ut.to_path_buf())
            .or_insert(CsillagAllas { lemez, fuggoben: 0 });
        if allas.fuggoben == 0 {
            allas.lemez = lemez;
        }
        allas.fuggoben += 1;
    }

    /// Egy csillagírás lezárása; `kiirt` hibánál üres. Az utolsó függő írás után az ismert
    /// lemezállapotot adja: hibánál erre áll vissza a kép, sikernél ehhez igazodik.
    fn csillag_lezar(&mut self, ut: &Path, kiirt: Option<bool>) -> Option<bool> {
        let allas = self.csillagok.get_mut(ut)?;
        allas.fuggoben = allas.fuggoben.saturating_sub(1);
        if let Some(csillag) = kiirt {
            allas.lemez = csillag;
        }
        (allas.fuggoben == 0).then_some(allas.lemez)
    }

    fn lezar(&mut self, ut: &Path) {
        if let Some(allas) = self.forgatasok.get_mut(ut) {
            allas.fuggoben = allas.fuggoben.saturating_sub(1);
        }
    }
}

fn vegrehajt(keres: IrasKeres) -> IrasEredmeny {
    match keres {
        IrasKeres::Csillag { ut } => {
            let eredmeny =
                jelek::egy_kep_csillag_valtas(&ut).map_err(|hiba| IrasHiba::uj(&ut, hiba));
            IrasEredmeny::CsillagKesz { ut, eredmeny }
        }
        IrasKeres::Forgatas {
            ut,
            delta,
            generacio,
        } => {
            let eredmeny =
                jelek::egy_kep_forgatasa(&ut, delta).map_err(|hiba| IrasHiba::uj(&ut, hiba));
            IrasEredmeny::ForgatasKesz {
                ut,
                delta,
                generacio,
                eredmeny,
            }
        }
    }
}

#[cfg(test)]
impl DiavetitesKezelo {
    /// Vár-e még forgatásírás a válaszára.
    pub(crate) fn forgatas_irasa_folyamatban(&self) -> bool {
        self.iro.forgatasok.values().any(|allas| allas.fuggoben > 0)
    }
}

impl DiavetitesKezelo {
    /// A rács csillagának átváltása; a változott sorokat (a mappafejlécet is) a főablak frissíti.
    pub(super) fn csillag_atvaltas(&mut self, ut: &Path) {
        let csillag = !self.csillag_most(ut);
        self.csillag_beallit(ut, csillag);
    }

    pub(super) fn csillag_most(&self, ut: &Path) -> bool {
        self.allapot
            .try_borrow()
            .is_ok_and(|allapot| allapot.csillag_e(ut))
    }

    fn csillag_beallit(&mut self, ut: &Path, csillag: bool) {
        let Ok(mut allapot) = self.allapot.try_borrow_mut() else {
            return;
        };
        let terkep = HashMap::from([(ut.to_path_buf(), csillag)]);
        let sorok = jelek::csillagok_atvezetese(&mut allapot, &terkep);
        drop(allapot);
        let _ = self
            .eredmeny_ki
            .send(Eredmeny::DiavetitesIras(IrasEredmeny::RacsCsillag {
                ut: ut.to_path_buf(),
                csillag,
                sorok,
            }));
    }

    /// Az írószál válasza; hibánál az a dia áll vissza, amelyiknek az írása elbukott.
    pub(crate) fn iras_megjott(&mut self, app: &AppWindow, valasz: &IrasEredmeny) {
        match valasz {
            IrasEredmeny::RacsCsillag { .. } => return,
            IrasEredmeny::CsillagKesz { ut, eredmeny } => {
                let lemez = self.iro.csillag_lezar(ut, eredmeny.as_ref().ok().copied());
                let kovetendo = match eredmeny {
                    Ok(_) => true,
                    Err(hiba) => {
                        hiba.jelez(app);
                        hiba.mappa_letezik
                    }
                };
                // egy késve érkező régi beolvasás közben elállíthatta a látott csillagot
                if let Some(csillag) = lemez.filter(|_| kovetendo) {
                    if self.csillag_most(ut) != csillag {
                        self.csillag_beallit(ut, csillag);
                    }
                }
            }
            IrasEredmeny::ForgatasKesz {
                ut,
                delta,
                generacio,
                eredmeny,
            } => {
                self.iro.lezar(ut);
                let visszaveendo = match eredmeny {
                    Ok(Some(_)) => {
                        self.forgatast_beeget(ut, *delta);
                        true
                    }
                    // a videó nézeti forgatása nem íródik ki, a vetítésben marad
                    Ok(None) => false,
                    // eltűnt mappánál is marad a nézeti forgatás
                    Err(hiba) => {
                        hiba.jelez(app);
                        hiba.mappa_letezik
                    }
                };
                // a korábbi vetítés forgatása a mostani diákban nincs benne
                if visszaveendo && *generacio == self.generacio {
                    self.modell.forgat_ut(ut, -delta);
                }
            }
        }
        if self.modell.nyitva() {
            self.felulet_szinkronizal(app, false);
        }
    }

    /// A kiírt forgatás a tárolt képpontokba kerül, mert a dia forgatása ezután már nem adja hozzá.
    fn forgatast_beeget(&mut self, ut: &Path, delta: i32) {
        let Some(kep) = self.kepek.get(ut) else {
            return;
        };
        let forgatott = forgatott_pixelek(kep, delta.rem_euclid(4) as u8);
        self.kepek.insert(ut.to_path_buf(), forgatott);
        self.kiadott.elavult(ut);
    }
}
