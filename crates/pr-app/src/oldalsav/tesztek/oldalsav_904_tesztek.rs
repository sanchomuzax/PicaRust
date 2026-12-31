//! A saját és a beépített gyűjtemények sorai az oldalsáv modelljében (#904). Az elvárt sorrend és
//! láthatóság a futó PicasaPy mért viselkedése (lapos hasáb, fanézet, csukott és bezárt
//! gyűjtemény).

use super::*;
use crate::gyujtemeny_lista;

/// Név szerinti lista: a sorrend az elvárásokban nem függ a dátumtól.
fn modell() -> OldalsavModell {
    OldalsavModell::uj(
        &TaroltBeallitas {
            rendezes: Some("name"),
            ..TaroltBeallitas::default()
        },
        RendszerMappak::default(),
        Vec::new(),
    )
}

fn fa_modell() -> OldalsavModell {
    OldalsavModell::uj(
        &TaroltBeallitas {
            fa_nezet: Some("true"),
            ..TaroltBeallitas::default()
        },
        RendszerMappak::default(),
        vec!["/keptar".to_owned()],
    )
}

fn rendezesi_sor(nev: &str, ut: &str, kategoria: Option<&str>) -> MappaRendezesiSor {
    MappaRendezesiSor {
        nev: nev.to_owned(),
        ut: ut.to_owned(),
        kategoria: kategoria.map(str::to_owned),
        kep_db: 1,
        datum: None,
        osszmeret: 1,
        utolso_valtozas: 1,
    }
}

/// A sorok olvasható alakja: a fejlécek jelölve, a gyűjteménybeli mappasor behúzva.
fn alak(modell: &OldalsavModell) -> Vec<String> {
    modell
        .slint_elemek(&HashMap::new())
        .iter()
        .map(|sor| match sor.fajta.as_str() {
            "collection" => format!("#{} ({})", sor.nev, sor.db),
            "hidden" => format!("hidden:{}", sor.nev),
            _ if sor.gyujtemenyben => format!("  {}", sor.nev),
            _ => sor.nev.to_string(),
        })
        .collect()
}

/// Minden beépített és saját gyűjteményből egy mappa, plusz egy rejtett.
fn vegyes_keptar(modell: &mut OldalsavModell) {
    modell.frissit_adatok_csoporttal(
        vec![
            rendezesi_sor("a-sima", "/keptar/a-sima", None),
            rendezesi_sor("b-export", "/keptar/b-export", Some("Exported Pictures")),
            rendezesi_sor(
                "c-projekt",
                "/keptar/c-projekt",
                Some("Projects (internal)"),
            ),
            rendezesi_sor("d-egyeb", "/keptar/d-egyeb", Some("Other Stuff")),
            rendezesi_sor("e-web", "/keptar/e-web", Some("Web Albums")),
            rendezesi_sor("f-sajat", "/keptar/f-sajat", Some("Utazás")),
        ],
        vec![rendezesi_sor(
            "g-rejtett",
            "/keptar/g-rejtett",
            Some("Hidden Folders"),
        )],
    );
}

#[test]
fn gyujtemeny_904_fejlecek_darabszammal_es_nev_szerinti_sorokkal() {
    let mut modell = modell();
    modell.frissit_adatok(vec![
        rendezesi_sor("sima", "/keptar/sima", None),
        rendezesi_sor("z-kep", "/keptar/z", Some("Zeta")),
        rendezesi_sor("a-kep", "/keptar/a", Some("Alfa")),
    ]);

    let sorok = modell.slint_elemek(&HashMap::new());
    let fejlecek: Vec<_> = sorok
        .iter()
        .filter(|sor| sor.fajta == "collection")
        .map(|sor| (sor.nev.to_string(), sor.db))
        .collect();
    assert_eq!(fejlecek, [("Alfa".to_owned(), 1), ("Zeta".to_owned(), 1)]);
    for (nev, ut) in [("a-kep", "/keptar/a"), ("z-kep", "/keptar/z")] {
        // a saját gyűjtemény mappája a Mappák alatt is, a gyűjteménye alatt is látszik
        let sorai: Vec<_> = sorok
            .iter()
            .filter(|sor| sor.fajta == "folder" && sor.ut == ut)
            .map(|sor| (sor.gyujtemenyben, sor.nev == nev))
            .collect();
        assert_eq!(sorai, [(false, true), (true, true)], "{ut}");
    }
    assert!(sorok
        .iter()
        .any(|sor| sor.ut == "/keptar/sima" && !sor.gyujtemenyben));
}

