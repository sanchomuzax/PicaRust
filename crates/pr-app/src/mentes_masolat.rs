//! A "Mentés másként..." és a "Másolat mentése" közös magja (#601): a szerkesztések
//! beégetése új fájlba, a forrás és a `.picasa.ini` érintetlenül. Mérce a PicasaPy
//! `edit/save_copy.py`, `app/save_as_copy.py`, `app/save_render.py` és
//! `metadata/copy_signature.py` modulja, futtatva mérve: a másolat neve
//! `<tő>-001.<kit>` (ütközésnél `-002`, legfeljebb `-4095`), a Mentés másként
//! fájlválasztója ugyanezt ajánlja fel a kép mappájában, a JPEG-minőség 95 és 4:2:0
//! a színmintavétel, az ini-be semmi nem kerül. A forrás adatai nem kerülnek át: a kimenetre saját
//! EXIF és XMP aláírás kerül ("PicaRust", módosítási idő, eredeti idő), EXIF
//! nélküli forrásnál is. A mentés és a fájlválasztó háttérszálon fut.

use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};

use crate::exportalas::{bekapcsolt_feliratok, felirat_raegetese, tukroz_es_forgat};
use image::{imageops, DynamicImage, ImageFormat, RgbImage};
use pr_ini::mezok::photo_fields;
use pr_ini::IniDocument;
use pr_render::lanc::szoveg::SzovegBlokk;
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
    let kep = renderelt(forras)?;
    if cel.exists() {
        return Err(MentesHiba::Utkozes);
    }
    let bajtok = alairas(forras, kodolt(&cel, &kep)?);
    atomikusan_ir(&cel, &bajtok)?;
    Ok(cel)
}

/// Igaz, ha a rács kijelölésében van legalább egy nem videó fájl.
pub(crate) fn van_foto_kijeloles(allapot: &Allapot) -> bool {
    allapot
        .kijelolt_utak()
        .iter()
        .any(|ut| pr_scan::fajltipusok::media_fajta(ut) != Some(pr_scan::fajltipusok::Fajta::Video))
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

/// A kép a szerkesztésekkel beégetve, a PicasaPy `save_render._render_for_save`
/// sorrendjében (#788 mérve: az export `render_photo_pixels`-ével szemben itt
/// előbb tükrözés és forgatás fut, majd a `filters=` lánc a `crop=` kulccsal).
/// A bekapcsolt feliratot a forgatás és tükrözés előtti keretben égeti be, hogy
/// egyezzen a szerkesztővel és az exporttal (#814). A dekódolás az EXIF-tájolást
/// alkalmazza.
fn renderelt(forras: &Path) -> Result<RgbImage, MentesHiba> {
    renderelt_szerkesztessel(forras, &szerkesztes(forras))
}

/// Ugyanaz a már beolvasott szerkesztéssel: a Mentés (#872) azt égeti be, amit az ini-ből kivesz.
fn renderelt_szerkesztessel(
    forras: &Path,
    sz: &MentendoSzerkesztes,
) -> Result<RgbImage, MentesHiba> {
    let kep = pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)
        .map_err(|_| MentesHiba::Formatum)?;
    let hosszabb_el = kep.width().max(kep.height());
    let kep = tukroz_es_forgat(kep, sz.tukrozes, sz.forgatas);
    let lepesek = tenyleges_lepesek(&sz.lanc, sz.crop.as_deref());
    let kep = alkalmaz_vagassal(&lepesek, &kep, 1.0);
    if sz.feliratok.is_empty() {
        return Ok(kep);
    }
    let kep = forgat_vissza_es_tukroz(kep, sz.tukrozes, sz.forgatas);
    let kep = felirat_raegetese(kep, &sz.feliratok, hosszabb_el);
    Ok(tukroz_es_forgat(kep, sz.tukrozes, sz.forgatas))
}

