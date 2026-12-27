//! A #718 negyedik körének próbái: a néző parancsainak közös célképe, az átnevezett kép
//! azonossága, a kötegben törölt képek és a keresés újrafutása.
//!
//! A futó PicasaPy-ban mérve (elrejtett nézett kép): az F2 és az Áthelyezés a filmszalag
//! közepén álló képre hat, és az átnevezése után is a régi nagy kép marad.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::platform::{Key, WindowEvent};
use slint::SharedString;

use super::hatter::{nezett_ut, rejtett_nezett_kep, varj_nagy_kepre};
use super::*;
use crate::lemezen_megkeres::{Argumentumok, Indito, Parancssor, Platform, Varakozas};
use crate::lemezen_megkeres_felulet::{bekot_inditoval, Cel};
use crate::mentes_masolat::{bekot_mentovel, Mento, Valaszto};
use crate::{AthelyezesAllapot, AthelyezesLap, KepalairasAllapot, VagasAllapot};

/// A lemezen megmutatott parancsok argumentumai; valódi program nem indul.
#[derive(Default)]
struct Rogzito(Mutex<Vec<String>>);

impl Indito for Rogzito {
    fn indit(&self, parancs: &Parancssor) -> std::io::Result<Varakozas> {
        let sor = match &parancs.argumentumok {
            Argumentumok::Nyers(nyers) => nyers.to_string_lossy().into_owned(),
            Argumentumok::Lista(lista) => lista
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(" "),
        };
        self.0
            .lock()
            .map_err(|_| std::io::Error::other("mérgezett zár"))?
            .push(sor);
        Ok(Box::new(|| Ok(0)))
    }
}

/// A kék keretes cella azonosítója.
fn kek_keret(pad: &FelsosavProba) -> Option<i32> {
    let cellak = pad.proba.app.get_nezo_filmszalag();
    (0..cellak.row_count())
        .filter_map(|i| cellak.row_data(i))
        .find(|cella| cella.aktualis)
        .map(|cella| cella.id)
}

pub(super) fn gepel(pad: &FelsosavProba, szoveg: &str) {
    let ablak = pad.proba.app.window();
    for karakter in szoveg.chars() {
        let text = SharedString::from(karakter.to_string());
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }
}

/// A nézett kép átnevezése a párbeszédben, az OK gombbal; a fájlt a program nevezi át.
pub(super) fn atnevezes_a_parbeszedben(
    pad: &mut FelsosavProba,
    nev: &str,
    uj: &Path,
) -> Result<(), String> {
    pad.proba
        .app
        .global::<AthelyezesAllapot>()
        .invoke_atnevezes_kert();
    pad.proba.varj("az átnevező párbeszéd", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::Atnevezes
    })?;
    gepel(pad, nev);
    let vart = nev.to_owned();
    pad.proba.varj("az új név a mezőben", |proba| {
        let parbeszed = proba.app.global::<AthelyezesAllapot>();
        parbeszed.get_atnevezes_nev() == vart.as_str() && parbeszed.get_atnevezes_engedelyezett()
    })?;
    pad.proba.kattint(524.0, 407.0);
    pad.proba.varj("a lezárt átnevezés", |proba| {
        // az ablak már a munka indításakor bezár, a fájl pedig az eredmény előtt áll át
        uj.exists()
            && !proba.kezelo.atnevezes_fut()
            && proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::Nincs
    })
}

/// A háttérből érkező változás az átnevezésről: a fájl mérete és ideje a régi marad.
pub(super) fn atnevezes_erkezik(
    pad: &mut FelsosavProba,
    regi: &Path,
    uj: &Path,
) -> Result<(), String> {
    let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    let foto = mappak[0]
        .fotok
        .iter_mut()
        .find(|foto| foto.ut == regi)
        .ok_or("az átnevezett kép nincs a listában")?;
    foto.ut = uj.to_path_buf();
    mappak[0].fotok.sort_by(|a, b| a.ut.cmp(&b.ut));
    pad.proba.kezelo.valtozasok_erkeztek(
        &pad.proba.app,
        pr_scan::Valtozasok {
            megszunt_kepek: vec![regi.to_path_buf()],
            uj_kepek: vec![uj.to_path_buf()],
            ..Default::default()
        },
        mappak,
    );
    Ok(())
}

