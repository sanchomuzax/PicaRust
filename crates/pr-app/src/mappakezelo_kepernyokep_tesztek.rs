//! A Mappakezelő PicasaPy-hoz mért képe (#360). A PicasaPy-oldali képeket a
//! `tests/mappakezelo_kep_picasapy.py` készíti a
//! `crates/pr-app/referencia/picasapy-mappakezelo/` mappába, két állapotban: a fa sora kijelölve
//! (`fa`), és a figyelt lista sora kijelölve (`lista`). A két
//! lista kijelölése kizárja egymást (picasa-mappakezelo.md 14.4), ezért a két állapot útvonala
//! különbözik: a PicasaPy QML ugyanazt az útvonalat mindkét oldalon kiemelné.
//!
//! A fa és az állapotpanel területe is összevetődik a PicasaPy-referenciával. A két
//! megvalósítás saját állapotjelei miatt ezeknél 5% eltérő képpont engedélyezett (#662).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;

use slint::{ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use crate::beallitas::Beallitas;
use crate::kepernyokep::{kepek_osszevetese, png_osszevetese};
use crate::{MappakezeloFigyelt, MappakezeloSor};

const ABLAK_SZEL: u32 = 1000;
const ABLAK_MAG: u32 = 680;
/// A PicasaPy ablaktartalmának mérete.
const SZEL: u32 = 550;
const MAG: u32 = 450;
/// A két oldal azonos, lemeztől független mintaútvonalai: a fa gyökérsora és a figyelt mappa.
const UT: &str = "/meres/keptar";
const FIGYELT: &str = "/meres/figyelt";

/// A párbeszéd egy rögzített állapota és a rajta mért, referencia nélkül is ismert képpontok.
#[derive(Clone, Copy)]
struct Allapot {
    nev: &'static str,
    kijelolt: &'static str,
    kijelolt_a_listaban: bool,
    allapot: &'static str,
    arc_aktiv: bool,
    hatarok: &'static [Hatar],
    /// Képpont (x, y) és a várt szín: háttér, a fa fasora, a figyelt sor, a gombkeret.
    keppontok: [(u32, u32, [u8; 3]); 4],
}

const ALLAPOTOK: [Allapot; 2] = [
    Allapot {
        nev: "fa",
        kijelolt: UT,
        kijelolt_a_listaban: false,
        allapot: "none",
        arc_aktiv: false,
        hatarok: &HATAROK,
        keppontok: [
            (1, 1, [0xea, 0xea, 0xea]),
            (200, 28, [0x25, 0x64, 0x8b]),
            (500, 336, [0xff, 0xff, 0xff]),
            (250, 418, [0xbb, 0xbb, 0xbb]),
        ],
    },
    Allapot {
        nev: "lista",
        kijelolt: FIGYELT,
        kijelolt_a_listaban: true,
        allapot: "always",
        arc_aktiv: true,
        hatarok: &HATAROK,
        keppontok: [
            (1, 1, [0xea, 0xea, 0xea]),
            (200, 28, [0xff, 0xff, 0xff]),
            (500, 336, [0x83, 0xa7, 0xbd]),
            (250, 418, [0xbb, 0xbb, 0xbb]),
        ],
    },
];

/// Egy képterület (bal, felső, szélesség, magasság) és a rajta megengedett eltérő képpontok
/// száma a 16-os és a 64-es csatornaküszöbön.
struct Hatar {
    nev: &'static str,
    terulet: [u32; 4],
    kuszob_16: usize,
    kuszob_64: usize,
    maszkok: &'static [[u32; 4]],
}

const fn hatar(nev: &'static str, terulet: [u32; 4], kuszob_16: usize, kuszob_64: usize) -> Hatar {
    Hatar {
        nev,
        terulet,
        kuszob_16,
        kuszob_64,
        maszkok: &[],
    }
}

const fn maszkolt_hatar(
    nev: &'static str,
    terulet: [u32; 4],
    kuszob_16: usize,
    kuszob_64: usize,
    maszkok: &'static [[u32; 4]],
) -> Hatar {
    Hatar {
        nev,
        terulet,
        kuszob_16,
        kuszob_64,
        maszkok,
    }
}

/// A leírás prózáján a PicasaPy és a Slint betűrajza 3941 (16-os), illetve 1795 (64-es)
/// eltérő képpontot ad; ezért kap külön, mért határt. A listaútvonalat és a gombfeliratokat
/// maszkoljuk, mert a betűk helyi képpontja nem hordoz elrendezési hibát. A gombsor 64-es
/// küszöbön mért, szöveg nélküli eltérése 429 képpont.
const HATAROK: [Hatar; 4] = [
    hatar("leiras", [274, 0, 276, 93], 4_600, 2_200),
    maszkolt_hatar(
        "figyelt_lista",
        [274, 311, 276, 103],
        800,
        340,
        &[[10, 22, 264, 20]],
    ),
    maszkolt_hatar(
        "gombsor",
        [0, 414, SZEL, 36],
        600,
        429,
        &[[272, 5, 32, 25], [372, 5, 48, 25], [476, 5, 48, 25]],
    ),
    maszkolt_hatar(
        "fa",
        [0, 0, 274, 414],
        1_800,
        600,
        &[[4, 0, 70, 20], [58, 24, 76, 24]],
    ),
];

const ZOLD: [u8; 3] = [0x3d, 0xb5, 0x3a];
const PIROS: [u8; 3] = [0xf2, 0x23, 0x23];
const KEK: [u8; 3] = [0x02, 0x8a, 0xe3];

/// Az állapotjelek 18 x 20-as doboza a tartalomban, a jel színe és a saját rajz ilyen színű
/// képpontjainak száma. A fa első sora eltávolított (piros X); a rádiósorok jele a gomb bal
/// szélétől 30 képpontra áll, ahogy az eredetiben (picasa-mappakezelo.md 1.2 és 3): zöld pipa a
/// Keresés egyszer, piros X az Eltávolítás, kék környíl a Keresés mindig.
const JELEK: [(&str, [u32; 2], [u8; 3], usize); 4] = [
    ("a fa sora", [20, 25], PIROS, 142),
    ("Keresés egyszer", [318, 161], ZOLD, 78),
    ("Eltávolítás", [318, 194], PIROS, 142),
    ("Keresés mindig", [318, 227], KEK, 114),
];

/// A jelek a mért helyükön, a saját színükben állnak: a kijelölt soron is, és a fában ugyanaz a
/// rajz, mint a rádiógomboknál.
fn jelek_ellenorzese(kep: &image::RgbImage, allapot: &str) -> Result<(), String> {
    for (nev, [x, y], szin, vart) in JELEK {
        let kapott = image::imageops::crop_imm(kep, x, y, 18, 20)
            .to_image()
            .pixels()
            .filter(|pont| pont.0 == szin)
            .count();
        if kapott != vart {
            return Err(format!(
                "{nev} jele ({allapot}): {kapott} képpont a várt {vart} helyett a {szin:?} színből"
            ));
        }
    }
    // a közönséges mappa ikonja sárga, a jel és a név között áll
    let mappa = kep.get_pixel(50, 37).0;
    if mappa != [0xfb, 0xdb, 0x6a] {
        return Err(format!("a mappaikon színe ({allapot}): {mappa:?}"));
    }
    Ok(())
}

fn mappakezelo_kepet_ment(cel: &Path, allapot: &Allapot) -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL, ABLAK_MAG));
    app.set_mappakezelo_sorok(ModelRc::new(VecModel::from(vec![MappakezeloSor {
        nev: "keptar".into(),
        ut: UT.into(),
        allapot: "none".into(),
        van_gyerek: true,
        ..MappakezeloSor::default()
    }])));
    // a felirat egy darabban áll, mint a PicasaPy listájában; a rövid utat és a záró
    // elválasztót a `mappakezelo_gyokerek.rs` próbái nézik
    app.set_mappakezelo_figyelt(ModelRc::new(VecModel::from(vec![MappakezeloFigyelt {
        ut: FIGYELT.into(),
        vege: FIGYELT.into(),
        ..MappakezeloFigyelt::default()
    }])));
    app.set_mappakezelo_kijelolt_utvonal(allapot.kijelolt.into());
    app.set_mappakezelo_kijelolt_a_listaban(allapot.kijelolt_a_listaban);
    app.set_mappakezelo_kijelolt_allapot(allapot.allapot.into());
    app.set_mappakezelo_arc_bekapcsolva(true);
    app.set_mappakezelo_arc_aktiv(allapot.arc_aktiv);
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

