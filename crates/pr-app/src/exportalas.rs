//! Kijelölt képek exportja célmappába (#603), a PicasaPy `export/` csomagja szerint, csak
//! háttérszálról. Kész: beállítások, fájlnevek, másolás, átméretezés, minőség
//! és mintavételezés a forrás tábláival Automatikus fokozatban, EXIF/XMP/IPTC
//! átvitel, a szerkesztések beégetése (#737, #786), vízjel (#785), a mentett
//! felirat (#814). Következő: párbeszéd.

use image::{imageops, RgbImage};
use pr_ini::mezok::photo_fields;
use pr_ini::{Encoding, IniDocument};
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegBlokk, SzovegErtek};
use pr_render::szoveg_rajz::felirat_rajzolas_betukkel;
use pr_render::vagas::{alkalmaz_vagassal_folyamban_jelzessel, tenyleges_lepesek};
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "exportalas_film.rs"]
mod film;
#[path = "exportalas_ini.rs"]
mod ini;
#[path = "exportalas_jpeg.rs"]
mod jpeg;

/// Szabványos táblás 4:2:0 JPEG, ahogy a PicasaPy a mentett másolatot írja (#760).
pub(crate) fn jpeg_420(kep: &image::RgbImage, minoseg: u8) -> Result<Vec<u8>, String> {
    jpeg::kodol(
        kep,
        &jpeg::szabvanyos_parameterek(minoseg, jpeg::Mintavetel::Y420),
    )
}

