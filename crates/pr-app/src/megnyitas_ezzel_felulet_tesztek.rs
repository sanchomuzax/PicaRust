//! A Társítás (Megnyitás ezzel) bekötésének tesztjei (#332): valódi egér- és billentyűesemények
//! a kép helyi menüjétől a választóig (a próbapad: `megnyitas_ezzel_probapad_tesztek.rs`). A
//! méretek és a viselkedés a futó PicasaPyról mértek
//! (`tests/megnyitas_ezzel_kep_picasapy.py`).

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::Duration;

use slint::ComponentHandle;

use crate::megnyitas_ezzel::{Parancs, Rendszer};
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;
use crate::{HelyiMenuAllapot, MenuAllapot};

#[path = "megnyitas_ezzel_probapad_tesztek.rs"]
mod pad;
use pad::{
    feliratok, kep_utja, parancs, zar, Eredmeny, Tarsitas, ALMENU_HAROMMAL, HAROM, HAROM_WINDOWS,
};
#[path = "megnyitas_ezzel_kep_meres_tesztek.rs"]
mod kep_meres;

#[path = "megnyitas_ezzel_hibaablak_billentyu_tesztek.rs"]
mod hiba_billentyu;
#[path = "megnyitas_ezzel_menu_490_tesztek.rs"]
mod menu_490;

#[test]
fn az_almenu_a_programokat_mutatja_es_a_kattintott_elindul() -> Eredmeny {
    let t = Tarsitas::uj("almenu")?;
    let sorok = t.almenut_nyit(1)?;
    assert_eq!(feliratok(&sorok), ALMENU_HAROMMAL);
    t.kattint_sorra(&sorok, "GIMP")?;
    assert_eq!(t.proba.nyitott(), -1, "a választás bezárja a menüt");
    t.szinkron()?;
    assert_eq!(t.inditasok(), [parancs(&["gimp-2.10"], 8)]);
    assert!(!t.allapot().get_nyitva());
    assert_eq!(t.allapot().get_hiba(), "");
    Ok(())
}

#[test]
fn a_lemezolvasas_es_az_inditas_nem_a_felulet_szalan_fut() -> Eredmeny {
    let t = Tarsitas::uj("szal")?;
    let sorok = t.almenut_nyit(1)?;
    t.kattint_sorra(&sorok, "Képnézegető")?;
    t.szinkron()?;
    let felulet = std::thread::current().id();
    let olvasasok = zar(&t.naplo.olvasasok).clone();
    // a menü listája és az indítás előtti friss lista
    assert_eq!(olvasasok.len(), 2, "{olvasasok:?}");
    assert!(olvasasok.iter().all(|(_, szal)| *szal != felulet));
    let inditasok = zar(&t.naplo.inditasok).clone();
    assert_eq!(inditasok.len(), 1);
    assert!(inditasok.iter().all(|(_, szal)| *szal != felulet));
    Ok(())
}

#[test]
fn tobb_kijelolt_kepnel_a_jobb_kattintott_kep_nyilik() -> Eredmeny {
    let t = Tarsitas::uj("kijeloles")?;
    t.racs(&[7, 8]);
    let helyi = t.proba.app.global::<HelyiMenuAllapot>();
    helyi.set_kijelolt_db(2);
    helyi.set_elso_kijelolt(7);
    let sorok = t.almenut_nyit(1)?;
    assert_eq!(feliratok(&sorok), ALMENU_HAROMMAL);
    t.kattint_sorra(&sorok, "Ristretto")?;
    t.szinkron()?;
    assert_eq!(t.inditasok(), [parancs(&["ristretto"], 8)]);
    Ok(())
}

#[test]
fn a_kesve_erkezo_lista_a_nyitott_almenube_kerul() -> Eredmeny {
    let t = Tarsitas::uj("keses")?;
    let kapu = t.naplo.kapu();
    t.jobb_kattint(1);
    let panel = t.almenu()?;
    assert_eq!(
        feliratok(&t.panel(panel)),
        ["Társítás..."],
        "még nincs lista"
    );
    kapu.send(()).map_err(|hiba| hiba.to_string())?;
    t.szinkron()?;
    let nyitott = t.proba.app.global::<MenuAllapot>().get_al1();
    assert_eq!(feliratok(&t.panel(nyitott)), ALMENU_HAROMMAL);
    Ok(())
}

