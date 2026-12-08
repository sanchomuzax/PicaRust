//! Az importálás modelljének olvasható szabálytesztjei (#309).
//!
//! A futtatott PicasaPy értékeit az `importalas_meres_tesztek.rs` táblái adják; itt a szabályok
//! nevesítve, a spec feliratai és darabjai, valamint a lemezmentesség igazolása áll.

use super::*;

const SPEC: &str = include_str!("../../../docs/specs/picasa-importalas.md");

const A: &str = "/media/KARTYA/DCIM/a.jpg";
const B: &str = "/media/KARTYA/DCIM/b.jpg";
const C: &str = "/media/KARTYA/DCIM/c.jpg";

/// Három jelölt, a középső másodpéldány.
fn jeloltek() -> [Jelolt; 3] {
    [
        Jelolt::uj(A, false),
        Jelolt::uj(B, true),
        Jelolt::uj(C, false),
    ]
}

fn kartya() -> Forras {
    Forras::Meghajto(Meghajto::uj("/media/KARTYA", "KARTYA", true))
}

/// Beolvasott kártya célmappával, két idegen fájllal, kézi mappanév nélkül.
fn beolvasott() -> ImportPanel {
    ImportPanel::uj(true)
        .with_forras(kartya())
        .with_beolvasas(&jeloltek(), 2)
        .with_cel("/srv/kepek")
}

fn kijelolve(panel: &ImportPanel, sorszamok: &[usize]) -> ImportPanel {
    sorszamok.iter().fold(panel.clone(), |panel, sorszam| {
        panel.with_elonezet(panel.elonezet().with_kijeloles_valtas(*sorszam))
    })
}

fn tetelek(keres: Keres) -> Result<Vec<String>, String> {
    match keres {
        Keres::Indul(parancs) => Ok(parancs
            .tetelek()
            .iter()
            .map(|kep| kep.utvonal().to_string())
            .collect()),
        egyeb => Err(format!("nem indult el: {egyeb:?}")),
    }
}

fn kerdes(keres: Keres) -> Result<(Megerosites, ImportParancs), String> {
    match keres {
        Keres::Kerdez { kerdes, parancs } => Ok((kerdes, parancs)),
        egyeb => Err(format!("nincs kérdés: {egyeb:?}")),
    }
}

fn kizartak(elonezet: &Elonezet) -> Vec<bool> {
    elonezet.kepek().iter().map(Kep::kizart).collect()
}

#[test]
fn a_tipp_sor_kezi_modban_a_gombok_allapotat_koveti() {
    let nev_nelkul = beolvasott();
    assert_eq!(nev_nelkul.tipp(), Tipp::MappanevKell);
    assert_eq!(
        nev_nelkul.with_mappanev("Nyaralás").tipp(),
        Tipp::Importalhat
    );
    // a jó név sem elég, ha nincs hova importálni
    assert_eq!(
        nev_nelkul.with_mappanev("Nyaralás").with_cel("").tipp(),
        Tipp::MappanevKell
    );
}

#[test]
fn a_tipp_sor_datumos_modban_a_mappaelnevezest_irja_le() {
    let panel = beolvasott();
    assert_eq!(
        panel.with_elnevezes(Elnevezes::Datum).tipp(),
        Tipp::Datumonkent
    );
    assert_eq!(panel.with_elnevezes(Elnevezes::Ma).tipp(), Tipp::MaiDatum);
}

#[test]
fn a_negy_tipp_a_spec_sorrendjeben_es_szovegevel_all() {
    assert_eq!(Tipp::MIND.len(), 4);
    for (sorszam, tipp) in (1..).zip(Tipp::MIND) {
        let sor = format!("| {sorszam} | {} |", tipp.angol());
        assert!(SPEC.contains(&sor), "{sor}");
    }
}

#[test]
fn az_import_selected_csak_nem_kizart_kijelolesre_engedett() {
    let panel = beolvasott().with_mappanev("x");
    assert!(panel.gombok().import_all);
    assert!(!panel.gombok().import_selected);
    assert_eq!(panel.keres(ImportMod::Kijelolt), Keres::Tiltott);

    // a második kép másodpéldány, tehát kizárt: kijelölve sem importálható
    let kizart = kijelolve(&panel, &[1]);
    assert_eq!(kizart.elonezet().kijelolt_darab(), 1);
    assert_eq!(kizart.gombok().kijelolt_darab, 0);
    assert!(!kizart.gombok().import_selected);

    let jo = kijelolve(&panel, &[0]);
    assert_eq!(jo.gombok().kijelolt_darab, 1);
    assert!(jo.gombok().import_selected);
}

