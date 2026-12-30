//! A csoportos szerkesztés tételei a szerkesztő mentő szálának sorában (#1135): az írások a
//! szerkesztő mentéseivel és a beillesztéssel együtt, a kattintások sorrendjében, a mappamozgatás
//! kapuja mögött futnak. A felület a még fel nem dolgozott tételeket tartja számon.

use super::sor_kapu::{self, Korabbi};
use super::*;
use crate::szerkeszto_munkas::{AtirtLancok, SzerkesztoMunkas};
use std::cell::Cell;
use std::sync::mpsc::Receiver;

pub(super) enum Uzenet {
    Haladas(u64, String, usize, usize),
    /// Az eredmény, és hogy a képek útja hány mappamozgatás utáni.
    Kesz(u64, Box<Kesz>, usize),
    /// A Mégse az indulás előtt érte: nem írt semmit.
    Elvetve(u64),
}

/// Egy kérés beadásának kimenete.
pub(super) enum Beadas {
    /// Nincs mit visszavonni.
    Nincs,
    /// A kérés rendben, de nincs mit írni (csak videó).
    Semmi,
    Tetel(u64),
}

/// Egy beadott, még fel nem dolgozott köteg.
pub(super) struct Fuggo {
    az: u64,
    pub(super) parancs: CsoportosParancs,
    /// Az írási hiba a hibasávban is látszik.
    pub(super) hibasav: bool,
    /// A várakozó sor a végét várja (#1104).
    pub(super) sorbol: bool,
    /// Az effekt panelje: az első mappa neve és a mappák száma.
    panel: Option<(String, usize)>,
    megszakitva: Arc<AtomicBool>,
    indult: Arc<AtomicBool>,
    /// A tétel végén zárul.
    vege: Receiver<()>,
}

pub(super) struct Sor {
    app: slint::Weak<AppWindow>,
    munkas: SzerkesztoMunkas,
    gyorstar: PathBuf,
    uzenet_ki: Sender<Uzenet>,
    felulet_ki: Sender<FeluletiEsemeny>,
    fuggok: RefCell<VecDeque<Fuggo>>,
    utolso_az: Cell<u64>,
}

impl Sor {
    pub(super) fn uj(
        app: &AppWindow,
        munkas: SzerkesztoMunkas,
        gyorstar: &Path,
        uzenet_ki: Sender<Uzenet>,
        felulet_ki: Sender<FeluletiEsemeny>,
    ) -> Self {
        Self {
            app: app.as_weak(),
            munkas,
            gyorstar: gyorstar.to_path_buf(),
            uzenet_ki,
            felulet_ki,
            fuggok: RefCell::default(),
            utolso_az: Cell::new(0),
        }
    }

    /// Egy kattintás kérése. `utana`: a futó mappamozgatás alatt kért tétel ennyi mozgatás végét
    /// várja meg; nélküle a kérés a várakozó sorból jön vagy azonnal indul.
    pub(super) fn kerelem(
        &self,
        parancs: CsoportosParancs,
        utak: Vec<PathBuf>,
        hibasav: bool,
        sorbol: bool,
        utana: Option<usize>,
    ) -> Beadas {
        let mut korabbi = Vec::new();
        if parancs == Visszavonas {
            korabbi = sor_kapu::visszavonas_atvesz();
            if korabbi.is_empty() {
                return Beadas::Nincs;
            }
        }
        // az új effekt felülírja az előző visszavonási lépést: a menüpont a köteg végéig szürke,
        // különben a régi lépés az új effektet is elvinné
        if matches!(parancs, Effekt(_)) && utak.iter().any(|ut| !video_e(ut)) {
            sor_kapu::visszavonas_beallit(None);
        }
        let az = self.bead(parancs, utak, korabbi, utana);
        let Some((az, panel, megszakitva, indult, vege)) = az else {
            if sorbol {
                let _ = self.felulet_ki.send(FeluletiEsemeny::SorbanAlltIrasKesz);
            }
            return Beadas::Semmi;
        };
        self.fuggok.borrow_mut().push_back(Fuggo {
            az,
            parancs,
            hibasav,
            sorbol,
            panel,
            megszakitva,
            indult,
            vege,
        });
        if self.elso() == Some(az) {
            self.panel_mutatasa();
        }
        Beadas::Tetel(az)
    }