#[test]
fn az_elozo_kep_kesve_erkezo_listaja_nem_kerul_az_uj_menube() -> Eredmeny {
    let t = Tarsitas::uj("elavult")?;
    let elso = t.naplo.kapu();
    let masodik = t.naplo.kapu();
    t.jobb_kattint(0);
    t.proba.app.global::<MenuAllapot>().invoke_zarj();
    t.jobb_kattint(1);
    elso.send(()).map_err(|hiba| hiba.to_string())?;
    t.varj("a második olvasás kezdete", |t| {
        zar(&t.naplo.olvasasok).len() == 2
    })?;
    for _ in 0..10 {
        t.proba.rajz();
        std::thread::sleep(Duration::from_millis(10));
    }
    let panel = t.almenu()?;
    assert_eq!(feliratok(&t.panel(panel)), ["Társítás..."]);
    masodik.send(()).map_err(|hiba| hiba.to_string())?;
    t.szinkron()?;
    let nyitott = t.proba.app.global::<MenuAllapot>().get_al1();
    assert_eq!(feliratok(&t.panel(nyitott)), ALMENU_HAROMMAL);
    Ok(())
}

#[test]
fn a_bezart_menu_listaja_nem_nyit_menut() -> Eredmeny {
    let t = Tarsitas::uj("bezart")?;
    let kapu = t.naplo.kapu();
    t.jobb_kattint(1);
    t.proba.billentyuzik("Esc")?;
    assert_eq!(t.proba.nyitott(), -1);
    kapu.send(()).map_err(|hiba| hiba.to_string())?;
    t.szinkron()?;
    assert_eq!(t.proba.nyitott(), -1);
    Ok(())
}

#[test]
fn a_valaszto_a_meretei_es_feliratai_szerint_az_elso_programmal_nyilik() -> Eredmeny {
    let t = Tarsitas::uj("valaszto")?;
    t.valasztot_nyit(1)?;
    assert_eq!(t.proba.nyitott(), -1, "a menü bezárult");
    assert_eq!(t.allapot().get_kijelolt(), 0);
    assert_eq!(t.elem("cim")?.felirat, "Társítás...");
    for (sor, nev) in ["Képnézegető", "GIMP", "Ristretto"].iter().enumerate() {
        assert_eq!(t.elem(&format!("program-{sor}"))?.felirat, *nev);
    }
    assert_eq!(t.elem("megse")?.felirat, "Mégse");
    assert_eq!(t.elem("megnyitas")?.felirat, "Megnyitás");
    assert!(t.elem("ures").is_err());
    // a PicasaPy 1000x680-as ablakában mért helyek
    let ablak = t.elem("ablak")?;
    assert_eq!(
        (ablak.x, ablak.y, ablak.szelesseg, ablak.magassag),
        (260.0, 130.0, 480.0, 420.0)
    );
    let elso = t.elem("program-0")?;
    assert_eq!(
        (elso.x, elso.y, elso.szelesseg, elso.magassag),
        (278.0, 177.0, 444.0, 29.0)
    );
    let megnyitas = t.elem("megnyitas")?;
    assert_eq!(megnyitas.x + megnyitas.szelesseg, 722.0);
    assert_eq!((megnyitas.y, megnyitas.magassag), (503.0, 29.0));
    let megse = t.elem("megse")?;
    assert_eq!(megse.x + megse.szelesseg + 8.0, megnyitas.x);
    Ok(())
}

#[test]
fn a_megnyitas_gomb_a_kattintott_programmal_nyit() -> Eredmeny {
    let t = Tarsitas::uj("megnyitas")?;
    t.valasztot_nyit(2)?;
    t.elemre_kattint("program-2")?;
    assert_eq!(t.allapot().get_kijelolt(), 2);
    t.elemre_kattint("megnyitas")?;
    assert!(!t.allapot().get_nyitva());
    t.szinkron()?;
    assert_eq!(t.inditasok(), [parancs(&["ristretto"], 9)]);
    Ok(())
}

