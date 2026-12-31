//! A #943 felülethűségi mérése: a Szerkesztés menü három tétele engedélyezett és
//! szürke állapotban, valamint a tájékoztató ablak, a futó PicasaPy azonos
//! állapotú képéhez (`referencia/picasapy-effektus-masolas`).

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use slint::platform::Key;
use slint::{ComponentHandle, Model, Rgb8Pixel};

use super::{
    belyeg, felulettel, minden_szurke, utemek, van_masolat, van_visszavonas, var, Eredmeny,
};
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::EffektusVagolapAllapot;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl, png_osszevetese};
use crate::menusor_felulet::tesztek::sajat::elsimitott_betuszel;
use crate::MenuAllapot;

const KESZLET: &str = "picasapy-effektus-masolas";
const SZELES: u32 = 1000;
const MAGAS: u32 = 680;
const SOROK: [&str; 3] = [
    "menuEditUndoPasteAllEffects",
    "menuEditCopyEffects",
    "menuEditPasteEffects",
];

/// A menüsor háttere, tintája és a letiltott felirat szürkéje.
const FEHER: [u8; 3] = [0xff, 0xff, 0xff];
const TINTA: [u8; 3] = [0x1c, 0x1b, 0x19];
const SZURKE: [u8; 3] = [0x7a, 0x77, 0x6f];
/// A tömör betűképpont ennyin belül van a tinta színétől.
const MAG_TURES: u8 = 24;
/// Egy menüfelirat legalább ennyi tömör betűképpontot ad.
const MAG_LEGALABB: usize = 15;
/// Egy sorból legfeljebb ennyi betűszél-képpont maradhat ki (a leghosszabb feliratnál 700 körül).
const MASZK_FELSO: usize = 900;

/// x, y, szélesség, magasság ablakkoordinátában.
type Teglalap = (u32, u32, u32, u32);

fn referencia(fajl: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("{KESZLET}/{fajl}"))
}

/// A PicasaPy-ban mért téglalap a `geometria.txt` nevezett sorából.
fn picasapy_teglalap(nev: &str) -> Result<Teglalap, String> {
    let szoveg =
        fs::read_to_string(referencia("geometria.txt")?).map_err(|hiba| hiba.to_string())?;
    let szamok: Vec<u32> = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix(nev)?.strip_prefix(' '))
        .ok_or_else(|| format!("nincs {nev} a geometria.txt-ben"))?
        .split_whitespace()
        .filter_map(|szam| szam.parse().ok())
        .collect();
    match szamok[..] {
        [x, y, szeles, magas] => Ok((x, y, szeles, magas)),
        _ => Err(format!("hibás geometria: {nev}")),
    }
}

fn rajz(proba: &Proba) -> Result<image::RgbImage, String> {
    proba.menut_rajzol();
    proba.ablak.request_redraw();
    let mut puffer = vec![Rgb8Pixel::default(); (SZELES * MAGAS) as usize];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, SZELES as usize);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(SZELES, MAGAS, nyers).ok_or_else(|| "hibás képméret".to_string())
}

/// A Szerkesztés menüt a címére kattintva nyitja, és a három tétel rajzolt helyét adja.
fn szerkesztes_menu(proba: &mut Proba) -> Result<[Teglalap; 3], String> {
    proba.menut_rajzol();
    let cim_sor = proba
        .app
        .global::<MenuAllapot>()
        .get_cimek()
        .iter()
        .position(|cim| cim.azonosito == "menuEdit")
        .ok_or("nincs Szerkesztés főmenü")?;
    let cim = proba
        .menupontok
        .borrow()
        .iter()
        .rfind(|(panel, sor, ..)| *panel == -1 && *sor == cim_sor as i32)
        .copied()
        .ok_or("nem rajzolódott ki a Szerkesztés főmenü")?;
    proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    proba.kattint(cim.2 + cim.4 / 2.0, cim.3 + cim.5 / 2.0, &[]);
    proba.menut_rajzol();
    let menu = proba.app.global::<MenuAllapot>();
    let panel = menu.get_cimek().row_data(cim_sor).ok_or("nincs cím")?.panel;
    let tetelek = menu
        .get_panelek()
        .row_data(panel as usize)
        .ok_or("nincs menüpanel")?
        .tetelek;
    let mut helyek = [(0, 0, 0, 0); 3];
    for (hely, azonosito) in helyek.iter_mut().zip(SOROK) {
        let sor = tetelek
            .iter()
            .position(|tetel| tetel.azonosito == azonosito)
            .ok_or_else(|| format!("nincs {azonosito} tétel"))?;
        let (_, _, x, y, szeles, magas) = proba
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel && *s == sor as i32)
            .copied()
            .ok_or_else(|| format!("nem rajzolódott ki: {azonosito}"))?;
        *hely = (
            x.round() as u32,
            y.round() as u32,
            szeles.round() as u32,
            magas.round() as u32,
        );
    }
    Ok(helyek)
}

