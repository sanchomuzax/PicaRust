//! A "Mentés" magja (#872): a szerkesztés az eredeti képfájlba kerül, az eredeti előtte a
//! `.picasaoriginals` mappába. Mérce a PicasaPy `edit/save_operations.py`, `edit/save_storage.py`
//! és `app/save_error_kind.py` modulja, a feliratnál a `paritas-folyamat-7327.md` `job-910`.
//!
//! A sorrend a biztonság: (1) másolat a `.picasaoriginals`-ba, visszaolvasva bájtra egyező,
//! (2) a kész kép átmeneti fájlba, lemezre ürítve, (3) az eredetik ini-je, (4) csere
//! átnevezéssel, (5) a mappa ini-je. Bármelyik lépés hibájánál a kép és a szerkesztés a mentés
//! előtti.
//!
//! Eltérés a PicasaPy-tól: a `rotate=` és `flipped=` kulcs a mentés után kikerül a mappa
//! ini-jéből (a PicasaPy bent hagyja, és a kép kétszer fordul el), a forrás EXIF, IPTC, XMP
//! és ICC adatai megmaradnak, a ráégetett felirat pedig az eredeti Picasa szerint költözik át.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use image::RgbImage;
use pr_ini::iras::{betolt_vagy_ures, dokumentum_frissit, visszaallit};
use pr_ini::mezok::photo_fields;
use pr_ini::IniDocument;
use pr_render::lanc::ertelmez_kihagyva;
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_render::vagas::tenyleges_lepesek_kihagyva;

const EREDETIK: &str = ".picasaoriginals";
const REGI_EREDETIK: &str = "Originals";
const PILLANATKEPEK: &str = ".picasapy-snapshots";
/// A PicasaPy `_replace_temp` értékei: zárolt célnál (Windows: vírusirtó, indexelő) a csere
/// ennyiszer próbálkozik újra, egyre hosszabb várakozással.
const ZAR_UJRA: u32 = 8;
const ZAR_KESLELTETES: Duration = Duration::from_millis(50);
const SZERKESZTES_VALTOZOTT: &str = "a kép vagy a szerkesztése mentés közben változott";

/// A sikertelen mentés oka a PicasaPy `save_error_kind.py` ágai szerint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hiba {
    /// Lemezhiba a hibakóddal: 11 hozzáférés, 10 hiányzó fájl, 12 megtelt meghajtó, 2 egyéb.
    Lemez(u8),
    /// A kép nem dekódolható, vagy a formátuma nem írható.
    Formatum,
    /// Visszaállításkor a képnek nincs megőrzött eredetije (#873).
    NincsEredeti,
    /// Nincs visszavonható mentés (#873).
    NincsMentes,
    /// A régi helyű pillanatkép gazdája nem dönthető el; a teljes üzenet (#873).
    Ketertelmu(String),
    /// A hibaági visszaírás is elbukott, az állapot eltér; a teljes üzenet (#873).
    Elter(String),
}

impl From<io::Error> for Hiba {
    fn from(hiba: io::Error) -> Self {
        let windows_kod = hiba.raw_os_error().filter(|_| cfg!(windows));
        Self::Lemez(match (windows_kod, hiba.kind()) {
            (Some(39), _) => 12,
            (Some(32), _)
            | (_, io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem) => 11,
            (_, io::ErrorKind::NotFound) => 10,
            _ => 2,
        })
    }
}

/// A mentés próbapontjai: a próbák itt adnak mesterséges hibát, vagy rontják el a fájlt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pont {
    /// A biztonsági másolat kész, a visszaolvasása előtt.
    Masolat,
    /// Az átmeneti képfájl kész.
    Atmeneti,
    /// A kép lecserélve, a mappa ini-je még a régi.
    Csere,
    /// Visszaállításkor és visszavonáskor: a mappa ini-je átírva, az eredetiké még a régi.
    Ini,
    /// Egy cserélő átnevezés előtt (a képcsere és a visszaírás is).
    Atnevezes,
    /// Az állapotfájl cserélő átnevezése előtt.
    AllapotAtnevezes,
    /// A nem átírható állapotfájl törlése előtt.
    AllapotTorles,
}

