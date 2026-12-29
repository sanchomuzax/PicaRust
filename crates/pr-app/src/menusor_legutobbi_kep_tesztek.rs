//! A Mappa ▸ Rendezés almenü Legutóbbi változtatások sora a futó PicasaPy-jal összevetve,
//! ki- és bepipálva (#1066).

use std::io::Write;
use std::path::{Path, PathBuf};

use image::{imageops, RgbImage};

use super::probapad::Proba;
use super::rendezes_935::almenut_var;

/// A menükivágáson belüli területek (név, x, y, szélesség, magasság): a `sorok` a Méret, a
/// Legutóbbi változtatások, az elválasztó és a Fordított sorrend; a `sor` a vizsgált sor a
/// pipahellyel és a felirattal; a `pipa` csak a jelölő.
const TERULETEK: [(&str, [u32; 4]); 3] = [
    ("sorok", [1, 59, 200, 90]),
    ("sor", [1, 90, 200, 28]),
    ("pipa", [5, 92, 18, 20]),
];
/// A felirat szoros doboza. Tájékoztató érték: itt a Slint és a Qt eltérő betűrajzolása és a
/// PicaRust menüiben nem rajzolt billentyű-aláhúzás 5% fölötti eltérést ad.
const SZOROS_FELIRAT: [u32; 4] = [27, 92, 136, 20];

/// A megnyitott almenü képe a PicasaPy-képpel azonos méretben, és a bal felső sarka.
fn almenu_kep(
    proba: &Proba,
    bepipalva: bool,
    (szelesseg, magassag): (u32, u32),
) -> Result<(RgbImage, u32, u32), String> {
    let mut nezet = proba.app.get_nezet_menu();
    nezet.legutobbi_pipa = bepipalva;
    proba.app.set_nezet_menu(nezet);
    let sorok = proba.menut_nyit(3)?;
    let rendezes = proba.keresd(&sorok, "menuFolderSortBy")?;
    let (_, gyerekek) = almenut_var(proba, &rendezes, "a Rendezés almenü nem nyílt meg")?;
    let elso = gyerekek.first().ok_or("üres a Rendezés almenü")?;
    let x = (elso.x.floor() as u32)
        .checked_sub(1)
        .ok_or("a menü bal széle kilóg")?;
    let y = (elso.y.floor() as u32)
        .checked_sub(1)
        .ok_or("a menü teteje kilóg")?;
    let nyers: Vec<u8> = proba
        .rajz()
        .iter()
        .flat_map(|pont| [pont.r, pont.g, pont.b])
        .collect();
    let ablak = proba.ablak.size();
    let kep = RgbImage::from_raw(ablak.width, ablak.height, nyers)
        .ok_or("a próbapad puffere nem az ablak mérete")?;
    Ok((
        imageops::crop_imm(&kep, x, y, szelesseg, magassag).to_image(),
        x,
        y,
    ))
}

fn minta(allapot: &str) -> Result<RgbImage, String> {
    let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
        "picasapy-mappa-legutobbi/rendezes-{allapot}.png"
    ))?;
    Ok(image::open(&ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

fn elteres(
    kep: &RgbImage,
    minta: &RgbImage,
    [x, y, szelesseg, magassag]: [u32; 4],
    munka: &Path,
    nev: &str,
) -> Result<crate::kepernyokep::KepElteres, String> {
    let rust_ut = munka.join(format!("{nev}.png"));
    let minta_ut = munka.join(format!("{nev}-minta.png"));
    for (kep, ut) in [(kep, &rust_ut), (minta, &minta_ut)] {
        imageops::crop_imm(kep, x, y, szelesseg, magassag)
            .to_image()
            .save(ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    crate::kepernyokep::png_osszevetese(&rust_ut, &minta_ut, 64)
}

fn kiir(sor: String) -> Result<(), String> {
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

#[test]
fn a_legutobbi_valtoztatasok_sora_ki_es_bepipalva_egyezik_a_picasapyval() -> Result<(), String> {
    let munka = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.tmp/legutobbi-1066-kep");
    std::fs::create_dir_all(&munka).map_err(|hiba| hiba.to_string())?;
    let proba = Proba::uj_magassag(680)?;
    let mut tulcsordulasok = Vec::new();
    let mut pipa_nelkul = None;
    for (allapot, bepipalva) in [("kikapcsolva", false), ("bekapcsolva", true)] {
        let minta = minta(allapot)?;
        let (kep, x, y) = almenu_kep(&proba, bepipalva, minta.dimensions())?;
        kep.save(munka.join(format!("{allapot}-egesz.png")))
            .map_err(|hiba| hiba.to_string())?;
        for (nev, terulet @ [tx, ty, sz, m]) in TERULETEK {
            let e = elteres(&kep, &minta, terulet, &munka, &format!("{allapot}-{nev}"))?;
            kiir(format!(
                "FELULETHUSEG: mappa-legutobbi-{allapot}-{nev} terulet={},{},{sz}x{m} kuszob=64 eltero={}/{}\n",
                x + tx,
                y + ty,
                e.eltero_pixel,
                e.osszes_pixel
            ))?;
            if e.eltero_pixel * 100 > e.osszes_pixel * 5 {
                tulcsordulasok.push(format!(
                    "{allapot}-{nev}: {}/{}",
                    e.eltero_pixel, e.osszes_pixel
                ));
            }
        }
        let e = elteres(
            &kep,
            &minta,
            SZOROS_FELIRAT,
            &munka,
            &format!("{allapot}-felirat"),
        )?;
        kiir(format!(
            "SZOROS-FELIRAT: mappa-legutobbi-{allapot} eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        ))?;
        if !bepipalva {
            pipa_nelkul = Some(kep);
        }
    }
    // ellenpróba: a hiányzó pipát a pipa területe, a hiányzó feliratot a sor területe veszi észre
    let [_, sor, pipa] = TERULETEK;
    let bepipalva = minta("bekapcsolva")?;
    let ures = RgbImage::from_pixel(
        bepipalva.width(),
        bepipalva.height(),
        image::Rgb([255, 255, 255]),
    );
    let pipa_nelkul = pipa_nelkul.ok_or("nincs kikapcsolt kép")?;
    for (nev, kep, terulet) in [
        ("hianyzo-pipa", &pipa_nelkul, pipa.1),
        ("hianyzo-felirat", &ures, sor.1),
    ] {
        let e = elteres(kep, &bepipalva, terulet, &munka, nev)?;
        kiir(format!(
            "ELLENPROBA: mappa-legutobbi-{nev} eltero={}/{}\n",
            e.eltero_pixel, e.osszes_pixel
        ))?;
        assert!(
            e.eltero_pixel * 100 > e.osszes_pixel * 5,
            "a képösszevetés nem veszi észre: {nev}"
        );
    }
    assert!(
        tulcsordulasok.is_empty(),
        "5% fölötti eltérés: {tulcsordulasok:?}"
    );
    Ok(())
}
