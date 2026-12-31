//! Az arckereső háttérszál és sora (#986). Egy kép egyszer kerül sorba; a menüből indított
//! keresés a háttérsor elé áll, és az előző ilyen keresés helyére lép. A videót, a keresésből
//! kizárt mappa képét és az azonosított arcú képet a szál hagyja ki a PicasaPy `_build_pending`
//! szerint, így a felület szála ehhez sem olvas lemezt.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use pr_faces::{arc::ArcVizsgalatiHiba, arc::Detektor, arcnaplo};
use pr_ini::IniDocument;
use pr_scan::fajltipusok::Fajta;

use super::figyelt_gyokerek::feloldott_utvonal;
use super::kereso_szal::arc_azonositok;
use super::Foto;
use crate::{naplo, prioritas};

/// A Mappakezelőben az arcfelismerésből kizárt mappák listája a gyorstárban.
pub(crate) const ARCKIZARAS_FAJL: &str = "frexcludefolders.txt";
/// A Picasa mellőzést jelző kontaktazonosítója.
const MELLOZOTT_ARC: &str = "ffffffffffffffff";
/// Ennyi időnként néz a várakozó szál új kézi keresés után.
const KERES_UTEM: Duration = Duration::from_millis(200);

/// A kép arcainak száma, dekódolhatatlanság vagy detektorhiba.
pub(crate) type Vizsgalo = Box<dyn FnMut(&Path) -> Result<Option<usize>, String>>;

/// Az állapotsor számlálója és a felület meg az arckereső szál közös sora.
#[derive(Default)]
pub struct ArcSzamlalo {
    pub kesz: AtomicUsize,
    pub osszes: AtomicUsize,
    sor: Mutex<ArcSor>,
}

#[derive(Default)]
struct ArcSor {
    /// A sorban álló, az `osszes`-be beszámított képek.
    sorban: HashMap<String, Igeny>,
    /// Az ebben a futásban már megvizsgált képek: nem kerülnek újra sorba.
    vizsgalt: HashSet<String>,
    /// A még fel nem vett kézi keresés; az újabb felülírja.
    keres: Option<Vec<Foto>>,
    /// Naplóba került már, hogy a kézi keresés modell hiányában nem indul.
    modell_jelzes: bool,
}

/// Melyik sorban áll a kép.
#[derive(Default)]
struct Igeny {
    hatter: bool,
    kezi: bool,
}

fn kulcs(foto: &Foto) -> String {
    arcnaplo::kulcs(&foto.ut, foto.meret, foto.mtime_ns)
}

impl ArcSzamlalo {
    fn sor(&self) -> MutexGuard<'_, ArcSor> {
        // a sor minden módosítása teljes, ezért mérgezett zár után is használható
        self.sor.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A háttérsorba teszi a képet, ha még nem áll ott, és nem vizsgálta meg a szál.
    pub(crate) fn hatterbe(&self, foto: Foto, ki: &Sender<Foto>) {
        let kulcs = kulcs(&foto);
        let mut sor = self.sor();
        let ismert = sor.sorban.get(&kulcs).is_some_and(|igeny| igeny.hatter);
        if ismert || sor.vizsgalt.contains(&kulcs) {
            return;
        }
        self.igenyel(&mut sor, kulcs.clone()).hatter = true;
        if ki.send(foto).is_err() {
            self.elvet(&mut sor, &kulcs);
            naplo("az arckereso szal leallt");
        }
    }

    /// Menüből indított keresés: az előző, még el nem végzett ilyen keresés helyére lép.
    pub(crate) fn kezi_keres(&self, fotok: Vec<Foto>) {
        self.sor().keres = Some(fotok);
    }

    #[cfg(test)]
    pub(crate) fn modell_jelzes(&self) -> bool {
        self.sor().modell_jelzes
    }

