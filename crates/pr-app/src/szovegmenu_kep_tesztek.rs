//! A szövegmező jobb gombos menüjének képmérése a PicasaPy-val szemben (#516): a keresőmező
//! nyitott menüje a beírt `almafa` szövegnél, kijelöléssel (az első négy karakter) és
//! kijelölés nélkül. A PicasaPy-oldalt a `tests/szovegmenu_kep_picasapy.py` készíti a
//! `referencia/picasapy-szovegmenu/` mappába; a hiányzó referencia bukás, nem kihagyás.
//!
//! A PicaRust-oldal a menüsor próbapadja: valódi egér- és billentyűesemények, a kirajzolt puffer
//! kivágása. A kivágás bal felső sarkát a menü első sora adja (egy képpontos keret kívül), a
//! mérete a PicasaPy-képé, ezért a méretkülönbség is eltérésként számít.
//!
//! Az összevetés a többi felületi méréssel azonos: egy képpont akkor eltérő, ha a másik kép
//! 3x3-as környezetében nincs olyan, amelynek minden csatornája legfeljebb 64-gyel tér el.
//! A két irány uniója számít, a nevező a terület képpontszáma, a korlát 5%.
//!
//! Ismert eltérés, amely a mérésben marad: a PicasaPy a Beillesztést üres vágólapnál szürkén
//! rajzolja, a PicaRust-ban mindig engedélyezett (a Slint nem ad vágólap-lekérdezést).

use std::io::Write;

use image::{imageops, RgbImage};
use slint::Rgb8Pixel;

use super::super::probapad::{Rajzolt, SZELES};
use super::{Szoveg, KERESO_MEZO, KIVUL};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

/// A mezőbe gépelt szöveg, a PicasaPy-mérővel azonos.
const SZOVEG: &str = "almafa";
/// A kijelölt karakterek száma (Home, majd négyszer Shift+Jobbra).
const KIJELOLT: usize = 4;
/// A csatornánkénti eltérés küszöbe, a többi képösszevetéssel azonosan.
const KUSZOB: u8 = 64;
/// A megengedett eltérő képpontok aránya százalékban.
const HATAR_SZAZALEK: usize = 5;
/// A menüpanel 1 képpontos keretének színe (`menusor.slint`, a PicasaPy-képen is ez).
const KERET: [u8; 3] = [0xa7, 0xa7, 0xa7];
/// A PicasaPy-készlet mappája a `referencia/` alatt.
const KESZLET: &str = "picasapy-szovegmenu";

fn kiir(sor: &str) -> Result<(), String> {
    // közvetlenül a stdoutra: a libtest a `println!` kimenetét eldobja
    writeln!(std::io::stdout().lock(), "{sor}").map_err(|hiba| hiba.to_string())
}

fn puffer_kepe(puffer: &[Rgb8Pixel]) -> Result<RgbImage, String> {
    let magassag = u32::try_from(puffer.len() / SZELES).map_err(|hiba| hiba.to_string())?;
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(SZELES as u32, magassag, nyers)
        .ok_or_else(|| "a puffer mérete nem egyezik a kép méretével".to_string())
}

