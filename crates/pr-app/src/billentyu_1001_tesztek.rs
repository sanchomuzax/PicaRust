//! A #1001 ablakszintű gyorsbillentyűi valódi billentyűeseményekkel, a teljes ablak próbapadján
//! (keresés, jobb fiók, mappaműveletek, menüsor bekötve). A viselkedés mércéje a futtatott
//! PicasaPy (`tests/kereso_billentyu_picasapy.py`, a mért állapotok a `meres.txt`-ben).

use image::RgbImage;

use super::opciok::{kepernyo, merj, opciok_gomb, Elem};
use super::*;
use crate::felulet::konyvtar_valtozas::mappamuvelet::teszt_mappa_ujraolvasas_db;
use crate::lemezen_megkeres_felulet::megnyitott_mappa;
use crate::{DiavetitesAllapot, IdorendAllapot, SzerkesztoAllapot, TulajdonsagAllapot};

const UJ_KEP: &str = "zz-uj.png";

fn ctrl_betu(p: &mut Proba, betu: &str) {
    let ctrl = SharedString::from(Key::Control);
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
    p.billentyu(betu.into());
    p.app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
}

/// A rácsba kattint: a billentyűzet a keresőmezőből a fő kezelőhöz kerül. A nyitott legördülő
/// elnyelné a kattintást, ezért előbb bezárja.
fn racsra_kattint(p: &mut Proba) {
    belyegkepre_kattint(p, 0);
}

/// Kétszer egymás után ugyanarra a bélyegképre kattintva a néző nyílna meg.
fn belyegkepre_kattint(p: &mut Proba, oszlop: usize) {
    p.app.global::<KeresoAllapot>().set_opciok_nyitva(false);
    rajz(&p.ablak);
    let kep = p.belyegkep_kattintasi_pont(oszlop);
    p.kattint(kep);
    rajz(&p.ablak);
    assert!(!p.app.get_nezo_nyitva(), "a kattintás a nézőt nyitotta meg");
}

fn opciok_nyitva(p: &Proba) -> bool {
    p.app.global::<KeresoAllapot>().get_opciok_nyitva()
}

fn opciok_gombra_kattint(p: &mut Proba) {
    rajz(&p.ablak);
    let gomb = opciok_gomb(p);
    p.kattint(gomb);
    rajz(&p.ablak);
}

/// Ctrl+F vagy F3, a név szerint.
fn kereso_billentyu(p: &mut Proba, billentyu: &str) {
    if billentyu == "F3" {
        p.billentyu(Key::F3.into());
    } else {
        ctrl_betu(p, "f");
    }
}

/// A kirajzolt kép vízszintes sávja az `y` sortól, `magas` képpont magasan.
fn sav(kep: &RgbImage, y: u32, magas: u32) -> Vec<u8> {
    image::imageops::crop_imm(kep, 0, y, kep.width(), magas)
        .to_image()
        .into_raw()
}

/// A felület eseményeinek feldolgozása és egy rajzolás.
fn utem(p: &mut Proba) {
    p.kezelo.utem(&p.app);
    rajz(&p.ablak);
}

/// Időzítők és ütemek futtatása: a léptetés megállását így lehet megfigyelni.
fn varj(p: &mut Proba) {
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
        utem(p);
    }
}

