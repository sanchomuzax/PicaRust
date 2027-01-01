//! Az „Áthelyezés új mappába” a felületen (#548): menü és helyi menü, gépelés, OK, Mégse, hibás
//! név, és a PicasaPy-képpel való összevetés. Kizárólag ideiglenes képtáron.

use super::*;
use crate::{MentesAllapot, MenuAllapot, UjMappaAllapot};

#[path = "athelyezes_felosztas_1000_tesztek.rs"]
mod felosztas_1000;
#[path = "athelyezes_uj_mappa_zene_tesztek.rs"]
mod zene;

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

    /// Valódi egérkattintás a nyitott menü sorára (#1000).
    fn menupontra_kattint(&mut self, azonosito: &str) -> Eredmeny {
        self.rajzol();
        let panelek = self.proba.app.global::<MenuAllapot>().get_panelek();
        let (panel, sor) = panelek
            .iter()
            .enumerate()
            .find_map(|(panel, adat)| {
                adat.tetelek
                    .iter()
                    .position(|tetel| tetel.azonosito == azonosito && !tetel.tiltott)
                    .map(|sor| (panel, sor))
            })
            .ok_or_else(|| format!("nincs élő {azonosito} sor a nyitott menüben"))?;
        let hely = self
            .proba
            .menupontok
            .borrow()
            .iter()
            .rev()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|&(_, _, x, y, szel, mag)| (x + szel / 2.0, y + mag / 2.0))
            .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))?;
        self.kattint(hely, &[]);
        self.utemek(2);
        self.rajzol();
        self.utemek(1);
        Ok(())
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
        szoveg.chars().for_each(|betu| self.billentyu(betu));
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
fn ket_azonos_nevu_kep_atnevezessel_es_felulirat_nelkul_kerul_at() -> Eredmeny {
    let mut k = menus_kepernyo("uj-azonos-nev")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    ir(&cel.join("b.jpg"), b"a masik b")?;
    ir(&cel.join(".picasa.ini"), b"[b.jpg]\r\ncaption=masik\r\n")?;
    // a rácsban a kijelölés mappánként külön van: két mappa képei a keresés- vagy
    // albumnézetből jöhetnek együtt, ezért itt a kezelő kapja meg őket
    let utak = vec![forras.join("b.jpg"), cel.join("b.jpg")];
    k.proba
        .kezelo
        .athelyezes
        .uj_mappa_nyitas(&k.proba.app, utak, None, "2026-12-16");
    k.rajzol();
    k.utemek(1);
    k.gepel("Egybe");
    k.billentyu(Key::Return);

    let uj = forras.join("Egybe");
    k.var("mindkét kép átkerült", |_| {
        uj.join("b-1.jpg").is_file()
            && !forras.join("b.jpg").exists()
            && !cel.join("b.jpg").exists()
            && fs::read_to_string(uj.join(".picasa.ini")).is_ok_and(|ini| ini.contains("[b-1.jpg]"))
    })?;
    assert_eq!(
        fs::read(uj.join("b.jpg")).map_err(|h| h.to_string())?,
        "kettő".as_bytes()
    );
    assert_eq!(
        fs::read(uj.join("b-1.jpg")).map_err(|h| h.to_string())?,
        b"a masik b"
    );
    let ini = szoveg(&uj.join(".picasa.ini"))?;
    assert!(ini.contains("[b-1.jpg]\r\ncaption=masik\r\n"), "{ini}");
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

// a naptár a dátummező alatt: (433, 280), a mérce `referencia/picasapy-athelyezes`
const NAPTAR_JEL: (f32, f32) = (524.0, 265.0);
const NAPTAR_ELOZO: (f32, f32) = (453.0, 297.0);
const NAPTAR_KOVETKEZO: (f32, f32) = (649.0, 297.0);
// 2024. júliusában a 17. a harmadik sor harmadik (szerdai) cellája
const NAPTAR_17: (f32, f32) = (519.0, 390.0);
const CIM_SAV: (f32, f32) = (300.0, 196.0);

#[test]
fn a_naptar_a_jelre_nyilik_es_a_valasztott_nap_a_mezobe_kerul() -> Eredmeny {
    let mut k = menus_kepernyo("uj-naptar")?;
    let pont = k.cella(&k.forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.menubol("menuFileMoveToNewFolder");
    k.mezok().set_datum("2024. 07. 15.".into());
    assert!(!k.mezok().get_naptar_nyitva());

    k.valaszol(NAPTAR_JEL);
    assert!(k.mezok().get_naptar_nyitva(), "a jelre nem nyílt meg");
    assert_eq!(k.mezok().get_naptar_honap(), 2024 * 12 + 6);

    k.valaszol(NAPTAR_ELOZO);
    assert_eq!(k.mezok().get_naptar_honap(), 2024 * 12 + 5);
    k.valaszol(NAPTAR_KOVETKEZO);
    k.valaszol(NAPTAR_KOVETKEZO);
    assert_eq!(k.mezok().get_naptar_honap(), 2024 * 12 + 7);

    // Enter a nyitott naptáron nem OK, az Esc csak a naptárt zárja be
    k.billentyu(Key::Return);
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    k.billentyu(Key::Escape);
    assert!(!k.mezok().get_naptar_nyitva());
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);

    // újranyitáskor a mező napjának hónapja látszik; a nap a mezőbe kerül
    k.utemek(1);
    k.valaszol(NAPTAR_JEL);
    assert_eq!(k.mezok().get_naptar_honap(), 2024 * 12 + 6);
    k.valaszol(NAPTAR_17);
    assert!(!k.mezok().get_naptar_nyitva(), "a nap után nyitva maradt");
    assert_eq!(k.mezok().get_datum(), "2024. 07. 17.");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);

    // a naptáron kívülre kattintva bezár, a mező nem változik
    k.utemek(1);
    k.valaszol(NAPTAR_JEL);
    k.valaszol(CIM_SAV);
    assert!(!k.mezok().get_naptar_nyitva());
    assert_eq!(k.mezok().get_datum(), "2024. 07. 17.");

    // a bezárás után az Esc megint a párbeszédé
    k.utemek(1);
    k.billentyu(Key::Escape);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    Ok(())
}

