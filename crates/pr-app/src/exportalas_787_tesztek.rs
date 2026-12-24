//! Az export metaadat-frissítésének próbái (#787) a PicasaPy futtatott mércéjéhez igazítva.

use super::*;
use image::RgbImage;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

struct Tar(PathBuf);

impl Tar {
    fn uj(nev: &str) -> Result<Self, String> {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let gyoker =
            std::env::temp_dir().join(format!("pr-exp787-{nev}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(gyoker.join("forras")).map_err(|e| e.to_string())?;
        Ok(Self(gyoker))
    }

    fn f(&self, nev: &str) -> PathBuf {
        self.0.join("forras").join(nev)
    }

    fn cel(&self) -> PathBuf {
        self.0.join("cel")
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn kep(ut: &Path, szel: u32, mag: u32) -> Result<(), String> {
    let kep = RgbImage::from_fn(szel, mag, |x, y| {
        let (r, g) = ((x * 255 / szel.max(1)) as u8, (y * 255 / mag.max(1)) as u8);
        image::Rgb([r, g, 128])
    });
    kep.save(ut).map_err(|e| e.to_string())
}

fn meret(ut: &Path) -> Result<(u32, u32), String> {
    image::image_dimensions(ut).map_err(|e| e.to_string())
}

fn bajtok(ut: &Path) -> Result<Vec<u8>, String> {
    fs::read(ut).map_err(|e| e.to_string())
}

fn merettel(max: u32) -> Beallitasok {
    Beallitasok {
        max_meret: Some(max),
        ..Beallitasok::default()
    }
}

fn szegmens(marker: u8, torzs: &[u8]) -> Vec<u8> {
    let mut ki = vec![0xFF, marker];
    ki.extend_from_slice(&u16::try_from(torzs.len() + 2).unwrap_or(0).to_be_bytes());
    ki.extend_from_slice(torzs);
    ki
}

fn szegmensekkel(jpeg: &[u8], szegmensek: &[Vec<u8>]) -> Vec<u8> {
    let pont = 4 + usize::from(u16::from_be_bytes([jpeg[4], jpeg[5]]));
    let mut ki = jpeg[..pont].to_vec();
    szegmensek.iter().for_each(|s| ki.extend_from_slice(s));
    ki.extend_from_slice(&jpeg[pont..]);
    ki
}

fn bejegyzes(tag: u16, tipus: u16, darab: u32, ertek: &[u8]) -> Vec<u8> {
    let mut ki = [tag.to_le_bytes(), tipus.to_le_bytes()].concat();
    ki.extend_from_slice(&darab.to_le_bytes());
    ki.extend_from_slice(ertek);
    ki.resize(12, 0);
    ki
}

fn tabla(mezok: &[(u16, u16, u32, u32)], kov: u32) -> Vec<u8> {
    let mut ki = (mezok.len() as u16).to_le_bytes().to_vec();
    for (tag, tipus, db, ertek) in mezok {
        ki.extend(bejegyzes(*tag, *tipus, *db, &ertek.to_le_bytes()));
    }
    ki.extend(kov.to_le_bytes());
    ki
}

fn tiff_szm(tiff: &[u8], h: usize, n: usize) -> u32 {
    let mut e = 0;
    for x in tiff[h..h + n].iter().rev() {
        e = (e << 8) | u32::from(*x);
    }
    e
}

fn ifd_bejegyzesek(tiff: &[u8], ifd: usize) -> Vec<(u16, u16, u32, u32)> {
    let db = tiff_szm(tiff, ifd, 2) as usize;
    (0..db)
        .map(|i| {
            let h = ifd + 2 + i * 12;
            (
                tiff_szm(tiff, h, 2) as u16,
                tiff_szm(tiff, h + 2, 2) as u16,
                tiff_szm(tiff, h + 4, 4),
                tiff_szm(tiff, h + 8, 4),
            )
        })
        .collect()
}

fn exif_szegmens_a_kimenetbol(jpeg: &[u8]) -> Option<Vec<u8>> {
    super::metaadat::szegmensek(jpeg)
        .into_iter()
        .find(|(m, s)| *m == 0xE1 && s.get(4..).is_some_and(|t| t.starts_with(b"Exif\0\0")))
        .map(|(_, s)| s.to_vec())
}

fn xmp_szegmens_a_kimenetbol(jpeg: &[u8]) -> Option<String> {
    super::metaadat::szegmensek(jpeg)
        .into_iter()
        .find(|(m, s)| {
            *m == 0xE1
                && s.get(4..)
                    .is_some_and(|t| t.starts_with(b"http://ns.adobe.com/xap/1.0/\0"))
        })
        .map(|(_, s)| String::from_utf8_lossy(&s[4 + 29..]).into_owned())
}

#[test]
fn tdd787_1_long_tipusu_meretmezo_helyben_irodik_tipustartassal() -> Result<(), String> {
    let tar = Tar::uj("long")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    // IFD0: 0x0131, 0x0132, 0x013B, 0x8769 -> Exif: 0x9000, 0xA002 (LONG), 0xA003 (LONG)
    let ifd0_h = 8usize;
    let ifd0_len = 2 + 4 * 12 + 4; // 54 -> 62
    let sw_off = 62u32; // 9 byte
    let dt_off = 72u32; // 20 byte
    let ar_off = 92u32; // 9 byte
    let exif_h = 102u32;
    let ifd0 = tabla(
        &[
            (0x0131, 2, 9, sw_off),
            (0x0132, 2, 20, dt_off),
            (0x013B, 2, 9, ar_off),
            (0x8769, 4, 1, exif_h),
        ],
        0,
    );
    let exif_ifd = tabla(
        &[
            (0x9000, 7, 4, u32::from_le_bytes(*b"0220")),
            (0xA002, 4, 1, 640),
            (0xA003, 4, 1, 480),
        ],
        0,
    );
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&ifd0);
    assert_eq!(torzs.len(), sw_off as usize);
    torzs.extend_from_slice(b"PicaTest\0\0");
    assert_eq!(torzs.len(), dt_off as usize);
    torzs.extend_from_slice(b"2020:01:02 03:04:05\0");
    assert_eq!(torzs.len(), ar_off as usize);
    torzs.extend_from_slice(b"PicaTest\0\0");
    assert_eq!(torzs.len(), exif_h as usize);
    torzs.extend_from_slice(&exif_ifd);
    let _ = ifd0_h + ifd0_len;

    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("kep.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("kep.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(320),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("kep.jpg"))?;
    let exif_ki = exif_szegmens_a_kimenetbol(&ki).ok_or("hiányzik az EXIF")?;
    let tiff = &exif_ki[10..];
    let ifd0_be = ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize);
    let exif_mut = ifd0_be
        .iter()
        .find(|b| b.0 == 0x8769)
        .ok_or("nincs 0x8769")?
        .3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_mut);
    let x = exif_be
        .iter()
        .find(|b| b.0 == 0xA002)
        .ok_or("nincs 0xA002")?;
    let y = exif_be
        .iter()
        .find(|b| b.0 == 0xA003)
        .ok_or("nincs 0xA003")?;
    assert_eq!(
        (x.1, x.2, x.3),
        (4, 1, 320),
        "PixelXDimension LONG maradjon"
    );
    assert_eq!(
        (y.1, y.2, y.3),
        (4, 1, 240),
        "PixelYDimension LONG maradjon"
    );
    Ok(())
}

#[test]
fn tdd787_2_dupla_nem_irando_mezo_nem_dobja_el_a_frissitest() -> Result<(), String> {
    let tar = Tar::uj("dupla-nem-irando")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    // IFD0-ban duplan van 0x0131 (Software, csak_ha_hianyzik), Exif-ben duplan 0x9003 (csak_ha_hianyzik)
    let sw1_off = 8 + 5 * 12 + 6; // 74
    let sw2_off = 82u32;
    let dt_off = 90u32;
    let exif_h = 110u32;
    let dt1_off = exif_h + 2 + 4 * 12 + 4; // 164
    let dt2_off = dt1_off + 20;
    let ifd0 = tabla(
        &[
            (0x0131, 2, 7, sw1_off as u32),
            (0x0131, 2, 7, sw2_off),
            (0x0132, 2, 20, dt_off),
            (0x013B, 2, 7, sw1_off as u32),
            (0x8769, 4, 1, exif_h),
        ],
        0,
    );
    let exif_ifd = tabla(
        &[
            (0x9000, 7, 4, u32::from_le_bytes(*b"0220")),
            (0x9003, 2, 20, dt1_off),
            (0x9003, 2, 20, dt2_off),
            (0xA002, 3, 1, 640),
        ],
        0,
    );
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&ifd0);
    torzs.extend_from_slice(b"Kamera\0\0");
    torzs.extend_from_slice(b"Gyarto\0\0");
    torzs.extend_from_slice(b"2020:01:02 03:04:05\0");
    assert_eq!(torzs.len(), exif_h as usize);
    torzs.extend_from_slice(&exif_ifd);
    torzs.extend_from_slice(b"2018:01:01 00:00:00\0");
    torzs.extend_from_slice(b"2019:02:02 00:00:00\0");

    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("kep.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("kep.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(320),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("kep.jpg"))?;
    let exif_ki = exif_szegmens_a_kimenetbol(&ki).ok_or("hiányzik az EXIF")?;
    let tiff = &exif_ki[10..];
    let ifd0_be = ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize);
    // DateTime frissült, a dupla Software megmaradt
    let dt_pos = ifd0_be
        .iter()
        .find(|b| b.0 == 0x0132)
        .ok_or("nincs 0x0132")?
        .3 as usize;
    assert_ne!(&tiff[dt_pos..dt_pos + 19], b"2020:01:02 03:04:05");
    assert_eq!(ifd0_be.iter().filter(|b| b.0 == 0x0131).count(), 2);
    // PixelXDimension / PixelYDimension frissült és a dupla 0x9003 megmaradt
    let exif_mut = ifd0_be
        .iter()
        .find(|b| b.0 == 0x8769)
        .ok_or("nincs 0x8769")?
        .3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_mut);
    assert_eq!(exif_be.iter().filter(|b| b.0 == 0x9003).count(), 2);
    assert_eq!(
        exif_be.iter().find(|b| b.0 == 0xA002).map(|b| b.3),
        Some(320)
    );
    assert_eq!(
        exif_be.iter().find(|b| b.0 == 0xA003).map(|b| b.3),
        Some(240)
    );
    Ok(())
}

