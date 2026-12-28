use std::io::Write;
use std::path::{Path, PathBuf};

use pr_index::Index;

use super::racs_tesztek::{keptar_ir, TesztMappa};
use super::{KepElteres, KepernyokepCel};
use crate::albumok_olvasas::AlbumForras;
use crate::munkasok::INDEX_FAJL;

// az üres albumlista 40 képpontos súgósora alatt, mint a PicasaPy-ban (#967)
const PICARUST_MERES_Y: u32 = 195;
const PICASAPY_MERES_Y: u32 = 217;
const TERULET_SZELESSEG: u32 = 230;
const MERES_MAGASSAG: u32 = 44;
const FELIRAT_X: u32 = 25;
const PICARUST_FELIRAT_Y: u32 = 218;
const PICASAPY_FELIRAT_Y: u32 = 240;
const FELIRAT_SZELESSEG: u32 = 120;
const FELIRAT_MAGASSAG: u32 = 14;
const CSATORNA_KUSZOB: u8 = 64;

fn rogzits_egykepes_mappakat(keptar: &Path) -> Result<(), String> {
    let nyar = keptar.join("2024-nyar");
    let tel = keptar.join("2025-tel");
    let megse = keptar.join("megse-mappa");
    let masik = keptar.join("masik-mappa");
    std::fs::rename(&nyar, &megse).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&tel, &masik).map_err(|hiba| hiba.to_string())?;
    for (mappa, megtart) in [(&megse, "kep-0.jpg"), (&masik, "tel-0.jpg")] {
        for eredmeny in std::fs::read_dir(mappa).map_err(|hiba| hiba.to_string())? {
            let ut = eredmeny.map_err(|hiba| hiba.to_string())?.path();
            if ut.file_name().is_some_and(|nev| nev != megtart) {
                std::fs::remove_file(ut).map_err(|hiba| hiba.to_string())?;
            }
        }
    }
    Ok(())
}

/// Elkészíti a gyorstár indexét: az első indexelés minden mappát olvasatlanra jelöl, az
/// `olvasott` mappákat pedig megnyitottnak tekinti, mintha a felhasználó már megnyitotta volna.
fn indexet_elokeszit(keptar: &Path, gyorstar: &Path, olvasott: &[PathBuf]) -> Result<(), String> {
    std::fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let mappak = pr_scan::fa_beolvas(keptar);
    AlbumForras::uj(gyorstar).olvas(&mappak);
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    for mappa in olvasott {
        index
            .olvasottra_allit(mappa)
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

fn kivag_terulet(
    forras: &Path,
    cel: &Path,
    x: u32,
    y: u32,
    szelesseg: u32,
    magassag: u32,
) -> Result<(), String> {
    let kep = image::open(forras)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", forras.display()))?
        .into_rgb8();
    image::imageops::crop_imm(&kep, x, y, szelesseg, magassag)
        .to_image()
        .save(cel)
        .map_err(|hiba| format!("{} nem menthető: {hiba}", cel.display()))
}

fn meresi_sor_nyers(kep: &str, elteres: KepElteres) -> Result<(), String> {
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-NYERS: oldalsav-olvasatlan terulet=0,{PICARUST_MERES_Y},{TERULET_SZELESSEG}x{MERES_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={}/{}",
        elteres.eltero_pixel, elteres.osszes_pixel
    )
    .map_err(|hiba| format!("{kep} mérési sor nem írható: {hiba}"))
}

/// Van-e a minta ±1 képpontos környezetében olyan pixel a `kep`-en, amely a küszöbön belül egyezik.
fn van_egyezo_szomszed(kep: &image::RgbImage, x: u32, y: u32, minta: [u8; 3]) -> bool {
    let (szelesseg, magassag) = kep.dimensions();
    (y.saturating_sub(1)..=y.saturating_add(1).min(magassag - 1)).any(|helyi_y| {
        (x.saturating_sub(1)..=x.saturating_add(1).min(szelesseg - 1)).any(|helyi_x| {
            kep.get_pixel(helyi_x, helyi_y)
                .0
                .iter()
                .zip(minta)
                .all(|(a, b)| a.abs_diff(b) <= CSATORNA_KUSZOB)
        })
    })
}

/// Kétirányú ±1 képpontos összevetés két képrészleten: szoros szövegsávoknál a Qt és a Slint
/// betűsimítását kiegyenlíti, de a valódi eltolódást és hibát jelzi.
pub(crate) fn ketiranyu_kepek(
    rust: &image::RgbImage,
    picasapy: &image::RgbImage,
) -> Result<(usize, usize), String> {
    let (szelesseg, magassag) = rust.dimensions();
    if picasapy.dimensions() != (szelesseg, magassag) {
        return Err(format!(
            "eltérő képméret a kétirányú mérésben: {}x{} != {}x{}",
            szelesseg,
            magassag,
            picasapy.width(),
            picasapy.height()
        ));
    }

    let mut eltero = 0usize;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let referencia_par = van_egyezo_szomszed(rust, x, y, picasapy.get_pixel(x, y).0);
            let rust_par = van_egyezo_szomszed(picasapy, x, y, rust.get_pixel(x, y).0);
            if !(referencia_par && rust_par) {
                eltero += 1;
            }
        }
    }

    Ok((eltero, (szelesseg as usize) * (magassag as usize)))
}

