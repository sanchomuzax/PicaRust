//! A mappafejlécek leírása (#414): olvasás a háttérszálon, a szerkesztett leírás sorosított
//! mentése. A `.picasa.ini`-t csak a `pr-ini` írja, a felület szála nem végez lemezműveletet.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pr_ini::folder_category::{read_folder_category, FOLDER_SECTION};

use super::{Eredmeny, Foto, Mappa, INDEX_FAJL};
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::oldalsav_felulet::gyujtemenyek::kovetes::MappaKategoriak;
use crate::{naplo, prioritas};

/// Kilépéskor ennyit vár a még függő mentések lezárására.
const LEZARASI_VARAKOZAS: Duration = Duration::from_millis(500);

/// A nem üres mappaleírások és a gyűjtemény-besorolások, mappaútvonal szerint. A hívó
/// háttérszál, mert minden mappa `.picasa.ini` fájlját megnyitja.
pub(super) fn mappa_leirasok_olvas(mappak: &[Mappa], index_ut: Option<&Path>) -> Eredmeny {
    let olvasva = Instant::now();
    let mut leirasok = HashMap::new();
    let mut ertekek = HashMap::new();
    let mut olvasott = HashSet::new();
    let mut hianyzo = Vec::new();
    for mappa in mappak {
        if !olvasott.insert(&mappa.ut) {
            continue;
        }
        let ini_ut = mappa.ut.join(".picasa.ini");
        let Ok(ini) = pr_ini::iras::betolt_vagy_ures(&ini_ut) else {
            hianyzo.push(mappa.ut.clone());
            continue;
        };
        if !mappa.ut.is_dir() || pr_scan::ures_vagy_olvashatatlan(&mappa.ut) {
            // elérhetetlen mappa leírása és besorolása az indexből él tovább (#1021)
            hianyzo.push(mappa.ut.clone());
            continue;
        }
        let leiras = ini
            .section(FOLDER_SECTION)
            .and_then(|szakasz| szakasz.get("description"))
            .filter(|szoveg| !szoveg.is_empty());
        if let Some(szoveg) = leiras {
            leirasok.insert(mappa.ut.clone(), szoveg.to_owned());
        }
        let kategoria = read_folder_category(&ini);
        // a közben elérhetetlenné vált mappa vagy ini besorolása nem tűnik el, csak nem ismert
        if kategoria.is_some() || (mappa.ut.is_dir() && !ini_ut.is_dir()) {
            ertekek.insert(mappa.ut.clone(), kategoria);
        }
    }
    if let Some(index_ut) = index_ut.filter(|_| {
        !hianyzo.is_empty()
            && hianyzo.iter().any(|ut| {
                // csak akkor nyitjuk az indexet, ha van képe a listán maradt mappának
                mappak
                    .iter()
                    .any(|mappa| &mappa.ut == ut && !mappa.fotok.is_empty())
            })
    }) {
        let _sor = crate::index_sor::sorra_var(index_ut);
        if let Ok(index) = pr_index::Index::megnyit(index_ut) {
            if let Ok(tarolt) = index.mappa_leirasok() {
                for ut in hianyzo {
                    if let Some((leiras, kategoria)) = tarolt.get(&ut) {
                        if let Some(szoveg) = leiras {
                            leirasok.insert(ut.clone(), szoveg.clone());
                        }
                        ertekek.insert(ut, kategoria.clone());
                    }
                }
            }
        }
    }
    Eredmeny::MappaLeirasok {
        leirasok,
        kategoriak: MappaKategoriak { olvasva, ertekek },
    }
}

