//! A #967 maradékának képe a PicasaPy offscreen képeivel összevetve: a felső csillaggomb, a kék
//! infósáv, az üresalbum-súgó húzás közben is, és az albumsor, amelyet a PicasaPy sem emel ki. A referenciákat a
//! `tests/keptalca_celok_picasapy.py` készíti (1000x680, magyar felület).

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use image::imageops;
use pr_index::AllapotAdat;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc};

use super::*;
use crate::felulet_generalt::KeptalcaAllapot;
use crate::kepernyokep::racs_tesztek::allapotsor_kepernyokep_tesztek::szomszedos_osszevetes;
use crate::munkasok::AllapotAdatok;

/// A felső sor csillaggombja és az ikonja.
const CSILLAG: (u32, u32, u32, u32) = (362, 595, 36, 22);
const IKON: (u32, u32, u32, u32) = (371, 598, 17, 17);
/// A kék infósáv szövege (a sáv két üres széle nélkül).
const INFOSAV: (u32, u32, u32, u32) = (200, 575, 600, 14);
/// Az üres albumlista súgója a két szélső margó egy részével, és az első saját album sora.
const SUGO: (u32, u32, u32, u32) = (8, 86, 228, 40);
const ALBUMSOR: (u32, u32, u32, u32) = (0, 108, 230, 22);
/// A húzás célpontjai (ugyanazok, mint a PicasaPy-mérőben).
const SUGO_PONT: (f32, f32) = (120.0, 106.0);
const ALBUM_PONT: (f32, f32) = (120.0, 119.0);
/// A PicasaPy-mintatár hat első képének színe (`racs_kep_picasapy.py` `KEPEK`).
const MINTA_SZINEK: [[u8; 3]; 6] = [
    [70, 110, 160],
    [170, 60, 50],
    [60, 140, 90],
    [190, 150, 40],
    [120, 90, 150],
    [40, 150, 170],
];
/// A mintatár első három képének címkéi.
const CIMKEK: [&[&str]; 3] = [&["csalad", "nyar"], &["nyar"], &["termeszet", "fa"]];
/// A PicasaPy sávjának szövege ugyanerről a három képről (`fokusz.png`).
const HAROM_KEP_SORA: &str = "3 kép     2023. november 14., kedd      6 KB/lemez     \
Címkék: nyar (2), csalad (1), fa (1), termeszet (1)";
/// Egy év: ennyivel a próbaképek dátuma után egyik sem „legutóbb frissített”.
const MOST_NS: u128 = 31_536_000 * 1_000_000_000;
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn allapot_adat(cimkek: &[&str]) -> AllapotAdat {
    AllapotAdat {
        meret: 2048,
        felveteli_ido: None,
        fajl_ido: Some("2023-11-14T23:13:20".to_owned()),
        fajl_ido_pozitiv: true,
        szelesseg: Some(320),
        magassag: Some(240),
        felirat: None,
        cimkek: cimkek.iter().map(|cimke| (*cimke).to_owned()).collect(),
        tajolas: 1,
        kulcsszavak: None,
    }
}

/// Az oldalsáv albumlistája; `tagok` képpel egy saját album, nulla taggal nincs saját album.
fn albumlista(proba: &mut Proba, tagok: usize) {
    let fotok = (0..tagok)
        .map(|sorszam| crate::albumlista::AlbumFotoAdat {
            ut: PathBuf::from("album").join(format!("{sorszam}.jpg")),
            modositva_ns: 0,
            felvetel_mp: None,
            kezi_datum_mp: None,
            csillagos: false,
            album_tokenek: vec![TOKEN.to_owned()],
            albumorder: None,
        })
        .collect();
    let albumok = (tagok > 0)
        .then(|| crate::albumlista::AlbumDefinicio::uj(TOKEN, Some("Nyaralas")))
        .into_iter()
        .collect();
    let lista = crate::albumlista::osszeallit(
        &[crate::albumlista::AlbumMappaAdat { albumok, fotok }],
        MOST_NS,
    );
    let kezelo = &proba.kezelo.oldalsav_kezelo;
    kezelo.borrow_mut().albumok.alkalmaz(&proba.app, lista);
    proba
        .app
        .set_albumok(ModelRc::from(Rc::clone(&kezelo.borrow().albumok.lista)));
}

/// Próbapad hat bélyegképpel és az első három kép mintatár szerinti adataival.
fn proba_teljes() -> Result<Proba, String> {
    let mut proba = Proba::uj(680)?;
    albumlista(&mut proba, 0);
    let fotok = proba.kezelo.allapot.borrow().fotok.clone();
    for (id, (foto, szin)) in fotok.iter().zip(MINTA_SZINEK).enumerate() {
        proba
            .kezelo
            .eredmeny_ki
            .send(Eredmeny::Belyegkep {
                id,
                foto: foto.clone(),
                kep: Some(pr_thumbs::belyegkep::Pixelek {
                    szel: 64,
                    mag: 64,
                    rgb: szin.repeat(64 * 64),
                }),
                szerkesztett: false,
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    let adatok: AllapotAdatok = fotok
        .iter()
        .zip(CIMKEK)
        .map(|(foto, cimkek)| (foto.ut.as_os_str().to_os_string(), allapot_adat(cimkek)))
        .collect();
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::AllapotAdatok {
            adatok: Some(adatok),
            kerelmek: 0,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);
    Ok(proba)
}

/// Húzás az első rácsképről: a célpont fölött nyomva rajzol, majd a kiinduló helyen enged el.
fn huzas_kepe(proba: &mut Proba, hova: (f32, f32)) -> Result<RgbImage, String> {
    let honnan = proba.cella_kozepe(0)?;
    proba.menut_rajzol();
    let hely = |(x, y): (f32, f32)| LogicalPosition::new(x, y);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position: hely(honnan),
            button: PointerEventButton::Left,
        });
    for resz in [0.5_f32, 1.0] {
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved {
                position: hely((
                    honnan.0 + (hova.0 - honnan.0) * resz,
                    honnan.1 + (hova.1 - honnan.1) * resz,
                )),
            });
    }
    let kep = rajz(proba)?;
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: hely(honnan),
        });
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: hely(honnan),
            button: PointerEventButton::Left,
        });
    proba.kezelo.utem(&proba.app);
    Ok(kep)
}

