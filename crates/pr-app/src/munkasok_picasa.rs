//! A PicasaPyból átvett figyelt mappák újraolvasása.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

use super::{figyelt_gyokerek, prioritas, Eredmeny, Mappa};
use pr_scan::kulonbseg;

/// A mentés után frissíti a bal oldalsáv gyökereit és a teljes képtárat. `csak_gyoker` esetén
/// (parancssori gyökér) csak a megadott mappát (és az importálással felvett célokat) olvassa.
#[cfg(test)]
pub fn indit_mappak_ujratoltes(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    ki: Sender<Eredmeny>,
    csak_gyoker: bool,
) {
    indit_mappak_ujratoltes_gyokerekkel(gyoker, gyorstar, ki, csak_gyoker, Vec::new());
}

/// A mentés után frissíti az oldalsáv gyökereit és a képtárat, az importálással felvett
/// további gyökerekkel együtt (#777).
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
                figyelt_gyokerek::tovabbi_gyokerekkel(beallitas, &tovabbi_gyokerek)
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

/// A felületnek szánt új mappafa összevetése a jelenlegi pillanatképpel háttérszálon.
pub fn indit_mappak_osszevetese(
    regiek: Vec<Mappa>,
    mappak: Vec<Mappa>,
    aktiv: Option<PathBuf>,
    ki: Sender<Eredmeny>,
) {
    indit_mappak_osszevetese_belso(regiek, mappak, aktiv, None, Vec::new(), ki);
}

/// A teljes frissítés eredményét az ismert gyökerekhez viszonyítja, hogy a hiányzó vagy üres
/// gyökér alatti korábbi mappák megmaradjanak (#942).
pub(crate) fn indit_mappak_osszevetese_gyokerekkel(
    regiek: Vec<Mappa>,
    mappak: Vec<Mappa>,
    aktiv: Option<PathBuf>,
    gyoker: PathBuf,
    figyelt_gyokerek: Vec<String>,
    ki: Sender<Eredmeny>,
) {
    if gyoker.as_os_str().is_empty() {
        indit_mappak_osszevetese(regiek, mappak, aktiv, ki);
        return;
    }
    indit_mappak_osszevetese_belso(regiek, mappak, aktiv, Some(gyoker), figyelt_gyokerek, ki);
}

fn indit_mappak_osszevetese_belso(
    regiek: Vec<Mappa>,
    mappak: Vec<Mappa>,
    aktiv: Option<PathBuf>,
    gyoker: Option<PathBuf>,
    figyelt_gyokerek: Vec<String>,
    ki: Sender<Eredmeny>,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-mappak-osszevetese".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let mappak = if let Some(gyoker) = gyoker {
                super::mappak_egyesitese(
                    &regiek,
                    pr_scan::Bejaras {
                        olvashatatlan_mappak: talalat_nelkuli_gyokerek(
                            &gyoker,
                            &figyelt_gyokerek,
                            &mappak,
                        ),
                        mappak,
                        ..pr_scan::Bejaras::default()
                    },
                )
            } else {
                elerhetetlen_mappakat_megtartja(&regiek, mappak)
            };
            let mut valtozasok = kulonbseg(&regiek, &mappak).meglet_ellenorzessel();
            if let Some(aktiv) = aktiv.filter(|ut| {
                !regiek.iter().any(|m| m.ut.starts_with(ut))
                    && !mappak.iter().any(|m| m.ut.starts_with(ut))
                    && !ut.is_dir()
                    && !pr_scan::levalasztottnak_latszik(ut)
            }) {
                valtozasok.megszunt_mappak.push(aktiv);
            }
            let leirasok = super::leiras::mappa_leirasok_olvas(&mappak);
            let _ = ki.send(Eredmeny::Valtozasok { valtozasok, mappak });
            let _ = ki.send(leirasok);
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!("a mappafa összevetése nem indult el: {hiba}"));
    }
}

/// A képtár és a figyelt gyökerek közül azok, amelyekben a bejárás semmit nem talált, és amelyek
/// hiányoznak, olvashatatlanok vagy üresek: a lecsatolt meghajtó csatolási pontján a korábbi képek
/// nem törölhetők. A nem üres, de kép nélküli gyökér mappái eltűnnek.
fn talalat_nelkuli_gyokerek(gyoker: &Path, figyelt: &[String], mappak: &[Mappa]) -> Vec<PathBuf> {
    figyelt
        .iter()
        .map(|ut| figyelt_gyokerek::feloldott_utvonal(Path::new(ut)))
        .chain(std::iter::once(figyelt_gyokerek::feloldott_gyoker(gyoker)))
        .filter(|gyoker| !gyoker.as_os_str().is_empty())
        .filter(|gyoker| !mappak.iter().any(|mappa| mappa.ut.starts_with(gyoker)))
        .filter(|gyoker| !gyoker_bizonyitja_elerhetoseget(gyoker))
        .collect()
}

