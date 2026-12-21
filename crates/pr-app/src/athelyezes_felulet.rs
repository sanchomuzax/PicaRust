//! Az áthelyezés felülete (#548): a húzás célsora, a PicasaPy párbeszédei és a háttérszál.
//!
//! A felület szála itt sem nyúl a lemezhez: a bemenet beolvasása és a mozgatás is külön szálon
//! fut. A rácsot és a képszámokat a mappafigyelő frissíti.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::Instant;

use slint::{ComponentHandle, Model, SharedString};

use crate::athelyezes::{self, Muveletek};
use crate::fajlmuveletek::{
    hiba_parbeszed, osszegzes, FajlmuveletBemenet, FajlmuveletFolyamat, InditasMod, KotegEredmeny,
    MuveletFajta, ParbeszedAllapot, UtSzabaly, UtkozesHazirend, VegrehajtasiTerv,
};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap};

use super::racs_felulet::FeluletiEsemeny;

#[path = "athelyezes_felulet_uj_mappa.rs"]
mod uj_mappa_ablak;

/// A mappasor magassága a hasábon (`oldalsav.slint`).
const SOR_MAGAS: f32 = 22.0;
/// A hasáb legkisebb szélessége, és ennyi marad a rácsnak (`app.slint`).
const HASAB_MIN: f32 = 240.0;

/// A mappalista látható területe az ablak koordinátáiban.
#[derive(Clone, Copy, Debug)]
struct Hasab {
    szelesseg: f32,
    teteje: f32,
    magassag: f32,
    /// A `ListView` `viewport-y` értéke: görgetve negatív.
    gorgetes: f32,
}

/// A pont alatti mappasor sorszáma.
fn sor_a_pontban(x: f32, y: f32, hasab: Hasab, sor_db: usize) -> Option<usize> {
    let belul =
        x >= 0.0 && x < hasab.szelesseg && y >= hasab.teteje && y < hasab.teteje + hasab.magassag;
    if !belul {
        return None;
    }
    let sor = ((y - hasab.teteje - hasab.gorgetes) / SOR_MAGAS).floor();
    // a `belul` és a nem pozitív görgetés miatt a hányados nem negatív
    let sor = sor.max(0.0) as usize;
    (sor < sor_db).then_some(sor)
}

/// A húzás célsora a pontban: csak valódi mappasor lehet.
fn cel_a_pontban(app: &AppWindow, x: f32, y: f32) -> Option<(usize, PathBuf)> {
    if app.get_mappak_csukva() {
        return None;
    }
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    let hasab = Hasab {
        szelesseg: app
            .get_oldalsav_szelesseg()
            .max(HASAB_MIN)
            .min((ablak.width - HASAB_MIN).max(HASAB_MIN)),
        teteje: app.get_mappafejlec_y() + SOR_MAGAS,
        magassag: app.get_oldalsav_magassag(),
        gorgetes: app.get_oldalsav_gorgetes(),
    };
    let mappak = app.get_mappak();
    let sor = sor_a_pontban(x, y, hasab, mappak.row_count())?;
    let elem = mappak.row_data(sor)?;
    (elem.fajta == "folder").then(|| (sor, PathBuf::from(elem.ut.as_str())))
}

/// A húzás és a párbeszédek visszahívásai; a döntés az eseménysorban születik, hogy a húzás
/// előtti kattintás biztosan megelőzze.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let allapot = app.global::<AthelyezesAllapot>();
    let gyenge = app.as_weak();
    allapot.on_mozog(move |x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let sor = cel_a_pontban(&app, x, y)
            .and_then(|(sor, _)| i32::try_from(sor).ok())
            .unwrap_or(-1);
        app.global::<AthelyezesAllapot>().set_cel_sor(sor);
    });
    let ki = felulet_ki.clone();
    allapot.on_uj_mappa_kert(move || {
        let _ = ki.send(FeluletiEsemeny::AthelyezesUjMappaba);
    });
    let ki = felulet_ki.clone();
    allapot.on_atnevezes_kert(move || {
        let _ = ki.send(FeluletiEsemeny::AtnevezesKerelem);
    });
    let gyenge = app.as_weak();
    allapot.on_atnevezes_szures(move |uj, regi| {
        let szurt = atnevezes::szures(&uj, &regi);
        let _ = gyenge
            .upgrade()
            .map(|a| atnevezes::allapot_frissit(&a, &szurt));
        szurt.into()
    });
    uj_mappa_ablak::bekot(app, felulet_ki);
    let gyenge = app.as_weak();
    let ki = felulet_ki.clone();
    allapot.on_ejtes(move |id, x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<AthelyezesAllapot>().set_cel_sor(-1);
        if let (Ok(id), Some((_, cel))) = (usize::try_from(id), cel_a_pontban(&app, x, y)) {
            let _ = ki.send(FeluletiEsemeny::AthelyezesKerelem(id, cel));
        }
    });
    let ki = felulet_ki.clone();
    allapot.on_valasz(move |kod| {
        let _ = ki.send(FeluletiEsemeny::AthelyezesValasz(kod));
    });
}

