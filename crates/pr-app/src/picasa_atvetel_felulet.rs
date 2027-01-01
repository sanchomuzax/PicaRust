//! A régi Picasa adatainak párbeszédét köti a háttérben kereső könyvtárhoz.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::Arc;
use std::time::Duration;

use slint::{ComponentHandle, Timer, TimerMode};

use crate::beallitas_tar::BeallitasIro;
use crate::gyujtemeny_jelszo::GyujtemenyAllapot;
use crate::naplo;
use crate::picasa_atvetel::{
    AdatImportEredmeny, JavasoltMappa, KeresesiKornyezet, Muvelet, PicasaTelepites, UtvonalLekepzes,
};
use crate::{AppWindow, GyorsNezoAllapot};

#[path = "picasa_atvetel_felulet_fajlmuveletek.rs"]
mod fajlmuveletek;
#[path = "picasa_atvetel_felulet_kezelok.rs"]
mod kezelok;
#[path = "picasa_atvetel_kiegeszites.rs"]
mod kiegeszites;
#[path = "picasa_atvetel_felulet_megjelenites.rs"]
mod megjelenites;
#[path = "picasa_atvetel_felulet_szalak.rs"]
mod szalak;
#[path = "picasa_atvetel_felulet_utvonal.rs"]
mod utvonal;
#[path = "picasa_atvetel_felulet_uzenetek.rs"]
mod uzenetek;

#[cfg(all(test, unix))]
use fajlmuveletek::Fajlrendszer;
#[cfg(test)]
use fajlmuveletek::{figyelt_mappak_egyesitese, windows_mappavalaszto_parancs};
pub(crate) use fajlmuveletek::{figyelt_mappak_mentese, konyvtarvalaszto};
use fajlmuveletek::{mappavalaszto_cime, MentesEredmeny};
use kezelok::{kezeloket_bekot, Kozos};
pub(crate) use megjelenites::kepernyokep_dialogus_minta;
#[cfg(test)]
use std::path::Path;
#[cfg(test)]
use std::sync::mpsc::Sender;
use szalak::inditsd_indulasi_felderitest;
pub(crate) use szalak::keresesi_kornyezet;
pub(crate) use utvonal::normalizal_utvonal;
use uzenetek::uzenetet_feldolgoz;

#[derive(Clone, Copy)]
pub(super) enum TallozasiCel {
    Ajanlat,
    Adat,
}

struct FelderitesiAdat {
    telepitesek: Vec<PicasaTelepites>,
    javaslatok: Vec<JavasoltMappa>,
}

enum Uzenet {
    IndulasiFelderites {
        mar_megvolt: bool,
        adat: Option<FelderitesiAdat>,
    },
    InteraktivFelderites(Result<FelderitesiAdat, String>),
    /// A PicasaPy `detectedDataFolder()` megfelelője: az első felismert Picasa2-adatmappa.
    AdatMappaFelismerve(Option<String>),
    TallozasKesz {
        cel: TallozasiCel,
        valasztott: Option<PathBuf>,
        hiba: Option<String>,
    },
    MentesKesz {
        eredmeny: Result<MentesEredmeny, String>,
    },
    /// A mentő szál el sem indult: ez a felületen látszó hiba, a mentés hibájától eltérően.
    MentesNemIndult(String),
    /// Egy db3-mappa mellékága, még az átvétel futása közben.
    AdatImportReszlet(AdatImportReszlet),
    AdatImportKesz(Result<Option<AdatImportEredmeny>, String>),
}

/// Amit az átvétel mappánként, azonnal átad (a PicasaPy `hiddenPasswordFound` jele és a
/// `contacts.xml` figyelmeztetése): egy későbbi hiba már nem viheti el.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AdatImportReszlet {
    /// A `contacts.xml` nem vehető át: a szöveg a naplóba kerül.
    Figyelmeztetes(String),
    /// A db3 rejtettmappa-jelszavának lenyomata.
    RejtettJelszo(String),
    /// A Picasa figyelt mappái: az átvétel ezeket is felveszi (#1206).
    FigyeltMappak(FigyeltLista),
    /// Hány kép adata jött át az adatbázisból, és hány képmappa nem található (#1206).
    Kepek { kepek: usize, hianyzo_mappak: usize },
}

