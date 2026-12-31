//! Az Intézőben átnevezett figyelt mappa követése (#1021, PicasaPy #6751). Ha az eltűnt figyelt
//! gyökér szülője elérhető, és pontosan egy testvérmappában megvannak az ismert képei, a figyelt
//! lista, az index és a bélyegképek az új névre váltanak. Ha az új név már figyelt, a régi lekerül
//! a listáról. Minden más esetben (a szülő sincs meg, több egyező testvér, nem írható lista) a
//! régi név marad. Minden függvény háttérszálon hívandó.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use pr_scan::scanlist::ScanList;

use super::figyelt_gyokerek::{feloldott_utvonal, sirko_alatt, sirkovek};
use super::{Eredmeny, Foto, Mappa, INDEX_FAJL};
use crate::athelyezes::mappa::atirt_ut;
use crate::beallitas_tar;
use crate::felulet::athelyezes_felulet::mappa_felulet::{atvetelre_var, kiserok_atirasa, Kesz};
use crate::naplo;

/// A rendezésről szóló üzenet a felületnek.
pub(crate) enum FigyeltRendezes {
    /// Induláskor: a fő gyökér új neve; az indexet és a listákat a háttérszál már átírta.
    IndulasiGyoker(PathBuf),
    /// Futás közben: a követett mappát a felület a mappaáthelyezés útján veszi át.
    Athelyezve(Box<Kesz>),
    /// Futás közben: az új név már figyelt volt, a régi lekerült a listáról.
    Kivetve { regi: PathBuf, uj: PathBuf },
}

/// Egy eltűnt figyelt gyökér sorsa.
enum Teendo {
    /// Az új nevet még semmi nem figyeli.
    Kovet(PathBuf),
    /// Az új név már figyelt.
    Kivesz(PathBuf),
}

/// A `watchedfolders.txt` mostani bejegyzései; lista nélkül (tartalék gyökér) nincs mit átírni.
fn figyelt_lista(gyorstar: &Path) -> Vec<String> {
    std::fs::read(gyorstar.join(crate::elso_inditas::FIGYELT_FAJL))
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
}

fn eltunt_gyokerek(gyorstar: &Path) -> Vec<PathBuf> {
    figyelt_lista(gyorstar)
        .into_iter()
        .map(PathBuf::from)
        .filter(|ut| !ut.exists())
        .collect()
}

/// Az eltűnt `regi` gyökér új neve: a szülője jelen van, és pontosan egy testvérmappában megvannak
/// az ismert képek (PicasaPy `atnevezett_testver`). A gyökér közvetlen képei döntenek; ha
/// nincsenek, az almappáié, a saját helyükön.
fn uj_neve(regi: &Path, ismert: &[Mappa]) -> Option<PathBuf> {
    if !pr_scan::szulo_elerheto(regi) {
        return None;
    }
    let kepek = |kozvetlen: bool| -> Vec<&Path> {
        ismert
            .iter()
            .filter(|mappa| mappa.ut == regi || (!kozvetlen && mappa.ut.starts_with(regi)))
            .flat_map(|mappa| &mappa.fotok)
            .filter_map(|foto| foto.ut.strip_prefix(regi).ok())
            .collect()
    };
    let mut keresett = kepek(true);
    if keresett.is_empty() {
        keresett = kepek(false);
    }
    if keresett.is_empty() {
        return None;
    }
    let mut talalatok = std::fs::read_dir(regi.parent()?)
        .ok()?
        .flatten()
        .filter(|elem| elem.file_type().is_ok_and(|tipus| tipus.is_dir()))
        .map(|elem| elem.path())
        .filter(|jelolt| keresett.iter().all(|kep| jelolt.join(kep).is_file()));
    let elso = talalatok.next()?;
    talalatok.next().is_none().then_some(elso)
}

