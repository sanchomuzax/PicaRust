//! A Címkék panel modelljének szabálytesztjei és lemezmentességi próbái (#311).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;

fn kep(sor: usize, mappa: &str, nev: &str, cimkek: Option<&str>, irhato: bool) -> KepCimkeAdat {
    KepCimkeAdat::uj(sor, nev, mappa, cimkek, irhato)
}

#[test]
fn beirt_szoveg_vesszovel_bontva_tisztul_es_az_ures_reszek_kimaradnak() {
    assert_eq!(
        beirt_cimkek_bontasa("  Árvíz   tűrő , ,  alfa ,  , beta \t gamma "),
        vec!["Árvíz tűrő", "alfa", "beta gamma"]
    );
    assert!(beirt_cimkek_bontasa(" , , \t ").is_empty());
}

#[test]
fn az_ascii_es_a_teljes_kisbetusites_eltero_szerepe_ekezetes_betuknel() {
    // A látható lista ASCII-kisbetűsítője az `Á`-t és `á`-t külön hagyja.
    assert_eq!(cimke_ascii_kisbetu("Árvíz ABC"), "Árvíz abc");
    assert_ne!(cimke_ascii_kisbetu("Árvíz"), cimke_ascii_kisbetu("árvíz"));
    // A hozzáadás/törlés összehasonlítása Unicode casefold: `Árvíz` == `árvíz`, de `á` != `a`.
    assert!(cimkek_azonosak("Árvíz", "árvíz"));
    assert!(cimkek_azonosak("Straße", "STRASSE"));
    assert!(!cimkek_azonosak("árvíz", "arviz"));
}

#[test]
fn unicode_teljes_casefolding_c_es_f_szabalyok_egyeznek() {
    // A keresett kulcsesetek: ß, ẞ, ς/σ, İ, ǅ.
    assert!(cimkek_azonosak("Straße", "straẞe"));
    assert!(cimkek_azonosak("STRASSE", "straße"));
    assert!(cimkek_azonosak("Σοφίας", "σοφίασ"));
    assert!(cimkek_azonosak("ΣΟΦΊΑς", "σοφίασ"));
    assert!(cimkek_azonosak("İstanbul", "i\u{0307}stanbul"));
    assert!(cimkek_azonosak("ǅakovo", "ǄAKOVO"));
    assert!(cimkek_azonosak("ǅakovo", "ǆakovo"));

    // További CaseFolding.txt C+F kategóriák (görög, cirill, örmény, cseroki, ligatúrák).
    assert_eq!(cimke_osszehasonlito_alak("µſŉǰ"), "μs\u{02bc}nj\u{030c}");
    assert!(cimkek_azonosak("ᾈ", "ᾀ"));
    assert!(cimkek_azonosak("ᾈ", "ἀι"));
    assert!(cimkek_azonosak("ᾨ", "ὠι"));
    assert!(cimkek_azonosak("ᲀ", "В"));
    assert!(cimkek_azonosak("և", "եւ"));
    assert!(cimkek_azonosak("Ꭰ", "ꭰ"));
    assert!(cimkek_azonosak("Ᏸ", "ᏸ"));
    assert!(cimkek_azonosak("ﬃ", "FFI"));
    assert!(cimkek_azonosak("ﬅ", "ST"));
}