/// A két kép azonos téglalapjának eltérő képpontjai 64-es küszöbön.
fn kulonbseg(
    nev: &str,
    sajat: &image::RgbImage,
    minta: &image::RgbImage,
    (x, y, szeles, magas): Teglalap,
) -> Result<(usize, usize), String> {
    let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.tmp/effektus-943");
    fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let kivagas = |kep: &image::RgbImage, fajta: &str| {
        let ut = mappa.join(format!("{nev}-{fajta}.png"));
        image::imageops::crop_imm(kep, x, y, szeles, magas)
            .to_image()
            .save(&ut)
            .map(|()| ut)
            .map_err(|hiba| hiba.to_string())
    };
    let elteres = png_osszevetese(
        &kivagas(sajat, "picarust")?,
        &kivagas(minta, "picasapy")?,
        64,
    )?;
    Ok((elteres.eltero_pixel, elteres.osszes_pixel))
}

fn kiir(sor: String) -> Eredmeny {
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

fn minta_kep(fajl: &str) -> Result<image::RgbImage, String> {
    Ok(image::open(referencia(fajl)?)
        .map_err(|hiba| format!("{fajl}: {hiba}"))?
        .into_rgb8())
}

fn kozel(pont: &image::Rgb<u8>, szin: [u8; 3], tures: u8) -> bool {
    pont.0.iter().zip(szin).all(|(a, b)| a.abs_diff(b) <= tures)
}

/// Eltérés 64-es küszöbön. A Slint és a Qt élsimítása közti betűszél-képpont a
/// menüsor próbáiban bevett maszkkal marad ki. Adja: (eltérő, maszkolt).
fn maszkolt_kulonbseg(
    picarust: &image::RgbImage,
    picasapy: &image::RgbImage,
) -> Result<(usize, usize), String> {
    let pont = |p: &image::Rgb<u8>| Rgb8Pixel::new(p.0[0], p.0[1], p.0[2]);
    let mut maszkolt_kep = picarust.clone();
    let mut maszkolt = 0;
    for (cel, minta) in maszkolt_kep.pixels_mut().zip(picasapy.pixels()) {
        if !kozel(cel, minta.0, 64) && elsimitott_betuszel(pont(cel), pont(minta), FEHER, TINTA) {
            *cel = *minta;
            maszkolt += 1;
        }
    }
    let elteres = kepek_osszevetese(&maszkolt_kep, picasapy, 64)?;
    Ok((elteres.eltero_pixel, maszkolt))
}

/// Egy menüállapot három tétele a PicasaPy képéhez. A maszk a betűszélt hagyja ki,
/// ezért a felirat meglétét és színét a tömör betűképpontok külön bizonyítják.
fn menu_meres(proba: &mut Proba, engedelyezett: bool, minta_fajl: &str) -> Eredmeny {
    let allapot = if engedelyezett { "elo" } else { "szurke" };
    let helyek = szerkesztes_menu(proba)?;
    let kep = rajz(proba)?;
    let minta = minta_kep(minta_fajl)?;
    for (azonosito, hely) in SOROK.into_iter().zip(helyek) {
        let picasapy = picasapy_teglalap(azonosito)?;
        // a sor helye és magassága egyezik; a panel a Slint egész képpontra kerekített
        // betűszélessége miatt 5 px-szel szélesebb (a leghosszabb felirat adja), a
        // felirat a PicasaPy során belül van, ezért a mérés ott történik
        assert_eq!(
            (hely.0, hely.1, hely.3),
            (picasapy.0, picasapy.1, picasapy.3),
            "{allapot}: {azonosito} helye"
        );
        assert!(
            hely.2.abs_diff(picasapy.2) <= 5,
            "{allapot}: {azonosito} szélessége {} a PicasaPy {} helyett",
            hely.2,
            picasapy.2
        );
        let nev = format!("{allapot}-{azonosito}");
        let (x, y, szeles, magas) = picasapy;
        let resz = |forras: &image::RgbImage| {
            image::imageops::crop_imm(forras, x, y, szeles, magas).to_image()
        };
        let sajat = resz(&kep);
        let (eltero, maszkolt) = maszkolt_kulonbseg(&sajat, &resz(&minta))?;
        let tomor = |szin| sajat.pixels().filter(|p| kozel(p, szin, MAG_TURES)).count();
        let (tinta, szurke) = (tomor(TINTA), tomor(SZURKE));
        let osszes = sajat.pixels().len();
        kiir(format!(
            "MENUSZELESSEG: {nev} picarust={} picasapy={szeles}\n\
             FELULETHUSEG: {nev} terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={eltero}/{osszes} maszkolt_pixel={maszkolt} maszk_nelkul={}\n\
             TOMOR: {nev} tinta={tinta} szurke={szurke}\n",
            hely.2,
            eltero + maszkolt
        ))?;
        assert!(eltero * 100 <= osszes, "{nev}: 1% fölötti eltérés");
        assert!(maszkolt <= MASZK_FELSO, "{nev}: túl sok maszkolt képpont");
        if engedelyezett {
            assert!(tinta >= MAG_LEGALABB, "{nev}: nincs fekete felirat");
        } else {
            assert_eq!(tinta, 0, "{nev}: a letiltott felirat fekete");
            assert!(szurke >= MAG_LEGALABB, "{nev}: nincs szürke felirat");
        }
    }
    Ok(())
}

#[test]
fn a_szerkesztes_menu_harom_tetele_szurkekent_a_picasapy_kepe() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("effektus-kep-szurke")?;
    for azonosito in SOROK {
        assert!(!crate::menusor_felulet::elerheto(&proba.app, azonosito));
    }
    menu_meres(&mut proba, false, "picasapy-menu-szurke.png")
}

