//! Az XMP-személynevek és az XMP-objektívnév a PicasaPy mért kimenetével egyezik (#244).
//!
//! Az elvárt értékek a `generate_xmp_fixtures.py` által futtatott PicasaPy-olvasó kimenetei
//! (`data/xmp_*.rs`, a PicasaPy saját `.venv`-jében mérve); kézzel írt elvárt érték nincs. A
//! csomag-esetek háromszor futnak: a nyers csomagon, JPEG APP1 szegmensbe és PNG iTXt darabba
//! ágyazva (a kép-esetek készen kapják a képet). Ahol a PicasaPy kivételt dob, a `kivetel` oszlop
//! nevezi meg, és a Rust üres eredményt ad.

#[rustfmt::skip]
#[path = "data/xmp_csomagok_regiok.rs"]
mod xmp_csomagok_regiok;
#[rustfmt::skip]
#[path = "data/xmp_csomagok_xml.rs"]
mod xmp_csomagok_xml;
#[rustfmt::skip]
#[path = "data/xmp_csomagok_mutaciok.rs"]
mod xmp_csomagok_mutaciok;
#[rustfmt::skip]
#[path = "data/xmp_csomagok_kodolasok.rs"]
mod xmp_csomagok_kodolasok;
#[rustfmt::skip]
#[path = "data/xmp_kepek.rs"]
mod xmp_kepek;
#[rustfmt::skip]
#[path = "data/xmp_pillow.rs"]
mod xmp_pillow;

use pr_meta::xmp;

const JPEG_XMP_ELOTAG: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const PNG_XMP_KULCS: &[u8] = b"XML:com.adobe.xmp";

/// Egy bájtsorozat tömör vagy kibontható alakban: `eleje + kozep * db + vege`.
pub(crate) enum Tartalom {
    Bajtok(&'static [u8]),
    Ismetelt {
        eleje: &'static [u8],
        kozep: &'static [u8],
        db: usize,
        vege: &'static [u8],
    },
}

impl Tartalom {
    fn bajtok(&self) -> Vec<u8> {
        match self {
            Self::Bajtok(bajtok) => bajtok.to_vec(),
            Self::Ismetelt {
                eleje,
                kozep,
                db,
                vege,
            } => {
                let mut ki = eleje.to_vec();
                for _ in 0..*db {
                    ki.extend_from_slice(kozep);
                }
                ki.extend_from_slice(vege);
                ki
            }
        }
    }
}

/// Egy mért XMP-csomag: a PicasaPy nevei és objektívje a nyers csomagra, valamint arra,
/// hogy a JPEG-be és PNG-be ágyazva ugyanazt adta-e. A `kivetel` a PicasaPy kivételének neve.
pub(crate) struct Csomag {
    pub(crate) nev: &'static str,
    pub(crate) xmp: Tartalom,
    pub(crate) szemelyek: &'static [&'static str],
    pub(crate) objektiv: Option<&'static str>,
    pub(crate) kivetel: Option<&'static str>,
    pub(crate) jpeg: bool,
    pub(crate) png: bool,
}

/// Egy mért kép: hexben vagy tömörítve.
pub(crate) enum KepTartalom {
    Hex(&'static str),
    Ismetelt {
        eleje: &'static str,
        kozep: &'static str,
        db: usize,
        vege: &'static str,
    },
}

/// Egy mért kép: a PicasaPy `read_exif_details` neveivel, objektívjével vagy kivételével.
pub(crate) struct Kep {
    pub(crate) nev: &'static str,
    pub(crate) kep: KepTartalom,
    pub(crate) szemelyek: &'static [&'static str],
    pub(crate) objektiv: Option<&'static str>,
    pub(crate) kivetel: Option<&'static str>,
}