#[test]
fn a_valaszto_tabja_a_gombok_kozott_leptet_a_picasapy_merese_szerint() -> Eredmeny {
    // PicasaPy OpenWithDialog.qml: offscreen QTest.keyClick mérés szerint nyitáskor a gyökér
    // kap fókuszt, a Fel/Le és az Enter nem változtat, a Tab a Mégse és a Megnyitás között jár,
    // a gombfókuszú Enter sem indít, az Esc pedig bezárja a választót.
    let t = Tarsitas::uj("billentyu")?;
    t.valasztot_nyit(1)?;
    assert_eq!(
        t.allapot().get_fokusz(),
        -1,
        "nyitáskor a választó gyökere a fókuszban"
    );

    for billentyu in ["Up", "Down", "Enter"] {
        t.proba.billentyuzik(billentyu)?;
        assert!(
            t.allapot().get_nyitva(),
            "a(z) {billentyu} nem zárja be a választót"
        );
        assert_eq!(
            t.allapot().get_kijelolt(),
            0,
            "a(z) {billentyu} nem lépteti a listát"
        );
        assert_eq!(
            t.allapot().get_fokusz(),
            -1,
            "a(z) {billentyu} nem viszi el a gyökér fókuszát"
        );
    }
    assert!(t.inditasok().is_empty(), "az Enter nem indít programot");

    t.proba.billentyuzik("Tab")?;
    assert_eq!(t.allapot().get_fokusz(), 0, "a Tab a Mégse gombra lép");
    t.proba.billentyuzik("Tab")?;
    assert_eq!(
        t.allapot().get_fokusz(),
        1,
        "a második Tab a Megnyitás gombra lép"
    );
    t.proba.billentyuzik("Enter")?;
    assert!(
        t.allapot().get_nyitva(),
        "az Enter a Megnyitás fókuszával sem indít"
    );
    assert_eq!(
        t.allapot().get_fokusz(),
        1,
        "az Enter nem mozdítja el a gombfókuszt"
    );
    assert!(t.inditasok().is_empty());
    t.proba.billentyuzik("Shift+Tab")?;
    assert_eq!(
        t.allapot().get_fokusz(),
        0,
        "a Shift+Tab visszalép a Mégse gombra"
    );

    t.proba.billentyuzik("Esc")?;
    assert!(!t.allapot().get_nyitva(), "az Esc bezárja a választót");
    assert!(t.inditasok().is_empty());
    Ok(())
}

/// A megadott billentyű többszöri leütése, minden leütés után a billentyűfókusz állapotával.
fn leutesek_fokuszai(t: &Tarsitas, billentyu: &str, darab: usize) -> Result<Vec<i32>, String> {
    let mut fokuszok = Vec::with_capacity(darab);
    for _ in 0..darab {
        t.proba.billentyuzik(billentyu)?;
        fokuszok.push(t.allapot().get_fokusz());
    }
    Ok(fokuszok)
}

/// Egy üres programlistájú választó: a Megnyitás gomb letiltott.
fn ures_valaszto(nev: &str) -> Result<Tarsitas, String> {
    let t = Tarsitas::programokkal(nev, Rendszer::Egyeb, &[])?;
    let sorok = t.almenut_nyit(1)?;
    t.elemek.borrow_mut().clear();
    t.kattint_sorra(&sorok, "Társítás...")?;
    t.varj("a választó megnyílása", |t| t.elem("ures").is_ok())?;
    Ok(t)
}

#[test]
fn a_szokoz_a_fokuszalt_megse_gombon_bezar_es_nem_indit() -> Eredmeny {
    let mappa = Probamappa::uj("szokoz-megse")?;
    let emlek = mappa.ut().join("tarsitasok.ini");
    let t = Tarsitas::emlekkel(emlek.clone(), Rendszer::Egyeb, HAROM)?;
    t.valasztot_nyit(1)?;
    t.elemre_kattint("program-1")?;
    assert_eq!(
        leutesek_fokuszai(&t, "Tab", 1)?,
        [0],
        "a Tab a Mégse gombra lép"
    );
    t.proba.billentyuzik("Space")?;
    assert!(
        !t.allapot().get_nyitva(),
        "a Szóköz a fókuszált Mégse gombon bezár"
    );
    t.szinkron()?;
    assert!(t.inditasok().is_empty(), "a Mégse nem indít programot");
    assert!(!emlek.exists(), "a Mégse nem jegyez meg semmit");
    Ok(())
}

#[test]
fn a_szokoz_a_fokuszalt_megnyitas_gombon_ugyanazt_teszi_mint_a_kattintas() -> Eredmeny {
    let mappa = Probamappa::uj("szokoz-megnyitas")?;
    let emlek = mappa.ut().join("tarsitasok.ini");
    let t = Tarsitas::emlekkel(emlek.clone(), Rendszer::Egyeb, HAROM)?;
    t.valasztot_nyit(2)?;
    t.elemre_kattint("program-2")?;
    assert_eq!(
        leutesek_fokuszai(&t, "Tab", 2)?,
        [0, 1],
        "a második Tab a Megnyitásra lép"
    );
    t.proba.billentyuzik("Space")?;
    assert!(
        !t.allapot().get_nyitva(),
        "a Szóköz a fókuszált Megnyitás gombon bezár"
    );
    t.szinkron()?;
    assert_eq!(
        t.inditasok(),
        [parancs(&["ristretto"], 9)],
        "a kijelölt programot indítja"
    );
    assert_eq!(
        std::fs::read_to_string(&emlek).map_err(|hiba| hiba.to_string())?,
        "image/jpeg=ristretto.desktop\n",
        "a választást a kattintáshoz hasonlóan megjegyzi"
    );
    assert_eq!(t.allapot().get_hiba(), "");
    Ok(())
}

