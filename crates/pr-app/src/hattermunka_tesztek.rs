//! Az állapotsor háttérmunka-felirata (#377): a nevek és az összevont alak a futtatott PicasaPy
//! `busy_activity` kimenete, a küszöbök a `busy_registry` és a `FaceScanActivityMonitor` értékei.
//! Az idő mindenütt átadott pillanat, a tesztek nem várakoznak.

use std::time::{Duration, Instant};

use super::super::tesztek::{PICASAPY_MUNKAFELIRATOK, PICASAPY_MUNKANEVEK};
use super::*;

fn ms(kezdet: Instant, ezred: u64) -> Instant {
    kezdet + Duration::from_millis(ezred)
}

fn mappak() -> MunkaHelyzet {
    MunkaHelyzet {
        mappak_toltese: true,
        ..MunkaHelyzet::default()
    }
}

fn arckereses() -> MunkaHelyzet {
    MunkaHelyzet {
        arckereses: true,
        ..MunkaHelyzet::default()
    }
}

/// A jelző feltölti a helyzetet, és visszaadja a kiírandó szöveget.
fn utana(jelzo: &mut Hatterjelzo, helyzet: MunkaHelyzet, most: Instant) -> Option<String> {
    jelzo.frissit(helyzet, most);
    jelzo.felirat()
}

fn felirat(szoveg: &str) -> Option<String> {
    Some(szoveg.to_string())
}

#[test]
fn a_munkanevek_es_az_osszevont_alak_a_picasapy_kimenete() -> Result<(), String> {
    let mut sorrend = Vec::new();
    for &(azonosito, nev) in PICASAPY_MUNKANEVEK {
        let munka = match azonosito {
            "MappakBetoltese" => Hattermunka::MappakBetoltese,
            "ModositottMappak" => Hattermunka::ModositottMappak,
            "Belyegkepek" => Hattermunka::Belyegkepek,
            "Arckereses" => Hattermunka::Arckereses,
            ismeretlen => return Err(format!("ismeretlen munka a táblában: {ismeretlen}")),
        };
        assert_eq!(munka.nev(), nev);
        sorrend.push(munka);
    }
    for &(db, vart) in PICASAPY_MUNKAFELIRATOK {
        let futok = sorrend.get(..db).ok_or("a táblában kevesebb a munka")?;
        assert_eq!(kiirt(futok), felirat(vart), "{db} futó munka");
    }
    assert_eq!(kiirt(&[]), None);
    Ok(())
}

#[test]
fn a_kuszobnel_rovidebb_munka_nem_villan_fel() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());

    assert_eq!(utana(&mut jelzo, mappak(), t), None);
    assert_eq!(utana(&mut jelzo, mappak(), ms(t, 299)), None);
    assert_eq!(utana(&mut jelzo, MunkaHelyzet::default(), ms(t, 299)), None);
    // az új munka küszöbe elölről indul
    assert_eq!(utana(&mut jelzo, mappak(), ms(t, 600)), None);
    assert_eq!(
        utana(&mut jelzo, mappak(), ms(t, 900)),
        felirat("Mappák betöltése")
    );
    // a munka végén a szöveg azonnal eltűnik
    assert_eq!(utana(&mut jelzo, MunkaHelyzet::default(), ms(t, 901)), None);
}

#[test]
fn a_minimalis_lathatosagon_belul_indulo_munka_kuszob_nelkul_latszik() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
    utana(&mut jelzo, mappak(), t);
    utana(&mut jelzo, mappak(), ms(t, 300));
    utana(&mut jelzo, MunkaHelyzet::default(), ms(t, 400));

    assert_eq!(
        utana(&mut jelzo, mappak(), ms(t, 500)),
        felirat("Mappák betöltése")
    );
    utana(&mut jelzo, MunkaHelyzet::default(), ms(t, 600));
    // a 300 ms-nál megjelent jelző 800 ms-nál tűnik el, utána újra küszöb van
    utana(&mut jelzo, MunkaHelyzet::default(), ms(t, 800));
    assert_eq!(utana(&mut jelzo, mappak(), ms(t, 900)), None);
    assert_eq!(
        utana(&mut jelzo, mappak(), ms(t, 1200)),
        felirat("Mappák betöltése")
    );
}

