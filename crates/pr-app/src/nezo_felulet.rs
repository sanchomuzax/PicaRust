//! A néző (nagy nézet) eseménykezelőinek bekötése: megnyitás, lapozás és bezárás (#391).
//! A megnyitás és a lapozás után az állapotsor azonnal a néző sorát írja.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use slint::{Color, ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};

use super::allapotsor::{self, StatusPrioritas};
use super::racs_felulet::{self, FeluletiEsemeny};
use super::Kezelo;
use crate::munkasok::{Eredmeny, Foto};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{naplo, AppWindow, EffektAllapot, EffektParamAdat, HibasavAllapot};

#[path = "finomhangolas_felulet.rs"]
mod finomhangolas;
pub(super) use finomhangolas::{minta_erkezett, MintaValasz};

impl Kezelo {
    pub(crate) fn nyiss_nezot(&self, app: &AppWindow, id: usize) -> bool {
        megnyitas_frissitessel(
            app,
            &self.allapot,
            id,
            &self.eredmeny_ki,
            &self.sav.prioritas(),
            &self.szerkeszto,
        )
    }

    pub(crate) fn varj_nagy_kepre(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        loop {
            let maradek = veg.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a megnyitott nagy kép betöltése időtúllépéssel leállt".to_string());
            }
            let eredmeny = self
                .be
                .recv_timeout(maradek)
                .map_err(|h| format!("a megnyitott nagy kép nem érkezett meg: {h}"))?;
            let nagy_erkezett = matches!(eredmeny, Eredmeny::Nagy { .. });
            self.egy_eredmeny(app, eredmeny);
            self.kepernyokep_utem(app);
            if nagy_erkezett {
                return Ok(());
            }
        }
    }
}

/// Előkészíti a szerkesztő állapotát és háttérmunkását az ablak indulásakor.
pub(super) fn indit_szerkesztot(
    app: &AppWindow,
    eredmeny_ki: &Sender<Eredmeny>,
) -> (Rc<RefCell<Szerkeszto>>, Option<SzerkesztoMunkas>) {
    let szerkeszto = Rc::new(RefCell::new(Szerkeszto::default()));
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    let munkas = Some(SzerkesztoMunkas::indit(eredmeny_ki.clone()));
    (szerkeszto, munkas)
}

/// Feldolgozza a nézőhöz és a szerkesztőhöz tartozó háttéreredményeket; a többit visszaadja.
pub(super) fn feldolgoz_eredmenyt(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    eredmeny: Eredmeny,
) -> Option<Eredmeny> {
    match eredmeny {
        Eredmeny::Nagy {
            id,
            megnyitas_sorszam,
            foto,
            kep,
            lanc,
            crop,
            filters_hiba,
            eredeti,
        } => {
            let allapot = allapot.borrow();
            if let Some(aktualis_id) = allapot.nezett.filter(|&aktualis_id| {
                allapot.fotok.get(aktualis_id) == Some(&foto)
                    && allapot.nagy_kep_sorszam() == megnyitas_sorszam
            }) {
                if aktualis_id != id {
                    naplo(&format!(
                        "nagy kép sorszáma mappaváltozás miatt eltolódott: {id} -> {aktualis_id}"
                    ));
                }
                if let Some(hiba) = filters_hiba {
                    app.global::<HibasavAllapot>()
                        .set_szoveg(format!("Szerkesztési lánc olvasási hiba: {hiba}").into());
                }
                if let Some(eredeti) = eredeti {
                    szerkeszto.borrow_mut().kep_betoltve_vagassal(
                        aktualis_id,
                        lanc,
                        crop,
                        Some(foto.ut.clone()),
                        eredeti,
                    );
                    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
                }
                if let Some(kep) = kep {
                    app.set_nezo_kep(kep_slintbe(&kep));
                }
            }
            None
        }
        Eredmeny::SzerkesztoKep { id, verzio, kep } => {
            if szerkeszto.borrow().eredmeny_ervenyes(id, verzio) {
                match kep {
                    Ok(kep) => {
                        szerkeszto.borrow_mut().kep_kirajzolva(verzio);
                        app.set_nezo_kep(kep_slintbe(&kep));
                    }
                    Err(hiba) => app
                        .global::<HibasavAllapot>()
                        .set_szoveg(format!("Szerkesztési előnézet: {hiba}").into()),
                }
            }
            None
        }
        Eredmeny::SzerkesztoMentes {
            id,
            foto,
            mentes_sorszam,
            ini,
            eredmeny,
        } => {
            allapot.borrow_mut().szerkesztes_mentese_befejezodott(
                &foto,
                mentes_sorszam,
                eredmeny.is_ok(),
            );
            if let Err(hiba) = eredmeny {
                naplo(&format!("{id}. kép szerkesztési mentési hiba: {hiba}"));
                app.global::<HibasavAllapot>()
                    .set_szoveg(format!("{}: {hiba}", ini.display()).into());
            }
            None
        }
        Eredmeny::EffektCsempe(csempe) => {
            crate::effekt_csempek::erkezett(app, &szerkeszto.borrow(), csempe);
            None
        }
        mas => Some(mas),
    }
}