#[path = "exportalas_metaadat.rs"]
pub(crate) mod metaadat;
#[path = "exportalas_vizjel.rs"]
mod vizjel;
pub const MERET_ELOBEALLITASOK: [u32; 7] = [320, 480, 640, 800, 1024, 1200, 1600];
/// A szerkesztő előnézetének hosszabb éle (a PicasaPy `_MAX_PREVIEW_EDGE`-e): a felirat körvonala
/// ezen a vásznon legfeljebb 8 képpont, ezért a nagyobb képen arányosan vastagabb.
const SZERKESZTO_ELONEZET_EL: u32 = 2560;
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum MinosegFokozat {
    #[default]
    Automatikus,
    Normal,
    Maximalis,
    Minimalis,
    Egyeni(u8),
}
impl MinosegFokozat {
    pub fn minoseg(self) -> u8 {
        match self {
            Self::Automatikus | Self::Normal => 85,
            Self::Maximalis => 93,
            Self::Minimalis => 65,
            Self::Egyeni(ertek) => ertek.max(1),
        }
    }
}
/// Exportbeállítások: méretkorlát (`None` = eredeti), minőség, sorszámozás, vízjel, film.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Beallitasok {
    pub max_meret: Option<u32>,
    pub fokozat: MinosegFokozat,
    pub sorszamozas: bool,
    pub vizjel: Option<String>,
    pub film_teljes: bool,
}
impl Beallitasok {
    pub fn ellenoriz(&self) -> Result<(), String> {
        match (self.max_meret, self.fokozat) {
            (Some(0), _) => Err("Érvénytelen max_meret: 0".to_owned()),
            (_, MinosegFokozat::Egyeni(e)) if e > 100 => Err(format!("Érvénytelen minőség: {e}")),
            _ => Ok(()),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Elem {
    pub forras: PathBuf,
    pub taken_at_override: Option<String>,
}
#[derive(Debug, Default)]
pub struct Jelentes {
    pub kesz: Vec<PathBuf>,
    pub hibas: Vec<PathBuf>,
    pub okok: Vec<String>,
    pub hiba_fajta: &'static str,
}
fn egyedi_cel(cel: &Path, torzs: &str, kiterjesztes: &str) -> PathBuf {
    let mut jelolt = cel.join(format!("{torzs}.{kiterjesztes}"));
    let mut sorszam = 1;
    while jelolt.exists() {
        jelolt = cel.join(format!("{torzs}-{sorszam}.{kiterjesztes}"));
        sorszam += 1;
    }
    jelolt
}

/// A könyvtárindex kézi dátumai útvonalanként. Index nélkül, vagy ha az nem olvasható, az export
/// dátumfelülírás nélkül megy tovább, de a `figyelmeztet` mindig megkapja az okot.
pub(crate) fn kezi_datumok_betoltese(
    gyorstar: Option<&Path>,
    mut figyelmeztet: impl FnMut(&str),
) -> HashMap<PathBuf, String> {
    let Some(mappa) = gyorstar else {
        figyelmeztet("export: nincs könyvtárindex, a kézi dátumok kimaradnak");
        return HashMap::new();
    };
    let ut = mappa.join(crate::munkasok::INDEX_FAJL);
    let index = match pr_index::Index::megnyit(&ut) {
        Ok(index) => index,
        Err(hiba) => {
            figyelmeztet(&format!(
                "export: a könyvtár indexe nem nyitható meg ({}): {hiba}",
                ut.display()
            ));
            return HashMap::new();
        }
    };
    for figyelmeztetes in index.figyelmeztetesek() {
        figyelmeztet(&format!("export: index figyelmeztetés: {figyelmeztetes}"));
    }
    match index.kezi_datumok() {
        Ok(sorok) => sorok.into_iter().collect(),
        Err(hiba) => {
            figyelmeztet(&format!(
                "export: a kézi dátumok nem olvashatók az indexből ({}): {hiba}",
                ut.display()
            ));
            HashMap::new()
        }
    }
}

/// A kijelölt képek exportja az index kézi dátumaival (#787): a teljes út egy helyen, a felület
/// háttérszála csak ezt hívja.
#[cfg(test)]
pub(crate) fn exportal_indexbol(
    utak: Vec<PathBuf>,
    gyorstar: Option<&Path>,
    cel: &Path,
    b: &Beallitasok,
    figyelmeztet: impl FnMut(&str),
) -> Jelentes {
    exportal_indexbol_haladassal(utak, gyorstar, cel, b, false, &mut |_, _| {}, figyelmeztet)
}

/// Ugyanaz képenkénti haladás jelzésével; `urites` a célmappa tartalmát is törli (#738).
pub(crate) fn exportal_indexbol_haladassal(
    utak: Vec<PathBuf>,
    gyorstar: Option<&Path>,
    cel: &Path,
    b: &Beallitasok,
    urites: bool,
    haladas: &mut dyn FnMut(usize, usize),
    figyelmeztet: impl FnMut(&str),
) -> Jelentes {
    let kezi_datumok = kezi_datumok_betoltese(gyorstar, figyelmeztet);
    let elemek: Vec<Elem> = utak
        .into_iter()
        .map(|forras| {
            let taken_at_override = kezi_datumok.get(&forras).cloned();
            Elem {
                forras,
                taken_at_override,
            }
        })
        .collect();
    exportal_belso(
        &elemek,
        cel,
        b,
        urites,
        haladas,
        metaadat::koteg_idozona_lekerdezes,
    )
}

pub fn exportal(elemek: &[Elem], cel: &Path, b: &Beallitasok) -> Jelentes {
    exportal_idozonaval(elemek, cel, b, metaadat::koteg_idozona_lekerdezes)
}

fn hibas_jelentes(elemek: &[Elem], fajta: &'static str, ok: String) -> Jelentes {
    let hibas = elemek.iter().map(|e| e.forras.clone()).collect();
    Jelentes {
        kesz: Vec::new(),
        hiba_fajta: fajta,
        hibas,
        okok: vec![ok; elemek.len()],
    }
}

/// A célmappa tartalmának törlése, a hiba fajtája szerint (`scan`, `remove`, `delete`).
fn cel_uritese(cel: &Path, elemek: &[Elem]) -> Result<(), (&'static str, String)> {
    // Szándékos eltérés a PicasaPy-tól: az Igen sem törölhet forrásképet.
    let cel_kanon = cel.canonicalize().ok();
    let bent = elemek.iter().any(|e| {
        e.forras
            .canonicalize()
            .ok()
            .zip(cel_kanon.as_ref())
            .is_some_and(|(f, c)| f.starts_with(c))
    });
    if bent {
        return Err(("forras", "a célmappa forrásképet tartalmaz".to_owned()));
    }
    if !cel.is_dir() {
        return Ok(());
    }
    let hiba = |fajta: &'static str, e: std::io::Error| (fajta, e.to_string());
    for bejegyzes in std::fs::read_dir(cel).map_err(|e| hiba("scan", e))? {
        let bejegyzes = bejegyzes.map_err(|e| hiba("scan", e))?;
        let ut = bejegyzes.path();
        if bejegyzes.file_type().map_err(|e| hiba("scan", e))?.is_dir() {
            std::fs::remove_dir_all(&ut).map_err(|e| hiba("remove", e))?;
        } else {
            std::fs::remove_file(&ut).map_err(|e| hiba("delete", e))?;
        }
    }
    Ok(())
}

pub(crate) fn exportal_idozonaval(
    elemek: &[Elem],
    cel: &Path,
    b: &Beallitasok,
    kulso: impl FnMut(&[i64]) -> Vec<Option<i64>>,
) -> Jelentes {
    exportal_belso(elemek, cel, b, false, &mut |_, _| {}, kulso)
}

fn exportal_belso(
    elemek: &[Elem],
    cel: &Path,
    b: &Beallitasok,
    urites: bool,
    haladas: &mut dyn FnMut(usize, usize),
    kulso: impl FnMut(&[i64]) -> Vec<Option<i64>>,
) -> Jelentes {
    let mut idozona = metaadat::IdozonaGyorsitar::uj(elemek, kulso);
    let mut jelentes = Jelentes::default();
    // az ürítés csak a beállítások sikeres ellenőrzése után jöhet, különben a cél érintetlen (#738)
    let hiba = b
        .ellenoriz()
        .err()
        .map(|ok| ("write", ok))
        .or_else(|| urites.then(|| cel_uritese(cel, elemek).err()).flatten())
        .or_else(|| {
            std::fs::create_dir_all(cel)
                .err()
                .map(|e| ("destdir", format!("célmappa nem hozható létre: {e}")))
        });
    if let Some((fajta, ok)) = hiba {
        return hibas_jelentes(elemek, fajta, ok);
    }
    let szelesseg = elemek.len().to_string().len();
    let mut szemcsek = 0usize;
    let mut ini_sorok = Vec::new();
    for (index, elem) in elemek.iter().enumerate() {
        let elotag = match b.sorszamozas {
            true => format!("{:0szelesseg$}-", index + 1),
            false => String::new(),
        };
        match egy_elem(elem, cel, b, &elotag, &mut idozona, &mut szemcsek) {
            Ok(ut) => {
                ini_sorok.extend(ini::sorok(&elem.forras, &ut));
                jelentes.kesz.push(ut);
            }
            Err(ok) => {
                jelentes.hibas.push(elem.forras.clone());
                jelentes.okok.push(ok);
            }
        }
        haladas(index + 1, elemek.len());
    }
    ini::ir(cel, &ini_sorok);
    if !jelentes.hibas.is_empty() {
        // ha minden hiba oka a nem olvasható forrás, a PicasaPy fájlkeresési szövege jár hozzá
        let olvashatatlan = jelentes.hibas.iter().all(|f| File::open(f).is_err());
        jelentes.hiba_fajta = if olvashatatlan { "scanfile" } else { "write" };
    }
    jelentes
}

/// Az export előtti ellenőrzés (PicasaPy `_export_items`): van-e exportálható kép, és elfér-e a
/// célban. Hibánál a célmappához semmi nem nyúl.
pub(crate) fn elozetes_ellenorzes(
    utak: &[PathBuf],
    cel: &Path,
    szabad_hely: fn(&Path) -> Option<u64>,
) -> Result<(), Jelentes> {
    if !utak.iter().any(|ut| ut.exists()) {
        return Err(Jelentes {
            hiba_fajta: "noimages",
            ..Jelentes::default()
        });
    }
    let forrasok = utak.iter().map(PathBuf::as_path);
    if !crate::importalas_felulet_munkas::van_eleg_hely(forrasok, cel, szabad_hely) {
        return Err(Jelentes {
            hibas: utak.to_vec(),
            hiba_fajta: "hely",
            ..Jelentes::default()
        });
    }
    Ok(())
}
fn egy_elem(
    elem: &Elem,
    cel: &Path,
    b: &Beallitasok,
    elotag: &str,
    idozona: &mut metaadat::IdozonaGyorsitar<'_>,
    szemcsek: &mut usize,
) -> Result<PathBuf, String> {
    let van_vizjel = b.vizjel.as_deref().is_some_and(|szoveg| !szoveg.is_empty());
    let forras = &elem.forras;
    let nev = forras.file_stem().map(|n| n.to_string_lossy());
    let torzs = format!("{elotag}{}", nev.unwrap_or_default());
    if film::video_e(forras) {
        return film::exportal(forras, cel, &torzs, b);
    }
    let kiterj = forras
        .extension()
        .map(|k| k.to_string_lossy().to_lowercase());
    let kiterj = kiterj.unwrap_or_default();
    let szerkesztes = szerkesztes(forras)?;
    let taken_at_override = elem
        .taken_at_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(exif_feluliras_datum)
        .transpose()?;
    // Nincs mit beégetni (se lánc, se forgatás, se tükrözés, se felirat, se
    // átméretezés, se vízjel, se dátumfelülírás): a PicasaPy `_is_noop_copy` ága
    // bájthűen másol, az EXIF-et sem frissíti. Nem üres nyers láncnál akkor is
    // újrakódol, ha a renderelés minden tagot kihagy.
    let masolhato = (kiterj == "jpg" || kiterj == "jpeg")
        && b.max_meret.is_none()
        && !van_vizjel
        && szerkesztes.lanc.is_empty()
        && szerkesztes.forgatas.is_multiple_of(4)
        && szerkesztes.tukrozes & 0b11 == 0
        && szerkesztes.feliratok.is_empty()
        && taken_at_override.is_none();
    if masolhato {
        // a sérült forrás így is hibás lesz, de a célba az eredeti bájtok mennek
        pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)?;
        let cel_ut = egyedi_cel(cel, &torzs, &kiterj);
        masol(forras, &cel_ut)?;
        return Ok(cel_ut);
    }
    let (kep, vagott) = renderelt(forras, &szerkesztes, szemcsek)?;
    let mut kep = kicsinyitve(kep, b.max_meret);
    vizjel::alkalmaz(&mut kep, b.vizjel.as_deref());
    // Automatikus fokozatban a forrás táblái és mintavételezése döntenek,
    // ahogy a PicasaPy `_encode_jpeg` ága; hiba vagy nem támogatott minta
    // (pl. 4:4:0, 4:1:1) esetén a 85 és a 4:2:0 a visszaesés.
    let parameterek = match b.fokozat {
        MinosegFokozat::Automatikus => jpeg::forras_parameterek(forras)
            .unwrap_or_else(|| jpeg::szabvanyos_parameterek(85, jpeg::Mintavetel::Y420)),
        MinosegFokozat::Normal => jpeg::szabvanyos_parameterek(85, jpeg::Mintavetel::Y420),
        MinosegFokozat::Maximalis => jpeg::szabvanyos_parameterek(93, jpeg::Mintavetel::Y444),
        MinosegFokozat::Minimalis => jpeg::szabvanyos_parameterek(65, jpeg::Mintavetel::Y420),
        MinosegFokozat::Egyeni(ertek) => {
            jpeg::szabvanyos_parameterek(ertek.max(1), jpeg::Mintavetel::Y420)
        }
    };
    let puffer = jpeg::kodol(&kep, &parameterek)?;
    let puffer = metaadat::atvisz_idozonaval(
        forras,
        puffer,
        true,
        vagott,
        taken_at_override.as_deref(),
        idozona,
    );
    let cel_ut = egyedi_cel(cel, &torzs, "jpg");
    atomikusan(&cel_ut, |fajl| {
        fajl.write_all(&puffer).map_err(|e| e.to_string())
    })?;
    Ok(cel_ut)
}

/// Méretkorlát felett a hosszabb élre kicsinyít; nagyítani nem nagyít.
fn kicsinyitve(kep: RgbImage, max_meret: Option<u32>) -> RgbImage {
    let (szel, mag) = kep.dimensions();
    let leghosszabb = szel.max(mag);
    let Some(max) = max_meret.filter(|&max| leghosszabb > max) else {
        return kep;
    };
    let arany = f64::from(max) / f64::from(leghosszabb);
    let uj = |oldal: u32| ((f64::from(oldal) * arany).round() as u32).max(1);
    terulet_atmeretez(&kep, uj(szel), uj(mag))
}

fn exif_feluliras_datum(nyers: &str) -> Result<String, String> {
    let hiba = || format!("érvénytelen dátumfelülírás: {nyers}");
    let szoveg = nyers.trim();
    let (nap, maradek) = iso_datum_resz(szoveg).ok_or_else(hiba)?;
    let (ora, perc, mp, mikro) = if maradek.is_empty() {
        (0, 0, 0, 0)
    } else {
        let mut jelek = maradek.chars();
        let _elvalaszto = jelek.next().ok_or_else(hiba)?;
        let ido = idozona_levagasa(jelek.as_str()).ok_or_else(hiba)?;
        hms_resz(ido, true).ok_or_else(hiba)?
    };
    let idopont = crate::idobelyeg::Idopont::uj(nap, ora, perc, mp, mikro).ok_or_else(hiba)?;
    let nap = idopont.nap();
    let napi = idopont.napi_masodperc();
    Ok(format!(
        "{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
        nap.ev(),
        nap.honap(),
        nap.nap(),
        napi / 3600,
        napi % 3600 / 60,
        napi % 60
    ))
}

fn szam_szelet(szoveg: &str, darab: usize) -> Option<(u32, &str)> {
    let eleje = szoveg.get(..darab)?;
    eleje
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| eleje.parse().ok().map(|v| (v, &szoveg[darab..])))?
}

fn iso_datum_resz(szoveg: &str) -> Option<(crate::idobelyeg::NaptariNap, &str)> {
    let (ev, r) = szam_szelet(szoveg, 4)?;
    if !(1..=9999).contains(&ev) {
        return None;
    }
    let (ho, nap, maradek) = if let Some(utana) = r.strip_prefix('-') {
        let (ho, utana) = szam_szelet(utana, 2)?;
        let (nap, maradek) = szam_szelet(utana.strip_prefix('-')?, 2)?;
        (ho, nap, maradek)
    } else {
        let (ho, utana) = szam_szelet(r, 2)?;
        let (nap, maradek) = szam_szelet(utana, 2)?;
        (ho, nap, maradek)
    };
    let nap_obj = crate::idobelyeg::NaptariNap::uj(
        ev as i32,
        u8::try_from(ho).ok()?,
        u8::try_from(nap).ok()?,
    )?;
    Some((nap_obj, maradek))
}

fn idozona_levagasa(szoveg: &str) -> Option<&str> {
    if let Some(alap) = szoveg.strip_suffix(['Z', 'z']) {
        return Some(alap);
    }
    let Some(pos) = szoveg.rfind(['+', '-']) else {
        return Some(szoveg);
    };
    hms_resz(&szoveg[pos + 1..], false)?;
    Some(&szoveg[..pos])
}

fn hms_resz(szoveg: &str, vesszo_is: bool) -> Option<(u8, u8, u8, u32)> {
    let tort_jel = |c: char| c == '.' || (vesszo_is && c == ',');
    let (alap, mikro) = match szoveg.find(tort_jel) {
        Some(pos) => {
            let tort = &szoveg[pos + 1..];
            if tort.is_empty() || !tort.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let ertekes = &tort[..tort.len().min(6)];
            let mikro = format!("{ertekes:0<6}").parse().ok()?;
            (&szoveg[..pos], mikro)
        }
        None => (szoveg, 0),
    };
    let (ora, perc, mp) = if alap.contains(':') {
        let (o, r) = szam_szelet(alap, 2)?;
        let (p, r) = szam_szelet(r.strip_prefix(':')?, 2)?;
        let m = if r.is_empty() {
            0
        } else {
            let (m, vege) = szam_szelet(r.strip_prefix(':')?, 2)?;
            if !vege.is_empty() {
                return None;
            }
            m
        };
        (o, p, m)
    } else {
        let (o, r) = szam_szelet(alap, 2)?;
        let (p, r) = if r.is_empty() {
            (0, "")
        } else {
            szam_szelet(r, 2)?
        };
        let m = if r.is_empty() {
            0
        } else {
            let (m, vege) = szam_szelet(r, 2)?;
            if !vege.is_empty() {
                return None;
            }
            m
        };
        (o, p, m)
    };
    (ora < 24 && perc < 60 && mp < 60).then_some((ora as u8, perc as u8, mp as u8, mikro))
}

/// A kép ini-beli szerkesztése: nyers `filters=` lánc, `crop=` kulcs,
/// forgatás negyedfordulatokban, tükrözés és bekapcsolt felirat. A PicasaPy ezeket az
/// indexből kapja elemenként, a `crop=` kulcsot az ini-ből olvassa; itt az
/// ini az egyetlen forrás, mert a hívó még nem ad át mezőket.
struct Szerkesztes {
    lanc: String,
    crop: Option<String>,
    forgatas: u32,
    tukrozes: u8,
    feliratok: Vec<SzovegBlokk>,
    /// Az ini `caption=` és `keywords=` értéke, a célmappa ini-jébe kerül (#738).
    felirat: Option<String>,
    kulcsszavak: Option<String>,
}

/// A forrásmappa ini-jéből olvas; hiányzó ini nem szerkeszt. Olvashatatlan
/// ini-nél a kép hibás lesz, mert a szerkesztések nélkül kiírt másolat
/// némán mást adna, mint amit a felhasználó lát.
fn szerkesztes(forras: &Path) -> Result<Szerkesztes, String> {
    let ures = Szerkesztes {
        lanc: String::new(),
        crop: None,
        forgatas: 0,
        tukrozes: 0,
        feliratok: Vec::new(),
        felirat: None,
        kulcsszavak: None,
    };
    let (Some(mappa), Some(nev_os)) = (forras.parent(), forras.file_name()) else {
        return Ok(ures);
    };
    let ini_ut = [".picasa.ini", "Picasa.ini"]
        .iter()
        .map(|n| mappa.join(n))
        .find(|ut| ut.exists());
    let Some(ini_ut) = ini_ut else {
        return Ok(ures);
    };
    let dokumentum = std::fs::read(&ini_ut)
        .map_err(|e| e.to_string())
        .and_then(|bajtok| IniDocument::parse(&bajtok).map_err(|e| e.to_string()))
        .map_err(|e| {
            format!(
                "a kép szerkesztései nem olvashatók ({}): {e}",
                ini_ut.display()
            )
        })?;
    let szakasz = match nev_os.to_str() {
        Some(nev) => dokumentum.section(nev),
        None => nem_utf8_szakasz(&dokumentum, nev_os),
    };
    let Some(szakasz) = szakasz else {
        return Ok(ures);
    };
    let mezok = photo_fields(&dokumentum, szakasz.name());
    Ok(Szerkesztes {
        lanc: mezok.filters.unwrap_or_default().to_owned(),
        crop: szakasz.get("crop").map(str::to_owned),
        forgatas: mezok.rotate_steps,
        tukrozes: mezok.flip_flags,
        feliratok: bekapcsolt_feliratok(szakasz.get("text"), szakasz.get("textactive")),
        felirat: szakasz.get("caption").map(str::to_owned),
        kulcsszavak: szakasz.get("keywords").map(str::to_owned),
    })
}

/// A `text=` blokkjai, ha a felirat nincs kikapcsolva (`textactive=0`); az üres tartalmúak nem.
fn bekapcsolt_feliratok(text: Option<&str>, textactive: Option<&str>) -> Vec<SzovegBlokk> {
    match text.map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(blokkok)) if aktiv_ertelmezese(textactive) => blokkok
            .into_iter()
            .filter(|b| !b.tartalom.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn nem_utf8_szakasz<'a>(
    dokumentum: &'a IniDocument,
    nev_os: &std::ffi::OsStr,
) -> Option<pr_ini::IniSection<'a>> {
    let lossy = nev_os.to_string_lossy();
    #[cfg(unix)]
    let latin1_buf: String = {
        use std::os::unix::ffi::OsStrExt;
        nev_os.as_bytes().iter().map(|&b| char::from(b)).collect()
    };
    #[cfg(unix)]
    let latin1 = latin1_buf.as_str();
    #[cfg(not(unix))]
    let latin1 = lossy.as_ref();

