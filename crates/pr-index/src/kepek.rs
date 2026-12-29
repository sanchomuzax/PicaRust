use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};

mod ini_mezok;
mod olvaso_segedek;
mod tiff_olvasas;
mod webp_olvasas;
use ini_mezok::{ini_mezok, IniMezok};
use olvaso_segedek::{append_read, append_slice, read_exact_or_end, skip_bytes};
use tiff_olvasas::tiff_metaadat_elotag;
use webp_olvasas::webp_metaadat_elotag;

use pr_meta::{gps::gps_from_exif, olvas as metaadat_olvas};
use pr_scan::{fajltipusok::Fajta, Mappa};
use rusqlite::{params, Connection, Transaction};

use crate::{
    albumdatum::AlbumDefiniciok,
    lekerdezesi_hiba,
    mappa_lista::{self, MappaAdat},
    ut_bajtok, ut_betoltes, Hiba, KepBongeszesiSor,
};

const MAX_METAADAT_BAJT: u64 = 16 * 1024 * 1024;
pub(crate) const FIGYELMEZTETES_ELOTAG: &str = "A fájl kimaradt az indexből";

#[derive(Clone, PartialEq)]
struct FajlMetaadat {
    kind: String,
    taken_at: Option<String>,
    orientation: i64,
    width: Option<i64>,
    height: Option<i64>,
    caption_iptc: Option<String>,
    keywords_iptc: Option<String>,
    artist_file: Option<String>,
    copyright_file: Option<String>,
    exif_lat: Option<f64>,
    exif_lon: Option<f64>,
}

pub(crate) struct KepAdat {
    pub(crate) mappa: PathBuf,
    nev_keres: String,
    pub(crate) meret: i64,
    pub(crate) mtime_ns: i64,
    pub(crate) taken_at_override: Option<String>,
    pub(crate) first_seen_mtime_ns: i64,
    fajl: FajlMetaadat,
    ini: IniMezok,
    exif_words_pending: bool,
}

impl KepAdat {
    pub(crate) fn album_tokenek(&self) -> &[String] {
        &self.ini.albumok
    }
}

#[derive(PartialEq)]
pub(crate) struct RegiKep {
    pub(crate) mappa: Vec<u8>,
    pub(crate) meret: i64,
    pub(crate) mtime_ns: i64,
    pub(crate) taken_at_override: Option<String>,
    pub(crate) first_seen_mtime_ns: Option<i64>,
    exif_words_pending: bool,
    fajl: FajlMetaadat,
    /// Korábbi ini-mezők és albumtagság, elérhetetlen mappánál tovább élnek (#1021).
    ini: IniMezok,
    album_nevek: HashMap<String, Option<String>>,
}

pub(crate) struct CelAdatok {
    pub(crate) cel_mappak: BTreeMap<Vec<u8>, MappaAdat>,
    pub(crate) cel_kepek: BTreeMap<Vec<u8>, KepAdat>,
    pub(crate) albumok: AlbumDefiniciok,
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
    let mut cel_mappak = BTreeMap::<Vec<u8>, MappaAdat>::new();
    let mut cel_kepek = BTreeMap::<Vec<u8>, KepAdat>::new();
    let mut albumok = AlbumDefiniciok::default();
    let mut figyelmeztetesek = Vec::new();

