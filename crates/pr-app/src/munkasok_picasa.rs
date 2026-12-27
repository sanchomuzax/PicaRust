//! A PicasaPyból átvett figyelt mappák újraolvasása.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use super::{figyelt_gyokerek, prioritas, Eredmeny, Mappa};
use pr_scan::kulonbseg;

/// A mentés után frissíti a bal oldalsáv gyökereit és a teljes képtárat. `csak_gyoker` esetén
/// (parancssori gyökér) csak a megadott mappát (és az importálással felvett célokat) olvassa.
pub fn indit_mappak_ujratoltes(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    ki: Sender<Eredmeny>,
    csak_gyoker: bool,
) {
    indit_mappak_ujratoltes_gyokerekkel(gyoker, gyorstar, ki, csak_gyoker, Vec::new());
}

/// Ugyanaz, mint [`indit_mappak_ujratoltes`], az importálással felvett további gyökerekkel (#777).
pub fn indit_mappak_ujratoltes_gyokerekkel(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    ki: Sender<Eredmeny>,
    csak_gyoker: bool,
    tovabbi_gyokerek: Vec<PathBuf>,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-mappak-ujratoltese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let beallitas = figyelt_gyokerek::indulo_beallitas(&gyorstar, &gyoker);
            let beallitas = if csak_gyoker {
                figyelt_gyokerek::csak_a_gyokerekre(beallitas, &gyoker, &tovabbi_gyokerek)
            } else {
                beallitas
            };
            // a gyökérjelöltek a befoglaló bejegyzések, mint az induló beolvasásnál (#662)
            let figyelt = beallitas.befoglalo_gyokerek.clone();
            let kizart = figyelt_gyokerek::kizart_a_sajat_adatmappaval(
                &beallitas.kizart_gyokerek,
                &gyorstar,
            );
            let _ = ki.send(Eredmeny::InduloBeallitas(beallitas));
            let mappak =
                figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(&gyoker, &figyelt, &kizart);
            let _ = ki.send(Eredmeny::MappakUjratoltes(mappak));
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!(
            "a figyelt mappák újraolvasása nem indult el: {hiba}"
        ));
    }
}

/// A Mappa főmenü bélyegképfrissítése: a PicasaPy-hoz hasonlóan a teljes képtárat újraolvassa,
/// bélyegképet pedig a megnyitott mappa képeihez készít újra (a többi mappáé a gyorstárban marad).
pub(crate) fn indit_teljes_belyeg_ujraolvasas(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    elozo: Vec<Mappa>,
    aktiv: Option<PathBuf>,
    ki: Sender<Eredmeny>,
    csak_gyoker: bool,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-teljes-belyeg-ujraolvasas".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let mut beallitas = figyelt_gyokerek::indulo_beallitas(&gyorstar, &gyoker);
            if csak_gyoker {
                beallitas = figyelt_gyokerek::csak_a_gyokerekre(beallitas, &gyoker, &[]);
            }
            let figyelt = beallitas.befoglalo_gyokerek.clone();
            let gyokerek = beallitas.figyelt_gyokerek.clone();
            let kizart = figyelt_gyokerek::kizart_a_sajat_adatmappaval(
                &beallitas.kizart_gyokerek,
                &gyorstar,
            );
            let _ = ki.send(Eredmeny::InduloBeallitas(beallitas));
            let mappak =
                figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(&gyoker, &figyelt, &kizart);
            // csak a most olvasható képek bélyegképe dobható el: az elérhetetlené nem gyártható újra
            let frissitendo: Vec<PathBuf> = mappak
                .iter()
                .filter(|mappa| aktiv.as_ref().is_some_and(|ut| mappa.ut.starts_with(ut)))
                .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
                .collect();
            // a most elérhetetlen mappa a listán marad, mint a figyelő köreiben
            let mappak = super::mappak_egyesitese(
                &elozo,
                pr_scan::Bejaras {
                    olvashatatlan_mappak: talalat_nelkuli_gyokerek(&gyoker, &gyokerek, &mappak),
                    mappak,
                    ..pr_scan::Bejaras::default()
                },
            );
            for ut in &frissitendo {
                crate::belyeg_szerkesztes::elavult_belyegek_torlese(ut, &gyorstar);
            }
            let mut valtozasok = kulonbseg(&elozo, &mappak).meglet_ellenorzessel();
            if let Some(aktiv) = aktiv.filter(|ut| {
                !elozo.iter().any(|m| m.ut.starts_with(ut))
                    && !mappak.iter().any(|m| m.ut.starts_with(ut))
                    && !ut.is_dir()
                    && !pr_scan::levalasztottnak_latszik(ut)
            }) {
                valtozasok.megszunt_mappak.push(aktiv);
            }
            valtozasok.modosult_kepek.extend(frissitendo);
            valtozasok.modosult_kepek.sort();
            valtozasok.modosult_kepek.dedup();
            let _ = ki.send(Eredmeny::Valtozasok { valtozasok, mappak });
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!(
            "a teljes bélyegképfrissítés nem indult el: {hiba}"
        ));
    }
}

