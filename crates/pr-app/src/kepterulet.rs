//! A képnéző és a szerkesztő képterületének fizikai mérete (#627).
//!
//! A megnyitott kép dekódolása és a paraméteres előnézet is ebből a
//! méretből dolgozik, hogy a felületnek ne kelljen kisebb képet
//! felnagyítania a képterületre. A PicasaPy a kért (fizikai) méretre
//! skálázza a mutatott képet, ez a számítás ugyanazt adja.

use std::sync::atomic::{AtomicU64, Ordering};

/// Az oldalpanel logikai szélessége.
const OLDALPANEL: f32 = 280.0;
/// A menüsor logikai magassága (MenuAllapot.magassag).
const MENUSOR: f32 = 29.0;
/// A képnéző felső sávjának logikai magassága.
const FELSO_SAV: f32 = 46.0;
/// Az alsó sáv logikai magassága a képnéző alatt.
const ALSO_SAV: f32 = 105.0;
/// A képterület margója balra, felül és jobbra (#608).
const MARGO: f32 = 14.0;
/// A képterület alsó margója a feliratsáv helyének (#608).
const ALSO_MARGO: f32 = 30.0;

/// Az utoljára ismert fizikai képterület, egy u64-be csomagolva.
/// Amíg a felület nem jelentett méretet, a régi alapméret érvényes.
static UTOLSO: AtomicU64 = AtomicU64::new((1024 << 32) | 768);

/// A valódi képterület fizikai mérete a logikai ablakméretből és a
/// méretarányból: szélességből az oldalpanel és a két oldalsó margó,
/// magasságból a menüsor, a felső sáv, az alsó sáv és a felső-alsó margó
/// jön le, utána a `scale_factor` szoroz. Ugyanaz a geometria, mint a
/// nezo_szerkeszto.slint kep-terulet eleme.
pub(crate) fn fizikai(ablak_szel: f32, ablak_mag: f32, scale_factor: f32) -> (u32, u32) {
    let arany = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let szel = ((ablak_szel - OLDALPANEL - 2.0 * MARGO).max(1.0) * arany).ceil() as u32;
    let mag = ((ablak_mag - MENUSOR - FELSO_SAV - ALSO_SAV - MARGO - ALSO_MARGO).max(1.0) * arany)
        .ceil() as u32;
    (szel.max(1), mag.max(1))
}

/// A felület minden megnyitásnál és előnézetnél jelenti az aktuális méretet,
/// így átméretezés vagy másik kijelzőre húzás után a következő kép már az
/// új méretben dekódolódik.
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
        // 1920x1080 logikai ablak 2-es méretaránnyal: a valódi képterület
        // fizikailag (1920-280-28)*2 x (1080-29-46-105-14-30)*2.
        assert_eq!(fizikai(1920.0, 1080.0, 2.0), (3224, 1712));
        assert_eq!(fizikai(1920.0, 1080.0, 1.0), (1612, 856));
        assert_eq!(fizikai(1280.0, 800.0, 1.5), (1458, 864));
    }

    #[test]
    fn hibas_scale_factor_es_kis_ablak_sem_ad_nullat() {
        assert_eq!(fizikai(1920.0, 1080.0, 0.0), (1612, 856));
        assert_eq!(fizikai(200.0, 30.0, 2.0), (2, 2));
    }

    #[test]
    fn a_jelentett_meret_a_dekodolas_celja() {
        beallit(fizikai(1920.0, 1080.0, 2.0));
        assert_eq!(utolso(), (3224, 1712));
        assert_eq!(dekodolasi_cel(utolso()), (3224, 3224, 1712));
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
        // a kitöltés állítása: a dekódolt kép egyik oldala eléri a
        // képterület fizikai méretét, nem csak 1024x768-nál nagyobb
        assert!(
            kesz.width() == szel || kesz.height() == mag,
            "kesz {:?}, kepterulet {}x{}",
            kesz.dimensions(),
            szel,
            mag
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
