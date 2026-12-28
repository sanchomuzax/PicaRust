//! A rendszer vágólapja a felületi úton (#988): a próbák fájlba író hamis segédprogramokat
//! adnak a kezelőnek, a gép vágólapjához nem nyúlnak.

use image::GenericImageView;
use std::sync::Arc;

use super::*;
use crate::rendszer_vagolap::tesztek::hamis_vagolap;
use crate::MenuAllapot;

fn szerkesztes_menu_nyit(k: &mut Kepernyo) -> Eredmeny {
    let app = &k.proba.app;
    let menu = app.global::<MenuAllapot>();
    if menu.get_nyitott() >= 0 {
        menu.invoke_zarj();
    }
    k.proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    k.proba.menut_rajzol();
    let cim_sor = menu
        .get_cimek()
        .iter()
        .position(|cim| cim.azonosito == "menuEdit")
        .ok_or_else(|| "nincs Szerkesztés főmenü".to_owned())? as i32;
    let (_, _, x, y, sz, m) = k
        .proba
        .menupontok
        .borrow()
        .iter()
        .find(|(panel, sor, ..)| *panel == -1 && *sor == cim_sor)
        .copied()
        .ok_or_else(|| "a Szerkesztés menücím nem rajzolódott ki".to_owned())?;
    k.proba.kattint(x + sz / 2.0, y + m / 2.0, &[]);
    if k.proba.app.global::<MenuAllapot>().get_nyitott() != cim_sor {
        return Err("a Szerkesztés menü nem nyílt meg valódi kattintásra".to_owned());
    }
    Ok(())
}

fn beillesztes_szurke(k: &Kepernyo) -> Result<bool, String> {
    let panelek = k.proba.app.global::<MenuAllapot>().get_panelek();
    for index in 0..panelek.row_count() {
        if let Some(panel) = panelek.row_data(index) {
            if let Some(tetel) = panel
                .tetelek
                .iter()
                .find(|tetel| tetel.azonosito == "menuEditPaste")
            {
                return Ok(tetel.tiltott);
            }
        }
    }
    Err("nincs Beillesztés a menümodellben".to_owned())
}

fn megvar_beillesztes_allapotot(k: &mut Kepernyo, vart: bool, vart_utak: &[PathBuf]) -> Eredmeny {
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        k.utemek(1);
        let allapot = k.proba.app.global::<AthelyezesAllapot>();
        let utak = allapot
            .get_rendszer_vagolap_utak()
            .iter()
            .map(|ut| PathBuf::from(ut.as_str()))
            .collect::<Vec<_>>();
        if allapot.get_rendszer_vagolap_olvasva()
            && utak == vart_utak
            && beillesztes_szurke(k)? == vart
        {
            return Ok(());
        }
        if std::time::Instant::now() >= hatarido {
            return Err(format!(
                "a Beillesztés állapota nem lett {vart}, olvasva={}, útvonalak={utak:?}",
                allapot.get_rendszer_vagolap_olvasva()
            ));
        }
    }
}

/// A próba hamis vágólapja; a visszaadott fájl a vágólap tartalma.
fn hamisat_ad(k: &mut Kepernyo) -> PathBuf {
    let fajl = k.tar.gyoker.join("vagolap");
    k.proba.kezelo.athelyezes.rendszer_vagolap.program = Some(Arc::new(hamis_vagolap(&fajl)));
    fajl
}

fn tartalom(fajl: &Path) -> String {
    fs::read_to_string(fajl).unwrap_or_default()
}

fn url(ut: &Path) -> String {
    crate::fajlmuveletek::file_url_szoveg(ut, crate::fajlmuveletek::UtSzabaly::futo())
}

#[test]
fn a_ctrl_c_es_a_ctrl_x_a_rendszer_vagolapjara_is_feltesz() -> Eredmeny {
    let mut k = kepernyo("988-rendszer-ir")?;
    let vagolap = hamisat_ad(&mut k);
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["a 1.jpg", "b.jpg"])?;

    ctrl_billentyu(&mut k, "c");
    let elvart = format!(
        "copy\n{}\n{}",
        url(&forras.join("a 1.jpg")),
        url(&forras.join("b.jpg"))
    );
    k.var("a fájlok a rendszer vágólapján", |_| {
        tartalom(&vagolap) == elvart
    })?;

    ctrl_billentyu(&mut k, "x");
    k.var("a kivágás jelzése is felkerül", |_| {
        tartalom(&vagolap).starts_with("cut\n")
    })
}