#[test]
fn a_szokoz_gyokerfokusszal_semmit_nem_tesz() -> Eredmeny {
    let t = Tarsitas::uj("szokoz-gyoker")?;
    t.valasztot_nyit(1)?;
    assert_eq!(t.allapot().get_fokusz(), -1);
    t.proba.billentyuzik("Space")?;
    assert!(
        t.allapot().get_nyitva(),
        "a gyökér fókuszában a Szóköz nem zár"
    );
    assert_eq!(
        t.allapot().get_kijelolt(),
        0,
        "a Szóköz nem mozdítja a kijelölést"
    );
    assert_eq!(t.allapot().get_fokusz(), -1);
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    Ok(())
}

#[test]
fn a_szokoz_letiltott_megnyitas_gombon_semmit_nem_tesz() -> Eredmeny {
    let t = ures_valaszto("szokoz-tiltott")?;
    // a Tab a letiltott gombra nem léphet, ezért a fókuszt kényszerítjük oda
    t.allapot().set_fokusz(1);
    t.proba.billentyuzik("Space")?;
    assert!(t.allapot().get_nyitva(), "a letiltott Megnyitás nem zár be");
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    assert_eq!(t.allapot().get_hiba(), "");
    Ok(())
}

#[test]
fn az_enter_es_a_nyilak_a_fokuszalt_megse_gombon_sem_tesznek_semmit() -> Eredmeny {
    let t = Tarsitas::uj("megse-enter")?;
    t.valasztot_nyit(1)?;
    assert_eq!(leutesek_fokuszai(&t, "Tab", 1)?, [0]);
    for billentyu in ["Enter", "Up", "Down"] {
        t.proba.billentyuzik(billentyu)?;
        assert!(
            t.allapot().get_nyitva(),
            "a(z) {billentyu} a Mégse gombon nem zár"
        );
        assert_eq!(
            t.allapot().get_kijelolt(),
            0,
            "a(z) {billentyu} nem lépteti a listát"
        );
        assert_eq!(
            t.allapot().get_fokusz(),
            0,
            "a(z) {billentyu} nem mozdítja a fókuszt"
        );
    }
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    Ok(())
}

#[test]
fn a_tab_es_a_shift_tab_korbefordul_a_ket_gomb_kozott() -> Eredmeny {
    let t = Tarsitas::uj("korbe")?;
    t.valasztot_nyit(1)?;
    assert_eq!(leutesek_fokuszai(&t, "Tab", 6)?, [0, 1, 0, 1, 0, 1]);
    assert_eq!(leutesek_fokuszai(&t, "Shift+Tab", 6)?, [0, 1, 0, 1, 0, 1]);
    Ok(())
}

#[test]
fn ures_listanal_a_tab_a_letiltott_megnyitast_kihagyja() -> Eredmeny {
    let t = ures_valaszto("ures-tab")?;
    assert_eq!(t.allapot().get_fokusz(), -1);
    assert_eq!(leutesek_fokuszai(&t, "Tab", 3)?, [0, 0, 0]);
    assert_eq!(leutesek_fokuszai(&t, "Shift+Tab", 3)?, [0, 0, 0]);
    Ok(())
}

#[test]
fn a_shift_tab_nyitas_utan_a_megse_gombra_lep() -> Eredmeny {
    // PicasaPy-mérés (shift-start): nyitás után a Shift+Tab a Mégse gombra lép, a következő
    // Tab a Megnyitásra
    let t = Tarsitas::uj("shift-start")?;
    t.valasztot_nyit(1)?;
    assert_eq!(t.allapot().get_fokusz(), -1);
    assert_eq!(leutesek_fokuszai(&t, "Shift+Tab", 1)?, [0]);
    assert_eq!(leutesek_fokuszai(&t, "Tab", 1)?, [1]);
    Ok(())
}

