//! A Mappakezelő lemezműveletei (#360). Mind háttérszálon hívandó.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use pr_scan::mappakezelo::{save_folder_manager, MappakezeloMentesiTerv};
use pr_scan::scanlist::{write_scan_list, ScanList};

use crate::beallitas_tar::{scanlista_beolvas, SCANLIST_FAJL};
use crate::mappakezelo_megerosites::{
    beadas_dontes, Dontes, Elutasitas, Kerelem, Kulcs, MappaTeny,
};
use crate::munkasok::Mappa;

const FIGYELT_FAJL: &str = "watchedfolders.txt";
const ARCKIZARAS_FAJL: &str = "frexcludefolders.txt";
const SIRKOVEK_FAJL: &str = "mappakezelo_sirkovek.txt";
const ELMENITES_FAJL: &str = "mappakezelo_elnemites.txt";

pub(super) struct BetoltottAdat {
    pub(super) figyelt: Vec<String>,
    pub(super) arckizart: Vec<String>,
    pub(super) scanlista: ScanList,
    pub(super) sirkovek: Vec<String>,
    pub(super) elnemitott: Vec<Kulcs>,
    pub(super) sorok: Vec<SorAdat>,
    pub(super) arcos_mappak: Vec<String>,
    /// A betöltés utáni kijelölés: az első figyelt mappa, ennek híján a képtár gyökere.
    pub(super) kezdo_kijeloles: String,
}

#[derive(Clone)]
pub(super) struct SorAdat {
    pub(super) nev: String,
    pub(super) ut: String,
    pub(super) melyseg: i32,
    pub(super) van_gyerek: bool,
    pub(super) nyitva: bool,
    pub(super) gyerekek_betoltve: bool,
    pub(super) betoltes: bool,
    pub(super) gyerekek: Vec<SorAdat>,
}

pub(super) struct MentesUtan {
    pub(super) figyelt: Vec<String>,
    pub(super) arckizart: Vec<String>,
    pub(super) scanlista: ScanList,
    pub(super) sirkovek: Vec<String>,
    pub(super) elnemitott: Vec<Kulcs>,
    /// A mentés közben elutasított figyelési és keresési kérések.
    pub(super) elutasitasok: Vec<Elutasitas>,
}

pub(super) fn betolt(gyoker: &Path, gyorstar: &Path) -> Result<BetoltottAdat, String> {
    let figyelt: Vec<String> = crate::beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker)
        .into_iter()
        .map(|ut| normalizalt(Path::new(&ut)))
        .collect();
    let kezdo_kijeloles = figyelt
        .first()
        .cloned()
        .unwrap_or_else(|| normalizalt(gyoker));
    let arckizar_ut = gyorstar.join(ARCKIZARAS_FAJL);
    let arckizart = fs::read(&arckizar_ut)
        .ok()
        .and_then(|bajtok| pr_scan::exclude::read_exclude_folders(&bajtok).ok())
        .unwrap_or_default()
        .iter()
        .map(|ut| normalizalt(Path::new(ut)))
        .collect();
    let scanlista = scanlista_beolvas(gyorstar);
    let sirkovek = listat_olvas(&gyorstar.join(SIRKOVEK_FAJL));
    let elnemitott = listat_olvas(&gyorstar.join(ELMENITES_FAJL))
        .iter()
        .filter_map(|nev| Kulcs::azonositobol(nev))
        .collect();
    let mut sorok = vec![sor_adat(gyoker, 0)];
    let mut latott_sor = HashSet::from([normalizalt(gyoker)]);
    for ut in &figyelt {
        let ut = Path::new(ut);
        let normal = normalizalt(ut);
        if ut.starts_with(gyoker) || !ut.is_dir() || !latott_sor.insert(normal) {
            continue;
        }
        sorok.push(sor_adat(ut, 0));
    }
    let mut arcos_mappak = Vec::new();
    let mut latott = HashSet::new();
    let mut verem = vec![(gyoker.to_path_buf(), 0usize)];
    while let Some((ut, melyseg)) = verem.pop() {
        let normal = fs::canonicalize(&ut).unwrap_or_else(|_| ut.clone());
        if !latott.insert(normal.clone()) {
            continue;
        }
        let gyerekek = pr_scan::almappak(&normal);
        if tartalmaz_arcadatot(&normal) {
            arcos_mappak.push(normal.to_string_lossy().into_owned());
        }
        for gyerek in gyerekek.into_iter().rev() {
            verem.push((gyerek, melyseg.saturating_add(1)));
        }
    }
    Ok(BetoltottAdat {
        figyelt,
        arckizart,
        scanlista,
        sirkovek,
        elnemitott,
        sorok,
        arcos_mappak,
        kezdo_kijeloles,
    })
}

