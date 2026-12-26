//! A mentés-állapot tartalma és érvényessége (#928): mit ír le egy mentés, mikor hiteles az
//! állapot, és mit felejt el a Visszaállítás.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use pr_ini::iras::betolt_vagy_ures;
use pr_ini::IniDocument;

use super::allapot::{self, allapotfajl, Allapot};
use super::ininyom::szakasz_ertek;
use super::ujjlenyomat::tartalom_alairas;
use super::{pillanatkepek, Pont, FELIRAT, FORGATAS};

/// Az állapot csak azzal a pillanatképpel hiteles, amely mellé készült: a méret és a
/// tartalomkivonat egyezik. A PicasaPy a saját undo és save körében ugyanazt a sorszámot
/// újraírhatja, miközben a PicaRust oldalsó fájlja megmarad. A régi, méret nélküli alaknál a
/// frissebb pillanatkép is érvénytelenít.
pub(super) fn pillanatkep_allapota(pillanatkep: &Path, bajtok: &[u8]) -> Option<Allapot> {
    let mentes = allapot::betolt(pillanatkep)?;
    if mentes.elozo != tartalom_alairas(bajtok) {
        return None;
    }
    let ervenyes = match mentes.elozo_meret {
        Some(meret) => u64::try_from(bajtok.len()).is_ok_and(|hossz| hossz == meret),
        None => !frissebb_az_allapotnal(pillanatkep),
    };
    ervenyes.then_some(mentes)
}

/// Olvashatatlan fájlidőnél az állapot nem hiteles.
fn frissebb_az_allapotnal(pillanatkep: &Path) -> bool {
    let ido = |ut: &Path| fs::metadata(ut).and_then(|adat| adat.modified()).ok();
    match (ido(pillanatkep), ido(&allapotfajl(pillanatkep))) {
        (Some(pillanatkep_ideje), Some(allapot_ideje)) => pillanatkep_ideje > allapot_ideje,
        _ => true,
    }
}

/// A pillanatkép hiteles állapota a mai alakban, hogy újraírva is tartalomhoz kötött maradjon.
pub(super) fn ervenyes_allapot(pillanatkep: &Path) -> Option<Allapot> {
    let bajtok = fs::read(pillanatkep).ok()?;
    let mentes = pillanatkep_allapota(pillanatkep, &bajtok)?;
    Some(Allapot {
        elozo_meret: u64::try_from(bajtok.len()).ok(),
        ..mentes
    })
}

/// A Visszaállítás és a visszavonás után a legutóbbi mentés ujjlenyomata elavult.
pub(super) fn ujjlenyomat_elfelejtese(ut: &Path) -> io::Result<()> {
    let Some((_, pillanatkep)) = pillanatkepek(ut)?.pop() else {
        return Ok(());
    };
    let Some(mentes) = ervenyes_allapot(&pillanatkep) else {
        return Ok(());
    };
    let elfelejtett = Allapot {
        elfelejtve: true,
        ..mentes
    };
    allapot::kiir(&pillanatkep, &elfelejtett, &|_| Ok(())).map(drop)
}

/// A Visszaállítás a mentések láncával együtt a forgatásukat is eldobja: a későbbi Mentés
/// visszavonása a PicasaPy szerint egyiket sem hozza vissza. A feliratot sem őrzik tovább: a
/// sort a Visszaállítás visszatette, a törlése utána végleges. Az első hiba után is minden
/// mentés sorra kerül, a hiba a végén jön vissza.
pub(super) fn mentesek_forgatasanak_es_feliratanak_elfelejtese(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<()> {
    let mut eredmeny = Ok(());
    for (_, pillanatkep) in pillanatkepek(ut)? {
        let Some(mentes) = ervenyes_allapot(&pillanatkep) else {
            continue;
        };
        let elfelejtve = Allapot {
            fo_forgatas: [None, None],
            kep_felirata: [None, None],
            ..mentes
        };
        if let Err(hiba) = allapot::kiir(&pillanatkep, &elfelejtve, pont) {
            // a megmaradt fájl a régi forgatást és feliratot visszahozná
            drop(fs::remove_file(allapotfajl(&pillanatkep)));
            eredmeny = eredmeny.and(Err(hiba));
        }
    }
    eredmeny
}

/// Ami egy mentésről az állapotfájlba kerül.
pub(crate) struct MentesAdatai<'a> {
    pub(crate) kep: &'a Path,
    pub(crate) elotte: &'a [u8],
    pub(crate) kiirt: &'a [u8],
    pub(crate) feliratos: bool,
    pub(crate) uj_masolat: bool,
}

