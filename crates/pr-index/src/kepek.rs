use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use pr_ini::{mezok::photo_fields, IniDocument};
use pr_meta::{gps::gps_from_exif, olvas as metaadat_olvas};
use pr_scan::{fajltipusok::Fajta, Mappa};
use rusqlite::{params, Connection, Transaction};

use crate::{lekerdezesi_hiba, ut_bajtok, ut_betoltes, Hiba, KepBongeszesiSor};

const MAX_METAADAT_BAJT: u64 = 16 * 1024 * 1024;
pub(crate) const FIGYELMEZTETES_ELOTAG: &str = "A fájl kimaradt az indexből";

#[derive(Clone, PartialEq)]
struct FajlMetaadat {
    kind: String,
    taken_at: Option<String>,
    orientation: i64,
    width: Option<i64>,
    height: Option<i64>,
    exif_lat: Option<f64>,
    exif_lon: Option<f64>,
}

#[derive(Clone, Default)]
struct IniMezok {
    star: bool,
    hidden: bool,
    caption_ini: Option<String>,
    keywords_ini: Option<String>,
    rotate_steps: u32,
    flip_flags: u8,
    filters: Option<String>,
    geotag_ini: Option<String>,
}

pub(crate) struct KepAdat {
    pub(crate) ut: PathBuf,
    pub(crate) mappa: PathBuf,
    nev_keres: String,
    pub(crate) meret: i64,
    pub(crate) mtime_ns: i64,
    ellenorizendo: bool,
    fajl: FajlMetaadat,
    ini: IniMezok,
}

#[derive(PartialEq)]
pub(crate) struct RegiKep {
    pub(crate) mappa: Vec<u8>,
    pub(crate) meret: i64,
    pub(crate) mtime_ns: i64,
    fajl: FajlMetaadat,
}

pub(crate) struct CelAdatok {
    pub(crate) cel_mappak: BTreeMap<Vec<u8>, String>,
    pub(crate) cel_kepek: BTreeMap<Vec<u8>, KepAdat>,
    pub(crate) figyelmeztetesek: Vec<String>,
}

struct NyersKepSor {
    ut: Vec<u8>,
    mappa: Vec<u8>,
    kind: String,
    meret: i64,
    mtime_ns: i64,
    star: i64,
    hidden: i64,
    caption_ini: Option<String>,
    keywords_ini: Option<String>,
    rotate_steps: i64,
    flip_flags: i64,
    filters: Option<String>,
    taken_at: Option<String>,
    orientation: i64,
    width: Option<i64>,
    height: Option<i64>,
    geotag_ini: Option<String>,
    exif_lat: Option<f64>,
    exif_lon: Option<f64>,
}

pub(crate) fn cel_adatok(
    mappak: &[Mappa],
    regi: &HashMap<Vec<u8>, RegiKep>,
) -> Result<CelAdatok, Hiba> {
    let mut cel_mappak = BTreeMap::<Vec<u8>, String>::new();
    let mut cel_kepek = BTreeMap::<Vec<u8>, KepAdat>::new();
    let mut figyelmeztetesek = Vec::new();

    for mappa in mappak {
        cel_mappak.insert(ut_bajtok(&mappa.ut), mappa.nev.clone());
        let uj_ini_ut = mappa.ut.join(".picasa.ini");
        let ini_ut = if uj_ini_ut.is_file() {
            uj_ini_ut
        } else {
            mappa.ut.join("Picasa.ini")
        };
        let dokumentum = fs::read(ini_ut)
            .ok()
            .and_then(|bajtok| IniDocument::parse(&bajtok).ok());

        for foto in &mappa.fotok {
            let Some(fajta) = foto.fajta() else {
                continue;
            };
            let kind = match fajta {
                Fajta::Foto => "photo",
                Fajta::Nyers => "raw",
                Fajta::Video => "video",
            };
            let kulcs = ut_bajtok(&foto.ut);
            let (Ok(meret), Ok(mtime_ns)) =
                (i64::try_from(foto.meret), i64::try_from(foto.mtime_ns))
            else {
                figyelmeztetesek.push(format!(
                    "{FIGYELMEZTETES_ELOTAG}, mert a mérete vagy módosítási ideje meghaladja az SQLite i64 tartományát: {}",
                    foto.ut.display()
                ));
                continue;
            };
            let ellenorizendo =
                fs::metadata(&foto.ut).is_ok_and(|metadata| metadata.file_type().is_file());
            let fajl = match regi.get(&kulcs) {
                Some(regi) if regi.meret == meret && regi.mtime_ns == mtime_ns => regi.fajl.clone(),
                _ => fajl_metaadat(&foto.ut, kind),
            };
            let nev_keres = foto
                .ut
                .file_name()
                .unwrap_or(foto.ut.as_os_str())
                .to_string_lossy()
                .into_owned();
            let ini = ini_mezok(dokumentum.as_ref(), &nev_keres);
            cel_kepek.insert(
                kulcs,
                KepAdat {
                    ut: foto.ut.clone(),
                    mappa: mappa.ut.clone(),
                    nev_keres,
                    meret,
                    mtime_ns,
                    ellenorizendo,
                    fajl,
                    ini,
                },
            );
        }
    }

    Ok(CelAdatok {
        cel_mappak,
        cel_kepek,
        figyelmeztetesek,
    })
}

