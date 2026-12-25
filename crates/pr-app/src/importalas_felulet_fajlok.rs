//! Az importálás fájlműveletei (#629): másolás ideiglenes néven, felülírás nélküli elnevezés és a
//! cél szabad helye. Csak háttérszálról hívható.

use std::fmt::Display;
use std::fs;
use std::io::{Cursor, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;

use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};

use pr_scan::fajltipusok::{media_fajta, Fajta};

use super::kiserok::{self, Kisero};
use crate::naplo;

#[path = "importalas_felulet_kockak.rs"]
mod kockak;

/// A célmappába ideiglenes néven ír, majd a kész fájlt úgy nevezi el, hogy meglévőt ne írjon
/// felül. A megőrzött eredeti, a pillanatképek és az ini-szakaszok a másolattal mennek. Hiba
/// esetén sem csonka fájl, sem fél másolat nem marad a célmappában.
pub(super) fn masol_a_mappaba(
    cel_mappa: &Path,
    forras: &Path,
    hatar: u32,
    resz_horog: Option<&dyn Fn(&Path)>,
) -> Result<(PathBuf, u64), String> {
    let kiserok = kiserok::forras_kiseroi(forras)?;
    let ideiglenes = ideiglenes_fajl(cel_mappa)?;
    let eredmeny =
        masol_vagy_atmeretez(forras, &ideiglenes, hatar, ment_atmeretezettet).and_then(|bajt| {
            if let Some(horog) = resz_horog {
                horog(forras);
            }
            vegleges_nevre(&ideiglenes, cel_mappa, forras, &kiserok).map(|cel| (cel, bajt))
        });
    if eredmeny.is_err() {
        torol_felbemaradtat(&ideiglenes);
    }
    let (cel, bajt) = eredmeny?;
    if let Err(hiba) = kiserok::masolat_melle_visz(forras, &cel, &kiserok) {
        torol_felbemaradtat(&cel);
        return Err(hiba);
    }
    Ok((cel, bajt))
}

/// Üres fájlt hoz létre; `false`, ha a név már foglalt.
fn lefoglal(ut: &Path) -> Result<bool, String> {
    match fs::OpenOptions::new().write(true).create_new(true).open(ut) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(format!("{}: {e}", ut.display())),
    }
}

/// Az ideiglenes fájl kiterjesztése nem média, így a mappafigyelő nem veszi fel.
fn ideiglenes_fajl(cel_mappa: &Path) -> Result<PathBuf, String> {
    let mut sorszam = 0usize;
    loop {
        let ut = cel_mappa.join(format!(".import-{}-{sorszam}.resz", std::process::id()));
        if lefoglal(&ut)? {
            return Ok(ut);
        }
        sorszam += 1;
    }
}

fn vegleges_nevre(
    ideiglenes: &Path,
    cel_mappa: &Path,
    forras: &Path,
    kiserok: &[Kisero],
) -> Result<PathBuf, String> {
    loop {
        let cel = egyedi_cel(cel_mappa, forras, kiserok);
        if !lefoglal(&cel)? {
            continue;
        }
        // A `rename` csak a saját, imént lefoglalt üres fájlunkat írja felül.
        if let Err(e) = fs::rename(ideiglenes, &cel) {
            torol_felbemaradtat(&cel);
            return Err(format!("{}: {e}", cel.display()));
        }
        return Ok(cel);
    }
}

fn torol_felbemaradtat(ut: &Path) {
    if let Err(e) = fs::remove_file(ut) {
        if e.kind() != ErrorKind::NotFound {
            naplo(&format!(
                "import: a félbemaradt fájl nem törölhető ({}): {e}",
                ut.display()
            ));
        }
    }
}

/// A törött hivatkozás is foglalt név: a `exists` követné, és az írás a céljába menne. Foglalt az a
/// név is, amely mellett a kísérők helye nem szabad (PicasaPy `_unique_target`).
fn foglalt(ut: &Path, kiserok: &[Kisero]) -> bool {
    ut.symlink_metadata().is_ok() || !kiserok::kisero_hely_szabad(ut, kiserok)
}