#[test]
fn atnevezes_utan_regi_utra_erkezo_valasz_torol_a_fuggo_szerkesztest() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-mentes-atnevezes-valasz")?;
        pad.kovetkezo(1)?;
        let regi = pad.fotok[1].ut.clone();
        let uj = regi.with_file_name("kep-1a.jpg");
        let sorszam = pad
            .proba
            .kezelo
            .allapot
            .borrow_mut()
            .szerkesztes_mentese_kerve(&regi, "crop=1".to_owned(), None);

        std::fs::rename(&regi, &uj).map_err(|hiba| hiba.to_string())?;
        atnevezes_erkezik(&mut pad, &regi, &uj)?;
        assert!(pad
            .proba
            .kezelo
            .allapot
            .borrow()
            .fuggoben_levo_szerkesztes(&uj)
            .is_some());

        pad.proba
            .kezelo
            .allapot
            .borrow_mut()
            .szerkesztes_mentese_befejezodott(sorszam, true);
        assert!(
            pad.proba
                .kezelo
                .allapot
                .borrow()
                .fuggoben_levo_szerkesztes(&uj)
                .is_none(),
            "a régi útra késve érkező sikeres válasz törölje az új név függő szerkesztését"
        );
        Ok(())
    })
}

#[test]
fn atnevezes_utan_regi_utra_erkezo_feliratmentes_az_uj_uthoz_ir() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-felirat-atnevezes-valasz")?;
        pad.kovetkezo(1)?;
        let regi = pad.fotok[1].ut.clone();
        let uj = regi.with_file_name("kep-1a.jpg");
        let keres = crate::kepalairas_mentes::Keres {
            sorszam: 718,
            ut: regi.clone(),
            ettol: pad.proba.kezelo.allapot.borrow().atnevezesek_szama(),
            szoveg: "atnevezes utan is megmarad".to_owned(),
        };

        std::fs::rename(&regi, &uj).map_err(|hiba| hiba.to_string())?;
        atnevezes_erkezik(&mut pad, &regi, &uj)?;
        crate::felulet::nezo_felulet::kepalairas::mentes_kesz(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
            crate::kepalairas_mentes::Mentve {
                keres,
                eredmeny: Ok(()),
                eltunt: true,
            },
        );

        let allapot = pad.proba.kezelo.allapot.borrow();
        assert_eq!(
            allapot.felirat_utja(&uj),
            "atnevezes utan is megmarad",
            "a válasz a képaláírást az átnevezett útvonal alatt frissítse"
        );
        assert_eq!(
            allapot.felirat_utja(&regi),
            "",
            "régi útvonalon ne maradjon felirat"
        );
        Ok(())
    })
}

/// Egy kötegben törlődő képek.
fn egyszerre_torlodnek(pad: &mut FelsosavProba, utak: &[PathBuf]) -> Result<(), String> {
    for ut in utak {
        std::fs::remove_file(ut).map_err(|hiba| hiba.to_string())?;
    }
    let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
    mappak[0].fotok.retain(|foto| !utak.contains(&foto.ut));
    pad.proba.kezelo.valtozasok_erkeztek(
        &pad.proba.app,
        pr_scan::Valtozasok {
            megszunt_kepek: utak.to_vec(),
            ..Default::default()
        },
        mappak,
    );
    Ok(())
}