#[test]
fn a_plusz_gomb_es_beviteli_uresseg_qml_trim_szerint_mukodik() {
    let egy = [kep(0, "/m", "a.jpg", None, true)];

    // U+001C..U+001F a QML String.trim() szerint nem fehér szóköz: a + gomb aktív marad,
    // és nem nyitja meg a szöveg nélküli párbeszédet, a tisztítás viszont üresre viszi.
    for jel in ["\u{001c}", "\u{001d}", "\u{001e}", "\u{001f}"] {
        let allapot = panel_allapota(&egy, jel, false);
        assert!(allapot.plusz_gomb_engedett, "jel={jel:?}");
        assert!(!matches!(
            beviteli_muvelet(&egy, jel),
            BeviteliMuvelet::SzovegNelkuliParbeszed
        ));
    }

    // U+FEFF (BOM / ZWNBSP) a QML String.trim() szerint fehér szóköz: + tiltott, submit = notext.
    let bom_allapot = panel_allapota(&egy, "\u{feff}", false);
    assert!(!bom_allapot.plusz_gomb_engedett);
    assert!(!panel_allapota(&egy, " \u{feff}\t ", false).plusz_gomb_engedett);
    assert_eq!(
        beviteli_muvelet(&egy, "\u{feff}"),
        BeviteliMuvelet::SzovegNelkuliParbeszed
    );
    assert!(beviteli_token_lepesek(&egy, "\u{feff}").is_empty());
    assert_eq!(beirt_cimkek_bontasa("alma, \u{feff}"), vec!["alma"]);

    let mut gy = Gyorscimkek::uj();
    let res = gy.beirt_hozzaadasa(&egy, "\u{feff}", &[]);
    assert!(res.lepesek.is_empty());
    assert!(res.osszesitett_terv.valtozasok.is_empty());
}

#[test]
fn irasvedett_kijelolesnel_a_hozzaadas_tiltott_de_az_eltavolitas_tervezett() {
    let csak_vedett = [kep(0, "/v", "a.jpg", Some("régi"), false)];
    let vegyes = [
        kep(0, "/m", "a.jpg", Some("régi"), true),
        kep(1, "/v", "b.jpg", Some("régi"), false),
    ];

    for kepek in [&csak_vedett[..], &vegyes[..]] {
        assert_eq!(hozzaadas_terve(kepek, "új"), MuveletTerv::default());
        assert_eq!(
            beirt_hozzaadas_terve(kepek, "új, másik"),
            MuveletTerv::default()
        );
    }

    let csak_vedett_eltavolitas = eltavolitas_terve(&csak_vedett, "RÉGI");
    assert_eq!(csak_vedett_eltavolitas.cimkek, vec!["RÉGI"]);
    assert_eq!(csak_vedett_eltavolitas.valtozasok.len(), 1);
    assert_eq!(csak_vedett_eltavolitas.valtozasok[0].sor, 0);
    assert_eq!(
        csak_vedett_eltavolitas.valtozasok[0].utana,
        Vec::<String>::new()
    );

    let vegyes_eltavolitas = eltavolitas_terve(&vegyes, "régi");
    assert_eq!(vegyes_eltavolitas.valtozasok.len(), 2);
    assert!(vegyes_eltavolitas
        .valtozasok
        .iter()
        .all(|valtozas| valtozas.utana.is_empty()));
    assert_eq!(eltavolitas_terve(&[], "régi"), MuveletTerv::default());
}

#[test]
fn a_beirt_tobb_tokenes_hozzaadas_nem_veszi_fel_ketszer_ugyanazt_a_cimket() {
    let kepek = [
        kep(0, "/m", "a.jpg", Some("régi"), true),
        kep(1, "/m", "b.jpg", None, true),
    ];
    let terv = beirt_hozzaadas_terve(&kepek, "  Árvíz ,  árvíz , új   címke , RÉGI ");
    assert_eq!(terv.cimkek, vec!["Árvíz", "árvíz", "új címke", "RÉGI"]);
    assert_eq!(terv.valtozasok.len(), 2);
    assert_eq!(
        terv.valtozasok[0],
        KepCimkeValtozas {
            sor: 0,
            elotte: vec!["régi".to_owned()],
            utana: vec!["régi".to_owned(), "Árvíz".to_owned(), "új címke".to_owned(),],
            ini_ertek: None,
            tarolas: CimkeTarolasiTerv::JpegIptcElso {
                iptc_cimkek: vec!["régi".to_owned(), "Árvíz".to_owned(), "új címke".to_owned(),],
                ini_tartalek: Some("régi,Árvíz,új címke".to_owned()),
            },
        }
    );
    assert_eq!(
        terv.valtozasok[1],
        KepCimkeValtozas {
            sor: 1,
            elotte: vec![],
            utana: vec!["Árvíz".to_owned(), "új címke".to_owned(), "RÉGI".to_owned(),],
            ini_ertek: None,
            tarolas: CimkeTarolasiTerv::JpegIptcElso {
                iptc_cimkek: vec!["Árvíz".to_owned(), "új címke".to_owned(), "RÉGI".to_owned(),],
                ini_tartalek: Some("Árvíz,új címke,RÉGI".to_owned()),
            },
        }
    );
}

