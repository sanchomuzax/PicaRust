//! A képnéző és a szerkesztő képterületének fizikai mérete (#627).
//!
//! A megnyitott kép dekódolása és a paraméteres előnézet is ebből a
//! méretből dolgozik, hogy a felületnek ne kelljen kisebb képet
//! felnagyítania a képterületre. A PicasaPy a kért (fizikai) méretre
//! skálázza a mutatott képet, ez a számítás ugyanazt adja.

use std::cell::Cell;

/// A felső sáv logikai magassága, a képterület ennyivel alacsonyabb az ablaknál.
const FELSO_SAV: f32 = 46.0;

std::thread_local! {
    /// Az utoljára ismert fizikai képterület. Amíg a felület nem jelentett méretet, a régi
    /// alapméret érvényes. A felület szála írja, és ugyanott olvassa ki a nagy kép kérése.
    /// Szálanként külön érték: a próbák párhuzamos felületi szálai nem írják át egymást (#951).
    static UTOLSO: Cell<(u32, u32)> = const { Cell::new((1024, 768)) };
}

/// A képterület fizikai mérete a logikai ablakméretből és a méretarányból:
/// a bal fiók valódi szélessége és a felső sáv levonása után a
/// `scale_factor` szoroz. Zárt fiók mellett a fiók 1 képpontos perem (#1001).
pub(crate) fn fizikai(
    ablak_szel: f32,
    ablak_mag: f32,
    scale_factor: f32,
    fiok_szel: f32,
) -> (u32, u32) {
    let arany = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let szel = ((ablak_szel - fiok_szel.max(0.0)).max(1.0) * arany).ceil() as u32;
    let mag = ((ablak_mag - FELSO_SAV).max(1.0) * arany).ceil() as u32;
    (szel.max(1), mag.max(1))
}

/// A felület minden megnyitásnál és előnézetnél jelenti az aktuális méretet,
/// így átméretezés vagy másik kijelzőre húzás után a következő kép már az
/// új méretben dekódolódik.
pub(crate) fn beallit(meret: (u32, u32)) {
    UTOLSO.set(meret);
}

/// Az utoljára jelentett fizikai képterület a háttérszál dekódolásához. A felület szálán kell
/// kiolvasni, még a dekódoló szál indítása előtt: más szál az alapméretet látná.
pub(crate) fn utolso() -> (u32, u32) {
    UTOLSO.get()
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

/// A vágás miatt felnagyított doboz hosszabb oldalának korlátja (PicasaPy `_MAX_PREVIEW_EDGE`).
const VAGOTT_OLDAL_MAX: u32 = 2560;

/// A vágatlan forráskép doboza: a vágás a képnek csak egy részét hagyja meg, ezért a
/// kivágott rész akkor tölti ki a képterületet, ha a teljes kép ugyanennyivel nagyobb
/// (#627). Vágás nélkül vagy hibás téglalapnál a doboz változatlan.
pub(crate) fn vagott_doboz(doboz: (u32, u32), lanc: &str, crop: Option<&str>) -> (u32, u32) {
    let keret = pr_render::vagas::tenyleges_lepesek(lanc, crop)
        .iter()
        .rev()
        .find(|lepes| lepes.nev == "crop64")
        .and_then(|lepes| lepes.parameterek.first())
        .and_then(|nyers| crate::szerkeszto_vagas::rect64_dekodol(nyers));
    let Some(keret) = keret else {
        return doboz;
    };
    let nagyobb = |oldal: u32, resz: f64| {
        let teljes = (f64::from(oldal) / resz.clamp(f64::EPSILON, 1.0)).ceil();
        (teljes.min(f64::from(VAGOTT_OLDAL_MAX)) as u32).max(oldal)
    };
    (
        nagyobb(doboz.0, keret.jobb - keret.bal),
        nagyobb(doboz.1, keret.also - keret.felso),
    )
}

#[cfg(test)]
mod tesztek {
    use super::{beallit, dekodolasi_cel, fizikai, utolso, vagott_doboz};

    /// A középső negyed: mindkét irányban a kép fele.
    const FEL: &str = "rect64(40004000c000c000)";

    #[test]
    fn a_vagas_aranyaban_no_a_forraskep_doboza() {
        let lanc = "crop64=1,40004000c000c000;";
        assert_eq!(vagott_doboz((692, 456), lanc, Some(FEL)), (1384, 912));
        assert_eq!(
            vagott_doboz((692, 456), lanc, Some("rect64(00000000ffff8000)")),
            (693, 912),
            "csak a vágott irányban"
        );
    }

    #[test]
    fn vagas_nelkul_es_hibas_teglalapnal_a_doboz_valtozatlan() {
        let lanc = "crop64=1,40004000c000c000;";
        assert_eq!(vagott_doboz((692, 456), "", None), (692, 456));
        // a crop kulcs nélküli lépés nem vág, csak előzmény
        assert_eq!(vagott_doboz((692, 456), lanc, None), (692, 456));
        assert_eq!(
            vagott_doboz((692, 456), lanc, Some("rect64(c000c00040004000)")),
            (692, 456)
        );
    }

    #[test]
    fn apro_vagasnal_a_doboz_legfeljebb_2560_de_a_kepteruletnel_nem_kisebb() {
        let lanc = "crop64=1,1000100011001100;";
        let apro = Some("rect64(1000100011001100)");
        assert_eq!(vagott_doboz((692, 456), lanc, apro), (2560, 2560));
        assert_eq!(vagott_doboz((3280, 2068), lanc, apro), (3280, 2560));
    }

    #[test]
    fn kettes_scale_factor_mellett_a_fizikai_meret_a_logikai_ketszerese() {
        // 1920x1080 logikai ablak 2-es méretaránnyal: a képterület fizikailag
        // (1920-280)*2 x (1080-46)*2, nem a régi 1024x768.
        assert_eq!(fizikai(1920.0, 1080.0, 2.0, 280.0), (3280, 2068));
        assert_eq!(fizikai(1920.0, 1080.0, 1.0, 280.0), (1640, 1034));
        assert_eq!(fizikai(1280.0, 800.0, 1.5, 280.0), (1500, 1131));
        // zárt bal fiók mellett csak az 1 képpontos perem vonódik le (#1001)
        assert_eq!(fizikai(1920.0, 1080.0, 1.0, 1.0), (1919, 1034));
    }

    #[test]
    fn hibas_scale_factor_es_kis_ablak_sem_ad_nullat() {
        assert_eq!(fizikai(1920.0, 1080.0, 0.0, 280.0), (1640, 1034));
        assert_eq!(fizikai(200.0, 30.0, 2.0, 280.0), (2, 2));
    }

    /// A cél a felület száláé: egy másik szál (másik próba) írása nem látszik (#951).
    #[test]
    fn masik_szal_irasa_nem_latszik() {
        beallit((1640, 1034));
        assert!(std::thread::spawn(|| beallit((3280, 2068))).join().is_ok());
        assert_eq!(utolso(), (1640, 1034));
    }

    #[test]
    fn a_jelentett_meret_a_dekodolas_celja() {
        beallit(fizikai(1920.0, 1080.0, 2.0, 280.0));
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
        let (legalabb, szel, mag) = dekodolasi_cel(fizikai(1920.0, 1080.0, 2.0, 280.0));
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