/// A most nem elérhető mappák a képtárból, háttérszálon mérve (#1021): a leválasztott
/// gyökér, a hiányzó vagy nem listázható mappa, és az üresen maradt csatolási pont,
/// amelynek a közvetlen képei csak a visszatartott listában vannak meg. A beágyazott
/// csatolás alatt álló mappa is jelölt, ha egy őse üres csatolási pont; a nem
/// listázható ős önmagában nem jelöli a részfát. A
/// közönséges, olvasható üres mappa kép nélkül nem kerül a listára, ezért nem jelölt.
/// A PicasaPy `offline` jelölése.
pub(crate) fn elerhetetlen_mappak(mappak: &[Mappa]) -> HashSet<PathBuf> {
    // az ősök vizsgálata gyorsítótárazott: közös ős vizsgálata körönként egyszer fut
    let mut os_gyorsitar: HashMap<PathBuf, bool> = HashMap::new();
    mappak
        .iter()
        .filter(|mappa| !mappa.fotok.is_empty())
        .filter(|mappa| {
            !mappa.ut.is_dir()
                || pr_scan::ures_vagy_olvashatatlan(&mappa.ut)
                || mappa.ut.ancestors().skip(1).any(|os| {
                    *os_gyorsitar
                        .entry(os.to_path_buf())
                        .or_insert_with(|| pr_scan::ures_csatolasi_pont(os))
                })
        })
        .map(|mappa| mappa.ut.clone())
        .collect()
}

/// Igaz, ha a hiányzó mappa képei egyértelműen egy testvér mappában vannak, tehát
/// átnevezték, nem a meghajtó vált le (#1021, a PicasaPy testvér vizsgálata). A
/// hiányzó ős szülője nem üres és olvasható, és pontosan egy testvér azonos
/// relatív mappájában megvan minden közvetlen képnév. Leválasztott meghajtónál a
/// szülő másik mappája nem tartalmazza a képeket, a régi név megmarad.
pub(super) fn atnevezett_testver_miatt_kikerul(regi: &Mappa) -> bool {
    if regi.fotok.is_empty() || regi.ut.is_dir() {
        return false;
    }
    let nevek: HashSet<_> = regi
        .fotok
        .iter()
        .filter_map(|foto| foto.ut.file_name().map(|nev| nev.to_owned()))
        .collect();
    if nevek.is_empty() {
        return false;
    }
    // a legmagasabb hiányzó ős, amelynek a szülője jelen van
    let Some(hianyzo) = regi
        .ut
        .ancestors()
        .filter(|os| !os.is_dir() && pr_scan::szulo_elerheto(os))
        .last()
    else {
        return false;
    };
    let Some(szulo) = hianyzo.parent() else {
        return false;
    };
    let Ok(relativ) = regi.ut.strip_prefix(hianyzo) else {
        return false;
    };
    let Ok(testverek) = std::fs::read_dir(szulo) else {
        return false;
    };
    let talalatok = testverek
        .flatten()
        .filter(|bejegyzes| bejegyzes.path() != hianyzo)
        .filter(|bejegyzes| {
            let jelolt = bejegyzes.path().join(relativ);
            std::fs::read_dir(&jelolt).is_ok_and(|tartalom| {
                let meglevok: HashSet<_> = tartalom
                    .flatten()
                    .filter(|fajl| fajl.path().is_file())
                    .map(|fajl| fajl.file_name())
                    .collect();
                nevek.is_subset(&meglevok)
            })
        })
        .count();
    talalatok == 1
}

/// Induláskor az indexből visszavett mappák (#1021): a bejárás nem találta őket, de a
/// figyelt gyökere lecsatolva áll, vagy egy fölötte álló mappa üres csatolási pont, illetve nem
/// listázható. A képeikkel együtt kerülnek az induló listára, így jelölve látszanak, és
/// az indexfrissítés sem törli őket, ahogy a PicasaPy `offline` jelölése tartja meg őket.
/// A ténylegesen törölt mappa, amelynek az ősei elérhetők, nem kerül vissza.
/// Háttérszálon hívandó: az indexet olvassa.
pub(crate) fn indexbol_megtartott_mappak(
    gyorstar: &Path,
    jeloltek: &[String],
    kizart: &[String],
    talalt: &[Mappa],
) -> Vec<Mappa> {
    let index_ut = gyorstar.join(INDEX_FAJL);
    if !index_ut.exists() {
        return Vec::new();
    }
    let _sor = crate::index_sor::sorra_var(&index_ut);
    let Ok(index) = pr_index::Index::megnyit(&index_ut) else {
        return Vec::new();
    };
    let Ok(sorok) = index.mappak() else {
        return Vec::new();
    };
    let gyokerek: Vec<PathBuf> = jeloltek.iter().map(PathBuf::from).collect();
    let szabaly =
        pr_scan::Lathatosag::uj(gyokerek.iter().cloned(), kizart.iter().map(PathBuf::from));
    let talalt_utak: HashSet<&Path> = talalt.iter().map(|mappa| mappa.ut.as_path()).collect();
    let mut megtartott = Vec::new();
    for sor in sorok {
        if sor.kep_db == 0
            || talalt_utak.contains(sor.ut.as_path())
            || !gyokerek.iter().any(|gyoker| sor.ut.starts_with(gyoker))
            || !szabaly.latszik(&sor.ut)
            || !levalasztott_os(&sor.ut, &gyokerek)
        {
            continue;
        }
        let Ok(kepek) = index.kepek(&sor.ut) else {
            continue;
        };
        if kepek.is_empty() {
            continue;
        }
        let mappa = Mappa {
            nev: sor.nev,
            fotok: kepek
                .into_iter()
                .map(|kep| Foto {
                    ut: kep.ut,
                    meret: kep.meret,
                    mtime_ns: kep.mtime_ns,
                })
                .collect(),
            ut: sor.ut,
        };
        if !atnevezett_testver_miatt_kikerul(&mappa) {
            megtartott.push(mappa);
        }
    }
    megtartott
}