    let jeloltek: [&str; 2] = match dokumentum.encoding() {
        Encoding::Latin1 => [latin1, lossy.as_ref()],
        Encoding::Utf8 => [lossy.as_ref(), latin1],
    };
    let talalat = jeloltek.into_iter().find_map(|nev| dokumentum.section(nev));
    talalat
}

/// A szerkesztések beégetése a PicasaPy `render_photo_pixels` sorrendjében:
/// előbb a `filters=` lánc a `crop=` kulccsal, utána a mentett felirat (mint a
/// szerkesztő előnézetén és a diavetítésben), a tükrözés, végül a negyedfordulat. A dekódolás az
/// EXIF-tájolást alkalmazza. Hibás lánctag kimarad, az export nem áll le.
/// A `szemcsek` számláló a köteg képei között közös CRT-folyamot viszi tovább (#788).
fn renderelt(
    forras: &Path,
    szerkesztes: &Szerkesztes,
    szemcsek: &mut usize,
) -> Result<(RgbImage, bool), String> {
    let kep = pr_thumbs::belyegkep::dekodol_tajolva(forras, u16::MAX)?;
    // a körvonal léptéke a forrásé, nem a vágotté: a szerkesztő is a forrást kicsinyíti
    let hosszabb_el = kep.width().max(kep.height());
    let lepesek = tenyleges_lepesek(&szerkesztes.lanc, szerkesztes.crop.as_deref());
    let (mut kep, vagott) = alkalmaz_vagassal_folyamban_jelzessel(&lepesek, &kep, 1.0, szemcsek);
    if !szerkesztes.feliratok.is_empty() {
        let leptek = (hosszabb_el as f32 / SZERKESZTO_ELONEZET_EL as f32).max(1.0);
        let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
        kep = felirat_rajzolas_betukkel(&kep, &szerkesztes.feliratok, leptek, &feloldo);
    }
    if szerkesztes.tukrozes & 1 != 0 {
        imageops::flip_horizontal_in_place(&mut kep);
    }
    if szerkesztes.tukrozes & 2 != 0 {
        imageops::flip_vertical_in_place(&mut kep);
    }
    Ok((
        match szerkesztes.forgatas % 4 {
            1 => imageops::rotate90(&kep),
            2 => imageops::rotate180(&kep),
            3 => imageops::rotate270(&kep),
            _ => kep,
        },
        vagott,
    ))
}