#[test]
fn a_hosszu_ekezetes_token_nem_csonkul_128_bajtnal() {
    // Spec A4 tudatos eltérés: többbájtos UTF-8 karaktert nem vág félbe 128 bájtnál.
    let hosszu = "Á".repeat(80); // 160 bájt
    assert_eq!(cimke_tisztitas(&hosszu), hosszu);
    assert_eq!(beirt_cimkek_bontasa(&hosszu), vec![hosszu]);
}

#[test]
fn lathato_cimkek_gyakorisag_es_forditott_nevsor_szerint_rendezodnek_darabszammal() {
    let kepek = [
        kep(0, "/m", "a.jpg", Some("Nature, Alpha, Árvíz"), true),
        kep(1, "/m", "b.jpg", Some("nature, Beta, alpha"), true),
        kep(2, "/m", "c.jpg", Some("Nature, Gamma"), true),
    ];
    let lathatok = lathato_cimkek(&kepek);
    assert_eq!(
        lathatok,
        vec![
            LathatoCimke {
                szoveg: "Nature".to_owned(),
                darab: 3,
            },
            LathatoCimke {
                szoveg: "Alpha".to_owned(),
                darab: 2,
            },
            LathatoCimke {
                szoveg: "Árvíz".to_owned(),
                darab: 1,
            },
            LathatoCimke {
                szoveg: "Gamma".to_owned(),
                darab: 1,
            },
            LathatoCimke {
                szoveg: "Beta".to_owned(),
                darab: 1,
            },
        ]
    );
}

#[test]
fn mappaszintu_irasvedettseg_mappankent_legfeljebb_egyszer_kerdez() {
    let kepek = [
        kep(0, "/irhato", "a.jpg", None, true),
        kep(1, "/irhato", "b.jpg", None, true),
        kep(2, "/vedett", "c.jpg", None, false),
        kep(3, "/vedett", "d.jpg", None, false),
        kep(4, "/masik", "e.jpg", None, true),
    ];
    let hivasok = Cell::new(0usize);
    let olvashato = kijeloles_csak_olvashato_mappaval(&kepek, |mappa| {
        hivasok.set(hivasok.get() + 1);
        mappa != "/vedett"
    });
    assert!(olvashato);
    // Az első két fotó `/irhato`, a harmadik `/vedett`: ott megállhat a ciklus (2 hívás).
    assert_eq!(hivasok.get(), 2);
}

#[test]
fn a_spec_0x0063ae00_egyelemu_agja_megelozi_a_teljes_album_fejlecet() {
    let picasapy_fejlec = super::meres_tesztek::PICASAPY_MERES
        .lines()
        .find(|sor| sor.starts_with("qml_heading|egyelem_es_teljes_album|"));
    assert_eq!(
        picasapy_fejlec,
        Some("qml_heading|egyelem_es_teljes_album|ures=|egy=Tags in egy.jpg:|egy_teljes=Tags in the current selection (whole album):|tobb=Tags in the current selection:")
    );

    let egy = [kep(0, "/m", "nyar.jpg", Some("a"), true)];
    let ketto = [
        kep(0, "/m", "a.jpg", None, true),
        kep(1, "/m", "b.jpg", None, true),
    ];
    let vedett = [
        kep(0, "/m", "a.jpg", None, true),
        kep(1, "/v", "b.jpg", None, false),
    ];

    let ures = panel_allapota(&[], "", false);
    assert!(!ures.van_kijeloles);
    assert!(ures.kijeloles_kero_szoveg);
    assert!(!ures.beviteli_mezo_engedett);
    assert!(!ures.plusz_gomb_engedett);
    assert_eq!(ures.fejlec.angol_szoveg(), "");

    let egy_allapot = panel_allapota(&egy, "   ", false);
    assert!(egy_allapot.cimkezheto);
    assert!(egy_allapot.beviteli_mezo_engedett);
    assert!(!egy_allapot.plusz_gomb_engedett);
    assert_eq!(egy_allapot.fejlec.angol_szoveg(), "Tags in nyar.jpg:");

    let tobb_allapot = panel_allapota(&ketto, "uj", false);
    assert!(tobb_allapot.plusz_gomb_engedett);
    assert_eq!(
        tobb_allapot.fejlec.angol_szoveg(),
        "Tags in the current selection:"
    );

    let egy_teljes_allapot = panel_allapota(&egy, "", true);
    assert_eq!(
        egy_teljes_allapot.fejlec,
        FejlecSzoveg::EgyKep {
            fajlnev: "nyar.jpg".to_owned()
        }
    );
    assert_eq!(
        egy_teljes_allapot.fejlec.angol_szoveg(),
        "Tags in nyar.jpg:"
    );

    let teljes_allapot = panel_allapota(&ketto, "", true);
    assert_eq!(
        teljes_allapot.fejlec.angol_szoveg(),
        "Tags in the current selection (whole album):"
    );

    let vedett_allapot = panel_allapota(&vedett, "uj", false);
    assert!(vedett_allapot.csak_olvashato);
    assert!(!vedett_allapot.cimkezheto);
    assert!(vedett_allapot.irasvedett_figyelmeztetes);
    assert!(!vedett_allapot.beviteli_mezo_engedett);
    assert!(!vedett_allapot.plusz_gomb_engedett);
    assert!(!vedett_allapot.gyorscimke_gombok_engedettek);
}