#[test]
#[cfg(unix)]
fn a_naptar_a_picasapy_kepevel_egyezik() -> Eredmeny {
    let mut proba = Proba::uj(680)?;
    AthelyezesKezelo::default().uj_mappa_nyitas(
        &proba.app,
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        Some("2024-07-15T10:00:00"),
        "2026-01-01",
    );
    pillanatkep(&proba)?;
    slint::platform::update_timers_and_animations();
    proba.kattint(NAPTAR_JEL.0, NAPTAR_JEL.1, &[]);
    slint::platform::update_timers_and_animations();
    // az egér a képernyő sarkába, hogy súgó ne takarjon
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(5.0, 675.0),
        });
    let kep = pillanatkep(&proba)?;
    let mut hibak = String::new();
    for (allapot, x, y, szel, mag) in [
        ("uj-mappa-naptar", 433, 280, 236, 206),
        ("uj-mappa-naptar-elozo", 439, 286, 28, 22),
        ("uj-mappa-naptar-cim", 467, 286, 168, 22),
        ("uj-mappa-naptar-napnevek", 439, 312, 224, 14),
        ("uj-mappa-naptar-napok", 439, 326, 224, 154),
        ("uj-mappa-naptar-kijelolt", 439, 377, 32, 26),
    ] {
        if let Err(hiba) = osszevet(allapot, &kep, (x, y), "uj-mappa-naptar", (x, y, szel, mag)) {
            hibak.push_str(&hiba);
        }
    }
    if hibak.is_empty() {
        Ok(())
    } else {
        Err(hibak)
    }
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

// a dátummező közepe 1000x680-ban (referencia/picasapy-athelyezes/geometria.txt)
const UJ_DATUM_MEZO: (f32, f32) = (470.0, 265.0);