fn egyedi_cel(cel_mappa: &Path, forras: &Path, kiserok: &[Kisero]) -> PathBuf {
    let torzs = forras
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "import".to_owned());
    let kiterj = forras
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let elso = cel_mappa.join(format!("{torzs}{kiterj}"));
    if !foglalt(&elso, kiserok) {
        return elso;
    }
    let mut sorszam = 1usize;
    loop {
        let jelolt = cel_mappa.join(format!("{torzs}-{sorszam}{kiterj}"));
        if !foglalt(&jelolt, kiserok) {
            return jelolt;
        }
        sorszam += 1;
    }
}

/// A kicsinyített kép mentője; a próbák hibásra cserélik.
type Mento = fn(&DynamicImage, ImageFormat, &Path, &Path) -> Result<(), String>;

/// A határnál nagyobb képet kicsinyítve írja ki, a saját formátumában. Minden kép kicsinyül, amit
/// a program dekódolni tud; amit nem (film, nyers kép, ismeretlen formátum), az érintetlen
/// másolatként megy át, a másolás nem áll le miatta (PicasaPy `atmeretez_masolatot`). Az animált
/// és a többoldalas fájl is érintetlen marad: a kicsinyítés csak az első képkockát tartaná meg.
fn masol_vagy_atmeretez(forras: &Path, cel: &Path, hatar: u32, ment: Mento) -> Result<u64, String> {
    // a nyers kép legtöbbször TIFF-szerkezetű: dekódolható volna, de a kicsinyítés tönkretenné
    let nyers = matches!(media_fajta(forras), Some(Fajta::Nyers));
    if hatar > 0 && !nyers {
        if let Ok((kep, formatum)) = dekodol_forrast(forras) {
            let nagy = kep.width().max(kep.height()) > hatar;
            if nagy && !kockak::tobb_kocka(forras, formatum) {
                // arányosan befér a határ szerinti négyzetbe, a színcsatornái megmaradnak
                let kicsi = kep.thumbnail(hatar, hatar);
                match ment(&kicsi, formatum, forras, cel) {
                    Ok(()) => {
                        idot_atvisz(forras, cel, true);
                        return fs::metadata(cel)
                            .map(|m| m.len())
                            .map_err(|e| e.to_string());
                    }
                    Err(ok) => naplo(&format!(
                        "import: a kép nem méretezhető át, érintetlen másolat készül ({}): {ok}",
                        forras.display()
                    )),
                }
            }
        }
    }
    let bajt = fs::copy(forras, cel).map_err(|e| format!("{}: {e}", forras.display()))?;
    idot_atvisz(forras, cel, cfg!(unix));
    Ok(bajt)
}

/// A forráskép az EXIF-tájolása szerint állítva, és a formátuma. A formátumot a fájl tartalma
/// adja, nem a kiterjesztése: így a `.jpe` nevű JPEG is kicsinyül, a kimenet pedig abban a
/// formátumban készül, amelyből a kép dekódolható volt.
fn dekodol_forrast(forras: &Path) -> Result<(DynamicImage, ImageFormat), String> {
    let hiba = |e: &dyn Display| format!("{}: {e}", forras.display());
    let olvaso = ImageReader::open(forras)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|e| hiba(&e))?;
    let formatum = olvaso
        .format()
        .ok_or_else(|| hiba(&"ismeretlen képformátum"))?;
    let mut dekoder = olvaso.into_decoder().map_err(|e| hiba(&e))?;
    // ugyanaz a memóriakorlát, mint a bélyegképek dekódolásánál
    let mut korlat = Limits::default();
    korlat
        .reserve(dekoder.total_bytes())
        .map_err(|e| hiba(&e))?;
    dekoder.set_limits(korlat).map_err(|e| hiba(&e))?;
    // a sérült EXIF nem akadálya a kicsinyítésnek
    let tajolas = dekoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut kep = DynamicImage::from_decoder(dekoder).map_err(|e| hiba(&e))?;
    kep.apply_orientation(tajolas);
    Ok((kep, formatum))
}