/// A mentett képre égetett, Visszaállításkor visszaadható felirat. Ha ez a mentés nem égetett,
/// és a mappa ini-jében sincs felirat, a legutóbbi pillanatkép feliratja maradt a képen; a
/// mappa ini-jében lévő (rejtett) felirat ott marad, azt nem kell eltárolni.
fn kep_felirata(
    pillanatkep: &Path,
    fo_felirat: &[Option<String>; 2],
    adatai: &MentesAdatai,
) -> io::Result<[Option<String>; 2]> {
    if adatai.feliratos {
        return Ok(fo_felirat.clone());
    }
    if adatai.uj_masolat || fo_felirat[0].is_some() {
        return Ok([None, None]);
    }
    let elozo = pillanatkepek(adatai.kep)?
        .into_iter()
        .rev()
        .find(|(_, masik)| masik != pillanatkep);
    Ok(elozo
        .and_then(|(_, elozo)| ervenyes_allapot(&elozo))
        .map_or([None, None], |mentes| mentes.kep_felirata))
}

/// Van-e a mentésnek olyan adata, amelyet csak az állapotfájl tud visszaadni.
fn megorzendo(mentes: &Allapot, fo_felirat: &[Option<String>; 2]) -> bool {
    mentes
        .fo_forgatas
        .iter()
        .chain(&mentes.eredeti_forgatas)
        .chain(&mentes.elozo_felirat)
        .chain(&mentes.kep_felirata)
        .chain(fo_felirat)
        .any(Option::is_some)
}

/// A mentés előtti forgatást, feliratsorokat és a két kép ujjlenyomatát a pillanatkép mellé
/// menti. Ha az állapotfájl nem írható, és van megőrzendő adat, a mentés hibával leáll; nélküle
/// a mentés az állapot nélkül is biztonságos (#928).
pub(crate) fn mentes_meta_mentese(
    pillanatkep: &Path,
    foto_nev: &str,
    fo_dok: &IniDocument,
    eredeti_ini: &Path,
    adatai: &MentesAdatai,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<Option<PathBuf>> {
    // a sorszám újra kiosztható: az ott maradt állapot egy másik mentésé
    drop(fs::remove_file(allapotfajl(pillanatkep)));
    let regi_dok = betolt_vagy_ures(eredeti_ini)?;
    // friss másolatnál nincs előzmény, egy ott maradt bejegyzés elavult
    let regi =
        |kulcs: &str| szakasz_ertek(&regi_dok, foto_nev, kulcs).filter(|_| !adatai.uj_masolat);
    let fo_felirat = FELIRAT.map(|kulcs| szakasz_ertek(fo_dok, foto_nev, kulcs));
    let mentes = Allapot {
        fo_forgatas: FORGATAS.map(|kulcs| szakasz_ertek(fo_dok, foto_nev, kulcs)),
        eredeti_forgatas: FORGATAS.map(regi),
        mentett: tartalom_alairas(adatai.kiirt),
        masolat_meret: fs::metadata(eredeti_ini.with_file_name(foto_nev))?.len(),
        elfelejtve: false,
        elozo: tartalom_alairas(adatai.elotte),
        elozo_meret: u64::try_from(adatai.elotte.len()).ok(),
        felirat_egett: adatai.feliratos,
        elozo_felirat: FELIRAT.map(regi),
        kep_felirata: kep_felirata(pillanatkep, &fo_felirat, adatai)?,
    };
    match allapot::kiir(pillanatkep, &mentes, pont) {
        Ok(allapot) => Ok(Some(allapot)),
        Err(hiba) if adatai.feliratos || megorzendo(&mentes, &fo_felirat) => Err(hiba),
        Err(_) => {
            drop(fs::remove_file(allapotfajl(pillanatkep)));
            Ok(None)
        }
    }
}
