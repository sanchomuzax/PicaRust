//! A nagyított nézet teljes felbontású képe (#932, #965): háttérszál dekódolja, és a nézet
//! méretére szűrve kicsinyíti. Egyszerre legfeljebb egy ilyen munka fut, a közben érkező
//! kérések közül csak a legutóbbi indul utána. Szerkesztéskor az előző éles kép rövid ideig
//! marad kint, utána a szerkesztő gyors előnézete látszik, amíg az új éles kép elkészül. A gyorsnéző a mentett képet, a rendes néző a szerkesztő legutóbbi tartalmát mutatja.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use image::RgbImage;
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer};

use crate::felulet_generalt::NezoNagyitasAllapot;
use crate::nezo_megjelenitett::{self, Megjelenitett};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::szerkeszto::Elonezet;
use crate::{AppWindow, GyorsNezoAllapot};

/// Ennyi ideig marad kint a régi tartalmú éles kép: a gyorsan elkészülő új kép így villanás
/// nélkül váltja, a lassúnál a szerkesztő élő előnézete látszik.
const REGI_KEP_TURES: Duration = Duration::from_millis(300);

/// A nézet méretére kicsinyítés célja fizikai képpontban.
type Cel = (u32, u32);

/// A kész háttérmunka.
enum Keszult {
    /// A teljes kép a forgatás előtti (vágott) méretével, és ha kell, kicsinyítve is.
    Teljes {
        kep: Pixelek,
        meret: (u32, u32),
        kicsi: Option<(Cel, Pixelek)>,
        forras: Elonezet,
    },
    Kicsi {
        cel: Cel,
        kep: Pixelek,
    },
}

type Eredmeny = Result<Keszult, String>;

/// A szerkesztett tartalom; változásakor a teljes kép elavul.
#[derive(Clone, PartialEq)]
struct Tartalom {
    lanc: String,
    crop: Option<String>,
    blokkok: Vec<SzovegBlokk>,
}

/// Amelyik kép melyik forgatással és tartalommal látszik. A gyorsnéző a mentett képet
/// mutatja, ott nincs külön tartalom.
#[derive(Clone, PartialEq)]
struct Kulcs {
    kep: PathBuf,
    forgatas: u8,
    /// A fájl változata: a lemezen megváltozott kép újra dekódolódik.
    valtozat: u64,
    tartalom: Option<Tartalom>,
}

impl Kulcs {
    fn ugyanaz_a_fajl(&self, masik: &Self) -> bool {
        self.kep == masik.kep && self.valtozat == masik.valtozat
    }

    /// Ugyanaz a fájl ugyanúgy forgatva: a régi tartalmú éles kép a következőig kint maradhat.
    fn ugyanaz_a_kep(&self, masik: &Self) -> bool {
        self.ugyanaz_a_fajl(masik)
            && self.forgatas == masik.forgatas
            && self.tartalom.is_some() == masik.tartalom.is_some()
    }

    /// A `self` kulcsú kép rövid ideig mutatható-e a `kert` kérés helyett. Illesztett nézetben
    /// a teljes kép nem látszik, ezért ott csak a pontos egyezés marad meg.
    fn atmenetileg_illik(&self, kert: Option<&Self>, nagyitva: bool) -> bool {
        nagyitva && kert.is_some_and(|kert| self.ugyanaz_a_kep(kert))
    }
}

/// A kint lévő teljes kép.
struct Kesz {
    kulcs: Kulcs,
    /// Forgatás előtti (vágott) méret.
    meret: (i32, i32),
    /// A kitett kicsinyített kép célja.
    kicsi: Option<Cel>,
    /// Mióta kér a szerkesztő ettől eltérő tartalmat.
    elavult: Option<Instant>,
}