#[test]
fn szoveg_nelkuli_es_tomeges_kijeloles_beviteli_dontesei() {
    let egy = [kep(0, "/m", "a.jpg", None, true)];
    assert_eq!(beviteli_muvelet(&[], ""), BeviteliMuvelet::NincsKijeloles);
    assert_eq!(
        beviteli_muvelet(&[kep(0, "/v", "a.jpg", None, false)], ""),
        BeviteliMuvelet::Irasvedett
    );
    assert_eq!(
        beviteli_muvelet(&egy, "   \t "),
        BeviteliMuvelet::SzovegNelkuliParbeszed
    );

    let harminc: Vec<KepCimkeAdat> = (0..30)
        .map(|i| kep(i, "/m", &format!("{i}.jpg"), None, true))
        .collect();
    let harmincegy: Vec<KepCimkeAdat> = (0..31)
        .map(|i| kep(i, "/m", &format!("{i}.jpg"), None, true))
        .collect();
    assert_eq!(
        beviteli_muvelet(&harminc, "t1, t2"),
        BeviteliMuvelet::Hozzaadas {
            cimkek: vec!["t1".to_owned(), "t2".to_owned()],
            tomeges_megerosites_kell: false,
        }
    );
    assert_eq!(
        beviteli_muvelet(&harmincegy, "t1, t2"),
        BeviteliMuvelet::Hozzaadas {
            cimkek: vec!["t1".to_owned(), "t2".to_owned()],
            tomeges_megerosites_kell: true,
        }
    );
}

