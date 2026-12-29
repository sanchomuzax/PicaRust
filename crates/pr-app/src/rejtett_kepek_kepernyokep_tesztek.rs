//! A rejtett képrács és a jelszókapu felülethűségi mérése a PicasaPy képeivel (#461).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use image::RgbImage;
use pr_index::Index;

use super::Torles;
use crate::beallitas_tar;
use crate::gyujtemeny_jelszo::{Jelszo, Lenyomat};
use crate::kepernyokep::KepElteres;

include!("../tests/data/racs_keptar_mintak.rs");

const KUSZOB: u8 = 64;
const HATAR: f64 = 0.05;
const REJTETT_CELLA: (u32, u32, u32, u32) = (285, 247, 154, 118);
const RACS_BELSO: (u32, u32, u32, u32) = (272, 90, 722, 459);
const JELSZO_KAPU: (u32, u32, u32, u32) = (284, 238, 432, 205);
const JELSZO_BEALLITAS: (u32, u32, u32, u32) = (284, 220, 432, 239);
// az üres albumlista 40 képpontos súgósora alatt, mint a PicasaPy-ban (#967)
const MAPPALISTA_REJTETT_SAV: (u32, u32, u32, u32) = (0, 192, 230, 66);
const PICASAPY_REJTETT_SAV: (u32, u32, u32, u32) = (0, 214, 230, 66);

fn hex_bajtok(szoveg: &str) -> Result<Vec<u8>, String> {
    let bajtok = szoveg.as_bytes();
    if !bajtok.len().is_multiple_of(2) {
        return Err("páratlan hosszú hexa adat".to_owned());
    }
    bajtok
        .as_chunks::<2>()
        .0
        .iter()
        .map(|par| {
            let par = std::str::from_utf8(par).map_err(|hiba| hiba.to_string())?;
            u8::from_str_radix(par, 16).map_err(|hiba| hiba.to_string())
        })
        .collect()
}

fn kepernyokep_cel(
    keptar: &Path,
    gyorstar: &Path,
    kimenet: &Path,
    magassag: u32,
) -> crate::kepernyokep::KepernyokepCel {
    crate::kepernyokep::KepernyokepCel {
        gyoker: keptar.to_path_buf(),
        gyorstar: gyorstar.to_path_buf(),
        kimenet: kimenet.to_path_buf(),
        szelesseg: 1000,
        magassag,
        aktiv_mappa: Some(0),
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "resolution".to_owned(),
    }
}

fn betolt(ut: &Path) -> Result<RgbImage, String> {
    Ok(image::open(ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))?
        .into_rgb8())
}

fn kivag(kep: &RgbImage, (x, y, szel, mag): (u32, u32, u32, u32)) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

fn merd_teruletet(
    nev: &str,
    rust: &RgbImage,
    rust_terulet: (u32, u32, u32, u32),
    picasapy: &RgbImage,
    py_terulet: (u32, u32, u32, u32),
) -> Result<KepElteres, String> {
    let elteres = crate::kepernyokep::kepek_osszevetese(
        &kivag(rust, rust_terulet),
        &kivag(picasapy, py_terulet),
        KUSZOB,
    )?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: {nev} terulet={},{},{}x{} kuszob={KUSZOB} eltero={}/{}",
        rust_terulet.0,
        rust_terulet.1,
        rust_terulet.2,
        rust_terulet.3,
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(elteres)
}