    /// A kép bejegyzése a sorban; az új bejegyzés az `osszes`-t is növeli.
    fn igenyel<'a>(&self, sor: &'a mut ArcSor, kulcs: String) -> &'a mut Igeny {
        sor.sorban.entry(kulcs).or_insert_with(|| {
            self.osszes.fetch_add(1, Ordering::SeqCst);
            Igeny::default()
        })
    }

    /// A kép vizsgálat nélkül kerül le a sorról, a számlálóról is.
    fn elvet(&self, sor: &mut ArcSor, kulcs: &str) {
        if sor.sorban.remove(kulcs).is_some() {
            self.osszes.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Az új kézi keresés sora: az előző maradéka lekerül, a vizsgálandó képek számolva jönnek.
    fn kezi_sor(
        &self,
        elozo: &VecDeque<Foto>,
        fotok: Vec<Foto>,
        szuro: &mut Szuro,
    ) -> VecDeque<Foto> {
        // a lemezolvasás a záron kívül fut, hogy a felület szála ne várjon rá
        let vizsgalando: Vec<Foto> = fotok
            .into_iter()
            .filter(|foto| !szuro.kimarad(foto))
            .collect();
        let mut sor = self.sor();
        for foto in elozo {
            let kulcs = kulcs(foto);
            match sor.sorban.get_mut(&kulcs) {
                // a háttérsorban is áll: ott sorra kerül
                Some(igeny) if igeny.hatter => igeny.kezi = false,
                Some(_) => self.elvet(&mut sor, &kulcs),
                None => {}
            }
        }
        let mut uj = VecDeque::new();
        for foto in vizsgalando {
            let kulcs = kulcs(&foto);
            if sor.vizsgalt.contains(&kulcs) {
                continue;
            }
            let igeny = self.igenyel(&mut sor, kulcs);
            if !igeny.kezi {
                igeny.kezi = true;
                uj.push_back(foto);
            }
        }
        uj
    }

    /// Egy kép elkészült; a `megvizsgalt` kép ebben a futásban nem kerül újra sorba.
    fn elkeszult(&self, kulcs: String, megvizsgalt: bool) -> Option<usize> {
        let mut sor = self.sor();
        sor.sorban.remove(&kulcs);
        if megvizsgalt {
            sor.vizsgalt.insert(kulcs);
        }
        let kesz = self.kesz.fetch_add(1, Ordering::SeqCst) + 1;
        (kesz == self.osszes.load(Ordering::SeqCst)).then_some(kesz)
    }
}

/// Egy fájl tartalma a módosítási idejével és méretével: csak változáskor olvasandó újra.
#[derive(Default)]
struct Olvasott<T> {
    jel: Option<(SystemTime, u64)>,
    ertek: T,
}

fn fajljel(ut: &Path) -> Option<(SystemTime, u64)> {
    let adat = std::fs::metadata(ut).ok()?;
    Some((adat.modified().ok()?, adat.len()))
}

/// A PicasaPy kihagyási feltételei: videó, kizárt mappa, azonosított arc az ini-ben.
struct Szuro {
    kizaras_ut: PathBuf,
    kizartak: Olvasott<Vec<PathBuf>>,
    iniek: HashMap<PathBuf, Olvasott<Option<IniDocument>>>,
}

impl Szuro {
    fn uj(kizaras_ut: PathBuf) -> Self {
        Self {
            kizaras_ut,
            kizartak: Olvasott::default(),
            iniek: HashMap::new(),
        }
    }

    fn kimarad(&mut self, foto: &Foto) -> bool {
        let (Some(mappa), Some(nev)) = (foto.ut.parent(), foto.ut.file_name()) else {
            return false;
        };
        foto.fajta() == Some(Fajta::Video)
            || self.kizart(mappa)
            || self.azonositott(mappa, &nev.to_string_lossy())
    }

    fn kizart(&mut self, mappa: &Path) -> bool {
        let jel = fajljel(&self.kizaras_ut);
        if self.kizartak.jel != jel {
            let ertek = std::fs::read(&self.kizaras_ut)
                .ok()
                .and_then(|bajtok| pr_scan::exclude::read_exclude_folders(&bajtok).ok())
                .unwrap_or_default()
                .iter()
                .map(|ut| feloldott_utvonal(Path::new(ut)))
                .collect();
            self.kizartak = Olvasott { jel, ertek };
        }
        !self.kizartak.ertek.is_empty()
            && pr_scan::exclude::is_excluded(&feloldott_utvonal(mappa), &self.kizartak.ertek)
    }

    fn azonositott(&mut self, mappa: &Path, nev: &str) -> bool {
        let ut = mappa.join(".picasa.ini");
        let jel = fajljel(&ut);
        let ini = self.iniek.entry(mappa.to_path_buf()).or_default();
        if ini.jel != jel {
            let ertek = std::fs::read(&ut)
                .ok()
                .and_then(|bajtok| IniDocument::parse(&bajtok).ok());
            *ini = Olvasott { jel, ertek };
        }
        ini.ertek
            .as_ref()
            .and_then(|dokumentum| dokumentum.section(nev))
            .and_then(|szakasz| szakasz.get("faces"))
            .is_some_and(|arcok| {
                arc_azonositok(arcok).any(|azonosito| {
                    !azonosito.trim_matches('0').is_empty()
                        && !azonosito.eq_ignore_ascii_case(MELLOZOTT_ARC)
                })
            })
    }
}

fn betolt_naplozva(modell: &Path) -> Result<Vizsgalo, String> {
    match Detektor::betolt(modell) {
        Ok(mut detektor) => {
            naplo("arckereses: YuNet (ONNX Runtime, 1 szal)");
            Ok(Box::new(move |kep: &Path| {
                detektor.arcok_szama_reszletezve(kep).map_or_else(
                    |hiba| match hiba {
                        ArcVizsgalatiHiba::Dekodolas(_) => Ok(None),
                        ArcVizsgalatiHiba::Detektalas(hiba) => Err(hiba),
                    },
                    |arcok| Ok(Some(arcok)),
                )
            }))
        }
        Err(hiba) => {
            naplo(&format!("arckereses kikapcsolva: {hiba}"));
            Err(hiba)
        }
    }
}

/// Egy szál a legalacsonyabb prioritással; a modellt az első képnél tölti be.
pub fn indit_arckereso(
    modell: PathBuf,
    naploja: PathBuf,
    szamlalo: Arc<ArcSzamlalo>,
) -> Sender<Foto> {
    indit_vizsgaloval(naploja, szamlalo, move || betolt_naplozva(&modell))
}

/// Az arckereső szál a megadott vizsgálóval; a próba hamisítottat ad.
pub(crate) fn indit_vizsgaloval(
    naploja: PathBuf,
    szamlalo: Arc<ArcSzamlalo>,
    betolt: impl FnOnce() -> Result<Vizsgalo, String> + Send + 'static,
) -> Sender<Foto> {
    let (ki, be) = mpsc::channel::<Foto>();
    std::thread::spawn(move || {
        prioritas::sajat_szal(prioritas::LEGALACSONYABB);
        Arckereso {
            szuro: Szuro::uj(naploja.with_file_name(ARCKIZARAS_FAJL)),
            naploja,
            szamlalo,
            betolto: Some(Box::new(betolt)),
            vizsgalo: None,
            kezi: VecDeque::new(),
            arcok: 0,
            kezdet: Instant::now(),
        }
        .fut(&be);
    });
    ki
}

/// A vizsgálót az első igénynél előállító lépés.
type Betolto = Box<dyn FnOnce() -> Result<Vizsgalo, String>>;

/// Az arckereső szál saját állapota.
struct Arckereso {
    naploja: PathBuf,
    szamlalo: Arc<ArcSzamlalo>,
    szuro: Szuro,
    betolto: Option<Betolto>,
    vizsgalo: Option<Result<Vizsgalo, String>>,
    /// A folyamatban lévő kézi keresés hátralévő képei; a háttérsor elé mennek.
    kezi: VecDeque<Foto>,
    arcok: usize,
    kezdet: Instant,
}

impl Arckereso {
    fn fut(mut self, be: &Receiver<Foto>) {
        loop {
            let keres = self.szamlalo.sor().keres.take();
            if let Some(fotok) = keres {
                self.kezi_felvesz(fotok);
            }
            let foto = match self.kezi.pop_front() {
                Some(foto) => foto,
                None => match be.recv_timeout(KERES_UTEM) {
                    Ok(foto) => foto,
                    Err(RecvTimeoutError::Timeout) => {
                        // tétlenül a beolvasott ini-fájlok nem foglalnak memóriát
                        self.szuro.iniek.clear();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                },
            };
            self.feldolgoz(foto);
        }
    }

    fn betoltes_ha_kell(&mut self) {
        if let Some(betolt) = self.betolto.take() {
            self.kezdet = Instant::now();
            self.vizsgalo = Some(betolt());
        }
    }

    /// Modell hiányában a kézi keresés nem indul; a PicasaPy is csak egyszer naplózza.
    fn kezi_felvesz(&mut self, fotok: Vec<Foto>) {
        self.betoltes_ha_kell();
        if let Some(Err(hiba)) = &self.vizsgalo {
            let mut sor = self.szamlalo.sor();
            if !std::mem::replace(&mut sor.modell_jelzes, true) {
                naplo(&format!("az arcfelismeres nem indul: {hiba}"));
            }
            return;
        }
        self.kezi = self.szamlalo.kezi_sor(&self.kezi, fotok, &mut self.szuro);
    }

    fn feldolgoz(&mut self, foto: Foto) {
        let kulcs = kulcs(&foto);
        if self.szamlalo.sor().vizsgalt.contains(&kulcs) {
            // a kézi keresés már elvégezte, és akkor be is számolta
            return;
        }
        if self.szuro.kimarad(&foto) {
            self.szamlalo.elvet(&mut self.szamlalo.sor(), &kulcs);
            return;
        }
        self.betoltes_ha_kell();
        let megvizsgalt = self.vizsgal(&foto);
        if let Some(kesz) = self.szamlalo.elkeszult(kulcs, megvizsgalt) {
            naplo(&format!(
                "arckereses utolerte: {kesz} kep, {} arc, {:.1} s ota",
                self.arcok,
                self.kezdet.elapsed().as_secs_f64()
            ));
        }
    }

    /// A kép vizsgálata; a dekódolási hiba kész, a detektorhiba újrapróbálható.
    fn vizsgal(&mut self, foto: &Foto) -> bool {
        let Some(Ok(vizsgalo)) = self.vizsgalo.as_mut() else {
            return false;
        };
        match vizsgalo(&foto.ut) {
            Ok(Some(n)) => {
                self.arcok += n;
                if let Err(e) =
                    arcnaplo::hozzafuz(&self.naploja, &foto.ut, foto.meret, foto.mtime_ns, n)
                {
                    naplo(&format!("arcnaplo-hiba: {e}"));
                }
                true
            }
            Ok(None) => true,
            Err(e) => {
                naplo(&format!("arckeresési hiba: {e}"));
                false
            }
        }
    }
}
