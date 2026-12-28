//! A Mappa menü elrejtése és megjelenítése, valamint a bélyegképek frissítése (#942).

use std::path::{Path, PathBuf};

use slint::{ComponentHandle, Model};

use super::{hibaszoveg, keptar, Eredmeny942, Proba};
use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet_generalt::HibasavAllapot;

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
    std::fs::rename(&mappa, &masik).map_err(hibaszoveg)?;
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
        proba.var("a megnyitott mappa bélyegképe újrakészül", |_| {
            std::fs::read(&sajat).is_ok_and(|bajtok| image::load_from_memory(&bajtok).is_ok())
        })?;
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
        let leiras = if fomenu {
            "a főmenü után a bélyegkép újrakészül"
        } else {
            "a helyi menü után a bélyegkép újrakészül"
        };
        proba.var(leiras, |_| {
            std::fs::read(&belyeg).is_ok_and(|bajtok| image::load_from_memory(&bajtok).is_ok())
        })?;
    }
    Ok(())
}
