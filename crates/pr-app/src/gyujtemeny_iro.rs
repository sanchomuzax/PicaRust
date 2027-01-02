//! A mappák gyűjtemény-besorolásának írása háttérszálon (#904). A felület szála nem nyúl a
//! lemezhez, a `.picasa.ini`-t csak a `pr-ini` írja; a kérések sorban futnak, ezért két
//! művelet nem előzi meg egymást.

use std::collections::BTreeSet;
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use pr_ini::folder_category::{
    clear_folder_category, set_folder_category, set_folder_category_keeping_hidden,
    FOLDERS_ON_DISK_CATEGORY, HIDDEN_FOLDERS_CATEGORY,
};

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::{FeluletiEsemeny, GyujtemenyEsemeny};
use crate::felulet_generalt::{ExportaltMappa, ProjektAllapot};
use crate::gyujtemeny_lista;
use crate::gyujtemeny_lista::rejtett_besorolas;
use crate::rejtett_mappak_pending;
use crate::AppWindow;

/// Kilépéskor ennyit vár a még függő írásokra.
const LEZARASI_VARAKOZAS: Duration = Duration::from_millis(500);
const FUGGO_REJTES_UJRA: Duration = Duration::from_secs(60);

fn ujraprobalasi_varakozas(fuggoben: bool) -> Duration {
    if fuggoben {
        FUGGO_REJTES_UJRA
    } else {
        Duration::from_secs(30)
    }
}

/// A sikeres írások után a gyűjtemények listáján végrehajtandó változás.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Utana {
    Semmi,
    Atnevezes { regi: String, uj: String },
    Torles(String),
}

/// Mely mappák milyen besorolást kapjanak; `None` a besorolás törlése.
pub(crate) struct Besorolas {
    pub(crate) mappak: Vec<String>,
    pub(crate) kategoria: Option<String>,
    pub(crate) utana: Utana,
}

/// A lemezre került besorolás: csak a `sikeres` mappák változhatnak a felületen.
pub(crate) struct Besorolva {
    pub(crate) sikeres: Vec<String>,
    /// A közben más programból elrejtett mappák: rejtve maradtak.
    pub(crate) rejtve_maradt: Vec<String>,
    /// Az írási hiba után is azonnal elrejtett mappák; később újrapróbáljuk.
    pub(crate) sikertelen: Vec<String>,
    /// A lemezről hiányzó (elérhetetlen) mappák.
    pub(crate) nem_elerheto: Vec<String>,
    pub(crate) kategoria: Option<String>,
    pub(crate) utana: Utana,
    /// Az írások vége.
    pub(crate) kesz: Instant,
    /// Az első sikertelen írás üzenete.
    pub(crate) hiba: Option<String>,
}

enum Uzenet {
    Ir(Besorolas),
    Szinkron(Sender<()>),
}

pub(crate) struct GyujtemenyIro {
    ki: Sender<Uzenet>,
}

pub(super) fn ir(keres: Besorolas) -> Besorolva {
    let mut sikeres = Vec::new();
    let mut rejtve_maradt = Vec::new();
    let mut sikertelen = Vec::new();
    let mut nem_elerheto = Vec::new();
    let mut hiba = None;
    for mappa in keres.mappak {
        let ut = Path::new(&mappa);
        let elrejt = keres.utana == Utana::Semmi
            && keres.kategoria.as_deref() == Some(HIDDEN_FOLDERS_CATEGORY);
        if elrejt && !ut.is_dir() {
            // PicasaPy: a lecsatolt mappa szó nélkül elrejtve látszik, az ini a visszatértekor
            // íródik (`set_folder_hidden(..., ini_pending=True)`)
            sikertelen.push(mappa);
            continue;
        }
        // a leválasztott mappát nem hozzuk létre újra
        let eredmeny = match (ut.is_dir(), keres.kategoria.as_deref()) {
            (false, _) => {
                nem_elerheto.push(mappa.clone());
                Err(std::io::Error::from(std::io::ErrorKind::NotFound))
            }
            (true, Some(kategoria)) if keres.utana == Utana::Semmi => {
                set_folder_category(ut, kategoria).map(|()| false)
            }
            // a gyűjtemény átnevezése és törlése a rejtett mappát nem hozza elő
            (true, Some(kategoria)) => set_folder_category_keeping_hidden(ut, kategoria)
                .map(|ervenyes| rejtett_besorolas(&ervenyes)),
            (true, None) => clear_folder_category(ut).map(|()| false),
        };
        match eredmeny {
            Ok(false) => sikeres.push(mappa),
            Ok(true) => rejtve_maradt.push(mappa),
            Err(e) => {
                hiba.get_or_insert_with(|| format!("{}: {e}", ut.join(".picasa.ini").display()));
                sikertelen.push(mappa);
            }
        }
    }
    Besorolva {
        sikeres,
        rejtve_maradt,
        sikertelen,
        nem_elerheto,
        kategoria: keres.kategoria,
        utana: keres.utana,
        kesz: Instant::now(),
        hiba,
    }
}

