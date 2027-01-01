//! A #1001 nézőbeli billentyűi: a Ctrl+F9 léptetése és leállítása, a gépelés hatóköre, a Delete.

use super::*;

/// Dupla kattintás az első bélyegképre: a néző nyílik meg, mint a PicasaPy-ban.
pub(super) fn nezo_nyit(p: &mut Proba) {
    p.app.global::<KeresoAllapot>().set_opciok_nyitva(false);
    rajz(&p.ablak);
    let kep = p.belyegkep_kattintasi_pont(0);
    let position = LogicalPosition::new(kep.0, kep.1);
    let button = PointerEventButton::Left;
    p.app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..2 {
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        p.app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
    }
    utem(p);
    assert!(p.app.get_nezo_nyitva(), "a néző nem nyílt meg");
}

#[test]
fn a_ctrl_f9_a_mappa_vegeig_leptet_a_nezoben() -> Result<(), String> {
    let mut p = Proba::uj("1001-f9")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    let elso = p.app.get_nezo_cim().to_string();
    assert!(elso.ends_with("kutya.png"), "nem az első kép nyílt: {elso}");

    // az utolsó képig lép és ott megáll, ismételt leütés sem indítja újra
    p.ctrl(Key::F9);
    p.ctrl(Key::F9);
    assert!(
        varj_feltetelre(&mut p, |p| p.app.get_nezo_cim().ends_with("Árvíz.png")),
        "a Ctrl+F9 nem ért az utolsó képig: {}",
        p.app.get_nezo_cim()
    );
    varj(&mut p);
    assert!(
        p.app.get_nezo_cim().ends_with("Árvíz.png"),
        "a léptetés nem állt meg az utolsó képen: {}",
        p.app.get_nezo_cim()
    );
    Ok(())
}

#[test]
fn a_kezi_lapozas_leallitja_a_ctrl_f9_leptetest() -> Result<(), String> {
    let mut p = Proba::uj("1001-f9-kezi")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    // a betöltés előtt indított léptetés a kézi lapozás állítja le
    p.ctrl(Key::F9);
    p.billentyu(Key::RightArrow.into());
    // gyors betöltésnél a léptetés a leütés előtt már léphetett egyet: a lapozás utáni kép marad
    let lapozott = p.app.get_nezo_cim().to_string();
    assert!(
        !lapozott.ends_with("kutya.png"),
        "a Jobb nyíl nem lapozott: {lapozott}"
    );
    assert!(
        varj_feltetelre(&mut p, |p| p.app.get_szerkeszto_allapot().szerkesztheto),
        "a kézzel lapozott kép nem töltődött be"
    );
    varj(&mut p);
    assert_eq!(
        p.app.get_nezo_cim().as_str(),
        lapozott,
        "a kézi lapozás nem állította le a léptetést"
    );
    Ok(())
}

#[test]
fn a_gepeles_masik_vezerlorol_nem_indul_es_a_ctrl_f9_csak_a_nezoben_el() -> Result<(), String> {
    let mut p = Proba::uj("1001-hatokor")?;
    p.var(&MIND)?;
    // nézőn kívül a Ctrl+F9 után a léptetés nem indul, megnyitás után sem lép
    racsra_kattint(&mut p);
    p.ctrl(Key::F9);
    assert!(!p.app.get_nezo_nyitva(), "a Ctrl+F9 nézőt nyitott");
    // nyitott keresési beállításoknál a fókusz azon a vezérlőn áll, onnan nem indul keresés
    p.app.global::<KeresoAllapot>().set_opciok_nyitva(true);
    rajz(&p.ablak);
    p.gepel("h");
    assert_eq!(p.mezo(), "", "másik vezérlőn állva is keresés indult");
    p.app.global::<KeresoAllapot>().set_opciok_nyitva(false);
    nezo_nyit(&mut p);
    let elso = p.app.get_nezo_cim().to_string();
    varj(&mut p);
    assert_eq!(
        p.app.get_nezo_cim().as_str(),
        elso,
        "nézőn kívüli Ctrl+F9 léptetett"
    );
    // bezárás után a léptetés megáll, újranyitás után sem lép tovább
    p.ctrl(Key::F9);
    p.esc();
    assert!(!p.app.get_nezo_nyitva(), "az Esc nem zárta be a nézőt");
    nezo_nyit(&mut p);
    varj(&mut p);
    assert_eq!(
        p.app.get_nezo_cim().as_str(),
        elso,
        "a bezárt néző léptetése újranyitás után folytatódott"
    );
    Ok(())
}