#[derive(Default)]
pub(super) struct TeljesKep {
    kesz: Option<Kesz>,
    /// Legfeljebb egy háttérmunka: a fogadóját nem dobjuk el, így nem halmozódnak a szálak.
    /// A célméret csak a kicsinyítő munkánál van meg, a teljes kép dekódolásánál nincs.
    varo: Option<(Kulcs, Option<Cel>, Receiver<Eredmeny>)>,
    /// Az olvashatatlannak bizonyult kérés ugyanabban a folyamatos kérésben nem indul
    /// újra: illesztés vagy másik tartalom kérése után újra indulhat.
    hibas: Option<Kulcs>,
    /// A dekódolt forrás: a csúszka és a retusálás nem olvassa újra a fájlt.
    forras: Option<(Kulcs, Elonezet)>,
}

impl TeljesKep {
    /// Ütemenként: az elavult kép eldobása, a kész munka átvétele, nagyításkor a következő.
    pub(super) fn utem(&mut self, app: &AppWindow, allapot: &RefCell<Allapot>) {
        let gyorskep = app.global::<GyorsNezoAllapot>();
        let gyors = gyorskep.get_aktiv();
        let megjelenitett = (!gyors && app.get_nezo_nyitva())
            .then(|| latott(allapot))
            .flatten();
        let kert = kert_kulcs(app, allapot, gyors, megjelenitett.as_ref());
        let nagyitva = if gyors {
            gyorskep.get_nagyitas() > 0.0
        } else {
            app.global::<NezoNagyitasAllapot>().get_ertek() > 0.0
        };
        self.elavultat_eldob(&gyorskep, kert.as_ref(), nagyitva);
        self.atvesz(&gyorskep, kert.as_ref(), nagyitva);
        // a dekódolási hiba tiltása csak ugyanarra a folyamatos, nagyított kérésre él:
        // illesztés után vagy másik tartalom kérésekor a kép újra indulhat, így a
        // közben újra olvasható fájl tartalma is megjelenik
        if !nagyitva || self.hibas.as_ref() != kert.as_ref() {
            self.hibas = None;
        }
        if let Some(kulcs) = kert.filter(|_| nagyitva) {
            self.kovetkezot_indit(app, &gyorskep, kulcs);
        }
        // Az 1:1 mércéje a vágás utáni méret. Ütemenként írjuk, mert az átméretezés utáni
        // újradekódolás a vágatlan fájlméretet teszi vissza.
        let meret = self
            .kesz
            .as_ref()
            .map(|kesz| kesz.meret)
            .or_else(|| megjelenitett.map(|m| egesz_meret(m.vagott_meret())));
        if let Some((szel, mag)) = meret {
            gyorskep.set_fajl_szel(szel);
            gyorskep.set_fajl_mag(mag);
        }
    }

    fn elavultat_eldob(
        &mut self,
        gyorskep: &GyorsNezoAllapot<'_>,
        kert: Option<&Kulcs>,
        nagyitva: bool,
    ) {
        let eldobando = self.kesz.as_mut().is_some_and(|kesz| {
            if kert == Some(&kesz.kulcs) {
                kesz.elavult = None;
                return false;
            }
            !kesz.kulcs.atmenetileg_illik(kert, nagyitva)
                || kesz.elavult.get_or_insert_with(Instant::now).elapsed() >= REGI_KEP_TURES
        });
        if eldobando {
            self.kesz = None;
            gyorskep.set_teljes_kep(Image::default());
            gyorskep.set_kicsinyitett_kep(Image::default());
        }
        // a dekódolt forrás csak nagyítva, ugyanahhoz a fájlhoz foglal memóriát
        self.forras = self
            .forras
            .take()
            .filter(|(regi, _)| nagyitva && kert.is_some_and(|kert| regi.ugyanaz_a_fajl(kert)));
    }

