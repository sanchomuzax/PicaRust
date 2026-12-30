// Vörösszem-javítás a PicasaPy saját útján (#598).
//
// A csupasz `redeye=1;` azonosság: a valódi Picasa a javítást a mentett
// képpontokba égeti, koordinátát nem tárol. A PicasaPy saját alakjai:
// kézi téglalapok 16 jegyű rect64 hexben, automatikus szemkörök
// `eye64(...)` alakban, modell nélküli teljes képes tartalék
// `autofull64()` jelöléssel. A színfeltétel a mért `R > 1,67 * max(G, B)`,
// a javított képpont mindhárom csatornája `min(G, B)`.

const DOMINANCIA: f32 = 1.67;
const HELYI_SZIGMA: f64 = 1.5;
const KORNYEZET_ARANY: f64 = 2.5;
const MIN_KEREKSEG: f64 = 0.6;
const MIN_KITOLTES: f64 = 0.5;

type Teglalap = [f64; 4];
/// Szemkör képpontban: középpont x, y és sugár.
pub type Szemkor = (f64, f64, f64);
type Kor = Szemkor;

/// A legkisebb számító folt képpontban (PicasaPy `_MIN_SPOT_PIXELS`).
const MIN_FOLT: usize = 6;

fn hiba(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: "redeye".to_owned(),
        ok: ok.to_owned(),
    }
}

/// 16 jegyű (vagy rövidebb, vezető nullák nélküli) rect64 hex, `rect64(...)`
/// csomagolással is. A PicasaPy dekódolója ugyanezt fogadja el.
fn rect64_dekodol(ertek: &str) -> Option<Teglalap> {
    let vagott = ertek.trim();
    let belso = vagott
        .strip_prefix("rect64(")
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(vagott);
    if belso.is_empty() || belso.len() > 16 || !belso.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let kitoltott = format!("{belso:0>16}");
    let mut koordinatak = [0.0; 4];
    for (i, koordinata) in koordinatak.iter_mut().enumerate() {
        *koordinata = u32::from_str_radix(&kitoltott[i * 4..i * 4 + 4], 16).ok()? as f64 / 65536.0;
    }
    Some(koordinatak)
}

/// `eye64(xxxxxxxxxxxx)`: x/szélesség, y/magasság, sugár/min(szélesség,
/// magasság), mind 16 bites normált érték.
fn eye64_dekodol(ertek: &str) -> Option<(f64, f64, f64)> {
    let belso = ertek
        .trim()
        .strip_prefix("eye64(")
        .and_then(|s| s.strip_suffix(')'))?;
    if belso.len() != 12 || !belso.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut ertekek = [0.0; 3];
    for (i, ertek) in ertekek.iter_mut().enumerate() {
        *ertek = u32::from_str_radix(&belso[i * 4..i * 4 + 4], 16).ok()? as f64 / 65536.0;
    }
    Some((ertekek[0], ertekek[1], ertekek[2]))
}

fn voros_e(pixel: [u8; 3]) -> bool {
    f32::from(pixel[0]) > DOMINANCIA * f32::from(pixel[1].max(pixel[2]))
}

fn javit(pixel: &mut [u8; 3]) {
    let semleges = pixel[1].min(pixel[2]);
    *pixel = [semleges; 3];
}

/// A kézi téglalap képpont-határai: a PicasaPy `round` kerekítése
/// (fél érték párosra), a kép szélére vágva.
fn teglalap_pixelek(rect: Teglalap, szel: u32, mag: u32) -> (i64, i64, i64, i64) {
    let bal = (rect[0] * f64::from(szel)).round_ties_even() as i64;
    let felso = (rect[1] * f64::from(mag)).round_ties_even() as i64;
    let jobb = (rect[2] * f64::from(szel)).round_ties_even() as i64;
    let also = (rect[3] * f64::from(mag)).round_ties_even() as i64;
    (
        bal.clamp(0, i64::from(szel)),
        felso.clamp(0, i64::from(mag)),
        jobb.clamp(0, i64::from(szel)),
        also.clamp(0, i64::from(mag)),
    )
}

/// Az OpenCV `COLOR_RGB2YCrCb` Cr csatornája, 8 bites kerekítéssel.
fn cr_ertek(pixel: [u8; 3]) -> f64 {
    let [r, g, b] = pixel.map(f64::from);
    let y = 0.299 * r + 0.587 * g + 0.114 * b;
    (128.0 + 0.713 * (r - y)).round().clamp(0.0, 255.0)
}