#[test]
fn a_delete_a_racson_torol_es_nem_a_keresobe_megy() -> Result<(), String> {
    let mut p = Proba::uj("1001-delete")?;
    p.var(&MIND)?;
    let kertek = std::rc::Rc::new(std::cell::Cell::new(0));
    let ide = std::rc::Rc::clone(&kertek);
    p.app
        .global::<crate::AthelyezesAllapot>()
        .on_torles_kert(move || ide.set(ide.get() + 1));
    racsra_kattint(&mut p);
    // a kattintás kijelölése az ütemben érkezik meg, kijelölés nélkül a Delete tiltott
    utem(&mut p);
    assert!(p.app.get_van_kijeloles(), "a kattintás nem jelölt ki képet");
    p.billentyu(Key::Delete.into());
    assert_eq!(kertek.get(), 1, "a Delete nem indította a törlést a rácson");
    assert_eq!(p.mezo(), "", "a Delete a keresőbe került");
    Ok(())
}

#[test]
fn a_ctrl_f9_serult_koztes_kepen_tovabblep() -> Result<(), String> {
    let mut p = Proba::uj("1001-f9-serult")?;
    p.var(&MIND)?;
    // a sor közepén álló kép sérült: a betöltési hiba után a léptetés nem akad meg
    std::fs::write(
        p.keptar.join("csalad").join("tenger-este.png"),
        b"ez nem kep",
    )
    .map_err(|hiba| hiba.to_string())?;
    nezo_nyit(&mut p);
    // a kiinduló cím a leütés előtt kerül a listába, az első mintavétel előtt már léphet
    let mut latott: Vec<String> = vec![p.app.get_nezo_cim().to_string()];
    p.ctrl(Key::F9);
    let veg = Instant::now() + VARAKOZAS;
    loop {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        let cim = p.app.get_nezo_cim().to_string();
        if latott.last() != Some(&cim) {
            latott.push(cim);
        }
        if latott.last().is_some_and(|cim| cim.ends_with("Árvíz.png")) {
            break;
        }
        if Instant::now() > veg {
            return Err(format!("a Ctrl+F9 megakadt a sérült képen: {latott:?}"));
        }
    }
    // a köztes lépések sorrendben: első, sérült köztes, utolsó
    let nevek: Vec<&str> = latott
        .iter()
        // Windowson a néző címében fordított perjel választ el
        .map(|cim| cim.rsplit(['/', '\\']).next().unwrap_or(cim))
        .collect();
    assert_eq!(
        nevek,
        ["kutya.png", "tenger-este.png", "Árvíz.png"],
        "a köztes lépések nem a várt sorrendben jöttek"
    );
    varj(&mut p);
    assert!(
        p.app.get_nezo_cim().ends_with("Árvíz.png"),
        "a léptetés nem állt meg az utolsó képen: {}",
        p.app.get_nezo_cim()
    );
    Ok(())
}