/// A képtár és a figyelt gyökerek közül azok, amelyekben a bejárás semmit nem talált: a lecsatolt
/// meghajtóé üres vagy nem létező mappa, a korábbi képei nem törölhetők.
fn talalat_nelkuli_gyokerek(gyoker: &Path, figyelt: &[String], mappak: &[Mappa]) -> Vec<PathBuf> {
    figyelt
        .iter()
        .map(|ut| figyelt_gyokerek::feloldott_utvonal(Path::new(ut)))
        .chain(std::iter::once(figyelt_gyokerek::feloldott_gyoker(gyoker)))
        .filter(|gyoker| !gyoker.as_os_str().is_empty())
        .filter(|gyoker| !mappak.iter().any(|mappa| mappa.ut.starts_with(gyoker)))
        .collect()
}

/// A felületnek szánt új mappafa összevetése a jelenlegi pillanatképpel háttérszálon.
pub fn indit_mappak_osszevetese(
    regiek: Vec<Mappa>,
    mappak: Vec<Mappa>,
    aktiv: Option<PathBuf>,
    ki: Sender<Eredmeny>,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-mappak-osszevetese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let mut valtozasok = kulonbseg(&regiek, &mappak).meglet_ellenorzessel();
            if let Some(aktiv) = aktiv.filter(|ut| {
                !regiek.iter().any(|m| m.ut.starts_with(ut))
                    && !mappak.iter().any(|m| m.ut.starts_with(ut))
                    && !ut.is_dir()
                    && !pr_scan::levalasztottnak_latszik(ut)
            }) {
                valtozasok.megszunt_mappak.push(aktiv);
            }
            let _ = ki.send(Eredmeny::Valtozasok { valtozasok, mappak });
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!("a mappafa összevetése nem indult el: {hiba}"));
    }
}

/// A PicasaPy `resyncFolder` útja: csak a kért mappát olvassa újra, és módosultnak jelöli a benne
/// talált képeket. Az `elozo_resz` a mappa eddigi tartalma; a képtár többi részét a felület adja
/// hozzá érkezéskor, így a közben betöltött vagy változott mappák nem vesznek el (#942).
pub(crate) fn indit_mappa_ujraolvasas(
    ut: PathBuf,
    gyoker: PathBuf,
    gyorstar: PathBuf,
    elozo_resz: Vec<Mappa>,
    kesz: impl FnOnce(PathBuf, pr_scan::Valtozasok, Vec<Mappa>) + Send + 'static,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-mappa-ujraolvasas".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let beallitas = figyelt_gyokerek::indulo_beallitas(&gyorstar, &gyoker);
            let kizart = figyelt_gyokerek::kizart_a_sajat_adatmappaval(
                &beallitas.kizart_gyokerek,
                &gyorstar,
            )
            .into_iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
            let bejaras = pr_scan::fa_beolvas_hibaval_kizarasokkal(&ut, &kizart);
            let mut friss_resz = super::mappak_egyesitese(&elozo_resz, bejaras);
            // a kizárt mappa alatti, külön felvett mappát a bejárás nem éri el: marad, ahogy volt
            let kulon = |mappa: &&Mappa| {
                let kizart_alatti = |ki: &PathBuf| ki.starts_with(&ut) && mappa.ut.starts_with(ki);
                kizart.iter().any(kizart_alatti)
            };
            friss_resz.retain(|mappa| !kulon(&mappa));
            friss_resz.extend(elozo_resz.iter().filter(kulon).cloned());
            friss_resz.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));

            let mut valtozasok = kulonbseg(&elozo_resz, &friss_resz).meglet_ellenorzessel();
            valtozasok.modosult_kepek.extend(
                friss_resz
                    .iter()
                    .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone())),
            );
            valtozasok.modosult_kepek.sort();
            valtozasok.modosult_kepek.dedup();
            kesz(ut, valtozasok, friss_resz);
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!("a mappa újraolvasása nem indult el: {hiba}"));
    }
}