    /// A tétel beadása a mentő sorba; `None`, ha nincs mit írni vagy a sor leállt.
    fn bead(
        &self,
        parancs: CsoportosParancs,
        utak: Vec<PathBuf>,
        korabbi: Vec<Korabbi>,
        utana: Option<usize>,
    ) -> Option<Beadott> {
        let app = self.app.upgrade()?;
        let mut panel = None;
        if parancs != Visszavonas {
            // a csillag videóra is hat, a többi parancs kihagyja
            let videora_is = matches!(parancs, Csillag(_));
            let kepek: Vec<PathBuf> = utak
                .iter()
                .filter(|u| videora_is || !video_e(u))
                .cloned()
                .collect();
            // a forgatás és a tükrözés figyelmeztetése a PicasaPy szerint előre, az effekté a
            // végén jön
            match parancs {
                Effekt(_) if kepek.is_empty() => tajekoztatas(&app, VIDEO_SZOVEG),
                Forgatas(_) | Tukrozes(_) if kepek.len() < utak.len() => {
                    tajekoztatas(&app, FORGATAS_SZOVEG);
                }
                _ => {}
            }
            if kepek.is_empty() {
                return None;
            }
            // panel és Mégse gomb csak az effektnél jár
            if matches!(parancs, Effekt(_)) {
                let elso = kepek.first().and_then(|u| u.parent()).map(nev);
                let mappak = csoportok(&kepek).map(|c| c.len()).unwrap_or(0);
                panel = Some((elso.unwrap_or_default(), mappak));
            }
        }
        let az = self.utolso_az.get() + 1;
        self.utolso_az.set(az);
        let (vege_ki, vege) = mpsc::channel::<()>();
        let (megszakitva, indult) = (Arc::new(AtomicBool::new(false)), Arc::default());
        let kapu = self.munkas.kapu();
        let tetel = Tetel {
            az,
            parancs,
            utak,
            korabbi,
            ettol: kapu.atvett(),
            utana,
            kapu,
            gyorstar: self.gyorstar.clone(),
            megszakitva: Arc::clone(&megszakitva),
            indult: Arc::clone(&indult),
            ki: self.uzenet_ki.clone(),
        };
        #[cfg(test)]
        let lassito = sor_kapu::kovetkezo_lassito();
        let sikerult = self.munkas.iras_a_sorban(Box::new(move || {
            // a csatorna a tétel végén zárul: a kilépés ezt várja meg
            let _vege = vege_ki;
            #[cfg(test)]
            if let Some(lassito) = lassito {
                lassito();
            }
            tetel.fut()
        }));
        if !sikerult {
            tajekoztatas(&app, "a szerkesztések mentő szála leállt");
            return None;
        }
        Some((az, panel, megszakitva, indult, vege))
    }

    pub(super) fn db(&self) -> usize {
        self.fuggok.borrow().len()
    }

    pub(super) fn elso(&self) -> Option<u64> {
        self.fuggok.borrow().front().map(|fuggo| fuggo.az)
    }

    /// Vár-e még le nem állított effekt: az ő lépése váltja majd a visszavonást.
    pub(super) fn effektet_var(&self) -> bool {
        self.fuggok
            .borrow()
            .iter()
            .any(|fuggo| fuggo.panel.is_some() && !fuggo.megszakitva.load(Ordering::Relaxed))
    }

    pub(super) fn kivesz(&self, az: u64) -> Option<Fuggo> {
        let mut fuggok = self.fuggok.borrow_mut();
        let hely = fuggok.iter().position(|fuggo| fuggo.az == az)?;
        fuggok.remove(hely)
    }

    /// A várakozó sor elért a tétel jegyéhez: igaz, ha még fut, és a végén jelez.
    pub(super) fn jegy_var(&self, az: u64) -> bool {
        let mut fuggok = self.fuggok.borrow_mut();
        let fuggo = fuggok.iter_mut().find(|fuggo| fuggo.az == az);
        fuggo.map(|fuggo| fuggo.sorbol = true).is_some()
    }

    /// Az élen álló effekt panelje.
    pub(super) fn panel_mutatasa(&self) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let adat = self.fuggok.borrow().front().and_then(|fuggo| {
            let leallitva = fuggo.megszakitva.load(Ordering::Relaxed);
            fuggo.panel.clone().filter(|_| !leallitva)
        });
        if let Some((mappa, mappak)) = adat {
            mappa_kiirasa(&app, &mappa);
            let panel = app.global::<CsoportosSzerkesztesAllapot>();
            panel.set_kesz(0);
            panel.set_osszes(i32::try_from(mappak).unwrap_or(i32::MAX));
            panel.set_aktiv(true);
        }
    }

    /// A Mégse gomb: a futó effekt az épp írt mappa után áll meg, a várakozók el sem indulnak.
    pub(super) fn megse(&self) {
        let fuggok = self.fuggok.borrow();
        for fuggo in fuggok.iter().filter(|fuggo| fuggo.panel.is_some()) {
            fuggo.megszakitva.store(true, Ordering::Relaxed);
        }
        let el_sem_indult = fuggok
            .front()
            .is_some_and(|f| f.panel.is_some() && !f.indult.load(Ordering::Relaxed));
        if let (true, Some(app)) = (el_sem_indult, self.app.upgrade()) {
            app.global::<CsoportosSzerkesztesAllapot>().set_aktiv(false);
        }
    }

    /// Bezáráskor a forgatás, a szöveg és a visszavonás minden mappára lefut, a várakozó is, mint
    /// a PicasaPy szinkron műveletei. A percekig futó effekt megszakad, de az épp írt mappája
    /// elkészül. Időkorlát nincs: a visszavonás lépése csak a memóriában él.
    pub(super) fn lezaras(&self) {
        self.megse();
        let fuggok: Vec<Fuggo> = self.fuggok.borrow_mut().drain(..).collect();
        for fuggo in fuggok {
            // semmit nem küld: a tétel végén a csatorna zárul
            let _ = fuggo.vege.recv();
        }
    }
}