#[test]
fn az_elso_kepen_nyomott_bal_nyil_leallitja_a_ctrl_f9_leptetest() -> Result<(), String> {
    let mut p = Proba::uj("1001-f9-bal")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    // betöltés közben, az első képen a Bal nyíl nem változtat címet, mégis leállít,
    // ahogy a PicasaPy `previous()` mindig leállítja
    p.ctrl(Key::F9);
    p.billentyu(Key::LeftArrow.into());
    assert!(
        varj_feltetelre(&mut p, |p| p.app.get_szerkeszto_allapot().szerkesztheto),
        "az első kép nem töltődött be"
    );
    varj(&mut p);
    assert!(
        p.app.get_nezo_cim().ends_with("kutya.png"),
        "a Bal nyíl után a léptetés nem állt meg: {}",
        p.app.get_nezo_cim()
    );
    Ok(())
}

#[test]
fn a_ctrl_f9_nyitott_szerkesztoeszkozzel_is_indul() -> Result<(), String> {
    let mut p = Proba::uj("1001-f9-eszkoz")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    // nyitott vágóeszköz mellett is indul, a PicasaPy csak a szövegmező fókuszát nézi
    p.app.set_szerkeszto_allapot(SzerkesztoAllapot {
        aktiv_eszkoz: "crop".into(),
        ..SzerkesztoAllapot::default()
    });
    rajz(&p.ablak);
    p.ctrl(Key::F9);
    assert!(
        varj_feltetelre(&mut p, |p| p.app.get_nezo_cim().ends_with("Árvíz.png")),
        "a Ctrl+F9 eszközzel nem ért az utolsó képig: {}",
        p.app.get_nezo_cim()
    );
    Ok(())
}

#[test]
fn a_menubol_inditott_szinkereses_utan_gepelt_betu_a_szoveg_vegere_kerul() -> Result<(), String> {
    use crate::menusor_felulet::{tetel_parancsa, vegrehajt};
    let mut p = Proba::uj("1001-szin-gepeles")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    // ékezetes betű, szóköz és Ctrl-os betű a rácson nem indít keresést
    p.gepel("é ");
    ctrl_betu(&mut p, "h");
    assert_eq!(p.mezo(), "", "tiltott billentyű is a keresőbe került");
    let parancs = tetel_parancsa("menuToolsSearchRed").ok_or("a színkeresésnek nincs parancsa")?;
    vegrehajt(&p.app, parancs, &|| {});
    rajz(&p.ablak);
    p.gepel("x");
    assert_eq!(p.mezo(), "color:redx");
    Ok(())
}

/// A kirajzolt menüsorok gyűjtője: a menücímek egyszer jelentenek,
/// ezért a gyűjtő a hívóé, egyszer készül és újra használható (#1001).
type MenuSorok = std::rc::Rc<std::cell::RefCell<Vec<(i32, i32, String, f32, f32, f32)>>>;

/// Valódi kattintás a Nézet menü Szerkesztési vezérlők tételére: a kirajzolt
/// sorok jelzése adja a menücím és a tétel helyét (#1001).
fn nezet_menu_tetelre_kattint(p: &mut Proba, rajzoltak: &MenuSorok) -> Result<(), String> {
    let gyujto = std::rc::Rc::clone(rajzoltak);
    p.app.global::<MenuAllapot>().set_jelentsen(true);
    p.app
        .global::<MenuAllapot>()
        .on_megjelent(move |panel, sor, cim, _, x, y, _, magas| {
            gyujto
                .borrow_mut()
                .push((panel, sor, cim.to_string(), x, y, magas));
        });
    let hely = |p: &mut Proba, cimsor: bool, cim: &str| -> Result<(f32, f32), String> {
        for _ in 0..100 {
            let talalt = rajzoltak
                .borrow()
                .iter()
                .rev()
                .find(|r| (r.0 == -1) == cimsor && r.2 == cim)
                .map(|r| (r.3 + 20.0, r.4 + r.5 / 2.0));
            if let Some(hely) = talalt {
                return Ok(hely);
            }
            rajz(&p.ablak);
            std::thread::sleep(Duration::from_millis(3));
            slint::platform::update_timers_and_animations();
        }
        Err(format!("nincs kirajzolt menüsor: {cim}"))
    };
    rajz(&p.ablak);
    let cim_hely = hely(p, true, "Nézet")?;
    p.kattint(cim_hely);
    let tetel_hely = hely(p, false, "Szerkesztési vezérlők megjelenítése")?;
    p.kattint(tetel_hely);
    rajz(&p.ablak);
    Ok(())
}