/// A függő elrejtések újabb próbája; az olvashatatlan lista érintetlen marad.
fn ujraprobal(gyorstar: &Path, fuggoben: &mut BTreeSet<String>, betoltve: &mut bool) {
    if !rejtett_mappak_pending::betolt(gyorstar, fuggoben, betoltve) {
        return;
    }
    if let Err(hiba) = rejtett_mappak_pending::ujraprobal(gyorstar, fuggoben) {
        crate::naplo(&format!(
            "a függő elrejtések újrapróbálása sikertelen: {hiba}"
        ));
    }
}

/// A képtáron kívüli (exportált) mappa besorolása a soráról (#904): a listában nem álló
/// mappa is elérhető így: a rejtett ellenőrzés és a gyűjtemény is látja.
pub(super) fn exportalt_besorolasa(app: &AppWindow, mappa: &str) -> Option<String> {
    app.global::<ProjektAllapot>()
        .get_mappak()
        .iter()
        .find(|sor| sor.ut.as_str() == mappa)
        .map(|sor| sor.kategoria.to_string())
        .filter(|kategoria| !kategoria.is_empty())
}

/// A gyűjteménybe tett képtáron kívüli mappák útjai (#904): átnevezéskor és törléskor a
/// besorolásuk ugyanúgy változik, mint a listában állóké.
pub(super) fn exportalt_tagjai(app: &AppWindow, nev: &str) -> Vec<String> {
    app.global::<ProjektAllapot>()
        .get_mappak()
        .iter()
        .filter(|sor| gyujtemeny_lista::tagja(Some(sor.kategoria.as_str()), nev))
        .map(|sor| sor.ut.to_string())
        .collect()
}

/// A lemezre került besorolás az exportált soron is frissül, különben a menü pipája és a
/// következő átnevezés a régi gyűjteményt látná (#904).
pub(super) fn exportalt_besorolast_frissit(
    app: &AppWindow,
    sikeres: &[String],
    kategoria: Option<&str>,
) {
    if sikeres.is_empty() {
        return;
    }
    let allapot = app.global::<ProjektAllapot>();
    let sorok: Vec<ExportaltMappa> = allapot
        .get_nyilvantartott()
        .iter()
        .map(
            |sor| match sikeres.iter().any(|ut| ut.as_str() == sor.ut.as_str()) {
                true => ExportaltMappa {
                    kategoria: kategoria.unwrap_or_default().into(),
                    ..sor
                },
                false => sor,
            },
        )
        .collect();
    allapot.set_nyilvantartott(ModelRc::new(VecModel::from(sorok)));
    exportaltakat_egyesit(app);
}

/// Az „Exportált képek” sorai a nyilvántartott exportcélok (PicasaPy `exportedFolders`); a mappa
/// besorolása csak a helyi menü pipájához kell.
pub(crate) fn exportaltakat_egyesit(app: &AppWindow) {
    let allapot = app.global::<ProjektAllapot>();
    let besorolt: Vec<ExportaltMappa> = allapot.get_besorolt().iter().collect();
    let sorok: Vec<ExportaltMappa> = allapot
        .get_nyilvantartott()
        .iter()
        .map(|sor| ExportaltMappa {
            // a listában nem álló mappa besorolása a nyilvántartott soré (#904)
            kategoria: besorolt
                .iter()
                .find(|b| b.ut == sor.ut)
                .map(|b| b.kategoria.clone())
                .unwrap_or_else(|| sor.kategoria.clone()),
            ..sor
        })
        .collect();
    if !allapot.get_mappak().iter().eq(sorok.iter().cloned()) {
        allapot.set_mappak(ModelRc::new(VecModel::from(sorok)));
    }
}

impl GyujtemenyIro {
    pub(crate) fn indit(eredmeny_ki: Sender<FeluletiEsemeny>, gyorstar: Option<PathBuf>) -> Self {
        Self::indit_varakozassal(eredmeny_ki, gyorstar, ujraprobalasi_varakozas)
    }

