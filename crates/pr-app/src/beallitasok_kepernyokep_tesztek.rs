//! A Beállítások ablak Általános fülének felülethűség-mérése a PicasaPy képéhez (#874).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{imageops, RgbImage};
use slint::{ComponentHandle, Rgb8Pixel};

use super::{
    elokeszit_ablakot, kepek_osszevetese, picasapy_referencia_fajl, rajzol_pufferbe,
    surgos_belyegkepeket_tolt, KepernyokepCel,
};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::menusor_felulet::{vegrehajt, Parancs};

struct MunkaMappa(PathBuf);

impl MunkaMappa {
    fn uj() -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let s = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-beallitasok-kep-{}-{s}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for MunkaMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn puffer_rgb8(szel: u32, mag: u32, puffer: &[Rgb8Pixel]) -> Result<RgbImage, String> {
    let bajtok: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(szel, mag, bajtok)
        .ok_or_else(|| "a kirajzolt puffer mérete eltér".to_owned())
}

fn merj_fulsav(ref_kep: &RgbImage, sajat: &RgbImage) -> Result<Option<String>, String> {
    let (x, y, szel, mag) = (12, 12, 656, 21);
    let r = imageops::crop_imm(ref_kep, x, y, szel, mag).to_image();
    let s = imageops::crop_imm(sajat, x, y, szel, mag).to_image();
    let nyers = kepek_osszevetese(&r, &s, 64)?;
    let (eltero, osszes) = super::oldalsav_olvasatlan_tesztek::ketiranyu_kepek(&s, &r)?;
    let nyers_sor = format!(
        "FELULETHUSEG-NYERS: beallitasok_fulsav terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        nyers.eltero_pixel, nyers.osszes_pixel
    );
    let sor = format!(
        "FELULETHUSEG: beallitasok_fulsav terulet={x},{y},{szel}x{mag} kuszob=64 eltero={eltero}/{osszes}\n"
    );
    let mut ki = std::io::stdout();
    ki.write_all(nyers_sor.as_bytes())
        .map_err(|h| h.to_string())?;
    ki.write_all(sor.as_bytes()).map_err(|h| h.to_string())?;
    let arany = eltero as f64 / osszes as f64;
    Ok((arany > 0.05).then(|| {
        format!(
            "túl nagy felületi eltérés (fulsav): {:.2}% ({eltero}/{osszes})",
            arany * 100.0
        )
    }))
}

fn merj_terulet(
    ref_kep: &RgbImage,
    sajat: &RgbImage,
    nev: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<Option<String>, String> {
    let elteres = kepek_osszevetese(
        &imageops::crop_imm(ref_kep, x, y, szel, mag).to_image(),
        &imageops::crop_imm(sajat, x, y, szel, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: beallitasok_{nev} terulet={x},{y},{}x{} kuszob=64 eltero={}/{}\n",
        elteres.szelesseg, elteres.magassag, elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    Ok((!elteres.egyezik(0.05)).then(|| {
        format!(
            "túl nagy felületi eltérés ({nev}): {:.2}% ({}/{})",
            elteres.eltero_arany() * 100.0,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
    }))
}

#[test]
fn a_beallitasok_altalanos_fule_felulethu_a_picasapyhoz() -> Result<(), String> {
    let munka = MunkaMappa::uj()?;
    let gyorstar = munka.0.join("gyorstar");
    let keptar = munka.0.join("Minta");
    let album = keptar.join("Kepek");
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::create_dir_all(&album).map_err(|h| h.to_string())?;
    let minta = picasapy_referencia_fajl("picasapy-dedup/meres.txt")?
        .parent()
        .ok_or("hiányzó referencia szülőmappa")?
        .join("minta");
    for fajl in ["a1.jpg", "b1.jpg", "c1.jpg"] {
        if minta.join(fajl).is_file() {
            fs::copy(minta.join(fajl), album.join(fajl)).map_err(|h| h.to_string())?;
        }
    }

    let cel = KepernyokepCel {
        gyoker: keptar,
        gyorstar: gyorstar.clone(),
        kimenet: munka.0.join("ki.png"),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_owned(),
    };
    let mut all = elokeszit_ablakot(&cel, false)?;
    if all.kezelo.mappak_szama() > 0 {
        all.kezelo.valassz_mappat(&all.app, 0);
    }
    surgos_belyegkepeket_tolt(
        &all.ablak,
        &all.app,
        &mut all.kezelo,
        &all.munkak,
        &gyorstar,
        cel.szelesseg,
        cel.magassag,
    );
    vegrehajt(&all.app, Parancs::Beallitasok, &|| {});
    all.app
        .global::<BeallitasokAllapot>()
        .set_p_import_cel("/tmp".into());
    all.kezelo.utem(&all.app);
    slint::platform::update_timers_and_animations();
    let _ = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
    let puffer = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
    let teljes = puffer_rgb8(cel.szelesseg, cel.magassag, &puffer)?;

    // A 680x488 panel 28 képpontos címsora alatti 680x460 tartalom
    let tx = (cel.szelesseg - 680) / 2;
    let ty = (cel.magassag - 488) / 2 + 28;
    let sajat = imageops::crop_imm(&teljes, tx, ty, 680, 460).to_image();

    let ref_ut = picasapy_referencia_fajl("picasapy-beallitasok/options-general.png")?;
    let ref_kep = image::open(&ref_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ref_ut.display()))?
        .into_rgb8();

    let mut hibak: Vec<String> = [
        ("teljes", (0, 0, 680, 460)),
        ("kezelofelulet", (12, 49, 656, 72)),
        ("fajlok", (12, 123, 656, 96)),
        ("frissites", (12, 227, 656, 46)),
        ("nyelv", (12, 273, 656, 32)),
        ("import_cel", (12, 305, 656, 32)),
        ("gombok", (565, 419, 103, 29)),
    ]
    .into_iter()
    .filter_map(|(nev, terulet)| merj_terulet(&ref_kep, &sajat, nev, terulet).transpose())
    .collect::<Result<Vec<_>, _>>()?;
    if let Some(hiba) = merj_fulsav(&ref_kep, &sajat)? {
        hibak.push(hiba);
    }
    if !hibak.is_empty() {
        return Err(hibak.join("; "));
    }
    Ok(())
}