/// A figyelt mappák listájának állapota, esetenként külön szöveggel (#1206).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FigyeltLista {
    /// Az átvehető utak, és a lista kimaradt sorainak száma (#1206).
    Utak(Vec<String>, usize),
    Ures,
    /// Egy sor sem vehető át; a szám a kimaradt sorok száma (#1206).
    NemVehetoAt(usize),
    Hianyzo,
    Olvashatatlan(String),
}

/// Átvehető-e a lista sora erre a gépre, ahogy a javaslatok készítése dönt (#1206).
pub(crate) fn sor_lekepezheto(sor: &str) -> bool {
    let b = sor.as_bytes();
    cfg!(windows)
        || (b.len() >= 2
            && b[0].eq_ignore_ascii_case(&b'Z')
            && b[1] == b':'
            && (b.len() == 2 || matches!(b[2], b'/' | b'\\')))
}

/// A mappaválasztó: `(kiindulóútvonal, cím)` alapján a választott mappa, `None` a mégse.
pub(crate) type MappaValaszto =
    Arc<dyn Fn(&str, &str) -> Result<Option<PathBuf>, String> + Send + Sync>;

/// Az adatátvétel futtatója: a háttérszálon hívódik, a #408 motorja ide kerül. A harmadik
/// paraméter a mappánkénti részleteket viszi a felület szálára.
pub(crate) type AdatImportFuttato = Arc<
    dyn Fn(
            &Muvelet,
            &[PicasaTelepites],
            &dyn Fn(AdatImportReszlet),
        ) -> Result<Option<AdatImportEredmeny>, String>
        + Send
        + Sync,
>;

/// A felület szálának naplózója; élesben a program naplója.
pub(crate) type Naplozo = Arc<dyn Fn(&str) + Send + Sync>;

/// A párbeszéd külvilágot elérő részei; a próbák ezeket cserélik.
#[derive(Clone)]
pub(crate) struct Szolgaltatasok {
    pub(crate) mappavalaszto: MappaValaszto,
    pub(crate) adatimport: AdatImportFuttato,
    pub(crate) naplozo: Naplozo,
}

impl Szolgaltatasok {
    fn eles(index_fajl: PathBuf) -> Self {
        Self {
            mappavalaszto: Arc::new(konyvtarvalaszto),
            adatimport: Arc::new(move |muvelet, telepitesek, atad| {
                szalak::picasa_adatimport_futtatasa(muvelet, telepitesek, &index_fajl, atad)
            }),
            naplozo: Arc::new(naplo),
        }
    }
}

impl Default for Szolgaltatasok {
    fn default() -> Self {
        Self {
            mappavalaszto: Arc::new(konyvtarvalaszto),
            adatimport: Arc::new(|_, _, _| {
                Err("Az adatimport háttérszolgáltatása nincs bekötve".to_string())
            }),
            naplozo: Arc::new(naplo),
        }
    }
}

#[derive(Default)]
struct Allapot {
    keres_fut: bool,
    kereses_befejezodott: bool,
    keresesi_hiba: Option<String>,
    indulasi_ajanlat_halasztva: bool,
    fuggoben_levo_indulasi_ajanlat: bool,
    indulasi_jelzo_mentendo: bool,
    varakozo_automatikus_import: bool,
    /// A kézi újranyitás az induláskori keresésre vár; ha az nem hoz eredményt, új keresés indul.
    interaktiv_kereses_kell: bool,
    adat: crate::picasa_atvetel::AdatImportAllapot,
    /// Az adatátvétel elindította a Picasa figyelt mappáinak felvételét, az eredménye az
    /// ablakba kerül (#1206).
    mappaatvetel_fut: bool,
    /// A figyelt lista kimaradt sorai, a mentés eredménye mellé (#1206).
    figyelt_kimaradt: usize,
    rejtett_jelszo: Rc<RefCell<GyujtemenyAllapot>>,
    rejtett_jelszo_import_utan: Option<Rc<dyn Fn()>>,
    telepitesek: Vec<PicasaTelepites>,
    javaslatok: Vec<JavasoltMappa>,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
    szolgaltatasok: Szolgaltatasok,
    iro: Option<Rc<BeallitasIro>>,
}