/// Kétirányú ±1 képpontos összevetés: egy pixel eltér, ha a referencia pixelének nincs párja a
/// PicaRust-képen, VAGY a PicaRust-kép pixelének nincs párja a referencián. A többlet (például egy
/// ott félkövér sor, ahol a referencián normál) így is eltérésnek számít.
pub(crate) fn elteres_ketiranyu(
    elso_ut: &Path,
    masodik_ut: &Path,
) -> Result<(usize, usize), String> {
    let rust = image::open(elso_ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", elso_ut.display()))?
        .into_rgb8();
    let picasapy = image::open(masodik_ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", masodik_ut.display()))?
        .into_rgb8();
    ketiranyu_kepek(&rust, &picasapy)
}

fn meresi_sor(eltero: usize, osszes: usize) -> Result<(), String> {
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: oldalsav-olvasatlan terulet=0,{PICARUST_MERES_Y},{TERULET_SZELESSEG}x{MERES_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={eltero}/{osszes}"
    )
    .map_err(|hiba| format!("a mérési sor nem írható: {hiba}"))
}

#[test]
fn az_olvasatlan_mappasor_a_picasapyhez_merheto() -> Result<(), String> {
    let picasapy = super::picasapy_referencia_fajl("picasapy-racs-unread/picasapy-none.png")?;
    let munka = TesztMappa::uj("olvasatlan-mappa")?;
    let keptar = munka.0.join("keptar");
    let gyorstar = munka.0.join("gyorstar");
    keptar_ir(&keptar, &gyorstar)?;
    rogzits_egykepes_mappakat(&keptar)?;
    // a PicasaPy-referencián a megse-mappa olvasatlan, a masik-mappa olvasott: a PicaRust-kép
    // ezt a gyorstár indexéből kapja, ahogy az ablak is
    let megse = keptar.join("megse-mappa");
    let masik = keptar.join("masik-mappa");
    let normal_gyorstar = munka.0.join("gyorstar-normal");
    indexet_elokeszit(&keptar, &gyorstar, std::slice::from_ref(&masik))?;
    indexet_elokeszit(&keptar, &normal_gyorstar, &[masik, megse])?;

    let rust_kep = munka.0.join("picarust.png");
    let normal_kep = munka.0.join("picarust-normal.png");
    let cel = KepernyokepCel {
        gyoker: keptar.clone(),
        gyorstar,
        kimenet: rust_kep.clone(),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: Some(0),
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 128,
        felirat_mod: "none".to_owned(),
    };
    let normal_cel = KepernyokepCel {
        kimenet: normal_kep.clone(),
        gyorstar: normal_gyorstar,
        ..cel.clone()
    };
    std::thread::spawn(move || super::keszit(&cel))
        .join()
        .map_err(|_| "az olvasatlan oldalsáv képernyőkép-futtatója pánikolt".to_owned())??;
    std::thread::spawn(move || super::keszit(&normal_cel))
        .join()
        .map_err(|_| "a normál oldalsáv képernyőkép-futtatója pánikolt".to_owned())??;

    let picasapy_kep = picasapy;
    let rust_crop = munka.0.join("picarust-oldalsav.png");
    let picasapy_crop = munka.0.join("picasapy-oldalsav.png");
    kivag_terulet(
        &rust_kep,
        &rust_crop,
        0,
        PICARUST_MERES_Y,
        TERULET_SZELESSEG,
        MERES_MAGASSAG,
    )?;
    kivag_terulet(
        &picasapy_kep,
        &picasapy_crop,
        0,
        PICASAPY_MERES_Y,
        TERULET_SZELESSEG,
        MERES_MAGASSAG,
    )?;
    let elteres = super::png_osszevetese(&rust_crop, &picasapy_crop, CSATORNA_KUSZOB)?;
    meresi_sor_nyers("olvasatlan mappa", elteres)?;
    let (eltero_3x3, osszes_3x3) = elteres_ketiranyu(&rust_crop, &picasapy_crop)?;
    meresi_sor(eltero_3x3, osszes_3x3)?;
    assert!(
        eltero_3x3 * 100 <= osszes_3x3 * 5,
        "az olvasatlan mappasor kétirányú ±1 px-es eltérése meghaladja az 5%-ot: {eltero_3x3}/{osszes_3x3}"
    );

    for (allapot, sorszam) in [("olvasatlan", 0), ("megnyitott", 1)] {
        let rust_sor = munka.0.join(format!("picarust-{allapot}-sor.png"));
        let picasapy_sor = munka.0.join(format!("picasapy-{allapot}-sor.png"));
        let rust_y = PICARUST_MERES_Y + sorszam * 22;
        let picasapy_y = PICASAPY_MERES_Y + sorszam * 22;
        kivag_terulet(&rust_kep, &rust_sor, 0, rust_y, TERULET_SZELESSEG, 22)?;
        kivag_terulet(
            &picasapy_kep,
            &picasapy_sor,
            0,
            picasapy_y,
            TERULET_SZELESSEG,
            22,
        )?;
        let (eltero, osszes) = elteres_ketiranyu(&rust_sor, &picasapy_sor)?;
        writeln!(
            std::io::stdout(),
            "FELULETHUSEG: {allapot} terulet=0,{rust_y},{TERULET_SZELESSEG}x22 kuszob={CSATORNA_KUSZOB} eltero={eltero}/{osszes}"
        )
        .map_err(|hiba| format!("a(z) {allapot} sormérés sora nem írható: {hiba}"))?;
        assert!(
            eltero * 100 < osszes * 5,
            "a(z) {allapot} mappasor PicasaPy-eltérése eléri az 5%-ot: {eltero}/{osszes}"
        );
    }

    let normal_crop = munka.0.join("picarust-normal-oldalsav.png");
    kivag_terulet(
        &normal_kep,
        &normal_crop,
        0,
        PICARUST_MERES_Y,
        TERULET_SZELESSEG,
        MERES_MAGASSAG,
    )?;
    let (normal_eltero, normal_osszes) = elteres_ketiranyu(&normal_crop, &picasapy_crop)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-ELLENPROBA: oldalsav-olvasatlan-nelkul terulet=0,{PICARUST_MERES_Y},{TERULET_SZELESSEG}x{MERES_MAGASSAG} kuszob={CSATORNA_KUSZOB} eltero={normal_eltero}/{normal_osszes}"
    )
    .map_err(|hiba| format!("az ellenpróba mérési sora nem írható: {hiba}"))?;

    let rust_felirat = munka.0.join("picarust-felirat.png");
    let picasapy_felirat = munka.0.join("picasapy-felirat.png");
    let normal_felirat = munka.0.join("picarust-normal-felirat.png");
    kivag_terulet(
        &rust_kep,
        &rust_felirat,
        FELIRAT_X,
        PICARUST_FELIRAT_Y,
        FELIRAT_SZELESSEG,
        FELIRAT_MAGASSAG,
    )?;
    kivag_terulet(
        &normal_kep,
        &normal_felirat,
        FELIRAT_X,
        PICARUST_FELIRAT_Y,
        FELIRAT_SZELESSEG,
        FELIRAT_MAGASSAG,
    )?;
    kivag_terulet(
        &picasapy_kep,
        &picasapy_felirat,
        FELIRAT_X,
        PICASAPY_FELIRAT_Y,
        FELIRAT_SZELESSEG,
        FELIRAT_MAGASSAG,
    )?;
    let (felirat_eltero, felirat_osszes) = elteres_ketiranyu(&rust_felirat, &picasapy_felirat)?;
    let (normal_felirat_eltero, normal_felirat_osszes) =
        elteres_ketiranyu(&normal_felirat, &picasapy_felirat)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-FELIRAT: terulet={FELIRAT_X},{PICARUST_FELIRAT_Y},{FELIRAT_SZELESSEG}x{FELIRAT_MAGASSAG} kuszob={CSATORNA_KUSZOB} olvasatlan={felirat_eltero}/{felirat_osszes} normal={normal_felirat_eltero}/{normal_felirat_osszes}"
    )
    .map_err(|hiba| format!("a feliratmérés sora nem írható: {hiba}"))?;
    assert!(
        felirat_eltero * 100 <= felirat_osszes * 5,
        "az olvasatlan mappanév feliratmérése meghaladja az 5%-ot: {felirat_eltero}/{felirat_osszes}"
    );
    assert!(
        normal_felirat_eltero * 100 > normal_felirat_osszes * 5,
        "az olvasatlan nélküli felirat-ellenpróba nem haladja meg az 5%-ot: {normal_felirat_eltero}/{normal_felirat_osszes}"
    );
    Ok(())
}