fn referencia(allapot: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/picasapy-{allapot}-menu.png"))?;
    Ok(image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

/// A panel bal felső sarka az ablakban: az első sor a keret belső szélén kezdődik.
fn panel_sarok(sorok: &[Rajzolt]) -> Result<(u32, u32), String> {
    let elso = sorok.first().ok_or("a menünek nincs sora")?;
    let keret_elott = |ertek: f32| {
        (ertek.round() as u32)
            .checked_sub(1)
            .ok_or_else(|| format!("a menü az ablakon kívül kezdődik: {ertek}"))
    };
    Ok((keret_elott(elso.x)?, keret_elott(elso.y)?))
}

/// Igaz, ha a `kep` `(x, y)` képpontjához a `cel` 3x3-as környezetében van elég közeli szín.
fn szomszedsagban_egyezik(kep: &RgbImage, cel: &RgbImage, x: u32, y: u32) -> bool {
    let pont = kep.get_pixel(x, y).0;
    let (szelesseg, magassag) = cel.dimensions();
    (y.saturating_sub(1)..=(y + 1).min(magassag - 1)).any(|cel_y| {
        (x.saturating_sub(1)..=(x + 1).min(szelesseg - 1)).any(|cel_x| {
            let cel_pont = cel.get_pixel(cel_x, cel_y).0;
            pont.iter()
                .zip(cel_pont)
                .all(|(a, b)| a.abs_diff(b) <= KUSZOB)
        })
    })
}

/// A két azonos méretű kép eltérő képpontjainak száma a 3x3-as szabály szerint (mindkét irány
/// uniója) és az összes képpont száma.
fn elteres(rust: &RgbImage, py: &RgbImage) -> Result<(usize, usize), String> {
    if rust.dimensions() != py.dimensions() {
        return Err(format!(
            "eltérő méret: {:?} != {:?}",
            rust.dimensions(),
            py.dimensions()
        ));
    }
    let (szelesseg, magassag) = py.dimensions();
    let eltero = (0..magassag)
        .flat_map(|y| (0..szelesseg).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            !szomszedsagban_egyezik(rust, py, x, y) || !szomszedsagban_egyezik(py, rust, x, y)
        })
        .count();
    Ok((eltero, szelesseg as usize * magassag as usize))
}

/// A PicaRust nyitott menüje a keresőmezőn; a visszaadott kép a teljes ablak, a sarok a panelé.
fn picarust_kep(kijelolessel: bool) -> Result<(RgbImage, (u32, u32)), String> {
    let szoveg = Szoveg::uj()?;
    szoveg.kereso_kitoltese(SZOVEG);
    szoveg.billentyu("End")?;
    if kijelolessel {
        szoveg.elejet_kijelol(KIJELOLT)?;
    }
    let sorok = szoveg.menut_nyit(KERESO_MEZO)?;
    // a mutató a menün kívülre: a PicasaPy-képen sincs kiemelt sor
    szoveg.proba.mutat(KIVUL.0, KIVUL.1);
    let kep = puffer_kepe(&szoveg.proba.rajz())?;
    Ok((kep, panel_sarok(&sorok)?))
}

fn allapot_merese(allapot: &str, kijelolessel: bool) -> Result<(), String> {
    let py = referencia(allapot)?;
    let (rust, (x, y)) = picarust_kep(kijelolessel)?;
    let (szelesseg, magassag) = py.dimensions();
    if x + szelesseg > rust.width() || y + magassag > rust.height() {
        return Err(format!(
            "a kivágás ({x}, {y}, {szelesseg}x{magassag}) kilóg a {}x{} képből",
            rust.width(),
            rust.height()
        ));
    }
    let kivagas = imageops::crop_imm(&rust, x, y, szelesseg, magassag).to_image();
    if kivagas.get_pixel(0, 0).0 != KERET {
        return Err(format!(
            "a menü sarka a ({x}, {y}) pontban nem keret: {:?}",
            kivagas.get_pixel(0, 0).0
        ));
    }

    let (eltero, osszes) = elteres(&kivagas, &py)?;
    let pixelenkenti = kepek_osszevetese(&kivagas, &py, KUSZOB)?;
    let terulet = format!("terulet={x},{y},{szelesseg}x{magassag} kuszob={KUSZOB}");
    kiir(&format!(
        "FELULETHUSEG: {allapot} {terulet} eltero={eltero}/{osszes}"
    ))?;
    // nincs maszk, ezért a maszkolatlan érték azonos a fentivel
    kiir(&format!(
        "FELULETHUSEG-NYERS: {allapot} {terulet} eltero={eltero}/{osszes} maszkolt_pixel=0"
    ))?;
    kiir(&format!(
        "FELULETHUSEG-PIXEL: {allapot} kuszob={KUSZOB} eltero={}/{} (képpontonként, 3x3 nélkül)",
        pixelenkenti.eltero_pixel, pixelenkenti.osszes_pixel
    ))?;

    assert!(
        szelesseg >= 4 && magassag >= 4,
        "a terület nem fedi a tartalmat"
    );
    assert!(
        eltero * 100 <= osszes * HATAR_SZAZALEK,
        "a szövegmenü ({allapot}) eltérése az {HATAR_SZAZALEK}% fölé nőtt: {eltero}/{osszes}"
    );
    Ok(())
}

#[test]
fn a_kijelolt_szovegu_keresomezo_menuje_a_picasapy_kepehez_hasonlit() -> Result<(), String> {
    allapot_merese("kijelolessel", true)
}

#[test]
fn a_kijeloles_nelkuli_keresomezo_menuje_a_picasapy_kepehez_hasonlit() -> Result<(), String> {
    allapot_merese("kijeloles-nelkul", false)
}
