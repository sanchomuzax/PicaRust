//! A legutóbb megnyitott mappa (PicasaPy `currentFolder`) karbantartása: elrejtéskor és
//! eltávolításkor elenged, átnevezéskor az új útra áll (a #660 L1 lelete). A fa ágának becsukása
//! vagy a nézet váltása nem nyúl hozzá. Induláskor visszaáll (#735).

use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use pr_scan::Valtozasok;
use slint::Model;

use super::{OldalsavKezelo, OLDALSAV_SOR};
use crate::beallitas_tar::KULCS_UTOLSO_MAPPA;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Mappa;
use crate::racsmodell::Allapot;
use crate::AppWindow;

#[derive(Default)]
pub(super) struct UtolsoMappa {
    pub(super) tarolt: Option<String>,
    pub(super) tarolt_letezik: bool,
    pub(super) mentett: Option<String>,
    pub(super) gorgetendo: Option<String>,
    pub(super) figyelt_gyokerek: Vec<String>,
}

impl OldalsavKezelo {
    fn aktiv_mappa(&self) -> Option<&Path> {
        self.modell.aktiv_ut().map(Path::new)
    }

    /// PicasaPy `toggleFolderHidden`: az újonnan elrejtett aktív mappa elenged, ha a rejtettek nem
    /// látszanak. A rejtettek megjelenítésének kapcsolása magában nem ürít.
    pub(super) fn aktiv_elrejtesnel(&mut self, uj_rejtettek: &HashSet<PathBuf>) {
        let most_rejtette_el = self.aktiv_mappa().is_some_and(|aktiv| {
            uj_rejtettek.contains(aktiv) && !self.rejtett_mappak.contains(aktiv)
        });
        if most_rejtette_el && !self.rejtettek_latszanak {
            self.modell.aktivat_elenged();
        }
    }

    /// PicasaPy `removeWatchedFolder`: a `kiveve` alá eső aktív mappa elenged.
    pub(crate) fn aktiv_kivetelnel(&mut self, kiveve: impl Fn(&Path) -> bool) {
        if self.aktiv_mappa().is_some_and(kiveve) {
            self.modell.aktivat_elenged();
        }
    }

    /// A Mappakezelő mentése után: a láthatóságból kiesett aktív mappa elenged.
    pub(super) fn aktiv_kizaras_utan(&mut self) {
        let szabaly = self.lathatosag();
        self.aktiv_kivetelnel(|ut| !szabaly.latszik(ut));
    }

    /// Igaz, ha a változás az aktív mappát vagy egy alatta levőt érinthet.
    pub(crate) fn aktiv_eltunhetett(&self, valtozasok: &Valtozasok) -> bool {
        self.aktiv_mappa().is_some_and(|aktiv| {
            valtozasok
                .megszunt_mappak
                .iter()
                .any(|ut| ut.starts_with(aktiv))
        })
    }

    /// A mappafigyelő változása után: ha az új képtárban az aktív mappa alatt nincs semmi, az
    /// átnevezett helyére áll (PicasaPy `renameFolder`), különben elenged.
    pub(crate) fn aktiv_a_valtozas_utan(
        &mut self,
        valtozasok: &Valtozasok,
        regi: &[Mappa],
        uj: &[Mappa],
    ) {
        let Some(aktiv) = self.aktiv_mappa().map(Path::to_path_buf) else {
            return;
        };
        if uj.iter().any(|mappa| mappa.ut.starts_with(&aktiv)) {
            return;
        }
        // a kiürült, de meglevő aktív mappa kijelölt marad (#735); a háttérszál jelzi,
        // megvan-e. Ha csak a betűk térnek el, az új út akkor is érvényes.
        let letezik = valtozasok.letezo_megszunt_mappak.contains(&aktiv);
        match atnevezett_ut(&aktiv, valtozasok, regi, uj) {
            Some(uj_ut) if !letezik || csak_betut_valt(&aktiv, &uj_ut) => {
                let uj_ut = uj_ut.to_string_lossy().into_owned();
                self.modell.kijelol_utat(&uj_ut);
                self.utolso_mappat_ment(&uj_ut);
            }
            _ if letezik => {}
            _ => self.modell.aktivat_elenged(),
        }
    }

    pub(super) fn figyelt_valtas(&mut self, figyelt: &[String]) {
        let kivett: Vec<PathBuf> = self
            .utolso
            .figyelt_gyokerek
            .iter()
            .filter(|gyoker| !figyelt.contains(gyoker))
            .map(PathBuf::from)
            .collect();
        self.utolso.figyelt_gyokerek = figyelt.to_vec();
        self.aktiv_kivetelnel(|ut| kivett.iter().any(|gyoker| ut.starts_with(gyoker)));
    }