/// Igaz, ha a mappa egy lecsatolt figyelt gyökér alatt áll, maga nem elérhető, vagy
/// egy őse üres csatolási pont (#1021). A nem listázható ős önmagában nem tart meg. A gyökér üresen maradt csatolási
/// pontként is visszatart, a szülőjével azonos eszközön is. A hiányzó gyökér is
/// visszatart akkor is, ha a szülője nem üres, ahogy a PicasaPy gyökér szabálya:
/// a levált meghajtó szülője nem üres. Az átnevezést a testvér vizsgálat dönti el.
fn levalasztott_os(ut: &Path, gyokerek: &[PathBuf]) -> bool {
    ut.ancestors().any(|os| {
        let gyoker_baja = gyokerek.iter().any(|gyoker| gyoker == os)
            && (pr_scan::ures_vagy_olvashatatlan(os) || !os.is_dir());
        gyoker_baja
            || (os == ut && pr_scan::levalasztottnak_latszik(os))
            || (os != ut && pr_scan::ures_csatolasi_pont(os))
    })
}

/// A figyelő elérhetetlen mérés legfeljebb tíz másodpercenként fut, és csak változásnál
/// ad üzenetet (#1021). Az első mérés mindig üzen: az induláskor küldött jelölés így nem
/// ragadhat be, ha a mappa a figyelő első mérése előtt visszatér.
#[derive(Default)]
pub(crate) struct ElerhetetlenFigyelo {
    utolso_meres: Option<Instant>,
    lista: Option<HashSet<PathBuf>>,
}

impl ElerhetetlenFigyelo {
    pub(crate) fn uj() -> Self {
        Self::default()
    }

    pub(crate) fn frissites(
        &mut self,
        mappak: &[Mappa],
        most: Instant,
    ) -> Option<HashSet<PathBuf>> {
        if self
            .utolso_meres
            .is_some_and(|utolso| most.duration_since(utolso) < Duration::from_secs(10))
        {
            return None;
        }
        self.utolso_meres = Some(most);
        let uj = elerhetetlen_mappak(mappak);
        (self.lista.as_ref() != Some(&uj)).then(|| {
            self.lista = Some(uj.clone());
            uj
        })
    }
}