/// Kiírja a `FELULETHUSEG:` sorokat, és hibát ad, ha egy terület átlépi a határát. A referenciát a
/// `tests/mappakezelo_kep_picasapy.py` készíti a PicasaPy-ból.
fn felulethuseget_mer(
    kep: &Path,
    minta: &Path,
    allapot: &Allapot,
    ki: &mut impl Write,
) -> Result<(), String> {
    let nev = allapot.nev;
    if !minta.is_file() {
        return Err(format!(
            "Hiányzik a PicasaPy-referencia 'picasapy-mappakezelo/{}': {}. Előállítás: crates/pr-app/tests/mappakezelo_kep_picasapy.py",
            minta.file_name().unwrap_or_default().to_string_lossy(),
            minta.display()
        ));
    }
    for kuszob in [0, 16, 64] {
        let elteres = png_osszevetese(kep, minta, kuszob)?;
        writeln!(
            ki,
            "FELULETHUSEG: mappakezelo-{nev} kuszob={kuszob} eltero={}/{}",
            elteres.eltero_pixel, elteres.osszes_pixel
        )
        .map_err(|hiba| hiba.to_string())?;
    }
    let nyit = |ut: &Path| {
        image::open(ut)
            .map(image::DynamicImage::into_rgb8)
            .map_err(|hiba| format!("{} nem olvasható: {hiba}", ut.display()))
    };
    teruletek_merese(&nyit(kep)?, &nyit(minta)?, nev, allapot.hatarok, ki)
}