/// A PicasaPy `copy2` a módosítási időt is átviszi (a dátum szerinti nézet ebből dolgozik).
/// Windowson a `fs::copy` ezt magától megteszi, az újrakódolt kép viszont ott is az import idejét
/// kapná.
fn idot_atvisz(forras: &Path, cel: &Path, kell: bool) {
    if !kell {
        return;
    }
    let atvitel = fs::metadata(forras)
        .and_then(|adat| adat.modified())
        .and_then(|ido| {
            // Unixon az írásvédett másolat ideje is állítható, Windowson ehhez írási jog kell
            let fajl = if cfg!(unix) {
                fs::File::open(cel)?
            } else {
                fs::File::options().write(true).open(cel)?
            };
            fajl.set_modified(ido)
        });
    if let Err(e) = atvitel {
        naplo(&format!(
            "import: a módosítási idő nem vihető át ({}): {e}",
            cel.display()
        ));
    }
}

/// A kicsinyített kép a forrás formátumában, memóriában kódolva.
///
/// A JPEG-ben a készítés ideje és a fényképezőgép adatai megmaradnak: a forrás a másolás után
/// törölhető, tehát máshol nem lennének meg. A PNG átlátszósága megmarad. A PicasaPy itt minden
/// kicsinyített képet JPEG-ként ír ki az eredeti néven, az átlátszóságot eldobva (mérve
/// 2026-12-22-én); a PicaRust a kiterjesztés szerint nyit meg, ezért a formátum nem változhat.
fn kodol(kep: &DynamicImage, formatum: ImageFormat, forras: &Path) -> Result<Vec<u8>, String> {
    let mut kodolt = Vec::new();
    if formatum == ImageFormat::Jpeg {
        kep.to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(&mut kodolt, 90))
            .map_err(|e| e.to_string())?;
        return Ok(crate::exportalas::metaadat_atvitele(forras, kodolt));
    }
    let irando = if kep.color().has_alpha() {
        DynamicImage::ImageRgba8(kep.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(kep.to_rgb8())
    };
    irando
        .write_to(&mut Cursor::new(&mut kodolt), formatum)
        .map_err(|e| e.to_string())?;
    Ok(kodolt)
}

/// A célfájlhoz csak a kész kódolás után nyúl: sikertelen kódolás után nem marad csonka fájl.
fn ment_atmeretezettet(
    kep: &DynamicImage,
    formatum: ImageFormat,
    forras: &Path,
    cel: &Path,
) -> Result<(), String> {
    let hiba = |e: &dyn Display| format!("Átméretezett kép mentési hiba: {e}");
    let kodolt = kodol(kep, formatum, forras).map_err(|e| hiba(&e))?;
    fs::write(cel, kodolt).map_err(|e| hiba(&e))
}

/// A PicasaPy `has_enough_free_space`: a forrásfájlok összmérete elfér-e a célban. Ha a szabad
/// hely nem állapítható meg, a másolás elindul.
pub(crate) fn van_eleg_hely<'a>(
    forrasok: impl Iterator<Item = &'a Path>,
    cel: &Path,
    szabad_hely: fn(&Path) -> Option<u64>,
) -> bool {
    let szukseges: u64 = forrasok
        .filter_map(|forras| fs::metadata(forras).ok())
        .map(|adat| adat.len())
        .sum();
    !szabad_hely(cel).is_some_and(|szabad| szabad < szukseges)
}

/// A cél legközelebbi létező őse szerinti meghajtó szabad bájtjai.
pub(crate) fn szabad_bajt(cel: &Path) -> Option<u64> {
    let letezo = cel.ancestors().find(|ut| ut.exists())?;
    if cfg!(windows) {
        return windows_szabad_bajt(letezo);
    }
    let mut parancs = Command::new("df");
    parancs.args(["-Pk", "--"]).arg(letezo).env("LC_ALL", "C");
    df_szabad_bajt(&siker_kimenete(&mut parancs)?)
}