/// A figyelő egy lépése után, ha a képek vagy az ini-fájlok változtak: a csillagok, a mappák
/// leírása és besorolása, majd az albumlista. Minden figyelő ezt küldi, így a más programmal
/// módosított ini a figyelt mappákban is látszik (#904). `None`, ha a fogadó már leállt.
pub(super) fn albumfrissites_kuldese(
    albumok: Option<&mut AlbumForras>,
    elerhetetlen: &mut ElerhetetlenFigyelo,
    mappak: &[Mappa],
    valtozott: bool,
    ki: &Sender<Eredmeny>,
) -> Option<()> {
    // a jelölés a meghajtó visszatérésekor magától eltűnik, képváltozás nélkül is (#1021)
    if let Some(lista) = elerhetetlen.frissites(mappak, Instant::now()) {
        ki.send(Eredmeny::ElerhetetlenMappak(lista)).ok()?;
    }
    let Some(forras) = albumok else {
        return Some(());
    };
    let Some(lista) = forras.frissites(mappak, valtozott) else {
        return Some(());
    };
    let index_frissult = forras.utolso_index_frissult();
    let kepek = forras.csillagos_kepek();
    ki.send(Eredmeny::Csillagok { kepek }).ok()?;
    ki.send(mappa_leirasok_olvas(mappak, Some(forras.index_ut())))
        .ok()?;
    if index_frissult && forras.olvasatlan_potlas_jelentendo() {
        let olvasatlan = forras.indulo_olvasatlan().clone();
        ki.send(Eredmeny::OlvasatlanMappak(olvasatlan)).ok()?;
    }
    let sorok = index_frissult.then(|| forras.mappa_rendezesi_sorok());
    if let Some(sorok) = sorok.flatten() {
        ki.send(Eredmeny::MappaDatumok(sorok)).ok()?;
    }
    let eredmeny = if index_frissult {
        Eredmeny::AlbumAdat(lista, None)
    } else {
        Eredmeny::AlbumAdatIndexNelkul(lista)
    };
    ki.send(eredmeny).ok()
}

enum LeirasUzenet {
    Ment(PathBuf, String),
    /// Nyugtát küld, ha az addig sorba állított mentések mind lefutottak.
    Szinkron(Sender<()>),
}

/// Sorosított háttérszálon író mappaleírás-mentő; az eredményt `MappaLeirasMentve` üzenet hozza.
pub(crate) struct LeirasIro {
    ki: Sender<LeirasUzenet>,
    fuggoben: Arc<AtomicUsize>,
}

impl LeirasIro {
    pub(crate) fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<LeirasUzenet>();
        std::thread::spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            for uzenet in be {
                match uzenet {
                    LeirasUzenet::Ment(mappa, szoveg) => {
                        let eredmeny = pr_ini::iras::mappa_leiras_ir(&mappa, &szoveg)
                            .map_err(|hiba| hiba.to_string());
                        let _ = eredmeny_ki.send(Eredmeny::MappaLeirasMentve { mappa, eredmeny });
                    }
                    LeirasUzenet::Szinkron(nyugta) => {
                        let _ = nyugta.send(());
                    }
                }
            }
        });
        Self {
            ki,
            fuggoben: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Sorba állítja a leírás mentését; a lemezt a háttérszál írja.
    pub(crate) fn ment(&self, mappa: PathBuf, szoveg: String) {
        self.fuggoben.fetch_add(1, Ordering::SeqCst);
        if self.ki.send(LeirasUzenet::Ment(mappa, szoveg)).is_err() {
            self.fuggoben.fetch_sub(1, Ordering::SeqCst);
            naplo("a mappaleiras-mento szal leallt");
        }
    }

    /// A felület szála jelzi, hogy egy mentés eredményét feldolgozta.
    pub(crate) fn befejezve(&self) {
        let _ = self
            .fuggoben
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |ertek| {
                Some(ertek.saturating_sub(1))
            });
    }

    #[cfg(test)]
    pub(crate) fn var_e(&self) -> bool {
        self.fuggoben.load(Ordering::SeqCst) > 0
    }
}

impl Drop for LeirasIro {
    /// Kilépéskor a függő mentéseket még kiírja, hogy a gyors Enter és bezárás ne vesszen el.
    fn drop(&mut self) {
        if self.fuggoben.load(Ordering::SeqCst) == 0 {
            return;
        }
        let (nyugta_ki, nyugta_be) = mpsc::channel();
        if self.ki.send(LeirasUzenet::Szinkron(nyugta_ki)).is_ok() {
            let _ = nyugta_be.recv_timeout(LEZARASI_VARAKOZAS);
        }
    }
}

#[cfg(test)]
mod elerhetetlen_tesztek {
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::super::figyelt_gyokerek::{
        fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal, indit_mappafigyelot_figyelt_gyokerekkel,
    };
    use super::*;

    struct Probamappa(PathBuf);

    impl Probamappa {
        fn uj(nev: &str) -> Result<Self, String> {
            let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
            let ut = munkafa
                .join(".tmp")
                .join(format!("pr-1021-{nev}-{}", std::process::id()));
            if ut.exists() {
                std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            }
            std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            Ok(Self(ut))
        }
    }