#[test]
fn a_fokusz_minden_nyitaskor_a_gyokerrol_indul() -> Eredmeny {
    let t = Tarsitas::uj("ujranyitas")?;
    t.valasztot_nyit(1)?;
    assert_eq!(leutesek_fokuszai(&t, "Tab", 2)?, [0, 1]);
    t.proba.billentyuzik("Esc")?;
    assert!(!t.allapot().get_nyitva());
    t.valasztot_nyit(1)?;
    assert_eq!(t.allapot().get_fokusz(), -1, "az Esc után újranyitva");
    assert_eq!(leutesek_fokuszai(&t, "Tab", 2)?, [0, 1]);
    t.elemre_kattint("megnyitas")?;
    assert!(!t.allapot().get_nyitva());
    t.szinkron()?;
    t.valasztot_nyit(1)?;
    assert_eq!(t.allapot().get_fokusz(), -1, "a Megnyitás után újranyitva");
    Ok(())
}

#[test]
fn nyitott_hibaablaknal_a_tab_es_a_szokoz_nem_a_mogotte_levo_valasztot_kezeli() -> Eredmeny {
    let t = Tarsitas::uj("hiba-mogott")?;
    t.valasztot_nyit(1)?;
    assert_eq!(leutesek_fokuszai(&t, "Tab", 1)?, [0]);
    t.allapot()
        .set_hiba("Nem lehet megnyitni az alkalmazást".into());
    t.proba.rajz();
    assert_eq!(
        leutesek_fokuszai(&t, "Tab", 2)?,
        [0, 0],
        "a hibaablak mögött a Tab nem lép"
    );
    // PicasaPy-mérés (#519): a hibaablak egyetlen gombja fókuszban van, a Szóköz a hibaablakot zárja
    t.proba.billentyuzik("Space")?;
    assert_eq!(t.allapot().get_hiba(), "", "a Szóköz a hibaablakot zárja");
    assert!(
        t.allapot().get_nyitva(),
        "a hibaablak mögött a Szóköz nem zárja a választót"
    );
    // az Esc is csak a hibaablakot zárja
    t.allapot()
        .set_hiba("Nem lehet megnyitni az alkalmazást".into());
    t.proba.rajz();
    t.proba.billentyuzik("Esc")?;
    assert_eq!(t.allapot().get_hiba(), "");
    assert!(t.allapot().get_nyitva(), "a választó marad");
    // a hibaablak után a választó újra a billentyűké
    t.proba.billentyuzik("Space")?;
    assert!(
        !t.allapot().get_nyitva(),
        "a fókuszban maradt Mégse gombot a Szóköz nyomja"
    );
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    Ok(())
}

#[test]
fn a_hibaablak_alatt_nyilo_valaszto_is_a_gyokerrol_indul() -> Eredmeny {
    let t = Tarsitas::uj("hiba-utan")?;
    t.naplo.bukik.store(true, Ordering::SeqCst);
    t.valasztot_nyit(1)?;
    assert_eq!(leutesek_fokuszai(&t, "Tab", 2)?, [0, 1]);
    t.elemre_kattint("megnyitas")?;
    t.varj("a hibaablak", |t| t.allapot().get_hiba() != "")?;
    assert!(
        !t.allapot().get_nyitva(),
        "a sikertelen indítás után a választó zárva"
    );
    // a hibaablak nyitva van, miközben a menüből korábban kért választó megérkezik
    t.allapot().invoke_valaszto_kerve();
    t.varj("a választó megnyílása a hibaablak alatt", |t| {
        t.allapot().get_nyitva()
    })?;
    assert_ne!(
        t.allapot().get_hiba(),
        "",
        "a hibaablak közben nyitva maradt"
    );
    assert_eq!(
        t.allapot().get_fokusz(),
        -1,
        "a hibaablak után nyíló választó gyökérről indul"
    );
    Ok(())
}

#[test]
fn a_megse_gomb_bezar_es_semmit_nem_indit_es_nem_jegyez_meg() -> Eredmeny {
    let mappa = Probamappa::uj("megse")?;
    let emlek = mappa.ut().join("tarsitasok.ini");
    let t = Tarsitas::emlekkel(emlek.clone(), Rendszer::Egyeb, HAROM)?;
    t.valasztot_nyit(1)?;
    t.elemre_kattint("program-1")?;
    t.elemre_kattint("megse")?;
    assert!(!t.allapot().get_nyitva());
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    assert!(!emlek.exists());
    Ok(())
}