/// A határok területeinek összevetése a mintával: kiírja a `FELULETHUSEG:` sorokat, és hibát ad,
/// ha egy terület átlépi a határát.
fn teruletek_merese(
    kep: &image::RgbImage,
    minta: &image::RgbImage,
    nev: &str,
    hatarok: &[Hatar],
    ki: &mut impl Write,
) -> Result<(), String> {
    let mut tullepesek = Vec::new();
    for hatar in hatarok {
        let [x, y, szel, mag] = hatar.terulet;
        let mut sajat = image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
        let vart = image::imageops::crop_imm(minta, x, y, szel, mag).to_image();
        let maszkolt_pixel: usize = hatar
            .maszkok
            .iter()
            .map(|&[mx, my, mszel, mmag]| {
                if mx + mszel > szel || my + mmag > mag {
                    return Err(format!("{} maszkja kilóg a mérési területből", hatar.nev));
                }
                for maszk_y in my..my + mmag {
                    for maszk_x in mx..mx + mszel {
                        *sajat.get_pixel_mut(maszk_x, maszk_y) = *vart.get_pixel(maszk_x, maszk_y);
                    }
                }
                Ok(mszel as usize * mmag as usize)
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .sum();
        for (kuszob, megengedett) in [(16, hatar.kuszob_16), (64, hatar.kuszob_64)] {
            let elteres = kepek_osszevetese(&sajat, &vart, kuszob)?;
            let mert_pixel = elteres.osszes_pixel - maszkolt_pixel;
            if maszkolt_pixel == 0 {
                writeln!(
                    ki,
                    "FELULETHUSEG: mappakezelo-{nev}-{} kuszob={kuszob} eltero={}/{}",
                    hatar.nev, elteres.eltero_pixel, mert_pixel
                )
                .map_err(|hiba| hiba.to_string())?;
            } else {
                writeln!(
                    ki,
                    "FELULETHUSEG: mappakezelo-{nev}-{} kuszob={kuszob} eltero={}/{} maszkolt_pixel={maszkolt_pixel}",
                    hatar.nev, elteres.eltero_pixel, mert_pixel
                )
                .map_err(|hiba| hiba.to_string())?;
            }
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
            "a Mappakezelő ({nev}) eltér a PicasaPy képétől: {}",
            tullepesek.join("; ")
        ))
    }
}

#[test]
fn a_mappakezelo_kepe_a_picasapy_elrendezeset_koveti() -> Result<(), String> {
    let mappa = ideiglenes_mappa("kep")?;
    let eredmeny = ALLAPOTOK
        .iter()
        .try_for_each(|allapot| allapot_kepe_a_picasapy_szerint(&mappa, allapot));
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    eredmeny
}

fn allapot_kepe_a_picasapy_szerint(mappa: &Path, allapot: &Allapot) -> Result<(), String> {
    let cel = mappa.join(format!("picarust-mappakezelo-{}.png", allapot.nev));
    let ut = cel.clone();
    let rajzolt = *allapot;
    thread::spawn(move || mappakezelo_kepet_ment(&ut, &rajzolt))
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())??;
    let kep = image::open(&cel)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    // a PicasaPy-képen mért helyek; ezek referencia nélkül is ellenőriznek, és az egyik oldal
    // kiemelése mellett a másik oldalé nem látszhat
    for (x, y, szin) in allapot.keppontok {
        assert_eq!(
            kep.get_pixel(x, y).0,
            szin,
            "képpont: {x},{y} ({})",
            allapot.nev
        );
    }
    jelek_ellenorzese(&kep, allapot.nev)?;

    let mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-mappakezelo",
        "mappakezelo_kep_picasapy.py",
        None,
    )?;
    let nev = format!("picasapy-mappakezelo-{}.png", allapot.nev);
    let minta = crate::kepernyokep::referencia_mappabol(
        &mappa,
        "picasapy-mappakezelo",
        &nev,
        "mappakezelo_kep_picasapy.py",
    )?;
    felulethuseget_mer(&cel, &minta, allapot, &mut std::io::stdout())
}