#[test]
fn gyujtemeny_1019_a_gorgo_a_mappalista_vegen_megall() {
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("00Utazás");
    modell.frissit_adatok(vec![
        rendezesi_sor("sima", "/keptar/sima", None),
        rendezesi_sor("utazas", "/keptar/utazas", Some("Utazás")),
    ]);
    modell.kijelol_utat("/keptar/utazas");

    let sorok = modell.slint_elemek(&HashMap::new());
    assert!(sorok
        .iter()
        .any(|sor| sor.gyujtemenyben && sor.ut == "/keptar/utazas"));
    assert_eq!(modell.szomszed_mappa_sora(1), None);
    let sima = sorok.iter().position(|sor| sor.ut == "/keptar/sima");
    assert!(sima.is_some());
    assert_eq!(modell.szomszed_mappa_sora(-1), sima);
}

#[test]
fn gyujtemeny_904_a_sorrend_mappak_rejtett_csoport_sajat_gyujtemeny() {
    let mut modell = modell();
    vegyes_keptar(&mut modell);

    assert_eq!(
        alak(&modell),
        [
            "a-sima",
            "b-export",
            "e-web",
            "f-sajat",
            "hidden:Rejtett mappák",
            "g-rejtett",
            "#Utazás (1)",
            "  f-sajat",
        ]
    );
    // a fejléc a listában álló mappákat számolja (a projekt és az egyéb mappa nélkül)
    assert_eq!(modell.mappa_db(), 5);
}

#[test]
fn gyujtemeny_904_a_projektek_es_az_egyebek_sorai_nev_szerint_a_rejtettek_nelkul() {
    let mut modell = modell();
    modell.frissit_adatok_csoporttal(
        vec![
            rendezesi_sor("Zebra", "/keptar/z", Some("Projects (internal)")),
            rendezesi_sor("alma", "/keptar/a", Some("projects (INTERNAL)")),
            rendezesi_sor("Vegyes", "/keptar/v", Some("Other Stuff")),
            rendezesi_sor("sima", "/keptar/s", None),
        ],
        vec![rendezesi_sor("rejtett", "/keptar/r", Some("Other Stuff"))],
    );
    let nevek = |sorok: Vec<BeepitettSor>| -> Vec<(String, i32)> {
        sorok.into_iter().map(|sor| (sor.nev, sor.db)).collect()
    };
    assert_eq!(
        nevek(modell.projekt_sorok()),
        [("alma".to_owned(), 1), ("Zebra".to_owned(), 1)]
    );
    assert_eq!(nevek(modell.egyeb_sorok()), [("Vegyes".to_owned(), 1)]);
    assert_eq!(modell.elso_lathato_mappa(), Some("/keptar/s"));
}

#[test]
fn gyujtemeny_904_a_fo_fejlec_csukasa_a_sajat_gyujtemenyeket_nem_rejti_el() {
    let mut modell = modell();
    vegyes_keptar(&mut modell);

    modell.fejlec_kapcsol();

    assert_eq!(alak(&modell), ["#Utazás (1)", "  f-sajat"]);
    assert_eq!(modell.mappa_db(), 5);
    modell.fejlec_kapcsol();
    assert_eq!(alak(&modell).len(), 8);
}

#[test]
fn gyujtemeny_904_a_fanezetben_is_megvan_a_rejtett_mappak_csoport() {
    let mut modell = fa_modell();
    vegyes_keptar(&mut modell);

    let sorok = alak(&modell);
    let csoport = sorok
        .iter()
        .position(|sor| sor == "hidden:Rejtett mappák")
        .unwrap_or(sorok.len());
    assert_eq!(
        sorok[csoport..],
        [
            "hidden:Rejtett mappák",
            "g-rejtett",
            "#Utazás (1)",
            "  f-sajat",
        ],
        "{sorok:?}"
    );
    // a fában minden mappa benne van, a saját gyűjteményé és a projekté is
    for nev in ["c-projekt", "d-egyeb", "f-sajat", "g-rejtett"] {
        assert!(
            sorok[..csoport].iter().any(|sor| sor == nev),
            "{nev}: {sorok:?}"
        );
    }
    modell.fejlec_kapcsol();
    assert_eq!(alak(&modell), ["#Utazás (1)", "  f-sajat"]);
}