pub(crate) fn regi_kepek(kapcsolat: &Connection) -> Result<HashMap<Vec<u8>, RegiKep>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT ut, mappa, meret, mtime_ns, kind, taken_at, orientation,
                    width, height, exif_lat, exif_lon FROM kepek",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, i64>(3)?,
                FajlMetaadat {
                    kind: sor.get(4)?,
                    taken_at: sor.get(5)?,
                    orientation: sor.get(6)?,
                    width: sor.get(7)?,
                    height: sor.get(8)?,
                    exif_lat: sor.get(9)?,
                    exif_lon: sor.get(10)?,
                },
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut kepek = HashMap::new();
    for sor in sorok {
        let (ut, mappa, meret, mtime_ns, fajl) = sor.map_err(lekerdezesi_hiba)?;
        kepek.insert(
            ut,
            RegiKep {
                mappa,
                meret,
                mtime_ns,
                fajl,
            },
        );
    }
    Ok(kepek)
}

pub(crate) fn fajlok_valtozatlanok(kepek: &BTreeMap<Vec<u8>, KepAdat>) -> bool {
    kepek.values().all(|adat| {
        if !adat.ellenorizendo {
            return true;
        }
        let Ok(metadata) = fs::metadata(&adat.ut) else {
            return false;
        };
        if !metadata.file_type().is_file() {
            return false;
        }
        let mtime_ns = metadata
            .modified()
            .ok()
            .and_then(|ido| ido.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|ido| ido.as_nanos())
            .unwrap_or_default();
        i64::try_from(metadata.len()).ok() == Some(adat.meret)
            && i64::try_from(mtime_ns).ok() == Some(adat.mtime_ns)
    })
}

fn fajl_metaadat(fajl: &Path, kind: &str) -> FajlMetaadat {
    let ures = FajlMetaadat {
        kind: kind.to_string(),
        taken_at: None,
        orientation: 1,
        width: None,
        height: None,
        exif_lat: None,
        exif_lon: None,
    };
    if kind != "photo" {
        return ures;
    }
    let bajtok = File::open(fajl)
        .and_then(olvas_metaadat_elotagot)
        .unwrap_or_default();
    let metaadat = metaadat_olvas(&bajtok);
    let gps = if metaadat.szelesseg.is_some() && metaadat.magassag.is_some() {
        gps_from_exif(&bajtok)
    } else {
        None
    };
    FajlMetaadat {
        kind: kind.to_string(),
        taken_at: metaadat.keszitve,
        orientation: i64::from(metaadat.tajolas),
        width: metaadat.szelesseg.map(i64::from),
        height: metaadat.magassag.map(i64::from),
        exif_lat: gps.map(|pont| pont.latitude),
        exif_lon: gps.map(|pont| pont.longitude),
    }
}

/// A megtartott metaadat legfeljebb 16 MiB. Ha egy JPEG SOS előtti szegmensei átlépik a határt,
/// az üres előtag üres képmetaadatot eredményez. PNG-nél az IDAT-adatokat keresés közben átugorja,
/// így azok bájtjai nem csökkentik a megtartható metaadatkeretet.
fn olvas_metaadat_elotagot<R: Read + Seek>(mut olvaso: R) -> io::Result<Vec<u8>> {
    let mut elotag = Vec::new();
    if !append_read(&mut olvaso, &mut elotag, 2)? {
        return Ok(elotag);
    }
    if elotag.starts_with(b"\xff\xd8") {
        jpeg_elotag(&mut olvaso, &mut elotag)?;
        return Ok(elotag);
    }
    if !append_read(&mut olvaso, &mut elotag, 6)? {
        return Ok(Vec::new());
    }
    if elotag.as_slice() != b"\x89PNG\r\n\x1a\n" {
        return Ok(Vec::new());
    }
    png_elotag(&mut olvaso, &mut elotag)?;
    Ok(elotag)
}

