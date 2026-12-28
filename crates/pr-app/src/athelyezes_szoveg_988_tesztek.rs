//! A Szöveg másolása és beillesztése valódi menükattintással (#988).

use super::*;

fn szoveg_vagolap(k: &Kepernyo) -> String {
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .get_szoveg_vagolap()
        .to_string()
}

fn szoveg_vagolap_van(k: &Kepernyo) -> bool {
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .get_szoveg_vagolap_van()
}

fn kijelolt_szoveg_van(k: &Kepernyo) -> bool {
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .get_kijelolt_szoveg_van()
}

/// A háttérszálak (olvasás, írás) eredménye beér.
fn pihen(k: &mut Kepernyo) {
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(20));
        k.utemek(1);
    }
}

fn menut_zar(k: &mut Kepernyo) {
    k.proba.app.global::<crate::MenuAllapot>().invoke_zarj();
    k.utemek(2);
}

fn tiltott(k: &Kepernyo, azonosito: &str) -> Result<bool, String> {
    Ok(menu_tetel(k, azonosito)?.2)
}

fn dupla_kattintas(k: &mut Kepernyo, (x, y): (f32, f32)) {
    k.rajzol();
    let ablak = k.proba.app.window();
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    for _ in 0..2 {
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    }
    k.utemek(3);
}

fn nyil(k: &mut Kepernyo, billentyu: Key) {
    let ablak = k.proba.app.window();
    let text = slint::SharedString::from(billentyu);
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    k.utemek(3);
}

/// A nézőben látszó kép, a filmszalag aktuális cellája szerint.
fn nezoben_latszik(k: &Kepernyo) -> Option<PathBuf> {
    let filmszalag = k.proba.app.get_nezo_filmszalag();
    (0..filmszalag.row_count())
        .filter_map(|index| filmszalag.row_data(index))
        .find(|cella| cella.aktualis)
        .map(|cella| PathBuf::from(cella.ut.as_str()))
}

#[test]
fn a_masolt_szovegreteg_a_masik_kepre_kerul() -> Eredmeny {
    let mut k = kepernyo("988-reteg-masik")?;
    retegek_megirasa(&k)?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["a 1.jpg"])?;
    menubol(&mut k, "menuEditCopyText")?;
    k.var("a réteg a szövegvágólapra kerül", szoveg_vagolap_van)?;

    kijelol(&mut k, &["b.jpg"])?;
    menubol(&mut k, "menuEditPasteText")?;

    k.var("az A kép rétege a B képre kerül", |_| {
        reteg(&forras, "b.jpg").as_deref() == Some("A-reteg")
    })?;
    assert_eq!(reteg(&forras, "a 1.jpg").as_deref(), Some("A-reteg"));
    Ok(())
}

#[test]
fn puffer_nelkul_az_elso_kijelolt_retege_megy_a_tobbire() -> Eredmeny {
    let mut k = kepernyo("988-reteg-puffer-nelkul")?;
    retegek_megirasa(&k)?;
    let forras = k.forras.clone();
    let indulo = fs::read(forras.join(".picasa.ini")).map_err(|e| e.to_string())?;
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["a 1.jpg", "b.jpg", "c.jpg"])?;

    menubol(&mut k, "menuEditPasteText")?;

    k.var("a harmadik kép is megkapja", |_| {
        reteg(&forras, "c.jpg").is_some()
    })?;
    for kep in ["a 1.jpg", "b.jpg", "c.jpg"] {
        assert_eq!(reteg(&forras, kep).as_deref(), Some("A-reteg"), "{kep}");
    }
    // a köteg egyetlen írás: a mentés a beillesztés előtti állapot, nem egy köztes
    let mentes = fs::read(forras.join(".picasa.ini.bak")).map_err(|e| e.to_string())?;
    assert_eq!(mentes, indulo);
    k.var("az átvett réteg a vágólapra is kerül", |k| {
        szoveg_vagolap(k) == "A-reteg"
    })
}

#[test]
fn reteg_nelkuli_elso_kepnel_a_beillesztes_lefut_es_semmit_nem_ir() -> Eredmeny {
    let mut k = kepernyo("988-reteg-ures-elso")?;
    retegek_megirasa(&k)?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["a 1.jpg", "b.jpg"])?;
    menu_nyit(&mut k)?;
    menu_allapotra_var(&mut k, "menuEditPasteText", false)?;
    pihen(&mut k);

    // a nyitott menü még a régi állapotból él, a réteg pedig közben eltűnt az első képről
    let csak_a_b: &[u8] = b"[b.jpg]\r\ntext=B-reteg\r\ntextactive=1\r\n";
    ir(&forras.join(".picasa.ini"), csak_a_b)?;
    tetelre_kattint(&mut k, "menuEditPasteText")?;

    // a parancs lefutott: észrevette, hogy az első képen nincs réteg
    k.var("a jelző az első kép mostani állapotát mutatja", |k| {
        !kijelolt_szoveg_van(k)
    })?;
    pihen(&mut k);
    let ini = fs::read(forras.join(".picasa.ini")).map_err(|e| e.to_string())?;
    assert_eq!(ini, csak_a_b, "réteg nélkül nincs írás");
    assert!(!szoveg_vagolap_van(&k));
    Ok(())
}

