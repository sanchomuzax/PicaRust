//! Az „Áthelyezés új mappába” a felületen (#548): menü és helyi menü, gépelés, OK, Mégse, hibás
//! név, és a PicasaPy-képpel való összevetés. Kizárólag ideiglenes képtáron.

use super::*;
use crate::{MenuAllapot, UjMappaAllapot};

/// Az ablak OK gombjának közepe 1000x680-ban (referencia/picasapy-athelyezes/geometria.txt).
const UJ_OK_GOMB: (f32, f32) = (644.0, 472.0);
const UJ_MEGSE_GOMB: (f32, f32) = (736.0, 472.0);

impl Kepernyo {
    fn menubol(&mut self, azonosito: &str) {
        self.proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt(azonosito.into());
        self.utemek(2);
        // az ablak elemei (és a mező fókusza) az első rajzoláskor jönnek létre
        self.rajzol();
        self.utemek(1);
    }

    fn billentyu(&mut self, szoveg: impl Into<SharedString>) {
        let text = szoveg.into();
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        self.utemek(1);
    }

    fn ctrl(&mut self, betu: &str) {
        let ablak = self.proba.app.window();
        let ctrl: SharedString = Key::Control.into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.billentyu(betu);
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        self.utemek(1);
    }

    fn gepel(&mut self, szoveg: &str) {
        for betu in szoveg.chars() {
            self.billentyu(betu);
        }
    }

    fn jobb_kattintas(&mut self, pont: (f32, f32)) {
        self.mozgat(pont);
        let position = LogicalPosition::new(pont.0, pont.1);
        let button = PointerEventButton::Right;
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.utemek(3);
        self.rajzol();
    }

    fn mezok(&self) -> UjMappaAllapot<'_> {
        self.proba.app.global::<UjMappaAllapot>()
    }
}

/// A képtár a menüsorral együtt bekötve.
fn menus_kepernyo(nev: &str) -> Result<Kepernyo, String> {
    let mut k = kepernyo(nev)?;
    crate::menusor_felulet::bekot(&k.proba.app);
    k.rajzol();
    Ok(k)
}

fn szoveg(ut: &Path) -> Result<String, String> {
    fs::read_to_string(ut).map_err(|hiba| format!("{}: {hiba}", ut.display()))
}

#[test]
fn a_fajl_menubol_a_beirt_nevu_uj_mappaba_kerulnek_a_kepek() -> Eredmeny {
    let mut k = menus_kepernyo("uj-menubol")?;
    let forras = k.forras.clone();
    let elso = k.cella(&forras.join("a 1.jpg"))?;
    let harmadik = k.cella(&forras.join("c.jpg"))?;
    k.kattint(elso, &[]);
    k.kattint(harmadik, &[Key::Control]);

    k.menubol("menuFileMoveToNewFolder");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    assert_eq!(k.mezok().get_nev(), "Névtelen");
    let datum = k.mezok().get_datum().to_string();
    assert!(crate::athelyezes::uj_mappa::datum_iso(&datum).is_some_and(|iso| !iso.is_empty()));
    // a „Névtelen” ki van jelölve: a gépelés lecseréli
    k.gepel("Tavaszi séta");
    assert_eq!(k.mezok().get_nev(), "Tavaszi séta");
    assert!(forras.join("a 1.jpg").is_file(), "OK előtt mozgott");
    k.billentyu(Key::Return);

    let uj = forras.join("Tavaszi séta");
    k.var("a képek és a soraik az új mappában", |_| {
        !forras.join("a 1.jpg").exists()
            && !forras.join("c.jpg").exists()
            && fs::read_to_string(uj.join(".picasa.ini"))
                .is_ok_and(|ini| ini.contains("[a 1.jpg]") && ini.contains("[c.jpg]"))
    })?;
    k.var("az ablak bezár", |k| k.lap() == AthelyezesLap::Nincs)?;
    // a mappapanel magától mutatja az új mappát a két képpel
    k.var("az új mappa a mappapanelen", |k| {
        k.mappa_db(&uj) == Some(2)
    })?;
    assert!(!forras.join("a 1.jpg").exists() && !forras.join("c.jpg").exists());
    assert!(forras.join("b.jpg").is_file());
    let ini = szoveg(&uj.join(".picasa.ini"))?;
    assert!(ini.starts_with("[Picasa]\r\ndate="), "{ini}");
    assert!(
        ini.contains("[a 1.jpg]\r\nstar=yes\r\ncaption=Tópart\r\n"),
        "{ini}"
    );
    assert!(ini.contains("[c.jpg]\r\nstar=yes\r\n"), "{ini}");
    Ok(())
}