type Beadott = (
    u64,
    Option<(String, usize)>,
    Arc<AtomicBool>,
    Arc<AtomicBool>,
    Receiver<()>,
);

/// Egy köteg a mentő szálon.
struct Tetel {
    az: u64,
    parancs: CsoportosParancs,
    utak: Vec<PathBuf>,
    korabbi: Vec<Korabbi>,
    ettol: usize,
    utana: Option<usize>,
    kapu: crate::szerkeszto_munkas::MentesKapu,
    gyorstar: PathBuf,
    megszakitva: Arc<AtomicBool>,
    indult: Arc<AtomicBool>,
    ki: Sender<Uzenet>,
}

impl Tetel {
    fn fut(self) -> AtirtLancok {
        let Tetel {
            az,
            parancs,
            mut utak,
            korabbi,
            ettol,
            utana,
            kapu,
            gyorstar,
            megszakitva,
            indult,
            ki,
        } = self;
        if let Some(mozgatasok) = utana {
            kapu.varj_mozgatasra(mozgatasok);
        }
        if matches!(parancs, Effekt(_)) && megszakitva.load(Ordering::Relaxed) {
            let _ = ki.send(Uzenet::Elvetve(az));
            return Vec::new();
        }
        if parancs == Visszavonas {
            utak = korabbi.iter().map(|(ut, _)| ut.clone()).collect();
        }
        // a mozgatást itt várja ki, és a kérés óta lezárultak szerinti utakra ír
        let jog = kapu.iras_kezd_tobb(&utak, ettol);
        indult.store(true, Ordering::Relaxed);
        let utak = jog.utak().to_vec();
        let korabbi = utak
            .iter()
            .cloned()
            .zip(korabbi)
            .map(|(ut, (_, ertekek))| (ut, ertekek))
            .collect();
        let haladas = haladas_jelzo(az, parancs, gyorstar, ki.clone());
        let munka = munka(parancs, utak, korabbi, megszakitva, haladas);
        let kesz = futtat(munka);
        let mozgatasok = jog.mozgatasok();
        let atirtak = match parancs {
            Effekt(_) | Visszavonas => kesz
                .utak
                .iter()
                .map(|ut| (ut.clone(), mozgatasok))
                .collect(),
            _ => Vec::new(),
        };
        let _ = ki.send(Uzenet::Kesz(az, Box::new(kesz), mozgatasok));
        atirtak
    }
}

/// A mappánkénti haladás: a szűrőláncot író kötegek a szerkesztés-naplóba is bekerülnek,
/// enélkül a visszavonás külső felülírásnak látszana.
fn haladas_jelzo(
    az: u64,
    parancs: CsoportosParancs,
    gyorstar: PathBuf,
    ki: Sender<Uzenet>,
) -> Box<Haladas<'static>> {
    let naplozando = matches!(parancs, Effekt(_) | Visszavonas).then_some(gyorstar);
    Box::new(move |utak, mappa, kesz, osszes| {
        if let Some(gyorstar) = &naplozando {
            crate::figyelmezteto_felulet::koteg_naplozasa(gyorstar, utak);
        }
        let _ = ki.send(Uzenet::Haladas(az, mappa, kesz, osszes));
    })
}

/// A parancs munkája.
fn munka(
    parancs: CsoportosParancs,
    utak: Vec<PathBuf>,
    korabbi: Vec<Korabbi>,
    megszakitva: Arc<AtomicBool>,
    haladas: Box<Haladas<'static>>,
) -> Box<dyn FnOnce() -> Kesz> {
    match parancs {
        Effekt(effekt) => Box::new(move || alkalmaz(&utak, effekt, &megszakitva, &haladas)),
        Forgatas(delta) => Box::new(move || forgat(&utak, delta, &megszakitva, &haladas)),
        Szoveg(lathato) => {
            Box::new(move || szoveg_lathatosag(&utak, lathato, &megszakitva, &haladas))
        }
        Tukrozes(bit) => Box::new(move || jelek::tukroz(&utak, bit, &megszakitva, &haladas)),
        Csillag(mod_ertek) => {
            Box::new(move || jelek::csillagoz(&utak, mod_ertek, &megszakitva, &haladas))
        }
        Visszavonas => Box::new(move || visszavonas(&korabbi, &megszakitva, &haladas)),
    }
}

fn futtat(munka: Box<dyn FnOnce() -> Kesz>) -> Kesz {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(munka)).unwrap_or_else(|_| Kesz {
        korabbi: Vec::new(),
        utak: Vec::new(),
        figyelmeztetes: None,
        hiba: Some("a művelet váratlanul megállt".into()),
        forgatasok: HashMap::new(),
        csillagok: HashMap::new(),
    })
}