/// Mi legyen az eltűnt gyökérrel; `None`, ha a régi név marad.
fn teendo(gyorstar: &Path, regi: &Path, ismert: &[Mappa]) -> Option<Teendo> {
    let uj = uj_neve(regi, ismert)?;
    let ScanList {
        included, excluded, ..
    } = beallitas_tar::scanlista_beolvas(gyorstar);
    // a kizárt vagy eltávolított testvérre nem vált: a mappa onnan nem látszana
    if sirko_alatt(&uj, &excluded) || sirko_alatt(&uj, &sirkovek(gyorstar)) {
        return None;
    }
    let cel = feloldott_utvonal(&uj);
    let figyelt = figyelt_lista(gyorstar)
        .iter()
        .chain(&included)
        .any(|elem| feloldott_utvonal(Path::new(elem)) == cel);
    Some(if figyelt {
        Teendo::Kivesz(uj)
    } else {
        Teendo::Kovet(uj)
    })
}

/// A figyelt lista cseréje ideiglenes fájlon át; hibánál a régi lista marad, a visszatérés hamis.
fn figyeltet_ir(gyorstar: &Path, lista: &[String]) -> bool {
    let fajl = gyorstar.join(crate::elso_inditas::FIGYELT_FAJL);
    let ideiglenes = fajl.with_extension("athelyezes-tmp");
    let eredmeny = std::fs::write(&ideiglenes, pr_scan::watched::write_watched_folders(lista))
        .and_then(|()| std::fs::rename(&ideiglenes, &fajl));
    if let Err(hiba) = &eredmeny {
        naplo(&format!(
            "az átnevezett figyelt mappa nem követhető: {hiba}"
        ));
        let _ = std::fs::remove_file(&ideiglenes);
    }
    eredmeny.is_ok()
}

/// A figyelt lista átírása a `valtoztat` szerint (`None` a bejegyzés törlése). Visszaadja a régi
/// listát, vagy `None`-t, ha az új nem menthető.
fn figyeltet_atallit(
    gyorstar: &Path,
    valtoztat: impl Fn(String) -> Option<String>,
) -> Option<Vec<String>> {
    let _zar = beallitas_tar::scanlista_iras_zar();
    let regi = figyelt_lista(gyorstar);
    let uj: Vec<String> = regi.iter().cloned().filter_map(valtoztat).collect();
    figyeltet_ir(gyorstar, &uj).then_some(regi)
}

fn atnevez_a_listan(gyorstar: &Path, regi: &Path, uj: &Path) -> Option<Vec<String>> {
    figyeltet_atallit(gyorstar, |elem| {
        Some(match atirt_ut(Path::new(&elem), regi, uj) {
            Some(cel) => cel.to_string_lossy().into_owned(),
            None => elem,
        })
    })
}

fn kivesz_a_listarol(gyorstar: &Path, regi: &Path) -> bool {
    figyeltet_atallit(gyorstar, |elem| {
        (!Path::new(&elem).starts_with(regi)).then_some(elem)
    })
    .is_some()
}

/// Az index szerint a `regi` gyökér alatt képet tartalmazó mappák.
fn indexbol_ismert(gyorstar: &Path, regi: &Path) -> Vec<Mappa> {
    let index_ut = gyorstar.join(INDEX_FAJL);
    if !index_ut.exists() {
        return Vec::new();
    }
    let _sor = crate::index_sor::sorra_var(&index_ut);
    let Ok(index) = pr_index::Index::megnyit(&index_ut) else {
        return Vec::new();
    };
    index
        .mappak()
        .unwrap_or_default()
        .into_iter()
        .filter(|sor| sor.ut.starts_with(regi))
        .filter_map(|sor| {
            let fotok = index.kepek(&sor.ut).ok()?.into_iter().map(|kep| Foto {
                ut: kep.ut,
                meret: kep.meret,
                mtime_ns: kep.mtime_ns,
            });
            Some(Mappa {
                nev: sor.nev,
                fotok: fotok.collect(),
                ut: sor.ut,
            })
        })
        .collect()
}