/// A Slint-időzítőt életben tartó, ablakkal együtt eldobható vezérlő.
pub(crate) struct Kezelo {
    _idozito: Timer,
    #[cfg(test)]
    ki: Sender<Uzenet>,
    #[cfg(test)]
    allapot: Rc<RefCell<Allapot>>,
}

#[cfg(test)]
impl Kezelo {
    fn rejtett_jelszo_allapot(&self) -> GyujtemenyAllapot {
        self.allapot.borrow().rejtett_jelszo.borrow().clone()
    }
}

/// A `bekot_belso` bemenete egyben.
struct Bekotes {
    fo_gyoker: PathBuf,
    gyorstar: PathBuf,
    iro: Option<Rc<BeallitasIro>>,
    rejtett_jelszo: Rc<RefCell<GyujtemenyAllapot>>,
    rejtett_jelszo_import_utan: Rc<dyn Fn()>,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
    ujratoltes: Rc<dyn Fn()>,
    szolgaltatasok: Szolgaltatasok,
}

/// Az ablakhoz kapcsolja a Picasa-párbeszédet. A beállításíró és az ablak is a hívóé.
pub(crate) fn bekot(
    app: &AppWindow,
    (fo_gyoker, gyorstar): (PathBuf, PathBuf),
    (kornyezet, lekepzes): (KeresesiKornyezet, UtvonalLekepzes),
    iro: Option<Rc<BeallitasIro>>,
    rejtett_jelszo: Rc<RefCell<GyujtemenyAllapot>>,
    rejtett_jelszo_import_utan: impl Fn() + 'static,
    ujratoltes: impl Fn() + 'static,
) -> Kezelo {
    let szolgaltatasok = Szolgaltatasok::eles(gyorstar.join(crate::munkasok::INDEX_FAJL));
    bekot_belso(
        app,
        Bekotes {
            fo_gyoker,
            gyorstar,
            iro,
            rejtett_jelszo,
            rejtett_jelszo_import_utan: Rc::new(rejtett_jelszo_import_utan),
            kornyezet,
            lekepzes,
            ujratoltes: Rc::new(ujratoltes),
            szolgaltatasok,
        },
    )
}

#[cfg(test)]
pub(crate) fn teszthez_bekot(
    app: &AppWindow,
    gyorstar: PathBuf,
    iro: Option<Rc<BeallitasIro>>,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
) -> Kezelo {
    let szolgaltatasok = Szolgaltatasok::eles(gyorstar.join(crate::munkasok::INDEX_FAJL));
    teszthez_bekot_szolgaltatasokkal(
        app,
        gyorstar,
        iro,
        kornyezet,
        lekepzes,
        szolgaltatasok,
        || {},
    )
}

#[cfg(test)]
pub(crate) fn teszthez_bekot_ujratoltes(
    app: &AppWindow,
    gyorstar: PathBuf,
    iro: Option<Rc<BeallitasIro>>,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
    ujratoltes: impl Fn() + 'static,
) -> Kezelo {
    let szolgaltatasok = Szolgaltatasok::eles(gyorstar.join(crate::munkasok::INDEX_FAJL));
    teszthez_bekot_szolgaltatasokkal(
        app,
        gyorstar,
        iro,
        kornyezet,
        lekepzes,
        szolgaltatasok,
        ujratoltes,
    )
}

#[cfg(test)]
pub(crate) fn teszthez_bekot_szolgaltatasokkal(
    app: &AppWindow,
    gyorstar: PathBuf,
    iro: Option<Rc<BeallitasIro>>,
    kornyezet: KeresesiKornyezet,
    lekepzes: UtvonalLekepzes,
    szolgaltatasok: Szolgaltatasok,
    ujratoltes: impl Fn() + 'static,
) -> Kezelo {
    let fo_gyoker = gyorstar.parent().map(Path::to_path_buf).unwrap_or_default();
    bekot_belso(
        app,
        Bekotes {
            fo_gyoker,
            gyorstar,
            iro,
            rejtett_jelszo: Rc::new(RefCell::new(GyujtemenyAllapot::default())),
            rejtett_jelszo_import_utan: Rc::new(|| {}),
            kornyezet,
            lekepzes,
            ujratoltes: Rc::new(ujratoltes),
            szolgaltatasok,
        },
    )
}

