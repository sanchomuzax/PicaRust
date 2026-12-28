use super::probapad::Proba;
use super::*;
use crate::gyorsbill::KOTESEK;
#[test]
fn a_delete_nezetfuggo_es_a_menu_felirata_valt() -> Result<(), String> {
    use crate::gyorsbill::{Nezettipus, ParancsAzonosito};
    for (nezettipus, vart) in [
        (Nezettipus::Mappa, Some(Parancs::LemezrolTorles)),
        // albumban a Delete kivesz az albumból, mint a PicasaPy-ban (#990)
        (Nezettipus::Album, Some(Parancs::AlbumbolKivetel)),
        (Nezettipus::EmberekAlbum, None),
    ] {
        let kotes = KOTESEK
            .iter()
            .find(|k| k.billentyu == "Delete" && k.nezettipusok.contains(&nezettipus))
            .ok_or("nincs Delete kotes")?;
        assert_eq!(billentyu_parancsa(kotes), vart, "{nezettipus:?}");
        assert_eq!(
            kotes.parancsazonosito == ParancsAzonosito::LemezrolTorles,
            vart == Some(Parancs::LemezrolTorles),
            "{nezettipus:?}"
        );
    }
    use crate::gyorsbill::Hatokor;
    let torles_kotes = |b: &str| {
        KOTESEK
            .iter()
            .filter(|k| k.billentyu == b && k.parancsazonosito == ParancsAzonosito::LemezrolTorles)
            .map(|k| k.hatokor)
            .collect::<Vec<_>>()
    };
    assert_eq!(torles_kotes("Delete"), [Hatokor::Racs]);
    assert_eq!(torles_kotes("Ctrl+Delete"), [Hatokor::RacsEsNezo]);
    let proba = Proba::uj()?;
    proba.app.set_van_kijeloles(true);
    let sorok = proba.menut_nyit(0)?;
    let tetel = proba.keresd(&sorok, "menuFileDelete")?;
    assert_eq!(tetel.felirat, "Törlés lemezről");
    assert!(!proba.tetel(tetel.panel, tetel.sor)?.tiltott);
    proba.app.set_aktiv_album("album-token".into());
    let sorok = proba.menut_nyit(0)?;
    let tetel = proba.keresd(&sorok, "menuFileDelete")?;
    assert_eq!(tetel.felirat, "Eltávolítás az albumból");
    assert!(!proba.tetel(tetel.panel, tetel.sor)?.tiltott);
    proba.app.set_van_kijeloles(false);
    let sorok = proba.menut_nyit(0)?;
    let tetel = proba.keresd(&sorok, "menuFileDelete")?;
    assert!(
        proba.tetel(tetel.panel, tetel.sor)?.tiltott,
        "kijelölés nélkül szürke"
    );
    Ok(())
}
/// Albumban a Fájl menü tétele, a `Delete` és a `Ctrl+Delete` ugyanazt kérdezi, és elfogadás
/// után ugyanazt a kivételt kéri; lemezes törlés egyikből sem lesz (#990).
#[test]
fn albumban_a_menupont_es_a_delete_ugyanugy_kivesz() -> Result<(), String> {
    use crate::felulet::racs_felulet::FeluletiEsemeny;
    use crate::keptalca::felulet::TalcaEsemeny;
    use crate::HelyiMenuAllapot;
    let proba = Proba::uj()?;
    let kerelmek = crate::felulet::albumtagsag_felulet::proba_kornyezet(&proba.app);
    proba.app.set_van_kijeloles(true);
    proba.app.set_aktiv_album("alb-nyar".into());
    for ut in ["menu", "Delete", "Ctrl+Delete"] {
        if ut == "menu" {
            let sorok = proba.menut_nyit(0)?;
            let tetel = proba.keresd(&sorok, "menuFileDelete")?;
            proba.sorra_kattint(&tetel);
        } else {
            proba.billentyuzik(ut)?;
        }
        let helyi = proba.app.global::<HelyiMenuAllapot>();
        assert!(helyi.get_album_kivetel_kerdes(), "{ut}: nincs megerősítés");
        assert_eq!(helyi.get_album_kivetel_gomb(), "Képek eltávolítása", "{ut}");
        helyi.invoke_album_kivetel_valasz(true, false);
        assert!(!helyi.get_album_kivetel_kerdes(), "{ut}");
        proba.rajz();
        match kerelmek.try_recv() {
            Ok(FeluletiEsemeny::Talca(TalcaEsemeny::AlbumbolKivesz(token, utak))) => {
                assert_eq!((token.as_str(), utak.len()), ("alb-nyar", 2), "{ut}");
            }
            _ => return Err(format!("{ut}: nem jött kivételi kérés")),
        }
    }
    Ok(())
}
#[test]
fn a_torles_valodi_uton_menubol_es_delete_billentyuvel() -> Result<(), String> {
    use crate::feladat::Sorban;
    use crate::felulet::racs_felulet::FeluletiEsemeny;
    use crate::lemezen_megkeres::Platform;
    use crate::lemezen_megkeres_felulet::bekot_inditoval;
    use crate::munkasok::Foto;
    use crate::racsmodell::Allapot;
    use crate::tipusok::Mappa;
    use crate::{AthelyezesAllapot, AthelyezesLap};
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::{mpsc, Arc};
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-torles-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&gyoker);
    std::fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
    let lomtar = gyoker.join("Trash");
    let proba = Proba::uj()?;
    let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
    let (felulet_ki, felulet_be) = mpsc::channel();
    struct SosemIndit;
    impl crate::lemezen_megkeres::Indito for SosemIndit {
        fn indit(
            &self,
            _parancs: &crate::lemezen_megkeres::Parancssor,
        ) -> std::io::Result<crate::lemezen_megkeres::Varakozas> {
            Err(std::io::Error::other("nem indulhat"))
        }
    }
    let _orzo = bekot_inditoval(
        &proba.app,
        &allapot,
        Platform::Linux,
        Arc::new(SosemIndit),
        felulet_ki,
        Some(lomtar.clone()),
        (None, None),
    );
    proba.app.set_van_kijeloles(true);
    // a rács egy cellája a helyi menüs úthoz; a jobb kattintás kijelölése
    // a valós bekötésben a rács kezelője, itt a próba állítja be
    {
        use slint::{ModelRc, VecModel};
        let cellak = vec![crate::Cella {
            id: 0,
            ..crate::Cella::default()
        }];
        proba.app.set_sorok(ModelRc::new(VecModel::from(vec![
            crate::Sor {
                fejlec: true,
                cim: "egy (1)".into(),
                ..crate::Sor::default()
            },
            crate::Sor {
                teteje: crate::elrendezes::FEJLEC_MAGASSAG,
                cellak: ModelRc::new(VecModel::from(cellak)),
                ..crate::Sor::default()
            },
        ])));
        let gyenge = proba.app.as_weak();
        proba.app.on_kep_kattintas(move |_, _, _| {
            if let Some(app) = gyenge.upgrade() {
                app.set_van_kijeloles(true);
            }
        });
        proba.rajz();
    }
    for ut in ["menu", "billentyu", "helyi"] {
        let kep = gyoker.join(format!("{ut}.jpg"));
        std::fs::write(&kep, b"jpeg").map_err(|e| e.to_string())?;
        {
            let mut allapot = allapot.borrow_mut();
            allapot.fotok.clear();
            allapot.fotok.push(Foto {
                ut: kep.clone(),
                meret: 4,
                mtime_ns: 0,
            });
            allapot.kijeloles_frissit(&[0]);
        }
        match ut {
            "menu" => {
                let sorok = proba.menut_nyit(0)?;
                let tetel = proba.keresd(&sorok, "menuFileDelete")?;
                proba.sorra_kattint(&tetel);
            }
            "helyi" => {
                use slint::platform::{PointerEventButton, WindowEvent};
                use slint::LogicalPosition;
                proba.rajzoltak.borrow_mut().clear();
                proba.mutat(362.0, 276.0);
                let position = LogicalPosition::new(362.0, 276.0);
                let button = PointerEventButton::Right;
                proba
                    .app
                    .window()
                    .dispatch_event(WindowEvent::PointerPressed { position, button });
                proba
                    .app
                    .window()
                    .dispatch_event(WindowEvent::PointerReleased { position, button });
                proba.rajz();
                let panel = proba.app.global::<crate::HelyiMenuAllapot>().get_panel();
                let sorok = proba.panel_sorai(panel);
                let tetel = proba.keresd(&sorok, "contextMenuDelete")?;
                assert!(!proba.tetel(tetel.panel, tetel.sor)?.tiltott);
                proba.sorra_kattint(&tetel);
            }
            _ => proba.billentyuzik("Delete")?,
        }
        let mut varakozas = 0;
        while proba.app.global::<AthelyezesAllapot>().get_lap() != AthelyezesLap::Megerosites
            && varakozas < 100
        {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(std::time::Duration::from_millis(20));
            varakozas += 1;
        }
        assert_eq!(
            proba.app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::Megerosites,
            "ut={ut}: nem nyílt meg a megerősítés"
        );
        proba.rajz();
        proba.kattint(550.0, 406.0);
        let mut kesz = None;
        for _ in 0..100 {
            slint::platform::update_timers_and_animations();
            // az üres lista csak a törlés végét jelzi a várakozó sornak (#1056)
            let torolt = felulet_be.try_iter().find_map(|jel| match jel {
                FeluletiEsemeny::TorlesKesz(utak) if !utak.is_empty() => Some(utak),
                _ => None,
            });
            if let Some(utak) = torolt {
                kesz = Some(utak);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(kesz, Some(vec![kep.clone()]), "ut={ut}");
        assert!(!kep.exists(), "ut={ut}: a kép a helyén maradt");
        let nev = kep.file_name().unwrap_or_default();
        assert!(
            lomtar.join("files").join(nev).exists(),
            "nincs a mérőlomtárban"
        );
    }

    let rejtett = gyoker.join("rejtett.jpg");
    let szomszed = gyoker.join("szomszed.jpg");
    std::fs::write(&rejtett, b"jpeg").map_err(|e| e.to_string())?;
    std::fs::write(&szomszed, b"jpeg").map_err(|e| e.to_string())?;
    let foto = |ut: PathBuf| Foto {
        meret: std::fs::metadata(&ut).map_or(0, |adat| adat.len()),
        ut,
        mtime_ns: 0,
    };
    {
        let mut racs = allapot.borrow_mut();
        racs.fotok.clear();
        racs.mappak.clear();
        racs.nezett = None;
        racs.hozzaad(
            Mappa {
                ut: gyoker.clone(),
                nev: "próba".into(),
                fotok: vec![foto(rejtett.clone()), foto(szomszed.clone())],
            },
            2,
        );
        racs.nezett = Some(0);
        racs.nezo_helyet_jegyez();
        racs.rejtettek_beallit([rejtett.clone()].into());
    }
    proba.app.set_nezo_nyitva(true);
    assert_eq!(allapot.borrow().nezo_horgony(), Some(1));
    let sorok = proba.menut_nyit(0)?;
    let tetel = proba.keresd(&sorok, "menuFileDelete")?;
    proba.sorra_kattint(&tetel);
    let felulet = proba.app.global::<AthelyezesAllapot>();
    for _ in 0..100 {
        if felulet.get_lap() == AthelyezesLap::Megerosites {
            break;
        }
        slint::platform::update_timers_and_animations();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(felulet.get_lap(), AthelyezesLap::Megerosites);
    proba.rajz();
    proba.kattint(550.0, 406.0);
    let mut kesz = None;
    for _ in 0..100 {
        slint::platform::update_timers_and_animations();
        // az üres lista csak a törlés végét jelzi a várakozó sornak (#1056)
        let torolt = felulet_be.try_iter().find_map(|jel| match jel {
            FeluletiEsemeny::TorlesKesz(utak) if !utak.is_empty() => Some(utak),
            _ => None,
        });
        if let Some(utak) = torolt {
            kesz = Some(utak);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        kesz,
        Some(vec![szomszed.clone()]),
        "a törlés a néző állapotsorában látszó horgonyképre vonatkozzon",
    );
    assert!(
        rejtett.exists(),
        "a megnyitott, rejtett kép maradjon a helyén"
    );
    assert!(!szomszed.exists(), "a horgonykép kerüljön a mérőlomtárba");
    let _ = std::fs::remove_dir_all(&gyoker);
    Ok(())
}
#[test]
fn a_helyi_es_nezo_menu_torlese_kijeloles_nelkul_is_el() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.app.set_van_kijeloles(false);
    assert!(elerheto(&proba.app, "contextMenuDelete"));
    assert!(elerheto(&proba.app, "viewerMenuDelete"));
    assert!(!elerheto(&proba.app, "menuFileDelete"));
    proba.app.set_aktiv_album("album-token".into());
    assert!(!elerheto(&proba.app, "contextMenuDelete"));
    Ok(())
}
#[test]
fn a_torles_billentyu_windowson_es_albumban_nem_nyit_parbeszedet() -> Result<(), String> {
    for (a, n, k, vart) in [
        (true, false, true, false),
        (true, true, false, false),
        (false, false, true, true),
        (false, true, false, true),
        (false, false, false, false),
    ] {
        assert_eq!(torles_engedelyezett(a, n, k), vart, "{a} {n} {k}");
    }
    let proba = Proba::uj()?;
    proba.app.set_van_kijeloles(true);
    proba.app.set_aktiv_album("album-token".into());
    for billentyu in ["Delete", "Ctrl+Delete"] {
        proba.billentyuzik(billentyu)?;
        assert_eq!(
            proba.app.global::<crate::AthelyezesAllapot>().get_lap(),
            crate::AthelyezesLap::Nincs,
            "albumban a {billentyu} párbeszédet nyitott"
        );
    }
    proba.app.set_nezo_nyitva(true);
    proba.billentyuzik("Ctrl+Delete")?;
    assert_eq!(
        proba.app.global::<crate::AthelyezesAllapot>().get_lap(),
        crate::AthelyezesLap::Nincs,
        "albumnézetű nézőben párbeszéd nyílt"
    );
    Ok(())
}
