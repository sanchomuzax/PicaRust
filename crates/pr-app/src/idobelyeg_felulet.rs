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
use std::sync::mpsc::{self, Receiver, Sender};

use pr_index::mappa_rendezes::MappaRendezesiSor;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::exportalas::metaadat::helyi_eltolas;
use crate::felulet::Kezelo;
use crate::idobelyeg::{self, IdoParbeszed, Idopont, KepIdo, Mod, NaptariNap};
use crate::idobelyeg_iras::{self, KotegEredmeny};
use crate::munkasok::AllapotAdatok;
use crate::{AppWindow, HibasavAllapot, IdobelyegAllapot, NaptarNap};

enum Esemeny {
    NyitasKerelem,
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
    Megszakadt {
        munkamenet: u64,
    },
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
    #[cfg(test)]
    teszt_hiba: Option<TesztHiba>,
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

    #[cfg(test)]
    pub(crate) fn teszt_hiba_beallit(&self, hiba: TesztHiba) {
        self.belso.borrow_mut().teszt_hiba = Some(hiba);
    }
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

    let ki = utem_ki.clone();
    f.on_nyitas_kerve(move || {
        let _ = ki.send(Esemeny::NyitasKerelem);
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
        g.set_uj_ido_szoveg(szoveg.into());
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
        g.set_uj_ido_szoveg(uj.uj_ido().into());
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
        let teszt_hiba = b.borrow_mut().teszt_hiba.take();
        let iras = move || {
            #[cfg(test)]
            if teszt_hiba == Some(TesztHiba::Panik) {
                std::panic::resume_unwind(Box::new("próbapánik"));
            }
            let eredmeny = idobelyeg_iras::koteg_iras(&feladatok, gy.as_deref(), |_, _| {});
            let (adatok, rendezesi_sorok) = if let Some(gy_ut) = gy.as_deref() {
                if eredmeny.frissitesek.is_empty() {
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
                            index.mappa_rendezesi_sorok(false).ok(),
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
        if let Err(hiba) = std::thread::Builder::new()
            .name("picarust-idobelyeg".to_owned())
            .spawn(iras)
        {
            crate::naplo(&format!("az időbélyeg-író szál nem indult el: {hiba}"));
        }
    });
}

fn helyi_idopont_ns(mtime_ns: i128) -> Option<Idopont> {
    let mp = i64::try_from(mtime_ns.div_euclid(1_000_000_000)).ok()?;
    let mikro = u32::try_from(mtime_ns.rem_euclid(1_000_000_000) / 1000).ok()?;
    idobelyeg_iras::idopont_masodpercbol(mp.checked_add(helyi_eltolas(mp))?, mikro)
}

impl Kezelo {
    /// A „Dátum és idő beállítása…” menüpont feldolgozása.
    pub(super) fn idobelyeg_nyitas(&mut self, app: &AppWindow) {
        self.idobelyeg.gyorstar_beallit(self.gyorstar.clone());
        {
            let guard = self.idobelyeg.belso.borrow();
            if guard.nyitva || guard.halad {
                return;
            }
        }
        let allapot = self.allapot.borrow();
        let mut sorok: Vec<usize> = if app.get_nezo_nyitva() {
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
                if !album_aktiv && !allapot.szurt() {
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

        let mut kepek = Vec::with_capacity(sorok.len());
        let mut utak = HashMap::with_capacity(sorok.len());
        for sor in sorok {
            let Some(foto) = allapot.fotok.get(sor) else {
                continue;
            };
            let adat = allapot.felirat_adatok().get(foto.ut.as_os_str());
            let felvetel = adat.and_then(|a| a.felveteli_ido.clone());
            let fajlido = adat
                .and_then(|a| a.fajl_ido.as_deref())
                .and_then(Idopont::elemez)
                .or_else(|| helyi_idopont_ns(foto.mtime_ns))
                .or_else(|| NaptariNap::uj(1970, 1, 1).and_then(|n| Idopont::uj(n, 0, 0, 0, 0)));
            let Some(fajlido) = fajlido else {
                continue;
            };
            utak.insert(sor, foto.ut.clone());
            kepek.push(KepIdo {
                sor,
                felvetel,
                fajlido,
            });
        }
        let parbeszed = match IdoParbeszed::nyit(kepek.clone()) {
            Ok(p) => p,
            Err(hiba) => {
                app.global::<HibasavAllapot>()
                    .set_szoveg(hiba.to_string().into());
                return;
            }
        };
        let elso_sor = parbeszed.elonezeti_sor();
        let elso_ut = utak.get(&elso_sor).cloned();
        let elonezet_cache = allapot.belyegkep_cache(elso_sor);
        drop(allapot);

        let cim = if kepek.len() > 1 {
            format!("Fotó dátumának módosítása - {} elem.", kepek.len())
        } else {
            "Fotó dátumának módosítása".to_owned()
        };
        let (ev, ho) = parbeszed.naptar_honapja();
        let jelenlegi_datum = parbeszed.jelenlegi_datum();
        let jelenlegi_ido = parbeszed.jelenlegi_ido();
        let uj_datum = parbeszed.uj_datum();
        let uj_ido = parbeszed.uj_ido();

        let munkamenet = {
            let mut guard = self.idobelyeg.belso.borrow_mut();
            guard.nyitva = true;
            guard.munkamenet = guard.munkamenet.wrapping_add(1);
            guard.parbeszed = Some(parbeszed);
            guard.kepek = kepek;
            guard.utak = utak;
            guard.munkamenet
        };

        let g = app.global::<IdobelyegAllapot>();
        g.set_cim(cim.into());
        g.set_elonezet(elonezet_cache.clone().unwrap_or_default());
        g.set_jelenlegi_datum(jelenlegi_datum.into());
        g.set_jelenlegi_ido(jelenlegi_ido.into());
        g.set_uj_datum(uj_datum.clone().into());
        g.set_uj_ido_szoveg(uj_ido.into());
        g.set_eltolas_mod(true);
        g.set_naptar_nyitva(false);
        g.set_naptar_honap(ev * 12 + i32::from(ho) - 1);
        g.set_naptar_valasztott(uj_datum.into());
        g.set_nyitva(true);

        if elonezet_cache.is_none() {
            if let Some(ut) = elso_ut {
                let ki = self.idobelyeg.utem_ki.clone();
                let _ = std::thread::Builder::new()
                    .name("picarust-idobelyeg-elonezet".to_owned())
                    .spawn(move || {
                        if let Ok(kep) = pr_thumbs::belyegkep::dekodol_tajolva(&ut, 256) {
                            let _ = ki.send(Esemeny::Elonezet {
                                munkamenet,
                                kep: kep.into(),
                            });
                        }
                    });
            }
        }
    }

    pub(super) fn idobelyeg_utem(&mut self, app: &AppWindow) {
        let mut esemenyek = Vec::new();
        while let Ok(e) = self.idobelyeg.utem_be.try_recv() {
            esemenyek.push(e);
        }
        for esemeny in esemenyek {
            match esemeny {
                Esemeny::NyitasKerelem => self.idobelyeg_nyitas(app),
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
                            self.oldalsav_kezelo
                                .borrow_mut()
                                .alkalmaz_nezet_adat(app, sorok);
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
