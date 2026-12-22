//! Az importálás fájlműveletei (#629): másolás ideiglenes néven, felülírás nélküli elnevezés és a
//! cél szabad helye. Csak háttérszálról hívható.

use std::fs;
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, RgbImage};
use pr_thumbs::belyegkep::{dekodol_tajolva, kicsinyit};

use super::kiserok::{self, Kisero};
use crate::naplo;

/// A célmappába ideiglenes néven ír, majd a kész fájlt úgy nevezi el, hogy meglévőt ne írjon
/// felül. A megőrzött eredeti, a pillanatképek és az ini-szakaszok a másolattal mennek. Hiba
/// esetén sem csonka fájl, sem fél másolat nem marad a célmappában.
pub(super) fn masol_a_mappaba(
    cel_mappa: &Path,
    forras: &Path,
    hatar: u32,
) -> Result<(PathBuf, u64), String> {
    let kiserok = kiserok::forras_kiseroi(forras)?;
    let ideiglenes = ideiglenes_fajl(cel_mappa)?;
    let eredmeny =
        masol_vagy_atmeretez(forras, &ideiglenes, hatar, ment_atmeretezettet).and_then(|bajt| {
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
type Mento = fn(&RgbImage, &Path, &Path) -> Result<(), String>;

/// A határnál nagyobb képet kicsinyítve írja ki. Amit nem lehet dekódolni vagy újrakódolni (film,
/// nyers kép, nem írható formátum), az érintetlen másolatként megy át, a másolás nem áll le miatta
/// (PicasaPy `atmeretez_masolatot`).
fn masol_vagy_atmeretez(forras: &Path, cel: &Path, hatar: u32, ment: Mento) -> Result<u64, String> {
    if hatar > 0 {
        if let Ok(kep) = dekodol_tajolva(forras, u16::MAX) {
            if kep.width().max(kep.height()) > hatar {
                let kicsi = kicsinyit(kep, hatar, hatar);
                match ment(&kicsi, forras, cel) {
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

fn ment_atmeretezettet(kep: &RgbImage, forras: &Path, cel: &Path) -> Result<(), String> {
    let hiba = |e: &dyn std::fmt::Display| format!("Átméretezett kép mentési hiba: {e}");
    let kiterj = forras
        .extension()
        .map(|k| k.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // a `cel` ideiglenes neve nem árulja el a formátumot, azt a forrás adja
    let formatum = if matches!(kiterj.as_str(), "jpg" | "jpeg" | "jpe") {
        ImageFormat::Jpeg
    } else {
        ImageFormat::from_path(forras).map_err(|e| hiba(&e))?
    };
    let mut iro = BufWriter::new(fs::File::create(cel).map_err(|e| hiba(&e))?);
    if formatum == ImageFormat::Jpeg {
        // a készítés ideje és a fényképezőgép adatai a kicsinyített másolatban is maradnak: a
        // forrás a másolás után törölhető, tehát máshol nem lennének meg
        let mut kodolt = Vec::new();
        kep.write_with_encoder(JpegEncoder::new_with_quality(&mut kodolt, 90))
            .map_err(|e| hiba(&e))?;
        let teljes = crate::exportalas::metaadat_atvitele(forras, kodolt);
        iro.write_all(&teljes).map_err(|e| hiba(&e))?;
    } else {
        kep.write_to(&mut iro, formatum).map_err(|e| hiba(&e))?;
    }
    // a puffer kiírásának hibáját (betelt lemez) a `drop` elnyelné
    iro.flush().map_err(|e| hiba(&e))
}

/// A PicasaPy `has_enough_free_space`: a forrásfájlok összmérete elfér-e a célban. Ha a szabad
/// hely nem állapítható meg, a másolás elindul.
pub(super) fn van_eleg_hely<'a>(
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
    use super::{df_szabad_bajt, masol_vagy_atmeretez, szabad_bajt};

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
            masol_vagy_atmeretez(&forras, &cel, 800, |_, _, _| Err("nem írható".to_owned()));
        let forras_bajtok = std::fs::read(&forras).map_err(|e| e.to_string());
        let cel_bajtok = std::fs::read(&cel).map_err(|e| e.to_string());
        let _ = std::fs::remove_dir_all(&mappa);
        let (forras_bajtok, cel_bajtok) = (forras_bajtok?, cel_bajtok?);
        assert_eq!(eredmeny, Ok(forras_bajtok.len() as u64));
        assert!(forras_bajtok == cel_bajtok, "a másolat nem bájtra azonos");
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
}