/// Területátlagolásos kicsinyítés (cv2 `INTER_AREA`): területarányos átlag, nem egész arányra is.
fn terulet_atmeretez(kep: &RgbImage, uj_szel: u32, uj_mag: u32) -> RgbImage {
    let (szel, mag) = kep.dimensions();
    let ax = f64::from(szel) / f64::from(uj_szel);
    let ay = f64::from(mag) / f64::from(uj_mag);
    RgbImage::from_fn(uj_szel, uj_mag, |dx, dy| {
        let (x0, x1) = (f64::from(dx) * ax, f64::from(dx + 1) * ax);
        let (y0, y1) = (f64::from(dy) * ay, f64::from(dy + 1) * ay);
        let mut osszeg = [0.0; 3];
        for y in (y0 as u32)..((y1.ceil() as u32).min(mag)) {
            let wy = y1.min(f64::from(y + 1)) - y0.max(f64::from(y));
            for x in (x0 as u32)..((x1.ceil() as u32).min(szel)) {
                let suly = wy * (x1.min(f64::from(x + 1)) - x0.max(f64::from(x)));
                for (c, ertek) in kep.get_pixel(x, y).0.iter().enumerate() {
                    osszeg[c] += f64::from(*ertek) * suly;
                }
            }
        }
        image::Rgb(osszeg.map(|v| (v / (ax * ay)).round() as u8))
    })
}