#[test]
fn a_gombok_celmappa_nev_es_futo_importalas_nelkul_tiltottak() {
    let jo = kijelolve(&beolvasott().with_mappanev("x"), &[0]);
    for rossz in [
        jo.with_cel(""),
        jo.with_mappanev("a/b"),
        jo.with_folyamatban(true),
    ] {
        let gombok = rossz.gombok();
        assert!(!gombok.import_all && !gombok.import_selected);
        assert!(gombok.megse);
        assert_eq!(rossz.keres(ImportMod::Mind), Keres::Tiltott);
    }
    // dátumos módban a kézi név nem számít
    assert!(
        jo.with_mappanev("a/b")
            .with_elnevezes(Elnevezes::Datum)
            .gombok()
            .import_all
    );
}

#[test]
fn az_importalas_a_kizartakat_es_modban_a_nem_kijelolteket_hagyja_ki() -> Result<(), String> {
    let panel = beolvasott().with_mappanev(" Nyár ");
    assert_eq!(tetelek(panel.keres(ImportMod::Mind))?, [A, C]);
    let kijelolt = kijelolve(&panel, &[2, 1]);
    assert_eq!(tetelek(kijelolt.keres(ImportMod::Kijelolt))?, [C]);
    match panel.keres(ImportMod::Mind) {
        Keres::Indul(parancs) => {
            assert_eq!(parancs.modja(), ImportMod::Mind);
            assert_eq!(parancs.cel(), "/srv/kepek");
            assert_eq!(parancs.elnevezes(), Elnevezes::Kezi);
            // a név nyersen megy tovább, a vágás a végrehajtóé
            assert_eq!(parancs.mappanev(), " Nyár ");
            assert_eq!(parancs.masolas_utan(), MasolasUtan::Marad);
            Ok(())
        }
        egyeb => Err(format!("nem indult el: {egyeb:?}")),
    }
}

#[test]
fn az_enter_egynel_tobb_kijelolt_kepnel_a_kijelolteket_importalja() {
    let panel = beolvasott();
    assert_eq!(panel.enter_gomb(), ImportMod::Mind);
    assert_eq!(kijelolve(&panel, &[0]).enter_gomb(), ImportMod::Mind);
    // a kizárt kijelölés is számít
    assert_eq!(kijelolve(&panel, &[0, 1]).enter_gomb(), ImportMod::Kijelolt);
}

#[test]
fn torlest_csak_csatolt_dcim_meghajto_kinal() {
    let ut = || "/media/KARTYA".to_string();
    for (forras, torolheto) in [
        (kartya(), true),
        (
            Forras::Meghajto(Meghajto::uj("/media/PEN", "PEN", false)),
            false,
        ),
        (Forras::Wia("Kamera".to_string()), false),
        (Forras::Elozmeny(ut()), false),
        (Forras::Mappa(ut()), false),
        (Forras::Fajlok(vec![ut()]), false),
        (Forras::Nincs, false),
    ] {
        let panel = beolvasott()
            .with_forras(forras)
            .with_beolvasas(&jeloltek(), 0)
            .with_masolas_utan(MasolasUtan::MindTorlese);
        assert_eq!(panel.torolheto_forras(), torolheto, "{:?}", panel.forras());
        let vart = if torolheto {
            MasolasUtan::MindTorlese
        } else {
            MasolasUtan::Marad
        };
        assert_eq!(panel.ervenyes_masolas_utan(), vart);
    }
}

