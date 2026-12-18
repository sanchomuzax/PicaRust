//! Az Időrend kártyajelöltjei a mappalista soraiból és az albumlistából (#380).
//!
//! A mérce a PicasaPy `TimelineController` gyűjteményépítése:
//! - a mappakártya dátuma a látható képek legkorábbi ideje (a mappa ini-dátuma nem számít);
//! - a felhasználói album dátumát az első nem üres tagságkor rögzíti az index; a darabszám és a
//!   borító csak a látható tagoké;
//! - a „Legutóbb frissítve” dátuma a megnyitás ideje; a csillagos képeknek nincs kártyája;
//! - azonos dátumnál a név, majd az azonosító dönt;
//! - a dátumsáv két vége a látható képek és a kártyák dátumainak legkisebbje és legnagyobbja.
//!
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_index::mappa_rendezes::MappaRendezesiSor;

use crate::albumlista::{AlbumLista, AlbumSor, AlbumSorTipus};
use crate::idorend::{IdorendDatum, IdorendForras};
use crate::idorend_bemenet::{bemenet_osszeallit, IdorendAlbumBemenet, IdorendMappaBemenet};

pub(crate) const MAPPA_ELOTAG: &str = "folder:";
pub(crate) const ALBUM_ELOTAG: &str = "album:";
/// A virtuális friss album tokenje: kilépéskor nem váltja át a főnézetet.
pub(crate) const FRISS_TOKEN: &str = "]updated";
/// A PicasaPy magyar fordítása (`CThumbDB::RecentUpdate`).
const FRISS_NEV: &str = "Legutóbb frissítve";

/// A nézet nyitásakor összeállított tartalom.
#[derive(Debug, Default)]
pub(crate) struct IdorendTartalom {
    pub forrasok: Vec<IdorendForras>,
    /// Albumkártya-azonosító és a látható tagok albumsorrendben.
    pub album_kepek: HashMap<String, Vec<PathBuf>>,
    /// A rejtett képek: a mappakártya kötege is kihagyja őket.
    pub rejtettek: HashSet<PathBuf>,
    /// A dátumsáv bal és jobb végének dátuma.
    pub elso: Option<IdorendDatum>,
    pub utolso: Option<IdorendDatum>,
}

/// Az index `ÉÉÉÉ-HH-NN[TÓÓ:PP:MM[.ffffff]]` alakú dátuma; az időzónát a PicasaPy-hoz
/// hasonlóan elhagyja, az értéket nem tolja el.
pub(crate) fn datum(szoveg: &str) -> Option<IdorendDatum> {
    let (nap, ido) = szoveg.split_once(['T', ' ']).unwrap_or((szoveg, ""));
    let mut reszek = nap.splitn(3, '-');
    let ev = reszek.next()?.parse().ok()?;
    let honap = reszek.next()?.parse().ok()?;
    let nap = reszek.next()?.parse().ok()?;
    let ido = ido.split(['+', '-', 'Z']).next().unwrap_or_default();
    let (ido, tort) = ido.split_once('.').unwrap_or((ido, ""));
    let mut ido = ido.split(':').map(str::parse::<u8>);
    match (ido.next(), ido.next(), ido.next()) {
        (Some(Ok(ora)), Some(Ok(perc)), Some(Ok(mp))) => {
            let mikro = format!("{tort:0<6}")
                .get(..6)
                .and_then(|jegyek| jegyek.parse().ok())
                .unwrap_or(0);
            IdorendDatum::uj_idovel(ev, honap, nap, ora, perc, mp, mikro)
        }
        _ => IdorendDatum::uj(ev, honap, nap),
    }
}

/// A megnyitás helyi ideje. Az UTC-eltérést az index olvasása adja, így a felület szála nem
/// kérdez adatbázist.
pub(crate) fn helyi_most(most: SystemTime, eltolas_mp: i64) -> Option<IdorendDatum> {
    let utc = i64::try_from(most.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
    let helyi = utc.checked_add(eltolas_mp)?;
    let (ev, honap, nap) = crate::oldalsav::naptar_datum(helyi)?;
    let napon_belul = helyi.rem_euclid(86_400);
    IdorendDatum::uj_idovel(
        i32::try_from(ev).ok()?,
        u8::try_from(honap).ok()?,
        u8::try_from(nap).ok()?,
        u8::try_from(napon_belul / 3_600).ok()?,
        u8::try_from(napon_belul / 60 % 60).ok()?,
        u8::try_from(napon_belul % 60).ok()?,
        0,
    )
}

/// A látható képek idejei: mappánként a legkorábbi, és a teljes tartomány.
#[derive(Default)]
struct Kepidok<'a> {
    mappank: HashMap<&'a Path, IdorendDatum>,
    tartomany: Vec<IdorendDatum>,
}