/// Szemkörön belüli jelöltek alakszűrése a PicasaPy szerint: a kör
/// környezetének Cr-átlagához és szórásához mért küszöb, 3x3 zárás, majd
/// a folt kerekdedsége és kitöltése. A kimenet a nyers jelölt-képpontokat
/// cseréli, nem fest ki korongot.
fn szemkor_maszk(kep: &image::RgbImage, korok: &[Kor]) -> Vec<bool> {
    let (szel, mag) = (kep.width() as usize, kep.height() as usize);
    let mut kivalasztott = vec![false; szel * mag];
    for &(kx, ky, sugar) in korok {
        if sugar.is_nan() || sugar <= 0.0 {
            continue;
        }
        let bal = ((kx - sugar).floor() as i64).clamp(0, szel as i64) as usize;
        let felso = ((ky - sugar).floor() as i64).clamp(0, mag as i64) as usize;
        let jobb = (((kx + sugar).ceil() as i64) + 1).clamp(0, szel as i64) as usize;
        let also = (((ky + sugar).ceil() as i64) + 1).clamp(0, mag as i64) as usize;
        let korny_sugar = sugar * KORNYEZET_ARANY;
        let k_bal = ((kx - korny_sugar).floor() as i64).clamp(0, szel as i64) as usize;
        let k_felso = ((ky - korny_sugar).floor() as i64).clamp(0, mag as i64) as usize;
        let k_jobb = (((kx + korny_sugar).ceil() as i64) + 1).clamp(0, szel as i64) as usize;
        let k_also = (((ky + korny_sugar).ceil() as i64) + 1).clamp(0, mag as i64) as usize;
        if jobb <= bal || also <= felso || k_jobb <= k_bal || k_also <= k_felso {
            continue;
        }
        let mut osszeg = 0.0;
        let mut darab = 0.0;
        for y in k_felso..k_also {
            for x in k_bal..k_jobb {
                osszeg += cr_ertek(kep.get_pixel(x as u32, y as u32).0);
                darab += 1.0;
            }
        }
        let atlag = osszeg / darab;
        let mut negyzetosszeg = 0.0;
        for y in k_felso..k_also {
            for x in k_bal..k_jobb {
                let elteres = cr_ertek(kep.get_pixel(x as u32, y as u32).0) - atlag;
                negyzetosszeg += elteres * elteres;
            }
        }
        let kuszob = atlag + HELYI_SZIGMA * (negyzetosszeg / darab).sqrt();
        let (w, h) = (jobb - bal, also - felso);
        let mut jelolt = vec![false; w * h];
        for y in felso..also {
            for x in bal..jobb {
                let dx = x as f64 - kx;
                let dy = y as f64 - ky;
                if dx * dx + dy * dy > sugar * sugar {
                    continue;
                }
                let pixel = kep.get_pixel(x as u32, y as u32).0;
                if voros_e(pixel) && cr_ertek(pixel) > kuszob {
                    jelolt[(y - felso) * w + (x - bal)] = true;
                }
            }
        }
        // 3x3 morfológiai zárás: tágítás, majd erózió.
        let tagitott = morfo(&jelolt, w, h, true);
        let zart = morfo(&tagitott, w, h, false);
        // Összefüggő foltok a zárt maszkon, alakszűréssel.
        let mut latott = vec![false; w * h];
        for kezdo in 0..w * h {
            if !zart[kezdo] || latott[kezdo] {
                continue;
            }
            let mut verem = vec![kezdo];
            latott[kezdo] = true;
            let mut folt = Vec::new();
            while let Some(i) = verem.pop() {
                folt.push(i);
                let (x, y) = (i % w, i / w);
                for (nx, ny) in szomszedok(x, y, w, h) {
                    let j = ny * w + nx;
                    if zart[j] && !latott[j] {
                        latott[j] = true;
                        verem.push(j);
                    }
                }
            }
            if alak_elfogadhato(&folt, &zart, w) {
                for i in folt {
                    if jelolt[i] {
                        kivalasztott[(felso + i / w) * szel + bal + i % w] = true;
                    }
                }
            }
        }
    }
    kivalasztott
}

