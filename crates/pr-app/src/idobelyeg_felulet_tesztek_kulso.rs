//! A háttéresemény után a főablakra került billentyűk útja, a nyomva tartott szóköz és a nyílról
//! lehúzott egér (#912), a futó PicasaPy mérése szerint (`maradek.txt`).

use slint::platform::Key;

use super::maradek::{hatteresemeny, maradek_meres, percek};
use super::mezo::{egy_kep, mezo_pont};
use super::*;
use crate::ures_allapot::tesztek::ProbaOra;

/// A fókuszkeret színe (a `Gomb`-ok, a rádiógombok és az időmező kerete).
const KERET: slint::Rgb8Pixel = slint::Rgb8Pixel {
    r: 0x69,
    g: 0x86,
    b: 0x97,
};

/// A vezérlők téglalapja a párbeszédben: `(x, y, szélesség, magasság)`.
type Teglalap = (usize, usize, usize, usize);
const OK: Teglalap = (368, 237, 80, 25);
const MEGSE: Teglalap = (454, 237, 80, 25);
const DATUM: Teglalap = (148, 118, 252, 25);
const IDO: Teglalap = (408, 118, 126, 25);
const ELTOLAS: Teglalap = (12, 163, 14, 14);
const ELOZO_HONAP: Teglalap = (14, 72, 80, 25);
const KOVETKEZO_HONAP: Teglalap = (238, 72, 80, 25);

fn kivagas(proba: &Proba, (x, y, szelesseg, magassag): Teglalap) -> Vec<slint::Rgb8Pixel> {
    let (dx, dy) = parbeszed_origo(680);
    let kep = rajzol(proba, 680);
    (dy as usize + y..dy as usize + y + magassag)
        .flat_map(|sor| {
            let kezd = sor * 1000 + dx as usize + x;
            kep[kezd..kezd + szelesseg].to_vec()
        })
        .collect()
}

fn keretpontok(proba: &Proba, teglalap: Teglalap) -> usize {
    kivagas(proba, teglalap)
        .iter()
        .filter(|&&pont| pont == KERET)
        .count()
}

/// Kattintás a párbeszéd egy pontján.
fn kattint_benne(proba: &mut Proba, x: f32, y: f32) {
    let (dx, dy) = parbeszed_origo(680);
    kattint_ponton(proba, dx + x, dy + y);
}

fn kattint_datumgombra(proba: &mut Proba) {
    kattint_benne(proba, 274.0, 130.5);
    rajzol(proba, 680);
}

fn kattint_idomezore(proba: &mut Proba) {
    let (x, y) = mezo_pont(54.0);
    kattint_ponton(proba, x, y);
}

fn esemeny(proba: &mut Proba, esemeny: WindowEvent) {
    proba.app.window().dispatch_event(esemeny);
    utemek(proba, 1);
}

fn szokoz_le(proba: &mut Proba) {
    esemeny(proba, WindowEvent::KeyPressed { text: " ".into() });
}

/// Az operációs rendszer ismétlése, ahogy a winit háttér küldi.
fn szokoz_ismetel(proba: &mut Proba, db: usize) {
    for _ in 0..db {
        esemeny(proba, WindowEvent::KeyPressRepeated { text: " ".into() });
    }
}

fn szokoz_fel(proba: &mut Proba) {
    esemeny(proba, WindowEvent::KeyReleased { text: " ".into() });
}

#[test]
fn a_jegy_912_fokuszvesztes_utan_az_elso_tab_a_valodi_fokuszt_viszi() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-elso-tab")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    assert_eq!(
        keretpontok(&proba, MEGSE),
        0,
        "az ellenpróba keretet talált"
    );
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Tab);
    assert!(keretpontok(&proba, MEGSE) > 0, "a Mégse nem kapott fókuszt");
    assert_eq!(keretpontok(&proba, OK), 0);
    Ok(())
}

