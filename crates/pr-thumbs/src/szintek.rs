//! A bélyegkép gyorstára szintjei (#1027), a PicasaPy `szintek.py` nyomán.
//!
//! A rács legnagyobb fokozata 256 képpont, ezért a meglévő 144-es szint
//! mellé 256-os szint kerül: nagyra állított rácsnál a bélyegkép nem
//! nagyításból, hanem a 256-os szintet kicsinyítve áll elő, így éles
//! marad. A 144-es gyorstárfájl neve és helye változatlan, a meglévő
//! gyorstár érvényes marad. A 256-os szint külön almappába kerül, a
//! fájlneve ugyanaz a kulcs. A kisebb szint a kész nagyobbikból készül,
//! a forrásképet nem dekódoljuk újra. A felület bekötése a következő
//! szelet, itt csak a `pr-thumbs` csomag változik.

use std::path::{Path, PathBuf};

use crate::belyegkep::{belyeg_rgb_merettel, gyorstar_ut, kicsinyit, ment, Pixelek, MERET};

/// A nagy szint hosszabbik oldala képpontban, a rács legnagyobb fokozata.
pub const NAGY_MERET: u32 = 256;

/// A tartott szintek növő sorrendben: a meglévő és a nagy.
pub const SZINTEK: [u32; 2] = [MERET, NAGY_MERET];

/// A rács fokozatához tartozó legkisebb elegendő szint: az a legkisebb
/// szint, amelyből a cella még kicsinyítéssel áll elő, nagyítás sosem.
/// A legnagyobb szintnél nagyobb cella is a nagy szintet kapja.
pub fn szint_racshoz(cella_px: u32) -> u32 {
    if cella_px <= MERET {
        MERET
    } else {
        NAGY_MERET
    }
}

/// A felső szint mérete a képernyő nagyításával: 256 és az arány
/// szorzata felfelé kerekítve, így nagyított képernyőn is a cella
/// méreténél nagyobb képből készül a cella. Kisebb aránynál a méret
/// 256 marad, a szint sosem kisebb, mint a rács legnagyobb fokozata.
pub fn nagy_szint_merete(arany: f64) -> u32 {
    let meret = (f64::from(NAGY_MERET) * arany).ceil();
    if meret.is_finite() && meret > f64::from(NAGY_MERET) {
        meret.min(f64::from(u32::MAX)) as u32
    } else {
        NAGY_MERET
    }
}

/// A szint gyorstárfájlja. A 144-es szint útja pontosan a [`gyorstar_ut`]
/// útja, neve és helye változatlan. A 256-os szint ugyanazt a fájlnevet
/// kapja a `sz256` almappa alatt. Ismeretlen szint a legkisebb elegendő
/// szintre kerekedik, különben néma, sosem találatot adó tár nyílna.
pub fn gyorstar_ut_szinttel(
    gyorstar: &Path,
    ut: &Path,
    meret: u64,
    mtime_ns: i128,
    szint: u32,
) -> PathBuf {
    let regi = gyorstar_ut(gyorstar, ut, meret, mtime_ns);
    if szint_racshoz(szint) == MERET {
        return regi;
    }
    nagy_szint_utja(&regi)
}

/// A 144-es szint fájljának 256-os szintű párja: ugyanaz a fájlnév a
/// `sz256` almappa alatt. A szerkesztett bélyegkép kulcsa is így kapja meg
/// a nagy szintű fájlját, mert a neve eltér a nyers kép kulcsától.
pub fn nagy_szint_utja(ut: &Path) -> PathBuf {
    let nev = ut
        .file_name()
        .map_or_else(|| PathBuf::from("belyegkep.jpg"), PathBuf::from);
    match ut.parent() {
        Some(szulo) => szulo.join("sz256").join(nev),
        None => PathBuf::from("sz256").join(nev),
    }
}