fn jpeg_elotag<R: Read + Seek>(olvaso: &mut R, elotag: &mut Vec<u8>) -> io::Result<()> {
    loop {
        loop {
            let jelolo_kezdet = elotag.len();
            if !append_read(olvaso, elotag, 1)? {
                return Ok(());
            }
            if elotag[jelolo_kezdet] == 0xff {
                break;
            }
        }
        let mut jelolo = 0xff;
        while jelolo == 0xff {
            let jelolo_helye = elotag.len();
            if !append_read(olvaso, elotag, 1)? {
                return Ok(());
            }
            jelolo = elotag[jelolo_helye];
        }
        if jelolo == 0 {
            continue;
        }
        if jelolo == 0xd8 || jelolo == 0xd9 || jelolo == 0x01 || (0xd0..=0xd7).contains(&jelolo) {
            if jelolo == 0xd9 {
                return Ok(());
            }
            continue;
        }
        let hossz_helye = elotag.len();
        if !append_read(olvaso, elotag, 2)? {
            return Ok(());
        }
        let hossz = usize::from(u16::from_be_bytes([
            elotag[hossz_helye],
            elotag[hossz_helye + 1],
        ]));
        if hossz < 2 || !append_read(olvaso, elotag, hossz - 2)? {
            return Ok(());
        }
        if jelolo == 0xda {
            return Ok(());
        }
    }
}

fn png_elotag<R: Read + Seek>(olvaso: &mut R, elotag: &mut Vec<u8>) -> io::Result<()> {
    let mut idat_utani = false;
    let mut idat_hossz = 0_u64;
    let mut idat_kezdet = [0_u8; 3];
    let mut idat_kezdet_hossz = 0_usize;
    let mut idat_mintazott = false;
    loop {
        let mut fejlec = [0_u8; 8];
        if !read_exact_or_end(olvaso, &mut fejlec)? {
            return Ok(());
        }
        let hossz = usize::try_from(u32::from_be_bytes([
            fejlec[0], fejlec[1], fejlec[2], fejlec[3],
        ]))
        .unwrap_or(usize::MAX);
        let tipus = &fejlec[4..8];
        if !idat_utani && tipus != b"IDAT" {
            if !append_slice(elotag, &fejlec)
                || !append_read(olvaso, elotag, hossz.saturating_add(4))?
            {
                return Ok(());
            }
            if tipus == b"IEND" {
                return Ok(());
            }
            continue;
        }
        if tipus == b"IDAT" {
            idat_utani = true;
            idat_hossz = idat_hossz.saturating_add(hossz as u64).min(8);
            if !idat_skip_es_mintaz(olvaso, hossz, &mut idat_kezdet, &mut idat_kezdet_hossz)?
                || !skip_bytes(olvaso, 4)?
            {
                return Ok(());
            }
            continue;
        }
        if idat_utani && !idat_mintazott {
            let mut idat_adat = [0_u8; 8];
            idat_adat[..idat_kezdet_hossz].copy_from_slice(&idat_kezdet[..idat_kezdet_hossz]);
            let idat_adat_hossz = usize::try_from(idat_hossz).unwrap_or(8);
            if !append_png_chunk(elotag, b"IDAT", &idat_adat[..idat_adat_hossz]) {
                return Ok(());
            }
            idat_mintazott = true;
        }
        if idat_utani && tipus == b"eXIf" {
            if !append_slice(elotag, &fejlec)
                || !append_read(olvaso, elotag, hossz.saturating_add(4))?
            {
                return Ok(());
            }
            continue;
        }
        if idat_utani && tipus == b"IEND" {
            if !append_slice(elotag, &fejlec)
                || !append_read(olvaso, elotag, hossz.saturating_add(4))?
            {
                return Ok(());
            }
            return Ok(());
        }
        if !skip_bytes(olvaso, (hossz as u64).saturating_add(4))? {
            return Ok(());
        }
    }
}

