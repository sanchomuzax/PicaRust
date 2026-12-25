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
use std::time::{SystemTime, UNIX_EPOCH};

use image::{imageops, RgbImage};
use pr_ini::iras::{betolt_vagy_ures, dokumentum_frissit, visszaallit};
use pr_ini::mezok::photo_fields;
use pr_ini::IniDocument;
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_render::szoveg_rajz::felirat_rajzolas_betukkel;
use pr_render::vagas::{alkalmaz_vagassal, tenyleges_lepesek};

const EREDETIK: &str = ".picasaoriginals";
const REGI_EREDETIK: &str = "Originals";
const PILLANATKEPEK: &str = ".picasapy-snapshots";

/// A sikertelen mentés oka a PicasaPy `save_error_kind.py` ágai szerint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hiba {
    /// Lemezhiba a hibakóddal: 11 hozzáférés, 10 hiányzó fájl, 12 megtelt meghajtó, 2 egyéb.
    Lemez(u8),
    /// A kép nem dekódolható, vagy a formátuma nem írható.
    Formatum,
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
#[derive(Debug, Clone, Copy)]
pub(crate) enum Pont {
    /// A biztonsági másolat kész, a visszaolvasása előtt.
    Masolat,
    /// Az átmeneti képfájl kész.
    Atmeneti,
    /// A kép lecserélve, a mappa ini-je még a régi.
    Csere,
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

    /// Van-e még a képre nem írt szerkesztés. A magányos `retouch=1;` a már elmentett retus
    /// jelölője, az elforgatás pedig a PicasaPy-ban sem engedi a Mentést.
    fn mentendo(&self) -> bool {
        !matches!(self.lanc.as_str(), "" | "retouch=1;") || !self.feliratok().is_empty()
    }
}

fn mappa_es_nev(ut: &Path) -> Option<(&Path, &str)> {
    let mappa = ut.parent().filter(|m| !m.as_os_str().is_empty());
    let nev = ut.file_name().and_then(OsStr::to_str)?;
    Some((mappa.unwrap_or_else(|| Path::new(".")), nev))
}

/// A mentendő szerkesztésű képek a megadott sorrendben (videó soha). Olvashatatlan ini-nél a
/// kép bent marad, hogy a mentés hibát jelezzen, ne maradjon néma.
pub(crate) fn mentendok(utak: &[PathBuf]) -> Vec<PathBuf> {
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
                .is_none_or(|dok| Terv::ini_bol(dok, nev).mentendo())
        })
        .cloned()
        .collect()
}