#[test]
fn az_esc_es_a_kulso_kattintas_bezar_az_enter_es_a_masodik_kattintas_nem_indit() -> Eredmeny {
    let t = Tarsitas::uj("zaras")?;
    t.valasztot_nyit(1)?;
    t.proba.billentyuzik("Enter")?;
    t.elemre_kattint("program-1")?;
    t.elemre_kattint("program-1")?;
    assert!(t.allapot().get_nyitva());
    assert_eq!(t.allapot().get_kijelolt(), 1);
    // nyitott választónál a főablak gyorsbillentyűi nem élnek
    t.proba.billentyuzik("Ctrl+End")?;
    assert!(t.proba.konyvtar_szelek.borrow().is_empty());
    t.proba.billentyuzik("Esc")?;
    assert!(!t.allapot().get_nyitva());
    assert_eq!(t.proba.visszak.get(), 0, "az Esc a választóé volt");

    t.valasztot_nyit(1)?;
    assert_eq!(t.allapot().get_kijelolt(), 0);
    // a párbeszéden kívüli kattintás bezár, és nem jut el a rácshoz
    t.proba.kattint(100.0, 300.0);
    assert!(!t.allapot().get_nyitva());
    assert!(t.proba.mappa_valasztasok.borrow().is_empty());
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    // zárás után a gyorsbillentyűk újra élnek
    t.proba.billentyuzik("Ctrl+End")?;
    assert_eq!(*t.proba.konyvtar_szelek.borrow(), [true]);
    Ok(())
}

#[test]
fn tarsitas_nelkul_az_ures_mondat_latszik_es_a_megnyitas_nem_el() -> Eredmeny {
    let t = Tarsitas::programokkal("ures", Rendszer::Egyeb, &[])?;
    let sorok = t.almenut_nyit(1)?;
    assert_eq!(feliratok(&sorok), ["Társítás..."]);
    t.elemek.borrow_mut().clear();
    t.kattint_sorra(&sorok, "Társítás...")?;
    t.varj("a választó megnyílása", |t| t.elem("ures").is_ok())?;
    assert_eq!(
        t.elem("ures")?.felirat,
        "Ehhez a fájltípushoz nincs társított alkalmazás."
    );
    assert_eq!(t.allapot().get_kijelolt(), -1);
    assert!(t.elem("program-0").is_err());
    t.elemre_kattint("megnyitas")?;
    assert!(t.allapot().get_nyitva(), "a tiltott gomb nem zár be");
    t.szinkron()?;
    assert!(t.inditasok().is_empty());
    Ok(())
}

#[test]
fn a_tiltott_megnyitas_gomb_a_picasapy_halvanyitasaval_latszik() -> Eredmeny {
    let t = Tarsitas::programokkal("halvany", Rendszer::Egyeb, &[])?;
    let sorok = t.almenut_nyit(1)?;
    t.elemek.borrow_mut().clear();
    t.kattint_sorra(&sorok, "Társítás...")?;
    t.varj("a választó megnyílása", |t| t.elem("megnyitas").is_ok())?;
    let gomb = t.elem("megnyitas")?;
    // a futó PicasaPy képpontjai: a keret felül, a kitöltés a gomb bal szélén középen
    for (x, y, vart) in [
        (gomb.x + gomb.szelesseg / 2.0, gomb.y, [193u8, 209, 182]),
        (gomb.x + 4.0, gomb.y + 14.0, [199, 222, 182]),
    ] {
        let pont = t.pixel(x, y)?;
        let egyezik = pont.iter().zip(vart).all(|(a, b)| a.abs_diff(b) <= 2);
        assert!(egyezik, "{pont:?} helyett {vart:?} kellene");
    }
    Ok(())
}

#[test]
fn a_sikertelen_inditas_hibaablakot_mutat() -> Eredmeny {
    let t = Tarsitas::uj("hiba")?;
    t.naplo.bukik.store(true, Ordering::SeqCst);
    let sorok = t.almenut_nyit(1)?;
    t.elemek.borrow_mut().clear();
    t.kattint_sorra(&sorok, "GIMP")?;
    t.varj("a hibaablak", |t| t.elem("hiba-rendben").is_ok())?;
    assert_eq!(t.elem("hiba-cim")?.felirat, "A fájlművelet nem sikerült");
    assert_eq!(
        t.elem("hiba-szoveg")?.felirat,
        "Nem lehet megnyitni az alkalmazást"
    );
    t.elemre_kattint("hiba-rendben")?;
    assert_eq!(t.allapot().get_hiba(), "");
    Ok(())
}