#[test]
fn a_beillesztes_menuallapota_kattintas_utan_a_rendszer_vagolaphoz_igazodik() -> Eredmeny {
    let mut k = kepernyo("988-menu-paste-engedelyezes")?;
    let vagolap = hamisat_ad(&mut k);
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;

    szerkesztes_menu_nyit(&mut k)?;
    megvar_beillesztes_allapotot(&mut k, true, &[])?;

    let masik_mappa = k.forras.join("b.jpg");
    ir(
        &vagolap,
        format!("copy\n{}\n", url(&masik_mappa)).as_bytes(),
    )?;
    szerkesztes_menu_nyit(&mut k)?;
    megvar_beillesztes_allapotot(&mut k, false, &[masik_mappa])?;

    let azonos_mappa = k.cel.join("d.jpg");
    ir(
        &vagolap,
        format!("copy\n{}\n", url(&azonos_mappa)).as_bytes(),
    )?;
    szerkesztes_menu_nyit(&mut k)?;
    megvar_beillesztes_allapotot(&mut k, true, &[azonos_mappa])
}

#[test]
fn a_fajlkezelobol_masolt_fajl_beillesztheto_es_a_vagolapja_megmarad() -> Eredmeny {
    let mut k = kepernyo("988-rendszer-kivulrol")?;
    let vagolap = hamisat_ad(&mut k);
    let forras = k.forras.join("c.jpg");
    let kivulrol = format!("copy\n{}", url(&forras));
    ir(&vagolap, kivulrol.as_bytes())?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;

    ctrl_billentyu(&mut k, "v");
    k.var("a beillesztés megerősítése megjelenik", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.valaszol(ATHELYEZES_GOMB);
    k.var("a másolat elkészül", |_| cel.join("c.jpg").is_file())?;
    k.var("a saját lista kiürül", |k| vagolap_db(k) == 0)?;
    k.utemek(3);

    assert!(forras.is_file());
    assert_eq!(tartalom(&vagolap), kivulrol, "nem a program tette fel");
    Ok(())
}

#[test]
fn a_sajat_kivagas_beillesztese_utan_a_rendszer_vagolapja_is_kiurul() -> Eredmeny {
    let mut k = kepernyo("988-rendszer-urit")?;
    let vagolap = hamisat_ad(&mut k);
    vagolapra(&mut k, "b.jpg", true)?;
    k.var("a kivágás a rendszer vágólapján", |_| {
        tartalom(&vagolap).starts_with("cut\n")
    })?;

    illeszd_be(&mut k, true)?;

    let cel = k.cel.join("b.jpg");
    k.var("a kivágott kép átkerül", |_| cel.is_file())?;
    k.var("a rendszer vágólapja is üres", |_| {
        tartalom(&vagolap).is_empty()
    })
}

#[test]
fn ha_kozben_mas_kerult_a_vagolapra_az_nem_illesztodik_be() -> Eredmeny {
    let mut k = kepernyo("988-rendszer-mas")?;
    let vagolap = hamisat_ad(&mut k);
    vagolapra(&mut k, "b.jpg", true)?;
    k.var("a kivágás a rendszer vágólapján", |_| {
        tartalom(&vagolap).starts_with("cut\n")
    })?;
    // egy másik program szöveget tett a vágólapra
    ir(&vagolap, b"")?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;

    ctrl_billentyu(&mut k, "v");

    k.var("a hibasáv megszólal", |k| {
        hibasav(k) == "Nincs beilleszthető fájl a vágólapon."
    })?;
    assert!(k.forras.join("b.jpg").is_file());
    assert!(!cel.join("b.jpg").exists());
    Ok(())
}

/// A néző Másolás pontja a `kod` 4-es kérése; a fájl a filmszalag aktuális képe.
fn nezoben_masol(k: &mut Kepernyo, kep: &Path) -> Eredmeny {
    let id = i32::try_from(k.id(kep)?).map_err(|e| e.to_string())?;
    let app = &k.proba.app;
    app.set_nezo_filmszalag(slint::ModelRc::new(slint::VecModel::from(vec![
        crate::NezoFilmszalagCella {
            id,
            ut: kep.to_string_lossy().into_owned().into(),
            van: true,
            aktualis: true,
            ..Default::default()
        },
    ])));
    // fekvő kép egy negyedfordulattal: a vágólapra az álló, látott kép megy
    app.set_nezo_kep(slint::Image::from_rgb8(slint::SharedPixelBuffer::<
        slint::Rgb8Pixel,
    >::new(4, 2)));
    app.set_nezo_forgatas(1);
    app.set_nezo_nyitva(true);
    vagolap_parancs(k, 4);
    Ok(())
}

#[test]
fn a_nezo_masolasa_a_kepet_teszi_fel_videonal_a_fajlt() -> Eredmeny {
    let mut k = kepernyo_tovabbival("988-rendszer-nezo", &["v.mp4"])?;
    let vagolap = hamisat_ad(&mut k);
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["b.jpg"])?;

    nezoben_masol(&mut k, &forras.join("b.jpg"))?;
    k.var(
        "a látott, elforgatott kép a rendszer vágólapján",
        |_| {
            fs::read(&vagolap).is_ok_and(|adat| {
                image::load_from_memory(&adat)
                    .is_ok_and(|kep| (kep.width(), kep.height()) == (2, 4))
            })
        },
    )?;

    let video = forras.join("v.mp4");
    nezoben_masol(&mut k, &video)?;
    let elvart = format!("copy\n{}", url(&video));
    k.var("videónál a fájl kerül fel", |_| {
        tartalom(&vagolap) == elvart
    })
}