#[test]
fn gyujtemeny_904_a_kijelolt_mappa_minden_sora_kijelolt() {
    let mut modell = modell();
    modell.frissit_adatok(vec![
        rendezesi_sor("a", "/keptar/a", Some("Utazás")),
        rendezesi_sor("b", "/keptar/b", None),
    ]);
    // lista: a, b, #Utazás, a; a másolatot kattintjuk
    assert_eq!(modell.sor_kattintas(3).as_deref(), Some("/keptar/a"));
    assert_eq!(modell.aktiv_sor_index(), 3);
    let kijelolt: Vec<bool> = modell
        .slint_elemek(&HashMap::new())
        .iter()
        .map(|sor| sor.kijelolt)
        .collect();
    assert_eq!(kijelolt, [true, false, false, true]);
    // útvonal szerinti kijelölésnél a lista sora az elsődleges
    modell.kijelol_utat("/keptar/b");
    modell.kijelol_utat("/keptar/a");
    assert_eq!(modell.aktiv_sor_index(), 0);
}

#[test]
fn gyujtemeny_904_a_tarolt_sorrend_csukott_allapot_es_ures_gyujtemeny_megmarad() {
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("10Zeta|10Alfa|00Üres");
    modell.frissit_adatok(vec![
        rendezesi_sor("z-kep", "/keptar/z", Some("Zeta")),
        rendezesi_sor("a-kep", "/keptar/a", Some("Alfa")),
    ]);

    let sorok = modell.slint_elemek(&HashMap::new());
    let fejlecek: Vec<_> = sorok
        .iter()
        .filter(|sor| sor.fajta == "collection")
        .map(|sor| (sor.nev.to_string(), sor.kibontva, sor.db))
        .collect();
    assert_eq!(
        fejlecek,
        [
            ("Zeta".to_owned(), false, 1),
            ("Alfa".to_owned(), false, 1),
            ("Üres".to_owned(), true, 0),
        ]
    );
    assert!(!sorok.iter().any(|sor| sor.gyujtemenyben));
    assert_eq!(
        gyujtemeny_lista::kodol(modell.gyujtemenyek()),
        "10Zeta|10Alfa|00Üres"
    );
}

#[test]
fn gyujtemeny_904_a_bezart_gyujtemeny_mappasorai_eltunnek_a_gyujtemeny_alol() {
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("01Zárt|00Nyitott");
    let mappak = vec![
        rendezesi_sor("zart", "/keptar/zart", Some("Zárt")),
        rendezesi_sor("nyitott", "/keptar/nyitott", Some("Nyitott")),
    ];
    modell.frissit_adatok(mappak);

    assert_eq!(
        modell.zart_mappak(),
        std::collections::HashSet::from([std::path::PathBuf::from("/keptar/zart")])
    );
    // a Mappák listáján a mappa megmarad, a bezárt gyűjtemény alatt nincs sora
    assert_eq!(
        alak(&modell),
        ["nyitott", "zart", "#Zárt (1)", "#Nyitott (1)", "  nyitott",]
    );
    let bezart: Vec<_> = modell
        .slint_elemek(&HashMap::new())
        .iter()
        .filter(|sor| sor.fajta == "collection")
        .map(|sor| sor.bezart)
        .collect();
    assert_eq!(bezart, [true, false]);
    // a kérdés csak a rácsban látható képes mappákat veszi figyelembe
    let lathato = [std::path::PathBuf::from("/keptar/nyitott")];
    assert!(modell.zaras_mindent_elrejt_lathato("Nyitott", &lathato));
    assert!(!modell.zaras_mindent_elrejt_lathato("Zárt", &lathato));
    assert!(!modell.zaras_mindent_elrejt_lathato("Nyitott", &[]));
}