#[test]
fn hibas_datumnal_az_ok_letiltott_a_honapneves_datum_elfogadott() -> Eredmeny {
    let mut k = menus_kepernyo("uj-honapnev")?;
    let forras = k.forras.clone();
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.menubol("menuFileMoveToNewFolder");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    k.gepel("Honapneves");

    // érvényes dátumnál az OK felirata sötét, hibás dátumnál halvány: a letiltás látszik is
    let sotet = |k: &mut Kepernyo| {
        k.rajzol()
            .iter()
            .enumerate()
            .filter(|(hely, keppont)| {
                let (x, y) = (hely % 1000, hely / 1000);
                (602..687).contains(&x) && (460..484).contains(&y) && keppont.r < 100
            })
            .count()
    };
    assert!(
        sotet(&mut k) > 0,
        "érvényes dátumnál az OK felirata nem sötét"
    );

    // hibás dátum gépelve: az OK kattintásra sem zárja be az ablakot
    k.valaszol(UJ_DATUM_MEZO);
    k.ctrl("a");
    k.gepel("2024. 02. 30.");
    assert_eq!(k.mezok().get_datum(), "2024. 02. 30.");
    assert_eq!(sotet(&mut k), 0, "hibás dátumnál az OK nem halványult el");
    k.valaszol(UJ_OK_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hibás dátumnál az OK élt");
    assert!(
        forras.join("b.jpg").is_file(),
        "hibás dátumnál mozgott a kép"
    );

    // hónap névvel írt dátum: az OK elfogadja, a mappa a dátummal jön létre
    k.valaszol(UJ_DATUM_MEZO);
    k.ctrl("a");
    k.gepel("2024. július 5.");
    assert_eq!(k.mezok().get_datum(), "2024. július 5.");
    k.valaszol(UJ_OK_GOMB);
    let uj = forras.join("Honapneves");
    k.var("a kép átkerült a hónapneves dátumú mappába", |_| {
        uj.join("b.jpg").is_file() && !forras.join("b.jpg").exists()
    })?;
    k.var("az ablak bezár", |k| k.lap() == AthelyezesLap::Nincs)?;
    let ini = szoveg(&uj.join(".picasa.ini"))?;
    // 2024-07-05 az ini OLE-dátumában
    assert!(ini.starts_with("[Picasa]\r\ndate=45478.000000"), "{ini}");
    Ok(())
}

#[test]
fn az_album_ablakaban_is_letiltott_ok_es_honapneves_datum() -> Eredmeny {
    // az albumos út próbája (#687): ugyanaz az ablak album módban, valódi kattintással
    let mut k = menus_kepernyo("uj-album-honapnev")?;
    k.proba.kezelo.gyorstar = Some(k.tar.mappa("gyorstar")?);
    let forras = k.forras.clone();
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.kattint(pont, &[]);
    k.menubol("menuFileNewAlbum");
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    assert!(k.mezok().get_album_mod(), "nem album módban nyílt az ablak");
    k.gepel("Album honapnevvel");

    let sotet = |k: &mut Kepernyo| {
        k.rajzol()
            .iter()
            .enumerate()
            .filter(|(hely, keppont)| {
                let (x, y) = (hely % 1000, hely / 1000);
                (602..687).contains(&x) && (460..484).contains(&y) && keppont.r < 100
            })
            .count()
    };
    assert!(
        sotet(&mut k) > 0,
        "érvényes dátumnál az OK felirata nem sötét"
    );

    k.valaszol(UJ_DATUM_MEZO);
    k.ctrl("a");
    k.gepel("2024. 02. 30.");
    assert_eq!(sotet(&mut k), 0, "hibás dátumnál az OK nem halványult el");
    k.valaszol(UJ_OK_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hibás dátumnál az OK élt");

    k.valaszol(UJ_DATUM_MEZO);
    k.ctrl("a");
    k.gepel("2024. július 5.");
    k.valaszol(UJ_OK_GOMB);
    k.var("az album ablaka bezár", |k| {
        k.lap() == AthelyezesLap::Nincs
    })?;
    // üres albumként nyílik meg, a kép nem mozdult
    k.var("az új album megnyílik", |k| {
        !k.proba.app.get_aktiv_album().is_empty()
    })?;
    assert!(forras.join("b.jpg").is_file());
    // a hónap névvel írt dátum az indexben is a megadott nap (#687)
    let gyorstar = k.proba.kezelo.gyorstar.clone().ok_or("nincs gyorstár")?;
    let albumok = pr_index::Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .and_then(|index| index.ures_albumok())
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(albumok.len(), 1, "{albumok:?}");
    assert_eq!(albumok[0].datum, "2024-07-05");
    Ok(())
}

#[test]
fn az_elso_lathato_mappa_a_rejtettet_kihagyja() -> Eredmeny {
    // csak rejtett mappa esetén nincs tartalék cél, látható mellett az az első (#687)
    let k = menus_kepernyo("uj-album-rejtett-cel")?;
    let sor = |ut: &str| pr_index::mappa_rendezes::MappaRendezesiSor {
        nev: ut.to_owned(),
        ut: ut.to_owned(),
        kep_db: 0,
        datum: None,
        osszmeret: 0,
        utolso_valtozas: 0,
        kategoria: None,
    };
    let mut kezelo = k.proba.kezelo.oldalsav_kezelo.borrow_mut();
    kezelo
        .modell
        .frissit_adatok_csoporttal(Vec::new(), vec![sor("/keptar/rejtett")]);
    assert_eq!(kezelo.modell.elso_lathato_mappa(), None);
    kezelo
        .modell
        .frissit_adatok_csoporttal(vec![sor("/keptar/lathato")], vec![sor("/keptar/rejtett")]);
    assert_eq!(kezelo.modell.elso_lathato_mappa(), Some("/keptar/lathato"));
    // több látható mappa közül tényleg az első a tartalék cél (#687)
    kezelo.modell.frissit_adatok_csoporttal(
        vec![
            sor("/keptar/elso"),
            sor("/keptar/masodik"),
            sor("/keptar/harmadik"),
        ],
        vec![sor("/keptar/rejtett")],
    );
    assert_eq!(kezelo.modell.elso_lathato_mappa(), Some("/keptar/elso"));
    Ok(())
}

#[test]
fn az_ures_album_sora_gyoker_kivetele_es_kiurult_konyvtar_utan_is_marad() -> Eredmeny {
    use slint::Model;
    let mut k = menus_kepernyo("uj-album-gyoker-nelkul")?;
    let gyorstar = k.tar.gyoker.join("gyorstar");
    // az üres album az indexben áll, a forrás mappához tartozik (#687)
    let mut index = pr_index::Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    let mentett = index
        .ures_albumot_ment(&pr_index::IndexUresAlbum {
            token: "ures687".to_owned(),
            mappa: k.forras.clone(),
            nev: Some("Megmaradó".to_owned()),
            datum: String::new(),
            hely: String::new(),
            leiras: String::new(),
            zene_be: false,
            zene: String::new(),
        })
        .map_err(|hiba| hiba.to_string())?;
    assert!(mentett, "az üres album nem mentődött az indexbe");
    drop(index);
    // a bal hasáb a kezelő albumlistáját mutatja, ahogy a futó programban
    k.proba
        .app
        .set_albumok(slint::ModelRc::from(std::rc::Rc::clone(
            &k.proba.kezelo.oldalsav_kezelo.borrow().albumok.lista,
        )));
    // a forrás kikerül a beolvasott gyökerek közül, majd a könyvtár kiürül:
    // az album sora mindkét esetben a bal hasábban marad
    let cel_mappa = crate::munkasok::Mappa {
        ut: k.cel.clone(),
        nev: "Őszi válogatás".to_owned(),
        fotok: Vec::new(),
    };
    for mappak in [vec![cel_mappa], Vec::new()] {
        let mut forras = crate::albumok_olvasas::AlbumForras::uj(&gyorstar);
        let (_, lista, _) = forras.olvas(&mappak);
        k.proba
            .kezelo
            .oldalsav_kezelo
            .borrow_mut()
            .albumok
            .alkalmaz(&k.proba.app, lista);
        k.rajzol();
        let nevek: Vec<String> = k
            .proba
            .app
            .get_albumok()
            .iter()
            .map(|elem| elem.nev.to_string())
            .collect();
        assert!(
            nevek.iter().any(|nev| nev == "Megmaradó"),
            "az üres album sora eltűnt: {nevek:?}"
        );
    }
    Ok(())
}

#[test]
fn indulaskor_a_legutobb_hasznalt_mappa_az_uj_album_celja() -> Eredmeny {
    let k = menus_kepernyo("uj-album-utolso-mappa")?;
    let (forras, cel) = (k.forras.clone(), k.cel.clone());
    // a cél nem az első látható mappa, ezért a tartalék cél nem ő lenne
    let elso = k
        .proba
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .modell
        .elso_lathato_mappa()
        .map(str::to_owned);
    assert_eq!(elso.as_deref(), Some(forras.to_string_lossy().as_ref()));
    let gyorstar = k.tar.gyoker.join("gyorstar");
    let lib = k.tar.gyoker.join("Képtár");
    // az előző futás mentett mappája a cél (#735)
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[(
            crate::beallitas_tar::KULCS_UTOLSO_MAPPA,
            crate::mappalista_nezet::TaroltErtek::Szoveg(
                cel.to_string_lossy()
                    .replace('%', "%25")
                    .replace(' ', "%20"),
            ),
        )],
    )?;
    let Kepernyo { proba, tar, .. } = k;
    drop(proba);
    // újraindítás ugyanazzal a profillal, külön szálon, kattintás nélkül
    let cel_varhato = cel.clone();
    let eredmeny = std::thread::scope(|szal| {
        szal.spawn(move || -> Eredmeny {
            let mut ujra = Proba::uj_gyorstarral(680, gyorstar.clone())?;
            ujra.kezelo.indulo = Default::default();
            ujra.kezelo.olvasd_be(&gyorstar, &[lib], true);
            ujra.kezelo
                .varj_indulora(&ujra.app, std::time::Duration::from_secs(20))?;
            for _ in 0..5 {
                ujra.kezelo.utem(&ujra.app);
            }
            let aktiv = ujra
                .kezelo
                .oldalsav_kezelo
                .borrow()
                .modell
                .aktiv_ut()
                .map(str::to_owned);
            assert_eq!(
                aktiv.as_deref(),
                Some(cel_varhato.to_string_lossy().as_ref()),
                "induláskor nem az utoljára használt mappa állt vissza"
            );
            crate::menusor_felulet::bekot(&ujra.app);
            ujra.app
                .global::<MenuAllapot>()
                .invoke_valaszt("menuFileNewAlbum".into());
            ujra.kezelo.utem(&ujra.app);
            let enter: SharedString = Key::Return.into();
            ujra.app.window().dispatch_event(WindowEvent::KeyPressed {
                text: enter.clone(),
            });
            ujra.app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text: enter });
            let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while ujra.app.get_aktiv_album().is_empty() {
                if std::time::Instant::now() > hatarido {
                    return Err("az új album nem nyílt meg újraindítás után".to_owned());
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
                ujra.kezelo.utem(&ujra.app);
            }
            let albumok = pr_index::Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
                .and_then(|index| index.ures_albumok())
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(albumok.len(), 1, "{albumok:?}");
            assert_eq!(albumok[0].mappa, cel_varhato);
            Ok(())
        })
        .join()
    })
    .map_err(|_| "az újraindított próbapad szála pánikolt".to_owned())?;
    drop(tar);
    eredmeny
}