pub(super) fn gyerek_sorok(ut: &Path, melyseg: i32) -> Vec<SorAdat> {
    pr_scan::almappak(ut)
        .into_iter()
        .map(|gyerek| sor_adat(&gyerek, melyseg.saturating_add(1)))
        .collect()
}

fn sor_adat(ut: &Path, melyseg: i32) -> SorAdat {
    let normal = fs::canonicalize(ut).unwrap_or_else(|_| ut.to_path_buf());
    let nev = normal
        .file_name()
        .map(|resz| resz.to_string_lossy().into_owned())
        .filter(|nev| !nev.is_empty())
        .unwrap_or_else(|| normal.display().to_string());
    let van_gyerek = !pr_scan::almappak(&normal).is_empty();
    SorAdat {
        nev,
        ut: normal.to_string_lossy().into_owned(),
        melyseg,
        van_gyerek,
        nyitva: false,
        gyerekek_betoltve: false,
        betoltes: false,
        gyerekek: Vec::new(),
    }
}

/// Az OK figyelési és egyszeri keresési kéréseinek elbírálása (#335): a közben eltűnt mappa
/// elutasítást kap. A figyelt mappa alatti új mappa is felvehető (spec 14.2), ezért a
/// `mar_figyelt` tény itt mindig hamis.
fn kerelmek_elbiralasa(kerelmek: &[(Kerelem, String)]) -> Vec<Elutasitas> {
    kerelmek
        .iter()
        .filter_map(|(kerelem, ut)| {
            let teny = MappaTeny {
                mappa: Path::new(ut).is_dir(),
                ..MappaTeny::default()
            };
            match beadas_dontes(*kerelem, ut, teny) {
                Dontes::Elutasit(elutasitas) => Some(elutasitas),
                _ => None,
            }
        })
        .collect()
}

/// Az elfogadott, a képtáron kívüli kérések mappáinak beolvasása; a képtárat az induló
/// beolvasás már ismeri.
pub(super) fn ujakat_beolvas(
    kerelmek: &[(Kerelem, String)],
    elutasitasok: &[Elutasitas],
    gyoker: &Path,
) -> Vec<Mappa> {
    let mut mappak: Vec<Mappa> = kerelmek
        .iter()
        .map(|(_, ut)| ut)
        .filter(|ut| !elutasitasok.iter().any(|elem| elem.utvonal == **ut))
        .filter(|ut| !Path::new(ut).starts_with(gyoker))
        .flat_map(|ut| pr_scan::fa_beolvas(Path::new(ut)))
        .collect();
    mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
    mappak
}