/// Ütemek, amíg a feltétel nem teljesül, hamis, ha a várakozási idő letelt.
fn varj_feltetelre(p: &mut Proba, feltetel: impl Fn(&Proba) -> bool) -> bool {
    let veg = Instant::now() + VARAKOZAS;
    loop {
        if feltetel(p) {
            return true;
        }
        if Instant::now() > veg {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
    }
}

#[test]
fn a_ctrl_f_es_az_f3_a_mezobe_visz_a_gepelt_betu_ott_jelenik_meg() -> Result<(), String> {
    let mut p = Proba::uj("1001-ugras")?;
    for billentyu in ["Ctrl+F", "F3"] {
        p.var(&MIND)?;
        // a kezdő és a fókuszt adó kattintás pontja körönként ugyanaz: egymás után
        // ugyanarra a pontra kattintva a néző nyílna meg dupla kattintásként
        belyegkepre_kattint(&mut p, 0);
        p.gepel("q");
        assert_eq!(p.mezo(), "q", "{billentyu}: a gépelt betű nem került be");
        rajz(&p.ablak);
        assert!(
            p.app.global::<KeresoAllapot>().get_mezo_fokuszban(),
            "{billentyu}: a gépelés nem vitte a fókuszt a mezőbe"
        );
        // a fókusz a rácsra kerül vissza, a szöveg elhagyva marad a mezőben
        belyegkepre_kattint(&mut p, 1);
        // a mezőben maradt, de elhagyott szöveg: a billentyű kijelöli, a gépelés lecseréli
        p.app.global::<KeresoAllapot>().set_szoveg("regi".into());
        p.app.global::<KeresoAllapot>().set_mezo_elhagyva(true);
        rajz(&p.ablak);
        if billentyu == "F3" {
            p.billentyu(Key::F3.into());
        } else {
            ctrl_betu(&mut p, "f");
        }
        assert!(opciok_nyitva(&p), "{billentyu}: a beállítások nem nyíltak meg");
        p.gepel("h");
        assert_eq!(p.mezo(), "h", "{billentyu}: a gépelt betű nem a kijelölt mezőbe került");
        // a rácsba kattintás csak a szűretlen rácson talál bélyegképet
        p.esc();
    }
    Ok(())
}

#[test]
fn a_masodik_ctrl_f_ures_mezoben_nem_zar_es_a_fokusz_marad() -> Result<(), String> {
    let mut p = Proba::uj("1001-ures")?;
    racsra_kattint(&mut p);
    ctrl_betu(&mut p, "f");
    ctrl_betu(&mut p, "f");
    assert!(opciok_nyitva(&p), "a második Ctrl+F bezárta a beállításokat");
    p.gepel("h");
    assert_eq!(p.mezo(), "h", "a fókusz nem maradt a mezőben");
    Ok(())
}

#[test]
fn aktiv_keresesbol_a_ctrl_f_es_az_f3_csak_zart_legordulonel_lep_ki() -> Result<(), String> {
    let mut p = Proba::uj("1001-kilep")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    ctrl_betu(&mut p, "f");
    p.gepel("hegy");
    p.var(&["hegy.png"])?;

    // nyitott beállítások mellett a mezőből egyik sem hat (PicasaPy, `meres.txt`)
    for billentyu in ["F3", "Ctrl+F"] {
        kereso_billentyu(&mut p, billentyu);
        assert_eq!(p.mezo(), "hegy", "nyitott legördülőnél a {billentyu} kilépett");
        assert!(opciok_nyitva(&p), "a {billentyu} bezárta a beállításokat");
    }
    // zárt beállításoknál az F3 a mezőből nem hat, a Ctrl+F kilép, a fókusz a mezőben marad
    opciok_gombra_kattint(&mut p);
    assert!(!opciok_nyitva(&p), "a gomb nem zárta be a beállításokat");
    p.billentyu(Key::F3.into());
    assert_eq!(p.mezo(), "hegy", "a mezőből az F3 kilépett");
    ctrl_betu(&mut p, "f");
    assert_eq!(p.mezo(), "", "a mező fókuszából a Ctrl+F nem lépett ki");
    assert!(!opciok_nyitva(&p), "a kilépés kinyitotta a beállításokat");
    p.var(&MIND)?;
    p.gepel("hegy");
    p.var(&["hegy.png"])?;

    // bekapcsolt Caps Lockkal a betű nagyként érkezik
    ctrl_betu(&mut p, "F");
    assert_eq!(p.mezo(), "", "Caps Lockkal a Ctrl+F nem lépett ki");
    p.var(&MIND)?;
    p.gepel("hegy");
    p.var(&["hegy.png"])?;

    // a rácsról, zárt beállításoknál: a fókusz a rácson marad, a gépelés nem a mezőbe megy
    for billentyu in ["F3", "Ctrl+F"] {
        racsra_kattint(&mut p);
        kereso_billentyu(&mut p, billentyu);
        assert_eq!(p.mezo(), "", "{billentyu} a rácsról nem lépett ki");
        p.var(&MIND)?;
        rajz(&p.ablak);
        assert!(
            !p.app.global::<KeresoAllapot>().get_mezo_fokuszban(),
            "{billentyu}: a mező fókuszban maradt a gépelés előtt"
        );
        p.gepel("x");
        assert_eq!(p.mezo(), "x", "{billentyu}: a gépelt betű nem került be");
        p.app.global::<KeresoAllapot>().invoke_torles();
        p.var(&MIND)?;
        p.kattint(MEZO);
        p.gepel("hegy");
        p.var(&["hegy.png"])?;
    }

    // a rácsról, nyitott beállításoknál egyik sem hat, aktív és inaktív keresésnél sem
    racsra_kattint(&mut p);
    opciok_gombra_kattint(&mut p);
    assert!(opciok_nyitva(&p), "a gomb nem nyitotta ki a beállításokat");
    for billentyu in ["F3", "Ctrl+F"] {
        kereso_billentyu(&mut p, billentyu);
        assert_eq!(p.mezo(), "hegy", "nyitott legördülőnél a {billentyu} kilépett");
        assert!(opciok_nyitva(&p), "a {billentyu} bezárta a beállításokat");
    }
    p.app.global::<KeresoAllapot>().invoke_torles();
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    p.app.global::<KeresoAllapot>().set_opciok_nyitva(true);
    rajz(&p.ablak);
    // nyitott beállításoknál a gépelés sem indul, a fókusz azon a vezérlőn áll
    for billentyu in ["F3", "Ctrl+F"] {
        kereso_billentyu(&mut p, billentyu);
        p.gepel("x");
        assert_eq!(p.mezo(), "", "a {billentyu} után a gépelés mégis ment");
        assert!(opciok_nyitva(&p), "a {billentyu} bezárta a beállításokat");
    }
    Ok(())
}

#[test]
fn a_konyvtari_f11_elrejti_a_menusort_a_nezoben_megmarad() -> Result<(), String> {
    let mut p = Proba::uj("1001-menusor")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    utem(&mut p);
    let ablakos = kepernyo(&mut p)?;
    p.billentyu(Key::F11.into());
    utem(&mut p);
    assert!(p.app.window().is_fullscreen(), "az F11 nem hatott");
    let teljes = kepernyo(&mut p)?;
    assert!(
        sav(&teljes, 0, 35) == sav(&ablakos, 29, 35),
        "teljes képernyőn a menüsor helyén nem az eszköztár áll"
    );

    p.billentyu(Key::F11.into());
    utem(&mut p);
    assert!(!p.app.window().is_fullscreen(), "nem váltott vissza");
    let vissza = kepernyo(&mut p)?;
    assert!(sav(&vissza, 0, 64) == sav(&ablakos, 0, 64), "a menüsor nem jött vissza");

    p.app.set_nezo_nyitva(true);
    rajz(&p.ablak);
    let nezo = kepernyo(&mut p)?;
    p.billentyu(Key::F11.into());
    assert!(p.app.window().is_fullscreen(), "a nézőben nem hatott");
    let nezo_teljes = kepernyo(&mut p)?;
    assert!(
        sav(&nezo_teljes, 0, 29) == sav(&nezo, 0, 29),
        "a nézőben teljes képernyőn eltűnt a menüsor"
    );
    Ok(())
}

#[test]
fn az_f11_nezoben_eszkozzel_is_hat_es_a_nagyra_nyitott_ablak_ugy_jon_vissza() -> Result<(), String>
{
    let mut p = Proba::uj("1001-f11")?;
    for eszkoz in ["", "crop"] {
        p.app.set_nezo_nyitva(true);
        p.app.set_szerkeszto_allapot(SzerkesztoAllapot {
            aktiv_eszkoz: eszkoz.into(),
            ..SzerkesztoAllapot::default()
        });
        p.app.window().set_maximized(true);
        rajz(&p.ablak);
        p.billentyu(Key::F11.into());
        assert!(p.app.window().is_fullscreen(), "az F11 nem hatott a nézőben, eszköz: {eszkoz:?}");
        // a teljes képernyő alatt az ablakkezelő törölheti a nagyra nyitott jelzőt
        p.app.window().set_maximized(false);
        p.billentyu(Key::F11.into());
        assert!(!p.app.window().is_fullscreen(), "az F11 nem váltott vissza");
        assert!(
            p.app.window().is_maximized(),
            "a nagyra nyitott ablak nem maradt az, eszköz: {eszkoz:?}"
        );
    }
    p.app.window().set_maximized(false);
    p.billentyu(Key::F11.into());
    assert!(p.app.window().is_fullscreen(), "a kis ablak nem váltott");
    p.billentyu(Key::F11.into());
    assert!(!p.app.window().is_fullscreen(), "nem váltott vissza");
    assert!(!p.app.window().is_maximized(), "a kis ablak nagyra nyílt");
    Ok(())
}

#[test]
fn szovegmezoben_vetitesnel_idorendben_es_nezoben_tiltott_billentyuk() -> Result<(), String> {
    let mut p = Proba::uj("1001-tiltott")?;
    p.kattint(MEZO);
    p.billentyu(Key::F11.into());
    assert!(!p.app.window().is_fullscreen(), "az F11 a mezőből hatott");
    ctrl_betu(&mut p, "0");
    utem(&mut p);
    let fiok = p.app.global::<TulajdonsagAllapot>().get_nyitva();
    assert!(!fiok, "a Ctrl+0 a mezőből hatott");

    racsra_kattint(&mut p);
    p.app.global::<DiavetitesAllapot>().set_nyitva(true);
    rajz(&p.ablak);
    p.billentyu(Key::F11.into());
    assert!(!p.app.window().is_fullscreen(), "az F11 vetítés alatt hatott");
    p.app.global::<DiavetitesAllapot>().set_nyitva(false);
    p.app.global::<IdorendAllapot>().set_nyitva(true);
    rajz(&p.ablak);
    p.billentyu(Key::F11.into());
    assert!(!p.app.window().is_fullscreen(), "az F11 az Időrendben hatott");
    p.app.global::<IdorendAllapot>().set_nyitva(false);

    p.app.set_nezo_nyitva(true);
    rajz(&p.ablak);
    ctrl_betu(&mut p, "0");
    ctrl_betu(&mut p, "f");
    utem(&mut p);
    let fiok = p.app.global::<TulajdonsagAllapot>().get_nyitva();
    assert!(!fiok, "a Ctrl+0 a nézőben hatott");
    assert!(!opciok_nyitva(&p), "a Ctrl+F a nézőben hatott");
    Ok(())
}

#[test]
fn a_ctrl_0_a_jobb_fiokot_nyitja_es_zarja() -> Result<(), String> {
    let mut p = Proba::uj("1001-fiok")?;
    racsra_kattint(&mut p);
    utem(&mut p);
    let teljes_racs = p.app.get_racs_szelesseg();
    for kor in 1..=2 {
        ctrl_betu(&mut p, "0");
        utem(&mut p);
        let fiok = p.app.global::<TulajdonsagAllapot>().get_nyitva();
        assert!(fiok, "{kor}. körben a Ctrl+0 nem nyitotta a fiókot");
        assert!(
            p.app.get_racs_szelesseg() <= teljes_racs - 200.0,
            "{kor}. körben a panel nem látszik: {} a {teljes_racs} helyett",
            p.app.get_racs_szelesseg()
        );
        ctrl_betu(&mut p, "0");
        utem(&mut p);
        let fiok = p.app.global::<TulajdonsagAllapot>().get_nyitva();
        assert!(!fiok, "{kor}. körben a Ctrl+0 nem zárta a fiókot");
        assert_eq!(p.app.get_racs_szelesseg(), teljes_racs, "{kor}. kör");
    }
    Ok(())
}

#[test]
fn az_f5_a_megnyitott_mappat_olvassa_ujra() -> Result<(), String> {
    let mut p = Proba::uj("1001-f5")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    let mappa = megnyitott_mappa(&p.app).ok_or("nincs megnyitott mappa")?;
    // a másodpercenkénti mappafigyelő áll, hogy csak az F5 olvashassa be az új képet
    let jelzo = std::sync::Arc::clone(&p.kezelo.figyelo_olvasas);
    let _figyelo_all = jelzo.athelyezes_zar();
    kepet_ir(&mappa.join(UJ_KEP), [200, 40, 40])?;
    let latszik = |p: &Proba| p.lathato().iter().any(|nev| nev == UJ_KEP);
    for _ in 0..60 {
        p.kezelo.utem(&p.app);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!latszik(&p), "az új kép F5 nélkül is megjelent");

    p.billentyu(Key::F5.into());
    let veg = Instant::now() + VARAKOZAS;
    while !latszik(&p) {
        if Instant::now() > veg {
            return Err(format!("az F5 után sincs új kép: {:?}", p.lathato()));
        }
        p.kezelo.utem(&p.app);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

/// A felület ütemei addig, amíg az újraolvasások be nem futnak, és még egy kicsit utána.
fn olvasasok_utan(p: &mut Proba, mappa: &Path, legalabb: usize) -> Result<usize, String> {
    let veg = Instant::now() + VARAKOZAS;
    while teszt_mappa_ujraolvasas_db(mappa) < legalabb {
        if Instant::now() > veg {
            return Err(format!("nem futott be {legalabb} újraolvasás"));
        }
        p.kezelo.utem(&p.app);
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..100 {
        p.kezelo.utem(&p.app);
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(teszt_mappa_ujraolvasas_db(mappa))
}

#[test]
fn a_lenyomva_tartott_f5_egy_futo_es_egy_varakozo_olvasast_indit() -> Result<(), String> {
    let mut p = Proba::uj("1001-f5-sor")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    let mappa = megnyitott_mappa(&p.app).ok_or("nincs megnyitott mappa")?;
    let jelzo = std::sync::Arc::clone(&p.kezelo.figyelo_olvasas);
    let _figyelo_all = jelzo.athelyezes_zar();
    let elotte = teszt_mappa_ujraolvasas_db(&mappa);

    // a billentyű ismétlései a felület egyetlen üteme előtt érkeznek
    let f5 = SharedString::from(Key::F5);
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: f5.clone() });
    for _ in 0..4 {
        ablak.dispatch_event(WindowEvent::KeyPressRepeated { text: f5.clone() });
    }
    ablak.dispatch_event(WindowEvent::KeyReleased { text: f5 });
    let db = olvasasok_utan(&mut p, &mappa, elotte + 2)? - elotte;
    assert_eq!(db, 2, "öt leütésből egy futó és egy várakozó olvasás kell");

    // a sor kiürülése után az új leütés új olvasást indít, a friss tartalommal
    kepet_ir(&mappa.join(UJ_KEP), [200, 40, 40])?;
    p.billentyu(Key::F5.into());
    olvasasok_utan(&mut p, &mappa, elotte + 3)?;
    assert!(p.lathato().iter().any(|nev| nev == UJ_KEP), "nincs új kép");
    Ok(())
}

#[test]
fn az_f5_nezoben_albumban_es_mappa_nelkul_tiltott() -> Result<(), String> {
    let mut p = Proba::uj("1001-f5-tiltott")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    let mappa = megnyitott_mappa(&p.app).ok_or("nincs megnyitott mappa")?;
    let elotte = teszt_mappa_ujraolvasas_db(&mappa);

    p.app.set_nezo_nyitva(true);
    rajz(&p.ablak);
    p.billentyu(Key::F5.into());
    utem(&mut p);
    p.app.set_nezo_nyitva(false);
    p.app.set_aktiv_album("]star".into());
    rajz(&p.ablak);
    p.billentyu(Key::F5.into());
    utem(&mut p);
    p.app.set_aktiv_album("".into());
    let mappak = p.app.get_mappak();
    p.app.set_mappak(slint::ModelRc::default());
    p.billentyu(Key::F5.into());
    utem(&mut p);
    p.app.set_mappak(mappak);
    let db = olvasasok_utan(&mut p, &mappa, elotte)? - elotte;
    assert_eq!(db, 0, "a tiltott helyzetek egyikében az F5 újraolvasott");

    // ellenpróba: rendes könyvtári nézetben hat
    p.billentyu(Key::F5.into());
    olvasasok_utan(&mut p, &mappa, elotte + 1)?;
    Ok(())
}

#[test]
fn a_ctrl_f_utani_mezo_es_szomszedai_a_picasapy_kepevel_egyeznek() -> Result<(), String> {
    const KESZLET: &str = "picasapy-kereso-billentyu";
    const MERO: &str = "kereso_billentyu_picasapy.py";
    const KEP: &str = "1000/picasapy-ctrl-f.png";
    let mappa = crate::kepernyokep::picasapy_referencia_mappa(KESZLET, MERO, None)?;
    crate::kepernyokep::referencia_mappabol(&mappa, KESZLET, KEP, MERO)?;
    let mut p = Proba::uj("1001-kep")?;
    p.var(&MIND)?;
    racsra_kattint(&mut p);
    ctrl_betu(&mut p, "f");
    let kep = kepernyo(&mut p)?;
    p.app.global::<KeresoAllapot>().set_opciok_nyitva(false);
    racsra_kattint(&mut p);
    p.billentyu(Key::F11.into());
    utem(&mut p);
    let teljes = kepernyo(&mut p)?;

    let mut hibak = Vec::new();
    for (allapot, hely, meret) in [
        ("kereso-ctrl-f-mezo", (638, 36), (315, 24)),
        ("kereso-ctrl-f-legordulo", (673, 64), (280, 101)),
        ("kereso-ctrl-f-eszkoztar-szomszed", (395, 29), (605, 35)),
    ] {
        let elem = Elem {
            allapot,
            py_kep: KEP,
            py_hely: hely,
            hely,
            meret,
        };
        hibak.extend(merj(&mappa, &kep, &elem)?);
    }
    // a menüsor helyére csúszott tartalom: az eszköztár bal oldala és az oldalsáv teteje
    for (allapot, hely, meret) in [
        ("kereso-f11-eszkoztar-bal", (0, 0), (390, 35)),
        ("kereso-f11-oldalsav-teteje", (0, 35), (240, 100)),
    ] {
        let elem = Elem {
            allapot,
            py_kep: "1000/picasapy-f11.png",
            py_hely: hely,
            hely,
            meret,
        };
        hibak.extend(merj(&mappa, &teljes, &elem)?);
    }
    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}

/// A mappalista sorai: név, van-e gyermeke, kibontva van-e, köztes-e.
fn mappasorok(p: &Proba) -> Vec<(String, bool, bool, bool)> {
    let mappak = p.app.get_mappak();
    (0..mappak.row_count())
        .filter_map(|i| mappak.row_data(i))
        .map(|sor| (sor.nev.to_string(), sor.van_gyerek, sor.kibontva, sor.koztes))
        .collect()
}

/// Jobb kattintás a megnevezett mappasorra, majd valódi kattintás a helyi menü sorára.
fn helyi_menubol(p: &mut Proba, mappa: &str, felirat: &str) -> Result<(), String> {
    let sorok = mappasorok(p);
    let sorszam = sorok
        .iter()
        .position(|(nev, _, _, _)| nev == mappa)
        .ok_or_else(|| format!("nincs ilyen mappasor: {mappa}, sorok: {sorok:?}"))?;
    let rajzoltak = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let gyujto = std::rc::Rc::clone(&rajzoltak);
    p.app.global::<MenuAllapot>().set_jelentsen(true);
    p.app.global::<MenuAllapot>().on_megjelent(move |_, _, cim, _, x, y, _, magas| {
        gyujto.borrow_mut().push((cim.to_string(), x, y, magas));
    });
    rajz(&p.ablak);
    let pont = (60.0, p.app.get_mappafejlec_y() + 33.0 + 22.0 * sorszam as f32);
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
    let sor = rajzoltak.borrow().iter().find(|(cim, _, _, _)| cim == felirat).cloned()
        .ok_or_else(|| format!("nincs ilyen menüsor: {felirat}, sorok: {:?}", rajzoltak.borrow()))?;
    p.kattint((sor.1 + 40.0, sor.2 + sor.3 / 2.0));
    rajz(&p.ablak);
    Ok(())
}

#[test]
fn a_fa_helyi_menuje_az_osszes_agat_kibontja_es_osszecsukja() -> Result<(), String> {
    let mut p = Proba::uj_tovabbi("1001-fa", &["csalad/also/kep.png", "nyaralas/aleg/masik.png"])?;
    p.app.invoke_nezet_menu_valasztva("menuViewTreeView".into());
    utem(&mut p);
    let elotte = mappasorok(&p);
    assert!(elotte.iter().any(|(_, gyerek, _, koztes)| *gyerek && *koztes),
        "nincs köztes mappasor a fában: {elotte:?}");
    let koztes = elotte
        .iter()
        .find(|(_, gyerek, _, koztes)| *gyerek && *koztes)
        .map(|(nev, _, _, _)| nev.clone())
        .ok_or("nincs köztes sor")?;

    helyi_menubol(&mut p, &koztes, "Az összes részletes nézete")?;
    utem(&mut p);
    let kibontva = mappasorok(&p);
    assert!(kibontva.len() > elotte.len(), "a kibontás nem hozott új sort: {kibontva:?}");
    assert!(kibontva.iter().all(|(_, gyerek, nyitva, _)| !gyerek || *nyitva),
        "maradt csukott ág: {kibontva:?}");

    helyi_menubol(&mut p, &koztes, "Az összes kicsinyítése")?;
    utem(&mut p);
    let csukva = mappasorok(&p);
    assert!(csukva.iter().all(|(_, _, nyitva, _)| !nyitva), "maradt kibontott ág: {csukva:?}");
    assert!(csukva.len() < kibontva.len(), "a csukás nem vett el sort: {csukva:?}");
    // a gyökér újranyitása után a mélyebb ágak is csukva állnak, nem csak a gyökér csukódott
    p.app.invoke_fa_ag_kapcsol(0);
    utem(&mut p);
    let ujra = mappasorok(&p);
    assert!(ujra.len() > csukva.len(), "a gyökér nem nyílt újra: {ujra:?}");
    assert!(ujra[1..].iter().all(|(_, _, nyitva, _)| !nyitva),
        "a mélyebb ág kibontva maradt: {ujra:?}");
    assert!(ujra.len() < kibontva.len(), "a mélyebb sorok is látszanak: {ujra:?}");
    Ok(())
}

#[test]
fn a_mappalistan_gepelt_betu_a_keresobe_ugrik() -> Result<(), String> {
    let mut p = Proba::uj("1001-gepelt")?;
    p.var(&MIND)?;
    let sorok = mappasorok(&p);
    assert!(!sorok.is_empty(), "üres a mappalista");
    p.kattint((60.0, p.app.get_mappafejlec_y() + 33.0));
    rajz(&p.ablak);
    p.gepel("hegy");
    assert_eq!(p.mezo(), "hegy", "a gépelt betűk nem a keresőbe mentek");
    rajz(&p.ablak);
    assert!(p.app.global::<KeresoAllapot>().get_mezo_fokuszban(),
        "a keresőmező gépelés után sem kapott fókuszt");
    p.var(&["hegy.png"])?;
    // a kijelölt rész cserélődik: a fókusz előbb visszakerül a rácsra
    belyegkepre_kattint(&mut p, 0);
    let kereso = p.app.global::<KeresoAllapot>();
    kereso.set_kijeloles_horgony(0);
    kereso.set_kijeloles_kurzor(4);
    p.gepel("k");
    assert_eq!(p.mezo(), "k", "a kijelölt rész nem cserélődött");
    // a rácson gépelt betű visszavonható, mint a PicasaPy `searchField.insert` után
    rajz(&p.ablak);
    ctrl_betu(&mut p, "z");
    assert_eq!(p.mezo(), "hegy", "a Ctrl+Z nem hozta vissza az előző szöveget");
    Ok(())
}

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
    assert!(varj_feltetelre(&mut p, |p| p.app.get_nezo_cim().ends_with("Árvíz.png")),
        "a Ctrl+F9 nem ért az utolsó képig: {}", p.app.get_nezo_cim());
    varj(&mut p);
    assert!(p.app.get_nezo_cim().ends_with("Árvíz.png"),
        "a léptetés nem állt meg az utolsó képen: {}", p.app.get_nezo_cim());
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
    assert!(varj_feltetelre(&mut p, |p| p.app.get_szerkeszto_allapot().szerkesztheto),
        "a kézzel lapozott kép nem töltődött be");
    varj(&mut p);
    assert!(p.app.get_nezo_cim().ends_with("tenger-este.png"),
        "a kézi lapozás nem állította le a léptetés: {}", p.app.get_nezo_cim());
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
    assert_eq!(p.app.get_nezo_cim().as_str(), elso, "nézőn kívüli Ctrl+F9 léptetett");
    // bezárás után a léptetés megáll, újranyitás után sem lép tovább
    p.ctrl(Key::F9);
    p.esc();
    assert!(!p.app.get_nezo_nyitva(), "az Esc nem zárta be a nézőt");
    nezo_nyit(&mut p);
    varj(&mut p);
    assert_eq!(p.app.get_nezo_cim().as_str(), elso,
        "a bezárt néző léptetése újranyitás után folytatódott");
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
    std::fs::write(p.keptar.join("csalad").join("tenger-este.png"), b"ez nem kep")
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
        .map(|cim| cim.rsplit('/').next().unwrap_or(cim))
        .collect();
    assert_eq!(nevek, ["kutya.png", "tenger-este.png", "Árvíz.png"],
        "a köztes lépések nem a várt sorrendben jöttek");
    varj(&mut p);
    assert!(p.app.get_nezo_cim().ends_with("Árvíz.png"),
        "a léptetés nem állt meg az utolsó képen: {}", p.app.get_nezo_cim());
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
    assert!(varj_feltetelre(&mut p, |p| p.app.get_szerkeszto_allapot().szerkesztheto),
        "az első kép nem töltődött be");
    varj(&mut p);
    assert!(p.app.get_nezo_cim().ends_with("kutya.png"),
        "a Bal nyíl után a léptetés nem állt meg: {}", p.app.get_nezo_cim());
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
    assert!(varj_feltetelre(&mut p, |p| p.app.get_nezo_cim().ends_with("Árvíz.png")),
        "a Ctrl+F9 eszközzel nem ért az utolsó képig: {}", p.app.get_nezo_cim());
    Ok(())
}