#[test]
fn az_idokozben_eltunt_kep_uzenete_az_utvonalat_mondja() -> Eredmeny {
    let t = Tarsitas::uj("eltunt")?;
    let sorok = t.almenut_nyit(1)?;
    t.naplo.hianyzik.store(true, Ordering::SeqCst);
    t.kattint_sorra(&sorok, "GIMP")?;
    t.szinkron()?;
    assert_eq!(
        t.allapot().get_hiba().to_string(),
        format!("nincs ilyen fájl: {}", kep_utja(8).display())
    );
    assert!(t.inditasok().is_empty());
    t.proba.billentyuzik("Esc")?;
    assert_eq!(t.allapot().get_hiba(), "");
    Ok(())
}

/// A Windowson regisztrált program parancsa a 8-as képre.
fn windowsos_parancs(program: &str) -> Parancs {
    Parancs {
        argv: vec![program.into(), kep_utja(8).into_os_string()],
        uj_munkamenet: true,
    }
}

#[test]
fn windowson_az_almenu_a_regisztralt_programokat_mutatja_es_a_valasztott_a_kepet_nyitja() -> Eredmeny
{
    let t = Tarsitas::programokkal("windows-almenu", Rendszer::Windows, HAROM_WINDOWS)?;
    let sorok = t.almenut_nyit(1)?;
    assert_eq!(feliratok(&sorok), ALMENU_HAROMMAL);
    let gyoker = t.gyokerpanel();
    let tarsitas = Tarsitas::sor(&gyoker, "Társítás")?;
    let tetel = t.proba.tetel(tarsitas.panel, tarsitas.sor)?;
    assert_eq!(tetel.azonosito, "contextMenuOpenWithMenu");
    assert!(tetel.almenu >= 0, "a Társítás almenü, nem natív tétel");
    assert!(!feliratok(&gyoker).is_empty());

    t.kattint_sorra(&sorok, "GIMP")?;
    assert_eq!(t.proba.nyitott(), -1, "a választás bezárja a menüt");
    t.szinkron()?;
    assert_eq!(
        t.inditasok(),
        [windowsos_parancs(r"C:\Program Files\GIMP\gimp.exe")]
    );
    assert!(!t.allapot().get_nyitva());
    assert_eq!(t.allapot().get_hiba(), "");
    Ok(())
}

#[test]
fn windowson_az_almenu_vege_a_hej_parbeszedet_nyitja_nem_a_sajat_valasztot() -> Eredmeny {
    let t = Tarsitas::programokkal("windows-hej", Rendszer::Windows, HAROM_WINDOWS)?;
    let sorok = t.almenut_nyit(1)?;
    t.kattint_sorra(&sorok, "Társítás...")?;
    t.szinkron()?;
    assert!(!t.allapot().get_nyitva(), "Windowson nincs saját választó");
    assert_eq!(
        t.inditasok(),
        [Parancs {
            argv: vec![
                "rundll32.exe".into(),
                "shell32.dll,OpenAs_RunDLL".into(),
                kep_utja(8).into_os_string(),
            ],
            uj_munkamenet: false,
        }]
    );
    Ok(())
}

#[test]
fn windowson_a_menu_nyitasakor_a_hatterszal_olvassa_a_regisztraciot() -> Eredmeny {
    let t = Tarsitas::programokkal("windows-olvasas", Rendszer::Windows, HAROM_WINDOWS)?;
    t.jobb_kattint(1);
    t.szinkron()?;
    let felulet = std::thread::current().id();
    let olvasasok = zar(&t.naplo.olvasasok).clone();
    assert_eq!(olvasasok.len(), 1, "{olvasasok:?}");
    assert!(olvasasok.iter().all(|(_, szal)| *szal != felulet));
    Ok(())
}

/// A program egy futása: a Slint platformja szálanként egyszer állítható be, ezért minden
/// "indítás" saját szálon épül fel, és csak a lemezen maradt fájl köti össze őket.
fn futas(emlek: PathBuf, teendo: fn(&Tarsitas) -> Eredmeny) -> Eredmeny {
    std::thread::spawn(move || {
        let tarsitas = Tarsitas::emlekkel(emlek, Rendszer::Egyeb, HAROM)?;
        teendo(&tarsitas)
    })
    .join()
    .map_err(|_| "a futás elbukott".to_string())?
}