fn szin_hexbol(hex: &str) -> Color {
    let hex = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if hex.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&hex[0..2], 16),
            u8::from_str_radix(&hex[2..4], 16),
            u8::from_str_radix(&hex[4..6], 16),
        ) {
            return Color::from_rgb_u8(r, g, b);
        }
    }
    Color::from_rgb_u8(255, 255, 255)
}

fn frissit_effekt_param_panel(app: &AppWindow, szerkeszto: &Szerkeszto) {
    let global = app.global::<EffektAllapot>();
    let aktiv = szerkeszto.effekt_piszkozat_aktiv();
    let kulcs = szerkeszto
        .effekt_piszkozat_kulcs()
        .map_or_else(SharedString::default, SharedString::from);
    let sorok = szerkeszto
        .effekt_piszkozat_parameterei()
        .into_iter()
        .map(|param| EffektParamAdat {
            kulcs: SharedString::from(param.kulcs),
            felirat: SharedString::from(param.felirat),
            fajta: SharedString::from(match param.fajta {
                crate::effekt_parameterek::Fajta::Csuszka => "csuszka",
                crate::effekt_parameterek::Fajta::Jelolo => "jelolo",
                crate::effekt_parameterek::Fajta::Szin => "szin",
                crate::effekt_parameterek::Fajta::Puck => "puck",
            }),
            minimum: param.minimum as f32,
            maximum: param.maximum as f32,
            lepes: param.lepes as f32,
            ertek: param.szam as f32,
            jelolo: param.jelolo,
            szin: szin_hexbol(&param.szin),
            szin_hex: SharedString::from(param.szin),
        })
        .collect::<Vec<_>>();
    let azonos_panel = aktiv
        && global.get_param_panel_nyitva()
        && global.get_param_panel_kulcs() == kulcs;
    let mut frissitve_helyben = false;
    if azonos_panel {
        let modell = global.get_parameterek();
        if modell.row_count() == sorok.len() {
            for (index, sor) in sorok.iter().enumerate() {
                modell.set_row_data(index, sor.clone());
            }
            frissitve_helyben = true;
        }
    }
    global.set_param_panel_nyitva(aktiv);
    if !frissitve_helyben {
        global.set_param_szinvalaszto_nyitva(false);
        global.set_param_panel_kulcs(kulcs);
        global.set_param_panel_cim(
            szerkeszto
                .effekt_piszkozat_nev()
                .map_or_else(SharedString::default, SharedString::from),
        );
        global.set_parameterek(ModelRc::new(VecModel::from(sorok)));
    }
}

#[derive(Clone, Copy)]
enum EffektParamEsemeny<'a> {
    Csuszka(usize, f64),
    Jelolo(usize, bool),
    Szin(usize, &'a str),
    Alkalmaz,
    Megse,
}

fn effekt_param_esemeny(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
    esemeny: EffektParamEsemeny<'_>,
) {
    let Some(munkas) = munkas else { return };
    let Some(id) = allapot.borrow().nezett else { return };
    let Some(foto) = allapot.borrow().fotok.get(id).cloned() else {
        return;
    };
    let eredmeny = {
        let mut szerkeszto = szerkeszto.borrow_mut();
        if szerkeszto.kep_id() != Some(id)
            || szerkeszto.foto_ut() != Some(foto.ut.as_path())
        {
            return;
        }
        let Some(eredeti) = szerkeszto.elonezet() else {
            return;
        };
        let (lanc, mentes) = match esemeny {
            EffektParamEsemeny::Csuszka(index, ertek) => (
                szerkeszto.effekt_piszkozat_csuszka(index, ertek),
                false,
            ),
            EffektParamEsemeny::Jelolo(index, ertek) => {
                (szerkeszto.effekt_piszkozat_jelolo(index, ertek), false)
            }
            EffektParamEsemeny::Szin(index, szin) => {
                (szerkeszto.effekt_piszkozat_szin(index, szin), false)
            }
            EffektParamEsemeny::Alkalmaz => (
                szerkeszto
                    .effekt_piszkozat_alkalmazasa()
                    .then(|| szerkeszto.lanc().to_owned()),
                true,
            ),
            EffektParamEsemeny::Megse => {
                (szerkeszto.effekt_piszkozat_megse(), false)
            }
        };
        let Some(lanc) = lanc else {
            return;
        };
        let crop = szerkeszto.crop().map(str::to_owned);
        Some((eredeti, lanc, szerkeszto.verzio(), crop, mentes))
    };
    let Some((eredeti, lanc, verzio, crop, mentes)) = eredmeny else {
        return;
    };
    frissit_effekt_param_panel(app, &szerkeszto.borrow());
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    munkas.render(id, verzio, eredeti, lanc.clone(), crop.clone());
    if mentes {
        let mentes_sorszam = allapot
            .borrow_mut()
            .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), crop.clone());
        munkas.mentes(id, &foto, mentes_sorszam, lanc, crop);
    }
}