fn idat_skip_es_mintaz<R: Read + Seek>(
    olvaso: &mut R,
    mut hossz: usize,
    kezdet: &mut [u8; 3],
    kezdet_hossz: &mut usize,
) -> io::Result<bool> {
    while hossz > 0 && *kezdet_hossz < kezdet.len() {
        let olvasando = (kezdet.len() - *kezdet_hossz).min(hossz);
        if !read_exact_or_end(
            olvaso,
            &mut kezdet[*kezdet_hossz..*kezdet_hossz + olvasando],
        )? {
            return Ok(false);
        }
        *kezdet_hossz += olvasando;
        hossz -= olvasando;
    }
    skip_bytes(olvaso, hossz as u64)
}

fn append_png_chunk(elotag: &mut Vec<u8>, tipus: &[u8; 4], adat: &[u8]) -> bool {
    let Ok(hossz) = u32::try_from(adat.len()) else {
        return false;
    };
    append_slice(elotag, &hossz.to_be_bytes())
        && append_slice(elotag, tipus)
        && append_slice(elotag, adat)
        && append_slice(elotag, &[0; 4])
}

fn append_slice(elotag: &mut Vec<u8>, adat: &[u8]) -> bool {
    let Some(uj_hossz) = elotag.len().checked_add(adat.len()) else {
        elotag.clear();
        return false;
    };
    if uj_hossz as u64 > MAX_METAADAT_BAJT {
        elotag.clear();
        return false;
    }
    elotag.extend_from_slice(adat);
    true
}

fn append_read<R: Read>(olvaso: &mut R, elotag: &mut Vec<u8>, hossz: usize) -> io::Result<bool> {
    let Some(uj_hossz) = elotag.len().checked_add(hossz) else {
        elotag.clear();
        return Ok(false);
    };
    if uj_hossz as u64 > MAX_METAADAT_BAJT {
        elotag.clear();
        return Ok(false);
    }
    let regi_hossz = elotag.len();
    elotag.resize(uj_hossz, 0);
    if !read_exact_or_end(olvaso, &mut elotag[regi_hossz..])? {
        elotag.truncate(regi_hossz);
        return Ok(false);
    }
    Ok(true)
}

fn read_exact_or_end<R: Read>(olvaso: &mut R, cel: &mut [u8]) -> io::Result<bool> {
    match olvaso.read_exact(cel) {
        Ok(()) => Ok(true),
        Err(hiba) if hiba.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(hiba) => Err(hiba),
    }
}

fn skip_bytes<R: Seek>(olvaso: &mut R, hossz: u64) -> io::Result<bool> {
    let hely = i64::try_from(hossz).map_err(io::Error::other)?;
    olvaso.seek(SeekFrom::Current(hely))?;
    Ok(true)
}

fn ini_mezok(dokumentum: Option<&IniDocument>, nev: &str) -> IniMezok {
    let Some(dokumentum) = dokumentum else {
        return IniMezok::default();
    };
    let mezok = photo_fields(dokumentum, nev);
    let szakasz = dokumentum.section(nev);
    IniMezok {
        star: mezok.star,
        hidden: mezok.hidden,
        caption_ini: mezok.caption.map(str::to_owned),
        keywords_ini: szakasz
            .and_then(|szakasz| szakasz.get("keywords"))
            .map(str::to_owned),
        rotate_steps: mezok.rotate_steps,
        flip_flags: mezok.flip_flags,
        filters: mezok.filters.map(str::to_owned),
        geotag_ini: szakasz
            .and_then(|szakasz| szakasz.get("geotag"))
            .map(str::to_owned),
    }
}

pub(crate) fn mappak_beszur(
    tx: &Transaction<'_>,
    mappak: &BTreeMap<Vec<u8>, String>,
) -> Result<(), Hiba> {
    let mut statement = tx
        .prepare("INSERT INTO mappak (ut, nev) VALUES (?1, ?2)")
        .map_err(lekerdezesi_hiba)?;
    for (ut, nev) in mappak {
        statement
            .execute(params![ut, nev])
            .map_err(lekerdezesi_hiba)?;
    }
    Ok(())
}

