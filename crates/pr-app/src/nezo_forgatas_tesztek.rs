//! A forgatott kép a nézőben (#683): a `rotate=` sor szerint áll, a `flipped=` sor a PicasaPy
//! nézőjéhez hasonlóan nem tükrözi. Az átméretezés és a diavetítés is megtartja az állást.

use super::*;
use crate::DiavetitesAllapot;

#[path = "nezo_forgatas_eszkoz_tesztek.rs"]
mod eszkozok;
#[path = "nezo_forgatas_huseg_tesztek.rs"]
mod huseg;

const PIROS: Rgb<u8> = Rgb([230, 20, 20]);
const ZOLD: Rgb<u8> = Rgb([20, 200, 20]);
const KEK: Rgb<u8> = Rgb([20, 20, 230]);
const SARGA: Rgb<u8> = Rgb([230, 220, 20]);
const SZINEK: [Rgb<u8>; 4] = [PIROS, ZOLD, KEK, SARGA];

/// A képterület az 1000x680-as ablakban: bal, fent, szélesség, magasság.
const TERULET: (u32, u32, u32, u32) = (294, 89, 692, 456);
/// Ugyanez 1920x1200-as ablakban.
const NAGY_TERULET: (u32, u32, u32, u32) = (294, 89, 1612, 976);

/// A negyedek színsorrendje (bal felső, jobb felső, bal alsó, jobb alsó) a lépésszám szerint.
const NEGYEDEK: [[usize; 4]; 4] = [[0, 1, 2, 3], [2, 0, 3, 1], [3, 2, 1, 0], [1, 3, 0, 2]];

/// Négy eltérő színű negyedből álló kép.
fn negyedes(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        SZINEK[usize::from(x >= szel / 2) + 2 * usize::from(y >= mag / 2)]
    })
}

fn szin_sorszama(keppont: &Rgb<u8>) -> Option<usize> {
    SZINEK.iter().position(|szin| {
        szin.0
            .iter()
            .zip(keppont.0)
            .all(|(vart, kapott)| vart.abs_diff(kapott) <= 40)
    })
}