/// A PicasaPy által mért képformátum-minta a #263 ellenőrzéséhez.
pub(crate) struct PillowXmp {
    pub(crate) nev: &'static str,
    pub(crate) kep: &'static [u8],
    pub(crate) szemelyek: &'static [&'static str],
    pub(crate) objektiv: Option<&'static str>,
    pub(crate) kivetel: Option<&'static str>,
}

fn csomagok() -> impl Iterator<Item = &'static Csomag> {
    xmp_csomagok_regiok::CSOMAGOK
        .iter()
        .chain(xmp_csomagok_xml::CSOMAGOK)
        .chain(xmp_csomagok_mutaciok::CSOMAGOK)
        .chain(xmp_csomagok_kodolasok::CSOMAGOK)
}

fn dekodol_hex(szoveg: &str) -> Vec<u8> {
    let (parok, _) = szoveg.as_bytes().as_chunks::<2>();
    parok
        .iter()
        .filter_map(|par| {
            let szamjegyek = std::str::from_utf8(par).ok()?;
            u8::from_str_radix(szamjegyek, 16).ok()
        })
        .collect()
}

fn kep_bajtok(kep: &KepTartalom) -> Vec<u8> {
    match kep {
        KepTartalom::Hex(hex) => dekodol_hex(hex),
        KepTartalom::Ismetelt {
            eleje,
            kozep,
            db,
            vege,
        } => {
            let mut ki = dekodol_hex(eleje);
            let egyseg = dekodol_hex(kozep);
            for _ in 0..*db {
                ki.extend_from_slice(&egyseg);
            }
            ki.extend_from_slice(&dekodol_hex(vege));
            ki
        }
    }
}

fn png_crc32(bajtok: &[u8]) -> u32 {
    let mut crc = !0u32;
    for bajt in bajtok {
        crc ^= u32::from(*bajt);
        for _ in 0..8 {
            let maszk = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xedb8_8320 & maszk);
        }
    }
    !crc
}

/// A csomag egy APP1 szegmensben közvetlenül a JPEG kezdete (SOI) után.
fn jpeg_xmp_szegmenssel(xmp: &[u8]) -> Vec<u8> {
    let alap = dekodol_hex(xmp_kepek::ALAP_JPEG);
    let hossz = u16::try_from(2 + JPEG_XMP_ELOTAG.len() + xmp.len()).unwrap_or(u16::MAX);
    let mut kep = alap.get(..2).unwrap_or_default().to_vec();
    kep.extend_from_slice(&[0xff, 0xe1]);
    kep.extend_from_slice(&hossz.to_be_bytes());
    kep.extend_from_slice(JPEG_XMP_ELOTAG);
    kep.extend_from_slice(xmp);
    kep.extend_from_slice(alap.get(2..).unwrap_or_default());
    kep
}

/// A csomag tömörítetlen iTXt darabban közvetlenül az első IDAT előtt.
fn png_xmp_darabbal(xmp: &[u8]) -> Vec<u8> {
    let alap = dekodol_hex(xmp_kepek::ALAP_PNG);
    let mut adat = PNG_XMP_KULCS.to_vec();
    adat.extend_from_slice(&[0, 0, 0, 0, 0]);
    adat.extend_from_slice(xmp);
    let mut darab = u32::try_from(adat.len())
        .unwrap_or(u32::MAX)
        .to_be_bytes()
        .to_vec();
    darab.extend_from_slice(b"iTXt");
    darab.extend_from_slice(&adat);
    let mut crc_adat = b"iTXt".to_vec();
    crc_adat.extend_from_slice(&adat);
    darab.extend_from_slice(&png_crc32(&crc_adat).to_be_bytes());
    let idat = alap
        .windows(4)
        .position(|ablak| ablak == b"IDAT")
        .map_or(alap.len(), |hely| hely.saturating_sub(4));
    let mut kep = alap.get(..idat).unwrap_or_default().to_vec();
    kep.extend_from_slice(&darab);
    kep.extend_from_slice(alap.get(idat..).unwrap_or_default());
    kep
}