#[test]
fn a_tiz_gyorscimke_2_3_2_3_elrendezes_es_a_spec_autofill_elteresek() {
    let elrendezes = gyorscimke_elrendezes();
    assert_eq!(elrendezes.csoport_szelesseg, 266);
    assert_eq!(elrendezes.csoport_magassag, 98);
    assert_eq!(elrendezes.gomb_kozep_hezag, 2);
    assert_eq!(
        elrendezes.sorok.iter().map(Vec::len).collect::<Vec<_>>(),
        vec![2, 3, 2, 3]
    );
    assert_eq!(elrendezes.elvalaszto_elso_sor_utan.szelesseg, 242);
    assert_eq!(elrendezes.elvalaszto_elso_sor_utan.magassag, 3);
    assert_eq!(elrendezes.elvalaszto_elso_sor_utan.y, 286);
    assert_eq!(elrendezes.sorok[0][0].szelesseg, 128);
    assert_eq!(elrendezes.sorok[0][1].szelesseg, 129);
    assert_eq!(elrendezes.sorok[1][0].szelesseg, 85);
    assert_eq!(elrendezes.sorok[2][0].y, 315);
    assert_eq!(elrendezes.sorok[3][2].szlot, 9);

    // Spec 0x0063d550 eltérés a PicasaPy-tól: kikapcsolt recent-kapcsolónál a recent
    // értékek nem esnek ki az Autofill jelöltlistájából.
    let konyvtar = [
        kep(0, "/m", "a.jpg", Some("Alpha,Beta"), true),
        kep(1, "/m", "b.jpg", Some("Gamma"), true),
    ];
    let mut gy = Gyorscimkek::betolt(&["", "", "", "", "", "", "", "", "", ""], false, &["Alpha"]);
    assert_eq!(
        gy.autofill_jeloltek(&konyvtar),
        vec!["Alpha", "Beta", "Gamma"]
    );
    let mut betoltott = Vec::new();
    let eredmeny = gy.autofill_alkalmaz(&konyvtar, &mut betoltott);
    assert_eq!(&eredmeny[..3], &["Alpha", "Beta", "Gamma"]);

    // Spec 0x0083f8f0 eltérés a PicasaPy-tól: bekapcsolt recentnél a rejtett 0..1 kézi
    // szlot tartalma nem tiltja el a jelöltet a 2..9 mezőkből.
    let mut gy_rejtett = Gyorscimkek::betolt(
        &["Gamma", "", "", "", "", "", "", "", "", ""],
        true,
        &["Alpha"],
    );
    let mut betoltott2 = Vec::new();
    let eredmeny2 = gy_rejtett.autofill_alkalmaz(&konyvtar, &mut betoltott2);
    assert_eq!(eredmeny2[2], "Beta");
    assert_eq!(eredmeny2[3], "Gamma");
}

#[test]
fn picasapy_altal_is_kitoltott_szukozos_autofill_jelolt_ures_marad() {
    let minta = super::meres_tesztek::PICASAPY_MERES
        .lines()
        .find(|sor| sor.starts_with("spec_diff|autofill_szokoz_jelolt_picasapy|"));
    assert_eq!(
        minta,
        Some("spec_diff|autofill_szokoz_jelolt_picasapy|slot2=0020|button2=")
    );

    let konyvtar = [kep(0, "/af", "ures.png", Some(" "), true)];
    let mut gy = Gyorscimkek::uj();
    assert_eq!(gy.autofill_jeloltek(&konyvtar), vec![" "]);
    let mut betoltott = Vec::new();
    let _ = gy.autofill_alkalmaz(&konyvtar, &mut betoltott);

    assert!(gy.kezi_cimkek()[2].is_empty());
    assert!(!gy.gomb_cimkek().iter().any(|cimke| cimke == " "));
    assert!(betoltott.is_empty());
}

#[test]
fn a_gyorscimke_kattintas_30_folotti_kijelolesnel_nem_frissiti_elore_a_legutobbiakat() {
    let mut gy = Gyorscimkek::betolt(&["", "", "Régi", "", "", "", "", "", "", ""], true, &[]);
    let harmincegy: Vec<KepCimkeAdat> = (0..31)
        .map(|i| kep(i, "/m", &format!("{i}.jpg"), None, true))
        .collect();
    let terv = gy.kattintas_terve(2, &harmincegy);
    assert!(matches!(
        terv,
        GyorscimkeKattintasTerv::Hozzaadas {
            tomeges_megerosites_kell: true,
            ..
        }
    ));
    // Spec A3: nem erősített tömeges műveletnél a Legutóbbiak még nem frissülhetnek.
    assert!(gy.legutobbiak().is_empty());
}