    /// A megérkezett kép átvétele; az időközben elavultat eldobja. A közbenső tartalom képe
    /// csak akkor kerül ki, ha még éles kép van kint: az élő előnézetet régebbi nem válthatja.
    fn atvesz(&mut self, gyorskep: &GyorsNezoAllapot<'_>, kert: Option<&Kulcs>, nagyitva: bool) {
        let Some((kulcs, kicsi_cel, valasz)) = self.varo.take() else {
            return;
        };
        match valasz.try_recv() {
            Err(TryRecvError::Empty) => self.varo = Some((kulcs, kicsi_cel, valasz)),
            Ok(Ok(Keszult::Teljes {
                kep,
                meret,
                kicsi,
                forras,
            })) => {
                self.forras = Some((kulcs.clone(), forras));
                let pontos = kert == Some(&kulcs);
                if pontos || (self.kesz.is_some() && kulcs.atmenetileg_illik(kert, nagyitva)) {
                    gyorskep.set_teljes_kep(kep_slintbe(&kep));
                    let cel = kicsi.as_ref().map(|(cel, _)| *cel);
                    gyorskep.set_kicsinyitett_kep(
                        kicsi.map_or_else(Image::default, |(_, kicsi)| kep_slintbe(&kicsi)),
                    );
                    self.kesz = Some(Kesz {
                        kulcs,
                        meret: egesz_meret(meret),
                        kicsi: cel,
                        elavult: None,
                    });
                }
            }
            Ok(Ok(Keszult::Kicsi { cel, kep })) => {
                if let Some(kesz) = self.kesz.as_mut().filter(|kesz| kesz.kulcs == kulcs) {
                    kesz.kicsi = Some(cel);
                    gyorskep.set_kicsinyitett_kep(kep_slintbe(&kep));
                }
            }
            Ok(Err(hiba)) => {
                crate::naplo(&format!(
                    "nagyított nézet: a teljes kép nem olvasható: {hiba}"
                ));
                self.hiba_kezel(gyorskep, kert, kulcs, kicsi_cel);
            }
            Err(TryRecvError::Disconnected) => {
                self.hiba_kezel(gyorskep, kert, kulcs, kicsi_cel);
            }
        }
    }

    /// Háttérmunka hibája. Kicsinyítés hibájánál a teljes kép kint marad, és ugyanaz a
    /// célméret nem indul újra, de a teljes kép dekódolása nem tiltódik le. Dekódolási
    /// hibánál a régi tartalmú éles kép azonnal lekerül, hogy a kép mostani tartalmának
    /// előnézete látszódjon, ne az előző tartalom.
    fn hiba_kezel(
        &mut self,
        gyorskep: &GyorsNezoAllapot<'_>,
        kert: Option<&Kulcs>,
        kulcs: Kulcs,
        kicsi_cel: Option<Cel>,
    ) {
        if let Some(cel) = kicsi_cel {
            if let Some(kesz) = self.kesz.as_mut().filter(|kesz| kesz.kulcs == kulcs) {
                kesz.kicsi = Some(cel);
            }
            return;
        }
        if kert == Some(&kulcs) && self.kesz.as_ref().is_some_and(|kesz| kesz.kulcs != kulcs) {
            self.kesz = None;
            gyorskep.set_teljes_kep(Image::default());
            gyorskep.set_kicsinyitett_kep(Image::default());
        }
        self.hibas = Some(kulcs);
    }

    /// A legutóbbi kéréshez hiányzó munka indítása: a teljes kép, vagy csak a nézet méretére
    /// kicsinyítése.
    fn kovetkezot_indit(&mut self, app: &AppWindow, gyorskep: &GyorsNezoAllapot<'_>, kulcs: Kulcs) {
        let cel = kirajzolt_meret(app);
        let Some(kesz) = self.kesz.as_mut().filter(|kesz| kesz.kulcs == kulcs) else {
            if self.varo.is_none() && self.hibas.as_ref() != Some(&kulcs) {
                let forras = self
                    .forras
                    .as_ref()
                    .filter(|(regi, _)| regi.ugyanaz_a_fajl(&kulcs))
                    .map(|(_, forras)| forras.clone());
                self.varo = Some((kulcs.clone(), None, teljes_kep(kulcs, forras, cel)));
            }
            return;
        };
        let teljes = gyorskep.get_teljes_kep();
        let meret = teljes.size();
        match cel.filter(|cel| cel.0 < meret.width && cel.1 < meret.height) {
            // nagyításkor a teljes kép képpontjai kellenek
            None => {
                if kesz.kicsi.take().is_some() {
                    gyorskep.set_kicsinyitett_kep(Image::default());
                }
            }
            Some(cel) if kesz.kicsi != Some(cel) && self.varo.is_none() => {
                if let Some(puffer) = teljes.to_rgb8() {
                    self.varo = Some((kulcs, Some(cel), kicsinyites(puffer, cel)));
                }
            }
            Some(_) => {}
        }
    }
}