/// Keretet csak billentyűs fókuszváltás ad (a Qt `visualFocus`-a): az egérrel használt vezérlőn a
/// háttéresemény utáni más billentyű nem rajzol keretet.
#[test]
fn a_jegy_912_hatteresemeny_utan_mas_billentyu_nem_rajzol_keretet() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-keret")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    kattint_benne(&mut proba, 13.0, 170.0);
    let elotte = kivagas(&proba, ELTOLAS);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Delete);
    assert!(
        kivagas(&proba, ELTOLAS) == elotte,
        "keret jelent meg a rádiógombon"
    );

    // ugyanez a naptár egérrel használt lapozógombján
    kattint_datumgombra(&mut proba);
    kattint_benne(&mut proba, 54.0, 84.0);
    let kint = LogicalPosition::new(5.0, 5.0);
    esemeny(&mut proba, WindowEvent::PointerMoved { position: kint });
    assert_eq!(keretpontok(&proba, ELOZO_HONAP), 0);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, "x");
    assert_eq!(
        keretpontok(&proba, ELOZO_HONAP),
        0,
        "keret jelent meg a naptár gombján"
    );
    Ok(())
}

#[test]
fn a_jegy_912_kulso_tabbal_elert_idomezoben_a_kurzor_a_vegen_all() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-kurzor")?;
    kijelol(&mut proba, &[0]);

    // előre: a kurzor a mező közepén maradt, a fókusz a dátumgombra került
    nyit(&mut proba);
    kattint_idomezore(&mut proba);
    shift_tab(&mut proba);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Backspace);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:30:0", "Tab");
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    // vissza: a háttéresemény alatt lenyomva tartott Shift mellett Tab
    nyit(&mut proba);
    kattint_idomezore(&mut proba);
    kattint_benne(&mut proba, 13.0, 170.0);
    let shift: SharedString = Key::Shift.into();
    let le = WindowEvent::KeyPressed {
        text: shift.clone(),
    };
    esemeny(&mut proba, le);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Tab);
    esemeny(&mut proba, WindowEvent::KeyReleased { text: shift });
    assert!(keretpontok(&proba, IDO) > 0, "a mező nem kapott fókuszt");
    billentyu(&mut proba, Key::Backspace);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), "14:30:0", "Shift+Tab");

    // a Backtab billentyű is visszafelé lép
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Backtab);
    assert!(keretpontok(&proba, DATUM) > 0, "Backtab");
    Ok(())
}

#[test]
fn a_jegy_912_a_nyomva_tartott_szokoz_egyet_lep_es_nem_ragad_be() -> Eredmeny {
    let meres = maradek_meres()?;
    let vart = "szokoz tartva kovetkezo csak_lenyomas: lenyomva[honap=2022-5 nyitva=True] \
                ismetelve[honap=2022-5 nyitva=True] felengedve[honap=2022-6 nyitva=True]";
    assert!(meres.lines().any(|sor| sor == vart), "{vart}");
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-szokoz")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    kattint_datumgombra(&mut proba);
    shift_tab(&mut proba);
    let honap = allapot(&proba).get_naptar_honap();
    let lepes = |proba: &Proba| allapot(proba).get_naptar_honap() - honap;

    szokoz_le(&mut proba);
    szokoz_ismetel(&mut proba, 8);
    szokoz_fel(&mut proba);
    assert_eq!(lepes(&proba), 1, "folyamatos tartás");

    // a lenyomás előtt elvesztett fókusz: a külső lépés után az ismétlés sem lép
    hatteresemeny(&mut proba);
    szokoz_le(&mut proba);
    szokoz_ismetel(&mut proba, 3);
    szokoz_fel(&mut proba);
    assert_eq!(lepes(&proba), 2, "fókuszvesztés a lenyomás előtt");

    // tartás közben elvesztett fókusz
    szokoz_le(&mut proba);
    hatteresemeny(&mut proba);
    szokoz_ismetel(&mut proba, 3);
    szokoz_fel(&mut proba);
    assert_eq!(lepes(&proba), 3, "fókuszvesztés tartás közben");

    // a felengedés a főablakra jut: a következő szóközök ettől még lépnek
    szokoz_le(&mut proba);
    hatteresemeny(&mut proba);
    szokoz_fel(&mut proba);
    for _ in 0..2 {
        szokoz_le(&mut proba);
        szokoz_fel(&mut proba);
    }
    assert_eq!(lepes(&proba), 6, "beragadt szóköz");
    Ok(())
}