fn eltereseket_jelent(elteresek: &[String]) {
    assert!(
        elteresek.is_empty(),
        "{} eltérés:\n{}",
        elteresek.len(),
        elteresek.join("\n")
    );
}

#[test]
fn csomagok_kozvetlenul_picasapy_meresi_tablaja() {
    let mut elteresek = Vec::new();
    for minta in csomagok() {
        let bajtok = minta.xmp.bajtok();
        let nevek = xmp::csomag_szemelynevek(&bajtok);
        if nevek != minta.szemelyek {
            elteresek.push(format!(
                "{}: nevek Rust={nevek:?}, PicasaPy={:?}",
                minta.nev, minta.szemelyek
            ));
        }
        let objektiv = xmp::csomag_aux_objektiv(&bajtok);
        if objektiv.as_deref() != minta.objektiv {
            elteresek.push(format!(
                "{}: objektiv Rust={objektiv:?}, PicasaPy={:?}",
                minta.nev, minta.objektiv
            ));
        }
    }
    eltereseket_jelent(&elteresek);
}

fn kepbe_agyazva(elteresek: &mut Vec<String>, cimke: &str, minta: &Csomag, kep: &[u8]) {
    let nevek = xmp::szemelynevek(kep);
    if nevek != minta.szemelyek {
        elteresek.push(format!(
            "{cimke} {}: nevek Rust={nevek:?}, PicasaPy={:?}",
            minta.nev, minta.szemelyek
        ));
    }
    let objektiv = xmp::aux_objektiv(kep);
    if objektiv.as_deref() != minta.objektiv {
        elteresek.push(format!(
            "{cimke} {}: objektiv Rust={objektiv:?}, PicasaPy={:?}",
            minta.nev, minta.objektiv
        ));
    }
}

#[test]
fn csomagok_jpeg_szegmensben_picasapy_meresi_tablaja() {
    let mut elteresek = Vec::new();
    for minta in csomagok().filter(|minta| minta.jpeg) {
        let kep = jpeg_xmp_szegmenssel(&minta.xmp.bajtok());
        kepbe_agyazva(&mut elteresek, "jpeg", minta, &kep);
    }
    eltereseket_jelent(&elteresek);
}

#[test]
fn csomagok_png_itxt_darabban_picasapy_meresi_tablaja() {
    let mut elteresek = Vec::new();
    for minta in csomagok().filter(|minta| minta.png) {
        let kep = png_xmp_darabbal(&minta.xmp.bajtok());
        kepbe_agyazva(&mut elteresek, "png", minta, &kep);
    }
    eltereseket_jelent(&elteresek);
}

/// Az ennél nagyobb képnél a csomag egyszer bomlik ki (a tömörített szövegdarabok drágák).
const NAGY_KEP_BAJT: usize = 256 * 1024;

#[test]
fn kepek_picasapy_meresi_tablaja() {
    let mut elteresek = Vec::new();
    for minta in xmp_kepek::KEPEK {
        let kep = kep_bajtok(&minta.kep);
        let csomag = xmp::csomag(&kep);
        let nevek = csomag
            .as_deref()
            .map_or_else(Vec::new, xmp::csomag_szemelynevek);
        let objektiv = csomag.as_deref().and_then(xmp::csomag_aux_objektiv);
        if nevek != minta.szemelyek {
            elteresek.push(format!(
                "{}: nevek Rust={nevek:?}, PicasaPy={:?}",
                minta.nev, minta.szemelyek
            ));
        }
        if objektiv.as_deref() != minta.objektiv {
            elteresek.push(format!(
                "{}: objektiv Rust={objektiv:?}, PicasaPy={:?}",
                minta.nev, minta.objektiv
            ));
        }
        if kep.len() < NAGY_KEP_BAJT
            && (xmp::szemelynevek(&kep) != nevek || xmp::aux_objektiv(&kep) != objektiv)
        {
            elteresek.push(format!(
                "{}: a kép-függvények eltérnek a csomag-függvényektől",
                minta.nev
            ));
        }
    }
    eltereseket_jelent(&elteresek);
}