/// A nagyított kép kirajzolt mérete fizikai képpontban.
fn kirajzolt_meret(app: &AppWindow) -> Option<Cel> {
    let nagyitas = app.global::<NezoNagyitasAllapot>();
    let arany = app.window().scale_factor();
    let oldal = |hossz: f32| (hossz * arany).round().max(0.0) as u32;
    let cel = (
        oldal(nagyitas.get_rajz_szel()),
        oldal(nagyitas.get_rajz_mag()),
    );
    (cel.0 > 0 && cel.1 > 0).then_some(cel)
}

/// A rendes néző képén a szerkesztő legutóbb kért tartalma.
fn latott(allapot: &RefCell<Allapot>) -> Option<Megjelenitett> {
    let id = allapot.borrow().nezo_horgony()?;
    let (ut, _) = super::nezo_adat(allapot)?;
    nezo_megjelenitett::utolso(id, &ut)
}

/// A most látszó kép kulcsa; videón és betöltés előtt nincs. Nyitott szerkesztőeszköznél is
/// a teljes kép látszik, a függőben lévő folttal és a felirattal együtt.
fn kert_kulcs(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    gyors: bool,
    megjelenitett: Option<&Megjelenitett>,
) -> Option<Kulcs> {
    if !gyors && !app.get_nezo_nyitva() {
        return None;
    }
    let (kep, video) = super::nezo_adat(allapot)?;
    if video {
        return None;
    }
    let tartalom = if gyors {
        None
    } else {
        let m = megjelenitett?;
        Some(Tartalom {
            lanc: m.lanc.clone(),
            crop: m.crop.clone(),
            blokkok: crate::nezo_felirat::beegetett_blokkok(),
        })
    };
    Some(Kulcs {
        kep,
        forgatas: app.get_nezo_forgatas().rem_euclid(4) as u8,
        valtozat: nezo_megjelenitett::fajl_valtozat(),
        tartalom,
    })
}

fn egesz_meret((szel, mag): (u32, u32)) -> (i32, i32) {
    let egesz = |el: u32| i32::try_from(el).unwrap_or(i32::MAX);
    (egesz(szel), egesz(mag))
}

fn hatterben(munka: impl FnOnce() -> Eredmeny + Send + 'static) -> Receiver<Eredmeny> {
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || drop(ki.send(munka())));
    be
}

/// A kép teljes felbontásban, a nézet méretére szűrt változatával együtt: a kettő egyszerre
/// kerül ki, így nem villan fel a recés kicsinyítés.
fn teljes_kep(kulcs: Kulcs, forras: Option<Elonezet>, cel: Option<Cel>) -> Receiver<Eredmeny> {
    hatterben(move || {
        #[cfg(test)]
        let _meres = horog::indul(&kulcs.kep);
        let forras = match forras {
            Some(forras) => forras,
            None => crate::munkasok::teljes_forras(&kulcs.kep)?,
        };
        let (kep, meret) = match &kulcs.tartalom {
            Some(t) => crate::munkasok::teljes_kep_tartalommal(
                &forras,
                kulcs.forgatas,
                &t.lanc,
                t.crop.as_deref(),
                &t.blokkok,
            ),
            None => crate::munkasok::teljes_mentett_kep(&forras, &kulcs.kep, kulcs.forgatas),
        };
        let (kep, kicsi) = match cel {
            Some(cel) => {
                let (kep, kicsi) = kicsinyit(kep, cel)?;
                (kep, kicsi.map(|kicsi| (cel, kicsi)))
            }
            None => (kep, None),
        };
        Ok(Keszult::Teljes {
            kep,
            meret,
            kicsi,
            forras,
        })
    })
}

