//! A Mappa menü elrejtése és megjelenítése, valamint a bélyegképek frissítése (#942).

use std::path::{Path, PathBuf};
use std::time::Instant;

use slint::platform::PointerEventButton;
use slint::{ComponentHandle, Model, PhysicalSize};

use super::kep::{fejlec_menu, megjelenito_tetel_merese};
use super::{hibaszoveg, keptar, uj_munkamenetben, Eredmeny942, Proba};
use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet::oldalsav_felulet::gyujtemenyek::iro::{Besorolva, Utana};
use crate::felulet::oldalsav_felulet::gyujtemenyek::GyujtemenyEsemeny;
use crate::felulet_generalt::HibasavAllapot;
use crate::{GyujtemenyAllapot, MenuAllapot};

fn album_pont(proba: &Proba, token: &str) -> Result<(f32, f32), String> {
    let albumok = proba.app.get_hasab_albumok();
    let index = (0..albumok.row_count())
        .find(|&index| {
            albumok
                .row_data(index)
                .is_some_and(|elem| elem.token == token)
        })
        .ok_or_else(|| format!("nincs albumsor: {token}"))?;
    let index = u16::try_from(index).map_or(0.0, f32::from);
    let felso = proba.app.global::<MenuAllapot>().get_magassag() + 35.0;
    let y = felso + 22.0 + proba.app.get_albumsorok_kezdete() + index * 22.0 + 11.0;
    Ok((proba.app.get_oldalsav_szelesseg() / 2.0, y))
}

#[test]
fn mappa_torles_942_elrejtes_es_megjelenites_a_mappa_fomenubol() -> Eredmeny942 {
    let gyoker = keptar("942-rejtes", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-rejtes-adat")?;
    let kuka = TesztGyorstar::uj("942-rejtes-kuka")?;
    let ini = gyoker.0.join("2025-tel").join(".picasa.ini");
    let olvas = move |ut: &Path| std::fs::read_to_string(ut).unwrap_or_default();
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    assert!(proba.fomenu_tiltott("menuFolderShow")?);

    proba.fomenubol("menuFolderHide")?;
    let fajl = ini.clone();
    proba.var("a mappa elrejtve", move |p| {
        p.mappak() == ["2026-nyar"] && olvas(&fajl).contains("P2category=Hidden Folders")
    })?;
    // a rejtettek nem látszanak: a mappa képe a rácsból is kikerül (PicasaPy)
    proba.var("a rácsban csak a másik mappa képe marad", |p| {
        p.lathato() == 1
    })?;
    assert!(proba.kezelo.kijeloles.kijelolt().is_empty());
    let fomenu_utan = std::fs::read(&ini).map_err(hibaszoveg)?;

    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa a listán", |p| {
        p.mappak() == ["2025-tel", "2026-nyar"]
    })?;
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderShow")?;
    let fajl = ini.clone();
    proba.var("a besorolás visszaállt", move |_| {
        olvas(&fajl).contains("P2category=Folders on Disk")
    })?;
    // a felület is átvette a besorolást: a helyi menü pontja addig megjelenítést kínálna
    proba.var("a mappa a felületen sem rejtett", |p| {
        p.app.get_mappak().iter().any(|sor| {
            sor.nev == "2025-tel" && !crate::gyujtemeny_lista::rejtett_besorolas(&sor.kategoria)
        })
    })?;

    // a helyi menü Elrejtés pontja ugyanazt az eredményt adja
    proba.helyi_menubol("2025-tel", "folderMenuHideFolder")?;
    proba.var("a helyi menüvel is elrejtve", |_| {
        std::fs::read(&ini).is_ok_and(|bajtok| bajtok == fomenu_utan)
    })?;
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa lekerül a listáról", |p| {
        p.mappak() == ["2026-nyar"]
    })
}