fn siker_kimenete(parancs: &mut Command) -> Option<String> {
    let kimenet = parancs.output().ok().filter(|k| k.status.success())?;
    Some(String::from_utf8_lossy(&kimenet.stdout).into_owned())
}

/// A `df -Pk` utolsó sorának szabad blokkjai bájtban. A fájlrendszer és a csatolási pont nevében
/// lehet szóköz, ezért a foglaltság (`%`) előtti mezőt olvassa.
fn df_szabad_bajt(kimenet: &str) -> Option<u64> {
    let sor = kimenet.lines().rfind(|sor| !sor.trim().is_empty())?;
    let mezok: Vec<&str> = sor.split_whitespace().collect();
    let foglaltsag = mezok.iter().position(|mezo| {
        mezo.strip_suffix('%')
            .is_some_and(|szam| szam.parse::<u64>().is_ok())
    })?;
    let blokk: u64 = mezok.get(foglaltsag.checked_sub(1)?)?.parse().ok()?;
    blokk.checked_mul(1024)
}

/// Az útvonal környezeti változóban megy át, a parancs szövegébe nem kerül.
fn windows_szabad_bajt(cel: &Path) -> Option<u64> {
    let mut parancs = Command::new("powershell.exe");
    parancs
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "[System.IO.DriveInfo]::new([System.IO.Path]::GetPathRoot($env:IMPORT_CEL)).AvailableFreeSpace",
        ])
        .env("IMPORT_CEL", cel);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    siker_kimenete(&mut parancs)?.trim().parse().ok()
}

#[cfg(test)]
mod tesztek {
    #[cfg(unix)]
    use super::szabad_bajt;
    use super::{df_szabad_bajt, masol_vagy_atmeretez, ment_atmeretezettet};