#[test]
fn reteg_nelkuli_kepnel_a_masolas_lefut_es_a_vagolap_marad() -> Eredmeny {
    let mut k = kepernyo("988-reteg-ures-masolas")?;
    retegek_megirasa(&k)?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    let felulet = k.proba.app.global::<AthelyezesAllapot>();
    felulet.set_szoveg_vagolap("korábbi réteg".into());
    felulet.set_szoveg_vagolap_van(true);
    kijelol(&mut k, &["b.jpg"])?;
    menu_nyit(&mut k)?;
    menu_allapotra_var(&mut k, "menuEditCopyText", false)?;
    pihen(&mut k);

    ir(&forras.join(".picasa.ini"), b"[b.jpg]\r\nstar=yes\r\n")?;
    tetelre_kattint(&mut k, "menuEditCopyText")?;

    k.var("a másolás lefutott: nincs réteg a képen", |k| {
        !kijelolt_szoveg_van(k)
    })?;
    assert_eq!(szoveg_vagolap(&k), "korábbi réteg");
    Ok(())
}

#[test]
fn videoval_kezdodo_kijelolesnel_a_szoveg_tetelek_a_picasapyt_kovetik() -> Eredmeny {
    let mut k = kepernyo_tovabbival("988-reteg-video", &["0.mp4"])?;
    retegek_megirasa(&k)?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["0.mp4", "a 1.jpg"])?;
    menu_nyit(&mut k)?;
    pihen(&mut k);
    // az első kijelölt a videó: nincs mit másolni, vágólap nélkül beilleszteni sem
    assert!(tiltott(&k, "menuEditCopyText")?);
    assert!(tiltott(&k, "menuEditPasteText")?);
    menut_zar(&mut k);

    kijelol(&mut k, &["b.jpg"])?;
    menubol(&mut k, "menuEditCopyText")?;
    k.var("a B réteg a vágólapra kerül", |k| {
        szoveg_vagolap(k) == "B-reteg"
    })?;

    // vágólapon levő réteggel a beillesztés él, a videó kimarad belőle
    kijelol(&mut k, &["0.mp4", "a 1.jpg"])?;
    menu_nyit(&mut k)?;
    pihen(&mut k);
    assert!(tiltott(&k, "menuEditCopyText")?);
    tetelre_kattint(&mut k, "menuEditPasteText")?;
    k.var("a kép megkapja a réteget", |_| {
        reteg(&forras, "a 1.jpg").as_deref() == Some("B-reteg")
    })?;
    assert_eq!(reteg(&forras, "0.mp4"), None);
    Ok(())
}

#[test]
fn uj_szovegreteg_utan_a_menu_a_mostani_kepet_tukrozi() -> Eredmeny {
    let mut k = kepernyo("988-jelzo-uj-reteg")?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["b.jpg"])?;
    menu_nyit(&mut k)?;
    pihen(&mut k);
    assert!(tiltott(&k, "menuEditCopyText")?);
    assert!(tiltott(&k, "menuEditPasteText")?);
    menut_zar(&mut k);

    // a Szöveg eszköz rétege a lemezre kerül, a kijelölés nem változik
    ir(
        &forras.join(".picasa.ini"),
        b"[b.jpg]\r\ntext=Uj-reteg\r\ntextactive=1\r\n",
    )?;
    menubol(&mut k, "menuEditCopyText")?;

    k.var("az új réteg a szövegvágólapra kerül", |k| {
        szoveg_vagolap(k) == "Uj-reteg"
    })
}

#[test]
fn lapozas_utan_a_menu_a_nezoben_latszo_kepet_tukrozi() -> Eredmeny {
    let mut k = kepernyo("988-jelzo-lapozas")?;
    let forras = k.forras.clone();
    ir(
        &forras.join(".picasa.ini"),
        b"[b.jpg]\r\ntext=B-reteg\r\ntextactive=1\r\n",
    )?;
    mappaba(&mut k, &forras)?;
    let pont = k.cella(&forras.join("b.jpg"))?;
    dupla_kattintas(&mut k, pont);
    k.var("a néző a B képpel nyílik meg", |k| {
        k.proba.app.get_nezo_nyitva() && nezoben_latszik(k) == Some(k.forras.join("b.jpg"))
    })?;

    nyil(&mut k, Key::RightArrow);
    k.var("a néző a C képre lapoz", |k| {
        nezoben_latszik(k) == Some(k.forras.join("c.jpg"))
    })?;
    menu_nyit(&mut k)?;
    menu_allapotra_var(&mut k, "menuEditCopyText", true)?;
    pihen(&mut k);
    assert!(tiltott(&k, "menuEditCopyText")?, "a C képen nincs réteg");
    assert!(tiltott(&k, "menuEditPasteText")?);
    menut_zar(&mut k);

    nyil(&mut k, Key::LeftArrow);
    k.var("a néző visszalapoz a B képre", |k| {
        nezoben_latszik(k) == Some(k.forras.join("b.jpg"))
    })?;
    menubol(&mut k, "menuEditCopyText")?;
    k.var("a látott kép rétege a vágólapra kerül", |k| {
        szoveg_vagolap(k) == "B-reteg"
    })
}