#[test]
fn gyujtemeny_904m_a_beepitett_nevu_gyujtemeny_nem_visz_beepitett_mappat() {
    let mut modell = modell();
    let nevek = [
        "Other Stuff",
        "Exported Pictures",
        "Web Albums",
        "Hidden Folders",
        "Projects (internal)",
        "Folders on Disk",
    ];
    modell.frissit_adatok(
        nevek
            .iter()
            .map(|nev| rendezesi_sor(nev, &format!("/keptar/{nev}"), Some(nev)))
            .collect(),
    );
    for nev in nevek {
        modell.gyujtemeny_valtas(Valtas::Uj(nev.to_owned()));
        modell.gyujtemeny_valtas(Valtas::Bezart(nev.to_owned(), true));
    }
    let fejlecek: Vec<String> = alak(&modell)
        .into_iter()
        .filter(|sor| sor.starts_with('#'))
        .collect();
    assert_eq!(fejlecek, nevek.map(|nev| format!("#{nev} (0)")));
    assert!(modell.zart_mappak().is_empty());
}

#[test]
fn gyujtemeny_904_a_betoltes_elotti_muveletek_a_tarolt_listara_is_ervenyesek() {
    let mut modell = modell();
    modell.frissit_adatok(vec![
        rendezesi_sor("a", "/keptar/a", Some("A")),
        rendezesi_sor("b", "/keptar/b", Some("B")),
    ]);
    // a tárolt beállítás még nem érkezett meg, a felhasználó már dolgozik
    modell.gyujtemeny_valtas(Valtas::Bezart("A".to_owned(), true));
    modell.gyujtemeny_valtas(Valtas::Csukott("B".to_owned(), true));
    modell.gyujtemeny_valtas(Valtas::Uj("Friss".to_owned()));
    modell.gyujtemeny_valtas(Valtas::Atnevezes {
        regi: "Regi".to_owned(),
        uj: "Uj".to_owned(),
    });
    modell.gyujtemeny_valtas(Valtas::Torol("Torlendo".to_owned()));
    assert!(!modell.gyujtemenyek_betoltve());

    modell.gyujtemenyek_betoltese("00B|00A|00Regi|00Torlendo");

    assert!(modell.gyujtemenyek_betoltve());
    assert_eq!(
        gyujtemeny_lista::kodol(modell.gyujtemenyek()),
        "10B|01A|00Uj|00Friss"
    );
}

#[test]
fn gyujtemeny_904_betoltes_utan_a_valtas_nem_jatszodik_le_ujra() {
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("00A");
    modell.gyujtemeny_valtas(Valtas::Bezart("A".to_owned(), true));
    // egy második betöltés a tárolt alakot adja
    modell.gyujtemenyek_betoltese("00A");
    assert_eq!(gyujtemeny_lista::kodol(modell.gyujtemenyek()), "00A");
}

/// A PicasaPy a csukottságot név szerint memóriában tartja (`FolderPane.qml` `collapsedCollections`),
/// és semmilyen más gyűjteményművelet nem törli belőle.
#[test]
fn gyujtemeny_904m_a_talalt_nev_csukottsaga_mas_muveletet_is_tulel() {
    let sima = || rendezesi_sor("sima", "/keptar/sima", None);
    let utazas = |nev: &str| rendezesi_sor("nyar", "/keptar/nyar", Some(nev));
    let mut modell = modell();
    modell.gyujtemenyek_betoltese("");
    modell.frissit_adatok(vec![sima(), utazas("Utazás")]);
    modell.gyujtemeny_valtas(Valtas::Csukott("Utazás".to_owned(), true));
    assert!(!alak(&modell).contains(&"  nyar".to_owned()));

    // az utolsó mappája kikerül, közben más gyűjtemény készül
    modell.frissit_adatok(vec![sima()]);
    modell.gyujtemeny_valtas(Valtas::Uj("Friss".to_owned()));
    modell.gyujtemeny_valtas(Valtas::Rogzites);
    assert_eq!(gyujtemeny_lista::kodol(modell.gyujtemenyek()), "00Friss");

    // más írásmóddal nyitva, a pontos névvel csukva jön vissza
    modell.frissit_adatok(vec![sima(), utazas("UTAZÁS")]);
    assert!(alak(&modell).contains(&"  nyar".to_owned()));
    modell.frissit_adatok(vec![sima(), utazas("Utazás")]);
    let sorok = alak(&modell);
    assert!(sorok.contains(&"#Utazás (1)".to_owned()), "{sorok:?}");
    assert!(!sorok.contains(&"  nyar".to_owned()), "{sorok:?}");
}