/// A kép mentendő szerkesztése a mappa ini-jéből.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Terv {
    lanc: String,
    crop: Option<String>,
    forgatas: u32,
    tukrozes: u8,
    text: Option<String>,
    textactive: Option<String>,
}

impl Terv {
    fn ini_bol(dok: &IniDocument, nev: &str) -> Self {
        let mezok = photo_fields(dok, nev);
        let kulcs = |k: &str| dok.section(nev).and_then(|s| s.get(k)).map(str::to_owned);
        Self {
            lanc: mezok.filters.unwrap_or_default().to_owned(),
            crop: kulcs("crop"),
            forgatas: mezok.rotate_steps,
            tukrozes: mezok.flip_flags,
            text: kulcs("text"),
            textactive: kulcs("textactive"),
        }
    }

    /// A képre égetendő feliratblokkok.
    fn feliratok(&self) -> Vec<SzovegBlokk> {
        crate::exportalas::bekapcsolt_feliratok(self.text.as_deref(), self.textactive.as_deref())
    }

    /// Van-e még a képre nem írt szerkesztés: a lánc, a felirat, a forgatás és a tükrözés
    /// számít; a magányos `retouch=1;` a már elmentett retus jelölője.
    fn mentendo(&self) -> bool {
        self.menu_mentendo()
            || !self.feliratok().is_empty()
            || !self.forgatas.is_multiple_of(4)
            || self.tukrozes != 0
    }

    /// Van-e még a láncban kiírandó `filters=` lépés (a Fájl ▸ Mentés és a Ctrl+S csak
    /// ezt nézi, a PicasaPy `MainLibrarySelectionState.qml` szerint; #872).
    fn menu_mentendo(&self) -> bool {
        !matches!(self.lanc.as_str(), "" | "retouch=1;")
    }
}

/// A kép állása: előbb a vízszintes tükrözés, utána `negyed` negyedfordulat. A tükrözés és a
/// forgatás bármely sorozata felírható így.
#[derive(Default, Clone, Copy)]
struct Allas {
    tukor: bool,
    negyed: u32,
}

impl Allas {
    /// A `flipped=` jelzőbitek és a `rotate=` lépésszám, a rajzoló sorrendjében.
    fn ini_bol(tukrozes: u8, forgatas: u32) -> Self {
        // a függőleges tükrözés vízszintes tükrözés és félfordulat
        let (tukor, negyed) = match tukrozes & 3 {
            1 => (true, 0),
            2 => (true, 2),
            3 => (false, 2),
            _ => (false, 0),
        };
        Self {
            tukor,
            negyed: (negyed + forgatas % 4) % 4,
        }
    }

    /// Előbb `self`, utána `masik`; a tükrözés a korábbi forgatás irányát megfordítja.
    fn utana(self, masik: Self) -> Self {
        let elozo = if masik.tukor {
            4 - self.negyed
        } else {
            self.negyed
        };
        Self {
            tukor: self.tukor != masik.tukor,
            negyed: (masik.negyed + elozo) % 4,
        }
    }

    /// Az ini alakja (`flipped`, `rotate`); a nulla azt jelenti, hogy a kulcs nem kell.
    fn ini_be(self) -> (u8, u32) {
        match (self.tukor, self.negyed) {
            (false, negyed) => (0, negyed),
            (true, 2) => (2, 0),
            (true, negyed) => (1, negyed),
        }
    }
}

fn mappa_es_nev(ut: &Path) -> Option<(&Path, &str)> {
    let mappa = ut.parent().filter(|m| !m.as_os_str().is_empty());
    let nev = ut.file_name().and_then(OsStr::to_str)?;
    Some((mappa.unwrap_or_else(|| Path::new(".")), nev))
}

