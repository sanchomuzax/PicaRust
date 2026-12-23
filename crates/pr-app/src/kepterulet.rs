//! A képnéző és a szerkesztő képterületének fizikai mérete (#627).
//!
//! A megnyitott kép dekódolása és a paraméteres előnézet is ebből a
//! méretből dolgozik, hogy a felületnek ne kelljen kisebb képet
//! felnagyítania a képterületre. A PicasaPy a kért (fizikai) méretre
//! skálázza a mutatott képet, ez a számítás ugyanazt adja.

use std::sync::atomic::{AtomicU64, Ordering};

/// Az utoljára ismert fizikai képterület, egy u64-be csomagolva.
/// Amíg a felület nem jelentett méretet, a régi alapméret érvényes.
static UTOLSO: AtomicU64 = AtomicU64::new((1024 << 32) | 768);

// A képterület méretét minden út a felület jelentett méretéből veszi
// (`nezo_kijelzo::fizikai_doboz`), nem ablakméretből számolva,
// hogy a dekódolás, az előnézet és a kirajzolás ugyanazt a méretet lássa.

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

/// A vágás téglalapja a `crop=` értékéből, ha olvasható. Ugyanazokat az
/// alakokat fogadja el, mint a meglévő `rect64_dekodol`: `rect64(...)`,
/// `1,<hex>` és nyers hex; a fordított érték hibás.
fn vagasi_rect(crop: Option<&str>) -> Option<[f64; 4]> {
    let nyers = crop?.trim();
    let belso = nyers
        .strip_prefix("rect64(")
        .and_then(|b| b.strip_suffix(')'))
        .unwrap_or(nyers);
    let hex = belso.split(',').next_back()?.trim();
    if hex.is_empty() || hex.len() > 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let ertek = u64::from_str_radix(hex, 16).ok()?;
    let [b, f, j, l] = [48, 32, 16, 0].map(|e| ((ertek >> e) & 0xffff) as f64 / 65536.0);
    (j > b && l > f).then_some([b, f, j, l])
}

/// A kicsinyítés doboza: a vágott rész tölti ki a területet (#627), ezért a
/// teljes kép doboza a vágás arányával nagyobb. Vágás nélkül a terület doboza.
pub(crate) fn vagott_cel(cel: (u32, u32), kep: (u32, u32), crop: Option<&str>) -> (u32, u32) {
    let (_, szel, mag) = dekodolasi_cel(cel);
    let Some([b, f, j, l]) = vagasi_rect(crop) else {
        return (szel, mag);
    };
    let a = (f64::from(szel) / ((j - b) * f64::from(kep.0.max(1))))
        .min(f64::from(mag) / ((l - f) * f64::from(kep.1.max(1))));
    let oldal = |x: u32| ((f64::from(x) * a).round() as u32).max(1);
    (oldal(kep.0), oldal(kep.1))
}

/// A dekódolás kérése: a forrás méretéből számolt vágott doboz hosszabbik
/// oldala, hogy a kérés ne legyen nagyobb a kellő méretnél (#627).
pub(crate) fn dekodolasi_legalabb(cel: (u32, u32), kep: (u32, u32), crop: Option<&str>) -> u16 {
    let doboz = vagott_cel(cel, kep, crop);
    doboz.0.max(doboz.1).min(u32::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tesztek {
    use super::{beallit, dekodolasi_cel, dekodolasi_legalabb, utolso, vagott_cel};
    use crate::nezo_kijelzo::fizikai_doboz;

    #[test]
    fn kettes_scale_factor_mellett_a_fizikai_meret_a_logikai_ketszerese() {
        // a felület jelentett képterülete 1640x1034 logikai méret, 2-es
        // méretaránnyal fizikailag a kétszerese, nem a régi 1024x768
        assert_eq!(fizikai_doboz(1640.0, 1034.0, 2.0), (3280, 2068));
        assert_eq!(fizikai_doboz(1640.0, 1034.0, 1.0), (1640, 1034));
        assert_eq!(fizikai_doboz(1000.0, 754.0, 1.5), (1500, 1131));
    }

    #[test]
    fn hibas_scale_factor_es_kis_ablak_sem_ad_nullat() {
        assert_eq!(fizikai_doboz(1640.0, 1034.0, 0.0), (1640, 1034));
        assert_eq!(fizikai_doboz(1.0, 1.0, 2.0), (2, 2));
    }

    #[test]
    fn a_jelentett_meret_a_dekodolas_celja() {
        beallit((3280, 2068));
        assert_eq!(utolso(), (3280, 2068));
        assert_eq!(dekodolasi_cel(utolso()), (3280, 3280, 2068));
        beallit((1024, 768));
    }

    #[test]
    fn vagott_kep_celja_a_vagott_reszt_tolti_ki() {
        let crop = Some("rect64(20002000e000e000)");
        // a doboz a 1024x768 alsó korláttal: a vágott rész 1024x768 lesz
        assert_eq!(vagott_cel((692, 456), (2000, 1500), crop), (1365, 1024));
        assert_eq!(vagott_cel((692, 456), (2000, 1500), None), (1024, 768));
        // az `1,<hex>` alak ugyanazt adja, a fordított érték hibás
        assert_eq!(
            vagott_cel((692, 456), (2000, 1500), Some("1,20002000e000e000")),
            (1365, 1024)
        );
        assert_eq!(
            vagott_cel((692, 456), (2000, 1500), Some("rect64(e000e00020002000)")),
            (1024, 768)
        );
        assert_eq!(
            vagott_cel((692, 456), (2000, 1500), Some("hibas")),
            (1024, 768)
        );
    }

    #[test]
    fn a_dekodolasi_keres_nem_nagyobb_a_kellonel() {
        // 0,95 széles és 0,2 magas vágás 4:3-as forráson, 1024x768 célra:
        // a vágott rész szélessége szabja meg a kérést, nem a magassága
        let crop = Some("rect64(00000000f3333333)");
        assert_eq!(dekodolasi_legalabb((1024, 768), (4000, 3000), crop), 1078);
        assert_eq!(dekodolasi_legalabb((1640, 1034), (4000, 3000), None), 1640);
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
        let (legalabb, szel, mag) = dekodolasi_cel((3280, 2068));
        let dekodolt = pr_thumbs::belyegkep::dekodol_tajolva(&ut, legalabb)?;
        let kesz = pr_thumbs::belyegkep::kicsinyit(dekodolt, szel, mag);
        // pontosan a dobozba illesztett méret, nem csak nagyobb a régi méretnél
        assert_eq!(kesz.dimensions(), (2757, 2068));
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