/// Induláskor még nincs, aki az indexet írná: a lista után az index, majd a kísérőadatok váltanak.
fn indulaskor_kovet(gyorstar: &Path, gyoker: &Path, regi: &Path, uj: &Path) -> bool {
    let Some(elozo_lista) = atnevez_a_listan(gyorstar, regi, uj) else {
        return false;
    };
    let index_ut = gyorstar.join(INDEX_FAJL);
    let atirt = index_ut.is_file().then(|| {
        let _sor = crate::index_sor::sorra_var(&index_ut);
        pr_index::Index::megnyit(&index_ut).and_then(|mut index| index.mappat_athelyez(regi, uj))
    });
    if let Some(Err(hiba)) = atirt {
        naplo(&format!(
            "az átnevezett figyelt mappa nem követhető: {hiba}"
        ));
        figyeltet_ir(gyorstar, &elozo_lista);
        return false;
    }
    // a bélyegképek, a bejárási lista és a sírkövek; a figyelő még nem fut, nincs mit nyugtázni
    let (regi, uj) = (regi.to_path_buf(), uj.to_path_buf());
    let _ = kiserok_atirasa(Some(gyorstar), gyoker, &mut Vec::new(), regi, uj, None);
    true
}

/// Induláskor, a bejárás előtt rendezi az eltűnt figyelt gyökereket. Visszaadja a fő gyökeret,
/// átnevezés után az új nevén, amelyet a felület is megkap. Parancssori gyökér mellett (PicasaPy
/// `_resolve_roots`) a mentett lista nem számít.
pub(super) fn indulo_gyoker(
    gyorstar: &Path,
    gyoker: PathBuf,
    csak_gyoker: bool,
    ki: &Sender<Eredmeny>,
) -> PathBuf {
    if csak_gyoker {
        return gyoker;
    }
    let mut mostani = gyoker.clone();
    for regi in eltunt_gyokerek(gyorstar) {
        let ismert = indexbol_ismert(gyorstar, &regi);
        let uj = match teendo(gyorstar, &regi, &ismert) {
            Some(Teendo::Kovet(uj)) if indulaskor_kovet(gyorstar, &mostani, &regi, &uj) => uj,
            Some(Teendo::Kivesz(uj)) if kivesz_a_listarol(gyorstar, &regi) => uj,
            _ => continue,
        };
        if mostani == regi {
            mostani = uj;
        }
    }
    if mostani != gyoker {
        let uzenet = FigyeltRendezes::IndulasiGyoker(mostani.clone());
        let _ = ki.send(Eredmeny::FigyeltRendezes(uzenet));
    }
    mostani
}

/// A figyelő lépése előtt a futás közben átnevezett figyelt gyökerek rendezése. A követett mappa
/// az `athelyezesek` sorba kerül, így a figyelő nem törlésnek és új mappának látja. `None`, ha a
/// fogadó már leállt.
pub(super) fn futaskozben(
    gyorstar: &Path,
    gyoker: &mut PathBuf,
    elozo: &[Mappa],
    athelyezesek: &mut Vec<(PathBuf, PathBuf)>,
    ki: &Sender<Eredmeny>,
) -> Option<()> {
    for regi in eltunt_gyokerek(gyorstar) {
        match teendo(gyorstar, &regi, elozo) {
            Some(Teendo::Kovet(uj)) => {
                if atnevez_a_listan(gyorstar, &regi, &uj).is_none() {
                    continue;
                }
                let (kesz, atvetel) =
                    kiserok_atirasa(Some(gyorstar), gyoker, athelyezesek, regi, uj, None);
                let uzenet = FigyeltRendezes::Athelyezve(kesz);
                let elkuldve = ki.send(Eredmeny::FigyeltRendezes(uzenet)).is_ok();
                // az indexet a felület keresőszála írja át; felület nélkül itt
                atvetelre_var(atvetel, elkuldve, Some(gyorstar));
                elkuldve.then_some(())?;
            }
            Some(Teendo::Kivesz(uj)) => {
                if !kivesz_a_listarol(gyorstar, &regi) {
                    continue;
                }
                if *gyoker == regi {
                    gyoker.clone_from(&uj);
                }
                let uzenet = FigyeltRendezes::Kivetve { regi, uj };
                ki.send(Eredmeny::FigyeltRendezes(uzenet)).ok()?;
            }
            None => {}
        }
    }
    Some(())
}

#[cfg(test)]
#[path = "munkasok_gyoker_kovetes_tesztek.rs"]
mod tesztek_1021;
