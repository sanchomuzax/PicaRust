//! A Mappakezelőben kizárt mappa a főablakban, a PicasaPy-jal összevetve (#373).
//!
//! A képtár három mappából áll, az egyiket a `scanlist.txt` kizárja (a Mappakezelő `-` sora). A
//! kizárt mappa nem lehet az oldalsávban, a képei nem lehetnek a rácsban. A PicasaPy képeit a
//! `.meres/kizart_mappa_kep_picasapy.py` készíti a `.meres/picasapy-kizart` mappába (kizárással
//! és kizárás nélkül; a `.meres` a gitből kizárt, a `tests/` pedig védett útvonal); nélkülük az
//! összevetés kimarad, mint a többi képtesztnél.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use image::RgbImage;

use crate::kepernyokep::KepElteres;

use super::{
    futtat_kulon_szalon, kepek_osszevetese, keptar_ir, picasapy_referenciak, Beallitas, TesztMappa,
};

/// Név és dátum szerint is a többi előtt áll, ezért a rács tetején látszana.
const KIZART_MAPPA: &str = "2023-kizart";
/// A kizárt mappa képei: (fájlnév, forrás a közös mintaképtárban, módosítási idő).
const KIZART_KEPEK: [(&str, &str, u64); 2] = [
    ("kizart-0.jpg", "2025-tel/tel-0.jpg", 1_699_000_000),
    ("kizart-1.jpg", "2024-nyar/kep-2.jpg", 1_699_000_060),
];

const KUSZOB: u8 = 64;
const HATAR: f64 = 0.05;
/// Kisebb cellákkal a rács mindkét megmaradt mappát mutatja, a kizárt mappa hiánya is látszik.
const KICSI_CELLA: u16 = 96;

/// Egy terület: x, y, szélesség, magasság a 1000x680-as ablakon.
type Terulet = (u32, u32, u32, u32);
/// A bal oldalsáv, a PicasaPy `folderPane` mérete szerint.
const OLDALSAV: Terulet = (0, 64, 240, 511);
/// A képrács a keretével és a belseje (a #389 mérésével azonos területek).
const RACS: Terulet = (230, 51, 770, 565);
const RACS_BELSO: Terulet = (272, 90, 722, 459);
/// A mappalista a második mappasor alatt: kizárás után itt már nincs semmi.
const MAPPASOROK_ALATT: Terulet = (0, 176, 230, 399);
/// A mappalista szélessége (a függőleges elválasztó előtt) és egy mappasor magassága.
const MAPPALISTA_SZEL: u32 = 230;
const MAPPASOR_MAG: u32 = 22;

fn kizart_mappat_ir(keptar: &Path) -> Result<PathBuf, String> {
    let mappa = keptar.join(KIZART_MAPPA);
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    for (nev, forras, mtime) in KIZART_KEPEK {
        let cel = mappa.join(nev);
        std::fs::copy(keptar.join(forras), &cel).map_err(|hiba| hiba.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&cel)
            .and_then(|fajl| fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(mtime)))
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(mappa)
}

/// A Mappakezelő mentése: a kizárt mappa `-` előtagú sora a scanlist.txt-ben.
fn kizarast_ir(gyorstar: &Path, kizart: &Path) -> Result<(), String> {
    let bajtok =
        pr_scan::scanlist::write_scan_list(&[], &[kizart.to_string_lossy().into_owned()], &[]);
    std::fs::write(gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL), bajtok)
        .map_err(|hiba| hiba.to_string())
}