    pub(crate) fn utolso_mappat_ment(&mut self, ut: &str) {
        if self.utolso.mentett.as_deref() != Some(ut) {
            self.utolso.mentett = Some(ut.to_owned());
            if let Some(iro) = &self.iro {
                iro.ment(vec![(
                    KULCS_UTOLSO_MAPPA,
                    TaroltErtek::Szoveg(utvonal_kodol(ut)),
                )]);
            }
        }
    }

    pub(crate) fn visszaallitas(&mut self, app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) {
        if let Some(ut) = self.utolso.gorgetendo.clone() {
            if self.modell.aktiv_ut() != Some(ut.as_str()) || self.albumok.aktiv_e() {
                self.utolso.gorgetendo = None;
            } else if allapot.borrow().mappa_index_ut(&ut).is_some() {
                super::gorgetes_mappara(app, allapot, &ut);
                self.utolso.gorgetendo = None;
            }
            return;
        }
        if self.utolso.mentett.is_some() || self.iro.is_none() || !self.volt_nezet_adat {
            return;
        }
        if let Some(ut) = self.modell.aktiv_ut().map(str::to_owned) {
            self.utolso.mentett = Some(ut);
            return;
        }
        let szabaly = self.lathatosag();
        let latszik = |ut: &str| {
            let ut = Path::new(ut);
            szabaly.latszik(ut) && (self.rejtettek_latszanak || !self.rejtett_mappak.contains(ut))
        };
        let mut jeloltek: Vec<&str> = self
            .nezet_sorok
            .iter()
            .map(|sor| sor.ut.as_str())
            .filter(|ut| latszik(ut))
            .collect();
        if jeloltek.is_empty() {
            return;
        }
        jeloltek.sort_unstable();
        let tarolt = self.utolso.tarolt.clone();
        let tarolt_latszik = tarolt.as_deref().is_some_and(latszik);
        if self.utolso.tarolt_letezik
            && tarolt_latszik
            && tarolt.as_deref().is_some_and(|ut| !jeloltek.contains(&ut))
        {
            self.utolso.mentett = tarolt.clone();
            self.modell
                .kijelol_utat(tarolt.as_deref().unwrap_or_default());
            self.szinkronizal(app);
            return;
        }
        let cel = tarolt
            .filter(|ut| jeloltek.contains(&ut.as_str()))
            .unwrap_or_else(|| jeloltek[0].to_owned());
        self.modell.kijelol_utat(&cel);
        self.olvasatlan_torlese(&cel);
        self.utolso_mappat_ment(&cel);
        self.szinkronizal(app);
        aktiv_sorhoz_gorget(app);
        self.utolso.gorgetendo = Some(cel);
    }
}

fn csak_betut_valt(regi: &Path, uj: &Path) -> bool {
    regi != uj && regi.to_string_lossy().to_lowercase() == uj.to_string_lossy().to_lowercase()
}

fn utvonal_kodol(ut: &str) -> String {
    [('%', "%25"), ('\n', "%0A"), ('\r', "%0D"), (' ', "%20")]
        .iter()
        .fold(ut.to_owned(), |s, (a, b)| s.replace(*a, b))
}

pub(super) fn aktiv_sorhoz_gorget(app: &AppWindow) {
    let Ok(index) = u16::try_from(app.get_aktiv_mappa()) else {
        return;
    };
    let (teteje, magassag) = (f32::from(index) * OLDALSAV_SOR, app.get_oldalsav_magassag());
    let most = -app.get_oldalsav_gorgetes();
    if teteje < most || teteje + OLDALSAV_SOR > most + magassag {
        let sorok = app.get_mappak().row_count() as f32;
        let legalul = (sorok * OLDALSAV_SOR - magassag).max(0.0);
        let kozepre = teteje - (magassag - OLDALSAV_SOR) / 2.0;
        app.set_oldalsav_gorgetes(-kozepre.clamp(0.0, legalul));
    }
}

/// Egy mappa tartalmának ujjlenyomata: a fájlok neve, mérete és módosítási ideje.
fn tartalom(mappa: &Mappa) -> BTreeSet<(Option<&OsStr>, u64, i128)> {
    mappa
        .fotok
        .iter()
        .map(|foto| (foto.ut.file_name(), foto.meret, foto.mtime_ns))
        .collect()
}