#[test]
fn a_hianyzo_referencia_nem_szamit_mert_sornak() -> Result<(), String> {
    let minta = Path::new("nincs-ilyen-mappa").join("picasapy-mappakezelo.png");
    let mut ki = Vec::new();
    let eredmeny = felulethuseget_mer(
        Path::new("nincs-ilyen-kep.png"),
        &minta,
        &ALLAPOTOK[0],
        &mut ki,
    );
    let hiba = match eredmeny {
        Err(hiba) => hiba,
        Ok(()) => return Err("a hiányzó referencia nem maradhat zöld".to_owned()),
    };
    assert!(hiba.contains(&minta.display().to_string()), "{hiba}");
    assert!(hiba.contains("mappakezelo_kep_picasapy.py"), "{hiba}");
    assert!(ki.is_empty());
    Ok(())
}

#[test]
fn a_referenciatol_eltero_kep_elbukik() -> Result<(), String> {
    let mappa = ideiglenes_mappa("hatar")?;
    let (kep, minta) = (mappa.join("kep.png"), mappa.join("minta.png"));
    // a minta egyszínű, a képen egyetlen 60 x 60-as folt esik a szövegmaszktól mentes listasarokba
    let alap = image::RgbImage::from_pixel(SZEL, MAG, image::Rgb([0xea; 3]));
    alap.save(&minta).map_err(|hiba| hiba.to_string())?;
    image::RgbImage::from_fn(SZEL, MAG, |x, y| {
        if (274..334).contains(&x) && (354..414).contains(&y) {
            image::Rgb([0; 3])
        } else {
            *alap.get_pixel(x, y)
        }
    })
    .save(&kep)
    .map_err(|hiba| hiba.to_string())?;

    let eredmeny = felulethuseget_mer(&kep, &minta, &ALLAPOTOK[0], &mut Vec::new());
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;

    let hiba = eredmeny.err().ok_or("az eltérő kép átment a határon")?;
    assert!(
        hiba.contains("figyelt_lista kuszob=64: 3600 > 340"),
        "{hiba}"
    );
    assert!(!hiba.contains("gombsor kuszob"), "{hiba}");
    Ok(())
}

