//! A Mappakezelő lemezműveletei (#360). Mind háttérszálon hívandó.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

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
    pub(super) kizart_gyokerek: Vec<String>,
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
    pub(super) kizart_gyokerek: Vec<String>,
    pub(super) sirkovek: Vec<String>,
    pub(super) elnemitott: Vec<Kulcs>,
    /// A mentés közben elutasított figyelési és keresési kérések.
    pub(super) elutasitasok: Vec<Elutasitas>,
}

pub(super) fn betolt(
    gyoker: &Path,
    gyorstar: &Path,
    fa_gyokerek: Option<&[PathBuf]>,
) -> Result<BetoltottAdat, String> {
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
    let kizart_gyokerek =
        crate::munkasok::figyelt_gyokerek::feloldott_kizarasok(&scanlista.excluded);
    let sirkovek = listat_olvas(&gyorstar.join(SIRKOVEK_FAJL));
    let elnemitott = listat_olvas(&gyorstar.join(ELMENITES_FAJL))
        .iter()
        .filter_map(|nev| Kulcs::azonositobol(nev))
        .collect();
    let alap = fa_gyokerek.map_or_else(rendszer_fa_gyokerek, <[PathBuf]>::to_vec);
    let gyokerek = figyelt_utakkal(alap, gyoker, &figyelt);
    let sorok = gyokerek.iter().map(|ut| sor_adat(ut, 0)).collect();
    let arcos_mappak = arcos_mappak_keresese(gyoker, &figyelt);
    Ok(BetoltottAdat {
        figyelt,
        arckizart,
        scanlista,
        kizart_gyokerek,
        sirkovek,
        elnemitott,
        sorok,
        arcos_mappak,
        kezdo_kijeloles,
    })
}

/// Az arcot vagy névcímkét tartalmazó mappák a képtárban és a figyelt gyökerekben. A PicasaPy
/// minden új arckizárásnál kérdez, a képtáron kívüli figyelt gyökérnél is, ezért az ottani
/// arcadat sem maradhat ki a listából.
fn arcos_mappak_keresese(gyoker: &Path, figyelt: &[String]) -> Vec<String> {
    let mut arcos_mappak = Vec::new();
    let mut latott = HashSet::new();
    // a verem tetején a képtár áll, így a lista a képtárral kezdődik
    let mut verem: Vec<PathBuf> = figyelt
        .iter()
        .rev()
        .map(PathBuf::from)
        .chain([gyoker.to_path_buf()])
        .collect();
    while let Some(ut) = verem.pop() {
        let normal = fs::canonicalize(&ut).unwrap_or_else(|_| ut.clone());
        if !latott.insert(normal.clone()) {
            continue;
        }
        let gyerekek = pr_scan::almappak(&normal);
        if tartalmaz_arcadatot(&normal) {
            arcos_mappak.push(normal.to_string_lossy().into_owned());
        }
        verem.extend(gyerekek.into_iter().rev());
    }
    arcos_mappak
}

pub(super) fn gyerek_sorok(ut: &Path, melyseg: i32) -> Vec<SorAdat> {
    mappakezelo_almappak(ut)
        .into_iter()
        .map(|gyerek| sor_adat(&gyerek, melyseg.saturating_add(1)))
        .collect()
}

/// A PicasaPy gyökereinek sorrendjét adja: rendszermappák, majd fájlrendszergyökerek.
fn rendszer_fa_gyokerek() -> Vec<PathBuf> {
    let rendszer = crate::beallitas_tar::rendszermappak_feloldasa();
    let mut utak = Vec::new();
    for ut in [rendszer.desktop, rendszer.mypics, rendszer.mydocs]
        .into_iter()
        .flatten()
    {
        utak.push(PathBuf::from(ut));
    }

    #[cfg(windows)]
    utak.extend(super::meghajtok::windows_gyokerek());

    #[cfg(unix)]
    {
        utak.push(PathBuf::from("/"));
        if let Some(felhasznalo) = std::env::var_os("USER") {
            for szulo in ["/media", "/run/media"] {
                let ut = Path::new(szulo).join(&felhasznalo);
                if ut.is_dir() {
                    utak.push(ut);
                }
            }
        }
    }

    utak
}