#[test]
fn rejtett_nezett_kepnel_a_parancsok_a_sav_kozepen_allo_kepre_hatnak() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-parancsok")?;
        let nagy_kep = pad.fotok[2].ut.clone();
        let kozepso = pad.fotok[3].ut.clone();
        // az eredetibe mentéshez csak a sáv közepén álló képnek van mentendő szerkesztése
        std::fs::write(
            kozepso.with_file_name(".picasa.ini"),
            "[kep-3.jpg]\nfilters=sepia=1;\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        rejtett_nezett_kep(&mut pad)?;
        let mut hibak = Vec::new();

        // Átnevezés
        pad.proba
            .app
            .global::<AthelyezesAllapot>()
            .invoke_atnevezes_kert();
        pad.proba.varj("az átnevező párbeszéd", |proba| {
            proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::Atnevezes
        })?;
        let nev = pad
            .proba
            .app
            .global::<AthelyezesAllapot>()
            .get_atnevezes_nev();
        if nev != "kep-3" {
            hibak.push(format!("átnevezés: {nev}"));
        }
        pad.proba.billentyu(Key::Escape);
        pad.proba.varj("a párbeszéd bezárul", |proba| {
            proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::Nincs
        })?;

        // Keresés a lemezen
        let rogzito = Arc::new(Rogzito::default());
        let (felulet_ki, _felulet_be) = std::sync::mpsc::channel();
        let _lemez = bekot_inditoval(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
            Platform::MacOs,
            Arc::clone(&rogzito) as Arc<dyn Indito>,
            felulet_ki.clone(),
            None,
            (None, None),
        );
        pad.proba
            .app
            .global::<crate::MenuAllapot>()
            .invoke_lemezen_kerve(Cel::Kepek.azonosito().into());
        pad.proba.varj("a fájlkezelő parancsa", |_| {
            rogzito.0.lock().is_ok_and(|sorok| !sorok.is_empty())
        })?;
        let lemezen = rogzito.0.lock().map_err(|h| h.to_string())?.join(" ");
        if !lemezen.contains(&*kozepso.to_string_lossy()) {
            hibak.push(format!("keresés a lemezen: {lemezen}"));
        }

        // Mentés az eredeti képbe: csak a mentendő képnél kérdez rá
        let _mentes = crate::mentes_eredeti_felulet::bekot(
            &pad.proba.app,
            &pad.proba.kezelo.allapot,
            (None, pad.proba.kezelo.szerkeszto_munkas.clone(), felulet_ki),
        );
        pad.proba
            .app
            .global::<crate::MentesAllapot>()
            .invoke_kerve();
        if pad
            .proba
            .varj("a mentés kérdése", |proba| {
                proba.app.global::<crate::MentesAllapot>().get_parbeszed() != 0
            })
            .is_err()
        {
            hibak.push("mentés az eredetibe: nincs kérdés, másik kép a cél".into());
        }
        pad.proba
            .app
            .global::<crate::MentesAllapot>()
            .invoke_valasz(false, false);

        // Másolat mentése; az eredetibe mentés bekötése a sajátját adta, ezt írja felül
        let forrasok: Arc<Mutex<Vec<PathBuf>>> = Arc::default();
        let cel = Arc::clone(&forrasok);
        let mento: Mento = Arc::new(move |forras: &Path, _: Option<&Path>| {
            if let Ok(mut forrasok) = cel.lock() {
                forrasok.push(forras.to_path_buf());
            }
            Ok(forras.to_path_buf())
        });
        let valaszto: Valaszto = Arc::new(|_: &Path| Ok(None));
        let _masolat = bekot_mentovel(&pad.proba.app, &pad.proba.kezelo.allapot, valaszto, mento);
        pad.proba
            .app
            .global::<crate::MenuAllapot>()
            .invoke_mentes_kerve(false);
        pad.proba.varj("a másolat forrása", |_| {
            forrasok.lock().is_ok_and(|f| !f.is_empty())
        })?;
        let masolt = forrasok.lock().map_err(|h| h.to_string())?.clone();
        if masolt != [kozepso.clone()] {
            hibak.push(format!("másolat mentése: {masolt:?}"));
        }

        // Exportálás
        let mappa = pad._alap.0.join("export");
        pad.proba
            .app
            .global::<AthelyezesAllapot>()
            .invoke_export_kert();
        pad.proba.varj("az export párbeszéde", |proba| {
            proba.app.global::<AthelyezesAllapot>().get_export_nyitva()
        })?;
        let ablak = pad.proba.app.global::<AthelyezesAllapot>();
        ablak.set_export_hely(mappa.display().to_string().into());
        let nev = ablak.get_export_nev();
        ablak.invoke_export_valasz(1);
        let celmappa = mappa.join(nev.as_str());
        let (masik, vart) = (celmappa.join("kep-2.jpg"), celmappa.join("kep-3.jpg"));
        pad.proba
            .varj("az exportált fájl", |_| vart.exists() || masik.exists())?;
        if masik.exists() || !vart.exists() {
            hibak.push("exportálás: a nagy kép került ki".into());
        }

        assert!(hibak.is_empty(), "rossz célkép: {hibak:#?}");
        assert_eq!(
            nezett_ut(&pad.proba),
            Some(nagy_kep),
            "a nagy kép marad a rejtett",
        );
        Ok(())
    })
}