/// A már kint lévő teljes kép újra kicsinyítése, például a csúszka mozgatásakor.
fn kicsinyites(puffer: SharedPixelBuffer<Rgb8Pixel>, cel: Cel) -> Receiver<Eredmeny> {
    hatterben(move || {
        let kep = Pixelek {
            szel: puffer.width(),
            mag: puffer.height(),
            rgb: puffer.as_bytes().to_vec(),
        };
        match kicsinyit(kep, cel)?.1 {
            Some(kep) => Ok(Keszult::Kicsi { cel, kep }),
            None => Err("a kicsinyítés célja nem kisebb a képnél".to_owned()),
        }
    })
}

/// Visszaadja a képet, és ha a cél kisebb nála, háromszögszűrővel kicsinyített változatát,
/// ahogy a `nezo_kijelzo` (a rajzoló simítás nélkül méretez).
fn kicsinyit(kep: Pixelek, (szel, mag): Cel) -> Result<(Pixelek, Option<Pixelek>), String> {
    if szel >= kep.szel || mag >= kep.mag {
        return Ok((kep, None));
    }
    let forras = RgbImage::from_raw(kep.szel, kep.mag, kep.rgb)
        .ok_or_else(|| "a kép puffere hiányos".to_owned())?;
    let kicsi = pr_render::kepernyo_meret::kicsinyit_triangle(&forras, szel, mag);
    Ok((Pixelek::from(forras), Some(Pixelek::from(kicsi))))
}

/// A próbák ezzel számolják és tartják fel a dekódolásokat (képenként, hogy a párhuzamos
/// próbák ne zavarják egymást).
#[cfg(test)]
pub(crate) mod horog {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    #[derive(Default, Clone, Copy)]
    pub(crate) struct Allas {
        pub(crate) indult: usize,
        pub(crate) csucs: usize,
        futo: usize,
        zarva: bool,
    }

    static ALLASOK: Mutex<BTreeMap<PathBuf, Allas>> = Mutex::new(BTreeMap::new());

    fn modosit<T>(ut: &Path, mit: impl FnOnce(&mut Allas) -> T) -> Option<T> {
        ALLASOK
            .lock()
            .ok()
            .map(|mut allasok| mit(allasok.entry(ut.to_path_buf()).or_default()))
    }

    pub(crate) fn allas(ut: &Path) -> Allas {
        modosit(ut, |allas| *allas).unwrap_or_default()
    }

    /// A számlálók nullázása; `zarva` esetén a dekódolások a `nyit` hívásig állnak.
    pub(crate) fn ujra(ut: &Path, zarva: bool) {
        modosit(ut, |allas| {
            allas.indult = 0;
            allas.csucs = allas.futo;
            allas.zarva = zarva;
        });
    }

    pub(crate) fn nyit(ut: &Path) {
        modosit(ut, |allas| allas.zarva = false);
    }

    pub(super) struct Meres(PathBuf);

    pub(super) fn indul(ut: &Path) -> Meres {
        modosit(ut, |allas| {
            allas.indult += 1;
            allas.futo += 1;
            allas.csucs = allas.csucs.max(allas.futo);
        });
        // egy elfelejtett zár sem akaszthatja meg a próbasort
        let hatarido = Instant::now() + Duration::from_secs(60);
        while allas(ut).zarva && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(5));
        }
        Meres(ut.to_path_buf())
    }

    impl Drop for Meres {
        fn drop(&mut self) {
            modosit(&self.0, |allas| allas.futo -= 1);
        }
    }
}