/// A teljes újraolvasásból kimaradt, most nem listázható mappák régi sorait megtartja (#942).
fn elerhetetlen_mappakat_megtartja(regiek: &[Mappa], mut friss: Vec<Mappa>) -> Vec<Mappa> {
    let jelen: HashSet<PathBuf> = friss.iter().map(|mappa| mappa.ut.clone()).collect();
    friss.extend(
        regiek
            .iter()
            .filter(|mappa| {
                !jelen.contains(&mappa.ut) && pr_scan::levalasztottnak_latszik(&mappa.ut)
            })
            .cloned(),
    );
    friss.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    friss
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
            let (kizart, tarto, befoglalo) = ujraolvasas_beallitasai(&ut, &gyoker, &gyorstar);
            let friss_resz =
                helyi_mappa_ujraolvasas(&ut, &tarto, &kizart, &befoglalo, elozo_resz.clone());
            let mut valtozasok = kulonbseg(&elozo_resz, &friss_resz).meglet_ellenorzessel();
            valtozasok.modosult_kepek.extend(
                friss_resz
                    .iter()
                    .filter(|mappa| mappa.ut == ut)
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

/// A képernyőfelvétel célmappáját olvassa be önállóan, a tárolt kizárásokat és gyökérlistákat
/// változatlanul hagyva. A fájlművelet és a leírásolvasás háttérszálon fut.
pub(crate) fn indit_kepernyofelvetel_mappa_ujraolvasasa(
    ut: PathBuf,
    elozo: Vec<Mappa>,
    kesz: impl FnOnce(PathBuf, pr_scan::Valtozasok, Vec<Mappa>, Eredmeny) + Send + 'static,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-kepernyofelvetel-mappa-ujraolvasas".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let bejaras = pr_scan::fa_beolvas_hibaval(&ut);
            let friss = super::mappak_egyesitese(&elozo, bejaras);
            let valtozasok = kulonbseg(&elozo, &friss).meglet_ellenorzessel();
            let leirasok = super::leiras::mappa_leirasok_olvas(&friss);
            kesz(ut, valtozasok, friss, leirasok);
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!(
            "a képernyőfelvétel mappájának újraolvasása nem indult el: {hiba}"
        ));
    }
}

/// A részleges törlés után a kijelölt mappa teljes részfáját olvassa újra.
pub(crate) fn indit_mappa_reszfa_ujraolvasas(
    ut: PathBuf,
    gyoker: PathBuf,
    gyorstar: PathBuf,
    elozo_resz: Vec<Mappa>,
    kesz: impl FnOnce(PathBuf, pr_scan::Valtozasok, Vec<Mappa>) + Send + 'static,
) {
    let inditas = std::thread::Builder::new()
        .name("picarust-reszfa-ujraolvasas".to_owned())
        .spawn(move || {
            prioritas::sajat_szal(prioritas::HATTER);
            let (kizart, tarto, befoglalo) = ujraolvasas_beallitasai(&ut, &gyoker, &gyorstar);
            let regi = elozo_resz.clone();
            let friss = reszfa_ujraolvasas(&ut, &tarto, &kizart, &befoglalo, elozo_resz);
            let mut valtozasok = kulonbseg(&regi, &friss).meglet_ellenorzessel();
            valtozasok.modosult_kepek.extend(
                friss
                    .iter()
                    .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone())),
            );
            valtozasok.modosult_kepek.sort();
            valtozasok.modosult_kepek.dedup();
            kesz(ut, valtozasok, friss);
        });
    if let Err(hiba) = inditas {
        crate::naplo(&format!("a mappafa újraolvasása nem indult el: {hiba}"));
    }
}

