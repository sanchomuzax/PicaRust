//! A Vágás és Kiegyenesítés eszköz Slint-bekötése a képnézőben (#552).

use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::szerkeszto::{render_vagassal, Szerkeszto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::szerkeszto_vagas::{ini_arcok_olvasasa, vagas_javaslatok, VagasKeret};
use crate::{AppWindow, VagasAllapot, VagasJavaslat};
use image::RgbImage;
use slint::{ComponentHandle, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::Arc;

/// Frissíti a Vágás panel kijelölését és három automatikus javaslatát az aktuális képhez.
pub(super) fn vagas_allapot_szinkron(app: &AppWindow, szerkeszto: &Szerkeszto, arany: f64) {
    let vagas = app.global::<VagasAllapot>();
    vagas.set_lista_nyitva(false);
    vagas.set_tilt_ertek(0.0);
    if let Some(keret) = szerkeszto.hatalyos_keret() {
        vagas.set_sel_bal(keret.bal as f32);
        vagas.set_sel_felso(keret.felso as f32);
        vagas.set_sel_szel(keret.szelesseg() as f32);
        vagas.set_sel_mag(keret.magassag() as f32);
        vagas.set_sel_van(true);
    } else {
        vagas.set_sel_van(false);
        vagas.set_sel_bal(0.0);
        vagas.set_sel_felso(0.0);
        vagas.set_sel_szel(0.0);
        vagas.set_sel_mag(0.0);
    }
    if szerkeszto.aktiv_eszkoz() == "crop" {
        frissit_javaslatok(app, szerkeszto, arany);
    } else {
        vagas.set_javaslatok(Rc::new(VecModel::default()).into());
    }
}

pub(super) fn frissit_javaslatok(app: &AppWindow, szerkeszto: &Szerkeszto, arany: f64) {
    let Some(eredeti) = szerkeszto.eredeti() else {
        return;
    };
    let vagatlan = szerkeszto.vagatlan_lanc();
    let elonezet =
        render_vagassal(&eredeti, &vagatlan, None).unwrap_or_else(|_| (*eredeti).clone());
    let arcok = szerkeszto
        .foto_ut()
        .and_then(|ut| {
            let mappa = ut.parent()?;
            let fajlnev = ut.file_name()?.to_str()?;
            Some(ini_arcok_olvasasa(&mappa.join(".picasa.ini"), fajlnev))
        })
        .unwrap_or_default();
    let lista: Vec<VagasJavaslat> = vagas_javaslatok(&elonezet, &arcok, arany)
        .into_iter()
        .map(|k| VagasJavaslat {
            bal: k.bal as f32,
            felso: k.felso as f32,
            szelesseg: k.szelesseg() as f32,
            magassag: k.magassag() as f32,
        })
        .collect();
    app.global::<VagasAllapot>()
        .set_javaslatok(Rc::new(VecModel::from(lista)).into());
}

/// Kezeli a Vágás és Kiegyenesítés panel/eszközsáv eseményeit. `None` = nem ez a modul kezeli.
pub(super) fn esemeny_kezelese(
    app: &AppWindow,
    a: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Arc<RgbImage>,
    esemeny: (&str, f32),
) -> Option<bool> {
    let (muvelet, ertek) = esemeny;
    match muvelet {
        "crop-enter" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("crop");
            let vagatlan = sz.vagatlan_lanc();
            let verzio = sz.verzio();
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vagas_allapot_szinkron(app, &sz, 0.0);
            munkas.render(id, verzio, eredeti, vagatlan, None);
            Some(false)
        }
        "crop-cancel" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let lanc = sz.lanc().to_owned();
            let crop = sz.crop().map(str::to_owned);
            let verzio = sz.verzio();
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vagas_allapot_szinkron(app, &sz, 0.0);
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        "crop-reset" => {
            let mut sz = szerkeszto.borrow_mut();
            let mentes = sz.vagas_alaphelyzet();
            let vagatlan = sz.vagatlan_lanc();
            let verzio = sz.verzio();
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vagas_allapot_szinkron(app, &sz, 0.0);
            munkas.render(id, verzio, eredeti, vagatlan, None);
            if mentes {
                let lanc = sz.lanc().to_owned();
                let crop = sz.crop().map(str::to_owned);
                drop(sz);
                let foto = a.borrow().fotok.get(id).cloned();
                if let Some(foto) = foto {
                    let sorszam = a.borrow_mut().szerkesztes_mentese_kerve(
                        &foto.ut,
                        lanc.clone(),
                        crop.clone(),
                    );
                    munkas.mentes(id, &foto, sorszam, lanc, crop);
                }
            }
            Some(false)
        }
        "crop-empty" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let mentes = sz.vagas_ures_alkalmazasa();
            vagas_allapot_szinkron(app, &sz, 0.0);
            Some(mentes)
        }
        "tilt-enter" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("tilt");
            app.global::<VagasAllapot>().set_tilt_ertek(0.0);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            Some(false)
        }
        "tilt-preview" => {
            let sz = szerkeszto.borrow();
            let lanc = sz.tilt_elonezet(f64::from(ertek));
            let verzio = sz.verzio();
            let crop = sz.crop().map(str::to_owned);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        "tilt-apply" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let mentes = sz.tilt_veglegesitese(f64::from(ertek));
            if !mentes {
                let lanc = sz.lanc().to_owned();
                let crop = sz.crop().map(str::to_owned);
                let verzio = sz.verzio();
                app.set_szerkeszto_allapot(sz.feluleti_allapot());
                munkas.render(id, verzio, eredeti, lanc, crop);
            }
            Some(mentes)
        }
        "tilt-cancel" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let lanc = sz.lanc().to_owned();
            let crop = sz.crop().map(str::to_owned);
            let verzio = sz.verzio();
            app.global::<VagasAllapot>().set_tilt_ertek(0.0);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        _ => None,
    }
}

