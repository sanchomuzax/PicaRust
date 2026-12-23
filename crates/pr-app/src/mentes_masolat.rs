//! A "Mentés másként..." és a "Másolat mentése" közös magja (#601): a szerkesztések
//! beégetése új fájlba, a forrás és a `.picasa.ini` érintetlenül. Mérce a PicasaPy
//! `edit/save_copy.py`, `app/save_as_copy.py`, `app/save_render.py` és
//! `metadata/copy_signature.py` modulja, futtatva mérve: a másolat neve
//! `<tő>-001.<kit>` (ütközésnél `-002`, legfeljebb `-4095`), a Mentés másként
//! fájlválasztója ugyanezt ajánlja fel a kép mappájában, a JPEG-minőség 95, az
//! ini-be semmi nem kerül. A forrás adatai nem kerülnek át: a kimenetre saját
//! EXIF és XMP aláírás kerül ("PicasaPy", módosítási idő, eredeti idő), EXIF
//! nélküli forrásnál is. A mentés és a fájlválasztó háttérszálon fut.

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
    let bajtok = alairas(forras, kodolt(&cel, &renderelt(forras)?)?);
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
/// majd a `filters=` lánc a `crop=` kulccsal. A dekódolás az EXIF-tájolást alkalmazza.
fn renderelt(forras: &Path) -> Result<RgbImage, MentesHiba> {
    let (lanc, crop, forgatas, tukrozes) = szerkesztes(forras);
    let mut kep = pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)
        .map_err(|_| MentesHiba::Formatum)?;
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
            "   <dc:creator><rdf:Seq><rdf:li>PicasaPy</rdf:li></rdf:Seq></dc:creator>\n",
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
    let (nev_darab, nev_hely) = szoveg_hely("PicasaPy");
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

