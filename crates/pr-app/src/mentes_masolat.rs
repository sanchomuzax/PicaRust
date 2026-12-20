//! A "Mentés másként..." és a "Másolat mentése" közös magja (#601): a szerkesztések
//! beégetése új fájlba, a forrás és a `.picasa.ini` érintetlenül. Mérce a PicasaPy
//! `edit/save_copy.py`, `app/save_as_copy.py`, `app/save_render.py` és
//! `metadata/copy_signature.py` modulja, futtatva mérve: a másolat neve
//! `<tő>-001.<kit>` (ütközésnél `-002`, legfeljebb `-4095`), a Mentés másként
//! fájlválasztója ugyanezt ajánlja fel a kép mappájában, a JPEG-minőség 95, az
//! ini-be semmi nem kerül. A kimenet EXIF- és XMP-aláírása ("PicasaPy", módosítási
//! idő, a forrás eredeti ideje) és a menübeli bekötés külön szelet; ez háttérszálra való.

use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};

use image::{imageops, DynamicImage, ImageFormat, RgbImage};
use pr_ini::mezok::photo_fields;
use pr_ini::IniDocument;
use pr_render::vagas::{alkalmaz_vagassal, tenyleges_lepesek};

/// A mentés hibája a PicasaPy `SaveDialogs.qml` `saveErrorDialog` ágai szerint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MentesHiba {
    Utkozes,  // a cél már létezik (filesaveerr2); felülírás soha nincs
    Azonos,   // a cél azonos a forrással (IDS_CANT_SAVE_TO_SAME)
    Formatum, // nem dekódolható kép vagy nem kódolható célformátum (filesaveerr3)
    Lemez,    // lemezhiba írás közben (CThumbUI::FileSaveCopy:err)
}

impl MentesHiba {
    /// A hibaablak címe: ütközésnél és formátumhibánál "Hiba", különben "Mentés".
    pub fn cim(self) -> &'static str {
        match self {
            Self::Utkozes | Self::Formatum => "Hiba",
            Self::Azonos | Self::Lemez => "Mentés",
        }
    }
    /// A hibaablak hivatalos magyar üzenete.
    pub fn uzenet(self) -> &'static str {
        match self {
            Self::Utkozes => "A fájl mentése nem lehetséges. Már van ilyen nevű fájl.",
            Self::Azonos => "A képet nem lehet kicserélni. Próbálja újra másik fájlnévvel.",
            Self::Formatum => "Fájlformázási hiba miatt a fájl nem menthető.",
            Self::Lemez => {
                "Lemezhiba miatt nem lehetséges a fájlok mentése. Lehet, \
                            hogy a lemez megtelt vagy írásvédett."
            }
        }
    }
}

/// A másolat mért célútvonala: `<tő>-001.<kit>`, szabad sorszámig. Ez a Mentés
/// másként fájlválasztójának felkínált neve és mappája is.
pub fn kovetkezo_masolat_ut(forras: &Path) -> Result<PathBuf, MentesHiba> {
    let mappa = forras.parent().unwrap_or_else(|| Path::new(""));
    let to = forras.file_stem().unwrap_or_default().to_string_lossy();
    let kit = forras
        .extension()
        .map(|k| format!(".{}", k.to_string_lossy()));
    let kit = kit.unwrap_or_default();
    (1..=4095)
        .map(|sorszam| mappa.join(format!("{to}-{sorszam:03}{kit}")))
        .find(|jelolt| !jelolt.exists())
        .ok_or(MentesHiba::Utkozes)
}

/// A szerkesztett kép új fájlba mentése: cél nélkül a `-001` minta adja a nevet
/// (Másolat mentése), megadott céllal oda ír (Mentés másként).
pub fn masolat_mentese(forras: &Path, cel: Option<&Path>) -> Result<PathBuf, MentesHiba> {
    let cel = match cel {
        Some(cel) => cel.to_path_buf(),
        None => kovetkezo_masolat_ut(forras)?,
    };
    if azonos_ut(forras, &cel) {
        return Err(MentesHiba::Azonos);
    }
    if cel.exists() {
        return Err(MentesHiba::Utkozes);
    }
    let bajtok = kodolt(&cel, &renderelt(forras)?)?;
    atomikusan_ir(&cel, &bajtok)?;
    Ok(cel)
}

/// Igaz, ha a két út ugyanarra a fájlra mutat (a cél még nem feltétlenül létezik).
fn azonos_ut(forras: &Path, cel: &Path) -> bool {
    let feloldott = |ut: &Path| {
        fs::canonicalize(ut).unwrap_or_else(|_| {
            let mappa = ut.parent().unwrap_or_else(|| Path::new("."));
            let mappa = fs::canonicalize(mappa).unwrap_or_else(|_| mappa.to_path_buf());
            mappa.join(ut.file_name().unwrap_or_default())
        })
    };
    feloldott(forras) == feloldott(cel)
}