fn szomszedok(x: usize, y: usize, w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    (-1_i64..=1).flat_map(move |dy| {
        (-1_i64..=1).filter_map(move |dx| {
            if dx == 0 && dy == 0 {
                return None;
            }
            let nx = x as i64 + dx;
            let ny = y as i64 + dy;
            (nx >= 0 && ny >= 0 && nx < w as i64 && ny < h as i64)
                .then_some((nx as usize, ny as usize))
        })
    })
}

fn morfo(maszk: &[bool], w: usize, h: usize, tagit: bool) -> Vec<bool> {
    let mut eredmeny = vec![!tagit; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut ertek = !tagit;
            for dy in -1_i64..=1 {
                for dx in -1_i64..=1 {
                    let nx = x as i64 + dx;
                    let ny = y as i64 + dy;
                    // Az OpenCV alapértelmezett szegélye tágításnál 0,
                    // eróziónál a maximum, tehát a képen kívüli rész nem
                    // dönt egyik műveletnél sem.
                    if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                        continue;
                    }
                    let szomszed = maszk[ny as usize * w + nx as usize];
                    if tagit && szomszed {
                        ertek = true;
                    }
                    if !tagit && !szomszed {
                        ertek = false;
                    }
                }
            }
            eredmeny[y * w + x] = ertek;
        }
    }
    eredmeny
}

/// Kerekdedség és kitöltés a zárt foltból. Az OpenCV körvonala a
/// képpont-középpontokon fut: a terület és a kerület ebből közelítve.
fn alak_elfogadhato(folt: &[usize], zart: &[bool], w: usize) -> bool {
    if folt.is_empty() {
        return false;
    }
    let (mut min_x, mut min_y) = (usize::MAX, usize::MAX);
    let (mut max_x, mut max_y) = (0, 0);
    let mut kerulet = 0.0;
    for &i in folt {
        let (x, y) = (i % w, i / w);
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
        // A körvonal hossza a foltból kilépő élek száma.
        for (dx, dy) in [(1_i64, 0_i64), (-1, 0), (0, 1), (0, -1)] {
            let nx = x as i64 + dx;
            let ny = y as i64 + dy;
            if nx < 0
                || ny < 0
                || nx >= w as i64
                || !zart
                    .get(ny as usize * w + nx as usize)
                    .copied()
                    .unwrap_or(false)
            {
                kerulet += 1.0;
            }
        }
    }
    let doboz_szel = (max_x - min_x + 1) as f64;
    let doboz_mag = (max_y - min_y + 1) as f64;
    let terulet = folt.len() as f64;
    if kerulet <= 0.0 {
        return false;
    }
    let kerekseg = 4.0 * std::f64::consts::PI * terulet / (kerulet * kerulet);
    let kitoltes = terulet / (doboz_szel * doboz_mag);
    kerekseg >= MIN_KEREKSEG && kitoltes >= MIN_KITOLTES
}