/// A végrehajtó szál üzenetei.
enum Jelentes {
    Halad(usize, usize, f64),
    Kesz(KotegEredmeny),
}

#[derive(Default)]
enum Szakasz {
    #[default]
    Nyugalom,
    /// A háttérszál olvassa a mappákat.
    Elokeszites(Receiver<Result<Option<FajlmuveletBemenet>, String>>),
    /// Megerősítés vagy névütközés.
    Kerdes(Box<FajlmuveletFolyamat>),
    /// Az „Áthelyezés új mappába” ablak a kijelölt képekkel.
    UjMappa(Vec<PathBuf>),
    Atnevezes(Vec<PathBuf>),
    AtnevezesVegrehajtas(Receiver<Option<String>>),
    /// A háttérszál létrehozza a mappát, és beolvassa a bemenetet.
    UjMappaElokeszites(Receiver<Result<FajlmuveletBemenet, String>>),
    Vegrehajtas {
        jelentesek: Receiver<Jelentes>,
        cel: PathBuf,
    },
    /// Összegzés vagy hiba, az OK-ra vár.
    Lezaras,
}

/// Az áthelyezés folyamata; egyszerre egy kérés fut.
#[derive(Default)]
pub(super) struct AthelyezesKezelo {
    szakasz: Szakasz,
    szal: Option<JoinHandle<()>>,
    /// Az új mappa ablakának zeneválasztója (#562).
    zene: uj_mappa_ablak::ZeneValasztas,
}

impl Drop for AthelyezesKezelo {
    /// Kilépéskor a folyamatban lévő áthelyezés befejeződik, nem szakad félbe.
    fn drop(&mut self) {
        if let Some(szal) = self.szal.take() {
            let _ = szal.join();
        }
    }
}