#[test]
fn rejtett_nezett_kepnel_a_kozepso_atnevezese_nem_valtja_a_nagy_kepet() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-kozepso-atnevezese")?;
        let nagy = rejtett_nezett_kep(&mut pad)?;
        let rejtett = pad.fotok[2].ut.clone();
        let regi = pad.fotok[3].ut.clone();
        let uj = regi.with_file_name("kep-3a.jpg");
        let sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();

        atnevezes_a_parbeszedben(&mut pad, "kep-3a", &uj)?;
        atnevezes_erkezik(&mut pad, &regi, &uj)?;
        pad.idofuttatas(Duration::from_millis(400));

        assert_eq!(nezett_ut(&pad.proba), Some(rejtett));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            sorszam,
            "a nagy kép ne töltődjön újra",
        );
        assert_eq!(nagy_kep_resz(&mut pad), nagy);
        assert_eq!(kek_keret(&pad), Some(3), "a sáv az átnevezett képen marad");
        Ok(())
    })
}

#[test]
fn a_nezoben_atnevezett_kepnel_a_felbehagyott_vagas_megmarad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-atnevezes-vagas")?;
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        pad.proba.varj("a Vágás megnyílik", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() == "crop"
        })?;
        {
            let vagas = pad.proba.app.global::<VagasAllapot>();
            vagas.set_sel_bal(0.2);
            vagas.set_sel_felso(0.2);
            vagas.set_sel_szel(0.5);
            vagas.set_sel_mag(0.5);
            vagas.set_sel_van(true);
        }
        let regi = pad.fotok[1].ut.clone();
        let uj = regi.with_file_name("kep-1a.jpg");
        let sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();

        atnevezes_a_parbeszedben(&mut pad, "kep-1a", &uj)?;
        atnevezes_erkezik(&mut pad, &regi, &uj)?;
        pad.idofuttatas(Duration::from_millis(400));

        assert_eq!(nezett_ut(&pad.proba), Some(uj.clone()));
        assert_eq!(
            pad.proba.app.get_nezo_cim(),
            uj.display().to_string().as_str()
        );
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            sorszam,
            "a nagy kép ne töltődjön újra",
        );
        let vagas = pad.proba.app.global::<VagasAllapot>();
        assert!(vagas.get_sel_van(), "a vágás kijelölése megmarad");
        assert_eq!(vagas.get_sel_szel(), 0.5);
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "crop",
        );
        assert_eq!(
            pad.proba.kezelo.szerkeszto.borrow().foto_ut(),
            Some(uj.as_path()),
            "a szerkesztő az új útvonalra ment",
        );
        Ok(())
    })
}

#[test]
fn a_hatterben_atnevezett_nezett_kep_fuggo_kepalairasa_az_uj_utra_kerul() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-atnevezes-kepalairas")?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, 680));
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        pad.proba.kattint(960.0, 564.0);
        gepel(&pad, "!");
        pad.idofuttatas(Duration::from_millis(100));
        assert!(pad.proba.app.global::<KepalairasAllapot>().get_modositva());

        let regi = pad.fotok[1].ut.clone();
        let uj = regi.with_file_name("kep-1a.jpg");
        std::fs::rename(&regi, &uj).map_err(|hiba| hiba.to_string())?;
        atnevezes_erkezik(&mut pad, &regi, &uj)?;
        pad.idofuttatas(Duration::from_millis(200));

        assert_eq!(nezett_ut(&pad.proba), Some(uj.clone()));
        let sav = pad.proba.app.global::<KepalairasAllapot>();
        assert_eq!(sav.get_szoveg(), "!", "a beírt szöveg megmarad");
        assert!(sav.get_modositva(), "a szöveg még függőben van");

        pad.proba.kattint(640.0, 300.0);
        pad.proba.varj("a felirat az átnevezett képbe kerül", |_| {
            std::fs::read(&uj)
                .ok()
                .and_then(|bajtok| pr_index::iptc::olvas(&bajtok).felirat)
                .as_deref()
                == Some("!")
        })?;
        assert!(!regi.exists(), "a régi néven nem keletkezik fájl");
        assert_eq!(
            pad.proba.app.global::<crate::HibasavAllapot>().get_szoveg(),
            ""
        );
        Ok(())
    })
}