#[test]
fn begepelt_es_gyorscimkes_hozzaadas_frissiti_a_legutobbiakat() {
    let kepek = [kep(0, "/m", "a.png", Some("régi"), true)];
    let mut gy = Gyorscimkek::uj();
    gy.beallit_szlot(2, "Kirándulás");

    let gepelt = gy.beirt_hozzaadasa(&kepek, "  Alpha , Beta  ", &[]);
    assert_eq!(gepelt.osszesitett_terv.cimkek, vec!["Alpha", "Beta"]);
    assert_eq!(gy.legutobbiak(), &["Beta", "Alpha"]);

    let _ = gy.kattintas_terve(2, &kepek);
    assert_eq!(gy.legutobbiak(), &["Kirándulás", "Beta"]);

    // Kikapcsolt fenntartásnál a begépelt és a gyorscímkés hozzáadás sem módosítja az előzményt.
    gy.beallit_legutobbiak_fenntartva(false);
    let _ = gy.beirt_hozzaadasa(&kepek, "Gamma", &[]);
    let _ = gy.kattintas_terve(2, &kepek);
    assert_eq!(gy.legutobbiak(), &["Kirándulás", "Beta"]);

    // Írásvédett és üres kijelölésnél visszakapcsolt fenntartással sem frissít.
    gy.beallit_legutobbiak_fenntartva(true);
    let vedett = [kep(0, "/v", "a.png", None, false)];
    let _ = gy.beirt_hozzaadasa(&vedett, "Delta", &[]);
    let _ = gy.beirt_hozzaadasa(&[], "Delta", &[]);
    assert_eq!(gy.legutobbiak(), &["Kirándulás", "Beta"]);
}

#[test]
fn tomeges_megerosites_tokenenkent_fut_30_folott() {
    let harmincegy: Vec<KepCimkeAdat> = (0..31)
        .map(|i| kep(i, "/m", &format!("{i}.png"), None, true))
        .collect();
    let lepesek = beviteli_token_lepesek(&harmincegy, "  tag1 , , tag2 ");
    assert_eq!(lepesek.len(), 2);
    assert_eq!(lepesek[0].cimke, "tag1");
    assert!(lepesek[0].tomeges_megerosites_kell);
    assert!(lepesek[0]
        .megerosito_uzenet_angol
        .as_deref()
        .is_some_and(|u| u.contains("all 31 items?")));
    assert_eq!(lepesek[1].cimke, "tag2");
    assert!(lepesek[1].tomeges_megerosites_kell);

    // Az első tokenre Mégse, a másodikra Igen: csak a `tag2` kerül a képekre és a Legutóbbiakba.
    let mut gy = Gyorscimkek::uj();
    gy.beallit_szlot(2, "Gyors");
    let res = gy.beirt_hozzaadasa(&harmincegy, "tag1, tag2", &[false, true]);
    assert_eq!(res.osszesitett_terv.cimkek, vec!["tag2"]);
    assert_eq!(res.osszesitett_terv.valtozasok.len(), 31);
    assert_eq!(res.osszesitett_terv.valtozasok[0].utana, vec!["tag2"]);
    assert_eq!(gy.legutobbiak(), &["tag2"]);

    // A gyorscímke megerősítése csak Igen válaszra írja a Legutóbbiakat.
    let megtagadva = gy.kattintas_megerositese(2, &harmincegy, false);
    assert_eq!(megtagadva, GyorscimkeKattintasTerv::Tiltva);
    assert_eq!(gy.legutobbiak(), &["tag2"]);

    let elfogadva = gy.kattintas_megerositese(2, &harmincegy, true);
    assert!(matches!(
        elfogadva,
        GyorscimkeKattintasTerv::Hozzaadas {
            tomeges_megerosites_kell: false,
            ..
        }
    ));
    assert_eq!(gy.legutobbiak(), &["Gyors", "tag2"]);
}

#[test]
fn autofill_tokenbontas_a_spec_szerint_nem_vagja_a_szokozt() {
    let gy = Gyorscimkek::uj();
    let konyvtar = [
        kep(0, "/af", "a.png", Some("  Alpha , Beta  , ,   "), true),
        kep(1, "/af", "b.png", Some("Alpha,Gamma,,"), true),
    ];
    assert_eq!(
        gy.autofill_jeloltek(&konyvtar),
        vec!["  Alpha ", " Beta  ", " ", "   ", "Alpha", "Gamma"]
    );
}