/// A kapcsolás kiírta a fiók állapotát, és az indulás beolvasása ugyanezt adja (#1001).
fn bal_fiok_a_fajlban(
    p: &mut Proba,
    gyorstar: &std::path::Path,
    vart: &str,
    mi: &str,
) -> Result<(), String> {
    if varj_feltetelre(p, |_| {
        crate::beallitas_tar::beolvas(gyorstar)
            .bal_fiok_nyitva
            .as_deref()
            == Some(vart)
    }) {
        return Ok(());
    }
    Err(format!("{mi} után a megőrzött állapot nem {vart}"))
}

#[test]
fn a_ctrl_9_es_a_peremgomb_a_bal_fiokot_kapcsolja() -> Result<(), String> {
    let mut p = Proba::uj("1001-bal-fiok")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    // erős másolatból, mert a kölcsönzés alatt a próba módosítható marad (E0502)
    let app = slint::ComponentHandle::clone_strong(&p.app);
    let fiok = app.global::<crate::felulet_generalt::BalFiokAllapot>();
    assert!(fiok.get_nyitva(), "a bal fiók induláskor zárva van");
    // valódi Ctrl+9 zárja, a képterület szélesedik
    let szel_nyitva = p.app.get_nezo_kepterulet_szel();
    ctrl_betu(&mut p, "9");
    assert!(!fiok.get_nyitva(), "a Ctrl+9 nem zárta a bal fiókot");
    // a zárás is megmarad: a kiírt értéket az induló beolvasás adja vissza (#1001)
    let gyorstar = p._mappa.0.join("gyorstar");
    bal_fiok_a_fajlban(&mut p, &gyorstar, "false", "a Ctrl+9")?;
    // az átmenet lejár: a képterület együtt mozog a fiók panelja mellett, nem ugrik
    varj(&mut p);
    assert!(
        p.app.get_nezo_kepterulet_szel() > szel_nyitva,
        "a képterület nem lett szélesebb a fiók zárásakor"
    );
    // a peremgomb zárt fiók mellett a bal szélen áll, valódi kattintás nyitja vissza
    p.kattint((9.0, 325.0));
    assert!(
        fiok.get_nyitva(),
        "a peremgomb nem nyitotta vissza a bal fiókot"
    );
    bal_fiok_a_fajlban(&mut p, &gyorstar, "true", "a peremgomb")?;
    // a Nézet menü tétele valódi kattintással zár, majd nyit (#1001)
    let menu_sorok = MenuSorok::default();
    nezet_menu_tetelre_kattint(&mut p, &menu_sorok)?;
    assert!(!fiok.get_nyitva(), "a menütétel nem zárta a bal fiókot");
    bal_fiok_a_fajlban(&mut p, &gyorstar, "false", "a menütétel")?;
    nezet_menu_tetelre_kattint(&mut p, &menu_sorok)?;
    assert!(fiok.get_nyitva(), "a menütétel nem nyitotta a bal fiókot");
    // nyitott vágás közben is él a Ctrl+9 a nézőben (#1001)
    p.app.invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
    utem(&mut p);
    assert_eq!(
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
        "crop",
        "a vágás nem nyílt meg"
    );
    ctrl_betu(&mut p, "9");
    assert!(!fiok.get_nyitva(), "vágás közben a Ctrl+9 nem zárt");
    ctrl_betu(&mut p, "9");
    assert!(fiok.get_nyitva(), "vágás közben a Ctrl+9 nem nyitott");
    p.billentyu(Key::Escape.into());
    utem(&mut p);
    // a könyvtárban a Ctrl+9 hatástalan
    p.billentyu(Key::Escape.into());
    utem(&mut p);
    ctrl_betu(&mut p, "9");
    assert!(
        fiok.get_nyitva(),
        "a könyvtári Ctrl+9 kapcsolta a bal fiókot"
    );
    Ok(())
}

