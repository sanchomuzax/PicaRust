//! A Mappakezelő PicasaPy-hoz mért képe (#360). A PicasaPy-oldali képet a
//! `tests/mappakezelo_kep_picasapy.py` készíti a `.meres/picasapy-mappakezelo/` mappába.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

use slint::{ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};

use crate::kepernyokep::{kepek_osszevetese, png_osszevetese};
use crate::MappakezeloSor;

const ABLAK_SZEL: u32 = 1000;
const ABLAK_MAG: u32 = 680;
/// A PicasaPy ablaktartalmának mérete.
const SZEL: u32 = 550;
const MAG: u32 = 450;
/// A két oldal azonos, lemeztől független mintaútvonala.
const UT: &str = "/meres/keptar";

/// Egy képterület (bal, felső, szélesség, magasság) és a rajta megengedett eltérő képpontok
/// száma a 16-os és a 64-es csatornaküszöbön.
struct Hatar {
    nev: &'static str,
    terulet: [u32; 4],
    kuszob_16: usize,
    kuszob_64: usize,
}

const fn hatar(nev: &'static str, terulet: [u32; 4], kuszob_16: usize, kuszob_64: usize) -> Hatar {
    Hatar {
        nev,
        terulet,
        kuszob_16,
        kuszob_64,
    }
}

/// A mért maradék a betűrajzolás (Slint és Qt) és a terméknév eltérése, kb. negyedrésznyi
/// ráhagyással. Egy elcsúszott felirat vagy vezérlő a saját területén átlépi a határt.
/// Határt lazítani nem szabad: nagyobb eltérésnél az elrendezés a hibás.
const HATAROK: [Hatar; 6] = [
    hatar("egesz", [0, 0, SZEL, MAG], 10_000, 4_700),
    hatar("fa", [0, 0, 274, 414], 560, 220),
    hatar("leiras", [274, 0, 276, 93], 4_600, 2_200),
    hatar("allapot", [274, 93, 276, 218], 3_300, 1_700),
    hatar("figyelt", [274, 311, 276, 103], 800, 300),
    hatar("gombsor", [0, 414, SZEL, 36], 520, 220),
];

fn mappakezelo_kepet_ment(cel: &Path) -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL, ABLAK_MAG));
    app.set_mappakezelo_sorok(ModelRc::new(VecModel::from(vec![MappakezeloSor {
        nev: "keptar".into(),
        ut: UT.into(),
        allapot: "always".into(),
        van_gyerek: true,
        ..MappakezeloSor::default()
    }])));
    app.set_mappakezelo_figyelt(ModelRc::new(VecModel::from(vec![SharedString::from(UT)])));
    app.set_mappakezelo_kijelolt_utvonal(UT.into());
    app.set_mappakezelo_kijelolt_allapot("always".into());
    app.set_mappakezelo_arc_bekapcsolva(true);
    app.set_mappakezelo_arc_aktiv(true);
    app.set_mappakezelo_nyitva(true);

    let szel = ABLAK_SZEL as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * ABLAK_MAG as usize];
    // két rajz: a ListView sorai az elsőnél jönnek létre
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        ablak.request_redraw();
        ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szel);
        });
    }
    let (x, y) = (
        app.get_mappakezelo_tartalom_x() as u32,
        app.get_mappakezelo_tartalom_y() as u32,
    );
    let kep = image::RgbImage::from_fn(SZEL, MAG, |kx, ky| {
        let pont = puffer[(y + ky) as usize * szel + (x + kx) as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    });
    kep.save(cel).map_err(|hiba| hiba.to_string())
}

fn munkafa() -> Result<&'static Path, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or_else(|| "nem található a munkafa gyökere".to_owned())
}

fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
    let mappa = munkafa()?
        .join(".tmp")
        .join(format!("pr-360-{nev}-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    Ok(mappa)
}

/// Kiírja a `FELULETHUSEG:` sorokat, és hibát ad, ha egy terület átlépi a határát. A hiányzó
/// referenciát hangosan jelzi (a `.meres` a gitből kizárt, ezért tiszta munkafában hiányzik).
fn felulethuseget_mer(kep: &Path, minta: &Path, ki: &mut impl Write) -> Result<(), String> {
    let irt = |hiba: std::io::Error| hiba.to_string();
    if !minta.is_file() {
        return writeln!(
            ki,
            "\n!!! FELULETHUSEG NINCS MERVE: mappakezelo - hiányzik a PicasaPy-referencia:\n\
             !!!   {}\n\
             !!! Előállítás: crates/pr-app/tests/mappakezelo_kep_picasapy.py \
             --kimenet .meres/picasapy-mappakezelo\n",
            minta.display()
        )
        .map_err(irt);
    }
    for kuszob in [0, 16, 64] {
        let elteres = png_osszevetese(kep, minta, kuszob)?;
        writeln!(
            ki,
            "FELULETHUSEG: mappakezelo kuszob={kuszob} eltero={}/{}",
            elteres.eltero_pixel, elteres.osszes_pixel
        )
        .map_err(irt)?;
    }
    let nyit = |ut: &Path| {
        image::open(ut)
            .map(image::DynamicImage::into_rgb8)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))
    };
    let (kep, minta) = (nyit(kep)?, nyit(minta)?);
    let mut tullepesek = Vec::new();
    for hatar in &HATAROK {
        let [x, y, szel, mag] = hatar.terulet;
        let sajat = image::imageops::crop_imm(&kep, x, y, szel, mag).to_image();
        let vart = image::imageops::crop_imm(&minta, x, y, szel, mag).to_image();
        for (kuszob, megengedett) in [(16, hatar.kuszob_16), (64, hatar.kuszob_64)] {
            let elteres = kepek_osszevetese(&sajat, &vart, kuszob)?;
            writeln!(
                ki,
                "FELULETHUSEG: mappakezelo-{} kuszob={kuszob} eltero={}/{}",
                hatar.nev, elteres.eltero_pixel, elteres.osszes_pixel
            )
            .map_err(irt)?;
            if elteres.eltero_pixel > megengedett {
                tullepesek.push(format!(
                    "{} kuszob={kuszob}: {} > {megengedett}",
                    hatar.nev, elteres.eltero_pixel
                ));
            }
        }
    }
    if tullepesek.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "a Mappakezelő eltér a PicasaPy képétől: {}",
            tullepesek.join("; ")
        ))
    }
}

#[test]
fn a_mappakezelo_kepe_a_picasapy_elrendezeset_koveti() -> Result<(), String> {
    let mappa = ideiglenes_mappa("kep")?;
    let cel = mappa.join("picarust-mappakezelo.png");
    let ut = cel.clone();
    thread::spawn(move || mappakezelo_kepet_ment(&ut))
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())??;

    let kep = image::open(&cel)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    // a PicasaPy-képen mért helyek: háttér, kijelölt fasor, kijelölt figyelt mappa, gombkeret;
    // ezek referencia nélkül is ellenőriznek
    for (x, y, szin) in [
        (1, 1, [0xea, 0xea, 0xea]),
        (200, 28, [0x25, 0x64, 0x8b]),
        (500, 336, [0x83, 0xa7, 0xbd]),
        (250, 418, [0xbb, 0xbb, 0xbb]),
    ] {
        assert_eq!(kep.get_pixel(x, y).0, szin, "képpont: {x},{y}");
    }

    let minta = munkafa()?
        .join(".meres")
        .join("picasapy-mappakezelo")
        .join("picasapy-mappakezelo.png");
    let eredmeny = felulethuseget_mer(&cel, &minta, &mut std::io::stdout());
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    eredmeny
}

#[test]
fn a_hianyzo_referencia_jol_lathato_uzenetet_ad() -> Result<(), String> {
    let minta = Path::new("nincs-ilyen-mappa").join("picasapy-mappakezelo.png");
    let mut ki = Vec::new();
    felulethuseget_mer(Path::new("nincs-ilyen-kep.png"), &minta, &mut ki)?;
    let uzenet = String::from_utf8(ki).map_err(|hiba| hiba.to_string())?;
    assert!(uzenet.contains("FELULETHUSEG NINCS MERVE"), "{uzenet}");
    assert!(uzenet.contains(&minta.display().to_string()), "{uzenet}");
    // a hiányjelzés nem számíthat mért sornak az átvételnél
    assert!(!uzenet.contains("eltero="), "{uzenet}");
    Ok(())
}

#[test]
fn a_referenciatol_eltero_kep_elbukik() -> Result<(), String> {
    let mappa = ideiglenes_mappa("hatar")?;
    let (kep, minta) = (mappa.join("kep.png"), mappa.join("minta.png"));
    // a minta egyszínű, a képen egyetlen, a leírás területére eső 60 x 60-as folt tér el
    let alap = image::RgbImage::from_pixel(SZEL, MAG, image::Rgb([0xea; 3]));
    alap.save(&minta).map_err(|hiba| hiba.to_string())?;
    image::RgbImage::from_fn(SZEL, MAG, |x, y| {
        if (300..360).contains(&x) && (10..70).contains(&y) {
            image::Rgb([0; 3])
        } else {
            *alap.get_pixel(x, y)
        }
    })
    .save(&kep)
    .map_err(|hiba| hiba.to_string())?;

    let eredmeny = felulethuseget_mer(&kep, &minta, &mut Vec::new());
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;

    let hiba = eredmeny.err().ok_or("az eltérő kép átment a határon")?;
    assert!(hiba.contains("leiras kuszob=64: 3600 > 2200"), "{hiba}");
    assert!(!hiba.contains("allapot"), "{hiba}");
    Ok(())
}