#[test]
fn tdd787_3_gps_es_interop_tabla_vedett_es_interop_letrejon() -> Result<(), String> {
    let tar = Tar::uj("gps-interop")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    // IFD0-ban a DateTime (0x0132) eltolása szándékosan a GPS-táblára mutat: helyben írás
    // helyett át kell helyezni, így a GPS és az Interop érintetlen marad.
    let gps_h = 8 + 2 + 5 * 12 + 4; // 74
    let gps_ifd = tabla(&[(0x0000, 1, 4, u32::from_le_bytes([2, 3, 0, 0]))], 0); // 18 byte -> 92
    let exif_h = 92u32;
    let exif_ifd = tabla(&[(0xA005, 4, 1, 92 + 18)], 0); // Interop 110
    let interop_ifd = tabla(&[(0x0001, 2, 4, u32::from_le_bytes(*b"R98\0"))], 0); // 18 byte -> 128
    let ifd0 = tabla(
        &[
            (0x0131, 2, 9, 128),
            (0x0132, 2, 20, gps_h as u32), // átfed a GPS-táblával! (legalább 20 bájt)
            (0x013B, 2, 9, 128),
            (0x8769, 4, 1, exif_h),
            (0x8825, 4, 1, gps_h as u32),
        ],
        0,
    );
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&ifd0);
    assert_eq!(torzs.len(), gps_h);
    torzs.extend_from_slice(&gps_ifd);
    assert_eq!(torzs.len(), exif_h as usize);
    torzs.extend_from_slice(&exif_ifd);
    torzs.extend_from_slice(&interop_ifd);
    torzs.extend_from_slice(b"PicaTest\0\0");

    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("kep.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: tar.f("kep.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(320),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("kep.jpg"))?;
    let exif_ki = exif_szegmens_a_kimenetbol(&ki).ok_or("hiányzik az EXIF")?;
    let tiff = &exif_ki[10..];
    let ifd0_be = ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize);
    // A GPS-tábla eredeti helyén érintetlen maradt
    let gps_mut = ifd0_be.iter().find(|b| b.0 == 0x8825).ok_or("nincs GPS")?.3 as usize;
    assert_eq!(gps_mut, gps_h);
    let gps_be = ifd_bejegyzesek(tiff, gps_mut);
    assert_eq!(
        gps_be.iter().find(|b| b.0 == 0x0000).map(|b| b.3),
        Some(u32::from_le_bytes([2, 3, 0, 0]))
    );
    // Az Interop IFD megvan a régi (0x0001) és az új mezőkkel (0x0002, 0x1001, 0x1002)
    let exif_mut = ifd0_be
        .iter()
        .find(|b| b.0 == 0x8769)
        .ok_or("nincs 0x8769")?
        .3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_mut);
    let interop_mut = exif_be
        .iter()
        .find(|b| b.0 == 0xA005)
        .ok_or("nincs Interop")?
        .3 as usize;
    let interop_be = ifd_bejegyzesek(tiff, interop_mut);
    assert_eq!(
        interop_be.iter().find(|b| b.0 == 0x0001).map(|b| b.3),
        Some(u32::from_le_bytes(*b"R98\0"))
    );
    assert_eq!(
        interop_be.iter().find(|b| b.0 == 0x0002).map(|b| b.3),
        Some(u32::from_le_bytes(*b"0100"))
    );
    assert_eq!(
        interop_be
            .iter()
            .find(|b| b.0 == 0x1001)
            .map(|b| (b.1, b.3)),
        Some((4, 640))
    );
    assert_eq!(
        interop_be
            .iter()
            .find(|b| b.0 == 0x1002)
            .map(|b| (b.1, b.3)),
        Some((4, 480))
    );
    Ok(())
}

