//! A „Dátum és idő beállítása” párbeszéd és háttéríró vezérlője (#912).
//!
//! A PicasaPy `MainMenuBar.qml` (`onAdjustTimestampRequested`), `AdjustTimestampDialog.qml` és
//! `timestamp_controller.py` szerint dolgozik: kijelölés nélkül mappanézetben az aktív mappa
//! összes látható képét nyitja meg, nézőben a látott képet, egyébként a kijelölt képeket;
//! album-, kereső- és üres nézetben kijelölés nélkül nem nyílik.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_scan::Foto;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::felulet::Kezelo;
use crate::idobelyeg::{self, IdoParbeszed, Idopont, KepIdo, Mod};
use crate::idobelyeg_iras::{self, KotegEredmeny};
use crate::munkasok::AllapotAdatok;
use crate::{AppWindow, HibasavAllapot, IdobelyegAllapot, NaptarNap};

#[path = "idobelyeg_kiindulas.rs"]
mod kiindulas;
#[path = "idobelyeg_kilepes.rs"]
mod kilepes;

use kiindulas::KepForras;
pub(crate) use kilepes::IdobelyegLezaro;

enum Esemeny {
    /// Igaz értékkel csak a Tulajdonságok panel képe.
    NyitasKerelem(bool),
    Kiindulas {
        munkamenet: u64,
        kepek: Result<Vec<KepIdo>, String>,
    },
    Elonezet {
        munkamenet: u64,
        kep: pr_thumbs::belyegkep::Pixelek,
    },
    Kesz {
        munkamenet: u64,
        eredmeny: KotegEredmeny,
        adatok: Option<AllapotAdatok>,
        rendezesi_sorok: Option<Vec<MappaRendezesiSor>>,
    },
    /// Az író szál eredmény nélkül ért véget (nem indult el, vagy pánikolt).
    Megszakadt { munkamenet: u64 },
}

/// Az író szálé: ha eredményküldés nélkül dobódik el, jelez. Ez fedi a szál indítási hibáját
/// (a lezárás eldobódik) és a pánikot is.
struct Jelzo {
    ki: Sender<Esemeny>,
    munkamenet: u64,
    elkuldve: bool,
}

impl Jelzo {
    fn kesz(
        mut self,
        eredmeny: KotegEredmeny,
        adatok: Option<AllapotAdatok>,
        rendezesi_sorok: Option<Vec<MappaRendezesiSor>>,
    ) {
        self.elkuldve = true;
        let _ = self.ki.send(Esemeny::Kesz {
            munkamenet: self.munkamenet,
            eredmeny,
            adatok,
            rendezesi_sorok,
        });
    }
}

impl Drop for Jelzo {
    fn drop(&mut self) {
        if !self.elkuldve {
            let _ = self.ki.send(Esemeny::Megszakadt {
                munkamenet: self.munkamenet,
            });
        }
    }
}

/// A háttérszál hibája a próbákban.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TesztHiba {
    NemIndul,
    Panik,
}

#[derive(Default)]
struct Belso {
    nyitva: bool,
    halad: bool,
    munkamenet: u64,
    parbeszed: Option<IdoParbeszed>,
    kepek: Vec<KepIdo>,
    utak: HashMap<usize, PathBuf>,
    gyorstar: Option<PathBuf>,
    iro: kilepes::IroHely,
    #[cfg(test)]
    teszt_hiba: Option<TesztHiba>,
    /// A kiinduló időt olvasó szál erre vár.
    #[cfg(test)]
    teszt_olvasas: Option<Receiver<()>>,
    /// Az író szál minden kép előtt hívja a sorszámmal.
    #[cfg(test)]
    teszt_iras: Option<Box<dyn Fn(usize) + Send>>,
}

pub(crate) struct IdobelyegKezelo {
    belso: Rc<RefCell<Belso>>,
    utem_ki: Sender<Esemeny>,
    utem_be: Receiver<Esemeny>,
}

