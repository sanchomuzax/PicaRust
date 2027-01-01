//! A Beállítások ablak Általános fülének felülethűség-mérése a PicasaPy képéhez (#874).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{imageops, RgbImage};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};

use super::{
    elokeszit_ablakot, kepek_osszevetese, picasapy_referencia_fajl, rajzol_pufferbe,
    surgos_belyegkepeket_tolt, KepernyokepCel,
};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::kepernyokep::KepElteres;
use crate::menusor_felulet::{vegrehajt, Parancs};

#[path = "fajltipusok_kepernyokep_tesztek.rs"]
mod fajltipusok;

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

fn merj_szoveges_terulet(
    ref_kep: &RgbImage,
    sajat: &RgbImage,
    nev: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<Option<String>, String> {
    let mut legjobb: Option<((usize, usize), i32, i32)> = None;
    for dy in -3i32..=3 {
        for dx in -3i32..=3 {
            let (rx, cx, szel_illesztett) = if dx > 0 {
                (x + dx as u32, x, szel - dx as u32)
            } else if dx < 0 {
                (x, x + (-dx) as u32, szel - (-dx) as u32)
            } else {
                (x, x, szel)
            };
            let (ry, cy, mag_illesztett) = if dy > 0 {
                (y + dy as u32, y, mag - dy as u32)
            } else if dy < 0 {
                (y, y + (-dy) as u32, mag - (-dy) as u32)
            } else {
                (y, y, mag)
            };
            let referencia =
                imageops::crop_imm(ref_kep, rx, ry, szel_illesztett, mag_illesztett).to_image();
            let aktualis =
                imageops::crop_imm(sajat, cx, cy, szel_illesztett, mag_illesztett).to_image();
            let elteres =
                super::oldalsav_olvasatlan_tesztek::ketiranyu_kepek(&aktualis, &referencia)?;
            let csere = match legjobb {
                Some((eddigi, _, _)) => {
                    elteres.0 * eddigi.1 < eddigi.0 * elteres.1
                        || (elteres.0 * eddigi.1 == eddigi.0 * elteres.1 && elteres.1 > eddigi.1)
                }
                None => true,
            };
            if csere {
                legjobb = Some((elteres, dx, dy));
            }
        }
    }
    let ((eltero, osszes), dx, dy) = legjobb.ok_or("nem volt összevethető eltolás")?;
    let maszkolt = szel as usize * mag as usize - osszes;
    let sor = format!(
        "FELULETHUSEG: beallitasok_{nev} terulet={x},{y},{}x{} kuszob=64 eltero={eltero}/{osszes} illesztes={dx},{dy} maszkolt_pixel={maszkolt}\n",
        szel - dx.unsigned_abs(),
        mag - dy.unsigned_abs()
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    let arany = eltero as f64 / osszes as f64;
    Ok((arany > 0.05).then(|| {
        format!(
            "túl nagy felületi eltérés ({nev}): {:.2}% ({eltero}/{osszes})",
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
    let mut legjobb: Option<(KepElteres, i32, i32)> = None;
    for dy in -3i32..=3 {
        for dx in -3i32..=3 {
            let (rx, cx, szel_illesztett) = if dx > 0 {
                (x + dx as u32, x, szel - dx as u32)
            } else if dx < 0 {
                (x, x + (-dx) as u32, szel - (-dx) as u32)
            } else {
                (x, x, szel)
            };
            let (ry, cy, mag_illesztett) = if dy > 0 {
                (y + dy as u32, y, mag - dy as u32)
            } else if dy < 0 {
                (y, y + (-dy) as u32, mag - (-dy) as u32)
            } else {
                (y, y, mag)
            };
            let referencia =
                imageops::crop_imm(ref_kep, rx, ry, szel_illesztett, mag_illesztett).to_image();
            let aktualis =
                imageops::crop_imm(sajat, cx, cy, szel_illesztett, mag_illesztett).to_image();
            let elteres = kepek_osszevetese(&referencia, &aktualis, 64)?;
            let csere = match legjobb {
                Some((eddigi, _, _)) => {
                    elteres.eltero_arany() < eddigi.eltero_arany()
                        || (elteres.eltero_arany() == eddigi.eltero_arany()
                            && elteres.osszes_pixel > eddigi.osszes_pixel)
                }
                None => true,
            };
            if csere {
                legjobb = Some((elteres, dx, dy));
            }
        }
    }
    let (elteres, dx, dy) = legjobb.ok_or("nem volt összevethető eltolás")?;
    let maszkolt = szel as usize * mag as usize - elteres.osszes_pixel;
    let sor = format!(
        "FELULETHUSEG: beallitasok_{nev} terulet={x},{y},{}x{} kuszob=64 eltero={}/{} illesztes={dx},{dy} maszkolt_pixel={maszkolt}\n",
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

type Terulet = (u32, u32, u32, u32);

/// A nyelvi legördülő nyila és szűk környéke.
const NYIL: Terulet = (650, 283, 14, 11);

/// A célmező a keretével.
const CELMEZO: Terulet = (188, 305, 380, 32);

/// A két mező doboza; a célmezőé 12 képponttal túlnyúlik, hogy a szélesebb mező is kiderüljön.
const DOBOZOK: [(&str, Terulet); 2] = [
    ("nyelv_doboz", (188, 273, 480, 32)),
    ("import_doboz", (188, 305, 388, 32)),
];

/// Eltolás nélküli összevetés. A mező háttere és a lap színe között a 64-es küszöb nem lát
/// különbséget (255 és 234), ezért a mezők kiterjedését alacsony, 12-es küszöb méri.
fn merj_dobozt(
    ref_kep: &RgbImage,
    sajat: &RgbImage,
    nev: &str,
    (x, y, szel, mag): Terulet,
    kuszob: u8,
) -> Result<Option<String>, String> {
    let referencia = imageops::crop_imm(ref_kep, x, y, szel, mag).to_image();
    let aktualis = imageops::crop_imm(sajat, x, y, szel, mag).to_image();
    let elteres = kepek_osszevetese(&referencia, &aktualis, kuszob)?;
    let sor = format!(
        "FELULETHUSEG: beallitasok_{nev} terulet={x},{y},{szel}x{mag} kuszob={kuszob} eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    Ok((!elteres.egyezik(0.05)).then(|| {
        format!(
            "a mező doboza eltér ({nev}): {:.2}% ({}/{})",
            elteres.eltero_arany() * 100.0,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        )
    }))
}

fn referencia_kep(nev: &str) -> Result<RgbImage, String> {
    let ut = picasapy_referencia_fajl(nev)?;
    Ok(image::open(&ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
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
    let ref_ut = picasapy_referencia_fajl("picasapy-beallitasok/options-general.png")?;
    let ref_kep = image::open(&ref_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ref_ut.display()))?
        .into_rgb8();

    let mut hibak = Vec::new();
    for magassag in [675, 680, 685] {
        all.ablak
            .set_size(PhysicalSize::new(cel.szelesseg, magassag));
        all.kezelo.utem(&all.app);
        slint::platform::update_timers_and_animations();
        let puffer = rajzol_pufferbe(&all.ablak, cel.szelesseg, magassag);
        let teljes = puffer_rgb8(cel.szelesseg, magassag, &puffer)?;

        // A 680x488 panel 28 képpontos címsora alatti 680x460 tartalom
        let tx = (cel.szelesseg - 680) / 2;
        let ty = (magassag - 488) / 2 + 28;
        let sajat = imageops::crop_imm(&teljes, tx, ty, 680, 460).to_image();
        for (nev, terulet) in [
            ("teljes", (0, 0, 680, 460)),
            ("kezelofelulet", (12, 49, 656, 72)),
            ("fajlok", (12, 123, 656, 96)),
            ("tallozas", (576, 305, 92, 32)),
            ("gombok", (565, 419, 103, 29)),
        ] {
            if let Some(hiba) =
                merj_terulet(&ref_kep, &sajat, &format!("{nev}_m{magassag}"), terulet)?
            {
                hibak.push(hiba);
            }
        }
        for (nev, terulet) in [
            ("fulsav", (12, 12, 656, 21)),
            ("frissites", (188, 227, 250, 46)),
            // a felirat, a teljes legördülő a nyíllal, illetve a célmező teljes szélessége
            ("nyelv", (145, 273, 523, 32)),
            ("import_cel", (12, 305, 556, 32)),
            // a széles sávban a hiányzó felirat is beleférne az 5%-ba: a feliratot külön is mérjük
            ("nyelv_felirat", (145, 273, 120, 32)),
            ("import_cel_felirat", (12, 305, 220, 32)),
            ("nyelv_nyil", NYIL),
        ] {
            if let Some(hiba) =
                merj_szoveges_terulet(&ref_kep, &sajat, &format!("{nev}_m{magassag}"), terulet)?
            {
                hibak.push(hiba);
            }
        }
        for (nev, terulet) in DOBOZOK {
            if let Some(hiba) =
                merj_dobozt(&ref_kep, &sajat, &format!("{nev}_m{magassag}"), terulet, 12)?
            {
                hibak.push(hiba);
            }
        }
    }
    // a fókuszban lévő célmező kerete; a fókusz nélküli referenciaképnek meg kell buknia rajta
    all.ablak.set_size(PhysicalSize::new(cel.szelesseg, 680));
    all.app.global::<BeallitasokAllapot>().set_fokusz(10);
    all.kezelo.utem(&all.app);
    slint::platform::update_timers_and_animations();
    rajzol_pufferbe(&all.ablak, cel.szelesseg, 680);
    slint::platform::update_timers_and_animations();
    let puffer = rajzol_pufferbe(&all.ablak, cel.szelesseg, 680);
    let teljes = puffer_rgb8(cel.szelesseg, 680, &puffer)?;
    let sajat = imageops::crop_imm(&teljes, (cel.szelesseg - 680) / 2, 124, 680, 460).to_image();
    let ref_fokusz = referencia_kep("picasapy-beallitasok/options-focus.png")?;
    if let Some(hiba) = merj_dobozt(&ref_fokusz, &sajat, "import_fokusz", CELMEZO, 64)? {
        hibak.push(hiba);
    }
    let ref_nyugalmi = referencia_kep("picasapy-beallitasok/options-general.png")?;
    if merj_dobozt(
        &ref_fokusz,
        &ref_nyugalmi,
        "ellenproba_import_fokusz",
        CELMEZO,
        64,
    )?
    .is_none()
    {
        hibak.push("az ellenpróba átment fókuszkeret nélkül".to_owned());
    }
    all.app.global::<BeallitasokAllapot>().set_fokusz(12);

    // a nyitott nyelvlista a PicasaPy lenyílójának képéhez
    let ref_ut = picasapy_referencia_fajl("picasapy-beallitasok/options-language.png")?;
    let ref_kep = image::open(&ref_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ref_ut.display()))?
        .into_rgb8();
    all.ablak.set_size(PhysicalSize::new(cel.szelesseg, 680));
    all.app
        .global::<BeallitasokAllapot>()
        .set_nyelv_valaszto_nyitva(true);
    all.kezelo.utem(&all.app);
    slint::platform::update_timers_and_animations();
    // az első rajz hozza létre a listát, a második már a kiválasztott sorhoz görgetve
    rajzol_pufferbe(&all.ablak, cel.szelesseg, 680);
    slint::platform::update_timers_and_animations();
    let puffer = rajzol_pufferbe(&all.ablak, cel.szelesseg, 680);
    let teljes = puffer_rgb8(cel.szelesseg, 680, &puffer)?;
    let sajat = imageops::crop_imm(&teljes, (cel.szelesseg - 680) / 2, 124, 680, 460).to_image();
    if let Some(hiba) = merj_terulet(&ref_kep, &sajat, "nyelvlista", (188, 0, 480, 276))? {
        hibak.push(hiba);
    }
    all.app
        .global::<BeallitasokAllapot>()
        .set_nyelv_valaszto_nyitva(false);

    // Túlcsorduló fülsor mérése 480x360 tartalommal (504x412 ablak)
    let ref_tul_ut = picasapy_referencia_fajl("picasapy-beallitasok/options-overflow.png")?;
    let ref_tul = image::open(&ref_tul_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ref_tul_ut.display()))?
        .into_rgb8();
    all.ablak.set_size(PhysicalSize::new(504, 412));
    all.kezelo.utem(&all.app);
    slint::platform::update_timers_and_animations();
    let puffer = rajzol_pufferbe(&all.ablak, 504, 412);
    let teljes = puffer_rgb8(504, 412, &puffer)?;
    let sajat_tul =
        imageops::crop_imm(&teljes, (504 - 480) / 2, (412 - 388) / 2 + 28, 480, 360).to_image();
    if let Some(hiba) = merj_szoveges_terulet(
        &ref_tul,
        &sajat_tul,
        "tulcsordulo_fulsav",
        (12, 12, 456, 21),
    )? {
        hibak.push(hiba);
    }

    // Ellenpróba: feliratok és vezérlők nélküli üres #eaeaea panelnek minden vizsgált területen
    // meg kell buknia a 5%-os küszöbön, igazolva, hogy a mérősávok tényleg tartalmat fednek.
    let ures_panel = RgbImage::from_pixel(680, 460, image::Rgb([0xea, 0xea, 0xea]));
    let ref_general = image::open(picasapy_referencia_fajl(
        "picasapy-beallitasok/options-general.png",
    )?)
    .map_err(|h| h.to_string())?
    .into_rgb8();
    for (nev, terulet) in [
        ("kezelofelulet", (12, 49, 656, 72)),
        ("fajlok", (12, 123, 656, 96)),
        ("tallozas", (576, 305, 92, 32)),
        ("gombok", (565, 419, 103, 29)),
    ] {
        if merj_terulet(
            &ref_general,
            &ures_panel,
            &format!("ellenproba_{nev}"),
            terulet,
        )?
        .is_none()
        {
            hibak.push(format!(
                "az ellenpróba átment feliratok nélkül a(z) {nev} területen"
            ));
        }
    }
    for (nev, terulet) in [
        ("fulsav", (12, 12, 656, 21)),
        ("frissites", (188, 227, 250, 46)),
        // a széles mezők nagy része fehér: az ellenpróba a feliratot és a nyilat külön nézi
        ("nyelv_felirat", (145, 273, 120, 32)),
        ("import_cel_felirat", (12, 305, 220, 32)),
        ("nyelv_nyil", NYIL),
    ] {
        if merj_szoveges_terulet(
            &ref_general,
            &ures_panel,
            &format!("ellenproba_{nev}"),
            terulet,
        )?
        .is_none()
        {
            hibak.push(format!(
                "az ellenpróba átment feliratok nélkül a(z) {nev} területen"
            ));
        }
    }

    for (nev, terulet) in DOBOZOK {
        if merj_dobozt(
            &ref_general,
            &ures_panel,
            &format!("ellenproba_{nev}"),
            terulet,
            12,
        )?
        .is_none()
        {
            hibak.push(format!(
                "az ellenpróba átment mező nélkül a(z) {nev} területen"
            ));
        }
    }

    if !hibak.is_empty() {
        return Err(hibak.join("; "));
    }
    Ok(())
}
