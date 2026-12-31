//! A Mappakezelő PicasaPy-hoz mért képe (#360). A PicasaPy-oldali képeket a
//! `tests/mappakezelo_kep_picasapy.py` készíti a
//! `crates/pr-app/referencia/picasapy-mappakezelo/` mappába, két állapotban: a fa sora kijelölve
//! (`fa`), és a figyelt lista sora kijelölve (`lista`). A két
//! lista kijelölése kizárja egymást (picasa-mappakezelo.md 14.4), ezért a két állapot útvonala
//! különbözik: a PicasaPy QML ugyanazt az útvonalat mindkét oldalon kiemelné.
//!
//! A fa területe is összevetődik a PicasaPy-referenciával, mért határral. Az állapotpanel jelei
//! az eredeti Picasát követik (#662), ezért ott a jelek helyét és színét a `JELEK` tábla méri.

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
/// eltérő képpontot ad; ezért kap külön, mért határt. A figyelt sor és a gombok feliratai is a
/// vizsgált terület részei (#695). Mért 16-os / 64-es értékek: a figyelt lista 775 / 315 és
/// 722 / 219, a gombsor 1182 / 429, a maszkolt fa 365 / 334.
const HATAROK: [Hatar; 4] = [
    hatar("leiras", [274, 0, 276, 93], 4_100, 1_900),
    hatar("figyelt_lista", [274, 311, 276, 103], 800, 340),
    hatar("gombsor", [0, 414, SZEL, 36], 1_200, 429),
    maszkolt_hatar(
        "fa",
        [0, 0, 274, 414],
        450,
        380,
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

fn mappakezelo_kepet_ment(cel: &Path, allapot: &Allapot, ablak_mag: u32) -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL, ablak_mag));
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
    let mut puffer = vec![Rgb8Pixel::default(); szel * ablak_mag as usize];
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
    nev: &str,
    ki: &mut impl Write,
) -> Result<(), String> {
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
            "FELULETHUSEG: mappakezelo-{nev} terulet=0,0,{SZEL}x{MAG} kuszob={kuszob} eltero={}/{}",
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
                    "FELULETHUSEG: mappakezelo-{nev}-{} terulet={x},{y},{szel}x{mag} kuszob={kuszob} eltero={}/{}",
                    hatar.nev, elteres.eltero_pixel, mert_pixel
                )
                .map_err(|hiba| hiba.to_string())?;
            } else {
                writeln!(
                    ki,
                    "FELULETHUSEG: mappakezelo-{nev}-{} terulet={x},{y},{szel}x{mag} kuszob={kuszob} eltero={}/{} maszkolt_pixel={maszkolt_pixel}",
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
    let eredmeny = [-5_i32, 0, 5].into_iter().try_for_each(|eltolas| {
        let ablak_mag = (ABLAK_MAG as i32 + eltolas) as u32;
        ALLAPOTOK
            .iter()
            .try_for_each(|allapot| allapot_kepe_a_picasapy_szerint(&mappa, allapot, ablak_mag))
    });
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    eredmeny
}

fn allapot_kepe_a_picasapy_szerint(
    mappa: &Path,
    allapot: &Allapot,
    ablak_mag: u32,
) -> Result<(), String> {
    let nev = format!("{}-{ablak_mag}", allapot.nev);
    let cel = mappa.join(format!("picarust-mappakezelo-{nev}.png"));
    let ut = cel.clone();
    let rajzolt = *allapot;
    thread::spawn(move || mappakezelo_kepet_ment(&ut, &rajzolt, ablak_mag))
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
    let referencia_nev = format!("picasapy-mappakezelo-{}.png", allapot.nev);
    let minta = crate::kepernyokep::referencia_mappabol(
        &mappa,
        "picasapy-mappakezelo",
        &referencia_nev,
        "mappakezelo_kep_picasapy.py",
    )?;
    felulethuseget_mer(&cel, &minta, allapot, &nev, &mut std::io::stdout())
}

#[test]
fn a_hianyzo_referencia_nem_szamit_mert_sornak() -> Result<(), String> {
    let minta = Path::new("nincs-ilyen-mappa").join("picasapy-mappakezelo.png");
    let mut ki = Vec::new();
    let eredmeny = felulethuseget_mer(
        Path::new("nincs-ilyen-kep.png"),
        &minta,
        &ALLAPOTOK[0],
        ALLAPOTOK[0].nev,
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

    let eredmeny = felulethuseget_mer(
        &kep,
        &minta,
        &ALLAPOTOK[0],
        ALLAPOTOK[0].nev,
        &mut Vec::new(),
    );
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
const fn tartalom_y(ablak_mag: u32) -> u32 {
    (ablak_mag - MAG - CIMSOR) / 2 + CIMSOR
}

/// A parancssori kép dinamikus útvonalát a modell ellenőrzi. A fa itt a futtató gép valódi
/// meghajtóit és mappáit mutatja, ezért nem vethető a mintához; a fát a `fa` állapot méri.
const CLI_HATAROK: [Hatar; 3] = [
    hatar("leiras", [274, 0, 276, 93], 4_100, 1_900),
    // a listában a futtató gép útvonala áll: Linuxon legfeljebb 1600/1030, Windowson 1608/1047 mérve
    hatar("figyelt_lista", [274, 311, 276, 103], 1_700, 1_100),
    hatar("gombsor", [0, 414, SZEL, 36], 1_200, 429),
];

/// A figyelt lista első sorának belseje: a betöltött képtár útvonala rajzolódik ide.
const LISTA_ELSO_SOR: [u32; 4] = [283, 336, 258, 14];
/// Az ideiglenes munkafa útvonala a jelenlegi mappa sorában látható, de más gépen eltér.
const JELENLEGI_MAPPASOR: [u32; 4] = [283, 93, 258, 20];

/// A valódi parancssori beállítás (`--kepernyokep ... [--mappakezelo]`) képe a `futtat` hívással.
fn parancssoros_kep(
    alap: &Path,
    mappakezelo: bool,
    ablak_mag: u32,
) -> Result<image::RgbImage, String> {
    let kimenet = alap.join(format!(
        "{}-{ablak_mag}.png",
        if mappakezelo {
            "mappakezelo"
        } else {
            "foablak"
        }
    ));
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let mut argumentumok = vec![
        "--kepernyokep".to_owned(),
        szoveg(&kimenet),
        "--meret".to_owned(),
        format!("{ABLAK_SZEL}x{ablak_mag}"),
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

fn parancssoros_kep_ellenorzese(alap: &Path, ablak_mag: u32) -> Result<(), String> {
    let io_hiba = |hiba: std::io::Error| hiba.to_string();
    std::fs::create_dir_all(alap.join("keptar")).map_err(io_hiba)?;
    std::fs::create_dir_all(alap.join("gyorstar")).map_err(io_hiba)?;
    let gyoker = alap.join("keptar").to_string_lossy().into_owned();
    let scanlista = pr_scan::scanlist::write_scan_list(&[], &[gyoker], &[]);
    std::fs::write(alap.join("gyorstar").join("scanlist.txt"), scanlista).map_err(io_hiba)?;
    let vart_utvonal = alap.join("keptar").to_string_lossy().into_owned();
    let foablak = parancssoros_kep(alap, false, ablak_mag)?;
    let kep = parancssoros_kep(alap, true, ablak_mag)?;
    let kepfajl = alap.join(format!("mappakezelo-{ablak_mag}.png"));
    let kep_utvonala = crate::kepernyokep::teszt_mappakezelo_utvonal(&kepfajl)
        .ok_or("a lefényképezett CLI ablak Mappakezelő-útvonala nem került rögzítésre")?;
    if kep_utvonala != vart_utvonal {
        return Err(format!(
            "a lefényképezett CLI ablak útvonalsora: {kep_utvonala:?}, várt: {vart_utvonal:?}"
        ));
    }
    if kep.dimensions() != (ABLAK_SZEL, ablak_mag) {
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
    let tartalom =
        image::imageops::crop_imm(&kep, TARTALOM_X, tartalom_y(ablak_mag), SZEL, MAG).to_image();
    let nev = format!("cli-{ablak_mag}");
    teruletek_merese(
        &tartalom,
        &minta,
        &nev,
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
    let eredmeny = [-5_i32, 0, 5].into_iter().try_for_each(|eltolas| {
        let ablak_mag = (ABLAK_MAG as i32 + eltolas) as u32;
        parancssoros_kep_ellenorzese(&alap, ablak_mag)
    });
    std::fs::remove_dir_all(&alap).map_err(|hiba| hiba.to_string())?;
    eredmeny
}

/// Az utasítás ötsoros doboza a tartalomban: a PicasaPy-kép vizsgált sávja és a felirat színe.
const UTASITAS_SAV: [u32; 4] = [274, 0, 276, 93];
const UTASITAS_SZIN: [u8; 3] = [0x1c, 0x1b, 0x19];

/// A sáv tintás sorai a tartalom hátterén: (felső, bal, szélesség), a sáv bal felső sarkától.
fn tintasavok(sav: &image::RgbImage) -> Vec<(u32, u32, u32)> {
    let tintas = |x: u32, y: u32| {
        let kp = sav.get_pixel(x, y).0;
        kp.iter().map(|&c| u32::from(c.abs_diff(0xea))).sum::<u32>() > 60
    };
    // (felső, bal, jobb)
    let mut savok: Vec<(u32, u32, u32)> = Vec::new();
    let mut elozo_tintas = false;
    for y in 0..sav.height() {
        let oszlopok: Vec<u32> = (0..sav.width()).filter(|&x| tintas(x, y)).collect();
        let (Some(&bal), Some(&jobb)) = (oszlopok.first(), oszlopok.last()) else {
            elozo_tintas = false;
            continue;
        };
        match savok.last_mut() {
            Some(utolso) if elozo_tintas => {
                utolso.1 = utolso.1.min(bal);
                utolso.2 = utolso.2.max(jobb);
            }
            _ => savok.push((y, bal, jobb)),
        }
        elozo_tintas = true;
    }
    savok
        .into_iter()
        .map(|(felso, bal, jobb)| (felso, bal, jobb - bal + 1))
        .collect()
}

#[test]
fn a_mappakezelo_utasitasdoboz_szelessege_es_szine_egyezik_a_mappalistaval_3614_1115(
) -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL, ABLAK_MAG));
    app.set_mappakezelo_nyitva(true);

    let szel = ABLAK_SZEL as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * ABLAK_MAG as usize];
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        ablak.request_redraw();
        ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szel);
        });
    }
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = image::RgbImage::from_raw(ABLAK_SZEL, ABLAK_MAG, nyers)
        .ok_or("a próbaablak nem 1000x680")?;
    let [x, y, sav_szel, sav_mag] = UTASITAS_SAV;
    let sajat = image::imageops::crop_imm(
        &kep,
        app.get_mappakezelo_tartalom_x() as u32 + x,
        app.get_mappakezelo_tartalom_y() as u32 + y,
        sav_szel,
        sav_mag,
    )
    .to_image();
    let ref_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-mappakezelo/picasapy-mappakezelo-fa.png",
    )?;
    let py = image::open(ref_ut).map_err(|h| h.to_string())?.into_rgb8();
    let minta = image::imageops::crop_imm(&py, x, y, sav_szel, sav_mag).to_image();

    let (sorok, vart) = (tintasavok(&sajat), tintasavok(&minta));
    assert_eq!(vart.len(), 5, "a PicasaPy-minta öt sora: {vart:?}");
    assert_eq!(sorok.len(), 5, "az utasítás öt sora: {sorok:?}");
    for (i, (&(felso, bal, szelesseg), &(py_felso, py_bal, py_szel))) in
        sorok.iter().zip(&vart).enumerate()
    {
        assert!(
            felso.abs_diff(py_felso) <= 2 && bal.abs_diff(py_bal) <= 2,
            "a(z) {i}. sor helye eltér: ({bal}, {felso}), a PicasaPy-ban ({py_bal}, {py_felso})"
        );
        assert!(
            szelesseg.abs_diff(py_szel) <= 5 && szelesseg <= 232,
            "a(z) {i}. sor szélessége eltér a 232 képpontos dobozétól: {szelesseg}/{py_szel}"
        );
    }
    // a felirat a kirajzolt képen a `#1c1b19` szín, mint a Mappalista címe
    let cim = image::imageops::crop_imm(
        &kep,
        app.get_mappakezelo_tartalom_x() as u32 + 4,
        app.get_mappakezelo_tartalom_y() as u32 + 5,
        100,
        17,
    )
    .to_image();
    for (nev, terulet) in [("utasítás", &sajat), ("Mappalista", &cim)] {
        let legsotetebb = terulet
            .pixels()
            .map(|p| p.0)
            .min_by_key(|p| p.iter().map(|&c| u32::from(c)).sum::<u32>())
            .ok_or("üres terület")?;
        assert!(
            legsotetebb
                .iter()
                .zip(UTASITAS_SZIN)
                .all(|(&c, vart)| c.abs_diff(vart) <= 6),
            "a(z) {nev} felirat színe eltér: {legsotetebb:?}"
        );
    }
    Ok(())
}
