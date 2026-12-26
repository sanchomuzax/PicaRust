//! A Poszter készítése motorja (#929), felület nélkül, csak
//! háttérszálról. A PicasaPy a mérce: a sorok és oszlopok számát a nagyítás adja
//! mindkét tengelyen, 200% két sort és két oszlopot ad, 1000% tíz sort és tíz oszlopot,
//! átfedés esetén a belső széleken a cella méretének tized részével nyúlik
//! túl a vágás, minden lap a forrás mappájába kerül JPEG formában, 90-es
//! minőséggel, oszlop-sor-alapnév néven. A választott méret a vágást nem módosítja. A párbeszéd és a menü bekötése külön szelet.

use std::path::{Path, PathBuf};

use image::RgbImage;
use pr_ini::mezok::photo_fields;
use pr_ini::{Encoding, IniDocument};

/// A választható nagyítás értékei százalékban.
pub const NAGYITASOK: [u32; 9] = [200, 300, 400, 500, 600, 700, 800, 900, 1000];

/// Egy cella vágási határa egy tengelyen, átfedés esetén a belső széleken
/// a cella méretének tized részével kiterjesztett, ahogy a PicasaPy számolja.
fn hatar(hossz: u32, darab: u32, sorszam: u32, atfedes: bool) -> (u32, u32) {
    let mut kezdet = sorszam * hossz / darab;
    let mut veg = (sorszam + 1) * hossz / darab;
    if atfedes {
        // A PicasaPy kerekít, nem csonkol: a tized fele felfelé megy.
        let nyulas = ((veg - kezdet) as f64 * 0.10).round() as u32;
        if sorszam > 0 {
            kezdet = kezdet.saturating_sub(nyulas);
        }
        if sorszam + 1 < darab {
            veg = (veg + nyulas).min(hossz);
        }
    }
    (kezdet, veg)
}

/// A kép vágása soronként, oszloponként. Minden lap az oszlop és a
/// sor sorszámával együtt érkezik, nullától számolva.
pub fn lapokra_vag(kep: &RgbImage, nagyitas: u32, atfedes: bool) -> Vec<(u32, u32, RgbImage)> {
    let darab = nagyitas / 100;
    let (szel, mag) = kep.dimensions();
    let mut lapok = Vec::new();
    for sor in 0..darab {
        let (felso, also) = hatar(mag, darab, sor, atfedes);
        for oszlop in 0..darab {
            let (bal, jobb) = hatar(szel, darab, oszlop, atfedes);
            let lap =
                image::imageops::crop_imm(kep, bal, felso, jobb - bal, also - felso).to_image();
            lapok.push((oszlop, sor, lap));
        }
    }
    lapok
}

/// A szerkesztett forráskép: EXIF-tájolás, a `.picasa.ini` szűrői, vágása,
/// tükrözése és forgatása, ahogy a PicasaPy poszter olvassa. A mentett
/// felirat nem kerül rá, a PicasaPy sem rajzolja rá. Olvashatatlan ini
/// esetén hiba jön, mert szerkesztés nélkül minden lap mást adna, mint
/// amit a felhasználó lát. A `.picasa.ini` fájlba nem írunk.
fn szerkesztett_kep(forras: &Path) -> Result<RgbImage, String> {
    let mut lanc = String::new();
    let mut crop = None;
    let mut forgatas = 0;
    let mut tukrozes = 0;
    if let (Some(mappa), Some(nev)) = (forras.parent(), forras.file_name()) {
        let ini_ut = [".picasa.ini", "Picasa.ini"]
            .iter()
            .map(|n| mappa.join(n))
            .find(|ut| ut.exists());
        if let Some(ini_ut) = ini_ut {
            let dokumentum = std::fs::read(&ini_ut)
                .map_err(|e| e.to_string())
                .and_then(|bajtok| IniDocument::parse(&bajtok).map_err(|e| e.to_string()))
                .map_err(|e| {
                    format!(
                        "a kép szerkesztései nem olvashatók ({}): {e}",
                        ini_ut.display()
                    )
                })?;
            if let Some(szakasz) = szakasz(&dokumentum, nev) {
                let mezok = photo_fields(&dokumentum, szakasz.name());
                lanc = mezok.filters.unwrap_or_default().to_owned();
                crop = szakasz.get("crop").map(str::to_owned);
                forgatas = mezok.rotate_steps;
                tukrozes = mezok.flip_flags;
            }
        }
    }
    let mut szemcsek = 0;
    let (kep, _) = crate::exportalas::renderel_szerkesztessel(
        forras,
        &lanc,
        crop.as_deref(),
        &[],
        tukrozes,
        forgatas,
        &mut szemcsek,
    )?;
    Ok(kep)
}