/// A PicasaPy-ablaktartalom bal felső sarka a parancssori kép ablakában: a panel középen áll,
/// és a tartalom a 28 képpontos címsor alatt kezdődik (`mappakezelo.slint`, `panel`).
const CIMSOR: u32 = 28;
const TARTALOM_X: u32 = (ABLAK_SZEL - SZEL) / 2;
const TARTALOM_Y: u32 = (ABLAK_MAG - MAG - CIMSOR) / 2 + CIMSOR;

/// A parancssori kép dinamikus útvonalát a modell ellenőrzi. A CLI képen a fa első, 24 pixeles
/// sora Linuxon a `/` gyökér, a Windowsos PicasaPy-referencián meghajtógyökér; ezt a sort a
/// platformkülönbség miatt maszkoljuk, a fa további részét külön, mért határral vetjük össze.
const CLI_HATAROK: [Hatar; 4] = [
    hatar("leiras", [274, 0, 276, 93], 4_600, 2_200),
    maszkolt_hatar(
        "figyelt_lista",
        [274, 311, 276, 103],
        800,
        340,
        &[[10, 22, 264, 20]],
    ),
    maszkolt_hatar(
        "gombsor",
        [0, 414, SZEL, 36],
        600,
        429,
        &[[272, 5, 32, 25], [372, 5, 48, 25], [476, 5, 48, 25]],
    ),
    maszkolt_hatar(
        "fa",
        [0, 0, 274, 414],
        1_800,
        600,
        &[[4, 0, 70, 20], [0, 24, 274, 24]],
    ),
];

/// A figyelt lista első sorának belseje: a betöltött képtár útvonala rajzolódik ide.
const LISTA_ELSO_SOR: [u32; 4] = [283, 336, 258, 14];
/// Az ideiglenes munkafa útvonala a jelenlegi mappa sorában látható, de más gépen eltér.
const JELENLEGI_MAPPASOR: [u32; 4] = [283, 93, 258, 20];

/// A valódi parancssori beállítás (`--kepernyokep ... [--mappakezelo]`) képe a `futtat` hívással.
fn parancssoros_kep(alap: &Path, mappakezelo: bool) -> Result<image::RgbImage, String> {
    let kimenet = alap.join(if mappakezelo {
        "mappakezelo.png"
    } else {
        "foablak.png"
    });
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let mut argumentumok = vec![
        "--kepernyokep".to_owned(),
        szoveg(&kimenet),
        "--meret".to_owned(),
        format!("{ABLAK_SZEL}x{ABLAK_MAG}"),
        "--kepek".to_owned(),
        szoveg(&alap.join("keptar")),
        "--gyorstar".to_owned(),
        szoveg(&alap.join("gyorstar")),
    ];
    if mappakezelo {
        argumentumok.push("--mappakezelo".to_owned());
    }
    let beallitas = Beallitas::ertelmez(argumentumok)?;
    if beallitas.kepernyokep_mappakezelo != mappakezelo {
        return Err("a --mappakezelo kapcsoló nem jutott el a beállításig".to_owned());
    }
    let cel = beallitas
        .kepernyokep
        .clone()
        .ok_or("hiányzik a képernyőkép-beállítás")?;
    thread::spawn(move || crate::kepernyokep::futtat(&beallitas, &cel))
        .join()
        .map_err(|_| "a képernyőkép-futtató szál pánikolt".to_owned())??;
    image::open(&kimenet)
        .map(image::DynamicImage::into_rgb8)
        .map_err(|hiba| hiba.to_string())
}

/// A CLI-hez azonos beállításokból épített párbeszéd kiválasztott útvonala a tényleges Slint
/// modellből jön, nem a képpontok jelenlétéből.
fn parancssoros_modell_utvonal(alap: &Path) -> Result<String, String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let gyoker = alap.join("keptar");
    let kezelo = super::MappakezeloKezelo::bekot(&app, gyoker.clone(), alap.join("gyorstar"));
    app.invoke_mappakezelo_kerve();
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while app.get_mappakezelo_betoltes() && std::time::Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        let _ = kezelo.borrow_mut().utem(&app);
        thread::sleep(std::time::Duration::from_millis(5));
    }
    if app.get_mappakezelo_betoltes() {
        return Err("a CLI útvonalsorának modellje nem töltődött be".to_owned());
    }
    let kijelolt = app.get_mappakezelo_kijelolt_utvonal().to_string();
    Ok(kijelolt)
}