#[test]
fn a_torlessel_jaro_importalas_egyetlen_elnyomhatatlan_kerdest_tesz_fel() -> Result<(), String> {
    let panel = beolvasott().with_mappanev("x");
    let masolt = panel.with_masolas_utan(MasolasUtan::MasoltTorlese);
    let (megerosites, parancs) = kerdes(masolt.keres(ImportMod::Mind))?;
    assert_eq!(megerosites.cim.angol, "Confirm Remove");
    assert_eq!(megerosites.uzenet.angol, MASOLT_TORLES_KERDES.angol);
    assert_eq!(megerosites.uzenet.magyar, MASOLT_TORLES_KERDES.magyar);
    assert_eq!(megerosites.igen, MASOLT_TORLES_IGEN);
    assert_eq!(megerosites.megse.angol, "Cancel");
    assert!(!megerosites.elnyomhato);
    assert_eq!(parancs.masolas_utan(), MasolasUtan::MasoltTorlese);

    let mind = panel.with_masolas_utan(MasolasUtan::MindTorlese);
    let (megerosites, parancs) = kerdes(mind.keres(ImportMod::Mind))?;
    assert_eq!(megerosites.uzenet, mind.figyelmeztetes());
    assert_eq!(megerosites.igen, MIND_TORLES_IGEN);
    assert!(!megerosites.elnyomhato);
    assert_eq!(parancs.masolas_utan(), MasolasUtan::MindTorlese);
    Ok(())
}

#[test]
fn a_figyelmeztetes_a_panel_tenyeibol_all_ossze() {
    let szoveg = beolvasott().figyelmeztetes().angol;
    for darab in [
        "After importing, 5 file(s) will be deleted.\n",
        "1 file will not be imported because it is already a duplicate in PicasaPy.\n",
        "\nPicasaPy does not recognize 2 of the files to be deleted.\n",
        "THIS CANNOT BE UNDONE.\n",
    ] {
        assert!(szoveg.contains(darab), "{darab}");
    }
    // amíg a beolvasás tart, a darabszám ismeretlen
    let pasztazas = beolvasott().with_forras(kartya()).figyelmeztetes();
    assert!(pasztazas
        .angol
        .contains("An unknown number of files will be deleted after importing.\n"));
    assert!(!pasztazas.angol.contains("duplicate"));
    assert!(!pasztazas.angol.contains("recognize"));
}

#[test]
fn az_elonezet_lapozasa_a_szeleken_megall() {
    let elso = Elonezet::uj(&jeloltek(), true);
    assert!(!elso.elozo_engedett() && elso.kovetkezo_engedett());
    let utolso = elso.with_lepes(2);
    assert_eq!(utolso.aktualis_sorszam(), 2);
    assert_eq!(utolso.aktualis().map(Kep::utvonal), Some(C));
    assert!(utolso.elozo_engedett() && !utolso.kovetkezo_engedett());
    assert_eq!(utolso.with_lepes(1), utolso);
    assert_eq!(elso.with_lepes(-1), elso);
    assert_eq!(elso.with_lepes(i64::MAX), elso);
    assert_eq!(utolso.with_lepes(i64::MIN), utolso);

    let ures = Elonezet::uj(&[], true);
    assert!(!ures.elozo_engedett() && !ures.kovetkezo_engedett());
    assert_eq!(ures.aktualis(), None);
    assert_eq!(ures.kizaro_felirat(), None);
    assert_eq!(ures.with_lepes(0), ures);
}

#[test]
fn a_masodpeldanyok_kizarasa_kapcsolhato() {
    let kizaro = Elonezet::uj(&jeloltek(), true);
    assert_eq!(kizartak(&kizaro), [false, true, false]);
    let nelkul = kizaro.with_auto_kizaras(false);
    assert!(!nelkul.auto_kizaras());
    assert_eq!(kizartak(&nelkul), [false, false, false]);
    // a kézi kizárás a nem másodpéldányon a kapcsoló váltásakor megmarad
    let kezi = nelkul.with_kizaras(A).with_auto_kizaras(true);
    assert_eq!(kizartak(&kezi), [true, true, false]);
    assert_eq!(
        kezi.masodpeldany_szoveg().as_deref(),
        Some("1 of those are duplicates already in PicasaPy")
    );
    // az azonos állásba kapcsolás a kézzel bevont másodpéldányt sem zárja ki újra
    let bevont = kizaro.with_bevonas(B);
    assert_eq!(bevont.with_auto_kizaras(true), bevont);
}