/// Ha a már korábban kiürült aktív mappa közben törlődött vagy átneveződött a lemezen,
/// értesíti a felületet, hogy ne maradjon a nem létező mappán kijelölés (#735).
pub(crate) fn ures_aktiv_ellenorzese(
    jelzo: &crate::ures_allapot::OlvasasJelzo,
    volt_aktiv_a_listaban: bool,
    aktualis: &[Mappa],
    ki: &Sender<Eredmeny>,
) -> Option<()> {
    if volt_aktiv_a_listaban {
        return Some(());
    }
    let Some(aktiv) = jelzo.aktiv_mappa() else {
        return Some(());
    };
    if aktualis.iter().any(|m| m.ut.starts_with(&aktiv)) {
        return Some(());
    }
    if !aktiv.is_dir() && !pr_scan::levalasztottnak_latszik(&aktiv) {
        ki.send(Eredmeny::AktivMappaEltunt(aktiv)).ok()?;
    }
    Some(())
}

/// A mentett kizárás háttérszálon feloldott eredménye (#535). Nem képtárlista: a felület az éppen
/// látható képtárból veszi ki a megnevezett mappákat, így a mentés óta érkezett kép nem vész el.
pub struct KizartMappak {
    /// A kizárások, amelyekre az eredmény készült; közben módosított listánál elavult.
    pub kizart: Vec<String>,
    /// A befoglaló bejegyzések, amelyekre az eredmény készült (#662).
    pub befoglalo: Vec<String>,
    /// A mentéskori képtár azon mappái, amelyek feloldva (linken át is) a közös szabály szerint
    /// nem látszanak: kizárt gyökér alá esnek, és nincs fölöttük közelebbi befoglaló bejegyzés.
    pub mappak: HashSet<PathBuf>,
}

/// Kigyűjti a mentett bejegyzések szerint nem látszó mappákat: a közös szabály dönt, a
/// legközelebbi bejegyzés nyer (#662). A fájlrendszer-útvonalak feloldása ezen a háttérszálon
/// történik; a rács, az oldalsáv és az index módosítása a felület dolga.
pub fn indit_kizaras_utani_frissites(
    mappak: Vec<Mappa>,
    kizart: Vec<String>,
    befoglalo: Vec<String>,
    ki: Sender<Eredmeny>,
) {
    #[cfg(test)]
    let keses = kizaras_szalak::keses();
    let inditas = std::thread::Builder::new()
        .name("picarust-kizaras-frissitese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            #[cfg(test)]
            std::thread::sleep(keses);
            let feloldva = |utak: &[String]| -> Vec<PathBuf> {
                utak.iter()
                    .filter(|ut| !ut.is_empty())
                    .map(|ut| figyelt_gyokerek::feloldott_utvonal(Path::new(ut)))
                    .collect()
            };
            let szabaly = pr_scan::Lathatosag::uj(feloldva(&befoglalo), feloldva(&kizart));
            let mappak = mappak
                .into_iter()
                .filter(|mappa| !szabaly.latszik(&figyelt_gyokerek::feloldott_utvonal(&mappa.ut)))
                .map(|mappa| mappa.ut)
                .collect();
            let _ = ki.send(Eredmeny::Kizaras(KizartMappak {
                kizart,
                befoglalo,
                mappak,
            }));
        });
    match inditas {
        #[cfg(test)]
        Ok(szal) => kizaras_szalak::megjegyez(szal),
        #[cfg(not(test))]
        Ok(_) => {}
        Err(hiba) => crate::naplo(&format!("a kizárás utáni frissítés nem indult el: {hiba}")),
    }
}

/// A próbák a kizárás háttérszálának befejezésére várnak, nem rögzített ideig (#535). A próba
/// szála indítja a frissítést, ezért a tároló és a késleltetés szálhelyi.
#[cfg(test)]
pub(crate) mod kizaras_szalak {
    use std::cell::{Cell, RefCell};
    use std::thread::JoinHandle;
    use std::time::Duration;

    thread_local! {
        static SZALAK: RefCell<Vec<JoinHandle<()>>> = const { RefCell::new(Vec::new()) };
        static KESES: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    /// A próba szálán ezután indított frissítések szála ennyit késik: a terhelt gép lassú szálát
    /// utánozza.
    pub(crate) fn keses_beallit(keses: Duration) {
        KESES.with(|ertek| ertek.set(keses));
    }

    pub(super) fn keses() -> Duration {
        KESES.with(Cell::get)
    }

    pub(super) fn megjegyez(szal: JoinHandle<()>) {
        SZALAK.with(|szalak| szalak.borrow_mut().push(szal));
    }

    /// Megvárja a próba szálán eddig indított frissítéseket; az eredményük ekkor már a
    /// csatornában van. Hiba, ha egy sem indult.
    pub(crate) fn bevar() -> Result<(), String> {
        let szalak = SZALAK.with(|szalak| szalak.take());
        if szalak.is_empty() {
            return Err("nem indult kizárás utáni frissítés".to_owned());
        }
        for szal in szalak {
            szal.join()
                .map_err(|_| "a kizárás utáni frissítés szála pánikolt".to_owned())?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "munkasok_picasa_tesztek.rs"]
mod tesztek;
