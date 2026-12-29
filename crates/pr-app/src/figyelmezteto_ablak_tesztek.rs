//! A figyelmeztetés bezárása után a billentyűzet az alatta lévő elemé, és a törlés kérdése meg
//! az írási hiba ablaka a PicasaPy képe szerint (#931).

use super::*;
use crate::felulet_generalt::{KetkepAllapot, MappaMuveletAllapot, MappaParbeszedFajta};
use crate::EffektAllapot;

/// Billentyűzeten beírt szöveg.
fn gepel(p: &mut Proba, szoveg: &str) {
    let w = p.app.window();
    let text = slint::SharedString::from(szoveg);
    w.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    w.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    p.kezelo.utem(&p.app);
}

/// Aszinkron mentési hiba a mostani képernyő fölött.
fn figyelmeztet(p: &mut Proba, album: &Path) {
    let ini = album.join(".picasa.ini");
    let allapot = p.app.global::<FigyelmeztetoAllapot>();
    allapot.set_fokusz(2);
    allapot.set_kihagy(true);
    crate::figyelmezteto_felulet::mentesi_hiba(&p.app, MentesHibaFaja::Lemez, &ini, "tele");
    let allapot = p.app.global::<FigyelmeztetoAllapot>();
    assert_eq!(
        (allapot.get_fokusz(), allapot.get_kihagy()),
        (0, false),
        "az új hiba elölről indul"
    );
    slint::platform::update_timers_and_animations();
    let _ = p.rajzol();
    assert_eq!(ablak(p), 2);
}

fn leptet(p: &mut Proba) {
    slint::platform::update_timers_and_animations();
    let _ = p.rajzol();
}

#[test]
fn a_figyelmeztetes_utan_a_billentyuk_ugyanabba_a_mezobe_mennek_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-mezo")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let felvett = Rc::new(RefCell::new(Vec::new()));
        let gyujto = Rc::clone(&felvett);
        let vagas = p.app.global::<VagasAllapot>();
        vagas.on_meret_jo(|_, _| true);
        vagas.on_egyeni_hozzaad(move |szelesseg, magassag, _| {
            gyujto.borrow_mut().push(format!("{szelesseg}x{magassag}"));
        });
        vagas.set_parbeszed(1);
        leptet(&mut p);
        gepel(&mut p, "3");
        p.kattint(526.0, 306.0); // a magasság mezője
        figyelmeztet(&mut p, &album);
        gepel(&mut p, "9"); // a figyelmeztetés alatt a mező nem kap billentyűt
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0);
        leptet(&mut p);
        gepel(&mut p, "2");
        p.billentyu(Key::Return);
        assert_eq!(*felvett.borrow(), ["3x2"]);
        Ok(())
    })
}

#[test]
fn a_figyelmeztetes_utan_a_mappamuvelet_ablake_a_billentyuzet_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-mappaablak")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        p.app
            .global::<MappaMuveletAllapot>()
            .set_parbeszed(MappaParbeszedFajta::Torles);
        leptet(&mut p);
        figyelmeztet(&mut p, &album);
        p.billentyu(Key::Escape);
        leptet(&mut p);
        p.billentyu(Key::Escape);
        let mappa = p.app.global::<MappaMuveletAllapot>();
        assert!(
            mappa.get_parbeszed() == MappaParbeszedFajta::Nincs,
            "az Esc a mappaművelet ablakáé"
        );
        assert!(p.app.get_nezo_nyitva(), "az Esc a nézőt zárta be");
        Ok(())
    })
}

#[test]
fn a_figyelmeztetes_utan_a_csuszka_kapja_a_billentyut_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-csuszka")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let nyitva = |p: &Proba| p.app.global::<EffektAllapot>().get_param_panel_nyitva();
        p.kattint(164.0, 97.0); // effekt fül
        p.varj("a Holga paraméterpanelje", |p| {
            if !nyitva(p) {
                p.kattint(227.0, 165.0);
            }
            nyitva(p)
        })?;
        leptet(&mut p);
        let ertek = |p: &Proba| {
            p.kezelo
                .szerkeszto
                .borrow()
                .effekt_piszkozat_parameterei()
                .first()
                .map_or(0.0, |adat| adat.szam)
        };
        p.kattint(175.0, 187.5); // az első csúszka: a fókusz rá kerül
        gepel(&mut p, "+");
        let elotte = ertek(&p);
        figyelmeztet(&mut p, &album);
        // a felengedés sem jut a csúszkához: nem véglegesít a figyelmeztetés alatt
        let verzio = p.kezelo.szerkeszto.borrow().verzio();
        gepel(&mut p, "+");
        assert_eq!(
            p.kezelo.szerkeszto.borrow().verzio(),
            verzio,
            "véglegesített"
        );
        p.billentyu(Key::Escape);
        leptet(&mut p);
        gepel(&mut p, "+");
        assert!(ertek(&p) > elotte, "{} nem nőtt: {elotte}", ertek(&p));

        // a bezárt panel csúszkáján nem maradhat a fókusz: a figyelmeztetés Esc-je él
        p.kattint(192.0, 329.0); // a panel Mégse gombja
        assert!(!nyitva(&p));
        leptet(&mut p);
        figyelmeztet(&mut p, &album);
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0, "Esc a panel bezárása után");
        Ok(())
    })
}