/// Az átnevezett aktív mappa új útja. Minden alatta eltűnt mappához azonos tartalmú, azonos belső
/// helyű új mappa kell; `None`, ha ezek nem pontosan egy új helyet adnak.
fn atnevezett_ut(
    aktiv: &Path,
    valtozasok: &Valtozasok,
    regi: &[Mappa],
    uj: &[Mappa],
) -> Option<PathBuf> {
    let mut kozos: Option<HashSet<PathBuf>> = None;
    for eltunt in &valtozasok.megszunt_mappak {
        let Ok(belso) = eltunt.strip_prefix(aktiv) else {
            continue;
        };
        let regi_tartalom = tartalom(regi.iter().find(|mappa| mappa.ut == *eltunt)?);
        let helyek: HashSet<PathBuf> = uj
            .iter()
            .filter(|mappa| valtozasok.uj_mappak.contains(&mappa.ut))
            .filter(|mappa| tartalom(mappa) == regi_tartalom)
            .filter_map(|mappa| eleje(&mappa.ut, belso))
            .collect();
        kozos = Some(match kozos {
            Some(eddigi) => eddigi.intersection(&helyek).cloned().collect(),
            None => helyek,
        });
    }
    let mut helyek = kozos?.into_iter();
    let elso = helyek.next()?;
    helyek.next().is_none().then_some(elso)
}