pub(crate) fn kepek_beszur(
    tx: &Transaction<'_>,
    kepek: &BTreeMap<Vec<u8>, KepAdat>,
) -> Result<(), Hiba> {
    let mut statement = tx
        .prepare(
            "INSERT INTO kepek (
                ut, mappa, nev_keres, kind, meret, mtime_ns, star, hidden,
                caption_ini, keywords_ini, rotate_steps, flip_flags, filters,
                taken_at, orientation, width, height, geotag_ini, exif_lat, exif_lon
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                ?14, ?15, ?16, ?17, ?18, ?19, ?20
             )",
        )
        .map_err(lekerdezesi_hiba)?;
    for (ut, adat) in kepek {
        statement
            .execute(params![
                ut,
                ut_bajtok(&adat.mappa),
                adat.nev_keres,
                adat.fajl.kind,
                adat.meret,
                adat.mtime_ns,
                bool_i64(adat.ini.star),
                bool_i64(adat.ini.hidden),
                adat.ini.caption_ini,
                adat.ini.keywords_ini,
                i64::from(adat.ini.rotate_steps),
                i64::from(adat.ini.flip_flags),
                adat.ini.filters,
                adat.fajl.taken_at,
                adat.fajl.orientation,
                adat.fajl.width,
                adat.fajl.height,
                adat.ini.geotag_ini,
                adat.fajl.exif_lat,
                adat.fajl.exif_lon,
            ])
            .map_err(lekerdezesi_hiba)?;
    }
    Ok(())
}

fn bool_i64(ertek: bool) -> i64 {
    if ertek {
        1
    } else {
        0
    }
}

pub(crate) fn mappaban(
    kapcsolat: &Connection,
    mappa: &Path,
) -> Result<Vec<KepBongeszesiSor>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT ut, mappa, kind, meret, mtime_ns, star, hidden, caption_ini,
                    keywords_ini, rotate_steps, flip_flags, filters, taken_at,
                    orientation, width, height, geotag_ini, exif_lat, exif_lon
             FROM kepek WHERE mappa = ?1",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map(params![ut_bajtok(mappa)], |sor| {
            Ok(NyersKepSor {
                ut: sor.get(0)?,
                mappa: sor.get(1)?,
                kind: sor.get(2)?,
                meret: sor.get(3)?,
                mtime_ns: sor.get(4)?,
                star: sor.get(5)?,
                hidden: sor.get(6)?,
                caption_ini: sor.get(7)?,
                keywords_ini: sor.get(8)?,
                rotate_steps: sor.get(9)?,
                flip_flags: sor.get(10)?,
                filters: sor.get(11)?,
                taken_at: sor.get(12)?,
                orientation: sor.get(13)?,
                width: sor.get(14)?,
                height: sor.get(15)?,
                geotag_ini: sor.get(16)?,
                exif_lat: sor.get(17)?,
                exif_lon: sor.get(18)?,
            })
        })
        .map_err(lekerdezesi_hiba)?;
    let mut eredmeny = Vec::new();
    for sor in sorok {
        eredmeny.push(reszletes_sor(sor.map_err(lekerdezesi_hiba)?)?);
    }
    eredmeny.sort_by(|bal: &KepBongeszesiSor, jobb| bal.ut.cmp(&jobb.ut));
    Ok(eredmeny)
}

fn reszletes_sor(sor: NyersKepSor) -> Result<KepBongeszesiSor, Hiba> {
    let meret = u64::try_from(sor.meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    let mtime_ns = u128::try_from(sor.mtime_ns).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    let rotate_steps =
        u32::try_from(sor.rotate_steps).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    let flip_flags = u8::try_from(sor.flip_flags).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    let orientation =
        u8::try_from(sor.orientation).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    let width = sor
        .width
        .map(u32::try_from)
        .transpose()
        .map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    let height = sor
        .height
        .map(u32::try_from)
        .transpose()
        .map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
    Ok(KepBongeszesiSor {
        ut: ut_betoltes(&sor.ut)?,
        mappa: ut_betoltes(&sor.mappa)?,
        kind: sor.kind,
        meret,
        mtime_ns,
        csillag: sor.star != 0,
        rejtett: sor.hidden != 0,
        felirat_ini: sor.caption_ini,
        kulcsszavak_ini: sor.keywords_ini,
        rotate_steps,
        flip_flags,
        filters: sor.filters,
        taken_at: sor.taken_at,
        orientation,
        width,
        height,
        geotag_ini: sor.geotag_ini,
        exif_lat: sor.exif_lat,
        exif_lon: sor.exif_lon,
    })
}

#[cfg(test)]
#[path = "kepek/tesztek.rs"]
mod tesztek;