fn parancssoros_kep_ellenorzese(alap: &Path) -> Result<(), String> {
    let io_hiba = |hiba: std::io::Error| hiba.to_string();
    std::fs::create_dir_all(alap.join("keptar")).map_err(io_hiba)?;
    std::fs::create_dir_all(alap.join("gyorstar")).map_err(io_hiba)?;
    let gyoker = alap.join("keptar").to_string_lossy().into_owned();
    let scanlista = pr_scan::scanlist::write_scan_list(&[], &[gyoker], &[]);
    std::fs::write(alap.join("gyorstar").join("scanlist.txt"), scanlista).map_err(io_hiba)?;
    let vart_utvonal = alap.join("keptar").to_string_lossy().into_owned();
    let modell_utvonal = parancssoros_modell_utvonal(alap)?;
    if modell_utvonal != vart_utvonal {
        return Err(format!(
            "a CLI útvonalsor modellje: {modell_utvonal:?}, várt: {vart_utvonal:?}"
        ));
    }
    let foablak = parancssoros_kep(alap, false)?;
    let kep = parancssoros_kep(alap, true)?;
    if kep.dimensions() != (ABLAK_SZEL, ABLAK_MAG) {
        return Err(format!("a rögzített kép mérete: {:?}", kep.dimensions()));
    }
    // megnyílt: a főablak elsötétül a párbeszéd mögött, a kapcsoló nélküli képen ez nincs
    if kep.get_pixel(1, 1) == foablak.get_pixel(1, 1) {
        return Err("a --mappakezelo kép háttere nem sötétült el: nem nyílt meg".to_owned());
    }
    let mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-mappakezelo",
        "mappakezelo_kep_picasapy.py",
        None,
    )?;
    let minta = crate::kepernyokep::referencia_mappabol(
        &mappa,
        "picasapy-mappakezelo",
        "picasapy-mappakezelo-fa.png",
        "mappakezelo_kep_picasapy.py",
    )?;
    let minta = image::open(&minta)
        .map_err(|h| format!("hiányzik a PicasaPy-referencia: {}: {h}", minta.display()))?
        .into_rgb8();
    let tartalom = image::imageops::crop_imm(&kep, TARTALOM_X, TARTALOM_Y, SZEL, MAG).to_image();
    teruletek_merese(
        &tartalom,
        &minta,
        "cli",
        &CLI_HATAROK,
        &mut std::io::stdout(),
    )?;
    let [x, y, szel, mag] = JELENLEGI_MAPPASOR;
    let utvonal = image::imageops::crop_imm(&tartalom, x, y, szel, mag).to_image();
    let utvonal_rajzolt = utvonal.pixels().filter(|pont| pont.0 != [0xea; 3]).count();
    if utvonal_rajzolt < 40 {
        return Err(format!(
            "a jelenlegi mappa útvonala nem látható ({utvonal_rajzolt} rajzolt képpont)"
        ));
    }
    // betöltött: a figyelt lista első sora nem üres (üres listánál tiszta fehér)
    let [x, y, szel, mag] = LISTA_ELSO_SOR;
    let sor = image::imageops::crop_imm(&tartalom, x, y, szel, mag).to_image();
    let rajzolt = sor.pixels().filter(|pont| pont.0 != [0xff; 3]).count();
    if rajzolt < 40 {
        return Err(format!(
            "a figyelt lista első sora üres ({rajzolt} rajzolt képpont): nem töltődött be"
        ));
    }
    Ok(())
}

#[test]
fn a_kepernyokep_mappakezelo_utvonala_megnyitja_betolti_es_rogziti_a_parbeszedet(
) -> Result<(), String> {
    let alap = ideiglenes_mappa("cli")?;
    let eredmeny = parancssoros_kep_ellenorzese(&alap);
    std::fs::remove_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    eredmeny
}