#[test]
fn a_csillag_a_forgatas_es_a_kizaras_uj_peldanyt_ad() {
    let alap = Elonezet::uj(&jeloltek(), false);
    let uj = alap.with_csillag(A).with_forgatas(A, -1).with_kizaras(A);
    assert_eq!(alap, Elonezet::uj(&jeloltek(), false));
    let elso = uj.kepek().first();
    assert!(elso.is_some_and(|kep| kep.csillag() && kep.kizart() && kep.forgatas() == 3));
    assert_eq!(uj.kizaro_felirat(), Some("Include"));
    assert_eq!(uj.with_bevonas(A).kizaro_felirat(), Some("Exclude"));
    assert_eq!(uj.with_csillag(A).with_forgatas(A, 1).with_bevonas(A), alap);
    // nem jelölt útvonal semmit sem változtat
    assert_eq!(uj.with_csillag("/nincs").with_forgatas("/nincs", 1), uj);
    assert_eq!(uj.with_kizaras("/nincs").with_bevonas("/nincs"), uj);

    let negyed = |elonezet: Elonezet| elonezet.kepek().first().map(Kep::forgatas);
    assert_eq!(negyed(alap.with_forgatas(A, i64::MIN)), Some(0));
    assert_eq!(
        negyed(alap.with_forgatas(A, 1).with_forgatas(A, i64::MAX)),
        Some(0)
    );
}

#[test]
fn a_mind_kizarasa_es_bevonasa_minden_kepre_hat() {
    let alap = Elonezet::uj(&jeloltek(), true);
    assert_eq!(kizartak(&alap.with_mind_kizarva()), [true, true, true]);
    assert_eq!(kizartak(&alap.with_mind_bevonva()), [false, false, false]);
}

#[test]
fn az_uj_forras_uj_elonezetet_ad_a_masodpeldany_kapcsolo_megmarad() {
    let regi = kijelolve(&beolvasott(), &[2]);
    let regi = regi.with_elonezet(regi.elonezet().with_auto_kizaras(false).with_csillag(A));
    let pasztazas = regi.with_forras(Forras::Mappa("/x".to_string()));
    assert!(pasztazas.elonezet().kepek().is_empty());
    assert!(!pasztazas.elonezet().auto_kizaras());
    assert_eq!(pasztazas.talalat_szoveg(), None);
    // beolvasás közben nem hangzik el, hogy nincs kép
    assert_eq!(pasztazas.ures_allapot_szoveg(), None);

    let kesz = pasztazas.with_beolvasas(&jeloltek(), 0);
    assert_eq!(kizartak(kesz.elonezet()), [false, false, false]);
    assert_eq!(kesz.elonezet().aktualis_sorszam(), 0);
    assert_eq!(kesz.elonezet().kijelolt_darab(), 0);
    assert!(kesz.elonezet().kepek().iter().all(|kep| !kep.csillag()));
    assert_eq!(
        kesz.talalat_szoveg().as_deref(),
        Some("3 pictures/videos found")
    );
}

#[test]
fn az_ures_forras_es_a_hiba_megkulonboztetheto() {
    let ures = beolvasott().with_forras(kartya()).with_beolvasas(&[], 0);
    assert_eq!(ures.ures_allapot_szoveg(), Some("No photos available"));
    assert_eq!(ures.hiba(), None);
    let hibas = beolvasott()
        .with_forras(kartya())
        .with_beolvasasi_hiba("nem olvasható");
    assert_eq!(hibas.hiba(), Some("nem olvasható"));
    assert_eq!(hibas.ures_allapot_szoveg(), None);
    assert!(hibas.elonezet().kepek().is_empty());
    // az új forrás a régi hibát törli
    assert_eq!(hibas.with_forras(kartya()).hiba(), None);
    // forrás nélkül nincs üres állapot sem
    assert_eq!(ImportPanel::uj(true).ures_allapot_szoveg(), None);
}

#[test]
fn a_forraslista_a_nincs_forrast_a_meghajtokat_az_eszkozoket_es_az_elozmenyt_kinalja() {
    let meghajto = Meghajto::uj("/media/A", "A", true);
    let lista = ForrasLista::uj(std::slice::from_ref(&meghajto), &["Kamera"], &["/srv/regi"]);
    assert_eq!(
        lista.valaszthato(),
        [
            Forras::Nincs,
            Forras::Meghajto(meghajto),
            Forras::Wia("Kamera".to_string()),
            Forras::Elozmeny("/srv/regi".to_string()),
        ]
    );
    assert_eq!(ForrasLista::default().valaszthato(), [Forras::Nincs]);
}