#[test]
fn tdd787_4_uj_belyegkep_300_folott_es_vagott_forras_belyegkep_torlese() -> Result<(), String> {
    let tar = Tar::uj("belyegkep")?;
    kep(&tar.f("nagy.jpg"), 640, 480)?;
    kep(&tar.f("hatar.jpg"), 400, 300)?;
    // 1) 640x480 -> 480x360 (mindkét oldal > 300): új IFD1 160x120-as Lanczos-3 bélyegképpel
    let j = exportal(
        &[Elem {
            forras: tar.f("nagy.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(480),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("nagy.jpg"))?;
    let exif_ki = exif_szegmens_a_kimenetbol(&ki).ok_or("hiányzik az EXIF")?;
    let tiff = &exif_ki[10..];
    let ifd0_h = tiff_szm(tiff, 4, 4) as usize;
    let ifd0_db = tiff_szm(tiff, ifd0_h, 2) as usize;
    let ifd1_h = tiff_szm(tiff, ifd0_h + 2 + ifd0_db * 12, 4) as usize;
    assert_ne!(ifd1_h, 0, "300 képpont fölött kell IFD1 bélyegkép");
    let ifd1_be = ifd_bejegyzesek(tiff, ifd1_h);
    let tagek: Vec<u16> = ifd1_be.iter().map(|b| b.0).collect();
    assert_eq!(tagek, [0x0103, 0x011A, 0x011B, 0x0128, 0x0201, 0x0202]);
    let kep_off = ifd1_be[4].3 as usize;
    let kep_len = ifd1_be[5].3 as usize;
    let belyeg = image::load_from_memory(&tiff[kep_off..kep_off + kep_len])
        .map_err(|e| e.to_string())?
        .to_rgb8();
    assert_eq!(belyeg.dimensions(), (160, 120));

    // 2) 400x300 (egyik oldal sem > 300): nincs IFD1
    let cel_hatar = tar.0.join("cel-hatar");
    exportal(
        &[Elem {
            forras: tar.f("hatar.jpg"),
            taken_at_override: None,
        }],
        &cel_hatar,
        &Beallitasok::default(),
    );
    // másolható=true ha nincs szerkesztés, ezért adjunk egy vágást hogy újrakódoljon
    fs::write(
        tar.f(".picasa.ini"),
        "[hatar.jpg]\ncrop=rect64(00000000ffffffff)\nfilters=crop64=1,00000000ffffffff;\n",
    )
    .map_err(|e| e.to_string())?;
    let cel_hatar2 = tar.0.join("cel-hatar2");
    exportal(
        &[Elem {
            forras: tar.f("hatar.jpg"),
            taken_at_override: None,
        }],
        &cel_hatar2,
        &Beallitasok::default(),
    );
    let ki_hatar = bajtok(&cel_hatar2.join("hatar.jpg"))?;
    let exif_hatar = exif_szegmens_a_kimenetbol(&ki_hatar).ok_or("nincs EXIF")?;
    let tiff_h = &exif_hatar[10..];
    let h0 = tiff_szm(tiff_h, 4, 4) as usize;
    let d0 = tiff_szm(tiff_h, h0, 2) as usize;
    assert_eq!(
        tiff_szm(tiff_h, h0 + 2 + d0 * 12, 4),
        0,
        "300-nal nincs IFD1"
    );

    // 3) Vágott képnél dupla írandó mezővel (0x0132 duplán, a tájolás tartalék útja)
    // a forrás bélyegképének bájtjai semmilyen ágon nem maradhatnak a kimenetben!
    let marker = b"FORRAS_BELYEGKEP_TITKOS_BAJTOK_9876543210";
    let dt_off = 8 + 2 + 2 * 12 + 4; // 38
    let ifd1_forras = dt_off + 20; // 58
    let marker_off = ifd1_forras + 2 + 2 * 12 + 4; // 88
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&tabla(
        &[
            (0x0132, 2, 20, dt_off as u32),
            (0x0132, 2, 20, dt_off as u32),
        ],
        ifd1_forras as u32,
    ));
    torzs.extend_from_slice(b"2020:01:02 03:04:05\0");
    torzs.extend_from_slice(&tabla(
        &[
            (0x0201, 4, 1, marker_off as u32),
            (0x0202, 4, 1, marker.len() as u32),
        ],
        0,
    ));
    torzs.extend_from_slice(marker);
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("vagott.jpg"),
        szegmensekkel(&bajtok(&tar.f("nagy.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        tar.f(".picasa.ini"),
        "[vagott.jpg]\ncrop=rect64(000000008000ffff)\nfilters=crop64=1,000000008000ffff;\n",
    )
    .map_err(|e| e.to_string())?;

    let cel_vagott = tar.0.join("cel-vagott");
    exportal(
        &[Elem {
            forras: tar.f("vagott.jpg"),
            taken_at_override: None,
        }],
        &cel_vagott,
        &merettel(200),
    );
    let ki_vagott = bajtok(&cel_vagott.join("vagott.jpg"))?;
    assert!(
        !ki_vagott.windows(marker.len()).any(|w| w == marker),
        "a forrás bélyegképének bájtjainak a tartalék úton is el kell tűnniük"
    );

    // 4) Lanczos-3 kicsinyített pixelek pontos egyezése a PicasaPy futtatott értékeivel
    let minta_640 = RgbImage::from_fn(640, 480, |x, y| {
        image::Rgb([(x * 255 / 640) as u8, (y * 255 / 480) as u8, 128])
    });
    let kicsi_640 = super::metaadat::belyegkep::kicsinyitett(minta_640);
    assert_eq!(kicsi_640.dimensions(), (160, 120));
    for (x, y, vart) in [
        (0u32, 0u32, [0u8, 0, 128]),
        (159, 0, [253, 0, 128]),
        (0, 119, [0, 252, 128]),
        (159, 119, [253, 252, 128]),
        (80, 60, [127, 127, 128]),
        (37, 71, [58, 150, 128]),
    ] {
        assert_eq!(kicsi_640.get_pixel(x, y).0, vart, "pixel ({x}, {y})");
    }

    // 5) Túlméretes EXIF (> 64 KiB q=10-zel is): az EXIF elmarad, forrásbélyegkép nem maradhat
    // (4:2:0 optimalizált Huffman-kódolással a 64 500 bájtos MakerNote q=10-zel még befér
    // a PicasaPy szerint; 65 100 bájtnál mindkettőben elfogy a 65 535 bájtos APP1-keret.)
    let nagy_makernote = vec![b'M'; 65_100];
    let mn_off = 8 + 2 + 12 + 4 + 2 + 12 + 4; // IFD0 (18) + Exif (18) = 44
    let mut torzs_nagy = b"II*\0\x08\0\0\0".to_vec();
    torzs_nagy.extend_from_slice(&tabla(&[(0x8769, 4, 1, 26)], 0));
    torzs_nagy.extend_from_slice(&tabla(
        &[(0x927C, 7, nagy_makernote.len() as u32, mn_off)],
        0,
    ));
    torzs_nagy.extend_from_slice(&nagy_makernote);
    let exif_nagy = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs_nagy].concat());
    fs::write(
        tar.f("tulmeretes.jpg"),
        szegmensekkel(&bajtok(&tar.f("nagy.jpg"))?, &[exif_nagy]),
    )
    .map_err(|e| e.to_string())?;
    let cel_nagy = tar.0.join("cel-tulmeretes");
    exportal(
        &[Elem {
            forras: tar.f("tulmeretes.jpg"),
            taken_at_override: None,
        }],
        &cel_nagy,
        &merettel(480),
    );
    let ki_nagy = bajtok(&cel_nagy.join("tulmeretes.jpg"))?;
    assert!(
        exif_szegmens_a_kimenetbol(&ki_nagy).is_none(),
        "a q=10-zel sem férő EXIF-nek el kell maradnia"
    );
    Ok(())
}

#[test]
fn tdd787_5_hianyzo_xmp_letrehozas_es_regi_exif_mezok_szurese() -> Result<(), String> {
    let tar = Tar::uj("xmp")?;
    kep(&tar.f("alap.jpg"), 640, 480)?;
    // A) Sem EXIF, sem XMP nincs: létrejön a copy_signature XMP
    let j = exportal(
        &[Elem {
            forras: tar.f("alap.jpg"),
            taken_at_override: None,
        }],
        &tar.cel(),
        &merettel(320),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let xmp_a = xmp_szegmens_a_kimenetbol(&bajtok(&tar.cel().join("alap.jpg"))?)
        .ok_or("metaadat nélküli forrásnál hiányzik az új XMP")?;
    assert!(xmp_a.contains("xmp:ModifyDate="), "{xmp_a}");
    assert!(xmp_a.contains("exif:DateTimeOriginal="), "{xmp_a}");
    assert!(xmp_a.contains("<dc:creator>"), "{xmp_a}");

    // B) Van EXIF, nincs XMP: csak xmp:ModifyDate-es XMP jön létre
    let exif = szegmens(
        0xE1,
        &[b"Exif\0\0".as_slice(), b"II*\0\x08\0\0\0\0\0\0\0\0\0"].concat(),
    );
    fs::write(
        tar.f("csak_exif.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;
    let cel_b = tar.0.join("cel-b");
    exportal(
        &[Elem {
            forras: tar.f("csak_exif.jpg"),
            taken_at_override: None,
        }],
        &cel_b,
        &merettel(320),
    );
    let xmp_b = xmp_szegmens_a_kimenetbol(&bajtok(&cel_b.join("csak_exif.jpg"))?)
        .ok_or("EXIF-es, XMP nélküli forrásnál hiányzik az új XMP")?;
    assert!(xmp_b.contains("xmp:ModifyDate="), "{xmp_b}");
    assert!(!xmp_b.contains("dc:creator"), "{xmp_b}");

    // C) Meglévő XMP: régi exif:* mezők (PixelXDimension stb.) törölve, a két dátum megmarad
    let regi_xmp = concat!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\" ",
        "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" ",
        "xmlns:exif=\"http://ns.adobe.com/exif/1.0/\" ",
        "xmp:ModifyDate=\"2020-01-01T00:00:00+01:00\" ",
        "exif:PixelXDimension=\"640\" exif:PixelYDimension=\"480\" ",
        "exif:DateTimeOriginal=\"2019:05:06 07:08:09\" exif:Make=\"OldCam\">",
        "<exif:DateTimeDigitized>2019:05:06 07:08:09</exif:DateTimeDigitized>",
        "<exif:ISOSpeedRatings><rdf:Seq><rdf:li>100</rdf:li></rdf:Seq></exif:ISOSpeedRatings>",
        "</rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>"
    );
    fs::write(
        tar.f("xmp_szuro.jpg"),
        szegmensekkel(
            &bajtok(&tar.f("alap.jpg"))?,
            &[szegmens(
                0xE1,
                &[
                    b"http://ns.adobe.com/xap/1.0/\0".as_slice(),
                    regi_xmp.as_bytes(),
                ]
                .concat(),
            )],
        ),
    )
    .map_err(|e| e.to_string())?;
    let cel_c = tar.0.join("cel-c");
    exportal(
        &[Elem {
            forras: tar.f("xmp_szuro.jpg"),
            taken_at_override: None,
        }],
        &cel_c,
        &merettel(320),
    );
    let xmp_c = xmp_szegmens_a_kimenetbol(&bajtok(&cel_c.join("xmp_szuro.jpg"))?)
        .ok_or("hiányzik a frissített XMP")?;
    assert!(!xmp_c.contains("PixelXDimension"), "{xmp_c}");
    assert!(!xmp_c.contains("PixelYDimension"), "{xmp_c}");
    assert!(!xmp_c.contains("exif:Make"), "{xmp_c}");
    assert!(!xmp_c.contains("ISOSpeedRatings"), "{xmp_c}");
    assert!(xmp_c.contains("DateTimeOriginal"), "{xmp_c}");
    assert!(xmp_c.contains("DateTimeDigitized"), "{xmp_c}");
    Ok(())
}

#[test]
fn tdd787_6_felhasznalo_altal_allitott_datum_atvitele() -> Result<(), String> {
    let tar = Tar::uj("override")?;
    kep(&tar.f("alap.jpg"), 64, 48)?;
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&tabla(&[(0x8769, 4, 1, 26)], 0));
    torzs.extend_from_slice(&tabla(&[(0x9003, 2, 20, 44)], 0));
    torzs.extend_from_slice(b"2015:05:05 05:05:05\0");
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    fs::write(
        tar.f("kep.jpg"),
        szegmensekkel(&bajtok(&tar.f("alap.jpg"))?, &[exif]),
    )
    .map_err(|e| e.to_string())?;

    // Szerkesztés nélkül, alap() beállítással is íródjon felül a 0x9003!
    let j = exportal(
        &[Elem {
            forras: tar.f("kep.jpg"),
            taken_at_override: Some("2024-11-12T13:14:15".to_owned()),
        }],
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    let ki = bajtok(&tar.cel().join("kep.jpg"))?;
    let exif_ki = exif_szegmens_a_kimenetbol(&ki).ok_or("hiányzik az EXIF")?;
    let tiff = &exif_ki[10..];
    let ifd0_be = ifd_bejegyzesek(tiff, tiff_szm(tiff, 4, 4) as usize);
    let exif_mut = ifd0_be
        .iter()
        .find(|b| b.0 == 0x8769)
        .ok_or("nincs 0x8769")?
        .3 as usize;
    let exif_be = ifd_bejegyzesek(tiff, exif_mut);
    let dto_off = exif_be
        .iter()
        .find(|b| b.0 == 0x9003)
        .ok_or("nincs 0x9003")?
        .3 as usize;
    assert_eq!(&tiff[dto_off..dto_off + 19], b"2024:11:12 13:14:15");
    Ok(())
}

#[cfg(unix)]
#[test]
fn tdd787_7_nem_utf8_fajlnevnel_a_szerkesztes_alkalmazodik() -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let tar = Tar::uj("nonutf8")?;
    let nev = OsStr::from_bytes(b"k\xe9p.jpg");
    let ut = tar.0.join("forras").join(nev);
    let kep = RgbImage::from_fn(64, 48, |x, _| {
        if x < 32 {
            image::Rgb([255, 0, 0])
        } else {
            image::Rgb([0, 0, 255])
        }
    });
    kep.save(&ut).map_err(|e| e.to_string())?;
    fs::write(tar.f(".picasa.ini"), b"[k\xe9p.jpg]\nrotate=rotate(1)\n")
        .map_err(|e| e.to_string())?;

    let j = exportal(
        &[Elem {
            forras: ut,
            taken_at_override: None,
        }],
        &tar.cel(),
        &Beallitasok::default(),
    );
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(j.kesz.len(), 1);
    assert_eq!(meret(&j.kesz[0])?, (48, 64));
    Ok(())
}

#[test]
fn tdd787_8_egy_exportban_egyszer_fut_az_idozona_lekerdezes() -> Result<(), String> {
    let tar = Tar::uj("idozona-egyszer")?;
    for (i, nev) in ["a.jpg", "b.jpg", "c.jpg"].iter().enumerate() {
        kep(&tar.f(nev), 64, 48)?;
        let f = fs::File::options()
            .write(true)
            .open(tar.f(nev))
            .map_err(|e| e.to_string())?;
        f.set_modified(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + i as u64 * 1000),
        )
        .map_err(|e| e.to_string())?;
    }
    let hivasok = AtomicUsize::new(0);
    let elemek: Vec<Elem> = ["a.jpg", "b.jpg", "c.jpg"]
        .into_iter()
        .map(|n| Elem {
            forras: tar.f(n),
            taken_at_override: None,
        })
        .collect();
    let j = exportal_idozonaval(&elemek, &tar.cel(), &merettel(32), |idok| {
        hivasok.fetch_add(1, Ordering::Relaxed);
        vec![Some(3600); idok.len()]
    });
    assert!(j.hibas.is_empty(), "{:?}", j.okok);
    assert_eq!(
        hivasok.load(Ordering::Relaxed),
        1,
        "egy exportban pontosan egyszer kérdezheti az időzónát"
    );

    // Másolható (szerkesztés nélküli) képeknél egyáltalán nem kell időzóna-lekérdezés
    let hivasok_noop = AtomicUsize::new(0);
    let cel_noop = tar.0.join("cel-noop");
    let j2 = exportal_idozonaval(&elemek, &cel_noop, &Beallitasok::default(), |idok| {
        hivasok_noop.fetch_add(1, Ordering::Relaxed);
        vec![Some(3600); idok.len()]
    });
    assert!(j2.hibas.is_empty(), "{:?}", j2.okok);
    assert_eq!(hivasok_noop.load(Ordering::Relaxed), 0);
    Ok(())
}

#[path = "exportalas_787_bovites_tesztek.rs"]
mod bovites;
#[path = "exportalas_787_osszevetes_tesztek.rs"]
mod osszevetes;