/// A festett fotó befoglaló téglalapja a képterületen: bal, fent, szélesség, magasság.
fn festett(kep: &RgbImage, terulet: (u32, u32, u32, u32)) -> Option<(u32, u32, u32, u32)> {
    let (tx, ty, szel, mag) = terulet;
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for y in ty..ty + mag {
        for x in tx..tx + szel {
            if szin_sorszama(kep.get_pixel(x, y)).is_some() {
                let (x0, y0, x1, y1) = hatar.unwrap_or((x, y, x, y));
                hatar = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
            }
        }
    }
    hatar.map(|(x0, y0, x1, y1)| (x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

/// Az elvárt állás: a látott kép mérete és a négy negyed színe.
fn allas(
    kep: &RgbImage,
    terulet: (u32, u32, u32, u32),
    meret: (u32, u32),
    lepes: usize,
    hol: &str,
) -> Result<(), String> {
    let (x, y, szel, mag) =
        festett(kep, terulet).ok_or_else(|| format!("{hol}: a képterületen nincs fotó"))?;
    if szel.abs_diff(meret.0) > 2 || mag.abs_diff(meret.1) > 2 {
        return Err(format!("{hol}: a méret {:?}, várt: {meret:?}", (szel, mag)));
    }
    let negyed =
        |nx: u32, ny: u32| szin_sorszama(kep.get_pixel(x + szel * nx / 4, y + mag * ny / 4));
    let kapott = [negyed(1, 1), negyed(3, 1), negyed(1, 3), negyed(3, 3)];
    let vart = NEGYEDEK[lepes];
    if kapott != vart.map(Some) {
        return Err(format!("{hol}: a negyedek {kapott:?}, várt: {vart:?}"));
    }
    Ok(())
}

/// Egy mappa a megadott mintából készült képekkel; `sorok[i]` az i. kép ini-szakasza.
fn forgatas_album(
    nev: &str,
    minta: &RgbImage,
    sorok: &[&str],
) -> Result<(crate::kepernyokep::racs_tesztek::TesztMappa, Vec<Foto>), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let mut fotok = Vec::new();
    let mut ini = String::new();
    for (i, sor) in sorok.iter().enumerate() {
        fotok.push(foto_iras(
            &album.join(format!("k{i}.png")),
            minta,
            ImageFormat::Png,
        )?);
        ini.push_str(&format!("[k{i}.png]\r\n{sor}"));
    }
    std::fs::write(album.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    Ok((alap, fotok))
}

/// Megnyitja az `id` képet, és megvárja, amíg a nagy kép szerkeszthető.
fn megnyit(p: &mut Proba, id: usize) -> Result<(), String> {
    p.kezelo.nyiss_nezot(&p.app, id);
    p.varj("nagy kép betöltés", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
            && p.kezelo.szerkeszto.borrow().kep_id() == Some(id)
    })
}

#[test]
fn a_nezo_a_negy_forgatas_szerint_mutatja_a_kepet_683() -> Result<(), String> {
    let (alap, fotok) = forgatas_album(
        "683-negy-forgatas",
        &negyedes(60, 40),
        &[
            "rotate=rotate(0)\r\n",
            "rotate=rotate(1)\r\n",
            "rotate=rotate(2)\r\n",
            "rotate=rotate(3)\r\n",
            // a PicasaPy nézője a `flipped=` sort nem veszi figyelembe
            "rotate=rotate(1)\r\nflipped=flipped(1)\r\n",
        ],
    )?;
    let mut p = Proba::uj(&alap.0.join("album"), &fotok)?;
    for (id, lepes) in [(0, 0), (1, 1), (2, 2), (3, 3), (4, 1)] {
        megnyit(&mut p, id)?;
        // a 60x40-es kép a 692x456-os területen 684x456, elforgatva 304x456
        let meret = if lepes % 2 == 0 {
            (684, 456)
        } else {
            (304, 456)
        };
        allas(&p.rajzol(), TERULET, meret, lepes, &format!("{id}. kép"))?;
    }
    Ok(())
}

#[test]
fn a_forgatott_nezo_felsosavja_es_importalasi_retege_helyes_609() -> Result<(), String> {
    use slint::Model;

    let (alap, fotok) = forgatas_album(
        "609-forgatott-nezo-reteg",
        &negyedes(60, 40),
        &["rotate=rotate(0)\r\n", "rotate=rotate(1)\r\n"],
    )?;
    let mut proba = Proba::uj(&alap.0.join("album"), &fotok)?;
    megnyit(&mut proba, 1)?;
    assert_eq!(proba.app.get_nezo_forgatas(), 1);

    let ablak_szel = proba.ablak.size().width as f32;
    let nav_x = (ablak_szel / 2.0 - 90.0).min(ablak_szel - 505.0).max(138.0);
    for magassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        let filmszalag = proba.app.get_nezo_filmszalag();
        let aktualis = filmszalag
            .row_data(3)
            .ok_or("a középső filmszalagcella hiányzik")?;
        assert_eq!(aktualis.id, 1);
        assert!(aktualis.aktualis);
        let kep = proba.rajzol();
        let menu_y = proba.app.global::<crate::MenuAllapot>().get_magassag() as u32;
        let keret_x = nav_x as u32 + 123 + 3 * 31;
        let keret_y = menu_y + 9;
        assert!(
            (keret_x..keret_x + 28).any(|x| *kep.get_pixel(x, keret_y) == Rgb([0, 158, 255])),
            "{magassag}px magas ablakban a forgatott nézett fotó kék kerete a középső cellán marad",
        );
    }
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 680));
    let _ = proba.rajzol();

    let menu_cimek = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let gyujto = std::rc::Rc::clone(&menu_cimek);
    let menu = proba.app.global::<crate::MenuAllapot>();
    menu.on_megjelent(
        move |panel, sorszam, _szoveg, _bill, _x, _y, _szel, _magas| {
            if panel == -1 {
                gyujto.borrow_mut().push(sorszam);
            }
        },
    );
    menu.set_jelentsen(true);
    let importalas = proba
        .app
        .global::<crate::felulet_generalt::ImportalasAllapot>();
    importalas.set_nyitva(true);
    assert!(importalas.get_nyitva(), "az importálási panel megnyílik");
    let _ = proba.rajzol();
    // a menücímek 1 ms-os időzítővel jelentenek, ehhez az időzítőket is pörgetni kell
    proba.varj(
        "nyitott importálás panel mellett a felső menüsor is kirajzolódik",
        |_| !menu_cimek.borrow().is_empty(),
    )?;
    // a képet a várakozás után vesszük: közben a háttérből még érkezhet bélyegkép
    let import_kepernyo = proba.rajzol();

    proba.app.set_nezo_nyitva(false);
    let nezo_nelkul = proba.rajzol();
    let elteres = crate::kepernyokep::kepek_osszevetese(&import_kepernyo, &nezo_nelkul, 64)?;
    let elteresek: Vec<(u32, u32)> = import_kepernyo
        .enumerate_pixels()
        .filter(|&(x, y, pixel)| pixel != nezo_nelkul.get_pixel(x, y))
        .map(|(x, y, _)| (x, y))
        .collect();
    let tartomany = (
        elteresek.iter().map(|p| p.0).min(),
        elteresek.iter().map(|p| p.0).max(),
        elteresek.iter().map(|p| p.1).min(),
        elteresek.iter().map(|p| p.1).max(),
    );
    assert_eq!(
        elteres.eltero_pixel, 0,
        "importáláskor a néző rétege nem rajzolhat a panel fölé (x/y tartomány: {tartomany:?})",
    );
    Ok(())
}

