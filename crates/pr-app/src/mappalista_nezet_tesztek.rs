//! A mappalista nézetmenüjének PicasaPy-mérésekhez és spechez kötött tesztjei (#324).

use std::collections::BTreeMap;

use pr_index::mappa_rendezes::MappaRendezesiSor;

use super::{
    GyokerToken, MappalistaKimenet, MappalistaNezetAllapot, MenuTetel, NezetMod, RendezesMod,
    RendszerMappak, TaroltBeallitas, TaroltErtek, ALAP_RENDEZES, KULCS_BELYEGKEPEK,
    KULCS_EGYSZERUSITETT, KULCS_FA_NEZET, KULCS_FORDITOTT, KULCS_GYOKER, KULCS_RENDEZES,
    RENDEZES_MODOK,
};
use crate::helyimenu::keres as helyimenu_keres;
use crate::mappafa::MappaBemenet;
use crate::menusor::keres as menusor_keres;

include!("../tests/data/mappalista_nezet_picasapy_meres.rs");

fn teszt_rendszermappak(munka: &str) -> RendszerMappak {
    RendszerMappak {
        desktop: Some(format!("{munka}/AsztalTeszt")),
        mydocs: Some(format!("{munka}/DokumentumokTeszt")),
        mypics: Some(format!("{munka}/KepekTeszt")),
    }
}

fn menu_tetel_enum(azonosito: &str) -> Result<MenuTetel, String> {
    MenuTetel::from_menu_azonosito(azonosito)
        .ok_or_else(|| format!("ismeretlen menütétel-azonosító: {azonosito}"))
}

#[test]
fn alapallapot_es_kulcsok_egyeznek_a_picasapyvel() {
    assert_eq!(KULCS_FA_NEZET, "view/folderTreeView");
    assert_eq!(KULCS_EGYSZERUSITETT, "view/folderSimplified");
    assert_eq!(KULCS_BELYEGKEPEK, "view/folderAlbumThumbs");
    assert_eq!(KULCS_GYOKER, "view/folderViewRoot");
    assert_eq!(KULCS_RENDEZES, "view/paneSort");
    assert_eq!(KULCS_FORDITOTT, "view/paneSortReverse");
    assert_eq!(ALAP_RENDEZES, "date");
    assert_eq!(RENDEZES_MODOK, &["date", "changed", "size", "name"]);

    let allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas::default());
    assert_eq!(allapot.nezet_mod(), NezetMod::Lapos);
    assert!(!allapot.fa_nezet());
    assert!(!allapot.egyszerusitett());
    assert!(!allapot.belyegkepek());
    assert_eq!(allapot.gyoker_token(), GyokerToken::Flat);
    assert_eq!(allapot.aktiv_rendezes(), RendezesMod::Date);
    assert_eq!(allapot.rendezes_nyers(), "date");
    assert!(!allapot.forditott());
}

#[test]
fn a_tarolt_beallitasok_betoltese_es_ervenytelen_ertekek_egyeznek_a_meressel() {
    assert!(!PICASAPY_TAROLAS_BETOLTES.is_empty());
    for minta in PICASAPY_TAROLAS_BETOLTES {
        let opt = |s: &'static str| (!s.is_empty()).then_some(s);
        let tarolt = TaroltBeallitas {
            fa_nezet: opt(minta.fa_nyers),
            egyszerusitett: opt(minta.egyszeru_nyers),
            belyegkepek: opt(minta.belyeg_nyers),
            gyoker: opt(minta.gyoker_nyers),
            rendezes: opt(minta.rendezes_nyers),
            forditott: opt(minta.forditott_nyers),
        };
        let allapot = MappalistaNezetAllapot::betolt(&tarolt);
        assert_eq!(allapot.fa_nezet(), minta.vart_fa, "{}: fa", minta.eset);
        assert_eq!(
            allapot.egyszerusitett(),
            minta.vart_egyszeru,
            "{}: egyszerusitett",
            minta.eset
        );
        assert_eq!(
            allapot.belyegkepek(),
            minta.vart_belyeg,
            "{}: belyegkepek",
            minta.eset
        );
        assert_eq!(
            allapot.gyoker_token().as_str(),
            minta.vart_gyoker,
            "{}: gyoker",
            minta.eset
        );
        assert_eq!(
            allapot.rendezes_nyers(),
            minta.vart_rendezes,
            "{}: rendezes",
            minta.eset
        );
        assert_eq!(
            allapot.forditott(),
            minta.vart_forditott,
            "{}: forditott",
            minta.eset
        );
    }
}