/// A gyökerek ismétlés nélkül, utánuk azok a mentett figyelt utak (és a képtár), amelyeket
/// egyik gyökér sem fed le.
fn figyelt_utakkal(alap: Vec<PathBuf>, gyoker: &Path, figyelt: &[String]) -> Vec<PathBuf> {
    let mut utak = alap;
    let mut latott = HashSet::new();
    utak.retain(|ut| {
        let normal = fs::canonicalize(ut).unwrap_or_else(|_| ut.clone());
        let kulcs = utvonal_kulcs(&normal);
        latott.insert(kulcs)
    });
    for ut in figyelt
        .iter()
        .map(PathBuf::from)
        .chain([gyoker.to_path_buf()])
    {
        let normal = fs::canonicalize(&ut).unwrap_or(ut);
        if !normal.is_dir() || utak.iter().any(|gyoker| normal.starts_with(gyoker)) {
            continue;
        }
        if latott.insert(utvonal_kulcs(&normal)) {
            utak.push(normal);
        }
    }
    utak
}

/// Fájlrendszergyökér alatt egy szintet olvas be, rejtett mappákkal együtt; a szimbolikus
/// hivatkozásokat kihagyja, így a fa nem tud hurokba kerülni.
fn mappakezelo_almappak(ut: &Path) -> Vec<PathBuf> {
    let Ok(bejegyzesek) = fs::read_dir(ut) else {
        return Vec::new();
    };
    let mut almappak: Vec<PathBuf> = bejegyzesek
        .filter_map(Result::ok)
        .filter_map(|bejegyzes| {
            bejegyzes
                .file_type()
                .ok()
                .is_some_and(|tipus| tipus.is_dir())
                .then(|| bejegyzes.path())
        })
        .collect();
    almappak.sort_by_key(|ut| {
        ut.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    });
    almappak
}

fn utvonal_kulcs(ut: &Path) -> String {
    let ut = ut.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        ut.to_lowercase()
    } else {
        ut
    }
}

