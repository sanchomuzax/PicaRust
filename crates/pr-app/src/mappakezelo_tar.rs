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
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use crate::munkasok::{Mappa, ARCKIZARAS_FAJL};

use super::gyokerek::{rendszer_gyokerek, FaGyoker, IsmertGyoker, MeghajtoGyoker};

const FIGYELT_FAJL: &str = "watchedfolders.txt";
const SIRKOVEK_FAJL: &str = "mappakezelo_sirkovek.txt";
const ELMENITES_FAJL: &str = "mappakezelo_elnemites.txt";

pub(super) struct BetoltottAdat {
    pub(super) figyelt: Vec<String>,
    pub(super) arckizart: Vec<String>,
    pub(super) scanlista: ScanList,
    pub(super) kizart_gyokerek: Vec<String>,
    /// A láthatóság befoglaló bejegyzései feloldva (#662).
    pub(super) befoglalo_gyokerek: Vec<String>,
    /// A láthatóság kizárt bejegyzései feloldva, a sírkövekkel (#1083).
    pub(super) lathatosag_kizart: Vec<String>,
    pub(super) elnemitott: Vec<Kulcs>,
    pub(super) sorok: Vec<SorAdat>,
    pub(super) arcos_mappak: Vec<String>,
    /// A névvel megjelenő gyökerek: alattuk a figyelt mappa rövid úton látszik (#662).
    pub(super) ismert_gyokerek: Vec<IsmertGyoker>,
    /// A betöltéskor nem létező vagy épp nem elérhető figyelt mappák (#662).
    pub(super) hianyzo_figyelt: Vec<String>,
    /// A betöltés utáni kijelölés: az első figyelt mappa, ennek híján a képtár gyökere.
    pub(super) kezdo_kijeloles: String,
}

#[derive(Clone)]
pub(super) struct SorAdat {
    pub(super) nev: String,
    pub(super) ut: String,
    /// A sor ikonja a felületen; az üres érték a közönséges mappa.
    pub(super) ikon: &'static str,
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
    /// A láthatóság befoglaló bejegyzései feloldva; a mentés szála tölti ki a képtár gyökerével
    /// (#662).
    pub(super) befoglalo_gyokerek: Vec<String>,
    pub(super) sirkovek: Vec<String>,
    /// A láthatóság kizárt bejegyzései feloldva, a sírkövekkel (#1083).
    pub(super) lathatosag_kizart: Vec<String>,
    pub(super) elnemitott: Vec<Kulcs>,
    /// A mentés közben elutasított figyelési és keresési kérések.
    pub(super) elutasitasok: Vec<Elutasitas>,
    /// A némán kihagyott egyszeri keresések: beolvasni sem kell őket újra (#1116).
    pub(super) kihagyottak: Vec<String>,
}

