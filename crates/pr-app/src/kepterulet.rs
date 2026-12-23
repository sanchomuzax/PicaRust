//! A képnéző és a szerkesztő képterületének fizikai mérete (#627).
//!
//! A megnyitott kép dekódolása és a paraméteres előnézet is ebből a
//! méretből dolgozik, hogy a felületnek ne kelljen kisebb képet
//! felnagyítania a képterületre. A PicasaPy a kért (fizikai) méretre
//! skálázza a mutatott képet, ez a számítás ugyanazt adja.

use std::sync::atomic::{AtomicU64, Ordering};

/// Az oldalpanel logikai szélessége a dekódolási doboz számításához. A
/// kirajzolt képterület pontos méretét a felület jelenti, ez csak a
/// háttérdekódolás célmérete, nem a rajzolás mérete.
const OLDALPANEL: f32 = 280.0;
/// A felső sáv logikai magassága a dekódolási doboz számításához.
const FELSO_SAV: f32 = 46.0;

/// Az utoljára ismert fizikai képterület, egy u64-be csomagolva.
/// Amíg a felület nem jelentett méretet, a régi alapméret érvényes.
static UTOLSO: AtomicU64 = AtomicU64::new((1024 << 32) | 768);

/// A képterület fizikai mérete a logikai ablakméretből és a méretarányból:
/// a panel és a felső sáv levonása után a `scale_factor` szoroz.
pub(crate) fn fizikai(ablak_szel: f32, ablak_mag: f32, scale_factor: f32) -> (u32, u32) {
    let arany = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let szel = ((ablak_szel - OLDALPANEL).max(1.0) * arany).ceil() as u32;
    let mag = ((ablak_mag - FELSO_SAV).max(1.0) * arany).ceil() as u32;
    (szel.max(1), mag.max(1))
}

/// A felület megnyitáskor és az effekt-előnézet kérése esetén jelenti az
/// aktuális méretet, így átméretezés vagy másik kijelzőre húzás után a
/// következő kép már az új méretben dekódolódik. A nyitott kép
/// újra dekódolását a méret figyelő indítja, nem ez az érték.
pub(crate) fn beallit(meret: (u32, u32)) {
    UTOLSO.store(
        (u64::from(meret.0) << 32) | u64::from(meret.1),
        Ordering::Relaxed,
    );
}

/// Az utoljára jelentett fizikai képterület a háttérszál dekódolásához.
pub(crate) fn utolso() -> (u32, u32) {
    let csomagolt = UTOLSO.load(Ordering::Relaxed);
    ((csomagolt >> 32) as u32, csomagolt as u32)
}

/// A dekódolás célmérete: a JPEG gyors dekódolása legalább a képterület
/// hosszabbik oldalát kéri, a kicsinyítés a képterület dobozába illeszt.
/// A doboz alsó korlátja a régi 1024x768, hogy kis ablakban is maradjon
/// tartalék a nagyításhoz; kisebb képet egyik lépés sem nagyít fel.
pub(crate) fn dekodolasi_cel(meret: (u32, u32)) -> (u16, u32, u32) {
    let szel = meret.0.max(1024);
    let mag = meret.1.max(768);
    let legalabb = szel.max(mag).min(u32::from(u16::MAX)) as u16;
    (legalabb, szel, mag)
}

#[cfg(test)]
mod tesztek {
    use super::{beallit, dekodolasi_cel, fizikai, utolso};

    #[test]
    fn kettes_scale_factor_mellett_a_fizikai_meret_a_logikai_ketszerese() {
        // 1920x1080 logikai ablak 2-es méretaránnyal: a képterület fizikailag
        // (1920-280)*2 x (1080-46)*2, nem a régi 1024x768.
        assert_eq!(fizikai(1920.0, 1080.0, 2.0), (3280, 2068));
        assert_eq!(fizikai(1920.0, 1080.0, 1.0), (1640, 1034));
        assert_eq!(fizikai(1280.0, 800.0, 1.5), (1500, 1131));
    }

    #[test]
    fn hibas_scale_factor_es_kis_ablak_sem_ad_nullat() {
        assert_eq!(fizikai(1920.0, 1080.0, 0.0), (1640, 1034));
        assert_eq!(fizikai(200.0, 30.0, 2.0), (2, 2));
    }

    #[test]
    fn a_jelentett_meret_a_dekodolas_celja() {
        beallit(fizikai(1920.0, 1080.0, 2.0));
        assert_eq!(utolso(), (3280, 2068));
        assert_eq!(dekodolasi_cel(utolso()), (3280, 3280, 2068));
        beallit((1024, 768));
    }

    #[test]
    fn nagy_ablakban_a_dekodolt_kep_kitolti_a_fizikai_kepteruletet() -> Result<(), String> {
        // 4000x3000-as forráskép: 2-es méretaránynál a dekódolt képnek a
        // fizikai képterületet kell kitöltenie, nem 1024x768-ra kicsinyülnie.
        let mappa = std::env::temp_dir().join("picarust-627-teszt");
        std::fs::create_dir_all(&mappa).map_err(|e| e.to_string())?;
        let ut = mappa.join("nagy.jpg");
        let kep = image::RgbImage::from_fn(4000, 3000, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
        });
        kep.save(&ut).map_err(|e| e.to_string())?;
        let (legalabb, szel, mag) = dekodolasi_cel(fizikai(1920.0, 1080.0, 2.0));
        let dekodolt = pr_thumbs::belyegkep::dekodol_tajolva(&ut, legalabb)?;
        let kesz = pr_thumbs::belyegkep::kicsinyit(dekodolt, szel, mag);
        assert!(
            kesz.width() > 1024 && kesz.height() > 768,
            "{:?}",
            kesz.dimensions()
        );
        assert!(kesz.width() <= szel && kesz.height() <= mag);
        // kisebb forrásképet a dekódolás nem nagyít fel
        let kicsi_ut = mappa.join("kicsi.jpg");
        image::RgbImage::from_pixel(320, 240, image::Rgb([9, 9, 9]))
            .save(&kicsi_ut)
            .map_err(|e| e.to_string())?;
        let kicsi = pr_thumbs::belyegkep::dekodol_tajolva(&kicsi_ut, legalabb)?;
        let kicsi = pr_thumbs::belyegkep::kicsinyit(kicsi, szel, mag);
        assert_eq!(kicsi.dimensions(), (320, 240));
        Ok(())
    }
}
