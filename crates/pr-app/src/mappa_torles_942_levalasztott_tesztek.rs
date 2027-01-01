//! A frissítés és a törlés elérhetetlen mappánál, valamint a törlés előtt indult bejárás (#942).

#[cfg(unix)]
use std::path::PathBuf;

use pr_scan::Valtozasok;
use slint::ComponentHandle;

use super::{hibaszoveg, keptar, Eredmeny942, Proba};
use crate::felulet::mappalista_felulet_tesztek::TesztGyorstar;
use crate::felulet_generalt::MappaParbeszedFajta;
use crate::mappa_muveletek::MappaEsemeny;

#[cfg(unix)]
fn belyeg_utja(gyorstar: &std::path::Path, kep: &std::path::Path) -> Result<PathBuf, String> {
    let adat = std::fs::metadata(kep).map_err(hibaszoveg)?;
    let foto = crate::munkasok::Foto {
        ut: kep.to_path_buf(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    Ok(crate::belyeg_szerkesztes::gyorstar_ut(
        &foto,
        gyorstar,
        &crate::belyeg_szerkesztes::Szerkesztesek::uj().olvas(kep),
    ))
}

/// A mappa elvitele a próba alól. Windowson a leálló figyelő vagy egy bélyegképszál még
/// nyitva tarthat benne egy fájlt: a hozzáférési hibát rövid ideig újrapróbálja.
fn elvisz(mappa: &std::path::Path, hova: &std::path::Path) -> Result<(), String> {
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match std::fs::rename(mappa, hova) {
            Err(hiba)
                if hiba.kind() == std::io::ErrorKind::PermissionDenied
                    && std::time::Instant::now() < hatarido =>
            {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            eredmeny => return eredmeny.map_err(hibaszoveg),
        }
    }
}

/// Elérhetetlen mappánál a frissítés nem veheti ki a képeket. A hibát önmagára mutató link adja:
/// a mappa nem listázható, de nem is törölt, mint a levált hálózati megosztás.
#[cfg(unix)]
#[test]
fn mappa_torles_942_az_elerhetetlen_mappa_frissitese_nem_torol_a_programbol() -> Eredmeny942 {
    let gyoker = keptar("942-levalt", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-levalt-adat")?;
    let kuka = TesztGyorstar::uj("942-levalt-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let belyeg = belyeg_utja(&gyorstar.0, &mappa.join("kep.jpg"))?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép és a bélyegkép", |p| {
        p.lathato() == 2 && belyeg.is_file()
    })?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    elvisz(&mappa, &kuka.0.join("levalasztva"))?;
    std::os::unix::fs::symlink(&mappa, &mappa).map_err(hibaszoveg)?;

    // a főmenü frissítése teljes bejárás, a helyi menüé csak a mappáé
    let uj = gyoker.0.join("2026-nyar").join("uj.jpg");
    std::fs::copy(gyoker.0.join("2026-nyar").join("kep.jpg"), &uj).map_err(hibaszoveg)?;
    proba.fomenubol("refresh-thumbnails")?;
    proba.var("a teljes bejárás eredménye", |p| {
        p.foto_utak().contains(&uj)
    })?;
    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar"]);

    proba
        .kezelo
        .mappa_esemeny(&proba.app, MappaEsemeny::BelyegFrissites(mappa.clone()));
    proba.figyelo_korok();

    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar"]);
    assert!(proba.foto_utak().contains(&mappa.join("kep.jpg")));
    assert!(belyeg.is_file(), "az elérhetetlen kép bélyegképe megmaradt");
    assert!(proba.kezelo.figyelo_olvasas.torolt_jegyzek().is_empty());
    Ok(())
}

/// A valóban kiürült, elérhető mappa nem maradhat nulla képes sorral az oldalsávon.
#[test]
fn mappa_torles_942_az_ures_mappa_frissitese_eltavolitja_a_nullakepes_sort() -> Eredmeny942 {
    let gyoker = keptar("942-ures-mappa", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-ures-mappa-adat")?;
    let kuka = TesztGyorstar::uj("942-ures-mappa-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let kep = mappa.join("kep.jpg");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    proba.valaszd_a_mappat("2025-tel")?;
    std::fs::remove_file(&kep).map_err(hibaszoveg)?;

    proba.helyi_menubol("2025-tel", "folderMenuRefreshThumbnails")?;

    proba.var("a kiürült mappa és képe eltűnt", |p| {
        !p.mappak().contains(&"2025-tel".to_owned())
            && p.lathato() == 1
            && !p.foto_utak().contains(&kep)
    })?;
    assert!(
        !proba
            .kezelo
            .teljes_konyvtar()
            .iter()
            .any(|rekord| rekord.ut == mappa),
        "a képtárban sem maradhat nulla képes mapparekord"
    );
    Ok(())
}

/// A nem listázható linkhurok gyökér képei főmenüs frissítés után is megmaradnak.
#[cfg(unix)]
#[test]
fn mappa_torles_942_a_linkhurok_a_fomenu_frissiteseben_megmarad() -> Eredmeny942 {
    let gyoker = keptar("942-lecsatolt", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-lecsatolt-adat")?;
    let kuka = TesztGyorstar::uj("942-lecsatolt-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let felre = kuka.0.join("lecsatolva");
    std::fs::rename(&gyoker.0, &felre).map_err(hibaszoveg)?;
    std::os::unix::fs::symlink(&gyoker.0, &gyoker.0).map_err(hibaszoveg)?;

    proba.fomenubol("refresh-thumbnails")?;
    proba.figyelo_korok();
    let latszik = proba.mappak();
    std::fs::remove_file(&gyoker.0).map_err(hibaszoveg)?;
    std::fs::rename(&felre, &gyoker.0).map_err(hibaszoveg)?;

    assert_eq!(latszik, ["2025-tel", "2026-nyar"]);
    Ok(())
}

/// A ténylegesen eltűnt, korábban figyelt gyökér képei főmenüs frissítés után is megmaradnak.
#[test]
fn mappa_torles_942_a_lecsatolt_gyoker_a_fomenu_frissiteseben_megmarad() -> Eredmeny942 {
    let gyoker = keptar("942-lecsatolt-hianyzo", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-lecsatolt-hianyzo-adat")?;
    let kuka = TesztGyorstar::uj("942-lecsatolt-hianyzo-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let felre = kuka.0.join("lecsatolva");
    std::fs::rename(&gyoker.0, &felre).map_err(hibaszoveg)?;

    proba.fomenubol("refresh-thumbnails")?;
    proba.figyelo_korok();
    let hianyzo = proba.mappak();
    std::fs::create_dir(&gyoker.0).map_err(hibaszoveg)?;

    proba.fomenubol("refresh-thumbnails")?;
    proba.figyelo_korok();
    let ures = proba.mappak();
    std::fs::remove_dir(&gyoker.0).map_err(hibaszoveg)?;
    std::fs::rename(&felre, &gyoker.0).map_err(hibaszoveg)?;

    assert_eq!(hianyzo, ["2025-tel", "2026-nyar"], "hiányzó gyökér");
    assert_eq!(ures, ["2025-tel", "2026-nyar"], "üres gyökér");
    assert_eq!(proba.lathato(), 2);
    Ok(())
}

/// A mappa kérdése alatt a várakozó figyelmeztető ablak nem nyílhat a kérdés fölé.
#[test]
fn mappa_torles_942_a_mappa_kerdese_masik_parbeszednek_szamit() -> Eredmeny942 {
    let gyoker = keptar("942-modalis", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-modalis-adat")?;
    let kuka = TesztGyorstar::uj("942-modalis-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.valaszd_a_mappat("2025-tel")?;
    assert!(!proba.app.get_masik_parbeszed_nyitva());
    proba.fomenubol("menuFolderDelete")?;
    assert!(proba.app.get_masik_parbeszed_nyitva());
    Ok(())
}

/// A törlés előtt indult, utána beérkező bejárás nem hozza vissza a törölt mappát.
#[test]
fn mappa_torles_942_a_keson_beero_bejaras_nem_hozza_vissza_a_torolt_mappat() -> Eredmeny942 {
    let gyoker = keptar("942-kesoi", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-kesoi-adat")?;
    let kuka = TesztGyorstar::uj("942-kesoi-kuka")?;
    let mappa = gyoker.0.join("2025-tel");
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let regi_bejaras = proba.kezelo.teljes_konyvtar();
    elvisz(&mappa, &kuka.0.join("torolve"))?;
    proba
        .kezelo
        .mappa_esemeny(&proba.app, MappaEsemeny::Torolve(mappa.clone(), Ok(())));
    proba.var("a mappa eltűnt", |p| p.mappak() == ["2026-nyar"])?;

    proba
        .kezelo
        .valtozasok_erkeztek(&proba.app, Valtozasok::default(), regi_bejaras);
    proba.figyelo_korok();

    assert_eq!(proba.mappak(), ["2026-nyar"]);
    assert_eq!(proba.lathato(), 1);
    Ok(())
}

/// A mappával indított program főmenüs frissítése nem hozza be a többi mentett figyelt mappát.
#[test]
fn mappa_torles_942_a_parancssori_mappa_frissitese_a_mappan_belul_marad() -> Eredmeny942 {
    let gyoker = keptar("942-gyoker", &["2025-tel", "2026-nyar"])?;
    let masik = keptar("942-gyoker-masik", &["2020-osz"])?;
    let gyorstar = TesztGyorstar::uj("942-gyoker-adat")?;
    let kuka = TesztGyorstar::uj("942-gyoker-kuka")?;
    let mut proba = Proba::indit_modban(&gyoker.0, &gyorstar.0, &kuka.0, 2, true)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    std::fs::write(
        gyorstar.0.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[masik.0.to_string_lossy().into_owned()]),
    )
    .map_err(hibaszoveg)?;
    // figyelő nélkül az új képeket csak a menüpont bejárása hozhatja
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let ujak = ["2025-tel", "2026-nyar"].map(|mappa| gyoker.0.join(mappa).join("uj.jpg"));
    for uj in &ujak {
        std::fs::copy(gyoker.0.join("2026-nyar").join("kep.jpg"), uj).map_err(hibaszoveg)?;
    }

    proba.fomenubol("refresh-thumbnails")?;
    // mindkét mappa új képe a teljes bejárással jön, a mentett mappa is azzal érkezne
    proba.var("a két új kép", |p| {
        ujak.iter().all(|uj| p.foto_utak().contains(uj))
    })?;

    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar"]);
    Ok(())
}

/// A program bezárása megvárja az eltávolítás írását.
#[test]
fn mappa_torles_942_a_bezaras_megvarja_az_eltavolitas_menteset() -> Eredmeny942 {
    let kesz = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let jel = std::sync::Arc::clone(&kesz);
    let mut irok = crate::mappa_muveletek::IroSzalak::default();
    irok.felvesz(std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        jel.store(true, std::sync::atomic::Ordering::SeqCst);
    }));
    drop(irok);
    assert!(kesz.load(std::sync::atomic::Ordering::SeqCst));
    Ok(())
}

/// A bélyegképek frissítése közben betöltött és a még sorban álló mappa sem veszhet el.
#[test]
fn mappa_torles_942_a_frissites_a_kozben_erkezett_mappakat_megtartja() -> Eredmeny942 {
    let gyoker = keptar("942-sorban", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-sorban-adat")?;
    let kuka = TesztGyorstar::uj("942-sorban-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    proba.var("a két induló kép", |p| p.lathato() == 2)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();
    let osz = gyoker.0.join("2027-osz");
    std::fs::create_dir(&osz).map_err(hibaszoveg)?;
    std::fs::copy(
        gyoker.0.join("2025-tel").join("kep.jpg"),
        osz.join("kep.jpg"),
    )
    .map_err(hibaszoveg)?;
    let sorban = pr_scan::fa_beolvas_kizarasokkal(&osz, &[]);
    assert_eq!(sorban.len(), 1);
    proba.kezelo.mappa_sor.extend(
        sorban
            .into_iter()
            .map(crate::felulet::felulet_indulo::UtemezettMappa::uj),
    );

    // az újraolvasás eredménye csak a saját mappáját hozza
    let tel = gyoker.0.join("2025-tel");
    let friss = pr_scan::fa_beolvas_kizarasokkal(&tel, &[]);
    proba.kezelo.mappa_esemeny(
        &proba.app,
        crate::mappa_muveletek::MappaEsemeny::Ujraolvasva(
            tel,
            pr_scan::Valtozasok::default(),
            friss,
        ),
    );

    assert_eq!(
        proba.kezelo.mappa_sor.len(),
        1,
        "a sorban álló mappa maradt"
    );
    assert_eq!(proba.mappak(), ["2025-tel", "2026-nyar", "2027-osz"]);
    proba.var("a sorban álló mappa képe is a rácsba kerül", |p| {
        p.lathato() == 3
    })
}

/// A jóváhagyott törlést a program bezárása is megvárja.
#[test]
fn mappa_torles_942_a_bezaras_megvarja_a_lomtarba_helyezest() -> Eredmeny942 {
    let gyoker = keptar("942-bezaras-torles", &["2025-tel", "2026-nyar"])?;
    let gyorstar = TesztGyorstar::uj("942-bezaras-torles-adat")?;
    let kuka = TesztGyorstar::uj("942-bezaras-torles-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 2)?;
    let mappa = gyoker.0.join("2025-tel");

    proba.kezelo.mappa_esemeny(
        &proba.app,
        MappaEsemeny::Torles(mappa.clone(), Some(kuka.0.clone())),
    );
    drop(proba);

    assert!(!mappa.exists(), "a törlés a bezárás előtt befejeződött");
    assert!(kuka.0.join("files").join("2025-tel").is_dir());
    Ok(())
}

/// A képtár háttérből jövő változása a mappa nyitott helyi menüjét nem csukja be, a kép menüjét
/// igen: annak sorszáma elavulhat.
#[test]
fn mappa_torles_942_a_menu_kozben_valtozo_keptar_a_mappa_menujet_nyitva_hagyja() -> Eredmeny942 {
    let gyoker = keptar("942-nyitott-menu", &["2025-tel", "2026-nyar", "2027-osz"])?;
    let gyorstar = TesztGyorstar::uj("942-nyitott-menu-adat")?;
    let kuka = TesztGyorstar::uj("942-nyitott-menu-kuka")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0, &kuka.0, 3)?;
    proba.var("a három induló kép", |p| p.lathato() == 3)?;
    proba.kezelo.figyelo_olvasas.figyelo_leallit();

    proba.helyi_menu("2025-tel")?;
    let eltunt = |proba: &mut Proba, nev: &str| {
        let ut = gyoker.0.join(nev);
        proba
            .kezelo
            .mappa_esemeny(&proba.app, MappaEsemeny::Torolve(ut, Ok(())));
        proba.rajzol();
    };
    eltunt(&mut proba, "2027-osz");
    assert_eq!(proba.lathato(), 2, "a rács frissült");
    proba.valaszt("folderMenuRemoveFromPicasa")?;
    assert_eq!(
        proba.parbeszed(),
        MappaParbeszedFajta::Eltavolitas,
        "a menüpont a változás után is hat"
    );
    proba.billentyu(slint::platform::Key::Escape);

    assert!(crate::helyimenu_felulet::mintanyitas(
        &proba.app,
        "photoContextMenu"
    ));
    eltunt(&mut proba, "2026-nyar");
    let nyitott = proba.app.global::<crate::MenuAllapot>().get_nyitott();
    assert_eq!(nyitott, -1, "a kép menüje bezárult");
    Ok(())
}
