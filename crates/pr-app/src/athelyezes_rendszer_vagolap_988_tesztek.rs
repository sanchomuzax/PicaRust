//! A rendszer vágólapja a felületi úton (#988): a próbák fájlba író hamis segédprogramokat
//! adnak a kezelőnek, a gép vágólapjához nem nyúlnak.

use std::sync::Arc;

use super::*;
use crate::rendszer_vagolap::tesztek::hamis_vagolap;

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