    for mappa in mappak {
        let mappa_ini = mappa_lista::ini_beolvas(&mappa.ut);
        albumok.mappa(&mappa.ut, &mappa_ini);
        // elérhetetlen mappa ini-je nem olvasható, a korábbi adatok nem tűnnek el
        let ini_elerhetetlen = mappa_ini.dokumentum.is_none()
            && (!mappa.ut.is_dir() || pr_scan::ures_vagy_olvashatatlan(&mappa.ut));
        if ini_elerhetetlen {
            let megtartott: Vec<(String, Option<String>)> = mappa
                .fotok
                .iter()
                .filter_map(|foto| regi.get(&ut_bajtok(&foto.ut)))
                .flat_map(|regi| {
                    regi.ini
                        .albumok
                        .iter()
                        .map(|t| (t.clone(), regi.album_nevek.get(t).cloned().flatten()))
                })
                .collect();
            albumok.megtartott(&megtartott);
        }
        cel_mappak.insert(
            ut_bajtok(&mappa.ut),
            MappaAdat::uj(&mappa.nev, &mappa_ini, ini_elerhetetlen),
        );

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
            let korabbi = regi.get(&kulcs);
            let (fajl, exif_words_pending) = match korabbi {
                Some(regi) if regi.meret == meret && regi.mtime_ns == mtime_ns => {
                    let potlando = regi.exif_words_pending
                        || (regi.fajl.caption_iptc.is_none() && regi.fajl.keywords_iptc.is_none());
                    if kind == "photo" && potlando {
                        iptc_kiegeszit(&foto.ut, regi.fajl.clone())
                    } else {
                        (regi.fajl.clone(), regi.exif_words_pending)
                    }
                }
                _ => (fajl_metaadat(&foto.ut, kind), false),
            };
            // a félbemaradt dátumírás jelölése (#912): ha a fájl dátuma azóta megváltozott,
            // az érvényes, nem a kézi
            let taken_at_override = korabbi
                .filter(|regi| {
                    regi.mtime_ns != crate::idobelyeg::ELAVULT_MTIME_NS
                        || regi.fajl.taken_at == fajl.taken_at
                })
                .and_then(|regi| regi.taken_at_override.clone());
            let first_seen_mtime_ns = korabbi
                .and_then(|regi| regi.first_seen_mtime_ns)
                .unwrap_or(mtime_ns);
            let nev_keres = foto
                .ut
                .file_name()
                .unwrap_or(foto.ut.as_os_str())
                .to_string_lossy()
                .into_owned();
            let ini = if ini_elerhetetlen {
                korabbi.map_or_else(IniMezok::default, |regi| regi.ini.clone())
            } else {
                ini_mezok(mappa_ini.dokumentum.as_ref(), &nev_keres)
            };
            cel_kepek.insert(
                kulcs,
                KepAdat {
                    mappa: mappa.ut.clone(),
                    nev_keres,
                    meret,
                    mtime_ns,
                    taken_at_override,
                    first_seen_mtime_ns,
                    fajl,
                    ini,
                    exif_words_pending,
                },
            );
        }
    }

    Ok(CelAdatok {
        cel_mappak,
        cel_kepek,
        albumok,
        figyelmeztetesek,
    })
}

pub(crate) fn regi_kepek(kapcsolat: &Connection) -> Result<HashMap<Vec<u8>, RegiKep>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT ut, mappa, meret, mtime_ns, taken_at_override, first_seen_mtime_ns,
                    kind, taken_at, orientation, width, height, caption_iptc, keywords_iptc,
                    artist_file, copyright_file, exif_words_pending,
                    exif_lat, exif_lon, star, hidden, caption_ini, keywords_ini,
                    rotate_steps, flip_flags, filters, geotag_ini FROM kepek",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((
                sor.get::<_, Vec<u8>>(0)?,
                sor.get::<_, Vec<u8>>(1)?,
                sor.get::<_, i64>(2)?,
                sor.get::<_, i64>(3)?,
                sor.get::<_, Option<String>>(4)?,
                sor.get::<_, Option<i64>>(5)?,
                sor.get::<_, i64>(15)? != 0,
                FajlMetaadat {
                    kind: sor.get(6)?,
                    taken_at: sor.get(7)?,
                    orientation: sor.get(8)?,
                    width: sor.get(9)?,
                    height: sor.get(10)?,
                    caption_iptc: sor.get(11)?,
                    keywords_iptc: sor.get(12)?,
                    artist_file: sor.get(13)?,
                    copyright_file: sor.get(14)?,
                    exif_lat: sor.get(16)?,
                    exif_lon: sor.get(17)?,
                },
                IniMezok {
                    star: sor.get::<_, i64>(18)? != 0,
                    hidden: sor.get::<_, i64>(19)? != 0,
                    caption_ini: sor.get(20)?,
                    keywords_ini: sor.get(21)?,
                    rotate_steps: u32::try_from(sor.get::<_, i64>(22)?).unwrap_or(0),
                    flip_flags: u8::try_from(sor.get::<_, i64>(23)?).unwrap_or(0),
                    filters: sor.get(24)?,
                    geotag_ini: sor.get(25)?,
                    albumok: Vec::new(),
                    albumorder: None,
                },
            ))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut kepek = HashMap::new();
    for sor in sorok {
        let (
            ut,
            mappa,
            meret,
            mtime_ns,
            taken_at_override,
            first_seen_mtime_ns,
            pending,
            fajl,
            ini,
        ) = sor.map_err(lekerdezesi_hiba)?;
        kepek.insert(
            ut,
            RegiKep {
                mappa,
                meret,
                mtime_ns,
                taken_at_override,
                first_seen_mtime_ns,
                exif_words_pending: pending,
                fajl,
                ini,
                album_nevek: HashMap::new(),
            },
        );
    }
    // a korábbi albumtagság és albumnevek, hogy elérhetetlen mappánál megmaradjanak
    for (ut, token, nev) in AlbumDefiniciok::tarolt_tagsag(kapcsolat)? {
        if let Some(kep) = kepek.get_mut(&ut) {
            kep.ini.albumok.push(token.clone());
            kep.album_nevek.insert(token, nev);
        }
    }
    for (ut, sorrend) in ini_mezok::tarolt_albumsorrend(kapcsolat)? {
        if let Some(kep) = kepek.get_mut(&ut) {
            kep.ini.albumorder = Some(sorrend);
        }
    }
    Ok(kepek)
}