    impl Drop for Probamappa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn kepes_mappa(ut: &Path) -> Result<(), String> {
        std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
        std::fs::write(ut.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())
    }

    /// Futás közben a nem fő figyelt gyökér üres csatolási pontként marad ott, a
    /// mappái és a gyökér közvetlen képei mégis megmaradnak, jelöléssel (#1021).
    #[test]
    fn a_nem_fo_figyelt_gyoker_levalasakor_a_mappak_megmaradnak() -> Result<(), String> {
        let proba = Probamappa::uj("figyelo")?;
        let adatok = proba.0.join("adatok");
        let helyi = proba.0.join("helyi");
        let kulso = proba.0.join("kulso");
        let kulso_el = proba.0.join("kulso-el");
        let almappa = kulso.join("almappa");
        std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
        kepes_mappa(&helyi)?;
        kepes_mappa(&almappa)?;
        std::fs::write(kulso.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())?;
        let almappa_ut = feloldott_utvonal(&almappa);
        let kulso_ut = feloldott_utvonal(&kulso);
        let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
        let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
        std::fs::write(adatok.join("watchedfolders.txt"), bajtok)
            .map_err(|hiba| hiba.to_string())?;
        let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
        assert!(
            elozo.iter().any(|mappa| mappa.ut == almappa_ut),
            "az induló bejárás nem találta a külső mappát"
        );

        std::fs::rename(&kulso, &kulso_el).map_err(|hiba| hiba.to_string())?;
        std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
        let (ki, be) = mpsc::channel();
        let _jelzo =
            indit_mappafigyelot_figyelt_gyokerekkel(helyi, adatok, HashSet::new(), elozo, ki, None);
        let hatarido = Instant::now() + Duration::from_secs(15);
        while Instant::now() < hatarido {
            let Ok(eredmeny) = be.recv_timeout(Duration::from_millis(250)) else {
                continue;
            };
            match eredmeny {
                Eredmeny::Valtozasok { valtozasok, .. } => {
                    assert!(
                        !valtozasok.megszunt_mappak.contains(&almappa_ut),
                        "a levált gyökér mappája eltűnt a listáról"
                    );
                }
                Eredmeny::ElerhetetlenMappak(lista)
                    if lista.contains(&almappa_ut) && lista.contains(&kulso_ut) =>
                {
                    return Ok(());
                }
                _ => {}
            }
        }
        Err("a figyelő nem küldött jelölést a levált gyökér mappájáról".to_owned())
    }