#[test]
fn a_megjegyzett_valasztas_ujrainditas_utan_is_ki_van_jelolve() -> Eredmeny {
    let mappa = Probamappa::uj("emlek")?;
    let emlek = mappa.ut().join("tarsitasok.ini");
    futas(emlek.clone(), |t| {
        t.valasztot_nyit(1)?;
        assert_eq!(t.allapot().get_kijelolt(), 0);
        t.elemre_kattint("program-1")?;
        t.elemre_kattint("megnyitas")?;
        t.szinkron()
    })?;
    assert_eq!(
        std::fs::read_to_string(&emlek).map_err(|hiba| hiba.to_string())?,
        "image/jpeg=gimp.desktop\n"
    );
    futas(emlek, |t| {
        t.valasztot_nyit(2)?;
        assert_eq!(t.allapot().get_kijelolt(), 1, "a megjegyzett GIMP");
        t.elemre_kattint("megnyitas")?;
        t.szinkron()?;
        assert_eq!(t.inditasok(), [parancs(&["gimp-2.10"], 9)]);
        // az almenü sorrendje a rendszeré marad
        assert_eq!(feliratok(&t.almenut_nyit(1)?), ALMENU_HAROMMAL);
        Ok(())
    })
}

#[test]
fn a_sikertelen_es_az_almenubol_inditas_nem_ir_megjegyzest() -> Eredmeny {
    let mappa = Probamappa::uj("nem-jegyez")?;
    let emlek = mappa.ut().join("tarsitasok.ini");
    let t = Tarsitas::emlekkel(emlek.clone(), Rendszer::Egyeb, HAROM)?;
    let sorok = t.almenut_nyit(1)?;
    t.kattint_sorra(&sorok, "GIMP")?;
    t.szinkron()?;
    assert!(!emlek.exists(), "az almenü kattintása nem választás");
    t.naplo.bukik.store(true, Ordering::SeqCst);
    t.valasztot_nyit(1)?;
    t.elemre_kattint("program-1")?;
    t.elemre_kattint("megnyitas")?;
    t.szinkron()?;
    assert!(!emlek.exists(), "a sikertelen indítás nem jegyződik meg");
    Ok(())
}

// ---------------------------------------------------------------- képernyőkép-mód

/// A `--kepernyokep --menu <menu>` képe egy egyképes képtárról.
fn kepernyokep(mappa: &Probamappa, menu: &str) -> Result<image::RgbImage, String> {
    let keptar = mappa.ut().join("keptar");
    std::fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
    image::RgbImage::from_pixel(64, 48, image::Rgb([70, 110, 160]))
        .save(keptar.join("kep.jpg"))
        .map_err(|h| h.to_string())?;
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: keptar,
        gyorstar: mappa.ut().join("gyorstar"),
        kimenet: mappa.ut().join("nezet.png"),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    };
    crate::kepernyokep::keszit_menuvel(&cel, Some(menu))?;
    Ok(image::open(&cel.kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8())
}

#[test]
fn a_kepernyokep_a_valasztot_nyitva_rajzolja() -> Eredmeny {
    let mappa = Probamappa::uj("kep-valaszto")?;
    let eredmeny = kepernyokep(&mappa, "openWithDialog");
    // Windowson nincs saját választó, a héj párbeszédét pedig a képernyőkép nem nyithatja meg
    if cfg!(windows) {
        assert!(eredmeny.is_err());
        return Ok(());
    }
    let kep = eredmeny?;
    // a PicasaPy-val azonos helyű ablak: fejléc és törzs
    assert_eq!(*kep.get_pixel(600, 140), image::Rgb([0xea, 0xea, 0xea]));
    assert_eq!(*kep.get_pixel(600, 480), image::Rgb([0xf3, 0xf3, 0xf3]));
    // mellette a halványított főablak
    assert_ne!(*kep.get_pixel(240, 600), image::Rgb([0xff, 0xff, 0xff]));
    Ok(())
}

#[test]
fn a_kepernyokep_a_tarsitas_almenut_nyitva_rajzolja() -> Eredmeny {
    let mappa = Probamappa::uj("kep-almenu")?;
    let eredmeny = kepernyokep(&mappa, "contextMenuOpenWithMenu");
    if cfg!(windows) {
        assert!(eredmeny.is_err());
        return Ok(());
    }
    // a nyitott almenü sora kiemelt a 310 képpontnál nyíló helyi menüben
    let kep = eredmeny?;
    let kiemelt = image::Rgb([0x83, 0xa7, 0xbd]);
    assert!((0..kep.height()).any(|y| *kep.get_pixel(312, y) == kiemelt));
    Ok(())
}