#[test]
fn picasapy_pillow_xmp_kepek_merese() {
    let mut elteresek = Vec::new();
    let mut kivetelek = 0usize;
    for minta in xmp_pillow::MINTAK {
        let nevek = xmp::szemelynevek(minta.kep);
        let objektiv = xmp::aux_objektiv(minta.kep);
        if nevek != minta.szemelyek {
            elteresek.push(format!(
                "{}: nevek Rust={nevek:?}, PicasaPy={:?}",
                minta.nev, minta.szemelyek
            ));
        }
        if objektiv.as_deref() != minta.objektiv {
            elteresek.push(format!(
                "{}: objektív Rust={objektiv:?}, PicasaPy={:?}, kivétel={:?}",
                minta.nev, minta.objektiv, minta.kivetel
            ));
        }
        if minta.kivetel.is_some() {
            kivetelek += 1;
            if xmp::csomag(minta.kep).is_some() {
                elteresek.push(format!(
                    "{}: a PicasaPy kivételt dob ({:?}), a Rust mégis ad csomagot",
                    minta.nev, minta.kivetel
                ));
            }
        }
    }
    eltereseket_jelent(&elteresek);
    assert!(kivetelek >= 2, "kivételt mérő sorok: {kivetelek}");
}

#[test]
fn ahol_a_picasapy_kivetelt_dob_a_rust_ures_eredmenyt_ad() {
    let mut elteresek = Vec::new();
    let mut kepek = 0usize;
    for minta in xmp_kepek::KEPEK
        .iter()
        .filter(|minta| minta.kivetel.is_some())
    {
        kepek += 1;
        let kep = kep_bajtok(&minta.kep);
        let (nevek, objektiv) = (xmp::szemelynevek(&kep), xmp::aux_objektiv(&kep));
        if xmp::csomag(&kep).is_some() || !nevek.is_empty() || objektiv.is_some() {
            elteresek.push(format!(
                "{} ({:?}): Rust={nevek:?}, {objektiv:?}",
                minta.nev, minta.kivetel
            ));
        }
    }
    let mut csomagok_szama = 0usize;
    for minta in csomagok().filter(|minta| minta.kivetel.is_some()) {
        csomagok_szama += 1;
        let bajtok = minta.xmp.bajtok();
        if !xmp::csomag_szemelynevek(&bajtok).is_empty()
            || xmp::csomag_aux_objektiv(&bajtok).is_some()
        {
            elteresek.push(format!("{} ({:?})", minta.nev, minta.kivetel));
        }
    }
    eltereseket_jelent(&elteresek);
    assert!(
        kepek >= 30 && csomagok_szama >= 8,
        "{kepek} / {csomagok_szama}"
    );
}

#[test]
fn kimondott_elteres_a_python_tobbi_kodlapjat_csak_a_picasapy_olvassa() {
    assert!(xmp_csomagok_kodolasok::ELTERESEK.len() >= 6);
    for minta in xmp_csomagok_kodolasok::ELTERESEK {
        assert!(
            !minta.szemelyek.is_empty() && minta.objektiv.is_some(),
            "{}: a PicasaPy sem olvassa, ez nem eltérés",
            minta.nev
        );
        let bajtok = minta.xmp.bajtok();
        assert!(
            xmp::csomag_szemelynevek(&bajtok).is_empty()
                && xmp::csomag_aux_objektiv(&bajtok).is_none(),
            "{}: a Rust már olvassa, az eltérést ki kell venni a listából",
            minta.nev
        );
    }
}