use crate::{racsmodell::Allapot, AppWindow, MenuAllapot, TarsitasAllapot};
use slint::{ComponentHandle, Timer, TimerMode};
use std::time::Duration;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{mpsc, Arc},
};
pub(crate) type Valaszto = Arc<dyn Fn(&Path) -> Result<Option<PathBuf>, String> + Send + Sync>;
pub(crate) type MentesOrzo = Timer;
type AllapotRc = Rc<RefCell<Allapot>>;
pub(crate) fn bekot(app: &AppWindow, allapot: &AllapotRc) -> MentesOrzo {
    bekot_valasztoval(app, allapot, Arc::new(rendszer_mentes_valaszto))
}
fn bekot_valasztoval(app: &AppWindow, allapot: &AllapotRc, v: Valaszto) -> MentesOrzo {
    let (eredmeny_ki, eredmeny_be) = mpsc::channel::<Result<PathBuf, (String, String)>>();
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
            let szal = std::thread::Builder::new()
                .name("mentes-masolat".into())
                .spawn(move || {
                    let lemez = || {
                        (
                            MentesHiba::Lemez.cim().into(),
                            MentesHiba::Lemez.uzenet().into(),
                        )
                    };
                    let eredmeny = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        ment(&forras, mas_kent, &valaszto)
                    }))
                    .unwrap_or_else(|_| Err(lemez()));
                    drop(eredmeny_ki.send(eredmeny));
                });
            match szal {
                Ok(_) => fut_keres.set(true),
                Err(hiba) => mutasd_a_hibat(&app, MentesHiba::Lemez.cim(), &hiba.to_string()),
            }
        });
    let gyenge = app.as_weak();
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(30), move || {
        let Some(app) = gyenge.upgrade() else { return };
        let ablak = app.global::<TarsitasAllapot>();
        let cim = crate::megnyitas_ezzel::HIBAABLAK_CIM.magyar;
        if ablak.get_hiba().is_empty() && ablak.get_hiba_cim().as_str() != cim {
            ablak.set_hiba_cim(cim.into());
        }
        while let Ok(eredmeny) = eredmeny_be.try_recv() {
            fut.set(false);
            match eredmeny {
                Ok(cel) => crate::naplo(&format!("a másolat mentve: {}", cel.display())),
                Err((cim, uzenet)) => mutasd_a_hibat(&app, &cim, &uzenet),
            }
        }
    });
    idozito
}
fn ment(forras: &Path, mas_kent: bool, valaszto: &Valaszto) -> Result<PathBuf, (String, String)> {
    let hiba = |hiba: MentesHiba| (hiba.cim().to_string(), hiba.uzenet().to_string());
    if !mas_kent {
        return masolat_mentese(forras, None).map_err(hiba);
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
    masolat_mentese(forras, Some(&cel)).map_err(hiba)
}
fn celpont(app: &AppWindow, allapot: &AllapotRc) -> Option<PathBuf> {
    let allapot = allapot.try_borrow().ok()?;
    let video = |ut: &Path| {
        pr_scan::fajltipusok::media_fajta(ut) == Some(pr_scan::fajltipusok::Fajta::Video)
    };
    if app.get_nezo_nyitva() {
        return allapot
            .fotok
            .get(allapot.nezett?)
            .map(|f| f.ut.clone())
            .filter(|ut| !video(ut));
    }
    allapot.kijelolt_utak().into_iter().find(|ut| !video(ut))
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
#[cfg(test)]
#[path = "mentes_masolat_tesztek.rs"]
mod tesztek;
#[cfg(test)]
mod felulet_tesztek {
    use super::*;
    use crate::feladat::Sorban;
    use crate::munkasok::{Foto, Mappa};
    use crate::ures_allapot::tesztek::probaablak;
    use slint::platform::software_renderer::MinimalSoftwareWindow;
    use slint::platform::{PointerEventButton::Left, WindowEvent::*};
    use slint::{LogicalPosition, Model, PhysicalSize, Rgb8Pixel};
    use std::{sync::Mutex, thread::ThreadId};
    type Pont = (i32, i32, f32, f32, f32, f32);
    type Proba = (
        Rc<MinimalSoftwareWindow>,
        AppWindow,
        Rc<RefCell<Vec<Pont>>>,
        MentesOrzo,
    );
    fn jo<T>(e: Result<T, impl std::fmt::Display>) -> Result<T, String> {
        e.map_err(|h| h.to_string())
    }
    fn rajzol(proba: &Proba) {
        slint::platform::update_timers_and_animations();
        proba.0.request_redraw();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * 680];
        proba.0.draw_if_needed(|r| {
            let _ = r.render(&mut puffer, 1000);
        });
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }
    fn kattint(proba: &Proba, pont: Pont) {
        let hely = LogicalPosition::new(pont.2 + pont.4 / 2.0, pont.3 + pont.5 / 2.0);
        proba.0.dispatch_event(PointerMoved { position: hely });
        proba.0.dispatch_event(PointerPressed {
            position: hely,
            button: Left,
        });
        proba.0.dispatch_event(PointerReleased {
            position: hely,
            button: Left,
        });
    }
    fn menupont(proba: &Proba, azonosito: &str) -> Result<(), String> {
        rajzol(proba);
        kattint(proba, (-1, 0, 0.0, 0.0, 28.0, 28.0));
        proba.2.borrow_mut().clear();
        rajzol(proba);
        let panelek = proba.1.global::<MenuAllapot>().get_panelek();
        let (panel, sor, tiltott) = panelek
            .iter()
            .enumerate()
            .find_map(|(panel, adat)| {
                adat.tetelek
                    .iter()
                    .enumerate()
                    .find(|(_, tetel)| tetel.azonosito == azonosito)
                    .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
            })
            .ok_or_else(|| format!("nincs {azonosito} a Fájl menüben"))?;
        if tiltott {
            return Err(format!("a(z) {azonosito} sor szürke kijelölt képnél"));
        }
        let pont = *proba
            .2
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))?;
        kattint(proba, pont);
        Ok(())
    }
    fn var_amig(mut feltetel: impl FnMut() -> bool) -> bool {
        let mut i = 0;
        while !feltetel() && i < 150 {
            i += 1;
            std::thread::sleep(Duration::from_millis(20));
            slint::platform::update_timers_and_animations();
        }
        feltetel()
    }
    fn proba(nev: &str, valaszto: Valaszto) -> Result<(Proba, PathBuf), String> {
        let mappa =
            std::env::temp_dir().join(format!("picarust-601-felulet-{nev}-{}", std::process::id()));
        drop(fs::remove_dir_all(&mappa));
        jo(fs::create_dir_all(&mappa))?;
        let kep = RgbImage::from_fn(32, 16, |x, y| {
            image::Rgb([(x * 8) as u8, (y * 16) as u8, 128])
        });
        jo(kep.save(mappa.join("kep.jpg")))?;
        jo(fs::write(
            mappa.join(".picasa.ini"),
            "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\n",
        ))?;
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
        let foto = Foto {
            ut: mappa.join("kep.jpg"),
            meret: 1,
            mtime_ns: 0,
        };
        let adat = Mappa {
            ut: mappa.clone(),
            nev: "proba".into(),
            fotok: vec![foto],
        };
        allapot.borrow_mut().hozzaad(adat, 1);
        allapot.borrow_mut().kijeloles_frissit(&[0]);
        app.set_van_kijeloles(true);
        let pontok = Rc::new(RefCell::new(Vec::new()));
        let jelentesek = Rc::clone(&pontok);
        let menu = app.global::<MenuAllapot>();
        menu.on_megjelent(move |panel, sor, _f, _b, x, y, szel, mag| {
            jelentesek.borrow_mut().push((panel, sor, x, y, szel, mag));
        });
        menu.set_jelentsen(true);
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let orzo = bekot_valasztoval(&app, &allapot, valaszto);
        Ok(((ablak, app, pontok, orzo), mappa))
    }
    #[test]
    fn a_masolat_mentese_menubol_001_neven_beeget() -> Result<(), String> {
        let valaszto: Valaszto = Arc::new(|_| Err("választó nyílt".into()));
        let (proba, mappa) = proba("masolat", valaszto)?;
        let forras = jo(fs::read(mappa.join("kep.jpg")))?;
        let ini = jo(fs::read(mappa.join(".picasa.ini")))?;
        menupont(&proba, "menuFileSaveCopy")?;
        let cel = mappa.join("kep-001.jpg");
        assert!(var_amig(|| cel.is_file()), "nem készült el a kep-001.jpg");
        let kep = jo(image::open(&cel))?.to_rgb8();
        assert_eq!(kep.dimensions(), (16, 32));
        let pixel = kep.get_pixel(8, 16).0;
        assert!(pixel[0] > pixel[2], "a szépia nem égett be: {pixel:?}");
        assert_eq!(jo(fs::read(mappa.join("kep.jpg")))?, forras);
        assert_eq!(jo(fs::read(mappa.join(".picasa.ini")))?, ini);
        Ok(())
    }
    #[test]
    fn a_mentes_maskent_a_felkinallt_nevet_adja_es_a_valasztott_celba_ment() -> Result<(), String> {
        let latott: Arc<Mutex<Vec<(PathBuf, ThreadId)>>> = Arc::default();
        let rogzito = Arc::clone(&latott);
        let valaszto: Valaszto = Arc::new(move |javaslat| {
            rogzito
                .lock()
                .map_err(|_| "mérgezett zár".to_string())?
                .push((javaslat.to_path_buf(), std::thread::current().id()));
            // előbb kiterjesztés nélküli cél, aztán a forrás maga (azonos cél)
            let nev = if javaslat.with_file_name("cel.jpg").exists() {
                "kep.jpg"
            } else {
                "cel"
            };
            Ok(Some(javaslat.with_file_name(nev)))
        });
        let (proba, mappa) = proba("maskent", valaszto)?;
        menupont(&proba, "menuFileSaveAs")?;
        assert!(
            var_amig(|| mappa.join("cel.jpg").is_file()),
            "nem készült el"
        );
        let latott = jo(latott.lock())?.clone();
        assert_eq!(latott.len(), 1);
        let forras = jo(fs::read(mappa.join("kep.jpg")))?;
        menupont(&proba, "menuFileSaveAs")?;
        let ablak = proba.1.global::<TarsitasAllapot>();
        assert!(var_amig(|| !ablak.get_hiba().is_empty()), "nincs hibaablak");
        assert_eq!(ablak.get_hiba_cim().as_str(), "Mentés");
        assert_eq!(
            ablak.get_hiba().as_str(),
            "A képet nem lehet kicserélni. Próbálja újra másik fájlnévvel."
        );
        assert_eq!(jo(fs::read(mappa.join("kep.jpg")))?, forras);
        assert_eq!(latott[0].0, mappa.join("kep-001.jpg"), "a felkínált név");
        assert_ne!(latott[0].1, std::thread::current().id(), "felületi szál");
        Ok(())
    }
    #[test]
    fn a_megse_nem_ment_es_nem_mutat_hibat() -> Result<(), String> {
        use std::sync::atomic::{AtomicBool, Ordering};
        let hivva = Arc::new(AtomicBool::new(false));
        let jelzo = Arc::clone(&hivva);
        let valaszto: Valaszto = Arc::new(move |_| {
            jelzo.store(true, Ordering::SeqCst);
            Ok(None)
        });
        let (proba, mappa) = proba("megse", valaszto)?;
        menupont(&proba, "menuFileSaveAs")?;
        assert!(var_amig(|| hivva.load(Ordering::SeqCst)), "nem nyílt meg");
        for _ in 0..10 {
            rajzol(&proba);
        }
        assert!(!mappa.join("kep-001.jpg").exists(), "Mégse után is mentett");
        assert!(
            proba.1.global::<TarsitasAllapot>().get_hiba().is_empty(),
            "hibaablak"
        );
        Ok(())
    }
}