fn forgat_vissza_es_tukroz(kep: RgbImage, tukrozes: u8, forgatas: u32) -> RgbImage {
    let mut kep = match forgatas % 4 {
        1 => imageops::rotate270(&kep),
        2 => imageops::rotate180(&kep),
        3 => imageops::rotate90(&kep),
        _ => kep,
    };
    if tukrozes & 2 != 0 {
        imageops::flip_vertical_in_place(&mut kep);
    }
    if tukrozes & 1 != 0 {
        imageops::flip_horizontal_in_place(&mut kep);
    }
    kep
}

#[derive(Default)]
struct MentendoSzerkesztes {
    lanc: String,
    crop: Option<String>,
    forgatas: u32,
    tukrozes: u8,
    feliratok: Vec<SzovegBlokk>,
}

/// A kép ini-beli szerkesztése; hiányzó vagy olvashatatlan ini nem szerkeszt.
fn szerkesztes(forras: &Path) -> MentendoSzerkesztes {
    let (Some(mappa), Some(nev)) = (forras.parent(), forras.file_name().and_then(|n| n.to_str()))
    else {
        return MentendoSzerkesztes::default();
    };
    let ini = [".picasa.ini", "Picasa.ini"].iter().map(|n| mappa.join(n));
    let dokumentum = ini
        .filter(|ut| ut.is_file())
        .find_map(|ut| fs::read(ut).ok())
        .and_then(|bajtok| IniDocument::parse(&bajtok).ok());
    let Some(dokumentum) = dokumentum else {
        return MentendoSzerkesztes::default();
    };
    let mezok = photo_fields(&dokumentum, nev);
    let szakasz = dokumentum.section(nev);
    let crop = szakasz.and_then(|s| s.get("crop")).map(str::to_owned);
    let feliratok = szakasz
        .map(|s| bekapcsolt_feliratok(s.get("text"), s.get("textactive")))
        .unwrap_or_default();
    MentendoSzerkesztes {
        lanc: mezok.filters.unwrap_or_default().to_owned(),
        crop,
        forgatas: mezok.rotate_steps,
        tukrozes: mezok.flip_flags,
        feliratok,
    }
}