#[test]
fn egy_kotegben_torolt_rejtett_es_nezett_kep_utan_a_nezo_egy_kepen_all() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-koteg-egy-kep")?;
        rejtve_es_latszik(&mut pad, &[0]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        menu.rejtett_kepek(&mut pad)?;

        let torlendok = [pad.fotok[0].ut.clone(), pad.fotok[1].ut.clone()];
        let kozepso = pad.fotok[2].ut.clone();
        egyszerre_torlodnek(&mut pad, &torlendok)?;
        pad.idofuttatas(Duration::from_millis(200));

        assert_eq!(nezett_ut(&pad.proba), Some(kozepso.clone()), "a nagy kép");
        assert_eq!(kek_keret(&pad), Some(0), "a kék keret és a sáv közepe");
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezo_celkep_ut(),
            Some(kozepso.clone()),
            "a parancsok célja",
        );
        varj_nagy_kepre(&mut pad, &kozepso)
    })
}

#[test]
fn egy_kotegben_torolt_rejtett_es_nezett_kep_utan_a_rejtett_jelzo_nem_ragad_be(
) -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-koteg-jelzo")?;
        rejtett_nezett_kep(&mut pad)?;
        let torlendok = [pad.fotok[2].ut.clone(), pad.fotok[3].ut.clone()];
        let utolso = pad.fotok[4].ut.clone();
        egyszerre_torlodnek(&mut pad, &torlendok)?;
        pad.idofuttatas(Duration::from_millis(200));

        assert_eq!(nezett_ut(&pad.proba), Some(utolso.clone()));
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezo_rejtett_hely(), None);
        varj_nagy_kepre(&mut pad, &utolso)
    })
}

/// A PicasaPy a modell újratöltése után a sáv közepén álló képet azonosító szerint keresi meg,
/// és ha a sorszáma eltolódott, a nagy kép is arra vált (`viewerPhotoAnchor`).
#[test]
fn a_kereses_ujrafutasa_a_horgony_szabalyat_koveti() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-kereses-ujrafut")?;
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        varj_szerkesztot(&mut pad)?;
        let nagy = nagy_kep_resz(&mut pad);
        let sorszam = pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam();
        let nelkule = |pad: &FelsosavProba, kihagy: &[usize]| -> HashSet<PathBuf> {
            pad.fotok
                .iter()
                .enumerate()
                .filter(|(i, _)| !kihagy.contains(i))
                .map(|(_, foto)| foto.ut.clone())
                .collect()
        };

        // a nézett kép kiesik a találatok közül: a nagy kép marad, a sáv a sorszámot tartja
        let talalat = nelkule(&pad, &[2]);
        pad.proba
            .kezelo
            .keresesi_valasz(&pad.proba.app, 0, Ok(Some(talalat)));
        pad.idofuttatas(Duration::from_millis(100));
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[2].ut.clone()));
        assert_eq!(kek_keret(&pad), Some(3));
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nagy_kep_sorszam(),
            sorszam
        );
        assert_eq!(nagy_kep_resz(&mut pad), nagy);

        // a következő futás a sáv közepén álló kép elé esőt is elveszi: a nagy kép is vált
        let talalat = nelkule(&pad, &[0, 2]);
        pad.proba
            .kezelo
            .keresesi_valasz(&pad.proba.app, 0, Ok(Some(talalat)));
        let kozepso = pad.fotok[3].ut.clone();
        assert_eq!(nezett_ut(&pad.proba), Some(kozepso.clone()));
        varj_nagy_kepre(&mut pad, &kozepso)?;
        assert_ne!(nagy_kep_resz(&mut pad), nagy);
        Ok(())
    })
}