#[test]
fn a_jegy_912_a_datumgombon_tartott_szokoz_csak_megnyit() -> Eredmeny {
    let meres = maradek_meres()?;
    let vart = "szokoz tartva datumgomb csak_lenyomas: lenyomva[honap=- nyitva=False] \
                ismetelve[honap=- nyitva=False] felengedve[honap=2022-5 nyitva=True]";
    assert!(meres.lines().any(|sor| sor == vart), "{vart}");
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-datumgomb")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    // a naptár megjegyzett gombja a következő hónap: az ismétlés itt lapozhatna
    kattint_datumgombra(&mut proba);
    shift_tab(&mut proba);
    billentyu(&mut proba, Key::Escape);
    rajzol(&proba, 680);
    let honap = allapot(&proba).get_naptar_honap();
    szokoz_le(&mut proba);
    rajzol(&proba, 680);
    szokoz_ismetel(&mut proba, 3);
    szokoz_fel(&mut proba);
    assert!(allapot(&proba).get_naptar_nyitva());
    assert_eq!(
        allapot(&proba).get_naptar_honap(),
        honap,
        "a megnyitó szóköz lapozott"
    );
    Ok(())
}

#[test]
fn a_jegy_912_betoltes_kozben_a_kulso_ut_sem_nyit_es_nem_leptet() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-betoltes")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);
    billentyu(&mut proba, Key::Tab);
    billentyu(&mut proba, Key::Tab);
    allapot(&proba).set_adat_var(true);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, " ");
    assert!(!allapot(&proba).get_naptar_nyitva(), "naptár nyílt");
    allapot(&proba).invoke_megse();
    utemek(&mut proba, 1);

    nyit(&mut proba);
    kattint_idomezore(&mut proba);
    let ido = allapot(&proba).get_uj_ido_szoveg();
    allapot(&proba).set_adat_var(true);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::UpArrow);
    assert_eq!(allapot(&proba).get_uj_ido_szoveg(), ido, "lépett az idő");
    Ok(())
}

/// A rádiógombok, az időmező, a dátumgomb és a naptár a külső úton is a belsővel azonosan hat.
#[test]
fn a_jegy_912_a_kulso_ut_agai_a_belsovel_azonosan_hatnak() -> Eredmeny {
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-agak")?;
    kijelol(&mut proba, &[0]);
    nyit(&mut proba);

    for (y, eltolas) in [(170.0, true), (211.0, false)] {
        kattint_benne(&mut proba, 13.0, y);
        allapot(&proba).set_eltolas_mod(!eltolas);
        hatteresemeny(&mut proba);
        billentyu(&mut proba, " ");
        assert_eq!(allapot(&proba).get_eltolas_mod(), eltolas, "rádiógomb");
    }

    kattint_idomezore(&mut proba);
    let elotte = percek(&allapot(&proba).get_uj_ido_szoveg())?;
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::UpArrow);
    assert_eq!(percek(&allapot(&proba).get_uj_ido_szoveg())?, elotte + 1);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::DownArrow);
    assert_eq!(percek(&allapot(&proba).get_uj_ido_szoveg())?, elotte);

    kattint_datumgombra(&mut proba);
    billentyu(&mut proba, Key::Escape);
    rajzol(&proba, 680);
    hatteresemeny(&mut proba);
    billentyu(&mut proba, " ");
    assert!(allapot(&proba).get_naptar_nyitva(), "a dátumgomb");
    rajzol(&proba, 680);
    let honap = allapot(&proba).get_naptar_honap();

    for (gomb, vart) in [(ELOZO_HONAP, -1), (KOVETKEZO_HONAP, 0)] {
        hatteresemeny(&mut proba);
        billentyu(&mut proba, Key::Tab);
        assert!(keretpontok(&proba, gomb) > 0, "a naptár Tabja");
        hatteresemeny(&mut proba);
        billentyu(&mut proba, " ");
        assert_eq!(allapot(&proba).get_naptar_honap() - honap, vart);
    }
    hatteresemeny(&mut proba);
    billentyu(&mut proba, Key::Escape);
    assert!(!allapot(&proba).get_naptar_nyitva());
    assert!(allapot(&proba).get_nyitva());
    Ok(())
}