type IptcMezok = [Option<String>; 4];

fn iptc_mezok(bajtok: &[u8]) -> IptcMezok {
    let iptc = pr_meta::iptc::olvas(bajtok);
    let keywords_iptc = serde_json::to_string(&iptc.kulcsszavak).ok();
    [
        iptc.felirat,
        keywords_iptc,
        crate::keresesi_szoveg::keresesi_szavak(iptc.szerzo.as_deref()),
        crate::keresesi_szoveg::keresesi_szavak(iptc.szerzoi_jog.as_deref()),
    ]
}

/// A migrált sorok hiányzó szövegeit a következő beolvasáskor pótolja, a méret nélküli kép (a
/// korábban nem olvasott WebP) minden adatát. Olvashatatlan képfájlnál a sor pótlásra vár.
fn iptc_kiegeszit(fajl_ut: &Path, mut fajl: FajlMetaadat) -> (FajlMetaadat, bool) {
    let Ok(bajtok) = File::open(fajl_ut).and_then(olvas_metaadat_elotagot) else {
        return (fajl, true);
    };
    if fajl.width.is_none() {
        let friss = bajtok_metaadata(&fajl.kind, &bajtok);
        if friss.width.is_some() {
            return (friss, false);
        }
    }
    let [caption_iptc, keywords_iptc, artist_file, copyright_file] = iptc_mezok(&bajtok);
    fajl.caption_iptc = caption_iptc;
    fajl.keywords_iptc = keywords_iptc;
    fajl.artist_file = artist_file;
    fajl.copyright_file = copyright_file;
    (fajl, false)
}

/// A kép felvételi ideje a fájlból, ugyanazzal a kiolvasással, amellyel az index a `taken_at`
/// mezőt tölti; nem fotónál `None`. Az olvasási hiba itt hiba marad, mert a hívó dátumot ír belőle.
pub fn felveteli_ido_fajlbol(foto: &pr_scan::Foto) -> io::Result<Option<String>> {
    if foto.fajta() != Some(Fajta::Foto) {
        return Ok(None);
    }
    let bajtok = File::open(&foto.ut).and_then(olvas_metaadat_elotagot)?;
    Ok(metaadat_olvas(&bajtok).keszitve)
}

fn fajl_metaadat(fajl: &Path, kind: &str) -> FajlMetaadat {
    let ures = FajlMetaadat {
        kind: kind.to_string(),
        taken_at: None,
        orientation: 1,
        width: None,
        height: None,
        caption_iptc: None,
        keywords_iptc: None,
        artist_file: None,
        copyright_file: None,
        exif_lat: None,
        exif_lon: None,
    };
    if kind != "photo" {
        return ures;
    }
    let bajtok = File::open(fajl)
        .and_then(olvas_metaadat_elotagot)
        .unwrap_or_default();
    bajtok_metaadata(kind, &bajtok)
}

fn bajtok_metaadata(kind: &str, bajtok: &[u8]) -> FajlMetaadat {
    let metaadat = metaadat_olvas(bajtok);
    let [caption_iptc, keywords_iptc, artist_file, copyright_file] = iptc_mezok(bajtok);
    let gps = if metaadat.szelesseg.is_some() && metaadat.magassag.is_some() {
        gps_from_exif(bajtok)
    } else {
        None
    };
    FajlMetaadat {
        kind: kind.to_string(),
        taken_at: metaadat.keszitve,
        orientation: i64::from(metaadat.tajolas),
        width: metaadat.szelesseg.map(i64::from),
        height: metaadat.magassag.map(i64::from),
        caption_iptc,
        keywords_iptc,
        artist_file,
        copyright_file,
        exif_lat: gps.map(|pont| pont.latitude),
        exif_lon: gps.map(|pont| pont.longitude),
    }
}

