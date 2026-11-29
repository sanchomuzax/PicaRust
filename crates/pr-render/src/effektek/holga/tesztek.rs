use super::{alkalmaz, NEV};
use super::tabla::{PICASAPY_KUSZOB_TABLA, PICASAPY_TABLA};
use image::{Rgb, RgbImage};

fn mintakep(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| {
        Rgb([
            ((x * 41 + y * 23 + 19) % 256) as u8,
            ((x * 13 + y * 67 + 83) % 256) as u8,
            ((x * 97 + y * 31 + 7) % 256) as u8,
        ])
    })
}

fn vilagos_kep(w: u32, h: u32) -> RgbImage {
    RgbImage::from_fn(w, h, |x, y| {
        Rgb([
            (190 + (x * 3 + y * 5) % 66) as u8,
            (184 + (x * 7 + y * 11) % 72) as u8,
            (196 + (x * 13 + y * 17) % 60) as u8,
        ])
    })
}

fn ellenorzoosszeg(kep: &RgbImage) -> (u64, u64) {
    let mut fnv = 0xcbf2_9ce4_8422_2325_u64;
    let mut sulyozott = 0_u64;
    for (index, byte) in kep.as_raw().iter().enumerate() {
        fnv = (fnv ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        sulyozott = sulyozott.wrapping_add((index as u64 + 1) * u64::from(*byte));
    }
    (fnv, sulyozott)
}

fn hex(pixel: [u8; 3]) -> String {
    format!("{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2])
}

fn teljes_lanc_sor(sor: &str, kep_keszito: fn(u32, u32) -> RgbImage) {
    let mezok: Vec<_> = sor.split('|').collect();
    assert_eq!(mezok.len(), 8, "mérési sor mezőszáma");
    if mezok.len() != 8 {
        return;
    }
    let w = mezok[1].parse().unwrap_or_default();
    let h = mezok[2].parse().unwrap_or_default();
    let forras = kep_keszito(w, h);
    let kimenet = crate::alkalmaz(mezok[3], &forras).unwrap_or_else(|_| forras.clone());
    let (fnv, sulyozott) = ellenorzoosszeg(&kimenet);
    assert_eq!(format!("{fnv:016x}"), mezok[5], "{} teljes pixelkép", mezok[0]);
    assert_eq!(
        format!("{sulyozott:016x}"),
        mezok[6],
        "{} súlyozott pixelösszeg",
        mezok[0]
    );
    for minta in mezok[4].split(';') {
        let minta_mezok: Vec<_> = minta.split(',').collect();
        let x: u32 = minta_mezok[0].parse().unwrap_or_default();
        let y: u32 = minta_mezok[1].parse().unwrap_or_default();
        assert_eq!(hex(forras.get_pixel(x, y).0), minta_mezok[2], "{} forrás", mezok[0]);
        assert_eq!(hex(kimenet.get_pixel(x, y).0), minta_mezok[3], "{} ({x},{y})", mezok[0]);
    }
}

fn teljes_lanc_tabla(tabla: &str, kep_keszito: fn(u32, u32) -> RgbImage) {
    for sor in tabla.lines().filter(|sor| !sor.is_empty()) {
        teljes_lanc_sor(sor, kep_keszito);
    }
}

fn teljes_lanc_nev(tabla: &str, nev: &str, kep_keszito: fn(u32, u32) -> RgbImage) {
    let elotag = format!("{nev}|");
    let sor = tabla
        .lines()
        .find(|sor| sor.starts_with(&elotag))
        .unwrap_or_default();
    assert!(!sor.is_empty(), "hiányzó mérési sor: {nev}");
    if !sor.is_empty() {
        teljes_lanc_sor(sor, kep_keszito);
    }
}

#[test]
fn teljes_lanc_picasapy_pixelmerese_egyezik() {
    teljes_lanc_tabla(PICASAPY_TABLA, mintakep);
}

#[test]
fn teljes_lanc_kuszobmerese_egyezik() {
    teljes_lanc_tabla(PICASAPY_KUSZOB_TABLA, vilagos_kep);
}

#[test]
fn lekicsinyitett_256_teljes_kimenet_egyezik() {
    teljes_lanc_nev(PICASAPY_TABLA, "large_256x192", mintakep);
}

#[test]
fn lekicsinyitett_333_teljes_kimenet_egyezik() {
    teljes_lanc_nev(PICASAPY_TABLA, "resize_333x111", mintakep);
}

#[test]
fn parameterek_hianyzo_ures_hibas_es_nyers_tartomanyon_kivuli_ertekei() {
    let kep = mintakep(7, 5);
    assert_eq!(alkalmaz(&kep, &[]), crate::alkalmaz("Holga=1;", &kep));
    for hibas in ["", "abc"] {
        assert!(matches!(
            alkalmaz(&kep, &[hibas.to_owned(), "30".to_owned(), "0".to_owned()]),
            Err(crate::Hiba::HibasParameter { ref effekt, ref ok })
                if effekt == NEV && ok == hibas
        ));
    }
    assert!(alkalmaz(&kep, &["-10".into(), "120".into(), "-20".into()]).is_ok());
}

#[test]
fn ures_es_egypixeles_kepeket_is_kezeli() {
    for (w, h) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
        let kep = mintakep(w, h);
        let kimenet = alkalmaz(&kep, &[]).unwrap_or_default();
        assert_eq!(kimenet.dimensions(), kep.dimensions(), "{w}x{h}");
        if w == 0 || h == 0 {
            assert!(kimenet.is_empty(), "{w}x{h}");
        }
    }
}