    fn mappa(ut: &Path, kep: bool) -> Mappa {
        Mappa {
            nev: ut
                .file_name()
                .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned()),
            fotok: if kep {
                vec![Foto {
                    ut: ut.join("kep-0.jpg"),
                    meret: 2,
                    mtime_ns: 0,
                }]
            } else {
                Vec::new()
            },
            ut: ut.to_path_buf(),
        }
    }

    #[test]
    fn az_elerhetetlen_meres_a_hianyzo_es_nem_listazhato_mappat_jeloli() -> Result<(), String> {
        let proba = Probamappa::uj("meres")?;
        let helyi = proba.0.join("helyi");
        let ures = proba.0.join("ures");
        let nem_listazhato = proba.0.join("nem-listazhato");
        for ut in [&helyi, &ures, &nem_listazhato] {
            std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::write(helyi.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())?;
        std::fs::write(nem_listazhato.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&nem_listazhato, std::fs::Permissions::from_mode(0o000))
                .map_err(|hiba| hiba.to_string())?;
        }
        let hianyzo = proba.0.join("lecsatolt");
        let kep_nelkuli = proba.0.join("ures-kepek-nelkul");
        let mappak = vec![
            mappa(&helyi, true),
            mappa(&ures, true),
            mappa(&nem_listazhato, true),
            mappa(&hianyzo, true),
            mappa(&kep_nelkuli, false),
        ];
        let jelolt = elerhetetlen_mappak(&mappak);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&nem_listazhato, std::fs::Permissions::from_mode(0o755))
                .map_err(|hiba| hiba.to_string())?;
        }
        assert!(jelolt.contains(&hianyzo), "a hiányzó mappa nem jelölt");
        assert!(
            jelolt.contains(&ures),
            "az üres csatolási pont közvetlen képei nem jelöltek"
        );
        assert!(!jelolt.contains(&helyi), "az elérhető mappa jelölt lett");
        assert!(
            !jelolt.contains(&kep_nelkuli),
            "a kép nélküli mappa jelölt lett"
        );
        if std::fs::read_dir(&nem_listazhato).is_err() {
            assert!(
                jelolt.contains(&nem_listazhato),
                "a nem listázható mappa nem jelölt"
            );
        }
        Ok(())
    }

    /// Átnevezett figyelt mappa elérhető szülő mellett nem ragad bent (#1021).
    #[test]
    fn az_atnevezett_figyelt_mappa_regi_neve_kikerul() -> Result<(), String> {
        let proba = Probamappa::uj("atnevezett")?;
        let adatok = proba.0.join("adatok");
        let helyi = proba.0.join("helyi");
        let kulso = proba.0.join("kulso");
        let almappa = kulso.join("almappa");
        std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
        kepes_mappa(&helyi)?;
        kepes_mappa(&almappa)?;
        let almappa_ut = feloldott_utvonal(&almappa);
        let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
        let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
        std::fs::write(adatok.join("watchedfolders.txt"), bajtok)
            .map_err(|hiba| hiba.to_string())?;
        let elozo = fa_beolvas_figyelt_gyokerekkel(&helyi, &figyelt, &[]);
        std::fs::rename(&kulso, proba.0.join("kulso-uj")).map_err(|hiba| hiba.to_string())?;
        let (ki, be) = mpsc::channel();
        let _jelzo =
            indit_mappafigyelot_figyelt_gyokerekkel(helyi, adatok, HashSet::new(), elozo, ki, None);
        let hatarido = Instant::now() + Duration::from_secs(15);
        while Instant::now() < hatarido {
            let Ok(eredmeny) = be.recv_timeout(Duration::from_millis(250)) else {
                continue;
            };
            if let Eredmeny::Valtozasok { valtozasok, mappak } = eredmeny {
                if valtozasok.megszunt_mappak.contains(&almappa_ut) {
                    assert!(
                        !mappak.iter().any(|mappa| mappa.ut == almappa_ut),
                        "az átnevezett mappa régi neve bent maradt"
                    );
                    return Ok(());
                }
            }
        }
        Err("az átnevezett figyelt mappa régi neve nem került ki".to_owned())
    }

    /// Beágyazott, más eszközön ülő üres csatolási pont alatt a mappa megmarad és
    /// jelölt a figyelőkörben is (#1021). A csatolást link mutatja egy meglévő, üres,
    /// másik eszközön álló mappára: a próba a munkafán kívülre nem ír, és ilyen
    /// mappa híján nem ad állítás nélküli rendben eredményt.
    #[cfg(unix)]
    #[test]
    fn a_beagyazott_csatolas_alatti_mappa_megmarad() -> Result<(), String> {
        use std::os::unix::fs::MetadataExt;
        let proba = Probamappa::uj("beagyazott")?;
        let sajat = std::fs::metadata(&proba.0).map_err(|hiba| hiba.to_string())?.dev();
        let cel = ["/dev/mqueue", "/dev/hugepages", "/dev/shm", "/run/lock", "/run"]
            .iter()
            .map(Path::new)
            .find(|jelolt| {
                std::fs::metadata(jelolt).is_ok_and(|adat| adat.dev() != sajat)
                    && std::fs::read_dir(jelolt)
                        .is_ok_and(|mut tartalom| tartalom.next().is_none())
            })
            .ok_or_else(|| "nincs üres mappa másik eszközön".to_owned())?;
        let os = proba.0.join("csatolas");
        std::os::unix::fs::symlink(cel, &os).map_err(|hiba| hiba.to_string())?;
        assert!(
            pr_scan::ures_csatolasi_pont(&os),
            "az üres csatolási pont nem annak látszik"
        );
        let almappa = os.join("almappa");
        let mappak = super::super::mappak_egyesitese(
            &[mappa(&almappa, true)],
            pr_scan::Bejaras::default(),
        );
        assert_eq!(mappak.len(), 1, "a beágyazott csatolás mappája elveszett");
        assert!(
            elerhetetlen_mappak(&mappak).contains(&almappa),
            "a beágyazott csatolás mappája nem jelölt"
        );
        Ok(())
    }

    /// A nem listázható ős nem jelöli a részfát és nem tartja meg a törölt mappát:
    /// csak maga a mappa számít (#1021). Az ős mappán átjárás marad, listázás nem.
    #[cfg(unix)]
    #[test]
    fn a_nem_listazhato_os_nem_jelol_es_nem_tart_meg() -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let proba = Probamappa::uj("nem-listazhato-os")?;
        let os = proba.0.join("os");
        let elo = os.join("elo");
        kepes_mappa(&elo)?;
        let torolt = os.join("torolt");
        std::fs::set_permissions(&os, std::fs::Permissions::from_mode(0o111))
            .map_err(|hiba| hiba.to_string())?;
        let nem_listazhato = std::fs::read_dir(&os).is_err();
        let jelolt = elerhetetlen_mappak(&[mappa(&elo, true)]);
        let megtartott = super::super::mappak_egyesitese(
            &[mappa(&torolt, true)],
            pr_scan::Bejaras::default(),
        );
        std::fs::set_permissions(&os, std::fs::Permissions::from_mode(0o755))
            .map_err(|hiba| hiba.to_string())?;
        assert!(nem_listazhato, "az ős mégis listázható maradt");
        assert!(!jelolt.contains(&elo), "a nem listázható ős jelölte a részfát");
        assert!(megtartott.is_empty(), "a törölt mappa bent maradt az ős miatt");
        Ok(())
    }

    /// Üres szülő mellett a hiányzó figyelt gyökér mappája az indexből visszatér:
    /// az üres szülő eltűnt csatolási pont lehet, nem törlés (#1021).
    #[test]
    fn ures_szulo_mellett_a_hianyzo_gyoker_mappaja_visszater() -> Result<(), String> {
        let proba = Probamappa::uj("ures-szulo")?;
        let adatok = proba.0.join("adatok");
        let media = proba.0.join("media");
        let kulso = media.join("meghajto");
        let almappa = kulso.join("almappa");
        std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
        kepes_mappa(&almappa)?;
        let almappa_ut = feloldott_utvonal(&almappa);
        AlbumForras::uj(&adatok).olvas(&[mappa(&almappa_ut, true)]);
        std::fs::rename(&kulso, proba.0.join("meghajto-el"))
            .map_err(|hiba| hiba.to_string())?;
        assert!(
            std::fs::read_dir(&media)
                .map_err(|hiba| hiba.to_string())?
                .next()
                .is_none(),
            "a szülő nem maradt üresen"
        );
        let jeloltek = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
        let megtartott = indexbol_megtartott_mappak(&adatok, &jeloltek, &[], &[]);
        assert_eq!(megtartott.len(), 1, "üres szülő mellett nem tért vissza a mappa");
        assert_eq!(megtartott[0].ut, almappa_ut);
        Ok(())
    }

    /// Hiányzó figyelt gyökér nem üres szülő mellett is megmarad: két meghajtó
    /// közül az egyik leválik, a másik ott marad a szülőben (#1021). A
    /// figyelő első köre üres csatolási ponttal sem dobja ki a mappát.
    #[test]
    fn a_hianyzo_gyoker_nem_ures_szulo_mellett_is_megmarad() -> Result<(), String> {
        let proba = Probamappa::uj("hianyzo-gyoker")?;
        let adatok = proba.0.join("adatok");
        let media = proba.0.join("media");
        let kulso = media.join("meghajto");
        let almappa = kulso.join("almappa");
        std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
        kepes_mappa(&almappa)?;
        kepes_mappa(&media.join("masik"))?;
        let almappa_ut = feloldott_utvonal(&almappa);
        let kulso_ut = feloldott_utvonal(&kulso);
        AlbumForras::uj(&adatok).olvas(&[mappa(&almappa_ut, true)]);
        std::fs::rename(&kulso, proba.0.join("meghajto-el"))
            .map_err(|hiba| hiba.to_string())?;
        assert!(
            pr_scan::szulo_elerheto(&kulso_ut),
            "a szülő nem maradt nem üresen"
        );
        let jeloltek = vec![kulso_ut.to_string_lossy().into_owned()];
        let megtartott = indexbol_megtartott_mappak(&adatok, &jeloltek, &[], &[]);
        assert_eq!(megtartott.len(), 1, "a hiányzó gyökér mappája nem tért vissza");
        assert_eq!(megtartott[0].ut, almappa_ut);
        // a figyelő első köre: a bejárás a gyökeret ismeretlen részfaként jelzi
        let egyesitett = super::super::mappak_egyesitese(
            &[mappa(&almappa_ut, true)],
            pr_scan::Bejaras {
                olvashatatlan_mappak: vec![kulso_ut.clone()],
                ..pr_scan::Bejaras::default()
            },
        );
        assert_eq!(egyesitett.len(), 1, "a figyelő első köre kidobta a mappát");
        // üresen maradt csatolási ponttal ugyanez, jelöléssel
        std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
        let egyesitett = super::super::mappak_egyesitese(
            &[mappa(&almappa_ut, true)],
            pr_scan::Bejaras {
                olvashatatlan_mappak: vec![kulso_ut],
                ..pr_scan::Bejaras::default()
            },
        );
        assert_eq!(egyesitett.len(), 1, "az üres gyökér mappája kiesett");
        assert!(
            elerhetetlen_mappak(&egyesitett).contains(&almappa_ut),
            "az üres gyökér mappája nem jelölt"
        );
        Ok(())
    }

    /// A valódi induló beolvasásban az indexből visszavétel fut: lecsatolás után a
    /// mappa az induló listán és a jelölésben is ott van (#1021).
    #[test]
    fn az_indulo_beolvasas_az_indexbol_veszi_vissza_a_lecsatolt_mappat() -> Result<(), String> {
        let proba = Probamappa::uj("indulo-visszavetel")?;
        let adatok = proba.0.join("adatok");
        let helyi = proba.0.join("helyi");
        let kulso = proba.0.join("kulso");
        let almappa = kulso.join("almappa");
        std::fs::create_dir_all(&adatok).map_err(|hiba| hiba.to_string())?;
        kepes_mappa(&helyi)?;
        kepes_mappa(&almappa)?;
        let almappa_ut = feloldott_utvonal(&almappa);
        let figyelt = vec![feloldott_utvonal(&kulso).to_string_lossy().into_owned()];
        std::fs::write(
            adatok.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(&figyelt),
        )
        .map_err(|hiba| hiba.to_string())?;
        let indulas = |helyi: &Path, adatok: &Path| -> Result<(bool, bool), String> {
            let (ki, be) = mpsc::channel();
            super::super::indit_indulo_beolvasas_nezetre(
                helyi.to_path_buf(),
                adatok.to_path_buf(),
                adatok.join("arcok.tsv"),
                ki,
            );
            let hatarido = Instant::now() + Duration::from_secs(15);
            let (mut listan, mut jelolt) = (None, None);
            while (listan.is_none() || jelolt.is_none()) && Instant::now() < hatarido {
                let maradek = hatarido.saturating_duration_since(Instant::now());
                match be.recv_timeout(maradek) {
                    Ok(Eredmeny::Indulo(Ok(adat))) => {
                        listan = Some(adat.mappak.iter().any(|m| m.ut == almappa_ut));
                    }
                    Ok(Eredmeny::ElerhetetlenMappak(lista)) => {
                        jelolt = Some(lista.contains(&almappa_ut));
                    }
                    Ok(_) => {}
                    Err(hiba) => return Err(format!("induló üzenet nem érkezett: {hiba}")),
                }
            }
            match (listan, jelolt) {
                (Some(listan), Some(jelolt)) => Ok((listan, jelolt)),
                _ => Err("az induló lista vagy a jelölés nem érkezett meg".to_owned()),
            }
        };
        assert_eq!(indulas(&helyi, &adatok)?, (true, false), "első indulás");
        std::fs::rename(&kulso, proba.0.join("kulso-el")).map_err(|hiba| hiba.to_string())?;
        std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
        assert_eq!(indulas(&helyi, &adatok)?, (true, true), "lecsatolt indulás");
        Ok(())
    }
}