impl AthelyezesKezelo {
    /// Új kérés a húzásból; a saját mappájára ejtett képekkel nincs teendő.
    pub(super) fn kerelem(&mut self, utak: Vec<PathBuf>, cel: PathBuf) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) || utak.is_empty() {
            return;
        }
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let utak = athelyezes::mas_mappaban_levok(utak, &cel);
            let bemenet = if utak.is_empty() {
                Ok(None)
            } else {
                athelyezes::bemenet_beolvas(utak, &cel)
                    .map(Some)
                    .map_err(|hiba| format!("{}: {hiba}", cel.display()))
            };
            let _ = ki.send(bemenet);
        });
        self.szakasz = Szakasz::Elokeszites(be);
    }

    /// Az időzítőütem teendője: a háttérszálak eredményei.
    pub(super) fn utem(&mut self, app: &AppWindow) {
        self.zene_utem(app);
        match std::mem::take(&mut self.szakasz) {
            Szakasz::Elokeszites(be) => match be.try_recv() {
                Ok(Ok(Some(bemenet))) => {
                    let folyamat =
                        FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
                    self.kovetkezo_lepes(app, Box::new(folyamat));
                }
                Ok(Ok(None)) => {}
                Ok(Err(hiba)) => self.hiba(app, hiba),
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::Elokeszites(be),
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "a mappák beolvasása megszakadt".to_owned());
                }
            },
            Szakasz::UjMappaElokeszites(be) => match be.try_recv() {
                Ok(Ok(bemenet)) => {
                    let mut folyamat =
                        FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
                    // a PicasaPy itt nem kérdez, névütközésnél átnevez
                    folyamat.megerosites_valasz(true);
                    folyamat.utkozes_valasz(Some(UtkozesHazirend::Atnevezes));
                    self.kovetkezo_lepes(app, Box::new(folyamat));
                }
                Ok(Err(hiba)) => self.hiba(app, hiba),
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::UjMappaElokeszites(be),
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "az új mappa előkészítése megszakadt".to_owned());
                }
            },
            Szakasz::Vegrehajtas { jelentesek, cel } => self.haladas(app, jelentesek, cel),
            Szakasz::AtnevezesVegrehajtas(be) => match be.try_recv() {
                Ok(Some(hiba)) => self.hiba(app, hiba),
                Ok(None) => bezar(app),
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::AtnevezesVegrehajtas(be),
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "az átnevezés váratlanul megszakadt".to_owned())
                }
            },
            egyeb => self.szakasz = egyeb,
        }
    }

    /// Válasz a látszó párbeszédre.
    pub(super) fn valasz(&mut self, app: &AppWindow, kod: i32) {
        match std::mem::take(&mut self.szakasz) {
            Szakasz::Kerdes(mut folyamat) => {
                if matches!(folyamat.allapot(), ParbeszedAllapot::Megerosites(_)) {
                    folyamat.megerosites_valasz(kod == 1 || kod == 3);
                } else {
                    match kod {
                        0 => folyamat.utkozes_valasz(None),
                        1 => folyamat.utkozes_valasz(Some(UtkozesHazirend::Atnevezes)),
                        2 => folyamat.utkozes_valasz(Some(UtkozesHazirend::Kihagyas)),
                        // ütközésnél az Enter nem dönt a felhasználó helyett
                        _ => folyamat.allapot(),
                    };
                }
                self.kovetkezo_lepes(app, folyamat);
            }
            Szakasz::UjMappa(utak) => self.uj_mappa_valasz(app, utak, kod),
            Szakasz::Atnevezes(utak) => atnevezes::valasz(self, app, utak, kod),
            Szakasz::Lezaras => bezar(app),
            egyeb => self.szakasz = egyeb,
        }
    }

    /// A modell állapotához tartozó párbeszéd, vagy a végrehajtás indítása.
    fn kovetkezo_lepes(&mut self, app: &AppWindow, folyamat: Box<FajlmuveletFolyamat>) {
        let felulet = app.global::<AthelyezesAllapot>();
        match folyamat.allapot() {
            ParbeszedAllapot::Megerosites(p) => {
                felulet.set_cim(p.cim_magyar.into());
                felulet.set_szoveg(SharedString::from(p.uzenet_magyar.as_str()));
                felulet.set_gomb(p.elfogado_magyar.into());
                felulet.set_lap(AthelyezesLap::Megerosites);
                self.szakasz = Szakasz::Kerdes(folyamat);
            }
            ParbeszedAllapot::UtkozesValasztas(p) => {
                felulet.set_cim(p.cim_magyar.into());
                felulet.set_szoveg(p.uzenet_magyar.into());
                felulet.set_lap(AthelyezesLap::Utkozes);
                self.szakasz = Szakasz::Kerdes(folyamat);
            }
            ParbeszedAllapot::VegrehajtasraKesz(terv) => self.indit(app, terv.clone()),
            ParbeszedAllapot::Megszakitva => bezar(app),
        }
    }

    fn indit(&mut self, app: &AppWindow, terv: VegrehajtasiTerv) {
        let felulet = app.global::<AthelyezesAllapot>();
        let osszes = terv.lepesek.len();
        // PicasaPy: a haladás ablaka az első jelentésre nyílik, itt csak a szövege készül el
        felulet.set_cim("Fájlok áthelyezése".into());
        felulet
            .set_cel_szoveg(format!("Fájlok áthelyezése ide: {}", terv.celmappa.display()).into());
        felulet.set_szamlalo(szamlalo(0, osszes, 0.0));
        felulet.set_arany(0.0);
        felulet.set_lap(AthelyezesLap::Nincs);
        if let Some(szal) = self.szal.take() {
            let _ = szal.join();
        }
        let cel = terv.celmappa.clone();
        let (ki, be) = mpsc::channel();
        self.szal = Some(std::thread::spawn(move || {
            // a méreteket mozgatás előtt kell megmérni (a PicasaPy utána méri, ezért nem ír sebességet)
            let meretek: Vec<u64> = terv
                .lepesek
                .iter()
                .map(|lepes| std::fs::metadata(&lepes.forras).map_or(0, |adat| adat.len()))
                .collect();
            let kezdet = Instant::now();
            let mut bajt = 0_u64;
            let eredmeny = athelyezes::vegrehajt(&terv, &Muveletek::valodi(), &mut |kesz, ossz| {
                bajt += meretek.get(kesz.saturating_sub(1)).copied().unwrap_or(0);
                let eltelt = kezdet.elapsed().as_secs_f64();
                let sebesseg = if eltelt > 0.0 {
                    bajt as f64 / eltelt
                } else {
                    0.0
                };
                let _ = ki.send(Jelentes::Halad(kesz, ossz, sebesseg));
            });
            let _ = ki.send(Jelentes::Kesz(eredmeny));
        }));
        self.szakasz = Szakasz::Vegrehajtas {
            jelentesek: be,
            cel,
        };
    }

    fn haladas(&mut self, app: &AppWindow, jelentesek: Receiver<Jelentes>, cel: PathBuf) {
        let felulet = app.global::<AthelyezesAllapot>();
        loop {
            match jelentesek.try_recv() {
                Ok(Jelentes::Halad(kesz, osszes, sebesseg)) => {
                    felulet.set_szamlalo(szamlalo(kesz, osszes, sebesseg));
                    felulet.set_arany(kesz as f32 / osszes.max(1) as f32);
                    // egy fájlnál nincs mit nézni, az utolsónál bezár
                    felulet.set_lap(if osszes > 1 && kesz < osszes {
                        AthelyezesLap::Halad
                    } else {
                        AthelyezesLap::Nincs
                    });
                }
                Ok(Jelentes::Kesz(eredmeny)) => {
                    for (ut, hiba) in &eredmeny.hibas {
                        crate::naplo(&format!(
                            "athelyezes: {} -> {}: {hiba}",
                            ut.display(),
                            cel.display()
                        ));
                    }
                    let lap = osszegzes(MuveletFajta::Athelyezes, &eredmeny, UtSzabaly::futo());
                    match lap {
                        Some(lap) => {
                            felulet.set_cim(lap.cim_magyar.into());
                            felulet.set_szoveg(SharedString::from(lap.uzenet_magyar.as_str()));
                            felulet.set_lap(AthelyezesLap::Osszegzes);
                            self.szakasz = Szakasz::Lezaras;
                        }
                        None => bezar(app),
                    }
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "az áthelyezés váratlanul megszakadt".to_owned());
                    return;
                }
            }
        }
        self.szakasz = Szakasz::Vegrehajtas { jelentesek, cel };
    }

    fn hiba(&mut self, app: &AppWindow, uzenet: String) {
        let lap = hiba_parbeszed("move", uzenet);
        let felulet = app.global::<AthelyezesAllapot>();
        felulet.set_cim(lap.cim_magyar.into());
        felulet.set_szoveg(SharedString::from(lap.uzenet.as_str()));
        felulet.set_lap(AthelyezesLap::Hiba);
        self.szakasz = Szakasz::Lezaras;
    }
}