impl IdobelyegKezelo {
    pub(crate) fn uj(app: &AppWindow, gyorstar: Option<PathBuf>) -> Self {
        let belso = Rc::new(RefCell::new(Belso {
            gyorstar,
            ..Belso::default()
        }));
        let (utem_ki, utem_be) = mpsc::channel();
        bekot_visszahivasok(app, &belso, &utem_ki);
        Self {
            belso,
            utem_ki,
            utem_be,
        }
    }

    pub(crate) fn gyorstar_beallit(&self, gyorstar: Option<PathBuf>) {
        self.belso.borrow_mut().gyorstar = gyorstar;
    }

    /// A kilépéskor eldobandó őr, amely megvárja a futó dátumírást.
    pub(crate) fn lezaro(&self) -> IdobelyegLezaro {
        IdobelyegLezaro(Rc::clone(&self.belso.borrow().iro))
    }

    #[cfg(test)]
    pub(crate) fn teszt_hiba_beallit(&self, hiba: TesztHiba) {
        self.belso.borrow_mut().teszt_hiba = Some(hiba);
    }

    #[cfg(test)]
    pub(crate) fn teszt_olvasas_visszatart(&self, engedely: Receiver<()>) {
        self.belso.borrow_mut().teszt_olvasas = Some(engedely);
    }

    #[cfg(test)]
    pub(crate) fn teszt_iras_horog(&self, horog: Box<dyn Fn(usize) + Send>) {
        self.belso.borrow_mut().teszt_iras = Some(horog);
    }
}

/// A még be nem töltött előnézet a rácséval azonos, szerkesztett bélyegkép (a PicasaPy
/// `image://thumbs` képe is a szerkesztéseket mutatja).
fn elonezet_keszit(
    foto: &Foto,
    gyorstar: Option<&Path>,
) -> Result<pr_thumbs::belyegkep::Pixelek, String> {
    let Some(gyorstar) = gyorstar else {
        return pr_thumbs::belyegkep::dekodol_tajolva(&foto.ut, 256).map(Into::into);
    };
    let szerkesztes = crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&foto.ut);
    crate::belyeg_szerkesztes::belyegkep_szerkesztve(foto, gyorstar, &szerkesztes, crate::naplo)
}

/// Az időmező szövege; a felület az elutasított szerkesztés után ehhez tér vissza.
fn ido_szoveg_beallit(g: &IdobelyegAllapot, szoveg: String) {
    g.set_elfogadott_ido(szoveg.as_str().into());
    g.set_uj_ido_szoveg(szoveg.into());
}

/// A naptár hónapcíme a futó PicasaPy szerint: a QML `Qt.formatDate(…, "MMMM yyyy")` hívása a
/// magyar felületen is angol hónapnevet ad (`referencia/picasapy-idobelyeg/dialog_calendar.png`).
fn honapcim(honap_szam: i32) -> String {
    const HONAPOK: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let nev = usize::try_from(honap_szam.rem_euclid(12))
        .ok()
        .and_then(|hely| HONAPOK.get(hely))
        .copied()
        .unwrap_or_default();
    format!("{nev} {}", honap_szam.div_euclid(12))
}