#[test]
fn a_feliratmezoben_a_ctrl_f9_nem_indul_a_gorgo_pedig_leallit() -> Result<(), String> {
    let mut p = Proba::uj("1001-f9-mezo-gorgo")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    // az első képen, betöltés közben felfelé görgetve a léptetés megáll:
    // a visszalapozás itt nem mozdít, csak a leállítás véd (#1001)
    p.ctrl(Key::F9);
    let hely = LogicalPosition::new(600.0, 300.0);
    let app = slint::ComponentHandle::clone_strong(&p.app);
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: hely });
    app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: hely,
        delta_x: 0.0,
        delta_y: 60.0,
    });
    varj(&mut p);
    assert!(
        p.app.get_nezo_cim().ends_with("kutya.png"),
        "az első képen felfelé görgetve a léptetés nem állt meg: {}",
        p.app.get_nezo_cim()
    );
    // a képaláírás mezőjében kattintva a mező fókuszba kerül, és ott a
    // Ctrl+F9 nem indít léptetést
    p.kattint((400.0, 562.0));
    assert!(
        p.app
            .global::<crate::felulet_generalt::KepalairasAllapot>()
            .get_mezo_fokuszban(),
        "a felirat mezője nem került fókuszba"
    );
    p.ctrl(Key::F9);
    varj(&mut p);
    assert!(
        p.app.get_nezo_cim().ends_with("kutya.png"),
        "a felirat mezőjéből indult a léptetés: {}",
        p.app.get_nezo_cim()
    );
    // a mezőn kívül indul: a küszöb alatti görgő nem állítja meg,
    // a kép tovább lép
    p.kattint((600.0, 300.0));
    p.ctrl(Key::F9);
    let hely = LogicalPosition::new(600.0, 300.0);
    // erős másolatból, mert a kölcsönzés alatt a próba módosítható marad (E0502)
    let app = slint::ComponentHandle::clone_strong(&p.app);
    let ablak = app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: hely,
        delta_x: 0.0,
        delta_y: 10.0,
    });
    assert!(
        varj_feltetelre(&mut p, |p| !p.app.get_nezo_cim().ends_with("kutya.png")),
        "a mezőn kívüli Ctrl+F9 nem léptetett tovább: {}",
        p.app.get_nezo_cim()
    );
    // a teljes lépés visszalapoz és megállítja a léptetést
    ablak.dispatch_event(WindowEvent::PointerScrolled {
        position: hely,
        delta_x: 0.0,
        delta_y: 60.0,
    });
    let lapozott = p.app.get_nezo_cim().to_string();
    assert!(
        varj_feltetelre(&mut p, |p| p.app.get_szerkeszto_allapot().szerkesztheto),
        "a visszalapozott kép nem töltődött be"
    );
    varj(&mut p);
    assert_eq!(
        p.app.get_nezo_cim().as_str(),
        lapozott,
        "a görgő után a léptetés nem állt meg"
    );
    Ok(())
}