/// A szabványos táblák soronként, a kódoló méretezése előtt.
pub(super) const ALAP_TABLAK: [[u8; 64]; 2] = [
    [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69,
        56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81,
        104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ],
    [
        17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99,
        99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    ],
];
/// A tábla helyei átlós sorrendben, ahogy a fájlban állnak.
pub(super) const ATLOS: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20,
    13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59,
    52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// A forrás tábláiból visszafejtett minőség. A kódoló a szabványos
/// táblákat méretezi, ezért szabványos forrásnál a kimenet táblái
/// pontosan a forrás táblái lesznek, ahogy a PicasaPy exportjában. Egyedi
/// táblánál a legközelebbi minőség áll elő. Nem JPEG vagy olvashatatlan
/// forrásnál nincs érték, a hívó visszaesik.
#[cfg(test)]
fn forras_minoseg(forras: &Path) -> Option<u8> {
    let bajtok = std::fs::read(forras).ok()?;
    let tablak = jpeg_tablak(&bajtok)?;
    let tav = |minoseg: u32| {
        let mertek = if minoseg < 50 {
            5000 / minoseg
        } else {
            200 - minoseg * 2
        };
        tablak
            .iter()
            .enumerate()
            .filter_map(|(sorszam, tabla)| tabla.as_ref().map(|t| (sorszam, t)))
            .flat_map(|(sorszam, tabla)| {
                tabla.iter().enumerate().map(move |(hely, ertek)| {
                    let alap = u32::from(ALAP_TABLAK[sorszam][ATLOS[hely]]);
                    let vart = ((alap * mertek + 50) / 100).clamp(1, 255);
                    vart.abs_diff(u32::from(*ertek))
                })
            })
            .sum::<u32>()
    };
    (1..=100)
        .min_by_key(|minoseg| tav(*minoseg))
        .map(|m| m as u8)
}

