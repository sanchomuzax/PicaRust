use std::fmt::Write as FmtWrite;
use std::fs::{self, FileTimes, OpenOptions};
#[cfg(unix)]
use std::io::Write;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pr_index::{Index, KepBongeszesiSor, SHEMA_VERZIO};
use pr_scan::{fa_beolvas, Foto, Mappa};

include!("fixtures/metadata_225/oracle.rs");

#[path = "metadata_225/extra.rs"]
mod extra;

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
        let ut = munkafa.join(".tmp").join(format!(
            "pr-index-225-{nev}-{}-{ido}-{sorszam}",
            std::process::id()
        ));
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn minta(root: &Path) -> Result<(), String> {
    let album_a = root.join("album-a");
    let album_b = root.join("album-b");
    let album_hibas = root.join("album-broken");
    for mappa in [&album_a, &album_b, &album_hibas] {
        fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }

    let mintak = generalt_mintak(root)?;
    for nev in ["dated.jpg", "dated.png", "plain.png"] {
        fs::copy(mintak.join(nev), album_a.join(nev)).map_err(|hiba| hiba.to_string())?;
    }
    fs::copy(mintak.join("dated.jpg"), album_b.join("dated.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("plain.jpg"), album_hibas.join("broken.jpg"))
        .map_err(|hiba| hiba.to_string())?;

    fs::write(
        album_a.join(".picasa.ini"),
        "[dated.jpg]\nstar=yes\nhidden=yes\ncaption=Oracle caption\nkeywords=alpha, beta\nrotate=rotate(5)\nflipped=flipped(3)\nfilters=sepia/soften\ngeotag=43.25,-79.50\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::write(
        album_hibas.join(".picasa.ini"),
        b"\xff\xfe\n[broken.jpg\nstar=yes\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    for (relative, mtime_ns) in [
        ("album-a/dated.jpg", 1_700_000_000_000_000_000),
        ("album-a/dated.png", 1_700_000_001_000_000_000),
        ("album-a/plain.png", 1_700_000_002_000_000_000),
        ("album-b/dated.jpg", 1_700_000_003_000_000_000),
        ("album-broken/broken.jpg", 1_700_000_004_000_000_000),
    ] {
        ido_beallit(&root.join(relative), mtime_ns)?;
    }
    Ok(())
}

fn kiegeszito_minta(root: &Path) -> Result<(), String> {
    let extra = root.join("album-extra");
    let legacy = root.join("album-legacy");
    let both = root.join("album-both");
    let dot_directory = root.join("album-dot-directory");
    for mappa in [&extra, &legacy, &both, &dot_directory] {
        fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    let mintak = generalt_mintak(root)?;
    for nev in [
        "north-east.jpg",
        "two-dates.jpg",
        "after-idat.png",
        "sof-less-gps.jpg",
        "large-single-before-idat.png",
        "large-many-after-idat.png",
        "jpeg-garbage.jpg",
    ] {
        fs::copy(mintak.join(nev), extra.join(nev)).map_err(|hiba| hiba.to_string())?;
    }
    fs::copy(mintak.join("dated.jpg"), extra.join("photo.nef")).map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("dated.jpg"), extra.join("clip.mp4")).map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("dated.jpg"), extra.join("changed.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    fs::write(
        extra.join(".picasa.ini"),
        "[NORTH-EAST.JPG]\nstar=yes\ncaption=Mixed case section\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("plain.jpg"), legacy.join("legacy.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    fs::write(
        legacy.join("Picasa.ini"),
        "[LEGACY.JPG]\nstar=yes\ncaption=Legacy file\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("plain.jpg"), both.join("both.jpg")).map_err(|hiba| hiba.to_string())?;
    fs::write(
        both.join(".picasa.ini"),
        "[both.jpg]\nstar=yes\ncaption=Dot file\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::write(
        both.join("Picasa.ini"),
        "[both.jpg]\nstar=no\ncaption=Legacy file\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::copy(mintak.join("plain.jpg"), dot_directory.join("fallback.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    fs::create_dir(dot_directory.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    fs::write(
        dot_directory.join("Picasa.ini"),
        "[fallback.jpg]\nstar=yes\ncaption=Directory fallback\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    for (relative, mtime_ns) in [
        ("album-extra/north-east.jpg", 1_700_000_010_000_000_000),
        ("album-extra/two-dates.jpg", 1_700_000_011_000_000_000),
        ("album-extra/after-idat.png", 1_700_000_012_000_000_000),
        ("album-extra/sof-less-gps.jpg", 1_700_000_013_000_000_000),
        ("album-extra/photo.nef", 1_700_000_014_000_000_000),
        ("album-extra/clip.mp4", 1_700_000_015_000_000_000),
        ("album-extra/changed.jpg", 1_700_000_016_000_000_000),
        ("album-legacy/legacy.jpg", 1_700_000_017_000_000_000),
        (
            "album-extra/large-single-before-idat.png",
            1_700_000_019_000_000_000,
        ),
        (
            "album-extra/large-many-after-idat.png",
            1_700_000_020_000_000_000,
        ),
        ("album-extra/jpeg-garbage.jpg", 1_700_000_021_000_000_000),
        ("album-both/both.jpg", 1_700_000_022_000_000_000),
        (
            "album-dot-directory/fallback.jpg",
            1_700_000_023_000_000_000,
        ),
    ] {
        ido_beallit(&root.join(relative), mtime_ns)?;
    }
    Ok(())
}

fn generalt_mintak(root: &Path) -> Result<PathBuf, String> {
    let konyvtar = root
        .parent()
        .ok_or_else(|| "a mintagyokernek nincs szuloje".to_string())?
        .join("metadata_225_mintak");
    if konyvtar.is_dir() {
        return Ok(konyvtar);
    }
    let generalo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/generate_metadata_225.py");
    let kimenet = Command::new("python3")
        .arg(generalo)
        .arg(&konyvtar)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    if !kimenet.status.success() {
        return Err(String::from_utf8_lossy(&kimenet.stderr).into_owned());
    }
    Ok(konyvtar)
}

fn ido_beallit(fajl: &Path, mtime_ns: u64) -> Result<(), String> {
    let modified = UNIX_EPOCH + Duration::from_nanos(mtime_ns);
    OpenOptions::new()
        .write(true)
        .open(fajl)
        .and_then(|fajl| fajl.set_times(FileTimes::new().set_modified(modified)))
        .map_err(|hiba| hiba.to_string())
}

fn teszt_mappa(fajl: &Path) -> Result<PathBuf, String> {
    fajl.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| "a kepnek nincs szulo mappaja".to_string())
}

fn oracle_sorok(index: &Index, root: &Path) -> Result<String, String> {
    oracle_sorok_mappak(index, root, &["album-a", "album-b", "album-broken"])
}

fn oracle_sorok_mappak(index: &Index, root: &Path, mappa_nevek: &[&str]) -> Result<String, String> {
    let mut kimenet = String::from(
        "relative_path|kind|size|mtime_ns|star|hidden|caption_ini|keywords_ini|rotate_steps|flip_flags|filters|taken_at|orientation|width|height|geotag_ini|exif_lat|exif_lon\n",
    );
    for mappa in mappa_nevek {
        for kep in index
            .kepek_bongeszeshez(&root.join(mappa))
            .map_err(|hiba| hiba.to_string())?
        {
            kimenet.push_str(&oracle_kep_sor(root, &kep)?);
        }
    }
    Ok(kimenet)
}

fn oracle_kep_sor(root: &Path, kep: &KepBongeszesiSor) -> Result<String, String> {
    let relative = kep
        .ut
        .strip_prefix(root)
        .map_err(|hiba| hiba.to_string())?
        .components()
        .map(|resz| resz.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        // A PicasaPy mércéje perjellel írja az utat; Windowson is így kell összevetni.
        .join("/");
    let opt_szam = |ertek: Option<String>| ertek.unwrap_or_else(|| "NULL".to_string());
    let lat = kep
        .exif_lat
        .map_or_else(|| "NULL".to_string(), |v| v.to_string());
    let lon = kep
        .exif_lon
        .map_or_else(|| "NULL".to_string(), |v| v.to_string());
    let mut sor = String::new();
    writeln!(
        sor,
        "{relative}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        kep.kind,
        kep.meret,
        kep.mtime_ns,
        u8::from(kep.csillag),
        u8::from(kep.rejtett),
        mezo(kep.felirat_ini.as_deref()),
        mezo(kep.kulcsszavak_ini.as_deref()),
        kep.rotate_steps,
        kep.flip_flags,
        mezo(kep.filters.as_deref()),
        mezo(kep.taken_at.as_deref()),
        kep.orientation,
        opt_szam(kep.width.map(|v| v.to_string())),
        opt_szam(kep.height.map(|v| v.to_string())),
        mezo(kep.geotag_ini.as_deref()),
        lat,
        lon,
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(sor)
}

fn mezo(ertek: Option<&str>) -> &str {
    ertek.unwrap_or("NULL")
}

fn oracle_osszevet(tenyleges: &str, vart: &str) -> Result<(), String> {
    let tenyleges_sorok: Vec<&str> = tenyleges.lines().collect();
    let vart_sorok: Vec<&str> = vart.lines().collect();
    if tenyleges_sorok.len() != vart_sorok.len() {
        return Err(format!(
            "a sorok száma eltér: Rust={}, PicasaPy={}",
            tenyleges_sorok.len(),
            vart_sorok.len()
        ));
    }
    if tenyleges_sorok.first() != vart_sorok.first() {
        return Err("a mezőfejléc eltér".to_string());
    }
    for (tenyleges_sor, vart_sor) in tenyleges_sorok.iter().zip(&vart_sorok).skip(1) {
        let tenyleges_mezok: Vec<&str> = tenyleges_sor.split('|').collect();
        let vart_mezok: Vec<&str> = vart_sor.split('|').collect();
        if tenyleges_mezok.len() != vart_mezok.len() {
            return Err(format!("mezőszám eltér: {tenyleges_sor} / {vart_sor}"));
        }
        for (index, (tenyleges, vart)) in tenyleges_mezok.iter().zip(&vart_mezok).enumerate() {
            if matches!(index, 16 | 17) {
                if *tenyleges == "NULL" || *vart == "NULL" {
                    if tenyleges != vart {
                        return Err(format!("GPS NULL eltér: {tenyleges_sor} / {vart_sor}"));
                    }
                    continue;
                }
                let tenyleges = tenyleges
                    .parse::<f64>()
                    .map_err(|hiba| format!("a Rust GPS-érték nem szám: {hiba}"))?;
                let vart = vart
                    .parse::<f64>()
                    .map_err(|hiba| format!("a PicasaPy GPS-érték nem szám: {hiba}"))?;
                if (tenyleges - vart).abs() >= 1e-10 {
                    return Err(format!("GPS eltér: Rust={tenyleges}, PicasaPy={vart}"));
                }
            } else if tenyleges != vart {
                return Err(format!("mező eltér: Rust={tenyleges}, PicasaPy={vart}"));
            }
        }
    }
    Ok(())
}

#[test]
fn a_nyers_es_video_fajta_es_metaadata_picasapy_szerinti() -> Result<(), String> {
    let gy = TesztMappa::uj("nyers-video")?;
    let root = gy.join("library");
    fs::create_dir_all(root.join("album")).map_err(|hiba| hiba.to_string())?;
    let minta_jpg = generalt_mintak(&root)?.join("dated.jpg");
    fs::copy(&minta_jpg, root.join("album/photo.nef")).map_err(|hiba| hiba.to_string())?;
    fs::copy(&minta_jpg, root.join("album/clip.mp4")).map_err(|hiba| hiba.to_string())?;

    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;

    let kepek = index
        .kepek_bongeszeshez(&root.join("album"))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(kepek.len(), 2);
    for kep in kepek {
        let vart_fajta = if kep.ut.extension().is_some_and(|ext| ext == "nef") {
            "raw"
        } else {
            "video"
        };
        assert_eq!(kep.kind, vart_fajta);
        assert_eq!(kep.taken_at, None);
        assert_eq!(kep.orientation, 1);
        assert_eq!(kep.width, None);
        assert_eq!(kep.height, None);
        assert_eq!(kep.exif_lat, None);
        assert_eq!(kep.exif_lon, None);
    }
    Ok(())
}

#[test]
fn regi_picasa_ini_olvasodik_dot_fajl_hianyaban() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-picasa-ini")?;
    let root = gy.join("library");
    fs::create_dir_all(root.join("album")).map_err(|hiba| hiba.to_string())?;
    fs::copy(
        generalt_mintak(&root)?.join("plain.jpg"),
        root.join("album/photo.jpg"),
    )
    .map_err(|hiba| hiba.to_string())?;
    fs::write(
        root.join("album/Picasa.ini"),
        "[PHOTO.JPG]\nstar=yes\ncaption=Legacy caption\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let kep = index
        .kepek_bongeszeshez(&root.join("album"))
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "nem talalhato a probakep".to_string())?;

    assert!(kep.csillag);
    assert_eq!(kep.felirat_ini.as_deref(), Some("Legacy caption"));
    Ok(())
}

#[test]
fn eszaki_keleti_gps_es_ket_exif_datumot_indexel() -> Result<(), String> {
    let gy = TesztMappa::uj("feltekek-datumok")?;
    let root = gy.join("library");
    let album = root.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let mintak = generalt_mintak(&root)?;
    for nev in ["north-east.jpg", "two-dates.jpg"] {
        fs::copy(mintak.join(nev), album.join(nev)).map_err(|hiba| hiba.to_string())?;
    }

    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let kepek = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?;
    let gps = kepek
        .iter()
        .find(|kep| {
            kep.ut
                .file_name()
                .is_some_and(|nev| nev == "north-east.jpg")
        })
        .ok_or_else(|| "nem talalhato az eszaki-keleti gps minta".to_string())?;
    let datum = kepek
        .iter()
        .find(|kep| kep.ut.file_name().is_some_and(|nev| nev == "two-dates.jpg"))
        .ok_or_else(|| "nem talalhato a ket datumot tartalmazo minta".to_string())?;

    assert!(gps
        .exif_lat
        .is_some_and(|ertek| (ertek - 51.5).abs() < 1e-10));
    assert!(gps
        .exif_lon
        .is_some_and(|ertek| (ertek - 0.11666666666666667).abs() < 1e-10));
    assert_eq!(datum.taken_at.as_deref(), Some("2022-03-04T05:06:07"));
    Ok(())
}

#[test]
fn png_idat_utani_exifet_is_beolvassa() -> Result<(), String> {
    let gy = TesztMappa::uj("png-idat-utan")?;
    let root = gy.join("library");
    let album = root.join("album");
    fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let mintak = generalt_mintak(&root)?;
    let foto = album.join("after-idat.png");
    fs::copy(mintak.join("after-idat.png"), &foto).map_err(|hiba| hiba.to_string())?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;

    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let kep = index
        .kepek_bongeszeshez(&album)
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "nem talalhato az IDAT utani EXIF mintakep".to_string())?;

    assert_eq!(kep.taken_at.as_deref(), Some("2024-05-06T07:08:09"));
    assert_eq!(kep.orientation, 6);
    assert_eq!(kep.width, Some(3));
    assert_eq!(kep.height, Some(2));
    assert!(kep
        .exif_lat
        .is_some_and(|ertek| (ertek + 41.4).abs() < 1e-10));
    assert!(kep
        .exif_lon
        .is_some_and(|ertek| (ertek + 72.5).abs() < 1e-10));
    Ok(())
}

#[test]
fn sofnelkuli_jpeg_gps_evel_is_ures_metaadatot_ad() -> Result<(), String> {
    let gy = TesztMappa::uj("sof-nelkul")?;
    let root = gy.join("library");
    fs::create_dir_all(root.join("album")).map_err(|hiba| hiba.to_string())?;
    let forras =
        fs::read(generalt_mintak(&root)?.join("dated.jpg")).map_err(|hiba| hiba.to_string())?;
    let sof = forras
        .windows(2)
        .position(|ablak| ablak == b"\xff\xc0")
        .ok_or_else(|| "a mintajpeg nem tartalmaz SOF szegmenst".to_string())?;
    let hossz = usize::from(u16::from_be_bytes([
        *forras
            .get(sof + 2)
            .ok_or_else(|| "hianyzik a SOF hossza".to_string())?,
        *forras
            .get(sof + 3)
            .ok_or_else(|| "hianyzik a SOF hossza".to_string())?,
    ]));
    let veg = sof + 2 + hossz;
    let mut kepbajtok = forras[..sof].to_vec();
    kepbajtok.extend_from_slice(
        forras
            .get(veg..)
            .ok_or_else(|| "hibas a SOF szegmens vege".to_string())?,
    );
    fs::write(root.join("album/broken.jpg"), kepbajtok).map_err(|hiba| hiba.to_string())?;

    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let kep = index
        .kepek_bongeszeshez(&root.join("album"))
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "nem talalhato a probakep".to_string())?;

    assert_eq!(kep.taken_at, None);
    assert_eq!(kep.orientation, 1);
    assert_eq!(kep.width, None);
    assert_eq!(kep.height, None);
    assert_eq!(kep.exif_lat, None);
    assert_eq!(kep.exif_lon, None);
    Ok(())
}

#[test]
fn tul_nagy_fajl_mezoket_kihagyja_es_folytatja_a_frissitest() -> Result<(), String> {
    let gy = TesztMappa::uj("tul-nagy")?;
    let root = gy.join("library/album");
    fs::create_dir_all(&root).map_err(|hiba| hiba.to_string())?;
    let mappa = Mappa {
        ut: root.clone(),
        nev: "album".to_string(),
        fotok: vec![
            Foto {
                ut: root.join("oversize.jpg"),
                meret: i64::MAX as u64 + 1,
                mtime_ns: 1,
            },
            Foto {
                ut: root.join("future-time.jpg"),
                meret: 1,
                mtime_ns: i128::from(i64::MAX) + 1,
            },
            Foto {
                ut: root.join("valid.jpg"),
                meret: 1,
                mtime_ns: 1,
            },
        ],
    };
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;

    let osszesites = index.frissit(&[mappa]).map_err(|hiba| hiba.to_string())?;
    let kepek = index
        .kepek_bongeszeshez(&root)
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(osszesites.kepek, 1);
    assert_eq!(kepek.len(), 1);
    assert_eq!(kepek[0].ut.file_name().unwrap_or_default(), "valid.jpg");
    let figyelmeztetesek = index.figyelmeztetesek();
    assert_eq!(figyelmeztetesek.len(), 2);
    assert!(figyelmeztetesek
        .iter()
        .any(|figyelmeztetes| figyelmeztetes.contains("oversize.jpg")));
    assert!(figyelmeztetesek
        .iter()
        .any(|figyelmeztetes| figyelmeztetes.contains("future-time.jpg")));
    Ok(())
}

#[test]
fn meret_vagy_mtime_valtozasra_ujraolvassa_a_metaadatot() -> Result<(), String> {
    let gy = TesztMappa::uj("ujraolvasas")?;
    let root = gy.join("library");
    fs::create_dir_all(root.join("album")).map_err(|hiba| hiba.to_string())?;
    minta(&root)?;
    let foto = root.join("album-a/dated.jpg");
    let mintak = generalt_mintak(&root)?;
    let plain = mintak.join("plain.jpg");
    let dated = mintak.join("dated.jpg");
    fs::copy(&plain, &foto).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&foto, 1_700_000_000_000_000_000)?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let kezdeti_meret = fs::metadata(&foto).map_err(|hiba| hiba.to_string())?.len();
    fs::copy(&dated, &foto).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&foto, 1_700_000_000_000_000_000)?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let meret_valtozas = index
        .kepek_bongeszeshez(&root.join("album-a"))
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .find(|kep| kep.ut.file_name().is_some_and(|nev| nev == "dated.jpg"))
        .ok_or_else(|| "nem talalhato a probakep".to_string())?;
    assert_ne!(meret_valtozas.meret, kezdeti_meret);
    assert_eq!(
        meret_valtozas.taken_at.as_deref(),
        Some("2024-05-06T07:08:09")
    );

    let mut atvaltott_datum = fs::read(&foto).map_err(|hiba| hiba.to_string())?;
    let regi_datum = b"2024:05:06 07:08:09";
    let datum_helye = atvaltott_datum
        .windows(regi_datum.len())
        .position(|ablak| ablak == regi_datum)
        .ok_or_else(|| "nem talalhato az EXIF-datum".to_string())?;
    atvaltott_datum[datum_helye..datum_helye + regi_datum.len()]
        .copy_from_slice(b"2025:05:06 07:08:09");
    fs::write(&foto, atvaltott_datum).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&foto, 1_700_000_001_000_000_000)?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    let ido_valtozas = index
        .kepek_bongeszeshez(&root.join("album-a"))
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .find(|kep| kep.ut.file_name().is_some_and(|nev| nev == "dated.jpg"))
        .ok_or_else(|| "nem talalhato a probakep".to_string())?;
    assert_eq!(ido_valtozas.meret, meret_valtozas.meret);
    assert_eq!(
        ido_valtozas.taken_at.as_deref(),
        Some("2025-05-06T07:08:09")
    );
    Ok(())
}

#[test]
fn minden_bongeszeshez_szukseges_mezo_picasapy_kimenetet_ad() -> Result<(), String> {
    let gy = TesztMappa::uj("oracle")?;
    let root = gy.join("library");
    fs::create_dir_all(&root).map_err(|hiba| hiba.to_string())?;
    minta(&root)?;
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;

    oracle_osszevet(&oracle_sorok(&index, &root)?, PICASAPY_225_ORACLE)?;
    Ok(())
}

#[test]
fn valtozatlan_fajl_metaadatai_megmaradnak_az_ini_mezoi_frissulnek() -> Result<(), String> {
    let gy = TesztMappa::uj("valtozatlan")?;
    let root = gy.join("library");
    fs::create_dir_all(&root).map_err(|hiba| hiba.to_string())?;
    minta(&root)?;
    let foto = root.join("album-a/dated.jpg");
    let mut index = Index::megnyit(&gy.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;

    let meret = fs::metadata(&foto).map_err(|hiba| hiba.to_string())?.len();
    fs::write(&foto, vec![0_u8; meret as usize]).map_err(|hiba| hiba.to_string())?;
    ido_beallit(&foto, 1_700_000_000_000_000_000)?;
    let ini = teszt_mappa(&foto)?.join(".picasa.ini");
    fs::write(ini, "[dated.jpg]\nstar=no\ncaption=Updated caption\n")
        .map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;

    let foto = index
        .kepek_bongeszeshez(&root.join("album-a"))
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .find(|kep| kep.ut.file_name().is_some_and(|nev| nev == "dated.jpg"))
        .ok_or_else(|| "nem talalhato a probakep".to_string())?;
    assert_eq!(foto.taken_at.as_deref(), Some("2024-05-06T07:08:09"));
    assert_eq!(foto.orientation, 6);
    assert_eq!(foto.exif_lat, Some(-41.4));
    assert!(!foto.csillag);
    assert_eq!(foto.felirat_ini.as_deref(), Some("Updated caption"));
    Ok(())
}

#[test]
fn a_meret_es_az_idobelyeg_sqlite_egesz() -> Result<(), String> {
    let gy = TesztMappa::uj("egesz")?;
    let root = gy.join("library");
    fs::create_dir_all(&root).map_err(|hiba| hiba.to_string())?;
    minta(&root)?;
    let adatbazis = gy.join("index.sqlite");
    let mut index = Index::megnyit(&adatbazis).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&fa_beolvas(&root))
        .map_err(|hiba| hiba.to_string())?;
    drop(index);

    let kapcsolat = rusqlite::Connection::open(adatbazis).map_err(|hiba| hiba.to_string())?;
    let tipusok = kapcsolat
        .query_row(
            "SELECT typeof(meret), typeof(mtime_ns) FROM kepek LIMIT 1",
            [],
            |sor| Ok((sor.get::<_, String>(0)?, sor.get::<_, String>(1)?)),
        )
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(tipusok, ("integer".to_string(), "integer".to_string()));
    Ok(())
}

#[test]
fn a_regi_v1_szerkezetet_ujraepiti() -> Result<(), String> {
    let gy = TesztMappa::uj("regi-v1")?;
    let adatbazis = gy.join("index.sqlite");
    let kapcsolat = rusqlite::Connection::open(&adatbazis).map_err(|hiba| hiba.to_string())?;
    kapcsolat
        .execute_batch(
            "CREATE TABLE mappak (ut BLOB PRIMARY KEY NOT NULL, nev TEXT NOT NULL);
             CREATE TABLE kepek (
                 id INTEGER PRIMARY KEY NOT NULL,
                 ut BLOB NOT NULL UNIQUE,
                 mappa BLOB NOT NULL REFERENCES mappak(ut) ON DELETE CASCADE,
                 nev_keres TEXT NOT NULL,
                 meret TEXT NOT NULL,
                 mtime_ns TEXT NOT NULL
             );
             CREATE INDEX kepek_mappa ON kepek(mappa);
             CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(nev);
             PRAGMA user_version = 1;",
        )
        .map_err(|hiba| hiba.to_string())?;
    drop(kapcsolat);

    let index = Index::megnyit(&adatbazis).map_err(|hiba| hiba.to_string())?;
    assert!(PathBuf::from(format!("{}.regi", adatbazis.display())).is_file());
    assert!(index.mappak().map_err(|hiba| hiba.to_string())?.is_empty());
    let kapcsolat = rusqlite::Connection::open(adatbazis).map_err(|hiba| hiba.to_string())?;
    let allapot = kapcsolat
        .query_row("PRAGMA user_version", [], |sor| sor.get::<_, i64>(0))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(allapot, SHEMA_VERZIO);
    kapcsolat
        .prepare("SELECT kind FROM kepek LIMIT 0")
        .map_err(|hiba| hiba.to_string())?;
    Ok(())
}