#[test]
fn tobb_munkanal_a_legfrissebb_neve_es_a_tobbi_szama_latszik() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
    let ketto = MunkaHelyzet {
        modositott_mappak: true,
        ..mappak()
    };
    utana(&mut jelzo, mappak(), t);
    utana(&mut jelzo, mappak(), ms(t, 300));

    assert_eq!(
        utana(&mut jelzo, ketto, ms(t, 400)),
        felirat("Módosult mappák szinkronizálása (+1 további)")
    );
    assert_eq!(
        utana(&mut jelzo, mappak(), ms(t, 500)),
        felirat("Mappák betöltése")
    );
}

#[test]
fn az_arckereses_bevitel_utan_harminc_masodpercig_nem_latszik() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
    jelzo.bevitel(t);

    assert_eq!(utana(&mut jelzo, arckereses(), ms(t, 1_000)), None);
    assert_eq!(utana(&mut jelzo, arckereses(), ms(t, 29_999)), None);
    assert_eq!(utana(&mut jelzo, arckereses(), ms(t, 30_000)), None);
    assert_eq!(
        utana(&mut jelzo, arckereses(), ms(t, 30_300)),
        felirat("Arcok keresése")
    );
    jelzo.bevitel(ms(t, 31_000));
    assert_eq!(utana(&mut jelzo, arckereses(), ms(t, 31_000)), None);
}

#[test]
fn nyitott_nezo_mellett_a_hattermunka_nem_latszik_a_mappabetoltes_igen() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
    let nezoben = MunkaHelyzet {
        arckereses: true,
        hatter_belyegkepek: true,
        nezo_nyitva: true,
        ..MunkaHelyzet::default()
    };
    utana(&mut jelzo, nezoben, t);
    assert_eq!(utana(&mut jelzo, nezoben, ms(t, 300)), None);

    let betoltessel = MunkaHelyzet {
        mappak_toltese: true,
        ..nezoben
    };
    utana(&mut jelzo, betoltessel, ms(t, 400));
    assert_eq!(
        utana(&mut jelzo, betoltessel, ms(t, 700)),
        felirat("Mappák betöltése")
    );
}

#[test]
fn a_lathato_belyegkep_bevitel_kozben_is_latszik_a_hatterbeli_nem() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
    let hatterbeli = MunkaHelyzet {
        hatter_belyegkepek: true,
        ..MunkaHelyzet::default()
    };
    let lathato = MunkaHelyzet {
        lathato_belyegkepek: true,
        ..MunkaHelyzet::default()
    };
    jelzo.bevitel(t);
    utana(&mut jelzo, hatterbeli, t);
    assert_eq!(utana(&mut jelzo, hatterbeli, ms(t, 300)), None);

    utana(&mut jelzo, lathato, ms(t, 400));
    assert_eq!(
        utana(&mut jelzo, lathato, ms(t, 700)),
        felirat("Bélyegképek készítése")
    );
}

/// A szerkesztő előnézetének számolása a PicasaPy `picasapy-editpreview` munkaneve
/// (`picasapy_hu.ts`: "Szerkesztési előnézet készítése"), a nyitott nézőben és bevitel közben is.
#[test]
fn a_szerkesztesi_elonezet_szamolasa_a_nezoben_is_latszik_658() {
    let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
    let szamol = MunkaHelyzet {
        szerkesztesi_elonezet: true,
        nezo_nyitva: true,
        ..MunkaHelyzet::default()
    };
    jelzo.bevitel(t);
    // a küszöbnél rövidebb számolás nem villan fel
    assert_eq!(utana(&mut jelzo, szamol, t), None);
    assert_eq!(utana(&mut jelzo, szamol, ms(t, 299)), None);
    assert_eq!(
        utana(&mut jelzo, szamol, ms(t, 300)),
        felirat("Szerkesztési előnézet készítése")
    );
    assert_eq!(
        jelzo.nezo_felirat(),
        felirat("Szerkesztési előnézet készítése")
    );
    // a kész kép után a felirat eltűnik
    let kesz = MunkaHelyzet {
        nezo_nyitva: true,
        ..MunkaHelyzet::default()
    };
    assert_eq!(utana(&mut jelzo, kesz, ms(t, 5_000)), None);
    assert_eq!(jelzo.nezo_felirat(), None);
}