fn bekot_belso(app: &AppWindow, bekotes: Bekotes) -> Kezelo {
    let Bekotes {
        fo_gyoker,
        gyorstar,
        iro,
        rejtett_jelszo,
        rejtett_jelszo_import_utan,
        kornyezet,
        lekepzes,
        ujratoltes,
        szolgaltatasok,
    } = bekotes;
    let (ki, be) = mpsc::channel();
    let allapot = Rc::new(RefCell::new(Allapot {
        keres_fut: true,
        kornyezet: kornyezet.clone(),
        lekepzes,
        szolgaltatasok,
        iro: iro.clone(),
        rejtett_jelszo,
        rejtett_jelszo_import_utan: Some(rejtett_jelszo_import_utan),
        ..Allapot::default()
    }));
    let felderites = {
        let (ki, gyorstar) = (ki.clone(), gyorstar.clone());
        let iro = iro.as_ref().map(|iro| iro.masolat());
        move || inditsd_indulasi_felderitest(ki, gyorstar, kornyezet, lekepzes, iro)
    };
    // a gyorsnéző fölött nem jöhet ajánlat: a keresés a könyvtárba lépéskor indul (#932)
    let mut halasztott = Some(felderites);
    if !app.global::<GyorsNezoAllapot>().get_aktiv() {
        halasztott.take().into_iter().for_each(|indit| indit());
    }
    kezeloket_bekot(
        app,
        &Kozos {
            allapot: Rc::clone(&allapot),
            ki: ki.clone(),
            fo_gyoker: fo_gyoker.clone(),
            gyorstar: gyorstar.clone(),
        },
    );

    let idozito = Timer::default();
    let gyenge = app.as_weak();
    #[cfg(test)]
    let teszt_ki = ki.clone();
    #[cfg(test)]
    let teszt_allapot = Rc::clone(&allapot);
    idozito.start(TimerMode::Repeated, Duration::from_millis(20), move || {
        let Some(app) = gyenge.upgrade() else { return };
        if !app.global::<GyorsNezoAllapot>().get_aktiv() {
            halasztott.take().into_iter().for_each(|indit| indit());
        }
        while let Ok(uzenet) = be.try_recv() {
            uzenetet_feldolgoz(
                &app,
                &allapot,
                uzenet,
                &fo_gyoker,
                &gyorstar,
                &ki,
                ujratoltes.as_ref(),
            );
        }
    });
    Kezelo {
        _idozito: idozito,
        #[cfg(test)]
        ki: teszt_ki,
        #[cfg(test)]
        allapot: teszt_allapot,
    }
}

#[cfg(test)]
#[path = "picasa_atvetel_felulet_segedek_tesztek.rs"]
pub(crate) mod segedek;

#[cfg(test)]
#[path = "picasa_atvetel_felulet_race_tesztek.rs"]
mod race_tesztek;

#[cfg(test)]
#[path = "picasa_atvetel_felulet_statusz_tesztek.rs"]
mod statusz_tesztek;

#[cfg(test)]
#[path = "picasa_atvetel_felulet_ajanlat_tesztek.rs"]
mod ajanlat_tesztek;

#[cfg(test)]
#[path = "picasa_atvetel_felulet_adatablak_tesztek.rs"]
mod adatablak_tesztek;
#[cfg(test)]
#[path = "picasa_atvetel_kiegeszites_folyamat_tesztek.rs"]
mod kiegeszites_folyamat_tesztek;
#[cfg(test)]
#[path = "picasa_atvetel_kiegeszites_tesztek.rs"]
mod kiegeszites_tesztek;
#[cfg(test)]
#[path = "picasa_atvetel_felulet_minta_tesztek.rs"]
mod minta_tesztek;