#[test]
fn a_szovegeszkoz_panelje_a_fiokkal_mozog_a_mezojeben_a_ctrl_f9_nem_indul() -> Result<(), String> {
    let mut p = Proba::uj("1001-szoveg-fiok")?;
    p.var(&MIND)?;
    nezo_nyit(&mut p);
    // a Szöveg eszköz valódi eseménnyel nyílik, a képre kattintva a
    // felirat mezője fókuszba kerül, a gépelés bizonyítja
    p.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
    utem(&mut p);
    p.kattint((560.0, 300.0));
    utem(&mut p);
    p.gepel("x");
    assert!(
        p.app
            .global::<crate::SzovegAllapot>()
            .get_tartalom()
            .contains('x'),
        "a szöveg mezője nem kapta meg a gépelést"
    );
    // a mezőben a Ctrl+F9 nem indít léptetést, ahogy a felirat mezőjében sem
    p.ctrl(Key::F9);
    varj(&mut p);
    assert!(
        p.app.get_nezo_cim().ends_with("kutya.png"),
        "a szöveg mezőjéből indult a léptetés: {}",
        p.app.get_nezo_cim()
    );
    // a panel bal felső jelvénye nyitott fiók mellett a helyén van, Ctrl+9 után
    // a fiók panelja mellett együtt eltűnik a kép fölül
    let nyitva = kepernyo(&mut p)?;
    ctrl_betu(&mut p, "9");
    varj(&mut p);
    let zarva = kepernyo(&mut p)?;
    // a panel sávja területtel mérve tűnik el a kép fölül, nem egy
    // képpontban (#1001)
    let eltero = (100..200)
        .flat_map(|y| (0..280).map(move |x| (x, y)))
        .filter(|(x, y)| nyitva.get_pixel(*x, *y) != zarva.get_pixel(*x, *y))
        .count();
    assert!(
        eltero > 5000,
        "a Szöveg panel sávja zárt fiók mellett is a kép fölött maradt: {eltero}"
    );
    Ok(())
}

/// A mappalista sorai: név, van-e gyermeke, kibontva van-e, köztes-e.
pub(super) fn mappasorok(p: &Proba) -> Vec<(String, bool, bool, bool)> {
    let mappak = p.app.get_mappak();
    (0..mappak.row_count())
        .filter_map(|i| mappak.row_data(i))
        .map(|sor| {
            (
                sor.nev.to_string(),
                sor.van_gyerek,
                sor.kibontva,
                sor.koztes,
            )
        })
        .collect()
}

/// Jobb kattintás a megnevezett mappasorra, majd valódi kattintás a helyi menü sorára.
pub(super) fn helyi_menubol(p: &mut Proba, mappa: &str, felirat: &str) -> Result<(), String> {
    let sorok = mappasorok(p);
    let sorszam = sorok
        .iter()
        .position(|(nev, _, _, _)| nev == mappa)
        .ok_or_else(|| format!("nincs ilyen mappasor: {mappa}, sorok: {sorok:?}"))?;
    let rajzoltak = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let gyujto = std::rc::Rc::clone(&rajzoltak);
    p.app.global::<MenuAllapot>().set_jelentsen(true);
    p.app
        .global::<MenuAllapot>()
        .on_megjelent(move |_, _, cim, _, x, y, _, magas| {
            gyujto.borrow_mut().push((cim.to_string(), x, y, magas));
        });
    rajz(&p.ablak);
    let pont = (
        60.0,
        p.app.get_mappafejlec_y() + 33.0 + 22.0 * sorszam as f32,
    );
    let position = LogicalPosition::new(pont.0, pont.1);
    let button = PointerEventButton::Right;
    for esemeny in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        p.app.window().dispatch_event(esemeny);
    }
    // a kirajzolt menüsorok jelzése 1 ezredmásodperces időzítőn érkezik
    slint::platform::update_timers_and_animations();
    rajz(&p.ablak);
    std::thread::sleep(Duration::from_millis(3));
    slint::platform::update_timers_and_animations();
    rajz(&p.ablak);
    let sor = rajzoltak
        .borrow()
        .iter()
        .find(|(cim, _, _, _)| cim == felirat)
        .cloned()
        .ok_or_else(|| {
            format!(
                "nincs ilyen menüsor: {felirat}, sorok: {:?}",
                rajzoltak.borrow()
            )
        })?;
    p.kattint((sor.1 + 40.0, sor.2 + sor.3 / 2.0));
    rajz(&p.ablak);
    Ok(())
}