#[test]
fn a_kovetkezo_kep_elonezete_nem_orokli_a_forgatast_683() -> Result<(), String> {
    let (alap, fotok) = forgatas_album(
        "683-elonezet",
        &negyedes(60, 40),
        &["rotate=rotate(1)\r\n", ""],
    )?;
    let mut p = Proba::uj(&alap.0.join("album"), &fotok)?;
    megnyit(&mut p, 0)?;
    assert_eq!(p.app.get_nezo_forgatas(), 1);
    p.kezelo.nyiss_nezot(&p.app, 1);
    // a rácsbélyeg már forgatva érkezik: az előnézetet nem szabad még egyszer forgatni
    assert_eq!(p.app.get_nezo_forgatas(), 0);
    Ok(())
}

#[test]
fn az_atmeretezes_es_az_ini_valtozasa_utan_is_jo_az_allas_683() -> Result<(), String> {
    let (alap, fotok) = forgatas_album(
        "683-atmeretez",
        &negyedes(1600, 2400),
        &["rotate=rotate(1)\r\n"],
    )?;
    let ini = alap.0.join("album").join(".picasa.ini");
    let mut p = Proba::uj(&alap.0.join("album"), &fotok)?;
    megnyit(&mut p, 0)?;
    allas(&p.rajzol(), TERULET, (684, 456), 1, "indulás")?;

    p.ablak.set_size(PhysicalSize::new(1920, 1200));
    // a forrás a cserélt oldalú dobozba dekódolódik: 976x1464, nem 651x976
    p.varj("nagyobb dekódolás", |p| {
        p.kezelo
            .szerkeszto
            .borrow()
            .eredeti()
            .is_some_and(|kep| kep.height() >= 1400)
    })?;
    allas(&p.rajzol(), NAGY_TERULET, (1464, 976), 1, "nagy ablak")?;

    std::fs::write(&ini, "[k0.png]\r\nrotate=rotate(2)\r\n").map_err(|h| h.to_string())?;
    p.varj("az ini új állása", |p| {
        allas(&p.rajzol(), NAGY_TERULET, (651, 976), 2, "új állás").is_ok()
    })
}

/// A vetített dia négy negyedének ellenőrzése.
fn dia_allasa(p: &Proba, lepes: usize) -> Result<(), String> {
    let kep = p
        .app
        .global::<DiavetitesAllapot>()
        .get_kep()
        .to_rgb8()
        .ok_or("a diának nincs képpontja")?;
    let (szel, mag) = (kep.width(), kep.height());
    let negyed = |nx: u32, ny: u32| {
        let pont = kep.as_slice()[(mag * ny / 4 * szel + szel * nx / 4) as usize];
        szin_sorszama(&Rgb([pont.r, pont.g, pont.b]))
    };
    let kapott = [negyed(1, 1), negyed(3, 1), negyed(1, 3), negyed(3, 3)];
    if kapott != NEGYEDEK[lepes].map(Some) {
        return Err(format!("a dia negyedei {kapott:?}, lépés: {lepes}"));
    }
    Ok(())
}