impl MentesUtan {
    /// A mentett állapot a befoglaló bejegyzésekkel. Háttérszálon hívandó.
    pub(super) fn befoglalokkal(self, gyoker: &Path) -> Self {
        let (befoglalo_gyokerek, lathatosag_kizart) =
            crate::munkasok::figyelt_gyokerek::lathatosagi_listak(
                gyoker,
                &self.figyelt,
                &self.scanlista,
                &self.sirkovek,
            );
        Self {
            befoglalo_gyokerek,
            lathatosag_kizart,
            ..self
        }
    }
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
    let (befoglalo_gyokerek, lathatosag_kizart) =
        crate::munkasok::figyelt_gyokerek::lathatosagi_listak(
            gyoker,
            &figyelt,
            &scanlista,
            &crate::munkasok::figyelt_gyokerek::sirkovek(gyorstar),
        );
    let elnemitott = listat_olvas(&gyorstar.join(ELMENITES_FAJL))
        .iter()
        .filter_map(|nev| Kulcs::azonositobol(nev))
        .collect();
    let alap = fa_gyokerek.map_or_else(rendszer_fa_gyokerek, |utak| {
        utak.iter().cloned().map(FaGyoker::mappa).collect()
    });
    let gyokerek = figyelt_utakkal(alap, gyoker, &figyelt);
    let sorok: Vec<SorAdat> = gyokerek.iter().map(gyoker_sor).collect();
    let ismert_gyokerek = gyokerek
        .iter()
        .zip(&sorok)
        .filter_map(|(gyoker, sor)| {
            gyoker.nev.map(|nev| IsmertGyoker {
                nev: nev.to_owned(),
                ut: sor.ut.clone(),
            })
        })
        .collect();
    let hianyzo_figyelt = figyelt
        .iter()
        .filter(|ut| !Path::new(ut).is_dir())
        .cloned()
        .collect();
    let arcos_mappak = arcos_mappak_keresese(gyoker, &figyelt);
    Ok(BetoltottAdat {
        figyelt,
        arckizart,
        scanlista,
        kizart_gyokerek,
        befoglalo_gyokerek,
        lathatosag_kizart,
        elnemitott,
        sorok,
        arcos_mappak,
        ismert_gyokerek,
        hianyzo_figyelt,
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
        let normal = feloldott_utvonal(&ut);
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

/// Az eredeti gyökereinek sorrendjét adja: rendszermappák a rendszer valódi helyén, majd a
/// fájlrendszergyökerek (picasa-mappakezelo.md 4.1).
fn rendszer_fa_gyokerek() -> Vec<FaGyoker> {
    let rendszer = crate::beallitas_tar::rendszermappak_feloldasa();
    rendszer_gyokerek(&rendszer, fajlrendszer_gyokerek())
}

fn fajlrendszer_gyokerek() -> Vec<MeghajtoGyoker> {
    let mut utak = Vec::new();

    #[cfg(windows)]
    utak.extend(super::meghajtok::windows_gyokerek());

    #[cfg(unix)]
    {
        utak.push(MeghajtoGyoker {
            ut: PathBuf::from("/"),
            halozati: false,
            megosztas: None,
        });
        if let Some(felhasznalo) = std::env::var_os("USER") {
            for szulo in ["/media", "/run/media"] {
                let ut = Path::new(szulo).join(&felhasznalo);
                if ut.is_dir() {
                    utak.push(MeghajtoGyoker {
                        ut,
                        halozati: false,
                        megosztas: None,
                    });
                }
            }
        }
    }

    utak
}

/// A gyökerek ismétlés nélkül, utánuk azok a mentett figyelt utak (és a képtár), amelyeket
/// egyik gyökér sem fed le.
fn figyelt_utakkal(alap: Vec<FaGyoker>, gyoker: &Path, figyelt: &[String]) -> Vec<FaGyoker> {
    let mut utak = alap;
    let mut latott = HashSet::new();
    utak.retain(|elem| {
        let normal = feloldott_utvonal(&elem.ut);
        let kulcs = utvonal_kulcs(&normal);
        latott.insert(kulcs)
    });
    for ut in figyelt
        .iter()
        .map(PathBuf::from)
        .chain([gyoker.to_path_buf()])
    {
        let normal = feloldott_utvonal(&ut);
        if !normal.is_dir() || utak.iter().any(|gyoker| normal.starts_with(&gyoker.ut)) {
            continue;
        }
        if latott.insert(utvonal_kulcs(&normal)) {
            utak.push(FaGyoker::mappa(normal));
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

/// A gyökér sora: a rendszermappa a magyar nevén, a meghajtó az útvonalán látszik.
fn gyoker_sor(gyoker: &FaGyoker) -> SorAdat {
    let sor = sor_adat(&gyoker.ut, 0);
    SorAdat {
        nev: gyoker
            .felirat
            .clone()
            .or_else(|| gyoker.nev.map(str::to_owned))
            .unwrap_or_else(|| sor.nev.clone()),
        ikon: gyoker.ikon,
        ..sor
    }
}

fn sor_adat(ut: &Path, melyseg: i32) -> SorAdat {
    let normal = feloldott_utvonal(ut);
    let nev = normal
        .file_name()
        .map(|resz| resz.to_string_lossy().into_owned())
        .filter(|nev| !nev.is_empty())
        .unwrap_or_else(|| normal.display().to_string());
    let van_gyerek = !mappakezelo_almappak(&normal).is_empty();
    SorAdat {
        nev,
        ut: normal.to_string_lossy().into_owned(),
        ikon: "",
        melyseg,
        van_gyerek,
        nyitva: false,
        gyerekek_betoltve: false,
        betoltes: false,
        gyerekek: Vec::new(),
    }
}

/// Az OK figyelési és egyszeri keresési kéréseinek elbírálása (#335): a közben eltűnt mappa
/// elutasítást kap. A figyelt mappa alatti új mappa is felvehető (spec 14.2), ezért csak a
/// pontosan figyelt gyökér számít már figyeltnek: annak egyszeri keresése akkor is néma kihagyás, ha a mappa
/// nem érhető el, ahogy a PicasaPy teszi (#1213).
fn kerelmek_elbiralasa(
    kerelmek: &[(Kerelem, String)],
    figyelt: &[String],
) -> (Vec<Elutasitas>, Vec<String>) {
    let kulcs = |ut: &str| {
        let kulcs = utvonal_kulcs(Path::new(ut));
        kulcs.trim_end_matches('/').to_owned()
    };
    let figyelt: Vec<String> = figyelt.iter().map(|ut| kulcs(ut)).collect();
    let mut elutasitasok = Vec::new();
    let mut kihagyottak = Vec::new();
    for (kerelem, ut) in kerelmek {
        let teny = MappaTeny {
            mar_figyelt: matches!(kerelem, Kerelem::EgyszeriKereses)
                && figyelt.contains(&kulcs(ut)),
            mappa: Path::new(ut).is_dir(),
            ..MappaTeny::default()
        };
        match beadas_dontes(*kerelem, ut, teny) {
            Dontes::Elutasit(elutasitas) => elutasitasok.push(elutasitas),
            // a kihagyott kérés nem felvétel: a sírkövei sem törlődhetnek miatta (#1116)
            Dontes::Kihagy => kihagyottak.push(ut.clone()),
            _ => {}
        }
    }
    (elutasitasok, kihagyottak)
}

/// Az elfogadott kérések mappáinak beolvasása, ha a képtár bejárása nem éri el őket: a képtáron
/// kívüliek, és a képtár alattiak közül azok, amelyek fölött kizárt mappa áll (#662). A többit
/// az induló beolvasás már ismeri. A mentett scanlist kizárt mappái és a fájuk kimaradnak.
pub(super) fn ujakat_beolvas(
    kerelmek: &[(Kerelem, String)],
    elutasitasok: &[Elutasitas],
    kihagyottak: &[String],
    gyoker: &Path,
    kizart: &[String],
    korabban_kizart: &[String],
) -> Vec<Mappa> {
    let kizart: Vec<PathBuf> = kizart.iter().map(PathBuf::from).collect();
    let szabaly = pr_scan::Lathatosag::uj(
        Vec::<PathBuf>::new(),
        kizart.iter().map(|ut| feloldott_utvonal(ut)),
    );
    let gyoker_feloldva = feloldott_utvonal(gyoker);
    let keptar_eleri = |ut: &str| {
        let nyers = Path::new(ut);
        let normal = feloldott_utvonal(nyers);
        (keptar_gyoker_alatt(nyers, gyoker) || keptar_gyoker_alatt(&normal, &gyoker_feloldva))
            && szabaly.bejaras_eleri(&gyoker_feloldva, &normal)
    };
    let mut mappak: Vec<Mappa> = kerelmek
        .iter()
        .map(|(_, ut)| ut)
        .filter(|ut| !elutasitasok.iter().any(|elem| elem.utvonal == **ut))
        .filter(|ut| !kihagyottak.contains(ut))
        .filter(|ut| !keptar_eleri(ut))
        .flat_map(|ut| pr_scan::fa_beolvas_kizarasokkal(Path::new(ut), &kizart))
        .collect();
    // A most már járható régi kizárás alatti fa hiányzott az előző képtár-beolvasásból. Az OK-ra
    // indított teljes gyökérfrissítés csak a következő figyelőkörben futna, ezért ezeket a
    // feloldott gyökereket itt azonnal újra be kell olvasni.
    for ut in korabban_kizart
        .iter()
        .map(|ut| feloldott_utvonal(Path::new(ut)))
        .filter(|ut| szabaly.bejaras_eleri(&gyoker_feloldva, ut))
    {
        mappak.extend(pr_scan::fa_beolvas_kizarasokkal(&ut, &kizart));
    }
    mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
    mappak
}

/// A kért mappa a képtár útvonala alatt van. Külön függvény, hogy a Windows mentett alakjainak
/// összevetése fájlrendszer nélkül is próbálható legyen.
fn keptar_gyoker_alatt(ut: &Path, gyoker: &Path) -> bool {
    let ut = ut.to_string_lossy();
    let gyoker = gyoker.to_string_lossy();
    crate::mappakezelo_utvonalak::windows_alatt(&ut, &gyoker)
        .unwrap_or_else(|| Path::new(ut.as_ref()).starts_with(Path::new(gyoker.as_ref())))
}

pub(crate) fn mentes_vegrehajtasa(
    gyoker: &Path,
    gyorstar: &Path,
    terv: MappakezeloMentesiTerv,
    kerelmek: &[(Kerelem, String)],
    scanlista_betolteskor: ScanList,
    scanlista: ScanList,
    elnemitott: Vec<Kulcs>,
) -> Result<MentesUtan, String> {
    let _scanlista_zar = crate::beallitas_tar::scanlista_iras_zar();
    let (elutasitasok, kihagyottak) = kerelmek_elbiralasa(kerelmek, &terv.watched);
    let mut terv = terv;
    terv.watched
        .retain(|ut| !elutasitasok.iter().any(|elem| elem.utvonal == *ut));
    // A most felvett mappák sírkövei törlődnek (#1083): felvétel az, ami új a
    // mentett listák mellett, vagy nem elutasított kérelem.
    let regi_scanlista = scanlista_beolvas(gyorstar);
    let mut scanlista = scanlista_osszevonasa(&scanlista_betolteskor, &scanlista, &regi_scanlista);
    // fájl híján a képtár gyökere a figyelt mappa, tehát az sem új felvétel
    let regi_figyelt = crate::beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker);
    let mut felvett: Vec<String> = kerelmek
        .iter()
        .filter(|(_, ut)| {
            !elutasitasok.iter().any(|elem| elem.utvonal == *ut) && !kihagyottak.contains(ut)
        })
        .map(|(_, ut)| ut.clone())
        .collect();
    for (ujak, regiek) in [
        (&terv.watched, &regi_figyelt),
        (&scanlista.included, &regi_scanlista.included),
        (&scanlista.scanned, &regi_scanlista.scanned),
    ] {
        // a betöltés feloldott alakra hozza a listát, a lemezen a nyers alak is állhat
        let regiek: Vec<PathBuf> = regiek
            .iter()
            .map(|ut| feloldott_utvonal(Path::new(ut)))
            .collect();
        felvett.extend(
            ujak.iter()
                .filter(|ut| !regiek.contains(&feloldott_utvonal(Path::new(ut))))
                .cloned(),
        );
    }
    // az eltávolított mappa külön felvett almappái is lekerülnek a listákról, kivéve amit a
    // felhasználó most kért: különben a listán maradva visszatérnének (#1205)
    for lista in [
        &mut terv.watched,
        &mut scanlista.included,
        &mut scanlista.scanned,
    ] {
        lista.retain(|ut| {
            felvett.contains(ut)
                || !crate::munkasok::figyelt_gyokerek::sirko_alatt(Path::new(ut), &terv.tombstones)
        });
    }
    // a lemez mostani listája számít: a megnyitás óta behúzott mappa sírköve már nincs meg
    let mut vegso_sirkovek = crate::munkasok::figyelt_gyokerek::sirkovek(gyorstar);
    for sirkov in &terv.tombstones {
        if !vegso_sirkovek.contains(sirkov) {
            vegso_sirkovek.push(sirkov.clone());
        }
    }
    vegso_sirkovek.retain(|sirko| {
        terv.tombstones.contains(sirko)
            || !felvett.iter().any(|ut| {
                crate::munkasok::figyelt_gyokerek::sirko_alatt(
                    Path::new(sirko),
                    std::slice::from_ref(ut),
                )
            })
    });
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
        befoglalo_gyokerek: Vec::new(),
        sirkovek: vegso_sirkovek,
        lathatosag_kizart: Vec::new(),
        elnemitott,
        elutasitasok,
        kihagyottak,
    })
}

/// A Mappakezelő nyitása óta érkezett lemezváltozásokat megtartja, és a felhasználó módosításait
/// a betöltéskori állapothoz képest alkalmazza a friss listára.
fn scanlista_osszevonasa(alap: &ScanList, sajat: &ScanList, friss: &ScanList) -> ScanList {
    fn osszevonas(alap: &[String], sajat: &[String], friss: &[String]) -> Vec<String> {
        let mut vegso: Vec<String> = friss
            .iter()
            .filter(|ut| alap.contains(ut) == sajat.contains(ut))
            .cloned()
            .collect();
        for ut in sajat {
            if !alap.contains(ut) && !vegso.contains(ut) {
                vegso.push(ut.clone());
            }
        }
        vegso
    }
    ScanList {
        scanned: osszevonas(&alap.scanned, &sajat.scanned, &friss.scanned),
        excluded: osszevonas(&alap.excluded, &sajat.excluded, &friss.excluded),
        included: osszevonas(&alap.included, &sajat.included, &friss.included),
    }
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
    feloldott_utvonal(ut).to_string_lossy().into_owned()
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
        let vart = feloldott_utvonal(&keptar);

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
        let keptar = feloldott_utvonal(&alap.join("keptar"));
        let kulso = feloldott_utvonal(&alap.join("kulso"));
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
        let mut vart: Vec<String> = [keptar.join("a"), kulso.clone(), kulso.join("b").join("c")]
            .iter()
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect();
        vart.sort();
        assert_eq!(kapott, vart);
        Ok(())
    }

    /// A már nem létező figyelt mappa a listán marad, de jelzést kap; a névvel megjelenő gyökér
    /// a magyar nevén és a saját ikonjával áll a fában, és ismert gyökérként a figyelt lista
    /// rövid útjait adja (#662).
    #[test]
    fn a_betoltes_jelzi_a_hianyzo_figyelt_mappat_662() -> Result<(), String> {
        let alap = ideiglenes("662-hianyzo")?;
        let adatmappa = alap.join("adatok");
        let keptar = alap.join("keptar");
        fs::create_dir_all(keptar.join("megvan")).map_err(|hiba| hiba.to_string())?;
        fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
        let keptar = feloldott_utvonal(&keptar);
        let megvan = keptar.join("megvan").to_string_lossy().into_owned();
        let eltunt = keptar.join("eltunt").to_string_lossy().into_owned();
        fs::write(
            adatmappa.join(FIGYELT_FAJL),
            pr_scan::watched::write_watched_folders(&[megvan.clone(), eltunt.clone()]),
        )
        .map_err(|hiba| hiba.to_string())?;

        let adat = betolt(&keptar, &adatmappa, Some(std::slice::from_ref(&keptar)));
        let sor = gyoker_sor(&FaGyoker {
            ut: keptar.clone(),
            nev: Some("Képek"),
            felirat: None,
            ikon: super::super::gyokerek::IKON_KEPEK,
        });
        let _ = fs::remove_dir_all(&alap);

        let adat = adat?;
        assert_eq!(adat.figyelt, vec![megvan, eltunt.clone()]);
        assert_eq!(adat.hianyzo_figyelt, vec![eltunt]);
        // a próbagyökér közönséges mappa: nincs neve, ezért rövid utat sem ad
        assert!(adat.ismert_gyokerek.is_empty());
        assert_eq!((sor.nev.as_str(), sor.ikon), ("Képek", "kepek"));
        assert_eq!(sor.ut, keptar.to_string_lossy());
        Ok(())
    }
}