    fn indit_varakozassal<F>(
        eredmeny_ki: Sender<FeluletiEsemeny>,
        gyorstar: Option<PathBuf>,
        varakozas: F,
    ) -> Self
    where
        F: Fn(bool) -> Duration + Send + 'static,
    {
        let (ki, be) = mpsc::channel::<Uzenet>();
        std::thread::spawn(move || {
            crate::prioritas::sajat_szal(crate::prioritas::HATTER);
            let mut fuggoben = BTreeSet::new();
            let mut betoltve = false;
            if let Some(gyorstar) = gyorstar.as_deref() {
                ujraprobal(gyorstar, &mut fuggoben, &mut betoltve);
            }
            let mut kovetkezo_ujraproba = Instant::now() + varakozas(!fuggoben.is_empty());
            loop {
                let hatra = kovetkezo_ujraproba.saturating_duration_since(Instant::now());
                let uzenet = match be.recv_timeout(hatra) {
                    Ok(uzenet) => uzenet,
                    Err(RecvTimeoutError::Timeout) => {
                        if let Some(gyorstar) = gyorstar.as_deref() {
                            ujraprobal(gyorstar, &mut fuggoben, &mut betoltve);
                        }
                        kovetkezo_ujraproba = Instant::now() + varakozas(!fuggoben.is_empty());
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                let volt_fuggo = !fuggoben.is_empty();
                match uzenet {
                    Uzenet::Ir(keres) => {
                        let eredmeny = ir(keres);
                        if let Some(gyorstar) = gyorstar.as_deref() {
                            let mentheto = rejtett_mappak_pending::betolt(
                                gyorstar,
                                &mut fuggoben,
                                &mut betoltve,
                            );
                            if eredmeny
                                .kategoria
                                .as_deref()
                                .is_some_and(|kategoria| kategoria == HIDDEN_FOLDERS_CATEGORY)
                            {
                                for ut in &eredmeny.sikertelen {
                                    fuggoben.insert(ut.clone());
                                }
                                for ut in eredmeny.sikeres.iter().chain(&eredmeny.rejtve_maradt) {
                                    fuggoben.remove(ut);
                                }
                            } else if eredmeny.kategoria.as_deref()
                                == Some(FOLDERS_ON_DISK_CATEGORY)
                            {
                                // csak a megjelenítés törli a függő rejtést, a kategória
                                // nélküli besorolás sem (#1105)
                                for ut in &eredmeny.sikeres {
                                    fuggoben.remove(ut);
                                }
                            }
                            if mentheto {
                                if let Err(hiba) = rejtett_mappak_pending::ment(gyorstar, &fuggoben)
                                {
                                    crate::naplo(&format!(
                                        "a függő elrejtések listája nem menthető: {hiba}"
                                    ));
                                }
                            }
                        }
                        let esemeny = GyujtemenyEsemeny::Besorolva(eredmeny);
                        let _ = eredmeny_ki.send(FeluletiEsemeny::Gyujtemeny(esemeny));
                    }
                    Uzenet::Szinkron(nyugta) => {
                        let _ = nyugta.send(());
                    }
                }
                if volt_fuggo != !fuggoben.is_empty() {
                    kovetkezo_ujraproba = Instant::now() + varakozas(!fuggoben.is_empty());
                }
            }
        });
        Self { ki }
    }

    pub(crate) fn kuld(&self, keres: Besorolas) {
        if self.ki.send(Uzenet::Ir(keres)).is_err() {
            crate::naplo("a gyűjtemény-író szál leállt");
        }
    }
}

impl Drop for GyujtemenyIro {
    fn drop(&mut self) {
        let (nyugta, varas) = mpsc::channel();
        if self.ki.send(Uzenet::Szinkron(nyugta)).is_ok() {
            let _ = varas.recv_timeout(LEZARASI_VARAKOZAS);
        }
    }
}

#[cfg(test)]
mod tesztek {
    use std::collections::BTreeSet;
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::GyujtemenyIro;

    #[test]
    fn mappa_l3l4_fuggo_rejtest_legfeljebb_percenkent_probalja_ujra() {
        assert_eq!(
            super::ujraprobalasi_varakozas(true),
            Duration::from_secs(60)
        );
    }

    /// PicasaPy: a lecsatolt mappa elrejtése szó nélkül függőben marad, más besorolása hibát ad.
    #[test]
    fn a_lecsatolt_mappa_elrejtese_csendben_fuggoben_marad_1083() {
        let hianyzo = Path::new(env!("CARGO_MANIFEST_DIR")).join("nincs-ilyen-mappa-1083");
        let mappak = vec![hianyzo.to_string_lossy().into_owned()];
        let kerem = |kategoria: &str| {
            super::ir(super::Besorolas {
                mappak: mappak.clone(),
                kategoria: Some(kategoria.to_owned()),
                utana: super::Utana::Semmi,
            })
        };

        let elrejtes = kerem(super::HIDDEN_FOLDERS_CATEGORY);
        assert_eq!(elrejtes.sikertelen, mappak);
        assert_eq!(elrejtes.hiba, None);
        let gyujtemeny = kerem("Utazás");
        assert_eq!(gyujtemeny.sikertelen, mappak);
        assert!(gyujtemeny.hiba.is_some());
        assert!(!hianyzo.exists());
    }

    #[test]
    fn mappa_l5_a_fuggo_rejtes_ujraprobalasat_nem_toljak_ki_az_uzenetek_1083() -> Result<(), String>
    {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyorstar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "picarust-hidden-retry-1083-{}-{sorszam}",
                std::process::id()
            ));
        let mappa = gyorstar.join("lecsatolt").join("mappa");
        let utak = [mappa.to_string_lossy().into_owned()]
            .into_iter()
            .collect::<BTreeSet<_>>();
        crate::rejtett_mappak_pending::ment(&gyorstar, &utak).map_err(|hiba| hiba.to_string())?;

        let (eredmeny_ki, _eredmeny_be) = mpsc::channel();
        let (varas_ki, varas_be) = mpsc::channel();
        let (folytatas_ki, folytatas_be) = mpsc::channel();
        let varakozas_indult = Arc::new(AtomicBool::new(false));
        let varakozas_indult_ujra = Arc::clone(&varakozas_indult);
        let iro = GyujtemenyIro::indit_varakozassal(
            eredmeny_ki,
            Some(gyorstar.clone()),
            move |fuggoben| {
                if fuggoben && !varakozas_indult_ujra.swap(true, Ordering::SeqCst) {
                    let _ = varas_ki.send(());
                    let _ = folytatas_be.recv();
                }
                Duration::from_millis(120)
            },
        );
        varas_be
            .recv_timeout(Duration::from_secs(3))
            .map_err(|hiba| format!("az újrapróba nem állt be a várakozásba: {hiba}"))?;
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        folytatas_ki
            .send(())
            .map_err(|hiba| format!("a várakozás nem folytatható: {hiba}"))?;

        let ini = mappa.join(".picasa.ini");
        let mut ujraprobalta = false;
        for _ in 0..25 {
            let (nyugta, varas) = mpsc::channel();
            iro.ki
                .send(super::Uzenet::Szinkron(nyugta))
                .map_err(|hiba| hiba.to_string())?;
            varas
                .recv_timeout(Duration::from_secs(2))
                .map_err(|hiba| format!("a gyűjteményíró nem nyugtázott: {hiba}"))?;
            if std::fs::read_to_string(&ini)
                .is_ok_and(|szoveg| szoveg.contains("P2category=Hidden Folders"))
            {
                ujraprobalta = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        drop(iro);
        let fuggo =
            crate::rejtett_mappak_pending::olvas(&gyorstar).map_err(|hiba| hiba.to_string())?;
        let _ = std::fs::remove_dir_all(&gyorstar);
        assert!(
            ujraprobalta,
            "az üzenetek a megadott időzítésen túlra tolták a függő elrejtés újrapróbáját"
        );
        assert!(
            fuggo.is_empty(),
            "a sikeres újrapróba után függő maradt: {fuggo:?}"
        );
        Ok(())
    }

    #[test]
    fn indulas_ujraprobalja_a_fuggo_rejtest() -> Result<(), String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyorstar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "picarust-hidden-retry-{}-{sorszam}",
                std::process::id()
            ));
        let mappa = gyorstar.join("keptar").join("mappa");
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let utak = [mappa.to_string_lossy().into_owned()]
            .into_iter()
            .collect::<BTreeSet<_>>();
        crate::rejtett_mappak_pending::ment(&gyorstar, &utak).map_err(|hiba| hiba.to_string())?;
        let (ki, _be) = mpsc::channel();

        let iro = GyujtemenyIro::indit(ki, Some(gyorstar.clone()));
        let ini = mappa.join(".picasa.ini");
        let hatarido = Instant::now() + Duration::from_secs(3);
        while Instant::now() < hatarido {
            if std::fs::read_to_string(&ini)
                .is_ok_and(|szoveg| szoveg.contains("P2category=Hidden Folders"))
                && crate::rejtett_mappak_pending::olvas(&gyorstar)
                    .is_ok_and(|fuggoben| fuggoben.is_empty())
            {
                drop(iro);
                let _ = std::fs::remove_dir_all(&gyorstar);
                return Ok(());
            }
            std::thread::yield_now();
        }
        drop(iro);
        let _ = std::fs::remove_dir_all(&gyorstar);
        Err("az induló gyűjteményíró nem próbálta újra a függő rejtést".to_owned())
    }
}