#[test]
fn a_diavetites_a_forgatott_allassal_indul_683() -> Result<(), String> {
    let (alap, fotok) = forgatas_album(
        "683-diavetites",
        &negyedes(600, 400),
        &["rotate=rotate(1)\r\n"],
    )?;
    let mut p = Proba::uj(&alap.0.join("album"), &fotok)?;
    megnyit(&mut p, 0)?;
    p.app.global::<DiavetitesAllapot>().invoke_indits();
    p.varj("a dia dekódolása", |p| {
        let meret = p.app.global::<DiavetitesAllapot>().get_kep().size();
        (meret.width, meret.height) == (400, 600)
    })?;
    dia_allasa(&p, 1)?;
    // a kézi forgatás az ini forgatásához adódik
    p.app.global::<DiavetitesAllapot>().invoke_forgatas(1);
    p.varj("a kézi forgatás", |p| {
        let meret = p.app.global::<DiavetitesAllapot>().get_kep().size();
        (meret.width, meret.height) == (600, 400)
    })?;
    dia_allasa(&p, 2)
}

#[test]
fn a_forgatott_vagott_kep_mentese_a_nezoben_latott_reszletet_es_feliratot_adja_886(
) -> Result<(), String> {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};

    let mut blokk = SzovegBlokk::uj("III".to_owned(), 0.15, 0.25);
    blokk.meret = 0.22;
    blokk.kitolto_argb = 0xffff_ffff;
    blokk.korvonal_argb = 0xff00_0000;
    blokk.korvonal_vastagsag = 1.0;
    let felirat = format!("text={}\r\ntextactive=1\r\n", sorosit(&[blokk]));

    let (alap, fotok) = forgatas_album(
        "886-nezo-mentes",
        &negyedes(640, 384),
        &[
            "rotate=rotate(1)\r\nfilters=crop64=1,100020007000a000;\r\ncrop=rect64(100020007000a000)\r\n",
            "rotate=rotate(3)\r\nfilters=crop64=1,60003000e000b000;\r\ncrop=rect64(60003000e000b000)\r\n",
            &format!(
                "rotate=rotate(1)\r\nfilters=crop64=1,100020007000a000;\r\ncrop=rect64(100020007000a000)\r\n{felirat}"
            ),
            &format!(
                "rotate=rotate(3)\r\nfilters=crop64=1,60003000e000b000;\r\ncrop=rect64(60003000e000b000)\r\n{felirat}"
            ),
        ],
    )?;

    let mut p = Proba::uj(&alap.0.join("album"), &fotok)?;
    for (id, van_felirat) in [(0, false), (1, false), (2, true), (3, true)] {
        megnyit(&mut p, id)?;
        if van_felirat {
            p.varj("a mentett felirat kirajzolódik a nézőben", |p| {
                let ablak = p.rajzol();
                let Some((x, y, szel, mag)) = festett(&ablak, TERULET) else {
                    return false;
                };
                image::imageops::crop_imm(&ablak, x, y, szel, mag)
                    .to_image()
                    .pixels()
                    .any(|px| px.0[0] > 235 && px.0[1] > 235 && px.0[2] > 235)
            })?;
        }
        let ablak = p.rajzol();
        let (x, y, szel, mag) =
            festett(&ablak, TERULET).ok_or_else(|| format!("{id}: nincs kép a nézőben"))?;
        let nezo_kep = image::imageops::crop_imm(&ablak, x, y, szel, mag).to_image();

        let masolat_ut = crate::mentes_masolat::masolat_mentese(&fotok[id].ut, None)
            .map_err(|h| format!("{id}: mentés hiba: {h:?}"))?;
        let mentett_nyers = image::open(&masolat_ut)
            .map_err(|h| h.to_string())?
            .into_rgb8();
        let mentett_illesztve =
            crate::nezo_kijelzo::elkeszit(&mentett_nyers, (TERULET.2, TERULET.3));
        assert_eq!(
            mentett_illesztve.dimensions(),
            nezo_kep.dimensions(),
            "{id}: a mentett másolat mérete eltér a nézőtől"
        );
        let elteres = kepek_osszevetese(&mentett_illesztve, &nezo_kep, 64)?;
        assert!(
            elteres.eltero_arany() <= 0.05,
            "{id}: a mentett másolat eltér a nézőben látott képtől: {elteres:?}"
        );
    }
    Ok(())
}