/// A megtartott metaadat legfeljebb 16 MiB. Ha egy JPEG SOS előtti szegmensei átlépik a határt,
/// az üres előtag üres képmetaadatot eredményez. TIFF-nél csak az IFD0, valamint az Exif- és
/// GPS-al-IFD szükséges mezőit olvassa. PNG-nél az IDAT-adatokat keresés közben átugorja, így azok
/// bájtjai nem csökkentik a megtartható metaadatkeretet.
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
    if elotag.starts_with(b"II*\0")
        || elotag.starts_with(b"II\0*")
        || elotag.starts_with(b"II+\0")
        || elotag.starts_with(b"MM\0*")
        || elotag.starts_with(b"MM*\0")
        || elotag.starts_with(b"MM\0+")
    {
        return tiff_metaadat_elotag(&mut olvaso, elotag);
    }
    if elotag.starts_with(b"RIFF") {
        return webp_metaadat_elotag(&mut olvaso, elotag);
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

/// Egy kép kereshető szövege a lemezről: az ini és a képfájl felirata, címkéi.
#[derive(Default)]
pub(crate) struct KepSzoveg {
    pub(crate) caption_ini: Option<String>,
    pub(crate) keywords_ini: Option<String>,
    pub(crate) caption_iptc: Option<String>,
    pub(crate) keywords_iptc: Option<String>,
    pub(crate) artist_file: Option<String>,
    pub(crate) copyright_file: Option<String>,
}

/// A teljes frissítéssel azonos kiolvasás egyetlen képre; a fájlból csak fotónál olvas.
pub(crate) fn kep_szovege(foto: &Path, kind: &str) -> io::Result<KepSzoveg> {
    let (Some(mappa), Some(nev)) = (foto.parent(), foto.file_name()) else {
        return Ok(KepSzoveg::default());
    };
    let mappa_ini = mappa_lista::ini_beolvas(mappa);
    let ini = ini_mezok(mappa_ini.dokumentum.as_ref(), &nev.to_string_lossy());
    let [caption_iptc, keywords_iptc, artist_file, copyright_file] = if kind == "photo" {
        iptc_mezok(&File::open(foto).and_then(olvas_metaadat_elotagot)?)
    } else {
        [None, None, None, None]
    };
    Ok(KepSzoveg {
        caption_ini: ini.caption_ini,
        keywords_ini: ini.keywords_ini,
        caption_iptc,
        keywords_iptc,
        artist_file,
        copyright_file,
    })
}

pub(crate) fn kepek_beszur(
    tx: &Transaction<'_>,
    kepek: &BTreeMap<Vec<u8>, KepAdat>,
) -> Result<(), Hiba> {
    let mut statement = tx
        .prepare(
            "INSERT INTO kepek (
                ut, mappa, nev_keres, kind, meret, mtime_ns, star, hidden,
                caption_ini, keywords_ini, caption_iptc, keywords_iptc,
                artist_file, copyright_file,
                rotate_steps, flip_flags, filters,
                taken_at, taken_at_override, orientation, width, height,
                geotag_ini, exif_lat, exif_lon, first_seen_mtime_ns, exif_words_pending
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27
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
                adat.fajl.caption_iptc,
                adat.fajl.keywords_iptc,
                adat.fajl.artist_file,
                adat.fajl.copyright_file,
                i64::from(adat.ini.rotate_steps),
                i64::from(adat.ini.flip_flags),
                adat.ini.filters,
                adat.fajl.taken_at,
                adat.taken_at_override,
                adat.fajl.orientation,
                adat.fajl.width,
                adat.fajl.height,
                adat.ini.geotag_ini,
                adat.fajl.exif_lat,
                adat.fajl.exif_lon,
                adat.first_seen_mtime_ns,
                bool_i64(adat.exif_words_pending),
            ])
            .map_err(lekerdezesi_hiba)?;
        if let Some(sorrend) = &adat.ini.albumorder {
            ini_mezok::albumsorrendet_ir(tx, ut, sorrend)?;
        }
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

pub(crate) fn csillagos_kepek(kapcsolat: &Connection) -> Result<Vec<PathBuf>, Hiba> {
    let mut statement = kapcsolat
        .prepare("SELECT ut FROM kepek WHERE star != 0 ORDER BY ut")
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| sor.get::<_, Vec<u8>>(0))
        .map_err(lekerdezesi_hiba)?;
    sorok
        .map(|sor| {
            let ut = sor.map_err(lekerdezesi_hiba)?;
            ut_betoltes(&ut)
        })
        .collect()
}

pub(crate) fn kezi_datumok(kapcsolat: &Connection) -> Result<Vec<(PathBuf, String)>, Hiba> {
    let mut statement = kapcsolat
        .prepare(
            "SELECT ut, taken_at_override FROM kepek
             WHERE taken_at_override IS NOT NULL AND taken_at_override != ''",
        )
        .map_err(lekerdezesi_hiba)?;
    let sorok = statement
        .query_map([], |sor| {
            Ok((sor.get::<_, Vec<u8>>(0)?, sor.get::<_, String>(1)?))
        })
        .map_err(lekerdezesi_hiba)?;
    let mut ki = Vec::new();
    for sor in sorok {
        let (ut, datum) = sor.map_err(lekerdezesi_hiba)?;
        ki.push((ut_betoltes(&ut)?, datum));
    }
    Ok(ki)
}

fn reszletes_sor(sor: NyersKepSor) -> Result<KepBongeszesiSor, Hiba> {
    let meret = u64::try_from(sor.meret).map_err(|hiba| Hiba::Schema(hiba.to_string()))?;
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
        mtime_ns: i128::from(sor.mtime_ns),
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