fn bekot_visszahivasok(app: &AppWindow, belso: &Rc<RefCell<Belso>>, utem_ki: &Sender<Esemeny>) {
    let f = app.global::<IdobelyegAllapot>();
    f.set_windows_rendszer(cfg!(windows));

    let ki = utem_ki.clone();
    f.on_nyitas_kerve(move |panel_kepe| {
        let _ = ki.send(Esemeny::NyitasKerelem(panel_kepe));
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    f.on_naptar_nyit(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let g = app.global::<IdobelyegAllapot>();
        if let Some(p) = &b.borrow().parbeszed {
            let (ev, ho) = p.naptar_honapja();
            g.set_naptar_honap(ev * 12 + i32::from(ho) - 1);
            g.set_naptar_valasztott(p.uj_datum().into());
        }
        g.set_naptar_nyitva(true);
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    f.on_naptar_lapoz(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let mut guard = b.borrow_mut();
        let Some(p) = guard.parbeszed.take() else {
            return;
        };
        let uj = p.with_naptar_lepes(irany);
        let (ev, ho) = uj.naptar_honapja();
        guard.parbeszed = Some(uj);
        app.global::<IdobelyegAllapot>()
            .set_naptar_honap(ev * 12 + i32::from(ho) - 1);
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    f.on_naptar_valaszt(move |mezo| {
        let Some(app) = gyenge.upgrade() else { return };
        let mut guard = b.borrow_mut();
        let Some(p) = guard.parbeszed.take() else {
            return;
        };
        let cella = p
            .naptar_cellai()
            .iter()
            .position(|c| c.engedelyezett && c.nap.szoveg() == mezo.as_str());
        let uj = cella.map_or(p.clone(), |idx| p.with_naptar_cella(idx));
        let uj_datum = uj.uj_datum();
        guard.parbeszed = Some(uj);
        let g = app.global::<IdobelyegAllapot>();
        g.set_uj_datum(uj_datum.clone().into());
        g.set_naptar_valasztott(uj_datum.into());
        g.set_naptar_nyitva(false);
    });

    f.on_naptar_cim(|honap_szam| honapcim(honap_szam).into());
    f.on_ido_elfogadhato(|szoveg| idobelyeg::ido_eleje(&szoveg));

    let b = Rc::clone(belso);
    f.on_naptar_napok(move |honap_szam, valasztott| {
        if let Some(p) = &b.borrow().parbeszed {
            let (ev, ho) = p.naptar_honapja();
            if ev * 12 + i32::from(ho) - 1 == honap_szam {
                let napok: Vec<NaptarNap> = p
                    .naptar_cellai()
                    .into_iter()
                    .map(|c| {
                        let iso = c.nap.szoveg();
                        NaptarNap {
                            szam: c.nap.nap().to_string().into(),
                            valasztott: valasztott.as_str() == iso.as_str(),
                            mezo: iso.into(),
                            sajat: c.engedelyezett,
                        }
                    })
                    .collect();
                return ModelRc::new(VecModel::from(napok));
            }
        }
        let napok: Vec<NaptarNap> = crate::athelyezes::naptar::racs(honap_szam)
            .into_iter()
            .map(|nap| NaptarNap {
                szam: nap.nap.to_string().into(),
                valasztott: valasztott.as_str() == nap.iso.as_str(),
                mezo: nap.iso.into(),
                sajat: nap.sajat_honap,
            })
            .collect();
        ModelRc::new(VecModel::from(napok))
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    f.on_ido_lepes(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let g = app.global::<IdobelyegAllapot>();
        let aktualis = g.get_uj_ido_szoveg().to_string();
        let mut guard = b.borrow_mut();
        let Some(p) = guard.parbeszed.take() else {
            return;
        };
        let uj = p.with_ido_szoveg(&aktualis).with_ido_lepes(irany);
        let szoveg = uj.uj_ido();
        guard.parbeszed = Some(uj);
        ido_szoveg_beallit(&g, szoveg);
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    f.on_ido_rogzit(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let g = app.global::<IdobelyegAllapot>();
        let aktualis = g.get_uj_ido_szoveg().to_string();
        let mut guard = b.borrow_mut();
        let Some(p) = guard.parbeszed.take() else {
            return;
        };
        // érvényes szöveg rögzül, a hibás helyére a korábbi érték áll vissza
        let uj = p.with_ido_szoveg(&aktualis);
        ido_szoveg_beallit(&g, uj.uj_ido());
        guard.parbeszed = Some(uj);
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    f.on_megse(move || {
        let mut guard = b.borrow_mut();
        guard.nyitva = false;
        guard.parbeszed = None;
        if let Some(app) = gyenge.upgrade() {
            let g = app.global::<IdobelyegAllapot>();
            g.set_naptar_nyitva(false);
            g.set_nyitva(false);
        }
    });

    let gyenge = app.as_weak();
    let b = Rc::clone(belso);
    let ki = utem_ki.clone();
    f.on_elfogad(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let g = app.global::<IdobelyegAllapot>();
        let uj_datum = g.get_uj_datum().to_string();
        let beirt_ido = g.get_uj_ido_szoveg().to_string();
        let eltolas_mod = g.get_eltolas_mod();

        let (feladatok, jelzo, gy) = {
            let mut guard = b.borrow_mut();
            if guard.halad {
                return;
            }
            let Some(p) = guard.parbeszed.take() else {
                return;
            };
            // hibás időszövegnél a korábbi érvényes érték marad (PicasaPy `valueFromText`)
            let uj_ido = p.with_ido_szoveg(&beirt_ido).uj_ido();
            let modja = if eltolas_mod {
                Mod::Eltolas
            } else {
                Mod::Azonos
            };
            let jelenlegi = format!("{} {}", p.jelenlegi_datum(), p.jelenlegi_ido());
            let uj_szoveg = format!("{uj_datum} {uj_ido}");
            let eredmeny = idobelyeg::uj_idok(&guard.kepek, &jelenlegi, &uj_szoveg, modja);
            guard.nyitva = false;
            g.set_naptar_nyitva(false);
            g.set_nyitva(false);
            let lista = match eredmeny {
                Ok(lista) => lista,
                Err(hiba) => {
                    app.global::<HibasavAllapot>()
                        .set_szoveg(hiba.to_string().into());
                    return;
                }
            };
            let feladatok: Vec<(PathBuf, Idopont)> = lista
                .into_iter()
                .filter_map(|elem| guard.utak.get(&elem.sor).map(|ut| (ut.clone(), elem.ido)))
                .collect();
            if feladatok.is_empty() {
                return;
            }
            guard.halad = true;
            guard.munkamenet = guard.munkamenet.wrapping_add(1);
            let jelzo = Jelzo {
                ki: ki.clone(),
                munkamenet: guard.munkamenet,
                elkuldve: false,
            };
            (feladatok, jelzo, guard.gyorstar.clone())
        };

        g.set_halad(true);
        #[cfg(test)]
        let (teszt_hiba, teszt_iras) = {
            let mut guard = b.borrow_mut();
            (guard.teszt_hiba.take(), guard.teszt_iras.take())
        };
        let leallas = Arc::new(AtomicBool::new(false));
        let kilepes_jel = Arc::clone(&leallas);
        let iras = move || {
            #[cfg(test)]
            if teszt_hiba == Some(TesztHiba::Panik) {
                std::panic::resume_unwind(Box::new("próbapánik"));
            }
            let eredmeny = idobelyeg_iras::koteg_iras(&feladatok, gy.as_deref(), |_sorszam, _| {
                // kilépéskor új kép már nem kezdődik
                let megall = kilepes_jel.load(Ordering::SeqCst);
                #[cfg(test)]
                if let Some(horog) = teszt_iras.as_ref().filter(|_| !megall) {
                    horog(_sorszam);
                }
                !megall
            });
            let (adatok, rendezesi_sorok) = if let Some(gy_ut) = gy.as_deref() {
                if eredmeny.frissitesek.is_empty() || kilepes_jel.load(Ordering::SeqCst) {
                    (None, None)
                } else {
                    let index_ut = gy_ut.join(crate::munkasok::INDEX_FAJL);
                    let _sor = crate::index_sor::sorra_var(&index_ut);
                    match pr_index::Index::megnyit(&index_ut) {
                        Ok(index) => (
                            index.allapot_adatok().ok().map(|v| {
                                v.into_iter()
                                    .map(|(ut, a)| (ut.into_os_string(), a))
                                    .collect()
                            }),
                            // a rejtett mappa sora is kell, különben a dátuma is elveszne
                            // a sorok cseréjekor (#1112)
                            index.mappa_rendezesi_sorok(true).ok(),
                        ),
                        Err(_) => (None, None),
                    }
                }
            } else {
                (None, None)
            };
            jelzo.kesz(eredmeny, adatok, rendezesi_sorok);
        };
        #[cfg(test)]
        if teszt_hiba == Some(TesztHiba::NemIndul) {
            drop(iras);
            return;
        }
        // indítási hibánál a lezárás eldobódik, a `Jelzo` szól
        match std::thread::Builder::new()
            .name("picarust-idobelyeg".to_owned())
            .spawn(iras)
        {
            Ok(szal) => {
                *b.borrow().iro.borrow_mut() = Some(kilepes::IroSzal { szal, leallas });
            }
            Err(hiba) => crate::naplo(&format!("az időbélyeg-író szál nem indult el: {hiba}")),
        }
    });
}

impl Kezelo {
    /// A „Dátum és idő beállítása…” menüpont feldolgozása. A Tulajdonságok panelről indítva
    /// egyedül a panelen látott képre nyílik (PicasaPy `MainRightDrawer.qml`: `openTimestamp([row])`).
    pub(super) fn idobelyeg_nyitas(&mut self, app: &AppWindow, panel_kepe: bool) {
        self.idobelyeg.gyorstar_beallit(self.gyorstar.clone());
        {
            let guard = self.idobelyeg.belso.borrow();
            if guard.nyitva || guard.halad {
                return;
            }
        }
        let allapot = self.allapot.borrow();
        let mut sorok: Vec<usize> = if panel_kepe {
            crate::tulajdonsag_felulet::cel_id(app, &allapot)
                .into_iter()
                .collect()
        } else if app.get_nezo_nyitva() {
            allapot.nezo_horgony().into_iter().collect()
        } else {
            let mut valasztott = self.kijeloles.kijelolt().to_vec();
            valasztott.sort_unstable();
            valasztott.retain(|&id| allapot.foto_helye(id).is_some());
            if valasztott.is_empty() {
                let (album_aktiv, aktiv_mappa) = {
                    let oldalsav = self.oldalsav_kezelo.borrow();
                    (
                        oldalsav.albumok.aktiv_e(),
                        oldalsav.modell.aktiv_ut().map(PathBuf::from),
                    )
                };
                // a függő keresés vagy szűrő a PicasaPy-ban már szűrt nézet: ott sem nyílik
                if !album_aktiv && !allapot.szurt() && !self.kereses.borrow().szuro_aktiv() {
                    if let Some(mappa_ut) = aktiv_mappa {
                        valasztott = (0..allapot.fotok.len())
                            .filter(|&id| {
                                allapot.foto_helye(id).is_some()
                                    && allapot.fotok[id].ut.parent() == Some(Path::new(&mappa_ut))
                            })
                            .collect();
                    }
                }
            }
            valasztott
        };
        if sorok.is_empty() {
            return;
        }
        sorok.sort_unstable();
        sorok.dedup();

        let forrasok: Vec<KepForras> = sorok
            .into_iter()
            .filter_map(|sor| {
                let foto = allapot.fotok.get(sor)?;
                let adat = allapot.felirat_adatok().get(foto.ut.as_os_str());
                Some(KepForras::uj(sor, foto.clone(), adat))
            })
            .collect();
        // a sorok rendezettek: az előnézet és a kiinduló idő az első képé
        let Some((elso_sor, elso_foto)) = forrasok.first().map(|f| (f.sor, f.foto.clone())) else {
            return;
        };
        let elonezet_cache = allapot.belyegkep_cache(elso_sor);
        drop(allapot);

        let cim = if forrasok.len() > 1 {
            format!("Fotó dátumának módosítása - {} elem.", forrasok.len())
        } else {
            "Fotó dátumának módosítása".to_owned()
        };
        let munkamenet = {
            let mut guard = self.idobelyeg.belso.borrow_mut();
            guard.nyitva = true;
            guard.munkamenet = guard.munkamenet.wrapping_add(1);
            guard.parbeszed = None;
            guard.kepek = Vec::new();
            guard.utak = forrasok
                .iter()
                .map(|f| (f.sor, f.foto.ut.clone()))
                .collect();
            guard.munkamenet
        };

        let g = app.global::<IdobelyegAllapot>();
        g.set_cim(cim.into());
        g.set_elonezet(elonezet_cache.clone().unwrap_or_default());
        g.set_jelenlegi_datum("".into());
        g.set_jelenlegi_ido("".into());
        g.set_uj_datum("".into());
        ido_szoveg_beallit(&g, String::new());
        g.set_eltolas_mod(true);
        g.set_naptar_nyitva(false);
        g.set_adat_var(true);
        // az előző ablakban lenyomva maradt szóköz itt már nem hat
        g.invoke_szokoz_nullaz();
        g.set_nyitva(true);

        if elonezet_cache.is_none() {
            let ki = self.idobelyeg.utem_ki.clone();
            let gyorstar = self.gyorstar.clone();
            let _ = std::thread::Builder::new()
                .name("picarust-idobelyeg-elonezet".to_owned())
                .spawn(move || {
                    if let Ok(kep) = elonezet_keszit(&elso_foto, gyorstar.as_deref()) {
                        let _ = ki.send(Esemeny::Elonezet { munkamenet, kep });
                    }
                });
        }

        match kiindulas::indexbol(&forrasok) {
            Some(kepek) => self.idobelyeg_kiindulas(app, Ok(kepek)),
            None => self.idobelyeg_kiindulas_hatterben(app, forrasok, munkamenet),
        }
    }

    /// Az index-adat nélküli képek idejét a háttérszál olvassa; addig az OK letiltva marad.
    fn idobelyeg_kiindulas_hatterben(
        &mut self,
        app: &AppWindow,
        forrasok: Vec<KepForras>,
        munkamenet: u64,
    ) {
        let ki = self.idobelyeg.utem_ki.clone();
        #[cfg(test)]
        let engedely = self.idobelyeg.belso.borrow_mut().teszt_olvasas.take();
        let inditas = std::thread::Builder::new()
            .name("picarust-idobelyeg-kiindulas".to_owned())
            .spawn(move || {
                #[cfg(test)]
                if let Some(engedely) = engedely {
                    let _ = engedely.recv();
                }
                let kepek = std::panic::catch_unwind(|| kiindulas::fajlbol(&forrasok))
                    .unwrap_or_else(|_| Err("A fotók dátumának beolvasása megszakadt.".to_owned()));
                let _ = ki.send(Esemeny::Kiindulas { munkamenet, kepek });
            });
        if let Err(hiba) = inditas {
            let hiba = format!("A fotók dátumának beolvasása nem indult el: {hiba}");
            self.idobelyeg_kiindulas(app, Err(hiba));
        }
    }

    /// A megjött kiinduló idők a mezőkbe; hibánál a párbeszéd bezár, és semmi nem íródik.
    fn idobelyeg_kiindulas(&mut self, app: &AppWindow, kepek: Result<Vec<KepIdo>, String>) {
        let parbeszed = kepek.and_then(|kepek| {
            IdoParbeszed::nyit(kepek.clone())
                .map(|parbeszed| (parbeszed, kepek))
                .map_err(|hiba| hiba.to_string())
        });
        let g = app.global::<IdobelyegAllapot>();
        let mut guard = self.idobelyeg.belso.borrow_mut();
        let (parbeszed, kepek) = match parbeszed {
            Ok(par) => par,
            Err(hiba) => {
                guard.nyitva = false;
                g.set_nyitva(false);
                app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                return;
            }
        };
        let (ev, ho) = parbeszed.naptar_honapja();
        let uj_datum = parbeszed.uj_datum();
        g.set_jelenlegi_datum(parbeszed.jelenlegi_datum().into());
        g.set_jelenlegi_ido(parbeszed.jelenlegi_ido().into());
        g.set_uj_datum(uj_datum.as_str().into());
        ido_szoveg_beallit(&g, parbeszed.uj_ido());
        g.set_naptar_honap(ev * 12 + i32::from(ho) - 1);
        g.set_naptar_valasztott(uj_datum.into());
        g.set_adat_var(false);
        guard.parbeszed = Some(parbeszed);
        guard.kepek = kepek;
    }

    pub(super) fn idobelyeg_utem(&mut self, app: &AppWindow) {
        let mut esemenyek = Vec::new();
        while let Ok(e) = self.idobelyeg.utem_be.try_recv() {
            esemenyek.push(e);
        }
        for esemeny in esemenyek {
            match esemeny {
                Esemeny::NyitasKerelem(panel_kepe) => self.idobelyeg_nyitas(app, panel_kepe),
                Esemeny::Kiindulas { munkamenet, kepek } => {
                    let aktualis = {
                        let guard = self.idobelyeg.belso.borrow();
                        guard.nyitva && guard.munkamenet == munkamenet
                    };
                    if aktualis {
                        self.idobelyeg_kiindulas(app, kepek);
                    }
                }
                Esemeny::Megszakadt { munkamenet } => {
                    let mut guard = self.idobelyeg.belso.borrow_mut();
                    if guard.munkamenet == munkamenet {
                        guard.halad = false;
                        app.global::<IdobelyegAllapot>().set_halad(false);
                        app.global::<HibasavAllapot>()
                            .set_szoveg("A fotók dátumának beállítása megszakadt.".into());
                    }
                }
                Esemeny::Elonezet { munkamenet, kep } => {
                    let guard = self.idobelyeg.belso.borrow();
                    if guard.nyitva && guard.munkamenet == munkamenet {
                        app.global::<IdobelyegAllapot>()
                            .set_elonezet(crate::racsmodell::kep_slintbe(&kep));
                    }
                }
                Esemeny::Kesz {
                    munkamenet,
                    eredmeny,
                    adatok,
                    rendezesi_sorok,
                } => {
                    {
                        let mut guard = self.idobelyeg.belso.borrow_mut();
                        if guard.munkamenet == munkamenet {
                            guard.halad = false;
                        }
                    }
                    app.global::<IdobelyegAllapot>().set_halad(false);
                    if !eredmeny.hibak.is_empty() {
                        app.global::<HibasavAllapot>()
                            .set_szoveg(eredmeny.hibak.join("\n").into());
                    }
                    if !eredmeny.frissitesek.is_empty() {
                        let meretek: HashMap<&Path, u64> = eredmeny
                            .frissitesek
                            .iter()
                            .filter_map(|f| f.uj_meret.map(|m| (f.ut.as_path(), m)))
                            .collect();
                        if !meretek.is_empty() {
                            let mut a = self.allapot.borrow_mut();
                            for foto in &mut a.fotok {
                                if let Some(&m) = meretek.get(foto.ut.as_path()) {
                                    foto.meret = m;
                                }
                            }
                        }
                        if let Some(sorok) = rendezesi_sorok {
                            // a rács is rendeződik az új dátum szerint (#1112)
                            self.nezet_adat_es_racs(app, sorok);
                        }
                        if let Some(adatok) = adatok {
                            self.allapot_adatok_erkeztek(app, Some(adatok), 0);
                        } else {
                            // Gyorstár nélküli tesztállapotban is frissítsük a memóriabeli adatokat
                            let a = self.allapot.borrow();
                            let mut adatok = a.felirat_adatok().clone();
                            for f in &eredmeny.frissitesek {
                                let entry =
                                    adatok.entry(f.ut.as_os_str().to_os_string()).or_default();
                                entry.felveteli_ido = Some(f.taken_at.clone());
                                if let Some(m) = f.uj_meret {
                                    entry.meret = m;
                                }
                            }
                            drop(a);
                            self.allapot_adatok_erkeztek(app, Some(adatok), 0);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "idobelyeg_felulet_tesztek.rs"]
mod tesztek;