fn kep_cellameretre(
    keptar: &Path,
    gyorstar: &Path,
    kimenet: &Path,
    cella_meret: u16,
) -> Result<(), String> {
    let mut args: Vec<String> = ["--kepernyokep", "--meret", "1000x680"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    args.insert(
        1,
        kimenet
            .to_str()
            .ok_or("érvénytelen kimeneti útvonal")?
            .to_owned(),
    );
    for (kapcsolo, ut) in [("--kepek", keptar), ("--gyorstar", gyorstar)] {
        args.push(kapcsolo.to_owned());
        args.push(ut.to_str().ok_or("érvénytelen útvonal")?.to_owned());
    }
    args.extend(["--felirat-mod".to_owned(), "none".to_owned()]);
    args.extend(["--cella-meret".to_owned(), cella_meret.to_string()]);
    // a PicasaPy induláskor az első mappát jelöli ki: azonos állapot az összevetéshez
    args.extend(["--aktiv-mappa".to_owned(), "0".to_owned()]);
    let beallitas = Beallitas::ertelmez(args)?;
    let cel = beallitas
        .kepernyokep
        .clone()
        .ok_or_else(|| "hiányzik a képernyőkép-beállítás".to_owned())?;
    futtat_kulon_szalon(beallitas, cel)
}

fn betolt(ut: &Path) -> Result<RgbImage, String> {
    Ok(image::open(ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

fn kivag(kep: &RgbImage, (x, y, szel, mag): Terulet) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

fn egyszinu(kep: &RgbImage) -> bool {
    kep.pixels()
        .next()
        .is_some_and(|elso| kep.pixels().all(|pont| pont == elso))
}

fn eltero_pixelek(a: &RgbImage, b: &RgbImage, terulet: Terulet) -> Result<usize, String> {
    Ok(kepek_osszevetese(&kivag(a, terulet), &kivag(b, terulet), KUSZOB)?.eltero_pixel)
}

/// Egy mért eredmény a felülethűségi kapu sorformájával; az eltérés arányát adja vissza.
fn jelent(nev: &str, elteres: &KepElteres) -> Result<f64, String> {
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: {nev} kuszob={KUSZOB} eltero={}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(elteres.eltero_arany())
}

fn merd(nev: &str, rust: &RgbImage, picasapy: &RgbImage, terulet: Terulet) -> Result<f64, String> {
    jelent(
        nev,
        &kepek_osszevetese(&kivag(rust, terulet), &kivag(picasapy, terulet), KUSZOB)?,
    )
}

/// A kijelölt (sötétkék) mappasor teteje az oldalsávban. A PicasaPy oldalsávjában az Emberek és a
/// Projektek gyűjtemény és a helykitöltő szöveg miatt a mappasorok lejjebb állnak, ezért a
/// mappasorok összevetése ehhez a sorhoz igazodik, nem a közös képponthoz.
fn kijelolt_sor_teteje(kep: &RgbImage) -> Result<u32, String> {
    (OLDALSAV.1..OLDALSAV.1 + OLDALSAV.3)
        .find(|&y| {
            let [r, g, b] = kep.get_pixel(120, y).0;
            r < 60 && (80..120).contains(&g) && (110..160).contains(&b)
        })
        .ok_or_else(|| "nincs kijelölt mappasor az oldalsávban".to_owned())
}

/// Az első `sorok` mappasor a kijelölt sor tetejétől, mindkét képen a saját helyén.
fn merd_mappasorokat(
    nev: &str,
    rust: &RgbImage,
    picasapy: &RgbImage,
    sorok: u32,
) -> Result<f64, String> {
    let magassag = MAPPASOR_MAG * sorok;
    let rust_sorok = kivag(
        rust,
        (0, kijelolt_sor_teteje(rust)?, MAPPALISTA_SZEL, magassag),
    );
    let py_sorok = kivag(
        picasapy,
        (0, kijelolt_sor_teteje(picasapy)?, MAPPALISTA_SZEL, magassag),
    );
    jelent(nev, &kepek_osszevetese(&rust_sorok, &py_sorok, KUSZOB)?)
}

#[test]
fn a_kizart_mappa_nincs_az_oldalsavban_es_a_racsban_a_picasapy_szerint() -> Result<(), String> {
    let alap = TesztMappa::uj("kizart-mappa")?;
    let keptar = alap.0.join("keptar");
    let elotte_tar = alap.0.join("gyorstar-elotte");
    let utana_tar = alap.0.join("gyorstar-utana");
    keptar_ir(&keptar, &elotte_tar)?;
    let kizart = kizart_mappat_ir(&keptar)?;
    keptar_ir(&keptar, &utana_tar)?;
    kizarast_ir(&utana_tar, &kizart)?;

    let mut kepek = Vec::new();
    for (nev, tar, cella) in [
        ("elotte", &elotte_tar, 144),
        ("utana", &utana_tar, 144),
        ("elotte-kicsi", &elotte_tar, KICSI_CELLA),
        ("utana-kicsi", &utana_tar, KICSI_CELLA),
    ] {
        let ut = alap.0.join(format!("picarust-{nev}.png"));
        kep_cellameretre(&keptar, tar, &ut, cella)?;
        kepek.push(ut);
    }
    let [elotte, utana, elotte_kicsi, utana_kicsi] = [0, 1, 2, 3].map(|i| betolt(&kepek[i]));
    let (elotte, utana) = (elotte?, utana?);
    let (elotte_kicsi, utana_kicsi) = (elotte_kicsi?, utana_kicsi?);

    // a kizárás látszik: a mappalistában nincs harmadik sor, a rácsban nincsenek a képei
    assert!(
        eltero_pixelek(&elotte, &utana, OLDALSAV)? > 0,
        "a kizárás nem változtatta meg az oldalsávot"
    );
    assert!(
        egyszinu(&kivag(&utana, MAPPASOROK_ALATT)),
        "a kizárt mappa sora az oldalsávban maradt"
    );
    assert!(
        !egyszinu(&kivag(&elotte, MAPPASOROK_ALATT)),
        "a kizárás nélküli oldalsávban nincs harmadik mappasor, a kontroll érvénytelen"
    );
    assert!(
        eltero_pixelek(&elotte_kicsi, &utana_kicsi, RACS_BELSO)? > 0,
        "a kizárás nem változtatta meg a rácsot"
    );

    let py_mappa = picasapy_referenciak("PICARUST_PICASAPY_KIZART_DIR", "picasapy-kizart")?;
    let py_utana_ut = crate::kepernyokep::picasapy_referencia_fajl(
        &py_mappa,
        "picasapy-kizart",
        "picasapy-kizart.png",
        "kizart_mappa_kep_picasapy.py",
    )?;
    let py_elotte_ut = crate::kepernyokep::picasapy_referencia_fajl(
        &py_mappa,
        "picasapy-kizart",
        "picasapy-elotte.png",
        "kizart_mappa_kep_picasapy.py",
    )?;
    let py_utana = betolt(&py_utana_ut)?;
    let py_elotte = betolt(&py_elotte_ut)?;
    let oldalsav_utana = merd("kizart-mappa-oldalsav", &utana, &py_utana, OLDALSAV)?;
    let oldalsav_elotte = merd("kizaras-nelkul-oldalsav", &elotte, &py_elotte, OLDALSAV)?;
    merd_mappasorokat("kizart-mappa-mappasorok", &utana, &py_utana, 2)?;
    merd_mappasorokat("kizaras-nelkul-mappasorok", &elotte, &py_elotte, 3)?;
    let racs = merd("kizart-mappa-racs", &utana, &py_utana, RACS)?;
    let racs_belso = merd("kizart-mappa-racsbelso", &utana, &py_utana, RACS_BELSO)?;
    assert!(
        racs < HATAR,
        "a rács több mint 5%-ban tér el a PicasaPy-tól: {racs}"
    );
    assert!(
        racs_belso < HATAR,
        "a rács belseje több mint 5%-ban tér el a PicasaPy-tól: {racs_belso}"
    );
    // az oldalsáv eltérése a kizárástól független (más gyűjtemények, kijelölés): a kizárás nem
    // ronthat rajta a kizárás nélküli kontrollhoz képest
    assert!(
        oldalsav_utana <= oldalsav_elotte + 0.01,
        "a kizárás rontotta az oldalsáv hűségét: {oldalsav_utana} a kontroll {oldalsav_elotte} helyett"
    );
    Ok(())
}
