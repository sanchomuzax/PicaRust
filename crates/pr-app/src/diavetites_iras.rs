//! A diavetítés alatti csillagozás és forgatás háttérírása (.picasa.ini, #987).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use super::DiavetitesKezelo;
use crate::felulet::csoportos_szerkesztes_felulet::jelek;
use crate::munkasok::Eredmeny;
use crate::{AppWindow, HibasavAllapot};

pub(super) enum IrasKeres {
    Csillag { ut: PathBuf },
    Forgatas { ut: PathBuf, delta: i32 },
}

enum IrasValasz {
    CsillagHiba {
        ut: PathBuf,
        mappa_letezik: bool,
        hiba: String,
    },
    ForgatasHiba {
        ut: PathBuf,
        delta: i32,
        mappa_letezik: bool,
        hiba: String,
    },
}

pub(super) struct HatterIro {
    ki: Option<Sender<IrasKeres>>,
    szal: Option<JoinHandle<()>>,
    valasz_be: Receiver<IrasValasz>,
    _idozito: Timer,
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
        let (valasz_ki, valasz_be) = mpsc::channel::<IrasValasz>();
        let szal = std::thread::Builder::new()
            .name("diavetites-iras".into())
            .spawn(move || {
                for keres in be {
                    match keres {
                        IrasKeres::Csillag { ut } => match jelek::egy_kep_csillag_valtas(&ut) {
                            Ok(csillagos) => {
                                let _ = eredmeny_ki.send(Eredmeny::DiavetitesModositva(
                                    ut,
                                    None,
                                    Some(csillagos),
                                ));
                            }
                            Err(hiba) => {
                                let mappa_letezik =
                                    ut.parent().is_some_and(std::path::Path::is_dir);
                                let _ = valasz_ki.send(IrasValasz::CsillagHiba {
                                    ut,
                                    mappa_letezik,
                                    hiba,
                                });
                            }
                        },
                        IrasKeres::Forgatas { ut, delta } => {
                            match jelek::egy_kep_forgatasa(&ut, delta) {
                                Ok(lepes) => {
                                    let _ = eredmeny_ki.send(Eredmeny::DiavetitesModositva(
                                        ut,
                                        Some(lepes),
                                        None,
                                    ));
                                }
                                Err(hiba) => {
                                    let mappa_letezik =
                                        ut.parent().is_some_and(std::path::Path::is_dir);
                                    let _ = valasz_ki.send(IrasValasz::ForgatasHiba {
                                        ut,
                                        delta,
                                        mappa_letezik,
                                        hiba,
                                    });
                                }
                            }
                        }
                    }
                }
            })
            .ok();
        Self {
            ki: Some(ki),
            szal,
            valasz_be,
            _idozito: Timer::default(),
        }
    }

    pub(super) fn indit_idozitot(&self, kezelo: &Rc<RefCell<DiavetitesKezelo>>) {
        let gyenge = Rc::downgrade(kezelo);
        self._idozito
            .start(TimerMode::Repeated, Duration::from_millis(20), move || {
                let Some(kezelo) = gyenge.upgrade() else {
                    return;
                };
                let Ok(mut k) = kezelo.try_borrow_mut() else {
                    return;
                };
                k.iras_valaszok();
            });
    }

    pub(super) fn kuld(&self, keres: IrasKeres) {
        if let Some(ki) = &self.ki {
            let _ = ki.send(keres);
        }
    }
}

impl DiavetitesKezelo {
    pub(super) fn iras_valaszok(&mut self) {
        let mut hibak = Vec::new();
        while let Ok(valasz) = self.iro.valasz_be.try_recv() {
            hibak.push(valasz);
        }
        if hibak.is_empty() {
            return;
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        for valasz in hibak {
            match valasz {
                IrasValasz::CsillagHiba {
                    ut,
                    mappa_letezik,
                    hiba,
                } => {
                    Self::hibat_jelez(&app, mappa_letezik, &hiba);
                    if mappa_letezik {
                        if let Ok(mut allapot) = self.allapot.try_borrow_mut() {
                            allapot.csillag_kapcsol(&ut);
                        }
                        self.felulet_szinkronizal(&app, false);
                    }
                }
                IrasValasz::ForgatasHiba {
                    ut,
                    delta,
                    mappa_letezik,
                    hiba,
                } => {
                    Self::hibat_jelez(&app, mappa_letezik, &hiba);
                    if mappa_letezik && self.modell.aktualis_dia().is_some_and(|d| d.ut == ut) {
                        self.modell.forgat_aktualis(-delta);
                        self.aktualis_kep_frissit(&app);
                    }
                }
            }
        }
    }

    fn hibat_jelez(app: &AppWindow, mappa_letezik: bool, hiba: &str) {
        if mappa_letezik {
            app.global::<HibasavAllapot>().set_szoveg(hiba.into());
        } else {
            crate::naplo(&format!("diavetítés írása: {hiba}"));
        }
    }
}
