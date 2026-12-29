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

/// Mi legyen a Visszaállításkor a ráégetett felirattal (#928).
pub(super) struct FeliratVisszaadas {
    /// A mappa ini-jébe visszaadandó `text`, ha ott nincs.
    pub(super) szoveg: Option<String>,
    /// Az eredetik ini-jének feliratsorai a PicaRust mentéséé, törlődhetnek.
    pub(super) torlendo: bool,
}

/// A legutóbbi mentés szerinti felirat. `eredetik` az eredetik ini-jének `text` és `textactive`
/// sora: a mentés oda tette a ráégetett feliratot, a Visszaállítás pedig kiveszi onnan, ezért
/// sor nélkül a képen nincs mit visszaadni. PicaRust-állapot nélkül (a Picasa vagy a PicasaPy
/// mentése) a sorok maradnak. Sérült állapotfájlnál a felirat a képpel marad, ahogy a PicasaPy
/// mappa ini-jében is végig ott van.
pub(super) fn visszaadando_felirat(
    pillanatkep: Option<&Path>,
    eredetik: &[Option<String>; 2],
) -> FeliratVisszaadas {
    let maradnak = FeliratVisszaadas {
        szoveg: None,
        torlendo: false,
    };
    let Some(pillanatkep) = pillanatkep.filter(|kep| allapotfajl(kep).is_file()) else {
        return maradnak;
    };
    if allapot::betolt(pillanatkep).is_none() {
        return FeliratVisszaadas {
            szoveg: eredetik[0].clone(),
            torlendo: true,
        };
    }
    // a pillanatképpel nem egyező állapot egy másik program mentése előttről maradt
    let Some(mentes) = ervenyes_allapot(pillanatkep) else {
        return maradnak;
    };
    // ha a mentés nem tud ráégetett feliratról, az eredetik sorai egy másik programéi
    let [szoveg, _] = mentes.raegetett(eredetik);
    FeliratVisszaadas {
        torlendo: szoveg.is_some(),
        szoveg: szoveg.filter(|_| eredetik[0].is_some()),
    }
}

/// A Visszaállítás a mentések láncával együtt a forgatásukat is eldobja (a későbbi Mentés
/// visszavonása a PicasaPy szerint sem hozza vissza), a legutóbbi mentés ujjlenyomatával együtt.
/// Az az állapotfájl, amelyik nem írható át, törlődik. Ha az sem megy (írásvédett mappa), a már
/// átírtak és töröltek visszaállnak, és a hibázó fájl útja a hibával jön: a PicasaPy is `PermissionError`-t
/// ad.
pub(super) fn mentesek_elfelejtese(
    ut: &Path,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> Result<(), (PathBuf, io::Error)> {
    let kepek = pillanatkepek(ut).map_err(|hiba| (ut.to_path_buf(), hiba))?;
    let utolso = kepek.len().checked_sub(1);
    let mut atirtak = Vec::new();
    for (sorszam, (_, pillanatkep)) in kepek.iter().enumerate() {
        let Some(mentes) = ervenyes_allapot(pillanatkep) else {
            continue;
        };
        let elfelejtett = Allapot {
            fo_forgatas: [None, None],
            elfelejtve: mentes.elfelejtve || Some(sorszam) == utolso,
            ..mentes.clone()
        };
        if elfelejtett == mentes {
            continue;
        }
        let Err(hiba) = allapot::kiir(pillanatkep, &elfelejtett, pont) else {
            atirtak.push((pillanatkep, mentes));
            continue;
        };
        let fajl = allapotfajl(pillanatkep);
        if pont(Pont::AllapotTorles)
            .and_then(|()| fs::remove_file(&fajl))
            .is_ok()
        {
            crate::naplo(&format!(
                "a mentés nem átírható állapotfájlja törölve: {hiba}"
            ));
            atirtak.push((pillanatkep, mentes));
            continue;
        }
        for (pillanatkep, mentes) in atirtak {
            if let Err(vissza) = allapot::kiir(pillanatkep, &mentes, &|_| Ok(())) {
                crate::naplo(&format!("a mentés állapotfájlja nem állt vissza: {vissza}"));
            }
        }
        return Err((fajl, hiba));
    }
    Ok(())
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
/// és a mappa ini-jében sincs felirat, a korábban ráégetett maradt a képen: ilyen csak akkor van,
/// ha az eredetik ini-je (`eredetik`) őriz feliratsort, és azt a PicaRust tette oda. A mappa
/// ini-jében lévő (rejtett) felirat ott marad, azt nem kell eltárolni.
fn kep_felirata(
    pillanatkep: &Path,
    fo_felirat: &[Option<String>; 2],
    eredetik: &[Option<String>; 2],
    adatai: &MentesAdatai,
) -> io::Result<[Option<String>; 2]> {
    if adatai.feliratos {
        return Ok(fo_felirat.clone());
    }
    if adatai.uj_masolat || fo_felirat[0].is_some() || eredetik[0].is_none() {
        return Ok([None, None]);
    }
    let elozo = pillanatkepek(adatai.kep)?
        .into_iter()
        .rev()
        .find(|(_, masik)| masik != pillanatkep);
    // állapotfájl nélkül a sorokat a Picasa vagy a PicasaPy írta: azok nem a mieink (#928)
    let Some((_, elozo)) = elozo.filter(|(_, elozo)| allapotfajl(elozo).is_file()) else {
        return Ok([None, None]);
    };
    // sérült állapotfájlnál az eredetik sorai mondják meg a ráégetett feliratot
    if allapot::betolt(&elozo).is_none() {
        return Ok(eredetik.clone());
    }
    Ok(ervenyes_allapot(&elozo).map_or([None, None], |mentes| mentes.raegetett(eredetik)))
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
    let elozo_felirat = FELIRAT.map(regi);
    let mentes = Allapot {
        fo_forgatas: FORGATAS.map(|kulcs| szakasz_ertek(fo_dok, foto_nev, kulcs)),
        eredeti_forgatas: FORGATAS.map(regi),
        mentett: tartalom_alairas(adatai.kiirt),
        masolat_meret: fs::metadata(eredeti_ini.with_file_name(foto_nev))?.len(),
        elfelejtve: false,
        elozo: tartalom_alairas(adatai.elotte),
        elozo_meret: u64::try_from(adatai.elotte.len()).ok(),
        felirat_egett: adatai.feliratos,
        kep_felirata: kep_felirata(pillanatkep, &fo_felirat, &elozo_felirat, adatai)?,
        elozo_felirat,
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