fn rogzit_valtozasokat(
    kulcstar: &mut BTreeMap<&'static str, String>,
    valtozasok: Vec<(&'static str, TaroltErtek)>,
) {
    for (k, v) in valtozasok {
        let szoveg = match v {
            TaroltErtek::Logikai(true) => "True".to_owned(),
            TaroltErtek::Logikai(false) => "False".to_owned(),
            TaroltErtek::Szoveg(s) => s,
        };
        kulcstar.insert(k, szoveg);
    }
}

#[test]
fn a_tarolasi_irasok_kulcsai_es_ertek_alakja_egyezik_a_meressel() {
    let mut allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas::default());
    let mut kulcstar: BTreeMap<&'static str, String> = BTreeMap::new();

    let sorok: Vec<(&str, &str, &str, &str, &str, &str, &str)> = PICASAPY_TAROLAS_IRAS.to_vec();
    let ellenoriz = |lepes: &str, tar: &BTreeMap<&'static str, String>| {
        let elvart = sorok
            .iter()
            .find(|s| s.0 == lepes)
            .unwrap_or_else(|| unreachable!("hiányzó lépés a táblában"));
        let kulcsok = [
            (KULCS_FA_NEZET, elvart.1),
            (KULCS_EGYSZERUSITETT, elvart.2),
            (KULCS_BELYEGKEPEK, elvart.3),
            (KULCS_GYOKER, elvart.4),
            (KULCS_RENDEZES, elvart.5),
            (KULCS_FORDITOTT, elvart.6),
        ];
        for (kulcs, vart) in kulcsok {
            let kapott = tar.get(kulcs).map(String::as_str).unwrap_or("<nincs>");
            assert_eq!(kapott, vart, "{lepes}: {kulcs}");
        }
    };

    ellenoriz("kezdet", &kulcstar);
    rogzit_valtozasokat(&mut kulcstar, allapot.allit_fa_nezet(true));
    ellenoriz("fa_be", &kulcstar);
    rogzit_valtozasokat(&mut kulcstar, allapot.allit_egyszerusitett(true));
    ellenoriz("egyszerusitett_be", &kulcstar);
    rogzit_valtozasokat(&mut kulcstar, allapot.allit_belyegkepek(true));
    ellenoriz("belyegkepek_be", &kulcstar);
    rogzit_valtozasokat(&mut kulcstar, allapot.valaszt_rendezest("size").1);
    ellenoriz("rendezes_meret", &kulcstar);
    rogzit_valtozasokat(&mut kulcstar, allapot.kapcsol_forditottat());
    ellenoriz("forditott_be", &kulcstar);
    rogzit_valtozasokat(&mut kulcstar, allapot.valaszt_rendezest("hibas").1);
    let mappak = teszt_rendszermappak("/tmp/meres");
    let (_, gyoker_valtozas) = allapot.valaszt_gyokeret("hibas", &mappak);
    rogzit_valtozasokat(&mut kulcstar, gyoker_valtozas);
    ellenoriz("ervenytelen_valasztas_elvetve", &kulcstar);
}