/// Beköti a Vágás panel és az Enter sorozat-vágás visszahívásait.
pub(super) fn bekot_vagas_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Eredmeny>,
    prioritas: &super::StatusPrioritas,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    szerkeszto_munkas: Option<SzerkesztoMunkas>,
) {
    let vagas = app.global::<VagasAllapot>();
    let (gyenge, a, sz, munkas, ki_klon, pr_klon) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas,
        ki.clone(),
        Rc::clone(prioritas),
    );
    vagas.on_elfogad(move |bal, felso, jobb, also, leptet| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(munkas) = munkas.as_ref() else {
            return;
        };
        let Some(id) = a.borrow().nezett else { return };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };
        let keret = VagasKeret {
            bal: f64::from(bal).clamp(0.0, 1.0),
            felso: f64::from(felso).clamp(0.0, 1.0),
            jobb: f64::from(jobb).clamp(0.0, 1.0),
            also: f64::from(also).clamp(0.0, 1.0),
        };
        let (eredeti, forras_meret, lanc, verzio, crop, mentes) = {
            let mut szerk = sz.borrow_mut();
            if szerk.kep_id() != Some(id) || szerk.foto_ut() != Some(foto.ut.as_path()) {
                return;
            }
            let Some(eredeti) = szerk.eredeti() else {
                return;
            };
            let forras_meret = szerk.forras_meret();
            let mentes = szerk.vagas_alkalmazasa(keret, forras_meret);
            if !leptet {
                szerk.set_aktiv_eszkoz("");
            }
            (
                eredeti,
                forras_meret,
                szerk.lanc().to_owned(),
                szerk.verzio(),
                szerk.crop().map(str::to_owned),
                mentes,
            )
        };
        let _ = forras_meret;
        if mentes {
            let sorszam =
                a.borrow_mut()
                    .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), crop.clone());
            munkas.mentes(id, &foto, sorszam, lanc.clone(), crop.clone());
        }
        if leptet {
            let kov = a.borrow().nezo_szomszed(1);
            if let Some(kov) = kov {
                super::megnyitas_frissitessel(&app, &a, kov, &ki_klon, &pr_klon, &sz);
                return;
            }
            sz.borrow_mut().set_aktiv_eszkoz("");
        }
        app.set_szerkeszto_allapot(sz.borrow().feluleti_allapot());
        vagas_allapot_szinkron(&app, &sz.borrow(), 0.0);
        munkas.render(id, verzio, eredeti, lanc, crop);
    });

    let (gyenge, sz_arany) = (app.as_weak(), Rc::clone(szerkeszto));
    vagas.on_arany_valtozott(move |arany| {
        let Some(app) = gyenge.upgrade() else { return };
        let sz = sz_arany.borrow();
        if sz.aktiv_eszkoz() == "crop" {
            frissit_javaslatok(&app, &sz, f64::from(arany));
        }
    });
}