    /// Ha a kicsinyített kép nem írható ki, a fájl bájtra azonos másolatként megy át.
    #[test]
    fn a_nem_ujrakodolhato_kep_erintetlen_masolatkent_megy_at() -> Result<(), String> {
        let mappa = std::env::temp_dir().join(format!("picarust-atmeretez-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|e| e.to_string())?;
        let forras = mappa.join("nagy.png");
        image::RgbImage::from_pixel(1000, 600, image::Rgb([90, 120, 150]))
            .save(&forras)
            .map_err(|e| e.to_string())?;
        let cel = mappa.join("masolat.resz");
        let eredmeny =
            masol_vagy_atmeretez(
                &forras,
                &cel,
                800,
                |_, _, _, _| Err("nem írható".to_owned()),
            );
        let forras_bajtok = std::fs::read(&forras).map_err(|e| e.to_string());
        let cel_bajtok = std::fs::read(&cel).map_err(|e| e.to_string());
        let _ = std::fs::remove_dir_all(&mappa);
        let (forras_bajtok, cel_bajtok) = (forras_bajtok?, cel_bajtok?);
        assert_eq!(eredmeny, Ok(forras_bajtok.len() as u64));
        assert!(forras_bajtok == cel_bajtok, "a másolat nem bájtra azonos");
        Ok(())
    }

    struct Mappa(std::path::PathBuf);

    impl Mappa {
        fn uj(nev: &str) -> Result<Self, String> {
            let ut = std::env::temp_dir().join(format!("picarust-{nev}-{}", std::process::id()));
            std::fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
            Ok(Self(ut))
        }
    }

    impl Drop for Mappa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A kicsinyítés a fájl tartalma szerint dönt, nem a kiterjesztése szerint: a `.jpe` nevű
    /// JPEG is kicsinyül, és JPEG marad.
    #[test]
    fn a_jpe_kiterjesztesu_jpeg_is_kicsinyul() -> Result<(), String> {
        let mappa = Mappa::uj("atmeretez-jpe")?;
        let forras = mappa.0.join("nagy.jpe");
        image::RgbImage::from_pixel(1000, 600, image::Rgb([90, 120, 150]))
            .save_with_format(&forras, image::ImageFormat::Jpeg)
            .map_err(|e| e.to_string())?;
        let cel = mappa.0.join("masolat.resz");

        masol_vagy_atmeretez(&forras, &cel, 800, ment_atmeretezettet)?;

        let bajtok = std::fs::read(&cel).map_err(|e| e.to_string())?;
        assert!(bajtok.starts_with(b"\xff\xd8"), "a másolat nem JPEG");
        let kep = image::load_from_memory(&bajtok).map_err(|e| e.to_string())?;
        assert_eq!((kep.width(), kep.height()), (800, 480));
        Ok(())
    }

    /// A kicsinyített PNG PNG marad, és az átlátszósága megmarad.
    #[test]
    fn a_kicsinyitett_png_megtartja_az_atlatszosagot() -> Result<(), String> {
        let mappa = Mappa::uj("atmeretez-alfa")?;
        let forras = mappa.0.join("alfa.png");
        // a bal fele átlátszatlan, a jobb fele teljesen átlátszó
        image::RgbaImage::from_fn(1000, 600, |x, _| {
            image::Rgba([90, 120, 150, if x < 500 { 255 } else { 0 }])
        })
        .save(&forras)
        .map_err(|e| e.to_string())?;
        let cel = mappa.0.join("masolat.resz");

        masol_vagy_atmeretez(&forras, &cel, 800, ment_atmeretezettet)?;

        let bajtok = std::fs::read(&cel).map_err(|e| e.to_string())?;
        assert!(bajtok.starts_with(b"\x89PNG"), "a másolat nem PNG");
        let kep = image::load_from_memory(&bajtok).map_err(|e| e.to_string())?;
        assert_eq!((kep.width(), kep.height()), (800, 480));
        assert!(kep.color().has_alpha(), "az alfa-csatorna elveszett");
        let kep = kep.to_rgba8();
        assert_eq!(kep.get_pixel(100, 240).0, [90, 120, 150, 255]);
        assert_eq!(kep.get_pixel(700, 240).0[3], 0);
        Ok(())
    }

    /// Minden képformátum kicsinyül, amit a program meg tud nyitni, és a másolat a forrás
    /// formátumában marad (a lelet 1.8 pontja).
    #[test]
    fn minden_megnyithato_formatum_kicsinyul_a_sajat_formatumaban() -> Result<(), String> {
        let mappa = Mappa::uj("atmeretez-formatumok")?;
        for (kiterjesztes, formatum) in [
            ("jpg", image::ImageFormat::Jpeg),
            ("png", image::ImageFormat::Png),
            ("bmp", image::ImageFormat::Bmp),
            ("gif", image::ImageFormat::Gif),
            ("tif", image::ImageFormat::Tiff),
            ("webp", image::ImageFormat::WebP),
        ] {
            let forras = mappa.0.join(format!("nagy.{kiterjesztes}"));
            image::RgbImage::from_pixel(1000, 600, image::Rgb([90, 120, 150]))
                .save_with_format(&forras, formatum)
                .map_err(|e| format!("{kiterjesztes}: {e}"))?;
            let cel = mappa.0.join(format!("masolat-{kiterjesztes}.resz"));

            masol_vagy_atmeretez(&forras, &cel, 800, ment_atmeretezettet)?;

            let bajtok = std::fs::read(&cel).map_err(|e| e.to_string())?;
            assert_eq!(
                image::guess_format(&bajtok).ok(),
                Some(formatum),
                "{kiterjesztes}: a másolat formátuma megváltozott"
            );
            let kep = image::load_from_memory(&bajtok).map_err(|e| e.to_string())?;
            assert_eq!(
                (kep.width(), kep.height()),
                (800, 480),
                "{kiterjesztes}: a kép mérete nem csökkent"
            );
        }
        Ok(())
    }

    /// Az animált kép minden képkockája megmarad: a kicsinyítés csak az elsőt írná vissza, és a
    /// forrása a másolás után törölhető.
    #[test]
    fn az_animalt_gif_atmeretezesnel_is_erintetlen_masolat() -> Result<(), String> {
        let mappa = Mappa::uj("atmeretez-animalt")?;
        let forras = mappa.0.join("animalt.gif");
        let fajl = std::fs::File::create(&forras).map_err(|e| e.to_string())?;
        let kocka = |szin| {
            image::Frame::new(image::RgbaImage::from_pixel(
                1000,
                600,
                image::Rgba([szin, 120, 150, 255]),
            ))
        };
        let mut kodolo = image::codecs::gif::GifEncoder::new(fajl);
        kodolo
            .encode_frames([kocka(10), kocka(200)])
            .map_err(|e| e.to_string())?;
        drop(kodolo);
        let cel = mappa.0.join("masolat.resz");

        masol_vagy_atmeretez(&forras, &cel, 800, ment_atmeretezettet)?;

        let eredeti = std::fs::read(&forras).map_err(|e| e.to_string())?;
        let masolat = std::fs::read(&cel).map_err(|e| e.to_string())?;
        assert!(eredeti == masolat, "az animált kép másolata megváltozott");
        Ok(())
    }

    /// A nyers kép TIFF-szerkezetű, ezért dekódolható volna, mégis bájtra azonosan megy át: a
    /// forrása a másolás után törölhető, a kicsinyítés tehát az egyetlen eredetit rontaná el.
    #[test]
    fn a_nyers_kep_atmeretezesnel_is_erintetlen_masolat() -> Result<(), String> {
        let mappa = Mappa::uj("atmeretez-nyers")?;
        for kiterjesztes in ["nef", "DNG", "cr2"] {
            let forras = mappa.0.join(format!("nagy.{kiterjesztes}"));
            image::RgbImage::from_pixel(1000, 600, image::Rgb([90, 120, 150]))
                .save_with_format(&forras, image::ImageFormat::Tiff)
                .map_err(|e| e.to_string())?;
            let cel = mappa.0.join(format!("masolat-{kiterjesztes}.resz"));

            masol_vagy_atmeretez(&forras, &cel, 800, ment_atmeretezettet)?;

            let eredeti = std::fs::read(&forras).map_err(|e| e.to_string())?;
            let masolat = std::fs::read(&cel).map_err(|e| e.to_string())?;
            assert!(eredeti == masolat, "{kiterjesztes}: a másolat megváltozott");
        }
        Ok(())
    }

    /// Ha a kódolás nem sikerül (itt: a DDS formátumnak nincs írója), a mentés a célfájlhoz hozzá
    /// sem nyúl: nem csonkolja és nem írja félig.
    #[test]
    fn a_sikertelen_kodolas_nem_nyul_a_celfajlhoz() -> Result<(), String> {
        let mappa = Mappa::uj("atmeretez-csonka")?;
        let forras = mappa.0.join("kep.dds");
        let cel = mappa.0.join("masolat.resz");
        std::fs::write(&cel, b"korabbi tartalom").map_err(|e| e.to_string())?;
        let kep = image::DynamicImage::ImageRgb8(image::RgbImage::new(8, 8));

        let eredmeny = ment_atmeretezettet(&kep, image::ImageFormat::Dds, &forras, &cel);

        assert!(eredmeny.is_err(), "a DDS-nek nincs írója");
        let tartalom = std::fs::read(&cel).map_err(|e| e.to_string())?;
        assert_eq!(tartalom, b"korabbi tartalom");
        Ok(())
    }

    #[test]
    fn a_df_kimenetebol_a_szabad_hely_bajtban_jon() {
        let kimenet = "Filesystem 1024-blocks Used Available Capacity Mounted on\n\
                       //nas/Kozos Mappa 1000 400 600 40% /mnt/kozos mappa\n";
        assert_eq!(df_szabad_bajt(kimenet), Some(600 * 1024));
        assert_eq!(
            df_szabad_bajt("Filesystem 1024-blocks Used Available\n"),
            None
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_meg_nem_letezo_cel_szabad_helye_is_megallapithato() {
        let cel = std::env::temp_dir().join("picarust-nincs-meg/almappa");
        assert!(szabad_bajt(&cel).is_some_and(|bajt| bajt > 0));
    }

    fn app2_szegmens(azonosito_es_torzs: &[u8]) -> Vec<u8> {
        let hossz = (2 + azonosito_es_torzs.len()) as u16;
        let mut s = vec![0xFF, 0xE2];
        s.extend_from_slice(&hossz.to_be_bytes());
        s.extend_from_slice(azonosito_es_torzs);
        s
    }

    #[test]
    fn az_atmeretezett_jpeg_megorzi_az_icc_szinprofilt_777() -> Result<(), String> {
        let (forras, kimenet) = atmeretezett_icc(b"RGB ")?;
        assert_eq!(forras.len(), 2);
        assert_eq!(kimenet, forras);
        // a kimenet RGB, ezért a szürke és a CMYK profil nem kerülhet rá
        assert!(atmeretezett_icc(b"GRAY")?.1.is_empty());
        assert!(atmeretezett_icc(b"CMYK")?.1.is_empty());
        Ok(())
    }

    type Szegmensek = Vec<Vec<u8>>;

    /// Kétrészes, adott színterű profillal ellátott JPEG átméretezése: a forrás és a kimenet
    /// ICC-szegmensei.
    fn atmeretezett_icc(szinter: &[u8; 4]) -> Result<(Szegmensek, Szegmensek), String> {
        let mappa = Mappa::uj("atmeretez-icc")?;
        let forras = mappa.0.join("forras-icc.jpg");
        let cel_resz = mappa.0.join("cel-icc.resz");

        let mut nyers_jpg = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            320,
            240,
            image::Rgb([80, 140, 200]),
        ))
        .write_to(
            &mut std::io::Cursor::new(&mut nyers_jpg),
            image::ImageFormat::Jpeg,
        )
        .map_err(|e| e.to_string())?;

        let mut elso = b"ICC_PROFILE\0\x01\x02".to_vec();
        elso.extend_from_slice(&[0; 16]);
        elso.extend_from_slice(szinter);
        let icc_1 = app2_szegmens(&elso);
        let icc_2 = app2_szegmens(b"ICC_PROFILE\0\x02\x02MASODIK-RESZ");
        let idegen_app2 = app2_szegmens(b"MPF\0EGYEB");
        let app0_vege = match nyers_jpg.get(2..6) {
            Some(&[0xFF, 0xE0, hi, lo]) => 4 + usize::from(u16::from_be_bytes([hi, lo])),
            _ => 2,
        };
        let mut forras_icc = nyers_jpg[..app0_vege].to_vec();
        forras_icc.extend_from_slice(&icc_1);
        forras_icc.extend_from_slice(&icc_2);
        forras_icc.extend_from_slice(&idegen_app2);
        forras_icc.extend_from_slice(&nyers_jpg[app0_vege..]);
        std::fs::write(&forras, &forras_icc).map_err(|e| e.to_string())?;

        masol_vagy_atmeretez(&forras, &cel_resz, 200, ment_atmeretezettet)?;

        let kimenet = std::fs::read(&cel_resz).map_err(|e| e.to_string())?;
        let dekodolt = image::load_from_memory(&kimenet).map_err(|e| e.to_string())?;
        assert_eq!((dekodolt.width(), dekodolt.height()), (200, 150));

        let talalt_icc = crate::exportalas::metaadat::szegmensek(&kimenet)
            .into_iter()
            .filter(|(m, seg)| *m == 0xE2 && seg.get(4..16) == Some(b"ICC_PROFILE\0"))
            .map(|(_, seg)| seg.to_vec())
            .collect();
        Ok((vec![icc_1, icc_2], talalt_icc))
    }
}
