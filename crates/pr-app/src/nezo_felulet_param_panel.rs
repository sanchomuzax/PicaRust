//! A paraméteres effektek panelének állapota és eseményei.

use std::cell::RefCell;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::beallitas_tar::BeallitasIro;
use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, EffektAllapot, EffektParamAdat};

use super::szin_mru;
use super::MintaValasz;

pub(super) fn frissit_effekt_param_panel(app: &AppWindow, szerkeszto: &Szerkeszto) {
    let global = app.global::<EffektAllapot>();
    let aktiv = szerkeszto.effekt_piszkozat_aktiv();
    if !aktiv {
        if global.get_param_panel_felfuggesztve() {
            global.set_ful(0);
        }
        global.set_param_panel_felfuggesztve(false);
        global.set_param_pipetta_cel(-1);
    }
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
            szin: szin_mru::szin_hexbol(&param.szin),
            szin_hex: SharedString::from(param.szin),
        })
        .collect::<Vec<_>>();
    let azonos_panel =
        aktiv && global.get_param_panel_nyitva() && global.get_param_panel_kulcs() == kulcs;
    if aktiv && !azonos_panel {
        global.set_param_panel_felfuggesztve(false);
        global.set_param_pipetta_cel(-1);
    }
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

pub(crate) fn param_minta_erkezett(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
    valasz: MintaValasz,
    index: usize,
    iro: Option<&BeallitasIro>,
) {
    let (Some([voros, zold, kek]), Some(munkas)) = (valasz.minta, munkas) else {
        return;
    };
    let foto = {
        let allapot = allapot.borrow();
        if allapot.nezett != Some(valasz.id) {
            return;
        }
        let Some(foto) = allapot.fotok.get(valasz.id).cloned() else {
            return;
        };
        foto
    };
    if foto.ut != valasz.foto {
        return;
    }
    let hex = format!("#{voros:02x}{zold:02x}{kek:02x}");
    let (eredeti, lanc, verzio, crop) = {
        let mut szerkeszto = szerkeszto.borrow_mut();
        if szerkeszto.kep_id() != Some(valasz.id)
            || szerkeszto.foto_ut() != Some(foto.ut.as_path())
            || szerkeszto.minta_generacio() != valasz.generacio
        {
            return;
        }
        let Some(eredeti) = szerkeszto.elonezet() else {
            return;
        };
        let Some(lanc) = szerkeszto.effekt_piszkozat_szin(index, &hex) else {
            return;
        };
        (
            eredeti,
            lanc,
            szerkeszto.verzio(),
            szerkeszto.crop().map(str::to_owned),
        )
    };
    param_recent_szin(app, &hex, iro);
    frissit_effekt_param_panel(app, &szerkeszto.borrow());
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    munkas.render(valasz.id, verzio, eredeti, lanc, crop);
}

#[derive(Clone, Copy)]
pub(super) enum EffektParamEsemeny<'a> {
    Csuszka(usize, f64),
    Puck(f64, f64),
    Jelolo(usize, bool),
    Szin(usize, &'a str),
    Alkalmaz,
    Megse,
}

pub(super) fn effekt_param_esemeny(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
    esemeny: EffektParamEsemeny<'_>,
    iro: Option<&BeallitasIro>,
) {
    let Some(munkas) = munkas else {
        if !matches!(esemeny, EffektParamEsemeny::Megse) {
            return;
        }
        let mut szerkeszto = szerkeszto.borrow_mut();
        if szerkeszto.effekt_piszkozat_megse().is_some() {
            frissit_effekt_param_panel(app, &szerkeszto);
            app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        }
        return;
    };
    let Some(id) = allapot.borrow().nezett else {
        return;
    };
    let Some(foto) = allapot.borrow().fotok.get(id).cloned() else {
        return;
    };
    let eredmeny = {
        let mut szerkeszto = szerkeszto.borrow_mut();
        if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
            return;
        }
        let Some(eredeti) = szerkeszto.elonezet() else {
            return;
        };
        let (lanc, mentes) = match esemeny {
            EffektParamEsemeny::Csuszka(index, ertek) => {
                (szerkeszto.effekt_piszkozat_csuszka(index, ertek), false)
            }
            EffektParamEsemeny::Puck(x, y) => (szerkeszto.effekt_piszkozat_puck(x, y), false),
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
            EffektParamEsemeny::Megse => (szerkeszto.effekt_piszkozat_megse(), false),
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
    let osszevont_elonezet = matches!(
        esemeny,
        EffektParamEsemeny::Csuszka(..) | EffektParamEsemeny::Puck(..)
    );
    if let EffektParamEsemeny::Szin(_, szin) = esemeny {
        param_recent_szin(app, szin, iro);
    }
    frissit_effekt_param_panel(app, &szerkeszto.borrow());
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    if !osszevont_elonezet {
        munkas.render(id, verzio, eredeti, lanc.clone(), crop.clone());
    }
    if mentes {
        let sorba = app.global::<crate::AthelyezesAllapot>().get_mappa_mozog()
            && crate::felulet::csoportos_szerkesztes_felulet::mentes_sorba(
                foto.ut.clone(),
                lanc.clone(),
                crop.clone(),
            );
        if !sorba {
            let mentes_sorszam = allapot.borrow_mut().szerkesztes_mentese_kerve(
                &foto.ut,
                lanc.clone(),
                crop.clone(),
            );
            munkas.mentes(id, &foto, mentes_sorszam, lanc, crop);
        }
    }
}

pub(super) fn param_recent_szin(app: &AppWindow, hex: &str, iro: Option<&BeallitasIro>) {
    szin_mru::frissit(app, hex, iro);
}

/// A háttérben beolvasott öt MRU-színt állítja be a színválasztóknak.
pub(crate) fn param_recent_szin_beallit(app: &AppWindow, tarolt: &[Option<String>; 5]) {
    szin_mru::betolt(app, tarolt);
}