#[test]
fn mappa_torles_942_az_elrejtes_irasi_hibaja_mellett_a_mappa_azonnal_elrejtve_marad() -> Eredmeny942
{
    let gyoker = keptar("942-rejtes-hiba", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-rejtes-hiba-adat")?;
    let kuka = TesztGyorstar::uj("942-rejtes-hiba-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    // a `.picasa.ini` helyén mappa áll: a besorolás nem írható ki
    std::fs::create_dir(gyoker.0.join("2025-tel").join(".picasa.ini")).map_err(hibaszoveg)?;

    proba.fomenubol("menuFolderHide")?;
    proba.var("a hibaüzenet", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    assert_eq!(proba.mappak(), ["2026-nyar"]);
    assert_eq!(proba.lathato(), 1);
    let pending = crate::rejtett_mappak_pending::olvas(&gyorstar.0).map_err(hibaszoveg)?;
    assert_eq!(
        pending,
        [gyoker.0.join("2025-tel").to_string_lossy().into_owned()].into()
    );

    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.valaszd_a_mappat("2026-nyar")?;
    std::fs::create_dir(gyoker.0.join("2026-nyar").join(".picasa.ini")).map_err(hibaszoveg)?;
    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    proba.helyi_menubol("2026-nyar", "folderMenuHideFolder")?;
    proba.var("a helyi menü hibája is megjelenik", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    let pending = crate::rejtett_mappak_pending::olvas(&gyorstar.0).map_err(hibaszoveg)?;
    assert_eq!(
        pending,
        [
            gyoker.0.join("2025-tel").to_string_lossy().into_owned(),
            gyoker.0.join("2026-nyar").to_string_lossy().into_owned(),
        ]
        .into()
    );

    proba.valaszd_a_mappat("2025-tel")?;
    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    proba.fomenubol("menuFolderShow")?;
    proba.var("a sikertelen megjelenítés hibaüzenete", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    assert!(proba
        .kezelo
        .allapot
        .borrow()
        .rejtett_e(&gyoker.0.join("2025-tel").join("kep.jpg")));
    Ok(())
}

/// A nyitott menü tételének felirata az azonosítója szerint.
fn tetel_felirata(proba: &Proba, azonosito: &str) -> Result<String, String> {
    let (rajzolt, _) = proba.tetel(azonosito)?;
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let panel = usize::try_from(rajzolt.panel).map_err(hibaszoveg)?;
    let sor = usize::try_from(rajzolt.sor).map_err(hibaszoveg)?;
    panelek
        .row_data(panel)
        .and_then(|panel| panel.tetelek.row_data(sor))
        .map(|tetel| tetel.felirat.to_string())
        .ok_or_else(|| format!("nincs tétel: {azonosito}"))
}

/// A ki nem írt ini miatt függőben rejtett mappa újraindítás után is rejtettnek számít: a
/// főmenü és a helyi menük a megjelenítést kínálják, és az hat is (PicasaPy `isFolderHidden`).
#[test]
fn utoatvetel_942_fuggo_rejtes_ujrainditas_utan_megjelenitheto() -> Eredmeny942 {
    let gyoker = keptar("942-fuggo-ujra", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-fuggo-ujra-adat")?;
    let kuka = TesztGyorstar::uj("942-fuggo-ujra-kuka")?;
    let cel = gyoker.0.join("2025-tel");
    let ini = cel.join(".picasa.ini");
    let lathato = gyoker.0.join("2026-nyar");
    let kimenet = TesztGyorstar::uj("942-fuggo-ujra-kep")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    // a `.picasa.ini` helyén mappa áll: a besorolás nem írható ki
    std::fs::create_dir(&ini).map_err(hibaszoveg)?;
    proba.fomenubol("menuFolderHide")?;
    proba.var("a hibaüzenet", |p| {
        !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa a listán", |p| {
        p.mappak() == ["2025-tel", "2026-nyar"]
    })?;
    // kilépéskor a program legfeljebb két másodpercig vár a kapcsoló háttérben futó mentésére;
    // túlterhelt gépen az írás ennél később is elkészülhet, az új munkamenet csak utána indul (#1105)
    let beallitasok = gyorstar.0.clone();
    proba.var("a Rejtett képek kapcsolója kiírva", move |_| {
        crate::beallitas_tar::ertek(&beallitasok, crate::beallitas_tar::KULCS_REJTETT_KEPEK)
            .as_deref()
            == Some("true")
    })?;
    drop(proba);

    let (lemez, adatok) = (ini.clone(), gyorstar.0.clone());
    uj_munkamenetben(
        gyoker.0.clone(),
        gyorstar.0.clone(),
        kuka.0.clone(),
        2,
        move |mut proba| {
            proba.var("a két kép", |p| p.lathato() == 2)?;
            proba.valaszd_a_mappat("2025-tel")?;
            assert!(
                !proba.fomenu_tiltott("menuFolderShow")?,
                "a főmenü Megjelenítés tétele engedélyezett"
            );
            proba.helyi_menu("2025-tel")?;
            assert_eq!(
                tetel_felirata(&proba, "folderMenuHideFolder")?,
                "Mappa megjelenítése",
                "a mappalista helyi menüje"
            );
            proba.app.global::<MenuAllapot>().invoke_zarj();
            // a rács mappafejlécének menüje ugyanezt kínálja
            fejlec_menu(&proba, &cel);
            assert_eq!(
                tetel_felirata(&proba, "folderMenuHideFolder")?,
                "Mappa megjelenítése",
                "a rács fejlécének helyi menüje"
            );
            proba.app.global::<MenuAllapot>().invoke_zarj();
            megjelenito_tetel_merese(&proba, &cel, &lathato, &kimenet.0)?;

            std::fs::remove_dir(&lemez).map_err(hibaszoveg)?;
            proba.fomenubol("menuFolderShow")?;
            let fajl = lemez.clone();
            proba.var("a mappa megjelenítve", move |_| {
                std::fs::read_to_string(&fajl)
                    .is_ok_and(|ini| ini.contains("P2category=Folders on Disk"))
                    && crate::rejtett_mappak_pending::olvas(&adatok)
                        .is_ok_and(|fuggo| fuggo.is_empty())
            })
        },
    )
}

/// A sikeres megjelenítés a jelzőt azonnal törli: a rögtön utána kért elrejtés nem vész el, az
/// ini-k háttérben futó újraolvasása előtt sem.
#[test]
fn utoatvetel_942_megjelenites_utan_azonnal_ujra_elrejtheto() -> Eredmeny942 {
    let gyoker = keptar("942-jelzo", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-jelzo-adat")?;
    let kuka = TesztGyorstar::uj("942-jelzo-kuka")?;
    let ini = gyoker.0.join("2025-tel").join(".picasa.ini");
    std::fs::write(&ini, "[Picasa]\nP2category=Hidden Folders\n").map_err(hibaszoveg)?;
    let mappa = gyoker.0.join("2025-tel").to_string_lossy().into_owned();
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    proba.var("a látható mappa képe", |p| p.lathato() == 1)?;
    // az írás sikerét a teszt adja át, így az újraolvasás eredménye még nem érkezhetett meg
    std::fs::write(&ini, "[Picasa]\nP2category=Folders on Disk\n").map_err(hibaszoveg)?;
    let megjelenitve = Besorolva {
        sikeres: vec![mappa.clone()],
        rejtve_maradt: Vec::new(),
        sikertelen: Vec::new(),
        lecsatolt: Vec::new(),
        kategoria: Some("Folders on Disk".to_owned()),
        utana: Utana::Semmi,
        kesz: Instant::now(),
        hiba: None,
    };
    proba
        .kezelo
        .gyujtemeny_esemeny(&proba.app, GyujtemenyEsemeny::Besorolva(megjelenitve));
    proba
        .app
        .global::<GyujtemenyAllapot>()
        .invoke_rejtes(mappa.into(), true);
    proba.var("az elrejtés kiírva", |_| {
        std::fs::read_to_string(&ini).is_ok_and(|ini| ini.contains("P2category=Hidden Folders"))
    })
}

#[test]
fn mappa_torles_942_a_mappa_elrejtesenel_az_almappa_kepei_lathatok_maradnak() -> Eredmeny942 {
    let gyoker = keptar("942-pontos-rejtes", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-pontos-rejtes-adat")?;
    let kuka = TesztGyorstar::uj("942-pontos-rejtes-kuka")?;
    let cel = gyoker.0.join("2025-tel");
    let almappa = cel.join("belso");
    std::fs::create_dir(&almappa).map_err(hibaszoveg)?;
    let al_kep = almappa.join("al.jpg");
    std::fs::copy(cel.join("kep.jpg"), &al_kep).map_err(hibaszoveg)?;
    let masik_kep = gyoker.0.join("2026-nyar").join("kep.jpg");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    proba.var("a három kép", |p| p.lathato() == 3)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    proba.valaszd_a_mappat("2025-tel")?;

    proba.fomenubol("menuFolderHide")?;

    proba.var("csak a kért mappa képe rejtett", |p| {
        p.lathato() == 2 && p.foto_utak().contains(&al_kep) && p.foto_utak().contains(&masik_kep)
    })?;
    let allapot = proba.kezelo.allapot.borrow();
    assert_eq!(
        [
            allapot.rejtett_e(&al_kep),
            allapot.rejtett_e(&cel.join("kep.jpg")),
            allapot.rejtett_e(&masik_kep),
        ],
        [false, true, false],
        "az elrejtés csak a mappa közvetlen képeire hat"
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn mappa_torles_942_olvashatatlan_mappa_frissitese_megtartja_a_kepet_es_belyeget() -> Eredmeny942 {
    let gyoker = keptar("942-olvashatatlan-frissites", &["2025-tel"])?;
    let gyorstar = TesztGyorstar::uj("942-olvashatatlan-frissites-adat")?;
    let kuka = TesztGyorstar::uj("942-olvashatatlan-frissites-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let kep = mappa.join("kep.jpg");
    let adat = std::fs::metadata(&kep).map_err(hibaszoveg)?;
    let foto = crate::munkasok::Foto {
        ut: kep.clone(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    let belyeg = crate::belyeg_szerkesztes::gyorstar_ut(
        &foto,
        &gyorstar.0,
        &crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&kep),
    );
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 1)?;
    proba.var("a mappa képe betöltött", |p| p.lathato() == 1)?;
    proba.var("a kép bélyege elkészült", |_| belyeg.is_file())?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let masik = kuka.0.join("atmeneti");
    crate::lomtar::atnevez_kivarva(&mappa, &masik).map_err(hibaszoveg)?;
    std::os::unix::fs::symlink(&mappa, &mappa).map_err(hibaszoveg)?;
    std::fs::write(&belyeg, b"olvasatlan-mappa-belyeg").map_err(hibaszoveg)?;
    let ujraolvasas_elott = super::super::mappamuvelet::teszt_mappa_ujraolvasas_db(&mappa);

    proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;

    proba.var("az olvashatatlan mappa képe megmarad", |p| {
        super::super::mappamuvelet::teszt_mappa_ujraolvasas_db(&mappa) > ujraolvasas_elott
            && p.lathato() == 1
            && p.foto_utak().contains(&kep)
    })?;
    assert_eq!(
        std::fs::read(&belyeg).map_err(hibaszoveg)?,
        b"olvasatlan-mappa-belyeg",
        "olvashatatlan mappánál a bélyegkép megmarad"
    );
    Ok(())
}

/// A főmenü az egész könyvtárat olvassa újra, de másik mappa bélyegkép-gyorstárát megtartja.
#[test]
fn mappa_torles_942_a_fomenu_frissites_a_tobbi_mappa_belyegkepet_megtartja() -> Eredmeny942 {
    let gyoker = keptar("942-belyeg-mas", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-belyeg-mas-adat")?;
    let kuka = TesztGyorstar::uj("942-belyeg-mas-kuka")?;
    let belyeg_ut = |mappa: &str| -> Result<PathBuf, String> {
        let kep = gyoker.0.join(mappa).join("kep.jpg");
        let adat = std::fs::metadata(&kep).map_err(hibaszoveg)?;
        let foto = crate::munkasok::Foto {
            ut: kep.clone(),
            meret: adat.len(),
            mtime_ns: pr_scan::modositasi_ido_ns(&adat),
        };
        Ok(crate::belyeg_szerkesztes::gyorstar_ut(
            &foto,
            &gyorstar.0,
            &crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&kep),
        ))
    };
    let sajat = belyeg_ut("2025-tel")?;
    let masik = belyeg_ut("2026-nyar")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két induló bélyegkép", |_| {
        sajat.is_file() && masik.is_file()
    })?;
    proba.valaszd_a_mappat("2025-tel")?;

    // a jel érvényes kép, ezért a gyorstárból betöltés nem írja felül; a képtáron kívül készül
    let jel = kuka.0.join("jel.png");
    image::RgbImage::from_pixel(3, 3, image::Rgb([1, 2, 3]))
        .save(&jel)
        .map_err(hibaszoveg)?;
    let jel = std::fs::read(&jel).map_err(hibaszoveg)?;
    std::fs::write(&masik, &jel).map_err(hibaszoveg)?;

    for fomenu in [true, false] {
        std::fs::write(&sajat, b"szemet").map_err(hibaszoveg)?;
        if fomenu {
            proba.fomenubol("refresh-thumbnails")?;
        } else {
            proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;
        }
        if fomenu {
            assert_eq!(
                std::fs::read(&sajat).map_err(hibaszoveg)?,
                b"szemet",
                "a főmenü frissítése megtartja a megnyitott mappa bélyegét"
            );
        } else {
            proba.var(
                "a helyi frissítés újrakészítette a megnyitott bélyeget",
                |_| {
                    std::fs::read(&sajat)
                        .is_ok_and(|bajtok| image::load_from_memory(&bajtok).is_ok())
                },
            )?;
        }
        assert!(
            std::fs::read(&masik).map_err(hibaszoveg)? == jel,
            "a másik mappa gyorstárazott bélyegképe megmaradt (főmenü: {fomenu})"
        );
    }
    Ok(())
}

#[test]
fn mappa_torles_942_az_indexkepek_frissitese_ujrakesziti_a_mappa_belyegkepet() -> Eredmeny942 {
    let gyoker = keptar("942-belyeg", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-belyeg-adat")?;
    let kuka = TesztGyorstar::uj("942-belyeg-kuka")?;
    let kep = gyoker.0.join("2025-tel").join("kep.jpg");
    let adat = std::fs::metadata(&kep).map_err(hibaszoveg)?;
    let foto = crate::munkasok::Foto {
        ut: kep.clone(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    let belyeg = crate::belyeg_szerkesztes::gyorstar_ut(
        &foto,
        &gyorstar.0,
        &crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(&kep),
    );
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("az első bélyegkép", |_| belyeg.is_file())?;
    proba.valaszd_a_mappat("2025-tel")?;

    for fomenu in [false, true] {
        std::fs::write(&belyeg, b"szemet").map_err(hibaszoveg)?;
        if fomenu {
            proba.fomenubol("refresh-thumbnails")?;
        } else {
            proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;
        }
        if fomenu {
            assert_eq!(
                std::fs::read(&belyeg).map_err(hibaszoveg)?,
                b"szemet",
                "a főmenü frissítése megtartja a megnyitott mappa bélyegét"
            );
        } else {
            proba.var("a helyi menü után a bélyegkép újrakészül", |_| {
                std::fs::read(&belyeg).is_ok_and(|bajtok| image::load_from_memory(&bajtok).is_ok())
            })?;
        }
    }
    Ok(())
}

/// A helyi menüvel elrejtett mappa rögtön megjeleníthető: az elrejtés sikere a jelzőt azonnal
/// állítja, a megjelenítés kérése nem vész el (#1105).
#[test]
fn az_elrejtes_sikere_utan_a_megjelenites_rogton_hat_1105() {
    let gyoker = match keptar("1105-rejtes", &["2025-tel", "2026-nyar"]) {
        Ok(gyoker) => gyoker,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a képtár nem készült el: {hiba}");
            return;
        }
    };
    let gyorstar = match TesztGyorstar::uj("1105-rejtes-adat") {
        Ok(gyorstar) => gyorstar,
        Err(hiba) => {
            assert!(hiba.is_empty(), "az adatmappa nem készült el: {hiba}");
            return;
        }
    };
    let kuka = match TesztGyorstar::uj("1105-rejtes-kuka") {
        Ok(kuka) => kuka,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a Lomtár nem készült el: {hiba}");
            return;
        }
    };
    let ini = gyoker.0.join("2025-tel").join(".picasa.ini");
    let mut proba = match Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2) {
        Ok(proba) => proba,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a program nem indult el: {hiba}");
            return;
        }
    };
    assert!(proba.var("a két kép", |p| p.lathato() == 2).is_ok());
    assert!(
        proba
            .helyi_menubol("2025-tel", "folderMenuHideFolder")
            .is_ok(),
        "a helyi menü elrejtése kattintható"
    );
    let fajl = ini.clone();
    assert!(
        proba
            .var("a mappa elrejtve", move |p| {
                p.mappak() == ["2026-nyar"]
                    && std::fs::read_to_string(&fajl)
                        .is_ok_and(|szoveg| szoveg.contains("P2category=Hidden Folders"))
            })
            .is_ok(),
        "az elrejtés sikere a listán és az ini-ben is látszik"
    );
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    assert!(
        proba
            .var("a rejtett mappa a listán", |p| {
                p.mappak() == ["2025-tel", "2026-nyar"]
            })
            .is_ok(),
        "a rejtettek kapcsolója a mappát mutatja"
    );
    assert!(proba.valaszd_a_mappat("2025-tel").is_ok());
    assert!(
        proba.fomenubol("menuFolderShow").is_ok(),
        "a főmenü megjelenítése kattintható"
    );
    assert!(
        proba
            .var("a mappa megjelenítve", move |_| {
                std::fs::read_to_string(&ini)
                    .is_ok_and(|szoveg| szoveg.contains("P2category=Folders on Disk"))
            })
            .is_ok(),
        "a rögtön kért megjelenítés az ini-be is bekerül"
    );
}

/// A kategória nélküli sikeres besorolás a függő rejtést nem törli: a mappa rejtett marad, és
/// a megjelenítés utána is hat (#1105).
#[test]
fn a_kategoria_nelkuli_besorolas_a_fuggo_rejtest_nem_torli_1105() {
    let gyoker = match keptar("1105-fuggo", &["2025-tel", "2026-nyar"]) {
        Ok(gyoker) => gyoker,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a képtár nem készült el: {hiba}");
            return;
        }
    };
    let gyorstar = match TesztGyorstar::uj("1105-fuggo-adat") {
        Ok(gyorstar) => gyorstar,
        Err(hiba) => {
            assert!(hiba.is_empty(), "az adatmappa nem készült el: {hiba}");
            return;
        }
    };
    let kuka = match TesztGyorstar::uj("1105-fuggo-kuka") {
        Ok(kuka) => kuka,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a Lomtár nem készült el: {hiba}");
            return;
        }
    };
    let cel = gyoker.0.join("2025-tel");
    let ini = cel.join(".picasa.ini");
    let mut proba = match Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2) {
        Ok(proba) => proba,
        Err(hiba) => {
            assert!(hiba.is_empty(), "a program nem indult el: {hiba}");
            return;
        }
    };
    assert!(proba.var("a két kép", |p| p.lathato() == 2).is_ok());
    assert!(proba.valaszd_a_mappat("2025-tel").is_ok());
    assert!(
        std::fs::create_dir(&ini).is_ok(),
        "az ini helyén mappa áll, a rejtés függőben marad"
    );
    assert!(proba.fomenubol("menuFolderHide").is_ok());
    assert!(
        proba
            .var("a hibaüzenet", |p| {
                !p.app.global::<HibasavAllapot>().get_szoveg().is_empty()
            })
            .is_ok(),
        "a függő rejtés hibája megjelenik"
    );
    assert_eq!(proba.mappak(), ["2026-nyar"], "a mappa rejtve látszik");
    let kategoria_nelkul = Besorolva {
        sikeres: vec![cel.to_string_lossy().into_owned()],
        rejtve_maradt: Vec::new(),
        sikertelen: Vec::new(),
        lecsatolt: Vec::new(),
        kategoria: None,
        utana: Utana::Semmi,
        kesz: Instant::now(),
        hiba: None,
    };
    proba
        .kezelo
        .gyujtemeny_esemeny(&proba.app, GyujtemenyEsemeny::Besorolva(kategoria_nelkul));
    proba.rajzol();
    assert_eq!(
        proba.mappak(),
        ["2026-nyar"],
        "a kategória nélküli besorolás után is rejtett marad"
    );
    assert!(std::fs::remove_dir(&ini).is_ok(), "az ini újra írható lesz");
    proba
        .app
        .global::<GyujtemenyAllapot>()
        .invoke_rejtes(cel.to_string_lossy().into_owned().into(), false);
    let adatok = gyorstar.0.clone();
    assert!(
        proba
            .var("a mappa megjelenítve", move |_| {
                std::fs::read_to_string(&ini)
                    .is_ok_and(|szoveg| szoveg.contains("P2category=Folders on Disk"))
                    && crate::rejtett_mappak_pending::olvas(&adatok)
                        .is_ok_and(|fuggo| fuggo.is_empty())
            })
            .is_ok(),
        "a megjelenítés a függő rejtést is törli"
    );
}

/// Az elrejtés előtt kezdett háttérolvasás eredménye később érkezik: a saját elrejtést egyik
/// úton sem írhatja felül (#1105).
#[test]
fn a_korabban_kezdett_olvasas_nem_irja_felul_a_sajat_rejtest_1105() -> Eredmeny942 {
    let gyoker = keptar("1105-regi-olvasas", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("1105-regi-olvasas-adat")?;
    let kuka = TesztGyorstar::uj("1105-regi-olvasas-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    let tel = gyoker.0.join("2025-tel");
    let regi_olvasas = |proba: &mut Proba| {
        let lista = crate::albumlista::osszeallit(&[], 0);
        let adatok = crate::albumok_olvasas::RejtettAdatok::default();
        for eredmeny in [
            crate::munkasok::Eredmeny::AlbumAdatIndexNelkul(lista),
            crate::munkasok::Eredmeny::RejtettMappak(Ok(adatok)),
        ] {
            let ki = &proba.kezelo.eredmeny_ki;
            ki.send(eredmeny).map_err(hibaszoveg)?;
            proba.kezelo.utem(&proba.app);
        }
        Ok::<_, String>((proba.mappak(), proba.lathato()))
    };
    let csak_nyar = || (vec!["2026-nyar".to_owned()], 1);

    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderHide")?;
    // az írás alatt, majd az átvétele után is
    assert_eq!(regi_olvasas(&mut proba)?, csak_nyar());
    proba.var("az elrejtés a lemezen", |_| {
        std::fs::read_to_string(tel.join(".picasa.ini"))
            .is_ok_and(|ini| ini.contains("Hidden Folders"))
    })?;
    proba.figyelo_korok();
    assert_eq!(regi_olvasas(&mut proba)?, csak_nyar());
    Ok(())
}

#[test]
fn mappa_l5_a_valodi_albumvaltas_utan_a_rejtett_mappa_rejtve_marad_1083() -> Eredmeny942 {
    let gyoker = keptar("1083-album-valtas", &["2025-tel", "2026-nyar"])?;
    let ini = gyoker.0.join("2026-nyar").join(".picasa.ini");
    std::fs::write(
        &ini,
        "[.album:alb-nyar]\nname=Nyár\ntoken=alb-nyar\n[kep.jpg]\nalbums=alb-nyar\n",
    )
    .map_err(hibaszoveg)?;
    let gyorstar = TesztGyorstar::uj("1083-album-valtas-adat")?;
    let kuka = TesztGyorstar::uj("1083-album-valtas-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.ablak.set_size(PhysicalSize::new(1000, 675));
    proba.rajzol();
    proba.var("a felhasználói album megjelenik", |p| {
        (0..p.app.get_hasab_albumok().row_count()).any(|index| {
            p.app
                .get_hasab_albumok()
                .row_data(index)
                .is_some_and(|elem| elem.token == "alb-nyar")
        })
    })?;

    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderHide")?;
    proba.var("az első mappa rejtett", |p| {
        p.mappak() == ["2026-nyar"] && p.lathato() == 1
    })?;

    for magassag in [675, 680, 685] {
        proba.ablak.set_size(PhysicalSize::new(1000, magassag));
        proba.rajzol();
        let pont = album_pont(&proba, "alb-nyar")?;
        proba.kattint(pont, PointerEventButton::Left);
        assert_eq!(proba.app.get_aktiv_album(), "alb-nyar");
        assert_eq!(proba.lathato(), 1);

        proba.valaszd_a_mappat("2026-nyar")?;
        assert_eq!(proba.app.get_aktiv_album(), "");
        assert_eq!(proba.mappak(), ["2026-nyar"]);
        assert_eq!(proba.lathato(), 1);
    }
    Ok(())
}

/// PicasaPy `offline-unhide` (#1083): a rejtett, éppen lecsatolt mappa megjelenítése
/// tájékoztató mondatot ad, a mappa rejtve marad, az ini és a függő lista nem változik.
#[test]
fn a_lecsatolt_rejtett_mappa_megjelenitese_tajekoztatast_ad_1083() -> Eredmeny942 {
    let gyoker = keptar("1083-lecsatolt-rejtett", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("1083-lecsatolt-rejtett-adat")?;
    let kuka = TesztGyorstar::uj("1083-lecsatolt-rejtett-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    proba.fomenubol("menuFolderHide")?;
    let ini = gyoker.0.join("2025-tel").join(".picasa.ini");
    let fajl = ini.clone();
    proba.var("a mappa elrejtve", move |p| {
        p.mappak() == ["2026-nyar"]
            && std::fs::read_to_string(&fajl)
                .is_ok_and(|szoveg| szoveg.contains("P2category=Hidden Folders"))
    })?;
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa a listán", |p| {
        p.mappak() == ["2025-tel", "2026-nyar"]
    })?;
    proba.valaszd_a_mappat("2025-tel")?;

    // a meghajtó lecsatolva: a mappa eltűnik, az ini a helyén maradna, ha elérhető lenne
    // a figyelő közben eltávolítaná a sort, és a menü már nem erre a mappára szólna: a zár
    // megvárja a futó lépését, és amíg él, újat nem enged
    let jelzo = std::sync::Arc::clone(&proba.kezelo.figyelo_olvasas);
    let _figyelo_all = jelzo.athelyezes_zar();
    let ini_elotte = std::fs::read(&ini).map_err(hibaszoveg)?;
    let lecsatolt = kuka.0.join("2025-tel-lecsatolva");
    crate::lomtar::atnevez_kivarva(&gyoker.0.join("2025-tel"), &lecsatolt).map_err(hibaszoveg)?;
    let fuggo_elotte = crate::rejtett_mappak_pending::olvas(&gyorstar.0).map_err(hibaszoveg)?;
    proba.app.global::<HibasavAllapot>().set_szoveg("".into());

    proba.fomenubol("menuFolderShow")?;
    let mondat = "A mappa nem jeleníthető meg újra, amíg nem érhető el (például lecsatolt \
                  meghajtó). A mappa rejtett marad.";
    proba.var("a tájékoztató mondat", move |p| {
        let sav = p.app.global::<HibasavAllapot>();
        sav.get_szoveg() == mondat && sav.get_ertesites_szoveg() == mondat
    })?;
    assert_eq!(
        std::fs::read(lecsatolt.join(".picasa.ini")).map_err(hibaszoveg)?,
        ini_elotte,
        "az ini nem változhat"
    );
    assert_eq!(
        crate::rejtett_mappak_pending::olvas(&gyorstar.0).map_err(hibaszoveg)?,
        fuggo_elotte,
        "a függő lista nem változhat"
    );
    assert!(
        proba.fomenu_tiltott("menuFolderHide")?,
        "a mappa rejtve maradt, az Elrejtés tétel tiltott"
    );
    Ok(())
}