#[test]
fn a_nezo_masolasa_megvarja_a_teljes_kepet_es_a_kepmunkat_hatterszalra_teszi() -> Eredmeny {
    let mut k = kepernyo("988-nezo-teljes-kep")?;
    let vagolap = hamisat_ad(&mut k);
    let ut = k.forras.join("b.jpg");
    {
        let app = &k.proba.app;
        app.set_nezo_filmszalag(slint::ModelRc::new(slint::VecModel::from(vec![
            crate::NezoFilmszalagCella {
                id: 1,
                ut: ut.to_string_lossy().into_owned().into(),
                van: true,
                aktualis: true,
                ..Default::default()
            },
        ])));
        app.set_nezo_kep(slint::Image::from_rgb8(
            slint::SharedPixelBuffer::clone_from_slice(&[255, 0, 0, 255, 0, 0], 2, 1),
        ));
        app.set_nezo_forgatas(0);
        app.set_nezo_nyitva(true);
        crate::nezo_felirat::elonezet_latszik(app, true);
    }

    vagolap_parancs(&mut k, 4);
    let olvasas = k
        .proba
        .kezelo
        .athelyezes
        .rendszer_vagolap
        .olvas()
        .ok_or("nincs rendszer-vágólap olvasó")?;
    let _ = olvasas
        .recv_timeout(std::time::Duration::from_secs(3))
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        !vagolap.is_file() || fs::metadata(&vagolap).is_ok_and(|adat| adat.len() == 0),
        "a bélyegkép még a nagy kép megérkezése előtt nem kerülhet a vágólapra"
    );

    {
        let app = &k.proba.app;
        app.set_nezo_kep(slint::Image::from_rgb8(
            slint::SharedPixelBuffer::clone_from_slice(&[0u8, 0, 255].repeat(8), 4, 2),
        ));
        crate::nezo_felirat::elonezet_latszik(app, false);
    }
    k.var("a nagy kép kerül a vágólapra", |_| {
        fs::read(&vagolap).is_ok_and(|adat| {
            image::load_from_memory(&adat).is_ok_and(|kep| {
                kep.dimensions() == (4, 2) && kep.to_rgb8().get_pixel(0, 0).0 == [0, 0, 255]
            })
        })
    })
}