#[test]
fn a_forrasfajtak_feliratai_a_spec_szerint_allnak() {
    let spec = SPEC
        .replace("\r\n", "\n")
        .replace('\n', " ")
        .replace(['*', '`'], "");
    for (erteke, forras) in [
        ("Removeable → Cserélhető meghajtó (%s)", kartya()),
        (
            "folderondisk → Mappa a lemezen",
            Forras::Mappa("/x".to_string()),
        ),
        ("WiaDev → Wia-", Forras::Wia("%s".to_string())),
        ("devnone → Egyik sem", Forras::Nincs),
    ] {
        assert!(spec.contains(erteke), "{erteke}");
        let minta = erteke.split_once(" → ").map(|(_, minta)| minta);
        let vart = minta.map(|minta| match forras {
            Forras::Meghajto(_) => minta.replace("%s", "KARTYA"),
            Forras::Wia(_) => format!("{minta}%s"),
            _ => minta.to_string(),
        });
        assert_eq!(forras.felirat_magyar(), vart);
    }
    assert_eq!(
        Forras::Wia("Kamera".to_string()).felirat_angol().as_deref(),
        Some("Wia-Kamera")
    );
    assert_eq!(Forras::Nincs.felirat_angol(), None);
}

#[test]
fn a_forras_utvonala_fajloknal_az_elsot_es_a_tobbi_szamat_mutatja() {
    let fajlok = |nevek: &[&str]| Forras::Fajlok(nevek.iter().map(ToString::to_string).collect());
    assert_eq!(
        fajlok(&["/a/1.jpg", "/a/2.jpg", "/a/3.jpg"])
            .utvonal_szoveg()
            .as_deref(),
        Some("/a/1.jpg (+2)")
    );
    assert_eq!(
        fajlok(&["/a/1.jpg"]).utvonal_szoveg().as_deref(),
        Some("/a/1.jpg")
    );
    for ures in [
        fajlok(&[]),
        Forras::Mappa(String::new()),
        Forras::Nincs,
        Forras::Wia("Kamera".to_string()),
    ] {
        assert_eq!(ures.utvonal_szoveg(), None, "{ures:?}");
    }
}

#[test]
fn a_kezi_mappanev_a_hordozhato_neveket_fogadja_el() {
    for jo in [
        "Nyaralás",
        " a ",
        "2026-12-04",
        "con x",
        "x.con",
        "\u{200b}",
    ] {
        assert!(ervenyes_mappanev(jo), "{jo:?}");
    }
    for rossz in [
        "", "   ", "\u{feff}", ".", "..", "a.", "CON", "con.txt", "Lpt1", "a/b", "a\\b", "C:",
        "a\tb",
    ] {
        assert!(!ervenyes_mappanev(rossz), "{rossz:?}");
    }
}

/// A spec táblacellája jelölés nélkül, a program nevével.
fn sima(cella: &str) -> String {
    let cella = cella.split_once(" *(").map_or(cella, |(eleje, _)| eleje);
    cella
        .trim_matches([' ', '|'])
        .replace("**", "")
        .replace('⏎', "\n")
        .replace("Picasában", "PicasaPy-ban")
        .replace("A Picasa ", "A PicasaPy ")
}

/// Az erőforrás-kulcs sorának magyar szövege.
fn spec_szovege(kulcs: &str) -> Option<String> {
    let kezdet = format!("| `{kulcs}`");
    let maradek = SPEC.lines().find_map(|sor| sor.strip_prefix(&kezdet))?;
    maradek.split_once('|').map(|(_, cella)| sima(cella))
}

#[test]
fn a_kartyatorles_darabjai_a_spec_szovegei() {
    let a_specben = SPEC
        .lines()
        .filter(|sor| sor.starts_with("| `WipeCard"))
        .count();
    assert_eq!(KARTYA_DARABOK.len(), a_specben);
    for (kulcs, magyar) in KARTYA_DARABOK {
        assert_eq!(spec_szovege(kulcs).as_deref(), Some(magyar), "{kulcs}");
    }
}

#[test]
fn a_megerosites_szovegei_a_spec_szerint_allnak() {
    for (kulcs, magyar) in [
        ("confirmRemove::title", MEGEROSITES_CIM.magyar),
        ("confirmRemoveCopied::message", MASOLT_TORLES_KERDES.magyar),
        ("confirmRemoveCopied::yesButton", MASOLT_TORLES_IGEN.magyar),
        ("confirmRemoveAll::yesButton", MIND_TORLES_IGEN.magyar),
    ] {
        assert_eq!(spec_szovege(kulcs).as_deref(), Some(magyar), "{kulcs}");
    }
}

