//! A #1001 nézőbeli billentyűi: a Ctrl+F9 léptetése és leállítása, a gépelés hatóköre, a Delete.

use super::*;

/// Dupla kattintás az első bélyegképre: a néző nyílik meg, mint a PicasaPy-ban.
fn nezo_nyit(p: &mut Proba) {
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