/// A kép a szerkesztésekkel beégetve, a PicasaPy sorrendjében: tükrözés, forgatás,
/// majd a `filters=` lánc a `crop=` kulccsal. EXIF-tájolást egyik program sem alkalmaz.
fn renderelt(forras: &Path) -> Result<RgbImage, MentesHiba> {
    let (lanc, crop, forgatas, tukrozes) = szerkesztes(forras);
    let mut kep = image::open(forras)
        .map_err(|_| MentesHiba::Formatum)?
        .to_rgb8();
    if tukrozes & 1 != 0 {
        imageops::flip_horizontal_in_place(&mut kep);
    }
    if tukrozes & 2 != 0 {
        imageops::flip_vertical_in_place(&mut kep);
    }
    kep = match forgatas % 4 {
        1 => imageops::rotate90(&kep),
        2 => imageops::rotate180(&kep),
        3 => imageops::rotate270(&kep),
        _ => kep,
    };
    let lepesek = tenyleges_lepesek(&lanc, crop.as_deref());
    Ok(alkalmaz_vagassal(&lepesek, &kep, 1.0))
}

/// A kép ini-beli szerkesztése; hiányzó vagy olvashatatlan ini nem szerkeszt.
fn szerkesztes(forras: &Path) -> (String, Option<String>, u32, u8) {
    let ures = (String::new(), None, 0, 0);
    let (Some(mappa), Some(nev)) = (forras.parent(), forras.file_name().and_then(|n| n.to_str()))
    else {
        return ures;
    };
    let ini = [".picasa.ini", "Picasa.ini"].iter().map(|n| mappa.join(n));
    let dokumentum = ini
        .filter(|ut| ut.is_file())
        .find_map(|ut| fs::read(ut).ok())
        .and_then(|bajtok| IniDocument::parse(&bajtok).ok());
    let Some(dokumentum) = dokumentum else {
        return ures;
    };
    let mezok = photo_fields(&dokumentum, nev);
    let crop = dokumentum
        .section(nev)
        .and_then(|s| s.get("crop"))
        .map(str::to_owned);
    let lanc = mezok.filters.unwrap_or_default().to_owned();
    (lanc, crop, mezok.rotate_steps, mezok.flip_flags)
}

/// Kódolás a cél kiterjesztése szerint, JPEG-nél 95-ös minőséggel; kiterjesztés
/// nélkül JPEG készül, ahogy a PicasaPy `_encode_image` ága.
fn kodolt(cel: &Path, kep: &RgbImage) -> Result<Vec<u8>, MentesHiba> {
    let kit = cel.extension().map(|k| k.to_string_lossy().to_lowercase());
    let kit = kit.unwrap_or_default();
    let mut bajtok = Vec::new();
    let eredmeny = if matches!(kit.as_str(), "" | "jpg" | "jpeg") {
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bajtok, 95)
            .encode_image(kep)
            .map_err(|hiba| hiba.to_string())
    } else if matches!(
        kit.as_str(),
        "webp" | "png" | "bmp" | "gif" | "tif" | "tiff"
    ) {
        let formatum = ImageFormat::from_extension(&kit).ok_or(MentesHiba::Formatum)?;
        DynamicImage::ImageRgb8(kep.clone())
            .write_to(&mut Cursor::new(&mut bajtok), formatum)
            .map_err(|hiba| hiba.to_string())
    } else {
        return Err(MentesHiba::Formatum);
    };
    eredmeny.map_err(|_| MentesHiba::Formatum)?;
    Ok(bajtok)
}

/// Kiírás ideiglenes fájlon át, a cél felülírása nélkül: a kemény link létrehozása
/// ütközésnél elbukik, így versenyhelyzetben sem vész el meglévő fájl.
fn atomikusan_ir(cel: &Path, bajtok: &[u8]) -> Result<(), MentesHiba> {
    let mappa = cel.parent().filter(|m| !m.as_os_str().is_empty());
    if let Some(mappa) = mappa {
        fs::create_dir_all(mappa).map_err(|_| MentesHiba::Lemez)?;
    }
    let nev = cel.file_name().unwrap_or_default().to_string_lossy();
    let mappa = mappa.unwrap_or_else(|| Path::new("."));
    static SORSZAM: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let sorszam = SORSZAM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let ideiglenes = mappa.join(format!(".{nev}.tmp-{}-{sorszam}", std::process::id()));
    let iras = (|| -> io::Result<()> {
        let mut fajl = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&ideiglenes)?;
        fajl.write_all(bajtok)?;
        fajl.sync_all()
    })();
    if iras.is_err() {
        drop(fs::remove_file(&ideiglenes));
        return Err(MentesHiba::Lemez);
    }
    // kemény link híján (például FAT) átnevezés, de csak ha a cél még szabad
    let eredmeny = fs::hard_link(&ideiglenes, cel).or_else(|hiba| {
        if hiba.kind() != io::ErrorKind::AlreadyExists && !cel.exists() {
            fs::rename(&ideiglenes, cel)
        } else {
            Err(hiba)
        }
    });
    drop(fs::remove_file(&ideiglenes));
    eredmeny.map_err(|hiba| {
        if hiba.kind() == io::ErrorKind::AlreadyExists {
            MentesHiba::Utkozes
        } else {
            MentesHiba::Lemez
        }
    })
}

#[cfg(test)]
#[path = "mentes_masolat_tesztek.rs"]
mod tesztek;