/// A `belso` végű útvonal eleje; `None`, ha az útvonal nem így végződik.
fn eleje(ut: &Path, belso: &Path) -> Option<PathBuf> {
    let melyseg = belso.components().count();
    let eleje = ut.ends_with(belso).then(|| ut.ancestors().nth(melyseg));
    eleje.flatten().map(Path::to_path_buf)
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::munkasok::Foto;

    fn mappa(ut: &str, meret: u64) -> Mappa {
        Mappa {
            ut: PathBuf::from(ut),
            nev: ut.to_owned(),
            fotok: vec![Foto {
                ut: Path::new(ut).join("a.jpg"),
                meret,
                mtime_ns: 1,
            }],
        }
    }

    fn uj_helye(aktiv: &str, regi: &[Mappa], uj: &[Mappa]) -> Option<PathBuf> {
        let utak = |mappak: &[Mappa]| mappak.iter().map(|m| m.ut.clone()).collect();
        let valtozasok = Valtozasok {
            megszunt_mappak: utak(regi),
            uj_mappak: utak(uj),
            ..Default::default()
        };
        atnevezett_ut(Path::new(aktiv), &valtozasok, regi, uj)
    }

    #[test]
    fn egyertelmu_atnevezesnel_az_uj_hely_adodik_660() {
        let regi = [mappa("t/A/B", 1), mappa("t/A/C/D", 2)];
        let uj = [mappa("t/Z/B", 1), mappa("t/Z/C/D", 2)];
        assert_eq!(uj_helye("t/A", &regi, &uj), Some(PathBuf::from("t/Z")));
    }

    #[test]
    fn ket_egyforma_jelolt_kozul_egyiket_sem_valasztja_660() {
        let regi = [mappa("t/A", 1)];
        let uj = [mappa("t/Y", 1), mappa("t/Z", 1)];
        assert_eq!(uj_helye("t/A", &regi, &uj), None);
    }

    #[test]
    fn mas_tartalmu_uj_mappa_nem_atnevezes_660() {
        let regi = [mappa("t/A", 1)];
        let uj = [mappa("t/Z", 2)];
        assert_eq!(uj_helye("t/A", &regi, &uj), None);
    }

    #[test]
    fn a_reszben_athelyezett_mappa_nem_atnevezes_660() {
        let regi = [mappa("t/A/B", 1), mappa("t/A/C", 2)];
        let uj = [mappa("t/Y/B", 1), mappa("t/Z/C", 2)];
        assert_eq!(uj_helye("t/A", &regi, &uj), None);
    }

    use crate::beallitas_tar::{self, BeallitasIro, BEALLITAS_FAJL};
    use crate::feladat::Sorban;
    use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
    use crate::munkasok::{Eredmeny, InduloBeallitas};
    use crate::ures_allapot::tesztek::probaablak;
    use crate::MappaElem;
    use pr_index::mappa_rendezes::MappaRendezesiSor;
    use slint::{ComponentHandle, ModelRc, VecModel};
    use std::sync::{mpsc, Arc};

    fn sor(ut: &str, kep_db: u64) -> MappaRendezesiSor {
        MappaRendezesiSor {
            nev: ut.into(),
            ut: ut.into(),
            kep_db,
            datum: None,
            osszmeret: 0,
            utolso_valtozas: 0,
        }
    }

    fn proba(
        app: &AppWindow,
        gyorstar: &Path,
    ) -> (Rc<RefCell<OldalsavKezelo>>, Rc<RefCell<Allapot>>) {
        let lista = Rc::new(VecModel::<MappaElem>::default());
        app.set_mappak(ModelRc::from(Rc::clone(&lista)));
        let iro = Some(BeallitasIro::indit(gyorstar.to_path_buf()));
        let kezelo = OldalsavKezelo::uj(
            &TaroltBeallitas::default(),
            lista,
            RendszerMappak::default(),
            Vec::new(),
            iro,
        );
        let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
        allapot.borrow_mut().hozzaad(mappa("keptar/A", 1), 1);
        (Rc::new(RefCell::new(kezelo)), allapot)
    }

    fn indulo(
        kezelo: &Rc<RefCell<OldalsavKezelo>>,
        app: &AppWindow,
        tarolt_ut: Option<&str>,
        letezik: bool,
    ) {
        let tarolt = beallitas_tar::TaroltMappalistaAdat {
            utolso_mappa: tarolt_ut.map(str::to_owned),
            utolso_mappa_letezik: letezik,
            ..Default::default()
        };
        let indulo = InduloBeallitas {
            tarolt,
            ..Default::default()
        };
        kezelo.borrow_mut().alkalmaz_indulo_beallitas(app, indulo);
        let sorok = vec![sor("keptar/B", 0), sor("keptar/A", 1)];
        kezelo.borrow_mut().alkalmaz_nezet_adat(app, sorok);
    }

    fn aktiv_ut(kezelo: &Rc<RefCell<OldalsavKezelo>>) -> Option<String> {
        kezelo.borrow().modell.aktiv_ut().map(str::to_owned)
    }
    fn gyorstar(nev: &str) -> Result<PathBuf, String> {
        let ut = std::env::temp_dir().join(format!("picarust-735-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(ut)
    }

    #[test]
    fn a_mappa_kattintasa_menti_a_legutobbat_es_indulaskor_visszaall_735() -> Result<(), String> {
        let gyorstar = gyorstar("kattintas")?;
        let (_ablak, app) = probaablak()?;
        let (kezelo, allapot) = proba(&app, &gyorstar);
        kezelo
            .borrow_mut()
            .alkalmaz_mappak(&app, &[mappa("keptar/A", 1), mappa("keptar/B", 1)]);
        let (felulet_ki, _felulet_be) = mpsc::channel();
        super::super::bekot_visszahivasok(&app, &allapot, &kezelo, &felulet_ki, None);
        let sorok = app.get_mappak();
        let b_sor = (0..sorok.row_count())
            .find(|&i| sorok.row_data(i).is_some_and(|s| s.ut == "keptar/B"))
            .ok_or("nincs B sor")?;
        app.invoke_mappa_valasztva(i32::try_from(b_sor).map_err(|h| h.to_string())?);
        kezelo.borrow().iro.as_ref().ok_or("nincs író")?.kivar();
        let mentett =
            std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).map_err(|h| h.to_string())?;
        assert!(mentett.contains("session/lastFolder=keptar/B"), "{mentett}");
        let (kezelo, allapot) = proba(&app, &gyorstar);
        let tarolt = beallitas_tar::beolvas(&gyorstar).utolso_mappa;
        indulo(&kezelo, &app, tarolt.as_deref(), true);
        kezelo.borrow_mut().visszaallitas(&app, &allapot);
        kezelo.borrow_mut().visszaallitas(&app, &allapot);
        assert_eq!(aktiv_ut(&kezelo).as_deref(), Some("keptar/B"));
        app.set_gorgetes(999.0);
        allapot.borrow_mut().hozzaad(mappa("keptar/B", 1), 1);
        kezelo.borrow_mut().visszaallitas(&app, &allapot);
        assert!(app.get_gorgetes() < 999.0, "{}", app.get_gorgetes());
        app.global::<crate::felulet_generalt::KeresoAllapot>()
            .set_szoveg("kep".into());
        kezelo.borrow_mut().kijelol(&app, "keptar/A");
        assert_eq!(aktiv_ut(&kezelo).as_deref(), Some("keptar/B"));
        app.global::<crate::felulet_generalt::KeresoAllapot>()
            .set_szoveg("".into());
        kezelo
            .borrow_mut()
            .alkalmaz_mappakezelo(&app, vec!["keptar".into()], vec![], vec![]);
        kezelo
            .borrow_mut()
            .alkalmaz_mappakezelo(&app, vec![], vec![], vec![]);
        assert_eq!(aktiv_ut(&kezelo), None);
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }

    #[test]
    fn a_kiurult_torolt_es_atnevezett_aktiv_mappa_735() -> Result<(), String> {
        let gyorstar = gyorstar("valtozas")?;
        let (_ablak, app) = probaablak()?;
        let esetek = [
            ("keptar/B", "keptar/Z", 1, true, Some("keptar/B")),
            ("keptar/B", "keptar/Z", 1, false, Some("keptar/Z")),
            ("keptar/B", "keptar/b", 1, true, Some("keptar/b")),
            ("keptar/B", "keptar/Z", 2, false, None),
        ];
        for (aktiv, uj_ut, meret, letezik, vart) in esetek {
            let (kezelo, _allapot) = proba(&app, &gyorstar);
            let regi = [mappa(aktiv, 1)];
            kezelo.borrow_mut().alkalmaz_mappak(&app, &regi);
            kezelo.borrow_mut().kijelol(&app, aktiv);
            let uj = [mappa(uj_ut, meret)];
            let valtozasok = Valtozasok {
                megszunt_mappak: vec![PathBuf::from(aktiv)],
                letezo_megszunt_mappak: letezik.then(|| PathBuf::from(aktiv)).into_iter().collect(),
                uj_mappak: vec![PathBuf::from(uj_ut)],
                ..Default::default()
            };
            kezelo
                .borrow_mut()
                .aktiv_a_valtozas_utan(&valtozasok, &regi, &uj);
            assert_eq!(aktiv_ut(&kezelo).as_deref(), vart, "{aktiv} -> {uj_ut}");
        }
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }

    #[test]
    fn hianyzo_mentett_mappanal_az_elso_nyilik_es_a_kezi_valasztas_eros_735() -> Result<(), String>
    {
        let gyorstar = gyorstar("elso")?;
        let (_ablak, app) = probaablak()?;
        let (kezelo, allapot) = proba(&app, &gyorstar);
        indulo(&kezelo, &app, Some("keptar/nincs-ilyen"), false);
        kezelo.borrow_mut().visszaallitas(&app, &allapot);
        assert_eq!(aktiv_ut(&kezelo).as_deref(), Some("keptar/A"));
        kezelo.borrow().iro.as_ref().ok_or("nincs író")?.kivar();
        assert_eq!(
            beallitas_tar::beolvas(&gyorstar).utolso_mappa.as_deref(),
            Some("keptar/A")
        );
        let (kezelo, allapot) = proba(&app, &gyorstar);
        indulo(&kezelo, &app, Some("keptar/A"), true);
        kezelo.borrow_mut().kijelol(&app, "keptar/B");
        kezelo.borrow_mut().visszaallitas(&app, &allapot);
        assert_eq!(aktiv_ut(&kezelo).as_deref(), Some("keptar/B"));
        let (kezelo, allapot) = proba(&app, &gyorstar);
        kezelo
            .borrow_mut()
            .rejtett_mappak
            .insert(PathBuf::from("keptar/B"));
        indulo(&kezelo, &app, Some("keptar/B"), true);
        kezelo.borrow_mut().visszaallitas(&app, &allapot);
        assert_eq!(aktiv_ut(&kezelo).as_deref(), Some("keptar/A"));
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }

    #[test]
    fn a_kiurult_mentett_mappa_indulaskor_nem_irodik_felul_735() -> Result<(), String> {
        let gyok = gyorstar("kiurult-mentett")?;
        let (b, gyorstar) = (gyok.join("B"), gyok.join("beallitas"));
        for ut in [&b, &gyorstar] {
            std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
        }
        let b_ut = b.to_string_lossy().into_owned();
        std::fs::write(
            gyorstar.join(BEALLITAS_FAJL),
            format!("session/lastFolder={b_ut}\n"),
        )
        .map_err(|h| h.to_string())?;
        let (_ablak, app) = probaablak()?;
        let mut kezelo = crate::felulet::Kezelo::teszt_uj(
            &app,
            gyok.clone(),
            gyorstar.clone(),
            RendszerMappak::default(),
            Vec::new(),
        );
        let sorok = vec![sor("keptar/A", 1)];
        kezelo.egy_eredmeny(
            &app,
            Eredmeny::NezetAdat {
                rendezesi_sorok: sorok,
            },
        );
        kezelo.utem(&app);
        let ok = kezelo.oldalsav_kezelo.borrow();
        assert_eq!(ok.modell.aktiv_ut(), Some(b_ut.as_str()));
        ok.iro.as_ref().ok_or("nincs író")?.kivar();
        drop(ok);
        let mentett = beallitas_tar::beolvas(&gyorstar).utolso_mappa;
        assert_eq!(mentett.as_deref(), Some(b_ut.as_str()));
        let _ = std::fs::remove_dir_all(&gyok);
        Ok(())
    }
}