/// A JPEG első két táblája átlós sorrendben, ahogy a fájlban állnak.
/// Csak a fejlécet járja be, a kép adatait nem.
#[cfg(test)]
fn jpeg_tablak(bajtok: &[u8]) -> Option<[Option<[u8; 64]>; 2]> {
    if bajtok.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut tablak: [Option<[u8; 64]>; 2] = [None, None];
    let mut hely = 2;
    loop {
        if *bajtok.get(hely)? != 0xFF {
            return None;
        }
        let jel = *bajtok.get(hely + 1)?;
        if jel == 0xDA || jel == 0xD9 {
            break;
        }
        let hossz = usize::from(u16::from_be_bytes([
            *bajtok.get(hely + 2)?,
            *bajtok.get(hely + 3)?,
        ]));
        if hossz < 2 || hely + 2 + hossz > bajtok.len() {
            return None;
        }
        if jel == 0xDB {
            let mut belul = hely + 4;
            while belul < hely + 2 + hossz {
                let fej = *bajtok.get(belul)?;
                if fej >> 4 != 0 {
                    return None;
                }
                let tabla: [u8; 64] = bajtok.get(belul + 1..belul + 65)?.try_into().ok()?;
                if let Some(helye) = tablak.get_mut(usize::from(fej & 0x0F)) {
                    *helye = Some(tabla);
                }
                belul += 65;
            }
        }
        hely += 2 + hossz;
    }
    tablak[0].map(|_| tablak)
}