pub(super) fn mentes_vegrehajtasa(
    gyorstar: &Path,
    terv: MappakezeloMentesiTerv,
    kerelmek: &[(Kerelem, String)],
    scanlista: ScanList,
    regi_sirkovek: Vec<String>,
    elnemitott: Vec<Kulcs>,
) -> Result<MentesUtan, String> {
    let elutasitasok = kerelmek_elbiralasa(kerelmek);
    let mut terv = terv;
    terv.watched
        .retain(|ut| !elutasitasok.iter().any(|elem| elem.utvonal == *ut));
    let mut vegso_sirkovek = regi_sirkovek;
    for sirkov in &terv.tombstones {
        if !vegso_sirkovek.contains(sirkov) {
            vegso_sirkovek.push(sirkov.clone());
        }
    }
    let scan_bajtok = write_scan_list(&scanlista.scanned, &scanlista.excluded, &scanlista.included);
    let sirkov_bajtok = pr_scan::watched::write_watched_folders(&vegso_sirkovek);
    let elnemitott_bajtok = elnemitott
        .iter()
        .map(|kulcs| kulcs.azonosito().to_owned())
        .collect::<Vec<_>>();
    save_folder_manager(
        &terv,
        |bajtok| atomikus_kiiras(gyorstar, FIGYELT_FAJL, bajtok),
        |_| atomikus_kiiras(gyorstar, SIRKOVEK_FAJL, &sirkov_bajtok),
        |bajtok| atomikus_kiiras(gyorstar, ARCKIZARAS_FAJL, bajtok),
        || {
            atomikus_kiiras(gyorstar, SCANLIST_FAJL, &scan_bajtok)?;
            atomikus_kiiras(
                gyorstar,
                ELMENITES_FAJL,
                &pr_scan::watched::write_watched_folders(&elnemitott_bajtok),
            )
        },
    )?;
    Ok(MentesUtan {
        figyelt: terv.watched,
        arckizart: terv.faces_excluded,
        scanlista,
        sirkovek: vegso_sirkovek,
        elnemitott,
        elutasitasok,
    })
}

fn atomikus_kiiras(gyorstar: &Path, nev: &str, bajtok: &[u8]) -> Result<(), String> {
    fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let cel = gyorstar.join(nev);
    let ideiglenes = gyorstar.join(format!("{nev}.tmp.{}", std::process::id()));
    fs::write(&ideiglenes, bajtok)
        .and_then(|()| fs::rename(&ideiglenes, &cel))
        .map_err(|hiba| {
            // a félbemaradt ideiglenes fájl ne maradjon az adatmappában
            let _ = fs::remove_file(&ideiglenes);
            format!("{}: {hiba}", cel.display())
        })
}

fn tartalmaz_arcadatot(ut: &Path) -> bool {
    [".picasa.ini", "Picasa.ini"].iter().any(|nev| {
        fs::read_to_string(ut.join(nev)).is_ok_and(|tartalom| {
            tartalom.lines().any(|sor| {
                sor.trim_start()
                    .strip_prefix("faces=")
                    .is_some_and(|ertek| !ertek.trim().is_empty())
            })
        })
    })
}

fn listat_olvas(ut: &Path) -> Vec<String> {
    fs::read(ut)
        .ok()
        .and_then(|bajtok| pr_scan::watched::read_watched_folders(&bajtok).ok())
        .unwrap_or_default()
}

fn normalizalt(ut: &Path) -> String {
    fs::canonicalize(ut)
        .unwrap_or_else(|_| ut.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tesztek {
    use std::path::PathBuf;

    use super::*;

    fn ideiglenes(nev: &str) -> Result<PathBuf, String> {
        let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-360-{nev}-{}", std::process::id()));
        fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        Ok(mappa)
    }

    /// A felület szála nem old fel útvonalat: a kezdő kijelölést a háttérben futó betöltés
    /// adja, üres figyelt listánál a képtár gyökerének feloldott alakját.
    #[test]
    fn a_kezdo_kijelolest_a_betoltes_adja_feloldott_utvonallal() -> Result<(), String> {
        let alap = ideiglenes("kezdo")?;
        let keptar = alap.join("keptar");
        let adatmappa = alap.join("adatok");
        fs::create_dir_all(&keptar).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
        fs::write(adatmappa.join(FIGYELT_FAJL), []).map_err(|hiba| hiba.to_string())?;
        let kerulo = keptar.join("..").join("keptar");
        let vart = fs::canonicalize(&keptar).map_err(|hiba| hiba.to_string())?;

        let adat = betolt(&kerulo, &adatmappa);
        let _ = fs::remove_dir_all(&alap);

        assert_eq!(adat?.kezdo_kijeloles, vart.to_string_lossy());
        Ok(())
    }
}