#[test]
fn kimondott_elteres_a_serult_kepadatu_png_bol_csak_a_rust_olvas() {
    assert!(xmp_csomagok_kodolasok::KEP_ELTERESEK.len() >= 2);
    for minta in xmp_csomagok_kodolasok::KEP_ELTERESEK {
        assert!(
            minta.szemelyek.is_empty() && minta.objektiv.is_none() && minta.kivetel.is_none(),
            "{}: a PicasaPy olvassa, ez nem eltérés",
            minta.nev
        );
        let kep = kep_bajtok(&minta.kep);
        assert!(
            !xmp::szemelynevek(&kep).is_empty() && xmp::aux_objektiv(&kep).is_some(),
            "{}: a Rust sem olvassa, az eltérést ki kell venni a listából",
            minta.nev
        );
    }
}

/// Determinisztikus álvéletlen sorozat (xorshift), hogy a sérült bemenetek újrafuttathatók legyenek.
struct Sorozat(u64);

impl Sorozat {
    fn kovetkezo(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn hatarig(&mut self, hatar: usize) -> usize {
        usize::try_from(self.kovetkezo() % u64::try_from(hatar.max(1)).unwrap_or(1)).unwrap_or(0)
    }
}

fn mind_a_ket_olvaso(bajtok: &[u8]) {
    let _ = xmp::csomag_szemelynevek(bajtok);
    let _ = xmp::csomag_aux_objektiv(bajtok);
}

#[test]
fn csonkitott_es_serult_csomag_panikmentes() {
    let mut sorozat = Sorozat(0x2545_f491_4f6c_dd1d);
    for minta in csomagok().step_by(4) {
        let bajtok = minta.xmp.bajtok();
        if bajtok.len() > 8 * 1024 {
            continue;
        }
        for vagas in (0..8).chain((1..12).map(|resz| resz * bajtok.len() / 12)) {
            mind_a_ket_olvaso(bajtok.get(..vagas).unwrap_or_default());
        }
        for _ in 0..4 {
            let mut serult = bajtok.clone();
            let hely = sorozat.hatarig(serult.len());
            if let Some(bajt) = serult.get_mut(hely) {
                *bajt = u8::try_from(sorozat.kovetkezo() & 0xff).unwrap_or(0);
            }
            mind_a_ket_olvaso(&serult);
        }
    }
}

#[test]
fn csonkitott_es_serult_kep_panikmentes() {
    let mut sorozat = Sorozat(0x9e37_79b9_7f4a_7c15);
    for minta in xmp_kepek::KEPEK {
        let kep = kep_bajtok(&minta.kep);
        if kep.len() > 3 * 1024 {
            continue;
        }
        for vagas in (0..kep.len()).step_by(13) {
            let _ = xmp::csomag(kep.get(..vagas).unwrap_or_default());
        }
        for _ in 0..6 {
            let mut serult = kep.clone();
            let hely = sorozat.hatarig(serult.len());
            if let Some(bajt) = serult.get_mut(hely) {
                *bajt = u8::try_from(sorozat.kovetkezo() & 0xff).unwrap_or(0);
            }
            let _ = xmp::szemelynevek(&serult);
            let _ = xmp::aux_objektiv(&serult);
        }
    }
}

#[test]
fn a_tabla_nem_ures_es_nincs_ismetlodo_nev() {
    let mut nevek: Vec<&str> = csomagok().map(|minta| minta.nev).collect();
    let osszes = nevek.len();
    nevek.sort_unstable();
    nevek.dedup();
    assert_eq!(nevek.len(), osszes, "ismétlődő esetnév a táblában");
    assert!(osszes >= 500, "a csomag-tábla túl kicsi: {osszes}");
    assert!(xmp_kepek::KEPEK.len() >= 100, "a kép-tábla túl kicsi");
    let nevesek = csomagok()
        .filter(|minta| !minta.szemelyek.is_empty())
        .count();
    let objektives = csomagok().filter(|minta| minta.objektiv.is_some()).count();
    assert!(
        nevesek >= 100 && objektives >= 40,
        "{nevesek} / {objektives}"
    );
}
