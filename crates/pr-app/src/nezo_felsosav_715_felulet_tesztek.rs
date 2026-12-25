//! A #715 látható változásai a futó PicasaPy képeihez mérve
//! (`referencia/picasapy-szoveg-esc-715`, `tests/szoveg_esc_715_picasapy.py`).

use super::*;
use crate::kepernyokep::picasapy_referencia_fajl;

/// A panel vezérlői a "Felirat átvétele" gombtól a körvonal csúszkájának feliratáig: ezt
/// tölti ki az új kép mentett felirata. A fejléc saját rajzolású ikonja nem tartozik ide.
const LAPOZAS_TERULET: (u32, u32, u32, u32) = (10, 155, 260, 265);
const VIDEO_TERULET: (u32, u32, u32, u32) = (10, 200, 260, 200);

/// A 64-es küszöbnél jobban eltérő képpontok száma a `(x, y, szélesség, magasság)` területen.
fn terulet_eltero(
    kep: &image::RgbImage,
    referencia: &str,
    (x0, y0, szel, mag): (u32, u32, u32, u32),
) -> Result<usize, String> {
    let ut = picasapy_referencia_fajl(referencia)?;
    let minta = image::open(&ut)
        .map_err(|hiba| format!("{}: {hiba}", ut.display()))?
        .into_rgb8();
    let kivagas = image::imageops::crop_imm(kep, x0, y0, szel, mag).to_image();
    let minta_kivagas = image::imageops::crop_imm(&minta, x0, y0, szel, mag).to_image();
    let alap = std::env::temp_dir().join(format!("902-meres-{x0}-{y0}-{szel}x{mag}"));
    let pr_ut = alap.with_extension("pr.png");
    let py_ut = alap.with_extension("py.png");
    kivagas.save(&pr_ut).map_err(|hiba| hiba.to_string())?;
    minta_kivagas
        .save(&py_ut)
        .map_err(|hiba| hiba.to_string())?;
    let elteres = crate::kepernyokep::png_osszevetese(&pr_ut, &py_ut, 64)?;
    assert_eq!(elteres.osszes_pixel, (szel * mag) as usize);
    Ok(elteres.eltero_pixel)
}

/// Kiírja a `FELULETHUSEG:` sort, és a területet 5% fölött elutasítja.
fn merosor(allapot: &str, terulet: (u32, u32, u32, u32), eltero: usize) -> Result<(), String> {
    let (x, y, szel, mag) = terulet;
    let osszes = (szel * mag) as usize;
    std::io::Write::write_all(
        &mut std::io::stdout(),
        format!(
            "FELULETHUSEG: {allapot} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={eltero}/{osszes}\n"
        )
        .as_bytes(),
    )
    .map_err(|hiba| hiba.to_string())?;
    if eltero * 100 > osszes * 5 {
        return Err(format!("{allapot}: eltérés 5% felett: {eltero}/{osszes}"));
    }
    Ok(())
}

#[test]
fn lapozas_utan_a_szoveg_panel_a_picasapy_kepehez_hasonlit() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-meres-lapozas")?;
        let ini_fajl = picasapy_referencia_fajl("picasapy-szoveg-esc-715/lapozas-ini.txt")?;
        let ini_sorok = std::fs::read_to_string(ini_fajl).map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            pad.fotok[1].ut.with_file_name(".picasa.ini"),
            format!("[kep-1.jpg]\n{ini_sorok}"),
        )
        .map_err(|hiba| hiba.to_string())?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        pad.kovetkezo(1)?;
        pad.proba.varj("a mentett felirat az új képen", |proba| {
            proba.app.global::<crate::SzovegAllapot>().get_tartalom() == "Abc"
        })?;
        pad.idofuttatas(std::time::Duration::from_millis(100));
        let kep = pad.proba.rajzol();
        let eltero = terulet_eltero(&kep, "picasapy-szoveg-esc-715/lapozas.png", LAPOZAS_TERULET)?;
        merosor("szoveg-panel-lapozas-utan", LAPOZAS_TERULET, eltero)
    })
}

#[test]
fn videon_a_szoveg_panel_helye_a_picasapyhoz_hasonlit() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("715-meres-video")?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        videokocka_erkezik(&mut pad)?;
        pad.idofuttatas(std::time::Duration::from_millis(100));
        let kep = pad.proba.rajzol();
        let eltero = terulet_eltero(&kep, "picasapy-szoveg-esc-715/video.png", VIDEO_TERULET)?;
        merosor("video-szoveg-eszkoz", VIDEO_TERULET, eltero)
    })
}