#[test]
fn a_folyamat_szovegei_a_spec_szerint_allnak() {
    for (kulcs, folyamat) in [
        ("loading1", Folyamat::Betoltes { db: 7 }),
        (
            "copying",
            Folyamat::Masolas {
                kesz: 3,
                osszes: 100,
            },
        ),
        ("finishing", Folyamat::Befejezes),
        ("cleanup", Folyamat::Karbantartas),
        ("AcquiredFiles", Folyamat::Beolvasva { db: 7 }),
        ("donenotifer", Folyamat::Elkeszult),
        ("errornotifer", Folyamat::HibaTortent),
    ] {
        let vart = spec_szovege(kulcs).map(|minta| {
            minta
                .replace("%2$d", "100")
                .replace("%1$d", "3")
                .replace("%d", "7")
        });
        assert_eq!(vart, Some(folyamat.magyar()), "{kulcs}");
    }
}

#[test]
fn a_hibak_szovegei_a_spec_szerint_allnak() {
    // a hibakulcsok `e` után nagybetűvel folytatódnak (az `errornotifer` nem hibaszöveg)
    let a_specben = SPEC
        .lines()
        .filter_map(|sor| sor.strip_prefix("| `e"))
        .filter(|maradek| maradek.starts_with(char::is_uppercase))
        .count();
    assert_eq!(ImportHiba::MIND.len(), a_specben);
    for hiba in ImportHiba::MIND {
        assert_eq!(
            spec_szovege(hiba.eroforras()).as_deref(),
            Some(hiba.magyar()),
            "{}",
            hiba.eroforras()
        );
    }
}

#[test]
fn a_panel_feliratai_a_spec_tablaja_szerint_allnak() {
    for (elem, angol) in PANEL_FELIRATOK {
        let megvan = SPEC
            .lines()
            .filter(|sor| sor.starts_with('|') && sor.contains(&format!("`{elem}`")))
            .any(|sor| {
                sor.replace(
                    "clockwise / counter-clockwise",
                    "clockwise / Rotate the Photo counter-clockwise",
                )
                .replace(
                    "View the previous / next Photo",
                    "View the previous Photo / View the next Photo",
                )
                .replace("into Picasa*", "into PicasaPy*")
                .replace('*', "")
                .contains(angol)
            });
        assert!(megvan, "{elem}: {angol}");
    }
    assert_eq!(PANEL_FELIRATOK.len(), 18);
}

/// A modell forrásfájljai; új almodul ide is felkerül (a teszt ellenőrzi).
const MODELL_FORRASOK: [(&str, &str); 4] = [
    ("importalas.rs", include_str!("importalas.rs")),
    (
        "importalas_elonezet.rs",
        include_str!("importalas_elonezet.rs"),
    ),
    ("importalas_forras.rs", include_str!("importalas_forras.rs")),
    (
        "importalas_szovegek.rs",
        include_str!("importalas_szovegek.rs"),
    ),
];

#[test]
fn a_modell_nem_ir_lemezre_mert_nem_er_el_fajlkezelest() {
    for (nev, forras) in MODELL_FORRASOK {
        // a modellnek a szabványkönyvtárból sem kell semmi, más csomag és a program többi
        // modulja pedig mellékúton sem kerülhet be
        for tiltott in [
            "std::",
            "pr_",
            "slint",
            "thread_priority",
            "crate::",
            "extern crate",
            "include!",
        ] {
            assert!(!forras.contains(tiltott), "{nev}: {tiltott}");
        }
    }
}

#[test]
fn a_lemezmentesseg_vizsgalata_minden_almodult_lefed() {
    let almodulok: Vec<&str> = MODELL_FORRASOK
        .iter()
        .flat_map(|(_, forras)| forras.split("#[path = \"").skip(1))
        .filter_map(|resz| resz.split('"').next())
        .filter(|nev| !nev.ends_with("tesztek.rs"))
        .collect();
    assert_eq!(almodulok.len(), MODELL_FORRASOK.len() - 1);
    for almodul in almodulok {
        assert!(
            MODELL_FORRASOK.iter().any(|(nev, _)| *nev == almodul),
            "{almodul} kimaradt a lemezmentesség vizsgálatából"
        );
    }
}