/// Egy lenyomva tartott nyíl 1550 ezredmásodpercen át: `le` ms-nál az egér lemegy róla, `vissza` ms-nál
/// visszajön. A megtett lépések (percek) száma.
fn nyil_lehuzas(
    proba: &mut Proba,
    magassag: u32,
    le: u64,
    vissza: Option<u64>,
) -> Result<i64, String> {
    proba
        .ablak
        .set_size(slint::PhysicalSize::new(1000, magassag));
    utemek(proba, 1);
    rajzol(proba, magassag);
    proba
        .app
        .global::<MenuAllapot>()
        .invoke_valaszt("menuToolsAdjustTimestamp".into());
    utemek(proba, 2);
    rajzol(proba, magassag);
    let (dx, dy) = parbeszed_origo(magassag);
    let position = LogicalPosition::new(dx + 525.0, dy + 124.0);
    let kint = LogicalPosition::new(5.0, 5.0);
    let button = PointerEventButton::Left;
    esemeny(proba, WindowEvent::PointerMoved { position });
    esemeny(proba, WindowEvent::PointerPressed { position, button });
    let kezdet = percek(&allapot(proba).get_uj_ido_szoveg())?;
    let ora = ProbaOra::megallit();
    let mut veg = position;
    for ms in (10..=1550).step_by(10) {
        ora.tovabb(Duration::from_millis(10));
        utemek(proba, 1);
        if ms == le {
            veg = kint;
            esemeny(proba, WindowEvent::PointerMoved { position: veg });
        }
        if Some(ms) == vissza {
            veg = position;
            esemeny(proba, WindowEvent::PointerMoved { position: veg });
        }
    }
    let fel = WindowEvent::PointerReleased {
        position: veg,
        button,
    };
    esemeny(proba, fel);
    utemek(proba, 1);
    drop(ora);
    let lepes = percek(&allapot(proba).get_uj_ido_szoveg())? - kezdet;
    allapot(proba).invoke_megse();
    utemek(proba, 1);
    Ok(lepes)
}

#[test]
fn a_jegy_912_nyilrol_lehuzott_es_visszahuzott_eger_a_picasapy_szerint_lep() -> Eredmeny {
    let meres = maradek_meres()?;
    let (mut proba, _tar, _lib, _gy) = egy_kep("kulso-nyil")?;
    kijelol(&mut proba, &[0]);
    // (mérés neve, lehúzás ms, visszahúzás ms), a mérőszkript táblája szerint
    for (nev, le, vissza) in [
        ("lehuzva", 450, None),
        ("visszahuzva", 450, Some(650)),
        ("koran_visszahuzva", 100, Some(200)),
    ] {
        let kezdet = format!("nyil {nev} tartva 1.55: lepes=");
        let vart = meres
            .lines()
            .find_map(|sor| sor.strip_prefix(&kezdet))
            .and_then(|lepes| lepes.parse::<i64>().ok())
            .ok_or_else(|| format!("nincs mérés: {nev}"))?;
        for magassag in [675, 680, 685] {
            let lepes = nyil_lehuzas(&mut proba, magassag, le, vissza)?;
            assert_eq!(lepes, vart, "{nev}, {magassag} px ablakmagasság");
        }
    }
    Ok(())
}