fn szurt_mentendok(utak: &[PathBuf], feltetel: fn(&Terv) -> bool) -> Vec<PathBuf> {
    let mut inik: Vec<(PathBuf, Option<IniDocument>)> = Vec::new();
    utak.iter()
        .filter(|ut| {
            pr_scan::fajltipusok::media_fajta(ut) != Some(pr_scan::fajltipusok::Fajta::Video)
        })
        .filter(|ut| {
            let Some((mappa, nev)) = mappa_es_nev(ut) else {
                return false;
            };
            let hely = inik
                .iter()
                .position(|(m, _)| m == mappa)
                .unwrap_or_else(|| {
                    let dok = betolt_vagy_ures(&mappa.join(".picasa.ini")).ok();
                    inik.push((mappa.to_path_buf(), dok));
                    inik.len() - 1
                });
            inik[hely]
                .1
                .as_ref()
                .is_none_or(|dok| feltetel(&Terv::ini_bol(dok, nev)))
        })
        .cloned()
        .collect()
}

/// A mentendő szerkesztésű képek a megadott sorrendben (videó soha). Olvashatatlan ini-nél a
/// kép bent marad, hogy a mentés hibát jelezzen, ne maradjon néma.
pub(crate) fn mentendok(utak: &[PathBuf]) -> Vec<PathBuf> {
    szurt_mentendok(utak, Terv::mentendo)
}

/// Van-e olyan kép a célok között, amelynél a Fájl ▸ Mentés és a Ctrl+S aktív (#872).
pub(crate) fn menu_mentendok(utak: &[PathBuf]) -> bool {
    !szurt_mentendok(utak, Terv::menu_mentendo).is_empty()
}

/// A lánc azon lépéseinek nevei, amelyeket a program nem tud kirajzolni. Az ismeretlen vagy
/// hibás elemek csak önmagukban maradnak ki, a lánc további részét nem vágják el (#872).
pub(crate) fn nem_kirajzolhato(lanc: &str) -> Vec<String> {
    let proba = RgbImage::new(64, 64);
    let ismert = pr_render::ismert_effektek();
    let mut nevek: Vec<String> = lanc
        .split(';')
        .filter(|tag| !tag.is_empty())
        .filter(|tag| {
            let nev = tag.split('=').next().unwrap_or_default();
            if ertelmez_kihagyva(tag).is_empty() {
                return true;
            }
            !matches!(
                nev,
                "retouch" | "redeye" | "crop64" | "moviestart" | "movieend"
            ) && !ismert.contains(&nev)
                && pr_render::alkalmaz_szigoruan(&format!("{tag};"), &proba).is_err()
        })
        .map(|tag| tag.split('=').next().unwrap_or_default().to_lowercase())
        .collect();
    nevek.sort();
    nevek.dedup();
    nevek
}

/// A megadott képek kirajzolhatatlan lépései együtt, rendezve.
pub(crate) fn kirajzolhatatlanok(utak: &[PathBuf]) -> Vec<String> {
    let mut nevek: Vec<String> = utak
        .iter()
        .filter_map(|ut| mappa_es_nev(ut))
        .filter_map(|(mappa, nev)| {
            let dok = betolt_vagy_ures(&mappa.join(".picasa.ini")).ok()?;
            Some(nem_kirajzolhato(&Terv::ini_bol(&dok, nev).lanc))
        })
        .flatten()
        .collect();
    nevek.sort();
    nevek.dedup();
    nevek
}

/// A mentendő képpontok: a másolat-mentés és az export közös rajzolásával (#814), a tervben
/// beolvasott szerkesztéssel.
fn kesz_kep(ut: &Path, terv: &Terv) -> Result<RgbImage, Hiba> {
    let szerkesztes = super::MentendoSzerkesztes {
        lanc: terv.lanc.clone(),
        crop: terv.crop.clone(),
        forgatas: terv.forgatas,
        tukrozes: terv.tukrozes,
        feliratok: terv.feliratok(),
    };
    super::renderelt_szerkesztessel(ut, &szerkesztes).map_err(|_| Hiba::Formatum)
}