/// A kép szakasza a ini fájlban, nem UTF-8 fájlnévnél is, ahogy az
/// exportálás keresi: a kódolás szerint a latin betűs és a veszteséges
/// alak közül az első találat számít, így a szerkesztések nem maradnak el.
fn szakasz<'a>(
    dokumentum: &'a IniDocument,
    nev: &std::ffi::OsStr,
) -> Option<pr_ini::IniSection<'a>> {
    if let Some(nev) = nev.to_str() {
        return dokumentum.section(nev);
    }
    let veszteseges = nev.to_string_lossy();
    #[cfg(unix)]
    let latin_buf: String = {
        use std::os::unix::ffi::OsStrExt;
        nev.as_bytes().iter().map(|&b| char::from(b)).collect()
    };
    #[cfg(unix)]
    let latin = latin_buf.as_str();
    #[cfg(not(unix))]
    let latin = veszteseges.as_ref();
    let jeloltek: [&str; 2] = match dokumentum.encoding() {
        Encoding::Latin1 => [latin, veszteseges.as_ref()],
        Encoding::Utf8 => [veszteseges.as_ref(), latin],
    };
    let talalat = jeloltek.into_iter().find_map(|n| dokumentum.section(n));
    talalat
}

/// A kijelölt kép vágása a saját mappájába. Előbb minden lap
/// elkészül a memóriában, és csak utána írunk, így kódolási hiba nem hagy
/// félkész sorozatot. Visszaadja minden megírt lap útját soronként.
pub fn poszter_keszit(forras: &Path, nagyitas: u32, atfedes: bool) -> Result<Vec<PathBuf>, String> {
    if !NAGYITASOK.contains(&nagyitas) {
        return Err("A poszter nagyítása 200% és 1000% között választható.".to_owned());
    }
    if !forras.is_file() {
        return Err(format!("A kép nem található: {}", forras.display()));
    }
    let kep = szerkesztett_kep(forras)?;
    if kep.width() == 0 || kep.height() == 0 {
        return Err(format!(
            "A kép nem olvasható: {}",
            forras
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
    }
    if kep.width() < nagyitas / 100 || kep.height() < nagyitas / 100 {
        return Err("A kép túl kicsi ehhez a nagyításhoz.".to_owned());
    }
    let alapnev = forras
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut kesz = Vec::new();
    for (oszlop, sor, lap) in lapokra_vag(&kep, nagyitas, atfedes) {
        let cel = forras.with_file_name(format!("{oszlop}-{sor}-{alapnev}.jpg"));
        let kodolt = crate::exportalas::jpeg_420(&lap, 90)
            .map_err(|e| format!("A lap nem kódolható: {oszlop}-{sor}: {e}"))?;
        kesz.push((cel, kodolt));
    }
    let mut utak = Vec::new();
    let mut ujak = Vec::new();
    for (cel, kodolt) in kesz {
        let volt = cel.exists();
        if let Err(hiba) = std::fs::write(&cel, &kodolt) {
            // Írási hiba esetén az ebben a menetben újonnan írt lap nem
            // marad félkész sorozatként a mappában. A korábban is ott
            // lévő lap felülírása a PicasaPy szerinti marad.
            for ut in &ujak {
                let _ = std::fs::remove_file(ut);
            }
            return Err(hiba.to_string());
        }
        if !volt {
            ujak.push(cel.clone());
        }
        utak.push(cel);
    }
    Ok(utak)
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn minta_kep(szel: u32, mag: u32) -> RgbImage {
        RgbImage::from_fn(szel, mag, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 7])
        })
    }

    #[test]
    fn ketszaz_szazalek_negy_lapot_ad_atfedes_nelkul() {
        let lapok = lapokra_vag(&minta_kep(800, 600), 200, false);
        assert_eq!(lapok.len(), 4);
        for (oszlop, sor, lap) in &lapok {
            assert_eq!(lap.dimensions(), (400, 300));
            // A lap bal felső képpontja a cella helyét mutatja.
            assert_eq!(lap.get_pixel(0, 0).0[0], (oszlop * 400 % 256) as u8);
            assert_eq!(lap.get_pixel(0, 0).0[1], (sor * 300 % 256) as u8);
        }
    }

    #[test]
    fn atfedes_a_belso_szeleken_tiz_szazalekkal_nyulik_tul() {
        // 800 képpont két oszlopra: a cella 400, a nyúlás 40.
        assert_eq!(hatar(800, 2, 0, true), (0, 440));
        assert_eq!(hatar(800, 2, 1, true), (360, 800));
        let lapok = lapokra_vag(&minta_kep(800, 800), 200, true);
        assert!(lapok
            .iter()
            .all(|(_, _, lap)| lap.dimensions() == (440, 440)));
    }

    #[test]
    fn nem_oszthato_meretnel_a_hatarok_osszeernek() {
        // 10 képpont három részre: 0-3, 3-6, 6-10, hézag és átfedés nélkül.
        assert_eq!(hatar(10, 3, 0, false), (0, 3));
        assert_eq!(hatar(10, 3, 1, false), (3, 6));
        assert_eq!(hatar(10, 3, 2, false), (6, 10));
    }

    #[test]
    fn lapok_a_forras_mappajaba_kerulnek_oszlop_sor_nevvel() {
        let mappa = std::env::temp_dir().join(format!("poszter-proba-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).expect("próbamappa");
        let forras = mappa.join("kep.jpg");
        minta_kep(64, 48).save(&forras).expect("forráskép");
        let elotte = std::fs::read(&forras).expect("forrás olvasása");
        let utak = poszter_keszit(&forras, 200, false).expect("poszter");
        assert_eq!(std::fs::read(&forras).expect("forrás újra"), elotte);
        let nevek: Vec<String> = utak
            .iter()
            .map(|u| u.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            nevek,
            ["0-0-kep.jpg", "1-0-kep.jpg", "0-1-kep.jpg", "1-1-kep.jpg"]
        );
        for ut in &utak {
            let lap = image::open(ut).expect("lap").into_rgb8();
            assert_eq!(lap.dimensions(), (32, 24));
        }
        std::fs::remove_dir_all(&mappa).expect("takarítás");
    }

    #[test]
    fn ervenytelen_nagyitas_es_hianyzo_forras_hibat_ad() {
        assert!(poszter_keszit(Path::new("nincs-ilyen.jpg"), 150, false).is_err());
        assert!(poszter_keszit(Path::new("nincs-ilyen.jpg"), 200, false).is_err());
    }
    #[test]
    fn irasi_hiba_utan_nem_marad_felkesz_sorozat() {
        let mappa = std::env::temp_dir().join(format!("poszter-hiba-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).expect("próbamappa");
        let forras = mappa.join("kep.jpg");
        minta_kep(64, 48).save(&forras).expect("forráskép");
        // A második lap helyén mappa áll, oda nem lehet fájlt írni.
        std::fs::create_dir_all(mappa.join("1-0-kep.jpg")).expect("akadály");
        assert!(poszter_keszit(&forras, 200, false).is_err());
        assert!(!mappa.join("0-0-kep.jpg").exists());
        std::fs::remove_dir_all(&mappa).expect("takarítás");
    }

    #[test]
    fn tul_kicsi_kep_hibat_ad_ures_lap_helyett() {
        let mappa = std::env::temp_dir().join(format!("poszter-kicsi-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).expect("próbamappa");
        let forras = mappa.join("kep.jpg");
        minta_kep(4, 4).save(&forras).expect("forráskép");
        assert!(poszter_keszit(&forras, 1000, false).is_err());
        assert!(!mappa.join("0-0-kep.jpg").exists());
        std::fs::remove_dir_all(&mappa).expect("takarítás");
    }
}