#[test]
fn a_felirat_atvetelenek_kerdese_utan_a_figyelmeztetes_billentyui_elnek_931() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-feliratkerdes")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        p.app.global::<crate::SzovegCsempe>().set_elerheto(true);
        p.kattint(140.0, 263.0);
        p.varj("a szöveg panelje", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
        })?;
        let kerdes = |p: &Proba| {
            p.app
                .global::<crate::SzovegAllapot>()
                .get_felirat_kerdes_nyitva()
        };
        p.app
            .global::<crate::SzovegAllapot>()
            .set_felirat_kerdes_nyitva(true);
        leptet(&mut p);
        p.billentyu(Key::Escape);
        assert!(!kerdes(&p), "az Esc a kérdést zárja");
        leptet(&mut p);
        figyelmeztet(&mut p, &album);
        p.billentyu(Key::Escape);
        assert_eq!(ablak(&p), 0, "Esc a kérdés bezárása után");
        Ok(())
    })
}

#[test]
fn a_ketkepes_kerdes_fole_nyilo_figyelmeztetes_kapja_a_billentyut_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-ketkepkerdes")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let kerdes = |p: &Proba| p.app.global::<KetkepAllapot>().get_kerdes();
        p.app.global::<KetkepAllapot>().set_kerdes(1);
        leptet(&mut p);
        figyelmeztet(&mut p, &album);
        p.billentyu(Key::Escape);
        assert_eq!((ablak(&p), kerdes(&p)), (0, 1), "a felső ablak záródik");
        Ok(())
    })
}

#[test]
fn a_keparany_torlesenek_kerdese_egyezik_a_picasapyvel_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-torleskep")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        p.app.global::<VagasAllapot>().set_parbeszed(2);
        leptet(&mut p);
        kep_egyezik(&mut p, "torles", (341, 285, 332, 111))?;
        let kep = p.rajzol();
        assert_eq!(*kep.get_pixel(500, 285), Rgb([205, 205, 205]), "keret");
        kep_egyezik_kuszobbel(&mut p, "torles", "-felirat", (347, 291, 185, 17), 0.10)
    })
}

#[test]
fn az_egyeb_irasi_hiba_ablaka_egyezik_a_picasapyvel_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-irasikep")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let ini = Path::new("/kepek/nyaralas/.picasa.ini");
        let hiba = "[Errno 21] Is a directory: '/kepek/nyaralas/.picasa.ini'";
        crate::figyelmezteto_felulet::mentesi_hiba(&p.app, MentesHibaFaja::Lemez, ini, hiba);
        leptet(&mut p);
        kep_egyezik(&mut p, "irasi-hiba", (341, 276, 332, 128))?;
        kep_egyezik_kuszobbel(&mut p, "irasi-hiba", "-szoveg", (347, 282, 320, 34), 0.10)
    })
}

#[test]
fn a_serult_kep_ablakanak_billentyui_a_gombokat_jarjak_be_931() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("931-serult")?;
    let album = alap.0.join("album");
    let foto = kep_iras(&album.join("kep.jpg"))?;
    kulon_szalon(move || {
        let mut p = nezo(&album, &foto)?;
        let f = p.app.global::<FigyelmeztetoAllapot>();
        let hivasok = Rc::new(RefCell::new(Vec::new()));
        let (elrejt, elvet) = (Rc::clone(&hivasok), Rc::clone(&hivasok));
        f.on_serult_elrejt(move || elrejt.borrow_mut().push("elrejt"));
        f.on_serult_elvet(move || elvet.borrow_mut().push("elvet"));
        // hány Tab, aztán melyik billentyű: 1 a jelölő, 2 elrejtés, 3 ne rejtse el, 4 Mégse
        for (tabok, gomb, zar) in [
            (1, Key::Space, false),
            (2, Key::Return, true),
            (3, Key::Space, true),
            (4, Key::Return, false),
            (4, Key::Space, true),
        ] {
            let f = p.app.global::<FigyelmeztetoAllapot>();
            f.set_fokusz(0);
            f.set_kihagy(false);
            f.set_ablak(5);
            leptet(&mut p);
            for _ in 0..tabok {
                p.billentyu(Key::Tab);
            }
            p.billentyu(gomb);
            assert_eq!(ablak(&p) == 0, zar, "{tabok}");
            let kihagy = p.app.global::<FigyelmeztetoAllapot>().get_kihagy();
            assert_eq!(kihagy, tabok == 1, "{tabok}");
        }
        assert_eq!(*hivasok.borrow(), ["elrejt", "elvet"]);
        Ok(())
    })
}