#[test]
fn a_menu_pipak_engedelyezesek_es_atmenetek_egyeznek_a_futtatott_picasapyvel() -> Result<(), String>
{
    let mut mappak = teszt_rendszermappak("/munka/rendszer");
    let desktop_mappa = "/munka/rendszer/AsztalTeszt/nyar";
    let kepek_mappa = "/munka/rendszer/KepekTeszt/tel";
    let mut konyvtar_utak: Vec<&str> = vec![desktop_mappa];
    let mut allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas::default());

    let ellenoriz = |nev: &str,
                     allapot_ref: &MappalistaNezetAllapot,
                     m: &RendszerMappak,
                     utak: &[&str],
                     felfedett: Option<&str>|
     -> Result<(), String> {
        let minta = PICASAPY_JELENETEK
            .iter()
            .find(|j| j.nev == nev)
            .ok_or_else(|| format!("hiányzó jelenet: {nev}"))?;

        assert_eq!(allapot_ref.fa_nezet(), minta.fa, "{nev}: fa");
        assert_eq!(
            allapot_ref.egyszerusitett(),
            minta.egyszerusitett,
            "{nev}: egyszerusitett"
        );
        assert_eq!(
            allapot_ref.belyegkepek(),
            minta.belyegkepek,
            "{nev}: belyegkepek"
        );
        assert_eq!(
            allapot_ref.gyoker_token().as_str(),
            minta.gyoker,
            "{nev}: gyoker"
        );
        assert_eq!(allapot_ref.fejlec_felirat(m), minta.fejlec, "{nev}: fejlec");
        assert_eq!(
            allapot_ref.rendezes_nyers(),
            minta.rendezes,
            "{nev}: rendezes"
        );
        assert_eq!(allapot_ref.forditott(), minta.forditott, "{nev}: forditott");

        let (asztal, kepek) = allapot_ref.gyorsparancsok_elerhetosege(utak, m, false);
        assert_eq!(asztal, minta.asztal_elerheto, "{nev}: asztal_elerheto");
        assert_eq!(kepek, minta.kepek_elerheto, "{nev}: kepek_elerheto");

        // Lelet 3.1: a felfedett útvonal teljes elérési útját hasonlítjuk össze, nem csak a záró mappanevet.
        let elvart_felfedett =
            (!minta.felfedett_rel.is_empty()).then(|| format!("/munka/{}", minta.felfedett_rel));
        assert_eq!(
            felfedett,
            elvart_felfedett.as_deref(),
            "{nev}: felfedendo_ut"
        );

        for (idx, &azonosito) in MENU_TETELEK.iter().enumerate() {
            let tetel = menu_tetel_enum(azonosito)?;
            assert_eq!(
                allapot_ref.menu_pipa(tetel),
                minta.pipak[idx],
                "{nev}: pipa {azonosito}"
            );
            assert_eq!(
                allapot_ref.menu_engedelyezve(tetel, asztal, kepek),
                minta.engedelyezve[idx],
                "{nev}: engedelyezve {azonosito}"
            );
        }
        Ok(())
    };

    ellenoriz("kezdet", &allapot, &mappak, &konyvtar_utak, None)?;
    let r = allapot.valaszt_menutetelt(MenuTetel::TreeView, &mappak);
    ellenoriz(
        "fa_nezet",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SimplifiedTreeView, &mappak);
    ellenoriz(
        "egyszerusitett_faban",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::FlatFolderView, &mappak);
    ellenoriz(
        "laposra_valtva_egyszerusitett_megmarad",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::AlbumThumbnails, &mappak);
    ellenoriz(
        "belyegkepek_laposban",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::TreeView, &mappak);
    ellenoriz(
        "belyegkepek_faban_szurke",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::ShortcutDesktop, &mappak);
    ellenoriz(
        "shortcut_desktop",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::TreeView, &mappak);
    ellenoriz(
        "fa_kattintas_desktopon_megtartja",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::ShortcutMyComputer, &mappak);
    ellenoriz(
        "shortcut_my_computer_egyszerusitetten",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SimplifiedTreeView, &mappak);
    ellenoriz(
        "egyszerusitett_ki_all",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::ShortcutMyDocuments, &mappak);
    ellenoriz(
        "shortcut_mydocs",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::FlatFolderView, &mappak);
    ellenoriz(
        "lapos_elhagyja_rendszergyokeret",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    konyvtar_utak.push(kepek_mappa);
    let r = allapot.valaszt_menutetelt(MenuTetel::ShortcutMyPictures, &mappak);
    ellenoriz(
        "shortcut_mypics",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SimplifiedTreeView, &mappak);
    ellenoriz(
        "egyszerusitett_be_elhagyja_rendszergyokeret",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SortByRecent, &mappak);
    ellenoriz(
        "rendezes_recent",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SortReverse, &mappak);
    ellenoriz(
        "forditott_be",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SortBySize, &mappak);
    ellenoriz(
        "rendezes_size_forditott_marad",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SortByName, &mappak);
    ellenoriz(
        "rendezes_name_forditott_marad",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    let r = allapot.valaszt_menutetelt(MenuTetel::SortByName, &mappak);
    ellenoriz(
        "aktiv_rendezes_ujrakattintas",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    allapot.valaszt_menutetelt(MenuTetel::FlatFolderView, &mappak);
    let r = allapot.valaszt_menutetelt(MenuTetel::FlatFolderView, &mappak);
    ellenoriz(
        "aktiv_nezet_ujrakattintas",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;

    konyvtar_utak.retain(|&u| u != kepek_mappa);
    mappak.mypics = None;
    let r = allapot.valaszt_menutetelt(MenuTetel::ShortcutMyPictures, &mappak);
    ellenoriz(
        "mypics_hianyzik_mydocs_visszaeses",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;
    mappak.desktop = None;
    let r = allapot.valaszt_menutetelt(MenuTetel::ShortcutDesktop, &mappak);
    ellenoriz(
        "desktop_hianyzik_all_visszaeses",
        &allapot,
        &mappak,
        &konyvtar_utak,
        r.felfedendo_ut.as_deref(),
    )?;

    let hibas_allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas {
        rendezes: Some("hibas-rendezes"),
        ..TaroltBeallitas::default()
    });
    let hibas_minta = PICASAPY_JELENETEK
        .iter()
        .find(|j| j.nev == "hibas_tarolt_rendezes")
        .ok_or_else(|| "hiányzó hibas_tarolt_rendezes".to_owned())?;
    assert_eq!(hibas_allapot.rendezes_nyers(), hibas_minta.rendezes);
    for (idx, &azonosito) in MENU_TETELEK.iter().enumerate() {
        let tetel = menu_tetel_enum(azonosito)?;
        assert_eq!(
            hibas_allapot.menu_pipa(tetel),
            hibas_minta.pipak[idx],
            "hibas_tarolt_rendezes: pipa {azonosito}"
        );
    }
    Ok(())
}

#[test]
fn gyorsparancsok_elerhetosege_komponens_hataron_es_windows_kisbetusen_egyezik(
) -> Result<(), String> {
    let mappak = teszt_rendszermappak("/munka/rendszer");
    let allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas::default());
    assert!(!PICASAPY_GYORSPARANCS_ELERHETOSEG.is_empty());

    // Lelet 3.2: minden mért esetet kötelezően ellenőrzünk, nincs néma továbblépés.
    for &(eset, rel_utak, elvart_asztal, elvart_kepek) in PICASAPY_GYORSPARANCS_ELERHETOSEG {
        let telj_utak: Vec<String> = rel_utak
            .iter()
            .map(|u| {
                assert!(
                    u.starts_with("rendszer/"),
                    "{eset}: váratlan relatív útvonal: {u}"
                );
                format!("/munka/{u}")
            })
            .collect();
        let ut_refek: Vec<&str> = telj_utak.iter().map(String::as_str).collect();
        let (asztal, kepek) = allapot.gyorsparancsok_elerhetosege(&ut_refek, &mappak, false);
        assert_eq!(asztal, elvart_asztal, "{eset}: asztal");
        assert_eq!(kepek, elvart_kepek, "{eset}: kepek");
    }

    let win_mappak = RendszerMappak {
        desktop: Some(r"C:\Users\felhasznalo\Desktop".to_owned()),
        mydocs: Some(r"C:\Users\felhasznalo\Documents".to_owned()),
        mypics: Some(r"C:\Users\felhasznalo\Pictures".to_owned()),
    };
    let (win_asztal, win_kepek) = allapot.gyorsparancsok_elerhetosege(
        &[r"c:/users/felhasznalo/pictures/nyar"],
        &win_mappak,
        true,
    );
    assert!(!win_asztal);
    assert!(win_kepek);
    Ok(())
}

#[test]
fn a_mappalista_kimenete_lapos_es_fa_modban_egyezik_a_mert_picasapyvel() -> Result<(), String> {
    let lapos_bemenet: Vec<MappaRendezesiSor> = PICASAPY_LAPOS_BEMENET
        .iter()
        .map(
            |&(ut, datum, osszmeret, utolso_valtozas)| MappaRendezesiSor {
                nev: ut.rsplit('/').next().unwrap_or(ut).to_owned(),
                ut: ut.to_owned(),
                kep_db: 1,
                datum: datum.map(str::to_owned),
                osszmeret,
                utolso_valtozas,
            },
        )
        .collect();
    let fa_bemenet: Vec<MappaBemenet> = PICASAPY_FA_BEMENET
        .iter()
        .map(|&(ut, db)| MappaBemenet {
            path: ut.to_owned(),
            count: db,
        })
        .collect();
    let figyelt: Vec<String> = PICASAPY_FA_FIGYELT.iter().map(|&s| s.to_owned()).collect();

    for &(mod_nev, forditva, vart_utak) in PICASAPY_LAPOS_SORREND {
        let allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas {
            fa_nezet: Some("false"),
            belyegkepek: Some("true"),
            rendezes: Some(mod_nev),
            forditott: Some(if forditva { "true" } else { "false" }),
            ..TaroltBeallitas::default()
        });
        let kimenet = allapot.mappalista_kimenet(&lapos_bemenet, &fa_bemenet, &figyelt, &[]);
        match kimenet {
            MappalistaKimenet::Lapos { sorok, belyegkepek } => {
                let kapott_utak: Vec<&str> = sorok.iter().map(|s| s.ut.as_str()).collect();
                assert_eq!(kapott_utak, vart_utak, "{mod_nev}/{forditva}");
                assert!(belyegkepek);
            }
            MappalistaKimenet::Fa { .. } => return Err("lapos módban fát adott".to_owned()),
        }
    }

    let teljes_minta = PICASAPY_FA_SOROK
        .iter()
        .find(|(nev, _)| *nev == "fa_teljes")
        .ok_or_else(|| "hiányzó fa_teljes minta".to_owned())?
        .1;
    // az egyszerűsített fa a PicasaPy mért mintája szerint vonja össze az
    // egygyermekes köztes szinteket (a spec erről hallgat)
    let egyszeru_minta = PICASAPY_FA_SOROK
        .iter()
        .find(|(nev, _)| *nev == "fa_egyszerusitett")
        .ok_or_else(|| "hiányzó fa_egyszerusitett minta".to_owned())?
        .1;

    for (egyszeru, vart_sorok, cimke) in [
        (false, teljes_minta, "fa_teljes"),
        (true, egyszeru_minta, "fa_egyszerusitett"),
    ] {
        let allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas {
            fa_nezet: Some("true"),
            egyszerusitett: Some(if egyszeru { "true" } else { "false" }),
            belyegkepek: Some("true"),
            ..TaroltBeallitas::default()
        });
        let kimenet = allapot.mappalista_kimenet(&lapos_bemenet, &fa_bemenet, &figyelt, &[]);
        match kimenet {
            MappalistaKimenet::Fa {
                fa,
                gyoker,
                belyegkepek_engedelyezve,
            } => {
                let kibontott = crate::mappafa::expandable_paths(&fa);
                let sorok = crate::mappafa::flatten(&fa, kibontott);
                let kapott: Vec<(&str, &str, &str, usize, u128, u128)> = sorok
                    .iter()
                    .map(|s| {
                        (
                            s.kind().as_str(),
                            s.name(),
                            s.path(),
                            s.depth(),
                            s.count(),
                            s.own(),
                        )
                    })
                    .collect();
                assert_eq!(kapott, vart_sorok, "{cimke}");
                assert_eq!(
                    gyoker,
                    if egyszeru {
                        GyokerToken::Watched
                    } else {
                        GyokerToken::All
                    }
                );
                assert!(!belyegkepek_engedelyezve);
            }
            MappalistaKimenet::Lapos { .. } => return Err("famódban lapost adott".to_owned()),
        }
    }

    // Két karakternél rövidebb figyelt gyökér figyelmen kívül marad (picasa-mappanezet.md 250-258. sor).
    let egyszeru_allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas {
        fa_nezet: Some("true"),
        egyszerusitett: Some("true"),
        ..TaroltBeallitas::default()
    });
    let rovid_figyelt = vec!["/".to_owned(), "C:".to_owned(), "/keptar/alpha".to_owned()];
    match egyszeru_allapot.mappalista_kimenet(&lapos_bemenet, &fa_bemenet, &rovid_figyelt, &[]) {
        MappalistaKimenet::Fa { fa, gyoker, .. } => {
            assert_eq!(gyoker, GyokerToken::Watched);
            let sorok = crate::mappafa::flatten(&fa, crate::mappafa::expandable_paths(&fa));
            let nevek: Vec<&str> = sorok.iter().map(|s| s.name()).collect();
            assert_eq!(nevek, vec!["", "alpha/egy"]);
        }
        MappalistaKimenet::Lapos { .. } => return Err("famódban lapost adott".to_owned()),
    }
    Ok(())
}