/// A sáv sűrű szövege: a Slint betűnkénti képpontrasztere a Qt rajzától akkor is eltér, ha a betűk
/// helye egyezik, ezért az állapotsor-próbával azonos, 1 képpontos szomszédtűréssel mér. A nyers
/// szám a `FELULETHUSEG-NYERS` sorban marad látható.
fn infosav_osszevet(
    kep: &RgbImage,
    minta: &RgbImage,
    tullepes: &mut Vec<String>,
) -> Result<(), String> {
    let (x, y, szel, mag) = INFOSAV;
    let a = imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let b = imageops::crop_imm(minta, x, y, szel, mag).to_image();
    let (eltero, osszes) = szomszedos_osszevetes(&a, &b, KUSZOB)?;
    let nyers = kepek_osszevetese(&a, &b, KUSZOB)?;
    let sor = format!(
        "FELULETHUSEG: infosav-harom-kep terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={eltero}/{osszes}"
    );
    writeln!(std::io::stdout(), "\n{sor}\nFELULETHUSEG-NYERS: infosav-harom-kep terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
        nyers.eltero_pixel, nyers.osszes_pixel)
    .map_err(|hiba| hiba.to_string())?;
    if eltero * 20 > osszes {
        tullepes.push(sor);
    }
    Ok(())
}

/// Ellenpróba: a hiányzó állapot képe a mért területen 5% fölött térjen el a várttól.
fn elkulonul(
    nev: &str,
    kep: &RgbImage,
    mas_allapot: &RgbImage,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<(), String> {
    let a = imageops::crop_imm(kep, x, y, szel, mag).to_image();
    let b = imageops::crop_imm(mas_allapot, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&a, &b, KUSZOB)?;
    writeln!(
        std::io::stdout(),
        "RONTAS_KONTROLL: {nev} eltero={}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
        Ok(())
    } else {
        Err(format!("a mérés nem veszi észre a hiányt: {nev}"))
    }
}

#[test]
fn a_csillaggomb_az_infosav_es_a_huzasi_celok_a_picasapy_kepevel_egyeznek() -> Result<(), String> {
    let mut tullepes = Vec::new();
    let mut proba = proba_teljes()?;

    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    let ures_csillag = rajz(&mut proba)?;
    assert_eq!(
        proba.app.global::<KeptalcaAllapot>().get_info(),
        HAROM_KEP_SORA
    );
    let fokusz = minta("fokusz")?;
    for (nev, hely) in [
        ("csillag-ures-gomb", CSILLAG),
        ("csillag-ures-ikon", IKON),
        ("uresalbum-sugo", SUGO),
    ] {
        osszevet(nev, &ures_csillag, &fokusz, hely, &mut tullepes)?;
    }
    // az ikonok szűk kivágása a hiányzó vagy elcsúszott gombot is megfogja
    for (nev, x) in [("forgatas-balra-ikon", 415), ("forgatas-jobbra-ikon", 453)] {
        osszevet(nev, &ures_csillag, &fokusz, (x, 598, 11, 15), &mut tullepes)?;
    }
    osszevet(
        "felso-forgato-sor",
        &ures_csillag,
        &fokusz,
        (362, 595, 115, 22),
        &mut tullepes,
    )?;
    infosav_osszevet(&ures_csillag, &fokusz, &mut tullepes)?;

    proba.kep_kattintas(0, &[])?;
    let csillagozott = HashSet::from([PathBuf::from("album").join("0.jpg")]);
    proba
        .kezelo
        .eredmeny_ki
        .send(Eredmeny::Csillagok {
            kepek: csillagozott,
        })
        .map_err(|hiba| hiba.to_string())?;
    proba.kezelo.utem(&proba.app);
    let teli_csillag = rajz(&mut proba)?;
    let csillagos = minta("csillagos")?;
    for (nev, hely) in [("csillag-teli-gomb", CSILLAG), ("csillag-teli-ikon", IKON)] {
        osszevet(nev, &teli_csillag, &csillagos, hely, &mut tullepes)?;
    }
    elkulonul("teli-helyett-ures-ikon", &ures_csillag, &csillagos, IKON)?;

    let huzas = huzas_kepe(&mut proba, SUGO_PONT)?;
    let huzas_ures = minta("huzas-ures")?;
    osszevet(
        "uresalbum-sugo-huzas",
        &huzas,
        &huzas_ures,
        SUGO,
        &mut tullepes,
    )?;
    elkulonul("kiemeletlen-sugo", &ures_csillag, &huzas_ures, SUGO)?;

    albumlista(&mut proba, 2);
    // gyors gépen a húzás lenyomása és az ugyanoda adott kattintás együtt dupla kattintásnak
    // számítana, és megnyitná a nézőt: a másik kép közben megszakítja a sorozatot
    proba.kep_kattintas(1, &[])?;
    proba.kep_kattintas(0, &[])?;
    let huzas = huzas_kepe(&mut proba, ALBUM_PONT)?;
    osszevet(
        "albumsor-huzas",
        &huzas,
        &minta("huzas-album")?,
        ALBUMSOR,
        &mut tullepes,
    )?;

    assert!(tullepes.is_empty(), "5% fölött:\n{}", tullepes.join("\n"));
    Ok(())
}