fn minta_keptar_letrehoz(keptar: &Path) -> Result<(), String> {
    for minta in RACS_MINTA_KEPEK {
        let cel = keptar.join(minta.ut);
        if let Some(szulo) = cel.parent() {
            std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::write(&cel, hex_bajtok(minta.hexa)?).map_err(|hiba| hiba.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&cel)
            .and_then(|fajl| {
                fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(minta.mtime))
            })
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

fn kijelolt_mappat_olvasottra_allit(keptar: &Path, gyorstar: &Path) -> Result<(), String> {
    let mappak = pr_scan::fa_beolvas(keptar);
    crate::albumok_olvasas::AlbumForras::uj(gyorstar).olvas(&mappak);
    let mut index = Index::megnyit(&gyorstar.join(crate::munkasok::INDEX_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    index
        .olvasottra_allit(&keptar.join("2024-nyar"))
        .map_err(|hiba| hiba.to_string())
        .map(|_| ())
}

#[test]
fn a_rejtett_racs_es_jelszo_kapu_kepernyokepe_a_picasapyval_egyezik() -> Result<(), String> {
    let munkafa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .to_path_buf();
    let alap = munkafa
        .join(".tmp")
        .join(format!("pr-461-kepernyokep-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    let _tak = Torles(&alap);

    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    minta_keptar_letrehoz(&keptar)?;
    std::fs::write(
        keptar.join("2024-nyar").join(".picasa.ini"),
        "[kep-0.jpg]\nhidden=yes\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        keptar.join("2025-tel").join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let picasapy_racs_ut =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-rejtett/picasapy-rejtett-racs.png")?;
    let picasapy_kapu_ut =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-rejtett/picasapy-jelszo-kapu.png")?;
    let picasapy_racs = betolt(&picasapy_racs_ut)?;
    let picasapy_kapu = betolt(&picasapy_kapu_ut)?;

    let racs_gyorstar = gyorstar.join("racs");
    beallitas_tar::kiir(
        &racs_gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
            (
                beallitas_tar::KULCS_REJTETT_KEPEK,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
        ],
    )?;
    kijelolt_mappat_olvasottra_allit(&keptar, &racs_gyorstar)?;
    let racs_kimenet = gyorstar.join("picarust-rejtett-racs.png");
    crate::kepernyokep::keszit(&kepernyokep_cel(
        &keptar,
        &racs_gyorstar,
        &racs_kimenet,
        680,
    ))?;
    let racs_kep = betolt(&racs_kimenet)?;

    let cella_elteres = merd_teruletet(
        "rejtett-cella",
        &racs_kep,
        REJTETT_CELLA,
        &picasapy_racs,
        REJTETT_CELLA,
    )?;
    let racs_elteres = merd_teruletet(
        "rejtett-racs-belso",
        &racs_kep,
        RACS_BELSO,
        &picasapy_racs,
        RACS_BELSO,
    )?;
    let mappalista_elteres = merd_teruletet(
        "mappalista-rejtett-sav",
        &racs_kep,
        MAPPALISTA_REJTETT_SAV,
        &picasapy_racs,
        PICASAPY_REJTETT_SAV,
    )?;

    // Kontroll: ha a kép nem rejtett (nincs 0.45 halványítás), a cella jelentősen eltér.
    let lathato_keptar = alap.join("keptar-lathato");
    let lathato_gyorstar = gyorstar.join("lathato");
    minta_keptar_letrehoz(&lathato_keptar)?;
    beallitas_tar::kiir(
        &lathato_gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
        ],
    )?;
    let lathato_kimenet = gyorstar.join("picarust-lathato-racs.png");
    crate::kepernyokep::keszit(&kepernyokep_cel(
        &lathato_keptar,
        &lathato_gyorstar,
        &lathato_kimenet,
        680,
    ))?;
    let lathato_kep = betolt(&lathato_kimenet)?;
    let kontroll = crate::kepernyokep::kepek_osszevetese(
        &kivag(&lathato_kep, REJTETT_CELLA),
        &kivag(&picasapy_racs, REJTETT_CELLA),
        KUSZOB,
    )?;
    assert!(
        kontroll.eltero_arany() > 0.20,
        "a halványítás nélküli kontroll nem tért el a rejtett cellától: {}/{}",
        kontroll.eltero_pixel,
        kontroll.osszes_pixel
    );

    let kapu_gyorstar = gyorstar.join("kapu");
    let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));
    beallitas_tar::kiir(
        &kapu_gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
            (
                beallitas_tar::KULCS_REJTETT_KEPEK,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
            (
                beallitas_tar::KULCS_REJTETT_JELSZO,
                crate::mappalista_nezet::TaroltErtek::Szoveg(lenyomat.szoveg().to_owned()),
            ),
        ],
    )?;
    let kapu_kimenet = gyorstar.join("picarust-jelszo-kapu.png");
    crate::kepernyokep::keszit_rejtett_jelszo_kapu(&kepernyokep_cel(
        &keptar,
        &kapu_gyorstar,
        &kapu_kimenet,
        680,
    ))?;
    let kapu_kep = betolt(&kapu_kimenet)?;
    let kapu_elteres = merd_teruletet(
        "jelszo-kapu",
        &kapu_kep,
        JELSZO_KAPU,
        &picasapy_kapu,
        JELSZO_KAPU,
    )?;

    assert!(
        cella_elteres.egyezik(HATAR)
            && racs_elteres.egyezik(HATAR)
            && mappalista_elteres.egyezik(HATAR)
            && kapu_elteres.egyezik(HATAR),
        "felülethűségi eltérés meghaladja az 5%-ot: cella={}/{}, rács={}/{}, mappalista={}/{}, jelszókapu={}/{}",
        cella_elteres.eltero_pixel,
        cella_elteres.osszes_pixel,
        racs_elteres.eltero_pixel,
        racs_elteres.osszes_pixel,
        mappalista_elteres.eltero_pixel,
        mappalista_elteres.osszes_pixel,
        kapu_elteres.eltero_pixel,
        kapu_elteres.osszes_pixel
    );

    // Ablakmagasság-eltolás (±5 px): a rejtett cella és a középre igazított párbeszéd is stabil.
    for magassag in [675u32, 685] {
        let cella_ut = gyorstar.join(format!("picarust-cella-{magassag}.png"));
        crate::kepernyokep::keszit(&kepernyokep_cel(
            &keptar,
            &racs_gyorstar,
            &cella_ut,
            magassag,
        ))?;
        let cella_kep = betolt(&cella_ut)?;
        let cella_e = merd_teruletet(
            &format!("rejtett-cella-{magassag}"),
            &cella_kep,
            REJTETT_CELLA,
            &picasapy_racs,
            REJTETT_CELLA,
        )?;
        assert!(cella_e.egyezik(HATAR), "rejtett-cella-{magassag} > 5%");

        let mappalista_e = merd_teruletet(
            &format!("mappalista-rejtett-sav-{magassag}"),
            &cella_kep,
            MAPPALISTA_REJTETT_SAV,
            &picasapy_racs,
            PICASAPY_REJTETT_SAV,
        )?;
        assert!(
            mappalista_e.egyezik(HATAR),
            "mappalista-rejtett-mappaikon-{magassag} > 5%"
        );

        let kapu_ut = gyorstar.join(format!("picarust-kapu-{magassag}.png"));
        crate::kepernyokep::keszit_rejtett_jelszo_kapu(&kepernyokep_cel(
            &keptar,
            &kapu_gyorstar,
            &kapu_ut,
            magassag,
        ))?;
        let kapu_m = betolt(&kapu_ut)?;
        let kapu_y = (magassag - JELSZO_KAPU.3) / 2;
        let kapu_e = merd_teruletet(
            &format!("jelszo-kapu-{magassag}"),
            &kapu_m,
            (JELSZO_KAPU.0, kapu_y, JELSZO_KAPU.2, JELSZO_KAPU.3),
            &picasapy_kapu,
            JELSZO_KAPU,
        )?;
        assert!(kapu_e.egyezik(HATAR), "jelszo-kapu-{magassag} > 5%");
    }
    Ok(())
}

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

fn elteres_3x3(rust: &RgbImage, py: &RgbImage) -> Result<KepElteres, String> {
    if rust.dimensions() != py.dimensions() {
        return Err(format!(
            "eltérő méret: {:?} != {:?}",
            rust.dimensions(),
            py.dimensions()
        ));
    }
    let (szelesseg, magassag) = py.dimensions();
    let eltero_pixel = (0..magassag)
        .flat_map(|y| (0..szelesseg).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            !szomszedsagban_egyezik(rust, py, x, y) || !szomszedsagban_egyezik(py, rust, x, y)
        })
        .count();
    Ok(KepElteres {
        szelesseg,
        magassag,
        osszes_pixel: (szelesseg as usize) * (magassag as usize),
        eltero_pixel,
        max_csatorna_kulonbseg: 0,
        osszes_csatorna_elteres: 0,
    })
}

fn merd_teruletet_3x3(
    nev: &str,
    rust: &RgbImage,
    rust_terulet: (u32, u32, u32, u32),
    picasapy: &RgbImage,
    py_terulet: (u32, u32, u32, u32),
) -> Result<KepElteres, String> {
    let rust_kivagas = kivag(rust, rust_terulet);
    let py_kivagas = kivag(picasapy, py_terulet);
    let elteres = elteres_3x3(&rust_kivagas, &py_kivagas)?;
    let pixelenkenti = crate::kepernyokep::kepek_osszevetese(&rust_kivagas, &py_kivagas, KUSZOB)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: {nev} terulet={},{},{}x{} kuszob={KUSZOB} eltero={}/{}",
        rust_terulet.0,
        rust_terulet.1,
        rust_terulet.2,
        rust_terulet.3,
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG-PIXEL: {nev} terulet={},{},{}x{} kuszob={KUSZOB} eltero={}/{}",
        rust_terulet.0,
        rust_terulet.1,
        rust_terulet.2,
        rust_terulet.3,
        pixelenkenti.eltero_pixel,
        pixelenkenti.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(elteres)
}

#[test]
fn a_rejtett_fejlec_helyimenu_es_beallitas_kepernyokepe_a_picasapyval_egyezik() -> Result<(), String>
{
    let munkafa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .to_path_buf();
    let alap = munkafa
        .join(".tmp")
        .join(format!("pr-526-kepernyokep-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    let _tak = Torles(&alap);

    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    minta_keptar_letrehoz(&keptar)?;
    std::fs::write(
        keptar.join("2024-nyar").join(".picasa.ini"),
        "[kep-0.jpg]\nhidden=yes\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        keptar.join("2025-tel").join(".picasa.ini"),
        "[Picasa]\nP2category=Hidden Folders\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    beallitas_tar::kiir(
        &gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
            (
                beallitas_tar::KULCS_REJTETT_KEPEK,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
        ],
    )?;

    let py_menu_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-rejtett/picasapy-rejtett-helyimenu.png",
    )?;
    let py_beallitas_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-rejtett/picasapy-jelszo-beallitas.png",
    )?;
    let py_menu = betolt(&py_menu_ut)?;
    let py_beallitas = betolt(&py_beallitas_ut)?;

    let menu_kimenet = gyorstar.join("picarust-rejtett-helyimenu.png");
    let beallitas_kimenet = gyorstar.join("picarust-jelszo-beallitas.png");
    let (menu_x, menu_y) = crate::kepernyokep::keszit_rejtett_fejlec_menu_es_beallitas(
        &kepernyokep_cel(&keptar, &gyorstar, &menu_kimenet, 680),
        &menu_kimenet,
        &beallitas_kimenet,
    )?;
    let menu_kep = betolt(&menu_kimenet)?;
    let beallitas_kep = betolt(&beallitas_kimenet)?;

    let (menu_szel, menu_mag) = py_menu.dimensions();
    let menu_elteres = merd_teruletet_3x3(
        "rejtett-fejlec-helyimenu",
        &menu_kep,
        (menu_x, menu_y, menu_szel, menu_mag),
        &py_menu,
        (0, 0, menu_szel, menu_mag),
    )?;
    let beallitas_elteres = merd_teruletet(
        "rejtett-jelszo-beallitas",
        &beallitas_kep,
        JELSZO_BEALLITAS,
        &py_beallitas,
        JELSZO_BEALLITAS,
    )?;

    assert!(
        menu_elteres.egyezik(HATAR) && beallitas_elteres.egyezik(HATAR),
        "felülethűségi eltérés meghaladja az 5%-ot: helyimenu={}/{}, beallitas={}/{}",
        menu_elteres.eltero_pixel,
        menu_elteres.osszes_pixel,
        beallitas_elteres.eltero_pixel,
        beallitas_elteres.osszes_pixel
    );
    Ok(())
}

const ALBUM_INI: &str = "[.album:nyaralas]\nname=Nyaralás\ntoken=nyaralas\n";
const ALBUMSOROK: (u32, u32, u32, u32) = (0, 86, 230, 44);

#[test]
fn az_album_darabszama_rejtett_kepekkel_a_picasapyval_egyezik() -> Result<(), String> {
    let alap = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?
        .join(".tmp")
        .join(format!("pr-539-kepernyokep-{}", std::process::id()));
    if alap.exists() {
        std::fs::remove_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    let _tak = Torles(&alap);

    // A referenciát a `tests/albumok_rejtett_kep_picasapy.py` készíti ugyanerről a képtárról.
    let keptar = alap.join("keptar");
    let gyorstar = alap.join("gyorstar");
    minta_keptar_letrehoz(&keptar)?;
    std::fs::write(
        keptar.join("2024-nyar").join(".picasa.ini"),
        format!(
            "[kep-0.jpg]\nhidden=yes\n{ALBUM_INI}[kep-1.jpg]\nalbums=nyaralas\n\
             [kep-2.jpg]\nalbums=nyaralas\n"
        ),
    )
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        keptar.join("2025-tel").join(".picasa.ini"),
        format!("[Picasa]\nP2category=Hidden Folders\n{ALBUM_INI}[tel-0.jpg]\nalbums=nyaralas\n"),
    )
    .map_err(|hiba| hiba.to_string())?;
    beallitas_tar::kiir(
        &gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
            (
                beallitas_tar::KULCS_REJTETT_KEPEK,
                crate::mappalista_nezet::TaroltErtek::Logikai(true),
            ),
        ],
    )?;
    kijelolt_mappat_olvasottra_allit(&keptar, &gyorstar)?;
    let picasapy = betolt(&crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-albumok-rejtett/picasapy-albumok-rejtett.png",
    )?)?;

    let kimenet = gyorstar.join("picarust-albumok-rejtett.png");
    crate::kepernyokep::keszit(&kepernyokep_cel(&keptar, &gyorstar, &kimenet, 680))?;
    let elteres = merd_teruletet(
        "albumsorok-rejtettekkel",
        &betolt(&kimenet)?,
        ALBUMSOROK,
        &picasapy,
        ALBUMSOROK,
    )?;
    assert!(
        elteres.egyezik(HATAR),
        "albumsorok-rejtettekkel > 5%: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}