fn helyi_mappa_ujraolvasas(
    ut: &Path,
    gyoker: &Path,
    kizart: &[PathBuf],
    befoglalo: &[PathBuf],
    elozo: Vec<Mappa>,
) -> Vec<Mappa> {
    if !gyoker_bizonyitja_elerhetoseget(gyoker) {
        return elozo;
    }
    if pr_scan::levalasztottnak_latszik(ut) {
        return elozo;
    }
    if std::fs::read_dir(ut).is_err() {
        return Vec::new();
    }
    let bejaras = pr_scan::fa_beolvas_hibaval_kizarasokkal(ut, kizart);
    if bejaras.olvashatatlan_mappak.contains(&ut.to_path_buf())
        && pr_scan::levalasztottnak_latszik(ut)
    {
        return elozo;
    }
    let regi_cel = elozo.iter().find(|mappa| mappa.ut == ut).cloned();
    let talalt = bejaras.mappak.iter().find(|mappa| mappa.ut == ut).cloned();
    let van_olvashatatlan_kozvetlen_kep = bejaras
        .olvashatatlan_kepek
        .iter()
        .any(|kep| kep.parent() == Some(ut));
    let cel = talalt.or_else(|| {
        van_olvashatatlan_kozvetlen_kep
            .then(|| regi_cel.clone())
            .flatten()
    });
    let cel = cel.and_then(|mappa| {
        super::hibas_kepek_megtartasaval(vec![mappa], &elozo, &bejaras.olvashatatlan_kepek)
            .into_iter()
            .next()
            .filter(|mappa| !mappa.fotok.is_empty())
    });
    // a kizárt almappa alatti, külön felvett mappa nem marad régi állapotban (#1105)
    let kulon = kulon_mappak(ut, kizart, befoglalo, &elozo);
    let mut friss = elozo
        .iter()
        .filter(|mappa| mappa.ut.starts_with(ut) && mappa.ut != ut)
        .filter(|mappa| !kulon.iter().any(|kulon| mappa.ut.starts_with(kulon)))
        .cloned()
        .collect::<Vec<_>>();
    let gyokerek = (gyoker, befoglalo);
    friss.extend(kulon_ujraolvasas(&kulon, gyokerek, kizart, &elozo, true));
    if let Some(cel) = cel {
        friss.push(cel);
    }
    friss.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    friss
}

/// A gyökér csak akkor bizonyítja, hogy egy hiányzó mappa valóban törölhető, ha olvasható és nem
/// üres; ez a PicasaPy `sync_folder` gyökérvizsgálatának szabálya (#1560).
fn gyoker_bizonyitja_elerhetoseget(gyoker: &Path) -> bool {
    matches!(
        std::fs::read_dir(gyoker).and_then(|mut bejegyzesek| {
            bejegyzesek.next().transpose().map(|elso| elso.is_some())
        }),
        Ok(true)
    )
}

fn reszfa_ujraolvasas(
    ut: &Path,
    gyoker: &Path,
    kizart: &[PathBuf],
    befoglalo: &[PathBuf],
    elozo: Vec<Mappa>,
) -> Vec<Mappa> {
    if !gyoker_bizonyitja_elerhetoseget(gyoker) {
        return elozo;
    }
    if pr_scan::levalasztottnak_latszik(ut) {
        return elozo;
    }
    if std::fs::read_dir(ut).is_err() {
        return Vec::new();
    }
    let bejaras = pr_scan::fa_beolvas_hibaval_kizarasokkal(ut, kizart);
    let gyoker_olvashatatlan = bejaras.olvashatatlan_mappak.contains(&ut.to_path_buf());
    if gyoker_olvashatatlan && pr_scan::levalasztottnak_latszik(ut) {
        return elozo;
    }
    let mut friss = super::mappak_egyesitese(&elozo, bejaras);
    // a kizárt almappa alatti, külön felvett mappát a bejárás nem éri el: külön olvassuk újra,
    // nem a régi sorát tartjuk meg (#1105)
    let kulon = kulon_mappak(ut, kizart, befoglalo, &elozo);
    friss.retain(|mappa| !kulon.iter().any(|kulon| mappa.ut.starts_with(kulon)));
    let gyokerek = (gyoker, befoglalo);
    friss.extend(kulon_ujraolvasas(&kulon, gyokerek, kizart, &elozo, false));
    friss.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    friss.retain(|mappa| !mappa.fotok.is_empty());
    if gyoker_olvashatatlan {
        friss.retain(|mappa| mappa.ut != ut);
    }
    friss
}

/// A célzott újraolvasások ugyanazt a kizárási listát kapják, mint a teljes bejárás, és a mappát
/// tartalmazó legközelebbi figyelt gyökeret (PicasaPy `_root_for_folder`; ha egyik sem
/// tartalmazza, a fő gyökeret) vizsgálják (#942).
fn ujraolvasas_beallitasai(
    ut: &Path,
    gyoker: &Path,
    gyorstar: &Path,
) -> (Vec<PathBuf>, PathBuf, Vec<PathBuf>) {
    let beallitas = figyelt_gyokerek::indulo_beallitas(gyorstar, gyoker);
    let kizart =
        figyelt_gyokerek::kizart_a_sajat_adatmappaval(&beallitas.kizart_gyokerek, gyorstar)
            .into_iter()
            .map(PathBuf::from)
            .collect();
    let tarto = beallitas
        .figyelt_gyokerek
        .iter()
        .map(PathBuf::from)
        .flat_map(|figyelt| [figyelt_gyokerek::feloldott_utvonal(&figyelt), figyelt])
        .chain([
            figyelt_gyokerek::feloldott_gyoker(gyoker),
            gyoker.to_path_buf(),
        ])
        .filter(|jelolt| !jelolt.as_os_str().is_empty() && ut.starts_with(jelolt))
        .max_by_key(|jelolt| jelolt.components().count())
        .unwrap_or_else(|| gyoker.to_path_buf());
    let befoglalo = beallitas
        .befoglalo_gyokerek
        .iter()
        .map(PathBuf::from)
        .collect();
    (kizart, tarto, befoglalo)
}