/// A lánc azon lépéseinek nevei, amelyeket a program nem tud kirajzolni. Az ismeretlen lépés
/// elvágja a láncot, ezért az utána állók is elvesznének.
pub(crate) fn nem_kirajzolhato(lanc: &str) -> Vec<String> {
    let tagok: Vec<&str> = lanc.split(';').filter(|t| !t.is_empty()).collect();
    let ertett = pr_render::lanc::ertelmez(lanc)
        .lepesek
        .len()
        .min(tagok.len());
    let (ertettek, elvesztok) = tagok.split_at(ertett);
    let proba = RgbImage::new(64, 64);
    let ismert = pr_render::ismert_effektek();
    let hibas = ertettek.iter().filter(|tag| {
        let nev = tag.split('=').next().unwrap_or_default();
        !matches!(
            nev,
            "retouch" | "redeye" | "crop64" | "moviestart" | "movieend"
        ) && !ismert.contains(&nev)
            && pr_render::alkalmaz_szigoruan(&format!("{tag};"), &proba).is_err()
    });
    let mut nevek: Vec<String> = hibas
        .chain(elvesztok)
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

fn tukroz(mut kep: RgbImage, jelzok: u8) -> RgbImage {
    if jelzok & 1 != 0 {
        imageops::flip_horizontal_in_place(&mut kep);
    }
    if jelzok & 2 != 0 {
        imageops::flip_vertical_in_place(&mut kep);
    }
    kep
}

fn forgat(kep: RgbImage, negyedek: u32) -> RgbImage {
    match negyedek % 4 {
        1 => imageops::rotate90(&kep),
        2 => imageops::rotate180(&kep),
        3 => imageops::rotate270(&kep),
        _ => kep,
    }
}

/// A mentendő képpontok. Felirat nélkül a másolat-mentés sorrendje; felirattal a betűk a
/// tükrözés és forgatás előtti keretbe kerülnek, ahogy a szerkesztőben látszanak.
fn kesz_kep(ut: &Path, terv: &Terv, feliratok: &[SzovegBlokk]) -> Result<RgbImage, Hiba> {
    if feliratok.is_empty() {
        return super::renderelt(ut).map_err(|_| Hiba::Formatum);
    }
    let kep = pr_thumbs::belyegkep::dekodol_tajolva(ut, u16::MAX).map_err(|_| Hiba::Formatum)?;
    let hosszabb_el = kep.width().max(kep.height());
    let leptek = (hosszabb_el as f32 / crate::exportalas::SZERKESZTO_ELONEZET_EL as f32).max(1.0);
    let kep = forgat(tukroz(kep, terv.tukrozes), terv.forgatas);
    let lepesek = tenyleges_lepesek(&terv.lanc, terv.crop.as_deref());
    let kep = alkalmaz_vagassal(&lepesek, &kep, 1.0);
    let allo = tukroz(forgat(kep, 4 - terv.forgatas % 4), terv.tukrozes);
    let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
    let irt = felirat_rajzolas_betukkel(&allo, feliratok, leptek, &feloldo);
    Ok(forgat(tukroz(irt, terv.tukrozes), terv.forgatas))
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

    fn visszavon(self) {
        if let Some((ut, elotte)) = self.ini {
            drop(visszaallit(&ut, elotte.as_deref()));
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
) -> io::Result<PathBuf> {
    let meglevo = [REGI_EREDETIK, EREDETIK]
        .iter()
        .map(|m| mappa.join(m).join(nev))
        .find(|ut| ut.is_file());
    if let Some(ut) = meglevo {
        return Ok(ut);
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
    Ok(cel)
}

/// Mentésenként sorszámozott pillanatkép a mentés előtti bájtokról (PicasaPy `undo_save`).
fn pillanatkepet_ir(
    mappa: &Path,
    nev: &str,
    bajtok: &[u8],
    adatok: &fs::Metadata,
    nyom: &mut Nyom,
) -> io::Result<()> {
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
    nyom.fajlok.push(cel);
    Ok(())
}

/// Az eredetik ini-je: a lánc, a mentés előtti idő, és ami a képre került (felirat, forgatás).
fn eredeti_inibe(
    cel: &Path,
    nev: &str,
    terv: &Terv,
    feliratos: bool,
    modositva: SystemTime,
) -> io::Result<()> {
    let ido = moddate(modositva);
    let mut kulcsok = vec![("moddate", ido)];
    if !terv.forgatas.is_multiple_of(4) {
        kulcsok.push(("rotate", format!("rotate({})", terv.forgatas % 4)));
    }
    if terv.tukrozes != 0 {
        kulcsok.push(("flipped", format!("flip({})", terv.tukrozes)));
    }
    if feliratos {
        kulcsok.extend(terv.text.clone().map(|t| ("text", t)));
        kulcsok.extend(terv.textactive.clone().map(|t| ("textactive", t)));
    }
    dokumentum_frissit(cel, false, |dok| {
        let mut uj = if terv.lanc.is_empty() {
            dok.kulcs_torolve(nev, "filters")?
        } else {
            dok.ertek_beallitva(nev, "filters", &terv.lanc)?
        };
        for (kulcs, ertek) in &kulcsok {
            uj = uj.ertek_beallitva(nev, kulcs, ertek)?;
        }
        Ok(uj)
    })
    .map(drop)
}

/// A mappa ini-je a mentés után; a többi sor bájtra megmarad.
fn fo_inibe(cel: &Path, nev: &str, terv: &Terv, feliratos: bool) -> io::Result<()> {
    let hash = crate::szerkeszto::aktualis_backuphash()?;
    // a retus helyét a PicasaPy egy paraméter nélküli jelölővel tartja meg
    let retus = terv.lanc.split(';').any(|t| t.starts_with("retouch="));
    let mut torlendok = vec!["redo", "rotate", "flipped"];
    if feliratos {
        torlendok.extend(["text", "textactive"]);
    }
    dokumentum_frissit(cel, true, |dok| {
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
    })
    .map(drop)
}

/// A kép visszaírása az eredeti bájtokkal, átnevezéssel.
fn visszateszi(ut: &Path, eredeti: &[u8], adatok: &fs::Metadata) -> io::Result<()> {
    let atmeneti = atmeneti_ut(ut);
    let jogok = Some(adatok.permissions());
    let eredmeny = uj_fajlba(&atmeneti, eredeti, jogok, adatok.modified().ok())
        .and_then(|()| fs::rename(&atmeneti, ut));
    if eredmeny.is_err() {
        drop(fs::remove_file(&atmeneti));
    }
    eredmeny
}

/// Egy kép mentése a saját helyére.
pub(crate) fn kep_mentese(ut: &Path) -> Result<(), Hiba> {
    kep_mentese_pontokkal(ut, &|_| Ok(()))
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
    let terv = Terv::ini_bol(&betolt_vagy_ures(&fo_ini)?, nev);
    let feliratok = terv.feliratok();
    let feliratos = !feliratok.is_empty();
    let kep = kesz_kep(ut, &terv, &feliratok)?;
    let vagott = tenyleges_lepesek(&terv.lanc, terv.crop.as_deref())
        .iter()
        .any(|lepes| lepes.nev == "crop64");
    let kodolt = super::kodolt(ut, &kep).map_err(|_| Hiba::Formatum)?;
    let kodolt = crate::exportalas::metaadat_atvitele_mentesnel(ut, kodolt, vagott);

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
        let masolat = eredetit_eltesz(mappa, nev, &eredeti, &adatok, &mut nyom, pont)?;
        pillanatkepet_ir(mappa, nev, &eredeti, &adatok, &mut nyom)?;
        let atmeneti = atmeneti_ut(ut);
        nyom.fajlok.push(atmeneti.clone());
        uj_fajlba(&atmeneti, &kodolt, Some(adatok.permissions()), None)?;
        pont(Pont::Atmeneti)?;
        let eredeti_ini = masolat.with_file_name(".picasa.ini");
        let elotte = match fs::read(&eredeti_ini) {
            Ok(bajtok) => Some(bajtok),
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => None,
            Err(hiba) => return Err(hiba),
        };
        nyom.ini = Some((eredeti_ini.clone(), elotte));
        eredeti_inibe(&eredeti_ini, nev, &terv, feliratos, modositva)?;
        // közben más nem írt sem a képbe, sem a szerkesztésbe
        if fs::read(ut)? != eredeti || Terv::ini_bol(&betolt_vagy_ures(&fo_ini)?, nev) != terv {
            return Err(io::Error::other(
                "a kép vagy a szerkesztése mentés közben változott",
            ));
        }
        fs::rename(&atmeneti, ut)?;
        let utana = pont(Pont::Csere).and_then(|()| fo_inibe(&fo_ini, nev, &terv, feliratos));
        if let Err(hiba) = utana {
            if let Err(vissza) = visszateszi(ut, &eredeti, &adatok) {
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
        nyom.visszavon();
        return Err(hiba.into());
    }
    Ok(())
}

#[cfg(test)]
#[path = "mentes_eredeti_tesztek.rs"]
mod tesztek;