/// Talált vörös foltok száma a PicasaPy `count_redeye_spots` szerint.
///
/// `korok: None` a modell nélküli teljes képes tartalék: az egész képen
/// számol. `Some(&[])` működő modellt jelent arc nélkül: nulla, a piros
/// ruha nem számít. `Some(korok)` csak a szemkör-maszk foltjait számolja.
/// A foltok 8-szomszédságúak, a 6 képpontnál kisebbek nem számítanak.
pub fn foltok_szama(kep: &image::RgbImage, korok: Option<&[Szemkor]>) -> usize {
    let (szel, mag) = (kep.width() as usize, kep.height() as usize);
    if szel == 0 || mag == 0 {
        return 0;
    }
    let maszk = match korok {
        None => kep.pixels().map(|pixel| voros_e(pixel.0)).collect(),
        Some(korok) => szemkor_maszk(kep, korok),
    };
    let mut latott = vec![false; szel * mag];
    let mut darab = 0;
    for kezdo in 0..szel * mag {
        if !maszk[kezdo] || latott[kezdo] {
            continue;
        }
        let mut verem = vec![kezdo];
        latott[kezdo] = true;
        let mut meret = 0;
        while let Some(i) = verem.pop() {
            meret += 1;
            for (nx, ny) in szomszedok(i % szel, i / szel, szel, mag) {
                let j = ny * szel + nx;
                if maszk[j] && !latott[j] {
                    latott[j] = true;
                    verem.push(j);
                }
            }
        }
        if meret >= MIN_FOLT {
            darab += 1;
        }
    }
    darab
}

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut regiok = Vec::new();
    let mut korok = Vec::new();
    let mut teljes_kep = false;
    for parameter in parameterek {
        if parameter == "autofull64()" {
            teljes_kep = true;
        } else if parameter.starts_with("eye64(") {
            let (x, y, sugar) = eye64_dekodol(parameter).ok_or_else(|| hiba("hibás eye64"))?;
            korok.push((
                x * f64::from(kep.width()),
                y * f64::from(kep.height()),
                sugar * f64::from(kep.width().min(kep.height())),
            ));
        } else {
            regiok.push(rect64_dekodol(parameter).ok_or_else(|| hiba("hibás rect64"))?);
        }
    }
    let mut eredmeny = kep.clone();
    if teljes_kep {
        // A PicasaPy lánca teljes képes tartaléknál a kézi régiókat sem
        // nézi külön: az egész képen fut a színfeltétel.
        for pixel in eredmeny.pixels_mut() {
            if voros_e(pixel.0) {
                javit(&mut pixel.0);
            }
        }
        return Ok(eredmeny);
    }
    if regiok.is_empty() && korok.is_empty() {
        return Ok(eredmeny);
    }
    let (szel, mag) = kep.dimensions();
    let mut maszk = vec![false; szel as usize * mag as usize];
    for regio in &regiok {
        let (bal, felso, jobb, also) = teglalap_pixelek(*regio, szel, mag);
        for y in felso..also {
            for x in bal..jobb {
                maszk[y as usize * szel as usize + x as usize] = true;
            }
        }
    }
    if !korok.is_empty() {
        let kor_maszk = szemkor_maszk(kep, &korok);
        for (cel, forras) in maszk.iter_mut().zip(kor_maszk) {
            *cel = *cel || forras;
        }
    }
    for (x, y, pixel) in eredmeny.enumerate_pixels_mut() {
        let kezi = maszk[y as usize * szel as usize + x as usize];
        // A szemkör-maszk már tartalmazza a színfeltételt, a kézi régió
        // viszont csak a területet jelöli ki.
        if kezi && voros_e(pixel.0) {
            javit(&mut pixel.0);
        }
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    /// A PicasaPy offscreen futtatásából mért minta (#598): 200x160,
    /// háttér (120,110,100), két szemfolt (200,40,30), piros ruha
    /// (210,50,40), csillanás (240,240,240) az első szemben.
    fn minta() -> RgbImage {
        let mut kep = RgbImage::from_pixel(200, 160, Rgb([120, 110, 100]));
        for y in 30..50 {
            for x in 40..60 {
                kep.put_pixel(x, y, Rgb([200, 40, 30]));
            }
            for x in 140..160 {
                kep.put_pixel(x, y, Rgb([200, 40, 30]));
            }
        }
        for y in 120..140 {
            for x in 140..180 {
                kep.put_pixel(x, y, Rgb([210, 50, 40]));
            }
        }
        kep.put_pixel(45, 35, Rgb([240, 240, 240]));
        kep.put_pixel(46, 36, Rgb([100, 90, 80]));
        kep
    }

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|e| (*e).to_owned()).collect()
    }

    #[test]
    fn csupasz_redeye_azonossag() -> Result<(), crate::Hiba> {
        let kep = minta();
        assert_eq!(super::alkalmaz(&kep, &[])?, kep);
        Ok(())
    }

    #[test]
    fn kezi_regio_a_picasapy_mert_pixeleit_adja() -> Result<(), crate::Hiba> {
        let ki = super::alkalmaz(&minta(), &parameterek(&["26662000599a6000"]))?;
        assert_eq!(ki.get_pixel(50, 40).0, [30, 30, 30]);
        assert_eq!(ki.get_pixel(45, 35).0, [240, 240, 240]);
        assert_eq!(ki.get_pixel(46, 36).0, [100, 90, 80]);
        assert_eq!(ki.get_pixel(150, 40).0, [200, 40, 30]);
        assert_eq!(ki.get_pixel(160, 130).0, [210, 50, 40]);
        assert_eq!(ki.get_pixel(0, 0).0, [120, 110, 100]);
        Ok(())
    }

    #[test]
    fn teljes_kepes_tartalek_mindent_javit() -> Result<(), crate::Hiba> {
        let ki = super::alkalmaz(&minta(), &parameterek(&["autofull64()"]))?;
        assert_eq!(ki.get_pixel(50, 40).0, [30, 30, 30]);
        assert_eq!(ki.get_pixel(160, 130).0, [40, 40, 40]);
        Ok(())
    }

    #[test]
    fn szemkor_csak_a_koron_belul_javit() -> Result<(), crate::Hiba> {
        let ki = super::alkalmaz(&minta(), &parameterek(&["eye64(400040002000)"]))?;
        assert_eq!(ki.get_pixel(50, 40).0, [30, 30, 30]);
        assert_eq!(ki.get_pixel(150, 40).0, [200, 40, 30]);
        assert_eq!(ki.get_pixel(160, 130).0, [210, 50, 40]);
        Ok(())
    }

    #[test]
    fn kuszob_hatar_a_mert_ertekeken() -> Result<(), crate::Hiba> {
        for (bemenet, vart) in [
            ([167, 100, 50], [167, 100, 50]),
            ([168, 100, 50], [50, 50, 50]),
            ([200, 119, 10], [10, 10, 10]),
            ([200, 120, 10], [200, 120, 10]),
        ] {
            let kep = RgbImage::from_pixel(1, 1, Rgb(bemenet));
            let ki = super::alkalmaz(&kep, &parameterek(&["autofull64()"]))?;
            assert_eq!(ki.get_pixel(0, 0).0, vart, "{bemenet:?}");
        }
        Ok(())
    }

    #[test]
    fn a_foltszam_a_harom_allapotot_kulonbozteti() {
        let kep = minta();
        // modell arc nélkül: a piros ruha sem számít
        assert_eq!(super::foltok_szama(&kep, Some(&[])), 0);
        // modell szemkörökkel: csak a két szemfolt
        let korok = [(50.0, 40.0, 20.0), (150.0, 40.0, 20.0)];
        assert_eq!(super::foltok_szama(&kep, Some(&korok)), 2);
        // modell nélkül: szemek és ruha együtt
        assert_eq!(super::foltok_szama(&kep, None), 3);
    }

    #[test]
    fn szemkorokkel_a_ruha_valtozatlan() -> Result<(), crate::Hiba> {
        // eye64(400040002000): (0,25; 0,25) sugár 0,125; a második kör
        // (0,75; 0,25) ugyanazzal a sugárral.
        let ki = super::alkalmaz(
            &minta(),
            &parameterek(&["eye64(400040002000)", "eye64(c00040002000)"]),
        )?;
        assert_eq!(ki.get_pixel(50, 40).0, [30, 30, 30]);
        assert_eq!(ki.get_pixel(150, 40).0, [30, 30, 30]);
        assert_eq!(ki.get_pixel(160, 130).0, [210, 50, 40]);
        Ok(())
    }

    #[test]
    fn ket_kezi_regio_ertekei_a_picasapy_szerint() {
        // A PicasaPy test_redeye.py két régiója: az első negyed-fél
        // téglalap, a második is visszaolvasható, a hibás alak nem.
        assert_eq!(
            super::rect64_dekodol("4000400080008000"),
            Some([0.25, 0.25, 0.5, 0.5])
        );
        let masodik = super::rect64_dekodol("999a1999bfff4ccd");
        assert!(masodik.is_some(), "a második régió is olvasható");
        if let Some([bal, felso, jobb, also]) = masodik {
            assert!((bal - 0.6).abs() < 1e-4, "bal: {bal}");
            assert!((felso - 0.1).abs() < 1e-4, "felső: {felso}");
            assert!((jobb - 0.75).abs() < 1e-4, "jobb: {jobb}");
            assert!((also - 0.3).abs() < 1e-4, "alsó: {also}");
        }
        assert_eq!(super::rect64_dekodol("nem-rect64"), None);
    }

    #[test]
    fn hibas_parameter_hibat_ad() {
        assert!(super::alkalmaz(&minta(), &parameterek(&["nem-rect64"])).is_err());
        assert!(super::alkalmaz(&minta(), &parameterek(&["eye64(zz)"])).is_err());
    }
}