#[test]
fn a_teljes_eleresi_ut_a_rendszer_vagolapjara_kerul() -> Eredmeny {
    let mut k = kepernyo("988-rendszer-ut")?;
    let vagolap = hamisat_ad(&mut k);
    let ut = k.forras.join("a 1.jpg").to_string_lossy().into_owned();
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .set_utvonal_vagolap_szoveg(ut.as_str().into());

    vagolap_parancs(&mut k, 3);

    k.var("az útvonal a rendszer vágólapján", |_| {
        tartalom(&vagolap) == ut
    })
}

fn nezo_eltolt_filmszalag(k: &Kepernyo) -> (PathBuf, PathBuf) {
    let b = k.forras.join("b.jpg");
    let c = k.forras.join("c.jpg");
    {
        let app = &k.proba.app;
        let felulet = app.global::<AthelyezesAllapot>();
        // Egy korábbi kép törlése után az 1-es sorszám már C-re mutat; a filmszalag útja B.
        felulet.set_foto_utak(slint::ModelRc::new(slint::VecModel::from(vec![
            b.to_string_lossy().into_owned().into(),
            c.to_string_lossy().into_owned().into(),
        ])));
        app.set_nezo_filmszalag(slint::ModelRc::new(slint::VecModel::from(vec![
            crate::NezoFilmszalagCella {
                id: 1,
                ut: b.to_string_lossy().into_owned().into(),
                van: true,
                aktualis: true,
                ..Default::default()
            },
        ])));
        app.set_nezo_nyitva(true);
        app.set_nezo_kep(slint::Image::default());
    }
    (b, c)
}

fn nezo_retegek(k: &Kepernyo) -> Eredmeny {
    ir(
        &k.forras.join(".picasa.ini"),
        b"[b.jpg]\r\ntext=B-reteg\r\n[c.jpg]\r\ntext=C-reteg\r\n",
    )
}

#[test]
fn a_nezo_fajlmasolasa_a_filmszalag_utjat_hasznalja() -> Eredmeny {
    let mut k = kepernyo("988-nezo-fajl-eltolt-ut")?;
    let vagolap = hamisat_ad(&mut k);
    let (b, _) = nezo_eltolt_filmszalag(&k);

    vagolap_parancs(&mut k, 4);
    let elvart = format!("copy\n{}", url(&b));
    k.var("a néző Másolása fájlt ír", |_| {
        !tartalom(&vagolap).is_empty()
    })?;
    assert_eq!(tartalom(&vagolap), elvart);
    Ok(())
}

#[test]
fn a_nezo_szovegmasolasa_a_filmszalag_utjarol_olvas() -> Eredmeny {
    let mut k = kepernyo("988-nezo-szovegmasolas-eltolt-ut")?;
    nezo_retegek(&k)?;
    nezo_eltolt_filmszalag(&k);

    vagolap_parancs(&mut k, 1);
    k.var("a néző szövegrétege betöltődik", |k| {
        k.proba
            .app
            .global::<AthelyezesAllapot>()
            .get_kijelolt_szoveg_van()
    })?;
    assert_eq!(
        k.proba
            .app
            .global::<AthelyezesAllapot>()
            .get_szoveg_vagolap()
            .as_str(),
        "B-reteg"
    );
    Ok(())
}

#[test]
fn a_nezo_szovegbeillesztese_a_filmszalag_utjanak_ini_jebe_ir() -> Eredmeny {
    let mut k = kepernyo("988-nezo-szovegbeillesztes-eltolt-ut")?;
    nezo_retegek(&k)?;
    let (b, _) = nezo_eltolt_filmszalag(&k);
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .set_szoveg_vagolap("új réteg".into());
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .set_szoveg_vagolap_van(true);

    vagolap_parancs(&mut k, 2);
    let forras = k.forras.clone();
    k.var("a szövegréteg a látott kép ini-jébe kerül", |_| {
        reteg(&forras, "b.jpg").as_deref() == Some("új réteg")
            || reteg(&forras, "c.jpg").as_deref() == Some("új réteg")
    })?;
    assert_eq!(reteg(&forras, "b.jpg").as_deref(), Some("új réteg"));
    assert_eq!(reteg(&forras, "c.jpg").as_deref(), Some("C-reteg"));
    assert!(b.is_file());
    Ok(())
}