/// Kódolás a cél kiterjesztése szerint, JPEG-nél 95-ös minőséggel és 4:2:0
/// színmintavétellel; kiterjesztés nélkül JPEG készül, ahogy a PicasaPy `_encode_image` ága.
fn kodolt(cel: &Path, kep: &RgbImage) -> Result<Vec<u8>, MentesHiba> {
    let kit = cel.extension().map(|k| k.to_string_lossy().to_lowercase());
    let kit = kit.unwrap_or_default();
    let mut bajtok = Vec::new();
    let eredmeny = if matches!(kit.as_str(), "" | "jpg" | "jpeg") {
        crate::exportalas::jpeg_420(kep, 95).map(|jpeg| bajtok = jpeg)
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

/// A kész JPEG saját aláírása a PicasaPy `copy_signature.py` szerint: a forrásból
/// csak a felvételi idő marad meg, nem JPEG kimenetnél a bájtok változatlanok.
fn alairas(forras: &Path, bajtok: Vec<u8>) -> Vec<u8> {
    use crate::exportalas::metaadat::{datum_szoveg, helyi_eltolas};
    if !bajtok.starts_with(b"\xff\xd8") {
        return bajtok;
    }
    let most = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    let most_xmp = datum_szoveg(most, helyi_eltolas(most));
    let felvetel = felveteli_ido(forras);
    let exif = exif_blokk(&most_xmp, felvetel.as_deref());
    let eredeti = felvetel
        .as_deref()
        .map(|ido| format!("\n    exif:DateTimeOriginal=\"{}\"", xmp_ido(ido)))
        .unwrap_or_default();
    let csomag = format!(
        concat!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n",
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n",
            " <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n",
            "  <rdf:Description rdf:about=\"\"\n",
            "    xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"\n",
            "    xmlns:dc=\"http://purl.org/dc/elements/1.1/\"\n",
            "    xmlns:exif=\"http://ns.adobe.com/exif/1.0/\"\n",
            "    xmp:ModifyDate=\"{most_xmp}\"{eredeti}>\n",
            "   <dc:creator><rdf:Seq><rdf:li>PicaRust</rdf:li></rdf:Seq></dc:creator>\n",
            "  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n",
            "<?xpacket end=\"w\"?>"
        ),
        most_xmp = most_xmp,
        eredeti = eredeti
    );
    let mut ki = bajtok[..2].to_vec();
    for (azonosito, torzs) in [
        (b"Exif\0\0".as_slice(), exif.as_slice()),
        (
            b"http://ns.adobe.com/xap/1.0/\0".as_slice(),
            csomag.as_bytes(),
        ),
    ] {
        let hossz = 2 + azonosito.len() + torzs.len();
        ki.extend_from_slice(&[0xFF, 0xE1]);
        ki.extend_from_slice(&(hossz as u16).to_be_bytes());
        ki.extend_from_slice(azonosito);
        ki.extend_from_slice(torzs);
    }
    ki.extend_from_slice(&bajtok[2..]);
    ki
}

/// EXIF alakú idő (`ÉÉÉÉ:HH:NN ÓÓ:PP:MM`) XMP alakban, helyi eltéréssel.
fn xmp_ido(exif_ido: &str) -> String {
    use crate::exportalas::metaadat::{datum_szoveg, helyi_eltolas};
    let szam = |hely: usize| {
        exif_ido
            .get(hely..hely + 2)
            .and_then(|s| s.parse::<i64>().ok())
    };
    let (Some(ev), Some(ho), Some(nap)) = (
        exif_ido.get(..4).and_then(|s| s.parse::<i64>().ok()),
        szam(5),
        szam(8),
    ) else {
        return exif_ido.to_owned();
    };
    let (o, p, m) = (
        szam(11).unwrap_or(0),
        szam(14).unwrap_or(0),
        szam(17).unwrap_or(0),
    );
    // a napok száma 1970 óta, a polgári naptár képletével
    let (ev2, ho2) = if ho <= 2 { (ev - 1, ho + 12) } else { (ev, ho) };
    let napok =
        365 * ev2 + ev2 / 4 - ev2 / 100 + ev2 / 400 + (153 * (ho2 - 3) + 2) / 5 + nap - 719_469;
    let helyi = napok * 86_400 + o * 3600 + p * 60 + m;
    let eltolas = helyi_eltolas(helyi);
    datum_szoveg(helyi - eltolas, eltolas)
}

/// A forrás felvételi ideje EXIF alakban: a DateTimeOriginal, ha van, különben
/// a fájl módosítási ideje, ahogy a PicasaPy mért viselkedése.
fn felveteli_ido(forras: &Path) -> Option<String> {
    use crate::exportalas::metaadat::{datum_szoveg, helyi_eltolas};
    if let Some(ido) = fs::read(forras).ok().and_then(|b| exif_felvetel(&b)) {
        return Some(ido);
    }
    let mp = fs::metadata(forras)
        .and_then(|m| m.modified())
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let mp = i64::try_from(mp.as_secs()).ok()?;
    let iso = datum_szoveg(mp, helyi_eltolas(mp));
    Some(format!(
        "{}:{}:{} {}",
        &iso[..4],
        &iso[5..7],
        &iso[8..10],
        &iso[11..19]
    ))
}

/// A DateTimeOriginal értéke a forrás EXIF részéből, ha olvasható.
fn exif_felvetel(adat: &[u8]) -> Option<String> {
    if !adat.starts_with(b"\xff\xd8") {
        return None;
    }
    let szegmens = crate::exportalas::metaadat::szegmensek(adat)
        .into_iter()
        .find(|(m, s)| *m == 0xE1 && s[4..].starts_with(b"Exif\0\0"))?
        .1;
    let tiff = &szegmens[10..];
    let kicsi = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16le = |h: usize| -> Option<u16> {
        let b = tiff.get(h..h + 2)?;
        Some(if kicsi {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32le = |h: usize| -> Option<usize> {
        let b = tiff.get(h..h + 4)?;
        let ertek = if kicsi {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        };
        usize::try_from(ertek).ok()
    };
    // egy lista bejegyzései: (jel, típus, darab, érték helye)
    let bejegyzesek = |hely: usize| -> Option<Vec<(u16, u16, usize, usize)>> {
        let darab = usize::from(u16le(hely)?);
        (0..darab)
            .map(|i| {
                let e = hely + 2 + i * 12;
                Some((u16le(e)?, u16le(e + 2)?, u32le(e + 4)?, e + 8))
            })
            .collect()
    };
    let elso = bejegyzesek(u32le(4)?)?;
    let exif_hely = elso
        .iter()
        .find(|(jel, ..)| *jel == 0x8769)
        .and_then(|(_, _, _, hely)| u32le(*hely))?;
    let (_, tipus, darab, hely) = bejegyzesek(exif_hely)?
        .into_iter()
        .find(|(jel, ..)| *jel == 0x9003)?;
    if tipus != 2 || darab == 0 {
        return None;
    }
    let kezdet = if darab <= 4 { hely } else { u32le(hely)? };
    let nyers = tiff.get(kezdet..kezdet + darab)?;
    let szoveg = String::from_utf8_lossy(nyers)
        .trim_matches(['\0', ' '])
        .to_owned();
    (szoveg.len() == 19).then_some(szoveg)
}

/// A Software, Artist, DateTime és DateTimeOriginal mezők TIFF törzse.
fn exif_blokk(most_xmp: &str, felvetel: Option<&str>) -> Vec<u8> {
    let most = format!(
        "{}:{}:{} {}",
        &most_xmp[..4],
        &most_xmp[5..7],
        &most_xmp[8..10],
        &most_xmp[11..19]
    );
    // a szövegek helye a listák után: fejléc 8, első lista 54, második 18
    let szoveg_kezdet = 8 + 54 + 18;
    let mut szovegek: Vec<u8> = Vec::new();
    let mut szoveg_hely = |szoveg: &str| {
        let hely = szoveg_kezdet + szovegek.len();
        szovegek.extend_from_slice(szoveg.as_bytes());
        szovegek.push(0);
        (szoveg.len() + 1, hely)
    };
    let (nev_darab, nev_hely) = szoveg_hely("PicaRust");
    let (most_darab, most_hely) = szoveg_hely(&most);
    let felvetel_hely = felvetel.map(&mut szoveg_hely);
    let bejegyzes = |jel: u16, tipus: u16, darab: usize, ertek: usize| {
        let mut ki = Vec::new();
        ki.extend_from_slice(&jel.to_le_bytes());
        ki.extend_from_slice(&tipus.to_le_bytes());
        ki.extend_from_slice(&(darab as u32).to_le_bytes());
        ki.extend_from_slice(&(ertek as u32).to_le_bytes());
        ki
    };
    let mut ki = b"II*\0\x08\0\0\0".to_vec();
    ki.extend_from_slice(&4u16.to_le_bytes());
    ki.extend_from_slice(&bejegyzes(0x0131, 2, nev_darab, nev_hely));
    ki.extend_from_slice(&bejegyzes(0x0132, 2, most_darab, most_hely));
    ki.extend_from_slice(&bejegyzes(0x013B, 2, nev_darab, nev_hely));
    ki.extend_from_slice(&bejegyzes(0x8769, 4, 1, 8 + 54));
    ki.extend_from_slice(&0u32.to_le_bytes());
    ki.extend_from_slice(&u16::from(felvetel_hely.is_some()).to_le_bytes());
    if let Some((darab, hely)) = felvetel_hely {
        ki.extend_from_slice(&bejegyzes(0x9003, 2, darab, hely));
    } else {
        ki.extend_from_slice(&[0; 12]);
    }
    ki.extend_from_slice(&0u32.to_le_bytes());
    ki.extend_from_slice(&szovegek);
    ki
}

/// Kiírás ideiglenes fájlon át, a cél felülírása nélkül: a kemény link létrehozása
/// ütközésnél elbukik, így versenyhelyzetben sem vész el meglévő fájl.
fn atomikusan_ir(cel: &Path, bajtok: &[u8]) -> Result<(), MentesHiba> {
    atomikusan_ir_hard_linkkel(cel, bajtok, |forras, cel| fs::hard_link(forras, cel))
}

/// A cél létrehozása versenybiztos akkor is, ha a fájlrendszer nem tud hard linket.
fn atomikusan_ir_hard_linkkel(
    cel: &Path,
    bajtok: &[u8],
    hard_link: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> Result<(), MentesHiba> {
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
    // A hard link atomikusan foglalja a nevet. Ha ezt a fájlrendszer nem
    // támogatja, a create_new ugyanígy elutasítja a közben létrejött célt.
    let eredmeny = hard_link(&ideiglenes, cel).or_else(|hiba| {
        if hiba.kind() == io::ErrorKind::AlreadyExists {
            return Err(hiba);
        }
        let mut fajl = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(cel)?;
        let iras = fajl.write_all(bajtok).and_then(|()| fajl.sync_all());
        if iras.is_err() {
            drop(fajl);
            drop(fs::remove_file(cel));
        }
        iras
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

use crate::{racsmodell::Allapot, AppWindow, HibasavAllapot, MenuAllapot, TarsitasAllapot};
use slint::{ComponentHandle, Timer, TimerMode};
use std::time::Duration;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{mpsc, Arc},
};
pub(crate) type Valaszto = Arc<dyn Fn(&Path) -> Result<Option<PathBuf>, String> + Send + Sync>;
pub(crate) type MentesOrzo = Timer;
/// A mentés maga; a próbák lassabbat adnak a helyére.
pub(crate) type Mento =
    Arc<dyn Fn(&Path, Option<&Path>) -> Result<PathBuf, MentesHiba> + Send + Sync>;
type AllapotRc = Rc<RefCell<Allapot>>;
/// A mentés szálának jelzései a felületnek.
enum Uzenet {
    /// Megvan a cél, kezdődik az írás: látszik a haladásjelző.
    Irni,
    Kesz(Result<PathBuf, (String, String)>),
}
pub(crate) fn bekot(app: &AppWindow, allapot: &AllapotRc) -> MentesOrzo {
    bekot_valasztoval(app, allapot, Arc::new(rendszer_mentes_valaszto))
}
pub(crate) fn bekot_valasztoval(app: &AppWindow, allapot: &AllapotRc, v: Valaszto) -> MentesOrzo {
    bekot_mentovel(app, allapot, v, Arc::new(masolat_mentese))
}
pub(crate) fn bekot_mentovel(
    app: &AppWindow,
    allapot: &AllapotRc,
    v: Valaszto,
    mento: Mento,
) -> MentesOrzo {
    let (eredmeny_ki, eredmeny_be) = mpsc::channel::<Uzenet>();
    let fut = Rc::new(Cell::new(false));
    let (gyenge, allapot, fut_keres) = (app.as_weak(), Rc::clone(allapot), Rc::clone(&fut));
    app.global::<MenuAllapot>()
        .on_mentes_kerve(move |mas_kent| {
            if fut_keres.get() {
                return;
            }
            let Some(app) = gyenge.upgrade() else { return };
            let Some(forras) = celpont(&app, &allapot) else {
                return;
            };
            let (valaszto, eredmeny_ki) = (Arc::clone(&v), eredmeny_ki.clone());
            let mento = Arc::clone(&mento);
            let szal = std::thread::Builder::new()
                .name("mentes-masolat".into())
                .spawn(move || {
                    let lemez = || {
                        (
                            MentesHiba::Lemez.cim().into(),
                            MentesHiba::Lemez.uzenet().into(),
                        )
                    };
                    let irni = || drop(eredmeny_ki.send(Uzenet::Irni));
                    let eredmeny = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        ment(&forras, mas_kent, &valaszto, &mento, &irni)
                    }))
                    .unwrap_or_else(|_| Err(lemez()));
                    drop(eredmeny_ki.send(Uzenet::Kesz(eredmeny)));
                });
            match szal {
                Ok(_) => {
                    fut_keres.set(true);
                    // Másolat mentésénél a PicasaPy a kattintásra mutatja a jelzőt, Mentés
                    // másként esetén csak a választás után
                    if !mas_kent {
                        app.global::<HibasavAllapot>().set_mentes_haladas(true);
                    }
                }
                Err(hiba) => mutasd_a_hibat(&app, MentesHiba::Lemez.cim(), &hiba.to_string()),
            }
        });
    let gyenge = app.as_weak();
    let ertesito = crate::mentes_ertesito::Ertesito::bekot(app);
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        let ablak = app.global::<TarsitasAllapot>();
        let cim = crate::megnyitas_ezzel::HIBAABLAK_CIM.magyar;
        if ablak.get_hiba().is_empty() && ablak.get_hiba_cim().as_str() != cim {
            ablak.set_hiba_cim(cim.into());
        }
        while let Ok(uzenet) = eredmeny_be.try_recv() {
            let haladas = app.global::<HibasavAllapot>();
            let Uzenet::Kesz(eredmeny) = uzenet else {
                haladas.set_mentes_haladas(true);
                continue;
            };
            haladas.set_mentes_haladas(false);
            fut.set(false);
            match eredmeny {
                Ok(cel) => {
                    ertesito.masolat_mentve(&cel);
                    crate::naplo(&format!("a másolat mentve: {}", cel.display()));
                }
                Err((cim, uzenet)) => mutasd_a_hibat(&app, &cim, &uzenet),
            }
        }
    });
    idozito
}
fn ment(
    forras: &Path,
    mas_kent: bool,
    valaszto: &Valaszto,
    mento: &Mento,
    irni: &dyn Fn(),
) -> Result<PathBuf, (String, String)> {
    let hiba = |hiba: MentesHiba| (hiba.cim().to_string(), hiba.uzenet().to_string());
    if !mas_kent {
        return mento(forras, None).map_err(hiba);
    }
    let javaslat = kovetkezo_masolat_ut(forras).map_err(hiba)?;
    let Some(mut cel) =
        valaszto(&javaslat).map_err(|uzenet| (MentesHiba::Lemez.cim().to_string(), uzenet))?
    else {
        return Err((String::new(), String::new()));
    };
    if cel.extension().is_none() {
        cel.set_extension("jpg");
    } // PicasaPy `defaultSuffix`
    irni();
    mento(forras, Some(&cel)).map_err(hiba)
}
fn celpont(app: &AppWindow, allapot: &AllapotRc) -> Option<PathBuf> {
    let allapot = allapot.try_borrow().ok()?;
    // PicasaPy `photoActionIndex`: nézőben a látott tétel, a rácsban a fókuszban lévő kijelölt,
    // különben az első kijelölt. Videónál a mentés formátumhibát ad, nem marad néma.
    if app.get_nezo_nyitva() {
        return allapot.fotok.get(allapot.nezett?).map(|f| f.ut.clone());
    }
    let kijeloltek = allapot.kijelolt_utak();
    let fokusz = usize::try_from(app.get_fokuszalt_kep())
        .ok()
        .and_then(|id| allapot.fotok.get(id))
        .map(|foto| foto.ut.clone())
        .filter(|ut| kijeloltek.contains(ut));
    fokusz.or_else(|| kijeloltek.into_iter().next())
}
fn mutasd_a_hibat(app: &AppWindow, cim: &str, uzenet: &str) {
    // üres üzenetnél (Mégse) a cím sem látszik, az időzítő visszaállítja
    let ablak = app.global::<TarsitasAllapot>();
    ablak.set_hiba_cim(cim.into());
    ablak.set_hiba(uzenet.into());
}
fn rendszer_mentes_valaszto(javaslat: &Path) -> Result<Option<PathBuf>, String> {
    let kimenet = valaszto_futtat(javaslat)?;
    match kimenet.status.code() {
        Some(0) => Ok(Some(PathBuf::from(
            String::from_utf8_lossy(&kimenet.stdout).trim_matches(['\u{feff}', '\r', '\n']),
        ))
        .filter(|ut| !ut.as_os_str().is_empty())),
        Some(1) => Ok(None),
        kod => Err(String::from_utf8_lossy(&kimenet.stderr)
            .trim()
            .lines()
            .last()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("a választó kilépési kódja: {kod:?}"))),
    }
}
#[cfg(windows)]
fn valaszto_futtat(javaslat: &Path) -> Result<std::process::Output, String> {
    // a lemezről jövő név környezeti változóban megy át, aposztróf nem törheti ki
    let parancs = "$ErrorActionPreference='Stop'; try { [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; \
         Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; \
         $d.Title='Mentés másként…'; $d.Filter='JPEG-fájlok (*.jpg)|*.jpg|WebP-fájlok (*.webp)|*.webp'; \
         $d.DefaultExt='jpg'; $d.AddExtension=$true; $d.InitialDirectory=$env:PICARUST_MENTES_MAPPA; \
         $d.FileName=$env:PICARUST_MENTES_NEV; if($d.ShowDialog() -eq 'OK'){ [Console]::Out.Write($d.FileName) } \
         } catch { [Console]::Error.WriteLine($_); exit 2 }";
    let mut folyamat = std::process::Command::new("powershell.exe");
    folyamat
        .args(["-NoProfile", "-STA", "-Command", parancs])
        .envs([
            (
                "PICARUST_MENTES_MAPPA",
                javaslat
                    .parent()
                    .map_or(std::ffi::OsStr::new(""), Path::as_os_str),
            ),
            (
                "PICARUST_MENTES_NEV",
                javaslat.file_name().unwrap_or_default(),
            ),
        ]);
    std::os::windows::process::CommandExt::creation_flags(&mut folyamat, 0x0800_0000);
    folyamat.output().map_err(|hiba| hiba.to_string())
}
#[cfg(unix)]
fn valaszto_futtat(javaslat: &Path) -> Result<std::process::Output, String> {
    let mut argok: Vec<std::ffi::OsString> = [
        "--file-selection",
        "--save",
        "--confirm-overwrite",
        "--title=Mentés másként…",
        "--file-filter=JPEG-fájlok (*.jpg) | *.jpg",
        "--file-filter=WebP-fájlok (*.webp) | *.webp",
    ]
    .iter()
    .map(Into::into)
    .collect();
    argok.push(format!("--filename={}", javaslat.display()).into());
    let zenity = std::process::Command::new("zenity").args(&argok).output();
    match zenity {
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => {
            std::process::Command::new("kdialog")
                .args([
                    std::ffi::OsStr::new("--getsavefilename"),
                    javaslat.as_os_str(),
                    std::ffi::OsStr::new("*.jpg *.webp|JPEG-fájlok (*.jpg) WebP-fájlok (*.webp)"),
                    std::ffi::OsStr::new("--title"),
                    std::ffi::OsStr::new("Mentés másként…"),
                ])
                .output()
                .map_err(|hiba| format!("a zenity és a kdialog sem érhető el: {hiba}"))
        }
        eredmeny => eredmeny.map_err(|hiba| hiba.to_string()),
    }
}
/// A Mentés (az eredeti felülírása, #872) magja; a kódolást és a sorrendet innen hívja.
#[path = "mentes_eredeti.rs"]
pub(crate) mod eredeti;

#[cfg(test)]
#[path = "mentes_masolat_felulet_tesztek.rs"]
mod felulet_tesztek;
#[cfg(test)]
#[path = "mentes_masolat_tesztek.rs"]
mod tesztek;