fn sor_adat(ut: &Path, melyseg: i32) -> SorAdat {
    let normal = fs::canonicalize(ut).unwrap_or_else(|_| ut.to_path_buf());
    let nev = normal
        .file_name()
        .map(|resz| resz.to_string_lossy().into_owned())
        .filter(|nev| !nev.is_empty())
        .unwrap_or_else(|| normal.display().to_string());
    let van_gyerek = !mappakezelo_almappak(&normal).is_empty();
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
/// beolvasás már ismeri. A mentett scanlist kizárt mappái és a fájuk kimaradnak.
pub(super) fn ujakat_beolvas(
    kerelmek: &[(Kerelem, String)],
    elutasitasok: &[Elutasitas],
    gyoker: &Path,
    kizart: &[String],
) -> Vec<Mappa> {
    let kizart: Vec<PathBuf> = kizart.iter().map(PathBuf::from).collect();
    let mut mappak: Vec<Mappa> = kerelmek
        .iter()
        .map(|(_, ut)| ut)
        .filter(|ut| !elutasitasok.iter().any(|elem| elem.utvonal == **ut))
        .filter(|ut| !Path::new(ut).starts_with(gyoker))
        .flat_map(|ut| pr_scan::fa_beolvas_kizarasokkal(Path::new(ut), &kizart))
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
    let kizart_gyokerek =
        crate::munkasok::figyelt_gyokerek::feloldott_kizarasok(&scanlista.excluded);
    let sirkov_bajtok = pr_scan::watched::write_watched_folders(&vegso_sirkovek);
    let elnemitott_bajtok = elnemitott
        .iter()
        .map(|kulcs| kulcs.azonosito().to_owned())
        .collect::<Vec<_>>();
    // Előbb minden tartalom és ideiglenes fájl elkészül: ha egy írás bukik, egyetlen beállításfájl
    // sem változik. Csak ezután jön a csere; ha az bukik, a hiba megjelenik (teljes visszagörgetés
    // nincs, a korábban már cserélt fájlok az újak maradnak).
    let mut tartalmak = vec![
        (
            FIGYELT_FAJL,
            pr_scan::watched::write_watched_folders(&terv.watched),
        ),
        (SIRKOVEK_FAJL, sirkov_bajtok),
    ];
    if terv.faces_dirty() {
        tartalmak.push((
            ARCKIZARAS_FAJL,
            pr_scan::exclude::write_exclude_folders(&terv.faces_excluded),
        ));
    }
    tartalmak.push((SCANLIST_FAJL, scan_bajtok));
    tartalmak.push((
        ELMENITES_FAJL,
        pr_scan::watched::write_watched_folders(&elnemitott_bajtok),
    ));
    let kesz = fajlokat_elokeszit(gyorstar, &tartalmak)?;
    let csere = |nev: &str| kesz.csere(nev);
    let eredmeny = save_folder_manager(
        &terv,
        |_| csere(FIGYELT_FAJL),
        |_| csere(SIRKOVEK_FAJL),
        |_| csere(ARCKIZARAS_FAJL),
        || {
            csere(SCANLIST_FAJL)?;
            csere(ELMENITES_FAJL)
        },
    );
    kesz.takarit();
    eredmeny?;
    Ok(MentesUtan {
        figyelt: terv.watched,
        arckizart: terv.faces_excluded,
        scanlista,
        kizart_gyokerek,
        sirkovek: vegso_sirkovek,
        elnemitott,
        elutasitasok,
    })
}

/// A mentés elkészült, de még nem cserélt fájljai: az ideiglenes fájl a cél mellett vár.
struct Elokeszitett {
    fajlok: Vec<(&'static str, PathBuf, PathBuf)>,
}

/// Minden fájl tartalmát ideiglenes fájlba írja. Ha egy írás bukik, az addigi ideiglenes fájlok
/// törlődnek, és a cél egyik fájlja sem változik.
fn fajlokat_elokeszit(
    gyorstar: &Path,
    tartalmak: &[(&'static str, Vec<u8>)],
) -> Result<Elokeszitett, String> {
    fs::create_dir_all(gyorstar).map_err(|hiba| hiba.to_string())?;
    let mut kesz = Elokeszitett { fajlok: Vec::new() };
    for (nev, bajtok) in tartalmak {
        let cel = gyorstar.join(nev);
        let ideiglenes = gyorstar.join(format!("{nev}.tmp.{}", std::process::id()));
        // a félbemaradt ideiglenes fájl is a takarítandók közé kerül
        kesz.fajlok.push((*nev, cel.clone(), ideiglenes.clone()));
        if let Err(hiba) = fs::write(&ideiglenes, bajtok) {
            kesz.takarit();
            return Err(format!("{}: {hiba}", cel.display()));
        }
    }
    Ok(kesz)
}

impl Elokeszitett {
    /// Az ideiglenes fájlt a helyére cseréli; a nem készített fájlnál (például az arckizárási
    /// listánál, ha nem változott) nincs teendő.
    fn csere(&self, nev: &str) -> Result<(), String> {
        let Some((_, cel, ideiglenes)) = self.fajlok.iter().find(|(kulcs, _, _)| *kulcs == nev)
        else {
            return Ok(());
        };
        fs::rename(ideiglenes, cel).map_err(|hiba| format!("{}: {hiba}", cel.display()))
    }

    /// A cserére nem került ideiglenes fájlok törlése; a már cserélt fájl nem létezik.
    fn takarit(&self) {
        for (_, _, ideiglenes) in &self.fajlok {
            let _ = fs::remove_file(ideiglenes);
        }
    }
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
#[path = "mappakezelo_mentes_tesztek.rs"]
mod mentes_tesztek;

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

        let adat = betolt(&kerulo, &adatmappa, None);
        let _ = fs::remove_dir_all(&alap);

        assert_eq!(adat?.kezdo_kijeloles, vart.to_string_lossy());
        Ok(())
    }

    /// A futtatott PicasaPy a képtáron kívüli figyelt gyökér arckizárásánál is kérdez, ezért az
    /// ottani arcadat is a listába kerül; a sem képtárban, sem figyelt gyökérben nem álló mappa
    /// nem, hogy a keresés ne járja be a teljes lemezt.
    #[test]
    fn az_arcos_mappak_a_keptarat_es_a_figyelt_gyokereket_is_bejarjak() -> Result<(), String> {
        let alap = ideiglenes("arcos")?;
        let adatmappa = alap.join("adatok");
        let arcos = ["keptar/a", "kulso/b/c", "kulso", "masik/d"];
        for mappa in arcos {
            let ut = alap.join(mappa);
            fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            fs::write(ut.join(".picasa.ini"), "[x.jpg]\r\nfaces=rect64(1),ff\r\n")
                .map_err(|hiba| hiba.to_string())?;
        }
        fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
        let keptar = fs::canonicalize(alap.join("keptar")).map_err(|hiba| hiba.to_string())?;
        let kulso = fs::canonicalize(alap.join("kulso")).map_err(|hiba| hiba.to_string())?;
        let figyelt = [keptar.to_string_lossy(), kulso.to_string_lossy()].map(String::from);
        fs::write(
            adatmappa.join(FIGYELT_FAJL),
            pr_scan::watched::write_watched_folders(&figyelt),
        )
        .map_err(|hiba| hiba.to_string())?;

        let adat = betolt(&keptar, &adatmappa, Some(std::slice::from_ref(&keptar)));
        let _ = fs::remove_dir_all(&alap);

        let mut kapott = adat?.arcos_mappak;
        kapott.sort();
        let mut vart: Vec<String> = [keptar.join("a"), kulso.clone(), kulso.join("b/c")]
            .iter()
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect();
        vart.sort();
        assert_eq!(kapott, vart);
        Ok(())
    }
}