/// A kizárt almappa alatti, külön felvett mappák a cél alatt: a befoglaló bejegyzések és a már
/// ismert sorok legfelső ilyen mappái (#1105).
fn kulon_mappak(
    ut: &Path,
    kizart: &[PathBuf],
    befoglalo: &[PathBuf],
    elozo: &[Mappa],
) -> Vec<PathBuf> {
    let kizart_alatt = |jelolt: &Path| {
        jelolt.starts_with(ut)
            && jelolt != ut
            && !kizart.iter().any(|ki| ki.as_path() == jelolt)
            && kizart
                .iter()
                .any(|ki| ki.starts_with(ut) && jelolt.starts_with(ki))
    };
    let mut kulon: Vec<PathBuf> = befoglalo
        .iter()
        .filter(|jelolt| kizart_alatt(jelolt))
        .cloned()
        .collect();
    for mappa in elozo.iter().filter(|mappa| kizart_alatt(&mappa.ut)) {
        let van_os = elozo.iter().any(|masik| {
            masik.ut != mappa.ut && mappa.ut.starts_with(&masik.ut) && kizart_alatt(&masik.ut)
        });
        // a felvett mappa olvasása az almappáit is adja: a törölt almappa nem külön gyökér
        if !van_os && !kulon.iter().any(|felso| mappa.ut.starts_with(felso)) {
            kulon.push(mappa.ut.clone());
        }
    }
    kulon.sort_by_key(|jelolt| jelolt.components().count());
    kulon.dedup();
    kulon
}

/// A külön felvett mappák friss tartalma: az új kép megjelenik, a törölt eltűnik, az olvashatatlan
/// almappa és a nem bizonyíthatóan elérhető gyökér régi sora megmarad. A nem létező mappa a helyi
/// frissítésnél marad (`megszunt_marad`): a PicasaPy ilyenkor a külön gyökérhez nem nyúl, és a
/// lecsatolt meghajtó csatolási pontja is eltűnhet. A részfa olvasása a törlést követi, ott
/// eltűnik (#1105).
fn kulon_ujraolvasas(
    kulon: &[PathBuf],
    (gyoker, befoglalo): (&Path, &[PathBuf]),
    kizart: &[PathBuf],
    elozo: &[Mappa],
    megszunt_marad: bool,
) -> Vec<Mappa> {
    let mut friss: Vec<Mappa> = Vec::new();
    for mappa_ut in kulon {
        friss.retain(|mappa| !mappa.ut.starts_with(mappa_ut));
        let regi: Vec<Mappa> = elozo
            .iter()
            .filter(|mappa| mappa.ut.starts_with(mappa_ut))
            .cloned()
            .collect();
        let tarto = befoglalo
            .iter()
            .map(PathBuf::as_path)
            .filter(|jelolt| mappa_ut.starts_with(jelolt))
            .max_by_key(|jelolt| jelolt.components().count())
            .unwrap_or(gyoker);
        let marad = if pr_scan::levalasztottnak_latszik(mappa_ut) {
            true
        } else if mappa_ut.is_dir() {
            !gyoker_bizonyitja_elerhetoseget(tarto) || std::fs::read_dir(mappa_ut).is_err()
        } else {
            megszunt_marad
        };
        if marad {
            friss.extend(regi);
            continue;
        }
        if !mappa_ut.is_dir() {
            continue;
        }
        let bejaras = pr_scan::fa_beolvas_hibaval_kizarasokkal(mappa_ut, kizart);
        let talalt: HashSet<PathBuf> = bejaras
            .mappak
            .iter()
            .map(|mappa| mappa.ut.clone())
            .collect();
        friss.extend(
            super::hibas_kepek_megtartasaval(bejaras.mappak, &regi, &bejaras.olvashatatlan_kepek)
                .into_iter()
                .filter(|mappa| !mappa.fotok.is_empty()),
        );
        friss.extend(regi.into_iter().filter(|mappa| {
            !talalt.contains(&mappa.ut)
                && (pr_scan::levalasztottnak_latszik(&mappa.ut)
                    || bejaras.olvashatatlan_mappak.iter().any(|ismeretlen| {
                        ismeretlen != mappa_ut && mappa.ut.starts_with(ismeretlen)
                    }))
        }));
    }
    friss.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    friss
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