fn kepidok(albumok: &AlbumLista, rejtettek_latszanak: bool) -> Kepidok<'_> {
    let mut eredmeny = Kepidok::default();
    for (ut, ido) in albumok.idok() {
        if albumok.rejtett_idorendben(ut, rejtettek_latszanak) {
            continue;
        }
        let (Some(mappa), Some(ido)) = (ut.parent(), datum(ido)) else {
            continue;
        };
        eredmeny
            .mappank
            .entry(mappa)
            .and_modify(|legkorabbi| *legkorabbi = ido.min(*legkorabbi))
            .or_insert(ido);
        eredmeny.tartomany.push(ido);
    }
    eredmeny
}

fn album_neve(sor: &AlbumSor) -> String {
    if sor.tipus() == AlbumSorTipus::LegutobbFrissitett {
        return FRISS_NEV.to_owned();
    }
    sor.nev()
        .filter(|nev| !nev.is_empty())
        .unwrap_or(sor.token())
        .to_owned()
}

/// A kártyajelöltek a PicasaPy sorrendjében (a modell stabilan rendez dátum szerint).
#[cfg(test)]
pub(crate) fn tartalom(
    sorok: &[MappaRendezesiSor],
    albumok: &AlbumLista,
    most: Option<IdorendDatum>,
) -> IdorendTartalom {
    tartalom_lathatosaggal(sorok, albumok, most, false)
}

/// A kártyajelöltek a PicasaPy sorrendjében, a Rejtett képek kapcsoló állapotával (#539).
pub(crate) fn tartalom_lathatosaggal(
    sorok: &[MappaRendezesiSor],
    albumok: &AlbumLista,
    most: Option<IdorendDatum>,
    rejtettek_latszanak: bool,
) -> IdorendTartalom {
    let kepidok = kepidok(albumok, rejtettek_latszanak);
    let mut tartomany = kepidok.tartomany;
    let mut sajat_db: HashMap<&Path, usize> = HashMap::new();
    if rejtettek_latszanak {
        for mappa in albumok
            .sajat_rejtettek()
            .iter()
            .filter_map(|ut| ut.parent())
        {
            *sajat_db.entry(mappa).or_default() += 1;
        }
    }
    let mappak = sorok
        .iter()
        .map(|sor| {
            let levonas = sajat_db.get(Path::new(&sor.ut)).copied().unwrap_or(0);
            let kep_db = usize::try_from(sor.kep_db)
                .unwrap_or(usize::MAX)
                .saturating_sub(levonas);
            let ido = kepidok
                .mappank
                .get(Path::new(&sor.ut))
                .copied()
                .or_else(|| sor.datum.as_deref().and_then(datum));
            tartomany.extend(ido.filter(|_| kep_db > 0));
            let azonosito = format!("{MAPPA_ELOTAG}{}", sor.ut);
            IdorendMappaBemenet::uj(azonosito, sor.nev.clone(), ido, kep_db, None)
        })
        .collect();

    let mut album_kepek = HashMap::new();
    let mut album_bemenet = Vec::new();
    for sor in albumok.albumok() {
        if sor.tipus() == AlbumSorTipus::Csillagozott {
            continue;
        }
        let lathatok: Vec<PathBuf> = albumok
            .sor_tagjai(sor, rejtettek_latszanak)
            .filter(|ut| !albumok.rejtett_idorendben(ut, rejtettek_latszanak))
            .cloned()
            .collect();
        if lathatok.is_empty() {
            continue;
        }
        let ido = if sor.tipus() == AlbumSorTipus::LegutobbFrissitett {
            most
        } else {
            albumok.albumdatum(sor.token()).and_then(datum)
        };
        tartomany.extend(ido);
        let mut bemenet = IdorendAlbumBemenet::album_sorbol(sor, ido, None);
        bemenet.nev = Some(album_neve(sor));
        bemenet.foto_db = lathatok.len();
        album_kepek.insert(bemenet.azonosito.clone(), lathatok);
        album_bemenet.push(bemenet);
    }

    let mut forrasok = bemenet_osszeallit(mappak, album_bemenet);
    forrasok.sort_by_cached_key(IdorendForras::nev_kulcs);
    let rejtettek = if rejtettek_latszanak {
        albumok.sajat_rejtettek().clone()
    } else {
        albumok.rejtettek().clone()
    };
    IdorendTartalom {
        forrasok,
        album_kepek,
        rejtettek,
        elso: tartomany.iter().min().copied(),
        utolso: tartomany.iter().max().copied(),
    }
}

#[cfg(test)]
#[path = "idorend_kartyak_tesztek.rs"]
pub(crate) mod tesztek;

#[cfg(test)]
#[path = "idorend_albumdatum_tesztek.rs"]
mod albumdatum_tesztek;