#[test]
fn a_menutetelek_azonositoi_megvannak_a_menusor_es_helyimenu_tablakban() {
    for &azonosito in MENU_TETELEK {
        assert!(
            menusor_keres(azonosito).is_some(),
            "hiányzik a menusor_tabla-ból: {azonosito}"
        );
        let tetel = MenuTetel::from_menu_azonosito(azonosito);
        assert!(tetel.is_some(), "nincs enum-leképezés: {azonosito}");
    }

    let helyi_azonositok = [
        "sort-by-date",
        "sort-by-recent-changes",
        "sort-by-size",
        "sort-by-name",
        "re-verse-sort",
        "desktop",
        "my-do-cuments",
        "my-pictures",
        "my-computer",
        "show-thumbnails-in-library",
        "simplified-tree-view",
    ];
    for azonosito in helyi_azonositok {
        assert!(
            helyimenu_keres(azonosito).is_some(),
            "hiányzik a helyimenu_tabla-ból: {azonosito}"
        );
        let tetel = MenuTetel::from_helyi_azonosito(azonosito)
            .unwrap_or_else(|| unreachable!("nincs helyimenu-leképezés: {azonosito}"));
        assert_eq!(tetel.helyi_azonosito(), Some(azonosito));
    }

    let allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas::default());
    let kulcs_ertekek = allapot.tarolt_kulcs_ertekek();
    assert_eq!(
        kulcs_ertekek[0],
        (KULCS_FA_NEZET, TaroltErtek::Logikai(false))
    );
    assert_eq!(
        kulcs_ertekek[4],
        (KULCS_RENDEZES, TaroltErtek::Szoveg("date".to_owned()))
    );
    assert_eq!(MenuTetel::TreeView.menu_azonosito(), "menuViewTreeView");
    assert_eq!(
        GyokerToken::from_token("watched"),
        Some(GyokerToken::Watched)
    );
}