#[test]
fn a_szerkesztes_menu_harom_tetele_engedelyezetten_a_picasapy_kepe() -> Eredmeny {
    let (mut proba, tar, _mappa, _orzo) = felulettel("effektus-kep-elo")?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        &tar.gyoker.join("gyorstar"),
    );
    var(&mut proba, "bélyegképek", |p| {
        (0..5).all(|i| belyeg(p, i).is_some())
    })?;
    assert!((1..3).all(|i| belyeg(&proba, i).is_some_and(|kep| !minden_szurke(&kep))));
    proba.kep_kattintas(0, &[])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    var(&mut proba, "másolás", |_| van_masolat())?;
    proba.kep_kattintas(1, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditPasteEffects")?;
    var(&mut proba, "beillesztés", |_| van_visszavonas())?;
    // a rács bélyegképei azonnal az új (fekete-fehér) lánccal rajzolódnak
    var(&mut proba, "fekete-fehér bélyegképek", |p| {
        (1..3).all(|i| belyeg(p, i).is_some_and(|kep| minden_szurke(&kep)))
    })?;
    utemek(&mut proba, 4);
    for azonosito in SOROK {
        assert!(crate::menusor_felulet::elerheto(&proba.app, azonosito));
    }
    menu_meres(&mut proba, true, "picasapy-menu-elo.png")
}

/// Az ablak üzenetének egy sora az ablak saját koordinátáiban (17 képpontos sorköz).
fn szovegsor(sor: u32) -> std::ops::Range<u32> {
    36 + sor * 17..53 + sor * 17
}

/// Az üzenet két lehetséges sorában a sötét képpontok száma a PicasaPy fele és kétszerese közt van.
fn szovegsorok_egyeznek(sajat: &image::RgbImage, minta: &image::RgbImage) -> Eredmeny {
    let sotet = |kep: &image::RgbImage, sor: u32| {
        kep.enumerate_pixels()
            .filter(|(x, y, pont)| {
                (50..366).contains(x)
                    && szovegsor(sor).contains(y)
                    && pont.0.iter().all(|c| *c < 128)
            })
            .count()
    };
    for sor in 0..2 {
        let (mienk, picasapy) = (sotet(sajat, sor), sotet(minta, sor));
        if mienk * 2 < picasapy || mienk > picasapy * 2 {
            return Err(format!(
                "{sor}. szövegsor: {mienk}, a PicasaPy-ban {picasapy}"
            ));
        }
    }
    Ok(())
}

#[test]
fn a_tajekoztato_ablak_a_picasapy_kepe() -> Eredmeny {
    let (mut proba, _tar, _mappa, _orzo) = felulettel("effektus-kep-ablak")?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    proba.menupont_kattintas("menuEdit", "menuEditCopyEffects")?;
    utemek(&mut proba, 4);
    assert!(proba.app.global::<EffektusVagolapAllapot>().get_nyitva());
    let kep = rajz(&proba)?;
    let (x, y, szeles, magas) = picasapy_teglalap("info-ablak")?;
    let sajat = image::imageops::crop_imm(&kep, x, y, szeles, magas).to_image();
    let (eltero, osszes) = kulonbseg(
        "info-ablak",
        &sajat,
        &minta_kep("picasapy-info-ablak.png")?,
        (0, 0, szeles, magas),
    )?;
    kiir(format!(
        "FELULETHUSEG: info-ablak terulet={x},{y},{szeles}x{magas} kuszob=64 eltero={eltero}/{osszes}\n"
    ))?;
    assert!(eltero * 20 <= osszes, "info-ablak: 5% fölötti eltérés");
    // a teljes ablak 5%-ába egy hiányzó szövegsor is beleférne: a sorokat külön mérjük, és az
    // ellenpróba igazolja, hogy a kitakart sor fennakad
    let minta = minta_kep("picasapy-info-ablak.png")?;
    szovegsorok_egyeznek(&sajat, &minta)?;
    let sorok = proba.app.global::<EffektusVagolapAllapot>().get_sorok();
    for sor in 0..sorok.row_count() as u32 {
        let mut csonka = sajat.clone();
        for (_, _, pont) in csonka
            .enumerate_pixels_mut()
            .filter(|(x, y, _)| (50..366).contains(x) && szovegsor(sor).contains(y))
        {
            *pont = image::Rgb([0xea, 0xea, 0xea]);
        }
        assert!(
            szovegsorok_egyeznek(&csonka, &minta).is_err(),
            "a hiányzó {sor}. szövegsor nem akad fenn"
        );
    }
    Ok(())
}