#[test]
fn a_kep_helyi_menujebol_a_jobb_kattintott_kep_megy_az_uj_mappaba() -> Eredmeny {
    let mut k = menus_kepernyo("uj-helyi")?;
    let forras = k.forras.clone();
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.jobb_kattintas(pont);

    k.menubol("contextMenuMove");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    k.gepel("Helyi");
    k.valaszol(UJ_OK_GOMB);

    let uj = forras.join("Helyi");
    k.var("a kép átkerült az új mappába", |_| {
        uj.join("b.jpg").is_file() && !forras.join("b.jpg").exists()
    })?;
    assert!(forras.join("a 1.jpg").is_file() && forras.join("c.jpg").is_file());
    Ok(())
}

#[test]
fn kijeloles_nelkul_nem_nyilik_es_a_megse_meg_az_esc_semmit_nem_ir() -> Eredmeny {
    let mut k = menus_kepernyo("uj-megse")?;
    let forras = k.forras.clone();
    k.menubol("menuFileMoveToNewFolder");
    assert_eq!(k.lap(), AthelyezesLap::Nincs);

    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.menubol("menuFileMoveToNewFolder");
    k.valaszol(UJ_MEGSE_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);

    k.menubol("menuFileMoveToNewFolder");
    k.billentyu(Key::Escape);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    // a bezárt ablak után a program gyorsbillentyűi újra élnek
    k.utemek(1);
    k.ctrl("a");
    assert_eq!(k.proba.kezelo.kijeloles.kijelolt().len(), 3);
    assert!(forras.join("b.jpg").is_file());
    assert!(!forras.join("Névtelen").exists());
    Ok(())
}

#[test]
fn hibas_vagy_foglalt_nevnel_hibaablak_jon_es_semmi_nem_irodik() -> Eredmeny {
    let mut k = menus_kepernyo("uj-hibas-nev")?;
    let forras = k.forras.clone();
    fs::create_dir(forras.join("van")).map_err(|h| h.to_string())?;
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);

    for (nev, ok) in [
        ("a/b", "A mappanév nem tartalmazhatja ezt a karaktert: „/”."),
        (" ", "A mappanév nem lehet üres."),
        ("van", "Már létezik ilyen nevű mappa: "),
    ] {
        k.menubol("menuFileMoveToNewFolder");
        k.gepel(nev);
        k.billentyu(Key::Return);
        k.var("hibaablak", |k| k.lap() == AthelyezesLap::Hiba)?;
        assert!(k.sorok()[0].starts_with(ok), "{nev:?}: {:?}", k.sorok());
        // a fókusz visszaadása a következő eseményhurok-körben fut le
        k.utemek(1);
        k.rajzol();
        k.billentyu(Key::Return);
        assert_eq!(k.lap(), AthelyezesLap::Nincs, "{nev:?}");
    }
    assert!(forras.join("b.jpg").is_file());
    assert_eq!(
        fs::read_dir(forras.join("van"))
            .map_err(|h| h.to_string())?
            .count(),
        0
    );
    assert!(!forras.join("a").exists());
    Ok(())
}

#[test]
#[cfg(unix)]
fn az_uj_mappa_ablaka_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let proba = Proba::uj(680)?;
    AthelyezesKezelo::default().uj_mappa_nyitas(
        &proba.app,
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        Some("2024-07-15T10:00:00"),
        "2026-01-01",
    );
    pillanatkep(&proba)?;
    slint::platform::update_timers_and_animations();
    let kep = pillanatkep(&proba)?;
    let mut hibak = String::new();
    for (allapot, x, y, szel, mag) in [
        ("uj-mappa-cim", 208, 183, 200, 30),
        ("uj-mappa-nev", 212, 218, 569, 26),
        ("uj-mappa-datum", 212, 252, 328, 26),
        ("uj-mappa-zene", 212, 286, 569, 46),
        ("uj-mappa-zene-utja", 449, 306, 331, 26),
        ("uj-mappa-hely", 212, 338, 569, 26),
        ("uj-mappa-leiras", 312, 370, 469, 64),
        ("uj-mappa-ok", 602, 460, 85, 24),
        ("uj-mappa-megse", 694, 460, 85, 24),
        ("uj-mappa-egesz", 208, 183, 585, 315),
    ] {
        if let Err(hiba) = osszevet(allapot, &kep, (x, y), "uj-mappa", (x, y, szel, mag)) {
            hibak.push_str(&hiba);
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
}
