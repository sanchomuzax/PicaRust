//! A be nem járható és a másik fájlrendszeren ülő mappa mintái a PicasaPy futtatott kimenete
//! ellen (#316). A táblák a szülő modulban vannak, a mintalisták a `tests/valtozas_meres.py`
//! `_Minta` listáival azonosak.

use super::{
    jogosultsagi_tablat_vet_ossze, tablat_merek, Minta, TesztMappa, IDEGEN, KULSO_KEP, KULSO_LINK,
    PICASAPY_BEJARHATATLAN_MERES, PICASAPY_IDEGEN_ESZKOZ_MERES, URES_MINTA,
};

const TESTVER: &str = "testver/testver.jpg";
const ZART_KEP: &str = "zart/zart.jpg";

const BEJARHATATLAN_MINTAK: [Minta; 12] = [
    Minta {
        nev: "bejarhatatlan_almappa_kepes_testverrel",
        kepek: &[TESTVER, ZART_KEP],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "bejarhatatlan_almappa_sajat_almappaval",
        kepek: &[TESTVER, ZART_KEP, "zart/al/al.jpg"],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "bejarhatatlan_almappaban_torolt_mappa",
        kepek: &[TESTVER, ZART_KEP, "zart/al/al.jpg"],
        torlendo: &["zart/al"],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "bejarhatatlan_almappa_inivel",
        kepek: &[TESTVER, ZART_KEP],
        fajlok: &["zart/.picasa.ini"],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_ini_es_bejarhatatlan_almappa",
        kepek: &[ZART_KEP],
        fajlok: &[".picasa.ini"],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "nevszurt_es_bejarhatatlan_almappa",
        kepek: &[ZART_KEP],
        mappak: &["temp"],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_bejarhatatlan_kepes_almappaval",
        kepek: &[ZART_KEP],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "gyoker_bejarhatatlan_csak_inis_almappaval",
        fajlok: &["zart/.picasa.ini"],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "linkelt_bejarhatatlan_celmappa",
        kepek: &[TESTVER, KULSO_KEP],
        kezdo_linkek: KULSO_LINK,
        bejarhatatlan: Some("../kulso"),
        ..URES_MINTA
    },
    Minta {
        nev: "bejarhatatlan_almappaban_linkelt_mappa",
        kepek: &[TESTVER, ZART_KEP, KULSO_KEP],
        kezdo_linkek: &[("zart/link", "../kulso")],
        bejarhatatlan: Some("zart"),
        ..URES_MINTA
    },
    Minta {
        nev: "bejarhatatlan_gyoker",
        kepek: &["gyoker.jpg", TESTVER],
        bejarhatatlan: Some("."),
        ..URES_MINTA
    },
    Minta {
        nev: "bejarhatatlan_gyoker_nevszurt_mappaval",
        kepek: &["gyoker.jpg", TESTVER],
        mappak: &["temp"],
        bejarhatatlan: Some("."),
        ..URES_MINTA
    },
];

/// A korábban linkelt képes mappa linkje a másik fájlrendszer üres mappájára áll át.
const IDEGENRE_ALL: Minta = Minta {
    kepek: &[TESTVER, KULSO_KEP],
    kezdo_linkek: KULSO_LINK,
    torlendo: &["link"],
    linkek: &[("link", IDEGEN)],
    ..URES_MINTA
};

const IDEGEN_ESZKOZ_MINTAK: [Minta; 6] = [
    Minta {
        nev: "ures_mappa_masik_fajlrendszeren",
        ..IDEGENRE_ALL
    },
    Minta {
        nev: "ures_mappa_azonos_fajlrendszeren",
        mappak: &["../ures"],
        linkek: &[("link", "../ures")],
        ..IDEGENRE_ALL
    },
    Minta {
        nev: "masik_fajlrendszeren_csak_maga_a_mappa_marad",
        kepek: &[TESTVER, KULSO_KEP, "../kulso/al/al.jpg"],
        ..IDEGENRE_ALL
    },
    Minta {
        nev: "ket_link_ugyanarra_az_ures_idegen_mappara",
        kepek: &[TESTVER, KULSO_KEP, "../masik/masik.jpg"],
        kezdo_linkek: &[("link", "../kulso"), ("link2", "../masik")],
        torlendo: &["link", "link2"],
        linkek: &[("link", IDEGEN), ("link2", IDEGEN)],
        ..IDEGENRE_ALL
    },
    Minta {
        nev: "gyoker_ures_idegen_mappaval",
        kepek: &[KULSO_KEP],
        ..IDEGENRE_ALL
    },
    Minta {
        nev: "gyoker_ini_es_ures_idegen_mappa",
        kepek: &[KULSO_KEP],
        fajlok: &[".picasa.ini"],
        ..IDEGENRE_ALL
    },
];

#[test]
fn a_picasapy_bejarhatatlan_mappa_kimenete_egyezik() -> Result<(), String> {
    jogosultsagi_tablat_vet_ossze(
        "a_picasapy_bejarhatatlan_mappa_kimenete_egyezik",
        &BEJARHATATLAN_MINTAK,
        PICASAPY_BEJARHATATLAN_MERES,
    )
}

#[test]
fn a_picasapy_masik_fajlrendszer_kimenete_egyezik() -> Result<(), String> {
    let alap = TesztMappa::uj()?;
    assert_eq!(
        tablat_merek(&IDEGEN_ESZKOZ_MINTAK, &alap)?,
        PICASAPY_IDEGEN_ESZKOZ_MERES
    );
    Ok(())
}