#[test]
fn teljes_faban_az_ot_rendszermappa_hianyzo_sorai_is_megjelennek() -> Result<(), String> {
    let allapot = MappalistaNezetAllapot::betolt(&TaroltBeallitas {
        fa_nezet: Some("true"),
        egyszerusitett: Some("false"),
        ..TaroltBeallitas::default()
    });
    let fa_bemenet = vec![MappaBemenet {
        path: "/home/user/Pictures/nyar".to_owned(),
        count: 3,
    }];
    let rendszermappak = vec![
        "/home/user/Pictures".to_owned(),
        "/home/user/Music".to_owned(),
        "/home/user/Videos".to_owned(),
        "/home/user/Documents".to_owned(),
        "/home/user/Desktop".to_owned(),
    ];
    let MappalistaKimenet::Fa { fa, gyoker, .. } =
        allapot.mappalista_kimenet(&[], &fa_bemenet, &[], &rendszermappak)
    else {
        return Err("teljes fában fát kell adnia".to_owned());
    };
    assert_eq!(gyoker, GyokerToken::All);
    let sorok = crate::mappafa::flatten(&fa, crate::mappafa::expandable_paths(&fa));
    let parok: Vec<(&str, &str, usize, u128)> = sorok
        .iter()
        .map(|s| (s.name(), s.path(), s.depth(), s.count()))
        .collect();
    assert_eq!(
        parok,
        vec![
            ("", "", 0, 3),
            // elöl az öt rendszermappa a spec sorrendjében, a képes Képek is
            ("Pictures", "/home/user/Pictures", 1, 3),
            ("nyar", "/home/user/Pictures/nyar", 2, 3),
            ("Music", "/home/user/Music", 1, 0),
            ("Videos", "/home/user/Videos", 1, 0),
            ("Documents", "/home/user/Documents", 1, 0),
            ("Desktop", "/home/user/Desktop", 1, 0),
            // utána a teljes mappafa
            ("/", "/", 1, 3),
            ("home", "/home", 2, 3),
            ("user", "/home/user", 3, 3),
            ("Pictures", "/home/user/Pictures", 4, 3),
            ("nyar", "/home/user/Pictures/nyar", 5, 3),
        ]
    );
    Ok(())
}