#[test]
fn a_bal_fiok_gombja_es_a_zart_sav_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    const KESZLET: &str = "picasapy-bal-fiok-1001";
    const MERO: &str = "bal_fiok_kep_picasapy_1001.py";
    const NYITVA: &str = "1000/picasapy-bal-fiok-nyitva.png";
    const ZARVA: &str = "1000/picasapy-bal-fiok-zarva.png";
    let mappa = crate::kepernyokep::picasapy_referencia_mappa(KESZLET, MERO, None)?;
    for fajl in [NYITVA, ZARVA] {
        crate::kepernyokep::referencia_mappabol(&mappa, KESZLET, fajl, MERO)?;
    }
    let mut p = Proba::uj("1001-bal-fiok-kep")?;
    p.var(&MIND)?;
    // a referencia fotója 2:1 arányú és piros, a gomb területe a fotó
    // szélét is tartalmazza: a próba fotója ehhez igazodik (#1001)
    image::RgbImage::from_pixel(96, 48, image::Rgb([254, 0, 0]))
        .save(p.keptar.join("csalad").join("kutya.png"))
        .map_err(|hiba| hiba.to_string())?;
    nezo_nyit(&mut p);
    let nyitva = kepernyo(&mut p)?;
    // valódi Ctrl+9 zárja a fiókot, az átmenet lejár a kép előtt
    ctrl_betu(&mut p, "9");
    varj(&mut p);
    assert!(
        !p.app
            .global::<crate::felulet_generalt::BalFiokAllapot>()
            .get_nyitva(),
        "a Ctrl+9 nem zárta a bal fiókot"
    );
    let zarva = kepernyo(&mut p)?;

    let mut hibak = Vec::new();
    // a peremgomb területe nyitott és zárt fiók mellett, a zárt fiók melletti sáv
    for (allapot, py_kep, kep, hely, meret) in [
        (
            "bal-fiok-gomb-nyitva",
            NYITVA,
            &nyitva,
            (279, 315),
            (19, 20),
        ),
        ("bal-fiok-gomb-zarva", ZARVA, &zarva, (0, 315), (19, 20)),
        ("bal-fiok-zart-sav", ZARVA, &zarva, (0, 80), (28, 440)),
    ] {
        let elem = Elem {
            allapot,
            py_kep,
            py_hely: hely,
            hely,
            meret,
        };
        hibak.extend(merj(&mappa, kep, &elem)?);
    }
    assert!(hibak.is_empty(), "{hibak:?}");
    // ellenpróba: a kirajzolt képen a jel helyét a háttér színével
    // átfestve, azonos háttér mellett is bukjon a mérés, különben a
    // terület nem a gombot méri (#1001)
    let mut jel_nelkul = nyitva.clone();
    let hatter = *jel_nelkul.get_pixel(279, 315);
    for y in 317..333 {
        for x in 281..296 {
            jel_nelkul.put_pixel(x, y, hatter);
        }
    }
    let ellenproba = Elem {
        allapot: "bal-fiok-gomb-ellenproba",
        py_kep: NYITVA,
        py_hely: (279, 315),
        hely: (279, 315),
        meret: (19, 20),
    };
    assert!(
        merj(&mappa, &jel_nelkul, &ellenproba)?.is_some(),
        "a jellel átfestve a háttér sem lépte túl az 5 százalékot"
    );
    // nyitott állapotban a zárt referencia ugyanitt szintén eltér, tehát
    // a terület nem bármelyik állapotra zöld (#1001)
    let ellenproba_nyitva = Elem {
        allapot: "bal-fiok-gomb-ellenproba-nyitva",
        py_kep: ZARVA,
        py_hely: (279, 315),
        hely: (279, 315),
        meret: (19, 20),
    };
    assert!(
        merj(&mappa, &nyitva, &ellenproba_nyitva)?.is_some(),
        "nyitott fiók mellett a zárt referencia sem tért el"
    );
    Ok(())
}