/// A bélyegkép a kért szinten a gyorstárból; ha nincs meg vagy sérült,
/// elkészíti és elmenti. A 144-es szint a kész 256-osból készül, ha az
/// megvan, a forráskép újradekódolása nélkül. A mentés hibáját
/// a `cache_hiba` kapja, a kép akkor is megjelenik.
pub fn betolt_vagy_keszit_szinttel(
    ut: &Path,
    meret: u64,
    mtime_ns: i128,
    gyorstar: &Path,
    szint: u32,
    cache_hiba: impl FnOnce(&str),
) -> Result<Pixelek, String> {
    let szint = szint_racshoz(szint);
    let cel = gyorstar_ut_szinttel(gyorstar, ut, meret, mtime_ns, szint);
    if let Ok(kep) = image::open(&cel) {
        return Ok(kep.into_rgb8().into());
    }
    if szint == MERET {
        let nagy_ut = gyorstar_ut_szinttel(gyorstar, ut, meret, mtime_ns, NAGY_MERET);
        if let Ok(nagy) = image::open(&nagy_ut) {
            let kicsi = kicsinyit(nagy.into_rgb8(), MERET, MERET);
            if let Err(hiba) = ment(&cel, &kicsi) {
                cache_hiba(&format!("gyorstar-iras sikertelen: {hiba}"));
            }
            return Ok(kicsi.into());
        }
        return crate::belyegkep::betolt_vagy_keszit(ut, meret, mtime_ns, gyorstar, cache_hiba);
    }
    let nagy = belyeg_rgb_merettel(ut, NAGY_MERET)?;
    if let Err(hiba) = ment(&cel, &nagy) {
        cache_hiba(&format!("gyorstar-iras sikertelen: {hiba}"));
    }
    Ok(nagy.into())
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn hiba(e: impl std::fmt::Display) -> String {
        e.to_string()
    }

    #[test]
    fn a_racshoz_a_legkisebb_elegendo_szint_jar() {
        assert_eq!(SZINTEK, [144, 256]);
        for (cella, vart) in [
            (16, 144),
            (72, 144),
            (144, 144),
            (145, 256),
            (256, 256),
            (4000, 256),
        ] {
            assert_eq!(szint_racshoz(cella), vart, "cella {cella}");
        }
    }

    #[test]
    fn a_felso_szint_a_kepernyo_nagyitasat_koveti() {
        for (arany, vart) in [
            (0.5, 256),
            (1.0, 256),
            (1.25, 320),
            (1.5, 384),
            (1.333, 342),
            (2.0, 512),
            (20.0, 5120),
        ] {
            assert_eq!(nagy_szint_merete(arany), vart, "arány {arany}");
        }
        // hibás aránynál a méret a nagy szint marad
        assert_eq!(nagy_szint_merete(f64::NAN), 256);
        assert_eq!(nagy_szint_merete(f64::INFINITY), 256);
        assert_eq!(nagy_szint_merete(f64::NEG_INFINITY), 256);
        assert_eq!(nagy_szint_merete(-1.0), 256);
    }

    #[test]
    fn a_144es_ut_valtozatlan_a_256os_kulon_almappaban() {
        let gyorstar = Path::new("gyorstar");
        let forras = Path::new("kepek/a.jpg");
        let regi = gyorstar_ut(gyorstar, forras, 10, 20);
        let kicsi = gyorstar_ut_szinttel(gyorstar, forras, 10, 20, 144);
        assert_eq!(kicsi, regi, "a 144-es út megváltozott");
        assert_eq!(kicsi.parent(), Some(Path::new("gyorstar/belyegkep")));
        let nagy = gyorstar_ut_szinttel(gyorstar, forras, 10, 20, 256);
        assert_eq!(
            nagy.parent(),
            Some(Path::new("gyorstar/belyegkep/sz256")),
            "a 256-os szint nem külön almappa alatt van"
        );
        assert_eq!(nagy.file_name(), regi.file_name(), "más a fájlnév");
        // ismeretlen szint a legkisebb elegendő szintre kerekedik
        assert_eq!(gyorstar_ut_szinttel(gyorstar, forras, 10, 20, 100), regi);
        assert_eq!(gyorstar_ut_szinttel(gyorstar, forras, 10, 20, 200), nagy);
        // a szerkesztett kulcs nagy szintű párja is a sz256 almappa alatt van
        let szerkesztett = Path::new("gyorstar/belyegkep/0123456789abcdef.jpg");
        assert_eq!(
            nagy_szint_utja(szerkesztett),
            Path::new("gyorstar/belyegkep/sz256/0123456789abcdef.jpg")
        );
    }

    #[test]
    fn a_kis_szint_a_kesz_nagyobbikbol_all_elo() -> Result<(), String> {
        let alap = std::env::temp_dir().join(format!("pr-szintek-1027-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&alap);
        std::fs::create_dir_all(&alap).map_err(hiba)?;
        let forras = alap.join("k.jpg");
        image::RgbImage::from_pixel(800, 600, image::Rgb([40, 80, 120]))
            .save(&forras)
            .map_err(hiba)?;
        let gyorstar = alap.join("gyorstar");
        let nagy = betolt_vagy_keszit_szinttel(&forras, 1, 1, &gyorstar, 256, |_| {})?;
        assert_eq!((nagy.szel, nagy.mag), (256, 192), "a nagy szint mérete");
        assert!(
            gyorstar_ut_szinttel(&gyorstar, &forras, 1, 1, 256).is_file(),
            "a 256-os fájl nem készült el"
        );
        // a forrás olvashatatlanra cserélve: a kis szint csak a kész
        // nagyobbikból állt elő, újradekódolás nélkül
        std::fs::write(&forras, b"ez nem kep").map_err(hiba)?;
        let kicsi = betolt_vagy_keszit_szinttel(&forras, 1, 1, &gyorstar, 144, |_| {})?;
        assert_eq!((kicsi.szel, kicsi.mag), (144, 108), "a kis szint mérete");
        assert!(
            gyorstar_ut(&gyorstar, &forras, 1, 1).is_file(),
            "a 144-es fájl nem a régi helyre készült"
        );
        // a kész nagy szint is a gyorstárból jön vissza, forrás nélkül
        let ujra = betolt_vagy_keszit_szinttel(&forras, 1, 1, &gyorstar, 256, |_| {})?;
        assert_eq!((ujra.szel, ujra.mag), (256, 192));
        let _ = std::fs::remove_dir_all(&alap);
        Ok(())
    }
}