#[test]
fn jpeg_iptc_elso_siker_eseten_nincs_ini_modositas_png_ir_init() {
    let kepek = [
        kep(0, "/m", "foto.jpg", Some("régi"), true),
        kep(1, "/m", "masik.JPEG", Some("régi"), true),
        kep(2, "/m", "abra.png", Some("régi"), true),
    ];
    let add_terv = hozzaadas_terve(&kepek, "Új");
    assert_eq!(add_terv.valtozasok.len(), 3);
    assert_eq!(
        add_terv.valtozasok[0].tarolas,
        CimkeTarolasiTerv::JpegIptcElso {
            iptc_cimkek: vec!["régi".to_owned(), "Új".to_owned()],
            ini_tartalek: Some("régi,Új".to_owned()),
        }
    );
    assert_eq!(add_terv.valtozasok[0].ini_modositas(true), None);
    assert_eq!(
        add_terv.valtozasok[0].ini_modositas(false),
        Some(Some("régi,Új"))
    );
    assert_eq!(add_terv.valtozasok[1].ini_modositas(true), None);
    assert_eq!(
        add_terv.valtozasok[2].tarolas,
        CimkeTarolasiTerv::Ini {
            ini_ertek: Some("régi,Új".to_owned()),
        }
    );
    assert_eq!(
        add_terv.valtozasok[2].ini_modositas(true),
        Some(Some("régi,Új"))
    );

    let rem_terv = eltavolitas_terve(&kepek, "régi");
    assert_eq!(rem_terv.valtozasok[0].ini_modositas(true), None);
    assert_eq!(rem_terv.valtozasok[0].ini_modositas(false), Some(None));
    assert_eq!(rem_terv.valtozasok[2].ini_modositas(true), Some(None));
}

#[test]
fn a_modell_egy_muvelete_sem_ir_a_lemezre() -> Result<(), String> {
    let egyedi = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let proba_gyoker = std::env::temp_dir().join(format!("pr311_lemezmentes_{egyedi}"));
    fs::create_dir_all(&proba_gyoker).map_err(|e| e.to_string())?;
    let mappa = proba_gyoker.join("album");
    fs::create_dir_all(&mappa).map_err(|e| e.to_string())?;
    let ini = mappa.join(".picasa.ini");
    let kep_fajl = mappa.join("a.jpg");
    let eredeti_ini = b"[a.jpg]\nkeywords=Alpha, Beta\n";
    let eredeti_kep = b"NEM_MODOSUL";
    fs::write(&ini, eredeti_ini).map_err(|e| e.to_string())?;
    fs::write(&kep_fajl, eredeti_kep).map_err(|e| e.to_string())?;

    let elotti = pillanatkep(&proba_gyoker)?;
    let mappa_szoveg = mappa.to_string_lossy().into_owned();
    let kepek = [
        kep(0, &mappa_szoveg, "a.jpg", Some("Alpha, Beta"), true),
        kep(1, &mappa_szoveg, "b.jpg", None, true),
    ];

    let _ = panel_allapota(&kepek, "  új , Alpha ", true);
    let _ = beviteli_muvelet(&kepek, "  új , Alpha ");
    let _ = beviteli_muvelet(&kepek, "   ");
    let _ = beirt_hozzaadas_terve(&kepek, "új, másik");
    let _ = eltavolitas_terve(&kepek, "alpha");
    let mut gy = Gyorscimkek::uj();
    gy.beallit_szlot(2, "Kirándulás");
    let mut betoltott = Vec::new();
    let _ = gy.autofill_alkalmaz(&kepek, &mut betoltott);
    let _ = gy.kattintas_terve(2, &kepek);
    let _ = gy.kattintas_terve(0, &kepek);
    let _ = gy.beirt_hozzaadasa(&kepek, "harmadik, negyedik", &[]);

    let utani = pillanatkep(&proba_gyoker)?;
    let _ = fs::remove_dir_all(&proba_gyoker);
    assert_eq!(elotti, utani);
    Ok(())
}

fn pillanatkep(gyoker: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, String> {
    let mut adatok = BTreeMap::new();
    let mut sor = vec![gyoker.to_path_buf()];
    while let Some(mappa) = sor.pop() {
        for bejegyzes in fs::read_dir(&mappa).map_err(|e| e.to_string())? {
            let bejegyzes = bejegyzes.map_err(|e| e.to_string())?;
            let ut = bejegyzes.path();
            if ut.is_dir() {
                sor.push(ut);
            } else {
                let tartalom = fs::read(&ut).map_err(|e| e.to_string())?;
                adatok.insert(ut, tartalom);
            }
        }
    }
    Ok(adatok)
}