/// A `moddate` alakja: kis-endián FILETIME 16 kisbetűs hexajegyen.
pub(crate) fn moddate(ido: SystemTime) -> String {
    const UNIX_ELTOLAS: u128 = 116_444_736_000_000_000;
    let ns = ido.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let filetime = u64::try_from(ns / 100 + UNIX_ELTOLAS).unwrap_or(u64::MAX);
    filetime
        .to_le_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A mentés közben létrehozottak, hogy hibánál eltűnjenek.
#[derive(Default)]
struct Nyom {
    atmeneti: Option<PathBuf>,
    fajlok: Vec<PathBuf>,
    mappak: Vec<PathBuf>,
    ini: Option<(PathBuf, Option<Vec<u8>>)>,
}

impl Nyom {
    fn mappat_letrehoz(&mut self, mappa: &Path) -> io::Result<()> {
        if !mappa.exists() {
            fs::create_dir(mappa)?;
            self.mappak.push(mappa.to_path_buf());
        }
        Ok(())
    }

    /// Hibánál az átmeneti fájl törlődik, az eredetik ini-je visszaáll. A most készült
    /// másolatok csak akkor törölhetők, ha a `ut` kép visszaolvasva bájtra az eredeti
    /// (PicasaPy `save_storage.py`): különben ezek az egyetlen ép példányok.
    fn visszavon(self, ut: &Path, eredeti: &[u8]) {
        if let Some(atmeneti) = self.atmeneti {
            drop(fs::remove_file(atmeneti));
        }
        if let Some((ini, elotte)) = self.ini {
            drop(visszaallit(&ini, elotte.as_deref()));
        }
        if !fs::read(ut).is_ok_and(|bajtok| bajtok == eredeti) {
            return;
        }
        for fajl in self.fajlok {
            drop(fs::remove_file(fajl));
        }
        // a belső mappa előbb; nem üres mappa megmarad
        for mappa in self.mappak.iter().rev() {
            drop(fs::remove_dir(mappa));
        }
    }
}

fn atmeneti_ut(cel: &Path) -> PathBuf {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let nev = cel.file_name().unwrap_or_default().to_string_lossy();
    let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
    cel.with_file_name(format!(".{nev}.mentes-{}-{sorszam}", std::process::id()))
}

/// Új fájl a megadott jogokkal és idővel, lemezre ürítve.
fn uj_fajlba(
    cel: &Path,
    bajtok: &[u8],
    jogok: Option<fs::Permissions>,
    ido: Option<SystemTime>,
) -> io::Result<()> {
    let mut fajl = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(cel)?;
    fajl.write_all(bajtok)?;
    if let Some(ido) = ido {
        fajl.set_modified(ido)?;
    }
    if let Some(jogok) = jogok {
        fajl.set_permissions(jogok)?;
    }
    fajl.sync_all()
}

/// Meglévőt soha nem felülíró, félkész fájlt soha nem hagyó létrehozás: a csonka biztonsági
/// másolatot a következő mentés eredetinek hinné.
fn atomikusan_uj(
    cel: &Path,
    bajtok: &[u8],
    jogok: Option<fs::Permissions>,
    ido: Option<SystemTime>,
) -> io::Result<()> {
    let atmeneti = atmeneti_ut(cel);
    let eredmeny = uj_fajlba(&atmeneti, bajtok, jogok, ido).and_then(|()| {
        match fs::hard_link(&atmeneti, cel) {
            // hard link nélküli fájlrendszer
            Err(hiba) if hiba.kind() != io::ErrorKind::AlreadyExists && !cel.exists() => {
                fs::rename(&atmeneti, cel)
            }
            egyeb => egyeb,
        }
    });
    drop(fs::remove_file(&atmeneti));
    eredmeny
}

/// A legelső eredeti: a meglévő másolat marad; új másolat csak visszaolvasva egyezően jó.
fn eredetit_eltesz(
    mappa: &Path,
    nev: &str,
    eredeti: &[u8],
    adatok: &fs::Metadata,
    nyom: &mut Nyom,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<(PathBuf, bool)> {
    let meglevo = [REGI_EREDETIK, EREDETIK]
        .iter()
        .map(|m| mappa.join(m).join(nev))
        .find(|ut| ut.is_file());
    if let Some(ut) = meglevo {
        return Ok((ut, false));
    }
    let cel = mappa.join(EREDETIK).join(nev);
    nyom.mappat_letrehoz(&mappa.join(EREDETIK))?;
    let ido = adatok.modified()?;
    atomikusan_uj(&cel, eredeti, Some(adatok.permissions()), Some(ido))?;
    nyom.fajlok.push(cel.clone());
    pont(Pont::Masolat)?;
    if fs::read(&cel)? != eredeti {
        return Err(io::Error::other(
            "a biztonsági másolat nem egyezik az eredetivel",
        ));
    }
    Ok((cel, true))
}

/// Mentésenként sorszámozott pillanatkép a mentés előtti bájtokról (PicasaPy `undo_save`).
fn pillanatkepet_ir(
    mappa: &Path,
    nev: &str,
    bajtok: &[u8],
    adatok: &fs::Metadata,
    nyom: &mut Nyom,
) -> io::Result<PathBuf> {
    let ut = Path::new(nev);
    let to = ut.file_stem().unwrap_or_default().to_string_lossy();
    let kit = ut
        .extension()
        .map(|k| format!(".{}", k.to_string_lossy()))
        .unwrap_or_default();
    let eloke = format!("{to}.");
    let cel_mappa = mappa.join(EREDETIK).join(PILLANATKEPEK);
    nyom.mappat_letrehoz(&mappa.join(EREDETIK))?;
    nyom.mappat_letrehoz(&cel_mappa)?;
    let mut sorszam: u32 = fs::read_dir(&cel_mappa)?
        .filter_map(Result::ok)
        .filter_map(|b| {
            let fajl = b.file_name();
            let kozep = fajl.to_str()?.strip_prefix(&eloke)?.strip_suffix(&kit)?;
            kozep.parse().ok()
        })
        .max()
        .unwrap_or(0);
    let cel = loop {
        sorszam = sorszam.saturating_add(1);
        let fajl = format!("{to}.{sorszam}{kit}");
        let foglalt = [EREDETIK, REGI_EREDETIK]
            .iter()
            .any(|m| mappa.join(m).join(&fajl).exists());
        if !foglalt && !cel_mappa.join(&fajl).exists() {
            break cel_mappa.join(fajl);
        }
    };
    atomikusan_uj(
        &cel,
        bajtok,
        Some(adatok.permissions()),
        adatok.modified().ok(),
    )?;
    nyom.fajlok.push(cel.clone());
    Ok(cel)
}

/// Mi legyen az eredetik ini-jének feliratsoraival.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FeliratSorsa {
    /// Ez a mentés égette rá a feliratot: a sorai az övéi.
    Beir,
    /// A korábbi mentés sorai maradnak, a visszavonás az állapotból tudja, kié.
    Marad,
    /// Gazdátlan sorok: a visszavonás tévesen visszaírná őket.
    Torol,
}

impl FeliratSorsa {
    fn valaszt(feliratos: bool, uj_masolat: bool) -> Self {
        match (feliratos, uj_masolat) {
            (true, _) => Self::Beir,
            (false, true) => Self::Torol,
            (false, false) => Self::Marad,
        }
    }
}

/// Az eredetik ini-je: a lánc, a mentés előtti idő, a képre került felirat, és az eredeti meg
/// a mostani kép közti összesített forgatás és tükrözés (erre épül a Visszaállítás, #873).
fn eredeti_inibe(
    cel: &Path,
    nev: &str,
    terv: &Terv,
    felirat: FeliratSorsa,
    modositva: SystemTime,
    uj_masolat: bool,
) -> io::Result<()> {
    let ido = moddate(modositva);
    let mostani = Allas::ini_bol(terv.tukrozes, terv.forgatas);
    dokumentum_frissit(cel, false, |dok| {
        // friss másolatnál nincs előzmény, egy ott maradt bejegyzés elavult
        let elozo = if uj_masolat {
            Allas::default()
        } else {
            let mezok = photo_fields(dok, nev);
            Allas::ini_bol(mezok.flip_flags, mezok.rotate_steps)
        };
        let (tukrozes, forgatas) = elozo.utana(mostani).ini_be();
        let mut uj = if terv.lanc.is_empty() {
            dok.kulcs_torolve(nev, "filters")?
        } else {
            dok.ertek_beallitva(nev, "filters", &terv.lanc)?
        };
        uj = uj.ertek_beallitva(nev, "moddate", &ido)?;
        for (kulcs, ertek) in [("text", &terv.text), ("textactive", &terv.textactive)] {
            uj = match (felirat, ertek) {
                (FeliratSorsa::Marad, _) => uj,
                (FeliratSorsa::Beir, Some(ertek)) => uj.ertek_beallitva(nev, kulcs, ertek)?,
                (FeliratSorsa::Beir | FeliratSorsa::Torol, _) => uj.kulcs_torolve(nev, kulcs)?,
            };
        }
        uj = if forgatas == 0 {
            uj.kulcs_torolve(nev, "rotate")?
        } else {
            uj.ertek_beallitva(nev, "rotate", &format!("rotate({forgatas})"))?
        };
        if tukrozes == 0 {
            uj.kulcs_torolve(nev, "flipped")
        } else {
            uj.ertek_beallitva(nev, "flipped", &format!("flipped({tukrozes})"))
        }
    })
    .map(drop)
}

/// A mappa ini-je a mentés után; a többi sor bájtra megmarad. Ha a kép szerkesztése közben
/// más lett, mint amit beégettünk, az ini nem változik, és a mentés hibás.
fn fo_inibe(cel: &Path, nev: &str, terv: &Terv, feliratos: bool) -> io::Result<()> {
    let hash = crate::szerkeszto::aktualis_backuphash()?;
    // a retus helyét a PicasaPy egy paraméter nélküli jelölővel tartja meg
    let retus = terv.lanc.split(';').any(|t| t.starts_with("retouch="));
    let mut torlendok = vec!["redo", "rotate", "flipped"];
    if feliratos {
        torlendok.extend(["text", "textactive"]);
    }
    let mut valtozott = false;
    dokumentum_frissit(cel, true, |dok| {
        valtozott = Terv::ini_bol(dok, nev) != *terv;
        if valtozott {
            return Ok(dok.clone());
        }
        // a backuphash kerül be előbb: a szakasz így nem ürül ki, és a helyén marad
        let mut uj = dok.ertek_beallitva(nev, "backuphash", &hash)?;
        uj = if retus {
            uj.ertek_beallitva(nev, "filters", "retouch=1;")?
        } else {
            uj.kulcs_torolve(nev, "filters")?
        };
        for kulcs in &torlendok {
            uj = uj.kulcs_torolve(nev, kulcs)?;
        }
        Ok(uj)
    })?;
    if valtozott {
        return Err(io::Error::other(SZERKESZTES_VALTOZOTT));
    }
    Ok(())
}

/// Foglalt-e a cél egy másik program miatt; a 32-es a Windows megosztási ütközése.
fn zarolt(hiba: &io::Error) -> bool {
    hiba.kind() == io::ErrorKind::PermissionDenied
        || (cfg!(windows) && hiba.raw_os_error() == Some(32))
}

/// A cserélő átnevezés; zárolt célnál többször próbálkozik.
fn lecserel(atmeneti: &Path, cel: &Path, pont: &dyn Fn(Pont) -> io::Result<()>) -> io::Result<()> {
    let mut proba = 0;
    loop {
        match pont(Pont::Atnevezes).and_then(|()| fs::rename(atmeneti, cel)) {
            Err(hiba) if zarolt(&hiba) && proba < ZAR_UJRA => {
                proba += 1;
                std::thread::sleep(ZAR_KESLELTETES * proba);
            }
            egyeb => return egyeb,
        }
    }
}

/// A kép visszaírása az eredeti bájtokkal, átnevezéssel.
fn visszateszi(
    ut: &Path,
    eredeti: &[u8],
    adatok: &fs::Metadata,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<()> {
    let atmeneti = atmeneti_ut(ut);
    let jogok = Some(adatok.permissions());
    let eredmeny = uj_fajlba(&atmeneti, eredeti, jogok, adatok.modified().ok())
        .and_then(|()| lecserel(&atmeneti, ut, pont));
    if eredmeny.is_err() {
        drop(fs::remove_file(&atmeneti));
    }
    eredmeny
}

/// Egy kép mentése a saját helyére.
pub(crate) fn kep_mentese(ut: &Path) -> Result<(), Hiba> {
    kep_mentese_pontokkal(ut, &|_pont| {
        #[cfg(test)]
        kapu::varj(ut, _pont);
        Ok(())
    })
}

pub(crate) fn kep_mentese_pontokkal(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), Hiba> {
    let (mappa, nev) = mappa_es_nev(ut).ok_or(Hiba::Lemez(2))?;
    let eredeti = fs::read(ut)?;
    let adatok = fs::metadata(ut)?;
    let modositva = adatok.modified()?;
    let fo_ini = mappa.join(".picasa.ini");
    let fo_dokumentum = betolt_vagy_ures(&fo_ini)?;
    let terv = Terv::ini_bol(&fo_dokumentum, nev);
    let feliratos = !terv.feliratok().is_empty();
    let kep = kesz_kep(ut, &terv)?;
    let vagott = tenyleges_lepesek_kihagyva(&terv.lanc, terv.crop.as_deref())
        .iter()
        .any(|lepes| lepes.nev == "crop64");
    let kodolt = super::kodolt(ut, &kep).map_err(|_| Hiba::Formatum)?;
    let kodolt = crate::exportalas::metaadat::atvisz_mentesnel(ut, kodolt, vagott);

    // a root az írásvédett mappába is írna, a Windows mappajelzője viszont nem tilt
    if cfg!(unix) && fs::metadata(mappa)?.permissions().readonly() {
        return Err(Hiba::Lemez(11));
    }
    if adatok.permissions().readonly() {
        // a PicasaPy a kész JPEG-et `<név>.jpg` néven az eredeti mellett hagyja
        let kit = ut.extension().and_then(OsStr::to_str).unwrap_or_default();
        if kit.eq_ignore_ascii_case("jpg") || kit.eq_ignore_ascii_case("jpeg") {
            let mellette = ut.with_file_name(format!("{nev}.jpg"));
            drop(atomikusan_uj(&mellette, &kodolt, None, None));
        }
        return Err(Hiba::Lemez(11));
    }

    let mut nyom = Nyom::default();
    let mut iras = || -> io::Result<()> {
        let (masolat, uj_masolat) =
            eredetit_eltesz(mappa, nev, &eredeti, &adatok, &mut nyom, pont)?;
        let eredeti_ini = masolat.with_file_name(".picasa.ini");
        let elotte = match fs::read(&eredeti_ini) {
            Ok(bajtok) => Some(bajtok),
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => None,
            Err(hiba) => return Err(hiba),
        };
        nyom.ini = Some((eredeti_ini.clone(), elotte));
        let pillanatkep = pillanatkepet_ir(mappa, nev, &eredeti, &adatok, &mut nyom)?;
        let adatai = vissza::MentesAdatai {
            kep: ut,
            elotte: &eredeti,
            kiirt: &kodolt,
            feliratos,
            uj_masolat,
        };
        let allapot = vissza::mentes_meta_mentese(
            &pillanatkep,
            nev,
            &fo_dokumentum,
            &eredeti_ini,
            &adatai,
            pont,
        )?;
        let felirat = FeliratSorsa::valaszt(feliratos, uj_masolat);
        if let Some(allapot) = allapot {
            nyom.fajlok.push(allapot);
        }
        let atmeneti = atmeneti_ut(ut);
        nyom.atmeneti = Some(atmeneti.clone());
        uj_fajlba(&atmeneti, &kodolt, Some(adatok.permissions()), None)?;
        pont(Pont::Atmeneti)?;
        eredeti_inibe(&eredeti_ini, nev, &terv, felirat, modositva, uj_masolat)?;
        // közben más nem írt sem a képbe, sem a szerkesztésbe
        if fs::read(ut)? != eredeti || Terv::ini_bol(&betolt_vagy_ures(&fo_ini)?, nev) != terv {
            return Err(io::Error::other(SZERKESZTES_VALTOZOTT));
        }
        lecserel(&atmeneti, ut, pont)?;
        let utana = pont(Pont::Csere).and_then(|()| fo_inibe(&fo_ini, nev, &terv, feliratos));
        if let Err(hiba) = utana {
            if let Err(vissza) = visszateszi(ut, &eredeti, &adatok, pont) {
                // a másolatok az egyetlen ép példányok: semmi nem törölhető
                nyom = Nyom::default();
                return Err(vissza);
            }
            return Err(hiba);
        }
        Ok(())
    };
    let eredmeny = iras();
    if let Err(hiba) = eredmeny {
        nyom.visszavon(ut, &eredeti);
        return Err(hiba.into());
    }
    Ok(())
}

/// Próbakapu: a megadott kép mentése a csere előtt megáll, amíg a próba el nem engedi.
#[cfg(test)]
pub(crate) mod kapu {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use super::Pont;

    static HIBAK: Mutex<Vec<(PathBuf, Pont, usize)>> = Mutex::new(Vec::new());

    /// A `ut` kép következő visszaállítása vagy visszavonása a `pont` ponton elbukik.
    pub(crate) fn hibat_ker(ut: &Path, pont: Pont) {
        hibat_ker_hanyadik(ut, pont, 0);
    }

    /// A `ut` kép `pont` pontján `kihagy` sikeres áthaladás után bukik el.
    pub(crate) fn hibat_ker_hanyadik(ut: &Path, pont: Pont, kihagy: usize) {
        HIBAK
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((ut.to_path_buf(), pont, kihagy));
    }

    pub(super) fn hiba(ut: &Path, pont: Pont) -> std::io::Result<()> {
        let mut hibak = HIBAK.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(hely) = hibak
            .iter()
            .position(|(kert, p, _)| kert == ut && *p == pont)
        else {
            return Ok(());
        };
        if hibak[hely].2 > 0 {
            hibak[hely].2 -= 1;
            return Ok(());
        }
        hibak.remove(hely);
        Err(std::io::Error::other("kért próbahiba"))
    }

    type Kapu = (PathBuf, Sender<()>, Receiver<()>);
    static KAPUK: Mutex<Vec<Kapu>> = Mutex::new(Vec::new());

    /// Kapu a `ut` képre: az első csatorna jelzi, hogy a mentés odaért, a második elengedi.
    pub(crate) fn beallit(ut: &Path) -> (Receiver<()>, Sender<()>) {
        let (odaert_ki, odaert_be) = mpsc::channel();
        let (elenged_ki, elenged_be) = mpsc::channel();
        KAPUK.lock().unwrap_or_else(PoisonError::into_inner).push((
            ut.to_path_buf(),
            odaert_ki,
            elenged_be,
        ));
        (odaert_be, elenged_ki)
    }

    pub(super) fn varj(ut: &Path, pont: Pont) {
        if !matches!(pont, Pont::Atmeneti | Pont::Csere) {
            return;
        }
        let kapu = {
            let mut kapuk = KAPUK.lock().unwrap_or_else(PoisonError::into_inner);
            let hely = kapuk.iter().position(|(kert, ..)| kert == ut);
            hely.map(|hely| kapuk.remove(hely))
        };
        if let Some((_, odaert, elenged)) = kapu {
            let _ = odaert.send(());
            let _ = elenged.recv_timeout(Duration::from_secs(60));
        }
    }
}

#[cfg(test)]
#[path = "mentes_eredeti_tesztek.rs"]
mod tesztek;

#[path = "mentes_eredeti_vissza.rs"]
mod vissza;

pub(crate) use vissza::{
    allapotfajl, allapottal, eredeti_visszaallitasa_reszlettel, kulso_valtozas_tartalekkal,
    tartalek_elfelejtese, tartalek_rogzitese, utolso_mentes_visszavonasa_reszlettel,
    van_mentett_masolat, VisszaHiba,
};
#[cfg(test)]
pub(crate) use vissza::{eredeti_visszaallitasa, kulso_valtozas, utolso_mentes_visszavonasa};