fn bezar(app: &AppWindow) {
    app.global::<AthelyezesAllapot>()
        .set_lap(AthelyezesLap::Nincs);
}

/// A PicasaPy magyar fordítása: „%2 / %1 fájl áthelyezése”, utána a sebesség, ha ismert.
fn szamlalo(kesz: usize, osszes: usize, bajt_per_mp: f64) -> SharedString {
    let alap = format!("{osszes} / {kesz} fájl áthelyezése");
    if bajt_per_mp > 0.0 {
        format!("{alap}  ({:.1} MB/s)", bajt_per_mp / (1024.0 * 1024.0)).into()
    } else {
        alap.into()
    }
}

mod atnevezes {
    use super::{athelyezes, bezar, AthelyezesKezelo, Szakasz};
    use crate::fajlmuveletek::{
        FajlTeendo, FajlTerv, MuveletFajta, UtkozesHazirend, VegrehajtasiTerv,
    };
    use crate::felulet::Kezelo;
    use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap};
    use slint::ComponentHandle;
    use std::{io::ErrorKind, path::PathBuf, sync::mpsc};
    pub(super) fn szures(uj: &str, regi: &str) -> String {
        if uj.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
            regi.to_owned()
        } else {
            uj.chars().take(200).collect()
        }
    }
    fn engedelyezett(nev: &str, nyitott: &str) -> bool {
        !nev.trim().is_empty() && nev.trim() != nyitott.trim()
    }
    pub(super) fn allapot_frissit(app: &AppWindow, nev: &str) {
        let f = app.global::<AthelyezesAllapot>();
        f.set_atnevezes_engedelyezett(engedelyezett(nev, &f.get_atnevezes_nyitott_nev()));
        let minta = if nev.trim().is_empty() {
            String::new()
        } else {
            format!("Példa: {}.jpg", nev.trim())
        };
        f.set_atnevezes_minta(minta.into());
    }
    fn cel_nev(
        alap: &str,
        ut: &PathBuf,
        szabad: &dyn Fn(&PathBuf) -> Result<bool, String>,
    ) -> Result<String, String> {
        let ext = ut
            .extension()
            .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
        let nev = |torzs: &str| format!("{torzs}{ext}");
        if ut.with_file_name(nev(alap)) == *ut || szabad(&ut.with_file_name(nev(alap)))? {
            return Ok(nev(alap));
        }
        let (gyoker, elso) = alap
            .rsplit_once('-')
            .and_then(|(g, sz)| sz.parse::<u32>().ok().map(|n| (g.to_owned(), n + 1)))
            .unwrap_or_else(|| (alap.to_owned(), 1));
        for szam in elso..4096 {
            let jelolt = format!("{gyoker}-{szam:03}");
            if szabad(&ut.with_file_name(nev(&jelolt)))? {
                return Ok(nev(&jelolt));
            }
        }
        Err("a névkeresés kimerítette a 4096 próbálkozásos keretet".to_owned())
    }
    fn vegrehajt(utak: &[PathBuf], alap: &str) -> Option<String> {
        let szabad = |ut: &PathBuf| match ut.symlink_metadata() {
            Ok(_) => Ok(false),
            Err(hiba) if hiba.kind() == ErrorKind::NotFound => Ok(true),
            Err(hiba) => Err(format!("{}: {hiba}", ut.display())),
        };
        let mut kihagyott = Vec::new();
        for ut in utak {
            let nev = match cel_nev(alap, ut, &szabad) {
                Ok(nev) => nev,
                Err(hiba) => return Some(hiba),
            };
            let cel = ut.with_file_name(&nev);
            if cel == *ut {
                continue;
            }
            let terv = VegrehajtasiTerv {
                muvelet: MuveletFajta::Athelyezes,
                hazirend: UtkozesHazirend::Atnevezes,
                celmappa: ut.parent().map(PathBuf::from).unwrap_or_default(),
                megall_hibanal: false,
                lepesek: vec![FajlTerv {
                    forras: ut.clone(),
                    teendo: FajlTeendo::Athelyezes,
                    celnev: Some(nev),
                    cel_ut: Some(cel),
                }],
            };
            let eredmeny =
                athelyezes::vegrehajt(&terv, &athelyezes::Muveletek::valodi(), &mut |_, _| {});
            if !eredmeny.hibas.is_empty() {
                for (forras, hiba) in &eredmeny.hibas {
                    crate::naplo(&format!("atnevezes: {}: {hiba}", forras.display()));
                }
                kihagyott.push(
                    ut.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        (!kihagyott.is_empty()).then(|| format!("Kihagyva: {}", kihagyott.join(", ")))
    }
    pub(super) fn ablak(app: &AppWindow, kezelo: &mut AthelyezesKezelo, utak: Vec<PathBuf>) {
        let f = app.global::<AthelyezesAllapot>();
        let nev = match utak.as_slice() {
            [egy] => egy
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            _ => String::new(),
        };
        f.set_atnevezes_nyitott_nev(nev.clone().into());
        f.set_atnevezes_nev(nev.clone().into());
        f.set_atnevezes_db(i32::try_from(utak.len()).unwrap_or(0));
        allapot_frissit(app, &nev);
        f.set_lap(AthelyezesLap::Atnevezes);
        kezelo.szakasz = Szakasz::Atnevezes(utak);
    }
    pub(super) fn valasz(
        kezelo: &mut AthelyezesKezelo,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        kod: i32,
    ) {
        let f = app.global::<AthelyezesAllapot>();
        let alap = f.get_atnevezes_nev().trim().to_owned();
        if kod == 0 {
            bezar(app);
        } else if !engedelyezett(&alap, &f.get_atnevezes_nyitott_nev()) {
            kezelo.szakasz = Szakasz::Atnevezes(utak);
        } else {
            bezar(app);
            let (ki, be) = mpsc::channel();
            let _ = std::thread::spawn(move || ki.send(vegrehajt(&utak, &alap)));
            kezelo.szakasz = Szakasz::AtnevezesVegrehajtas(be);
        }
    }
    impl Kezelo {
        pub(crate) fn atnevezes_nyitas(&mut self, app: &AppWindow) {
            let allapot = self.allapot.borrow();
            let utak = if app.get_nezo_nyitva() {
                allapot
                    .nezett
                    .and_then(|id| allapot.fotok.get(id))
                    .map(|foto| foto.ut.clone())
                    .into_iter()
                    .collect()
            } else {
                allapot.kijelolt_utak()
            };
            if matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) && !utak.is_empty() {
                ablak(app, &mut self.athelyezes, utak);
            }
        }
    }
    #[cfg(test)]
    mod tesztek {
        use super::*;
        use crate::athelyezes::tesztek::{ir, Tar};
        use crate::felulet::racs_tesztek::Proba;
        use crate::racsmodell::Allapot;
        use slint::platform::{Key, WindowEvent};
        use slint::{ComponentHandle, SharedString};
        use std::time::Duration;
        #[test]
        fn a_celnev_es_a_bevitel_a_picasapy_szabalyat_koveti() {
            let foglalt = ["nyaralas.jpg", "nyaralas-001.jpg", "kep-2.jpg"];
            let szabad = |ut: &PathBuf| {
                let nev = ut.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                Ok(!foglalt.contains(&nev))
            };
            let a = PathBuf::from("/kepek/a.jpg");
            assert_eq!(
                cel_nev("nyaralas", &a, &szabad).ok().as_deref(),
                Some("nyaralas-002.jpg")
            );
            assert_eq!(
                cel_nev("kep-2", &a, &szabad).ok().as_deref(),
                Some("kep-003.jpg")
            );
            assert!(matches!(cel_nev("b", &a, &|_| Ok(false)), Err(h) if h.contains("4096")));
            assert!(cel_nev("b", &a, &|_| Err("hiba".to_owned())).is_err());
            assert_eq!(szures("a/b", "regi"), "regi");
            assert_eq!(szures(&"x".repeat(201), "").chars().count(), 200);
            assert!(
                !engedelyezett("   ", "") && !engedelyezett("a", "a") && engedelyezett("b", "a")
            );
        }
        fn utemek(p: &mut Proba, db: usize) {
            for _ in 0..db {
                slint::platform::update_timers_and_animations();
                p.kezelo.utem(&p.app);
            }
        }
        fn rajzol(p: &Proba) {
            let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
            p.ablak.request_redraw();
            let _ = p.ablak.draw_if_needed(|r| {
                r.render(&mut puffer, 1000);
            });
        }
        fn var(p: &mut Proba, mit: &str, f: impl Fn(&Proba) -> bool) -> Result<(), String> {
            for _ in 0..1000 {
                if f(p) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(20));
                utemek(p, 1);
            }
            Err(format!("nem következett be: {mit}"))
        }
        fn f(p: &Proba) -> AthelyezesAllapot<'_> {
            p.app.global()
        }
        fn billentyu(p: &mut Proba, szoveg: SharedString) {
            let ablak = p.app.window();
            ablak.dispatch_event(WindowEvent::KeyPressed {
                text: szoveg.clone(),
            });
            ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
            utemek(p, 2);
            rajzol(p);
        }
        #[test]
        fn a_f2_parbeszed_atnevezi_a_kijelolt_kepet_es_a_racs_frissul() -> Result<(), String> {
            let tar = Tar::uj("atnevezes-felulet")?;
            let (lib, gyorstar) = (tar.mappa("Képtár")?, tar.mappa("gyorstar")?);
            let forras = lib.join("Nyári képek");
            ir(&forras.join("a.jpg"), b"egy")?;
            ir(&forras.join("b.jpg"), b"ketto")?;
            ir(
                &forras.join(".picasa.ini"),
                "[a.jpg]\r\ncaption=Tópart\r\n".as_bytes(),
            )?;
            let lap = |p: &Proba| p.app.global::<AthelyezesAllapot>().get_lap();
            let mut p = Proba::uj(680)?;
            let munkak = std::sync::Arc::clone(&p.kezelo.munkak);
            *p.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
            p.kezelo.modell.ujraepit();
            p.kezelo.indulo = super::super::super::InduloAllapot::default();
            p.kezelo.olvasd_be(&gyorstar, &[lib], true);
            p.kezelo.varj_indulora(&p.app, Duration::from_secs(20))?;
            utemek(&mut p, 3);
            rajzol(&p);
            let id = |p: &Proba, nev: &str| {
                let allapot = p.kezelo.allapot.borrow();
                allapot
                    .fotok
                    .iter()
                    .position(|foto| foto.ut == forras.join(nev))
                    .ok_or_else(|| format!("nincs a rácsban: {nev}"))
            };
            p.kep_kattintas(id(&p, "a.jpg")?, &[])?;
            utemek(&mut p, 2);
            billentyu(&mut p, Key::F2.into());
            var(&mut p, "az átnevező ablak", |p| {
                lap(p) == AthelyezesLap::Atnevezes
            })?;
            assert_eq!(f(&p).get_atnevezes_nev(), "a");
            assert!(!f(&p).get_atnevezes_engedelyezett());
            for karakter in ["x", "/", "y"] {
                billentyu(&mut p, karakter.into());
            }
            assert_eq!(f(&p).get_atnevezes_nev(), "xy");
            assert!(f(&p).get_atnevezes_engedelyezett());
            p.kattint(524.0, 427.0, &[]);
            var(&mut p, "az átnevezett fájl", |_| {
                forras.join("xy.jpg").exists()
            })?;
            assert!(!forras.join("a.jpg").exists());
            let ini =
                std::fs::read_to_string(forras.join(".picasa.ini")).map_err(|h| h.to_string())?;
            assert!(
                ini.contains("[xy.jpg]") && ini.contains("caption=Tópart"),
                "{ini}"
            );
            var(&mut p, "a rács frissülése", |p| {
                p.kezelo
                    .allapot
                    .borrow()
                    .fotok
                    .iter()
                    .any(|foto| foto.ut == forras.join("xy.jpg"))
            })?;
            p.kep_kattintas(id(&p, "xy.jpg")?, &[])?;
            billentyu(&mut p, Key::F2.into());
            var(&mut p, "az átnevező ablak újra", |p| {
                lap(p) == AthelyezesLap::Atnevezes
            })?;
            billentyu(&mut p, " ".into());
            assert!(!f(&p).get_atnevezes_engedelyezett());
            p.kattint(524.0, 427.0, &[]);
            utemek(&mut p, 2);
            assert_eq!(lap(&p), AthelyezesLap::Atnevezes);
            billentyu(&mut p, Key::Escape.into());
            var(&mut p, "az ablak bezárása", |p| {
                lap(p) == AthelyezesLap::Nincs
            })?;
            p.app
                .invoke_kep_megnyitva(i32::try_from(id(&p, "xy.jpg")?).unwrap_or(0));
            utemek(&mut p, 3);
            billentyu(&mut p, Key::F2.into());
            var(&mut p, "az átnevező ablak nézőben", |p| {
                lap(p) == AthelyezesLap::Atnevezes
            })?;
            assert_eq!(
                (f(&p).get_atnevezes_db(), f(&p).get_atnevezes_nev().as_str()),
                (1, "xy")
            );
            billentyu(&mut p, Key::Escape.into());
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "athelyezes_felulet_tesztek.rs"]
mod tesztek;