/// A kódolt JPEG a forrás fényképezőgép-adataival, 1-es tájolással és ICC-színprofiljával
/// (az importálás kicsinyített másolatához, #777).
pub(crate) fn metaadat_atvitele(forras: &Path, kodolt: Vec<u8>) -> Vec<u8> {
    metaadat::atvisz_icc(forras, kodolt)
}

/// Írás ütközésmentes ideiglenes fájlon át (`create_new`), kemény hivatkozással véglegesítve.
fn atomikusan(cel: &Path, f: impl FnOnce(&mut File) -> Result<(), String>) -> Result<(), String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let mappa = cel.parent().unwrap_or_else(|| Path::new("."));
    let (ideiglenes, mut fajl) = loop {
        let nev = format!(".pr-export-{}.tmp", N.fetch_add(1, Ordering::Relaxed));
        match File::create_new(mappa.join(&nev)) {
            Ok(fajl) => break (mappa.join(nev), fajl),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    };
    let eredmeny = f(&mut fajl).and_then(|()| {
        drop(fajl);
        std::fs::hard_link(&ideiglenes, cel).map_err(|e| e.to_string())
    });
    let _ = std::fs::remove_file(&ideiglenes);
    eredmeny
}

fn masol(forras: &Path, cel: &Path) -> Result<(), String> {
    let mut olvaso = File::open(forras).map_err(|e| e.to_string())?;
    let ido = olvaso.metadata().and_then(|a| a.modified()).ok();
    atomikusan(cel, |fajl| {
        std::io::copy(&mut olvaso, fajl).map_err(|e| e.to_string())?;
        let _ = ido.map(|ido| fajl.set_modified(ido));
        Ok(())
    })
}

#[cfg(test)]
#[path = "exportalas_felirat_tesztek.rs"]
mod felirat_tesztek;
#[cfg(test)]
#[path = "exportalas_lanc_tesztek.rs"]
mod lanc_tesztek;
#[cfg(test)]
#[path = "exportalas_minoseg_tesztek.rs"]
mod minoseg_tesztek;
#[cfg(test)]
#[path = "exportalas_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "exportalas_ini_tesztek.rs"]
mod maradek_738_ini;
#[cfg(test)]
#[path = "exportalas_787_tesztek.rs"]
mod tesztek_787;
#[cfg(test)]
#[path = "exportalas_urites_tesztek.rs"]
mod urites_tesztek;