/// Megnyitja a képet a nézőben, és ha sikerült, az állapotsort is azonnal frissíti.
fn megnyitas_frissitessel(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<Eredmeny>,
    prioritas: &StatusPrioritas,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
) -> bool {
    let megnyitotta = racs_felulet::kep_megnyitasa(app, allapot, id, ki);
    if megnyitotta {
        szerkeszto.borrow_mut().betoltes_kezdese(id);
        frissit_effekt_param_panel(app, &szerkeszto.borrow());
        app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
        allapotsor::esemenykori_frissites(app, &allapot.borrow(), prioritas, &[]);
    }
    megnyitotta
}

/// A kép megnyitása (kattintás), a lapozás (nyilak) és a bezárás (Esc) visszahívásai.
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Eredmeny>,
    felulet_ki: &Sender<FeluletiEsemeny>,
    prioritas: &StatusPrioritas,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    szerkeszto_munkas: Option<SzerkesztoMunkas>,
) {
    let (gyenge, a, nyitas_ki, nyitas_prioritas, nyitas_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        megnyitas_frissitessel(
            &app,
            &a,
            id as usize,
            &nyitas_ki,
            &nyitas_prioritas,
            &nyitas_szerkeszto,
        );
    });

    let (gyenge, a, lapozas_ki, lapozas_prioritas, lapozas_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_nezo_lapozas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(id) = a.borrow().nezo_szomszed(irany) else {
            return;
        };
        megnyitas_frissitessel(
            &app,
            &a,
            id,
            &lapozas_ki,
            &lapozas_prioritas,
            &lapozas_szerkeszto,
        );
    });

    let (gyenge, a, esc_ki, esc_prioritas, esc_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        felulet_ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let nezo_nyitva = app.get_nezo_nyitva();
        let nezet_id = a.borrow().nezett;
        // nyitott néző nélkül ez az Esc a könyvtárban: a kijelölést törli
        if nezo_nyitva {
            if let Some(id) = nezet_id {
                let _ = esc_ki.send(FeluletiEsemeny::KepKattintas(id, false, false));
            }
        } else {
            let _ = esc_ki.send(FeluletiEsemeny::KijelolesTorlese);
        }
        a.borrow_mut().nezett = None;
        app.set_nezo_nyitva(false);
        app.set_nezo_kep(Image::default());
        crate::effekt_csempek::alaphelyzet(&app);
        esc_szerkeszto.borrow_mut().uresre();
        frissit_effekt_param_panel(&app, &esc_szerkeszto.borrow());
        app.set_szerkeszto_allapot(esc_szerkeszto.borrow().feluleti_allapot());
        // a közben törölt kép nem kijelölhető, ilyenkor a rács összesítése jár a sávra
        let kijelolt: Vec<usize> = nezet_id
            .filter(|&id| id < a.borrow().fotok.len())
            .into_iter()
            .collect();
        allapotsor::esemenykori_frissites(&app, &a.borrow(), &esc_prioritas, &kijelolt);
    });

    let gyenge = app.as_weak();
    app.global::<EffektAllapot>()
        .on_valasztva(move |sorszam, shift| {
            let Some(app) = gyenge.upgrade() else { return };
            let muvelet = if shift { "effekt-shift" } else { "effekt" };
            app.invoke_szerkeszto_esemeny(muvelet.into(), sorszam as f32);
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_csuszka(move |index, ertek| {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(
                &app,
                &a,
                &ed,
                mw.as_ref(),
                EffektParamEsemeny::Csuszka(index as usize, f64::from(ertek)),
            );
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_jelolo(move |index, ertek| {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(
                &app,
                &a,
                &ed,
                mw.as_ref(),
                EffektParamEsemeny::Jelolo(index as usize, ertek),
            );
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_szin(move |index, szin| {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(
                &app,
                &a,
                &ed,
                mw.as_ref(),
                EffektParamEsemeny::Szin(index as usize, szin.as_str()),
            );
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_alkalmaz(move || {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(&app, &a, &ed, mw.as_ref(), EffektParamEsemeny::Alkalmaz);
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_megse(move || {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(&app, &a, &ed, mw.as_ref(), EffektParamEsemeny::Megse);
        });

    finomhangolas::bekot_pipettat(app, allapot, szerkeszto, szerkeszto_munkas.clone());

    let (gyenge, a, szerkeszto, munkas) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas,
    );
    app.on_szerkeszto_esemeny(move |muvelet, ertek| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(munkas) = munkas.as_ref() else {
            return;
        };
        let Some(id) = a.borrow().nezett else { return };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };

        let eredeti = {
            let mut szerkeszto = szerkeszto.borrow_mut();
            if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
                return;
            }
            let Some(eredeti) = szerkeszto.elonezet() else {
                return;
            };
            if muvelet == "fill-cancel" {
                let _ = szerkeszto.deritofeny_megszakitasa();
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if muvelet == "fill-close" {
                szerkeszto.deritofeny_latogatas_lezar();
                let _ = szerkeszto.effekt_piszkozat_megse();
                frissit_effekt_param_panel(&app, &szerkeszto);
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            // a Finomhangolás csúszkái húzás közben csak az előnézetet mozgatják (#551)
            if let Some(lanc) =
                szerkeszto.finom_elonezet_muvelettel(muvelet.as_str(), f64::from(ertek))
            {
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if muvelet == "finom-megszakit" {
                let _ = szerkeszto.finom_megszakitasa();
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            let mentes = match muvelet.as_str() {
                "enhance" | "autolight" | "autocolor" => {
                    szerkeszto.effekt_alkalmazasa(muvelet.as_str())
                }
                "fill-preview" => {
                    let lanc = szerkeszto.deritofeny_elonezet(f64::from(ertek));
                    elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                    return;
                }
                "fill-commit" => szerkeszto.deritofeny_veglegesitese(f64::from(ertek)),
                "finom-veglegesit" => szerkeszto.finom_veglegesitese(),
                "finom-szin-palca" => szerkeszto.finom_szin_palca(),
                "effekt" | "effekt-shift" => crate::effekt_csempek::kattintas(
                    &mut szerkeszto,
                    app.global::<EffektAllapot>().get_ful(),
                    ertek as i32,
                    muvelet == "effekt-shift",
                ),
                "undo" => {
                    let volt_piszkozat = szerkeszto.effekt_piszkozat_aktiv();
                    let kesz = szerkeszto.visszavonas();
                    if volt_piszkozat {
                        frissit_effekt_param_panel(&app, &szerkeszto);
                    }
                    kesz
                }
                "redo" => {
                    let volt_piszkozat = szerkeszto.effekt_piszkozat_aktiv();
                    let kesz = szerkeszto.ujra();
                    if volt_piszkozat {
                        frissit_effekt_param_panel(&app, &szerkeszto);
                    }
                    kesz
                }
                _ => false,
            };
            if szerkeszto.effekt_piszkozat_aktiv() {
                // a beállítópanel piszkozata csak előnézet, a lánc mentése az Alkalmazáskor jön (#550)
                let lanc = szerkeszto
                    .effekt_piszkozat_lanc()
                    .unwrap_or_else(|| szerkeszto.lanc().to_owned());
                frissit_effekt_param_panel(&app, &szerkeszto);
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if !mentes {
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                return;
            }
            eredeti
        };
        mentes_kuldese(&app, &a, &szerkeszto, munkas, id, &foto, eredeti);
    });
}

/// A húzás közbeni előnézet: új felületi állapot és kép-renderelés, a lánc mentése nélkül.
fn elonezet_kuldese(
    app: &AppWindow,
    szerkeszto: &Szerkeszto,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Elonezet,
    lanc: String,
) {
    let verzio = szerkeszto.verzio();
    let crop = szerkeszto.crop().map(str::to_owned);
    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
    munkas.render(id, verzio, eredeti, lanc, crop);
}

/// A megváltozott lánc megjelenítése és mentése: új felületi állapot, kép-renderelés és ini-írás.
fn mentes_kuldese(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    foto: &Foto,
    eredeti: Elonezet,
) {
    let (lanc, verzio, crop) = {
        let szerkeszto = szerkeszto.borrow();
        (
            szerkeszto.lanc().to_owned(),
            szerkeszto.verzio(),
            szerkeszto.crop().map(str::to_owned),
        )
    };
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    munkas.render(id, verzio, eredeti, lanc.clone(), crop.clone());
    let mentes_sorszam =
        allapot
            .borrow_mut()
            .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), crop.clone());
    munkas.mentes(id, foto, mentes_sorszam, lanc, crop);
}

#[cfg(test)]
#[path = "szerkeszto_felulet_tesztek.rs"]
mod felulet_tesztek;