#[test]
fn a_mappa_felosztasa_a_kijelolt_keptol_a_csoport_vegeig_testver_mappaba_tesz() -> Eredmeny {
    let mut k = menus_kepernyo("uj-felosztas")?;
    let forras = k.forras.clone();
    let lib = forras.parent().ok_or("nincs szülő mappa")?.to_path_buf();
    // a névütközés sorszámot kap, a kísérő THM a képpel költözik
    fs::create_dir(lib.join("Felosztott")).map_err(|hiba| hiba.to_string())?;
    ir(&forras.join("b.THM"), b"kisero")?;
    let regi_ini = szoveg(&forras.join(".picasa.ini"))?;
    let bovitett = format!("{regi_ini}[b.jpg]\r\nvendor=ismeretlen kulcs\r\n");
    ir(&forras.join(".picasa.ini"), bovitett.as_bytes())?;
    // felvételi nap nélkül nem nyílik ablak, a kijelölés sem változik (#1000)
    let (_, x, y) = k.mappasor(&forras)?;
    k.kattint((x, y), &[]);
    let pont = k.cella(&forras.join("b.jpg"))?;
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "dátum nélkül ablak nyílt");
    assert_eq!(k.proba.kezelo.kijeloles.kijelolt().len(), 1);
    let adat = pr_index::AllapotAdat {
        felveteli_ido: Some("2024-05-10T12:00:05".to_owned()),
        ..pr_index::AllapotAdat::default()
    };
    k.proba
        .kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit(std::collections::HashMap::from([(
            forras.join("b.jpg").into_os_string(),
            adat,
        )]));
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    assert!(
        k.mezok().get_felosztas_mod(),
        "nincs Automatikus dátum gomb"
    );
    assert_eq!(k.mezok().get_nev(), "Névtelen");
    assert_eq!(k.mezok().get_datum().as_str(), "2024. 05. 10.");
    // a kijelölés a felosztás tartománya: b és c, az a marad
    assert_eq!(k.proba.kezelo.kijeloles.kijelolt().len(), 2);
    // Mégse után a tartomány kijelölése megmarad, semmi nem mozog (#1000)
    k.valaszol(UJ_MEGSE_GOMB);
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert_eq!(k.proba.kezelo.kijeloles.kijelolt().len(), 2);
    assert!(forras.join("b.jpg").is_file() && forras.join("c.jpg").is_file());
    k.jobb_kattintas(pont);
    k.menupontra_kattint("contextMenuSplitFolder")?;
    assert_eq!(k.lap(), AthelyezesLap::UjMappa);
    k.gepel("Felosztott");
    assert!(forras.join("b.jpg").is_file(), "OK előtt mozgott");
    k.valaszol(UJ_OK_GOMB);

    let uj = lib.join("Felosztott_1");
    k.var("a tartomány a testvérmappában", |_| {
        uj.join("b.jpg").is_file()
            && uj.join("c.jpg").is_file()
            && uj.join("b.THM").is_file()
            && !forras.join("b.jpg").exists()
            && !forras.join("c.jpg").exists()
    })?;
    assert!(forras.join("a 1.jpg").is_file());
    assert!(lib.join("Felosztott").is_dir(), "a foglalt mappa megmarad");
    let ini = szoveg(&uj.join(".picasa.ini"))?;
    assert!(ini.contains("[Picasa]") && ini.contains("date="), "{ini}");
    // a képek minden kulcsa velük költözik, az ismeretlen is
    assert!(ini.contains("vendor=ismeretlen kulcs"), "{ini}");
    assert!(ini.contains("[c.jpg]\r\nstar=yes"), "{ini}");
    k.var("az ablak bezár", |k| k.lap() == AthelyezesLap::Nincs)?;
    // a kész felosztás után az új mappa az aktív, ahogy a PicasaPy-ban (#1000)
    k.var("az új mappa aktív", |k| {
        k.proba
            .kezelo
            .oldalsav_kezelo
            .borrow()
            .modell
            .aktiv_ut()
            .is_some_and(|ut| Path::new(ut) == uj.as_path())
    })?;
    Ok(())
}
