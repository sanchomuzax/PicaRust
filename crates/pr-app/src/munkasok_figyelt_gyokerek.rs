//! A képtáron kívüli, mentett figyelt mappák induló olvasása és figyelése.

use super::egyszeri::{mar_beolvasott, maradek, FigyeloEmlek};
use super::*;
use crate::athelyezes::mappa::figyelo_atirasa;
use pr_scan::scanlist::ScanList;
use pr_scan::Lathatosag;

/// A bal oldalsáv induló környezete: a mentett nézet, a rendszermappák, a figyelt gyökerek és a
/// Mappakezelőben kizárt mappák. Háttérszálon hívandó.
pub(crate) fn indulo_beallitas(gyorstar: &Path, gyoker: &Path) -> InduloBeallitas {
    let scanlista = beallitas_tar::scanlista_beolvas(gyorstar);
    let figyelt_gyokerek = beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker);
    let (ido, tavolsag) = crate::nezo_dupla_ido::rendszer_par_hataridovel();
    InduloBeallitas {
        tarolt: beallitas_tar::beolvas(gyorstar),
        rendszer_mappak: beallitas_tar::rendszermappak_feloldasa(),
        fa_rendszermappak: beallitas_tar::fa_rendszermappak(),
        befoglalo_gyokerek: befoglalo_gyokerek(gyoker, &figyelt_gyokerek, &scanlista),
        figyelt_gyokerek,
        kizart_gyokerek: feloldott_kizarasok(&scanlista.excluded),
        dupla_kattintas_ms: ido,
        dupla_kattintas_tavolsag: tavolsag,
    }
}

/// Parancssori gyökérnél (PicasaPy `_resolve_roots`) a képtár csak a megadott mappát mutatja: a
/// mentett figyelt mappák és a scanlist bejegyzései kimaradnak. Háttérszálon hívandó.
pub(crate) fn csak_a_gyokerre(beallitas: InduloBeallitas, gyoker: &Path) -> InduloBeallitas {
    csak_a_gyokerekre(beallitas, gyoker, &[])
}

pub(crate) fn csak_a_gyokerekre(
    beallitas: InduloBeallitas,
    gyoker: &Path,
    tovabbiak: &[PathBuf],
) -> InduloBeallitas {
    let mut figyelt = vec![gyoker.to_string_lossy().into_owned()];
    let mut extra_szoveg = Vec::new();
    for ut in tovabbiak {
        let sz = ut.to_string_lossy().into_owned();
        if !figyelt.contains(&sz) {
            figyelt.push(sz.clone());
        }
        extra_szoveg.push(sz);
    }
    InduloBeallitas {
        figyelt_gyokerek: figyelt,
        befoglalo_gyokerek: befoglalo_gyokerek(gyoker, &extra_szoveg, &ScanList::default()),
        ..beallitas
    }
}

/// A teljes könyvtár újraolvasásához hozzáadja az importtal felvett gyökereket is.
pub(crate) fn tovabbi_gyokerekkel(
    mut beallitas: InduloBeallitas,
    tovabbiak: &[PathBuf],
) -> InduloBeallitas {
    for ut in tovabbiak {
        let szoveg = feloldott_utvonal(ut).to_string_lossy().into_owned();
        if !beallitas.figyelt_gyokerek.contains(&szoveg) {
            beallitas.figyelt_gyokerek.push(szoveg.clone());
        }
        if !beallitas.befoglalo_gyokerek.contains(&szoveg) {
            beallitas.befoglalo_gyokerek.push(szoveg);
        }
    }
    beallitas
}

/// A láthatóság befoglaló bejegyzései feloldva, ismétlés nélkül: a képtár gyökere, a figyelt
/// mappák és a scanlist "Keresés mindig" és "Keresés egyszer" mappái (#662). Ugyanezek a bejárás
/// gyökérjelöltjei is. Háttérszálon hívandó: a fájlrendszert olvassa.
pub(crate) fn befoglalo_gyokerek(
    gyoker: &Path,
    figyelt: &[String],
    scanlista: &ScanList,
) -> Vec<String> {
    let fo_gyoker = feloldott_gyoker(gyoker).to_string_lossy().into_owned();
    let mentett = figyelt
        .iter()
        .chain(&scanlista.included)
        .chain(&scanlista.scanned)
        .map(|ut| {
            feloldott_utvonal(Path::new(ut))
                .to_string_lossy()
                .into_owned()
        });
    let mut gyokerek: Vec<String> = Vec::new();
    for ut in std::iter::once(fo_gyoker).chain(mentett) {
        if !ut.is_empty() && !gyokerek.contains(&ut) {
            gyokerek.push(ut);
        }
    }
    gyokerek
}

/// A mentett bejegyzésekből a folyamatos bejárás gyökérjelöltjei: a figyelt mappák és a scanlist
/// "Keresés mindig" mappái. Az egyszer beolvasott mappákat az induló olvasás veszi fel, a
/// háttérfigyelő pedig meghagyja az előző képtár-részletüket (#662).
pub(crate) fn gyokerjeloltek(figyelt: &[String], scanlista: &ScanList) -> Vec<String> {
    figyelt.iter().chain(&scanlista.included).cloned().collect()
}

/// A közös láthatósági szabály a feloldott bejegyzésekből (#662).
pub(crate) fn lathatosag(befoglalo: &[String], kizart: &[String]) -> Lathatosag {
    Lathatosag::uj(
        befoglalo.iter().map(PathBuf::from),
        kizart.iter().map(PathBuf::from),
    )
}

/// A scanlist útvonalait a `canonicalize`-zal oldja fel, hiba esetén megtartja az eredetit,
/// Windowson pedig elhagyja a `\\?\` előtagot.
pub(crate) fn feloldott_kizarasok(kizart: &[String]) -> Vec<String> {
    kizart
        .iter()
        .map(|ut| feloldott_utvonal(Path::new(ut)))
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect()
}

fn kizart_utak(kizart: &[String]) -> Vec<PathBuf> {
    kizart.iter().map(PathBuf::from).collect()
}

/// Az útvonal a fő gyökér alatt van; üres gyökér alatt semmi sincs (az üres előtag mindenre illene).
fn gyoker_alatt(ut: &Path, gyoker: &Path) -> bool {
    !gyoker.as_os_str().is_empty() && ut.starts_with(gyoker)
}

/// A kizárt mappák a program saját adatmappájával: a bélyegképei nem kerülhetnek a képtárba, ha a
/// választott gyökér (például az első indításkor a teljes gép) fölötte áll (#410).
pub(crate) fn kizart_a_sajat_adatmappaval(kizart: &[String], gyorstar: &Path) -> Vec<String> {
    let mut tel = kizart.to_vec();
    tel.push(gyorstar.to_string_lossy().into_owned());
    tel
}

/// Az útvonal feloldott alakja; a fájlrendszert olvassa, ezért háttérszálon hívandó.
pub(crate) fn feloldott_utvonal(ut: &Path) -> PathBuf {
    std::fs::canonicalize(ut)
        .map(elotag_nelkul)
        .unwrap_or_else(|_| ut.to_path_buf())
}

/// A feloldott alak szövegként (#1100): sikertelen feloldáskor `Err(false)`,
/// nem UTF-8 alaknál `Err(true)`, torz alakot sosem ad. Háttérszálon hívandó.
pub(crate) fn feloldott_szoveg(ut: &Path) -> Result<String, bool> {
    let feloldott = std::fs::canonicalize(ut).map_err(|_| false)?;
    if !feloldott.is_dir() {
        return Err(false);
    }
    elotag_nelkul(feloldott)
        .to_str()
        .map(str::to_owned)
        .ok_or(true)
}

/// Windowson a `canonicalize` `\\?\` előtagú alakot ad, a Python `Path.resolve()` (és így a
/// PicasaPy) nem; az előtag nélküli alak a felületen és a mentett kizárásokban is összevethető.
/// A nem UTF-8 alak érintetlen marad, torz szöveg nem születik belőle.
fn elotag_nelkul(ut: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(szoveg) = ut.to_str() {
            if let Some(maradek) = szoveg.strip_prefix(r"\\?\UNC\") {
                return PathBuf::from(format!(r"\\{maradek}"));
            }
            if let Some(maradek) = szoveg.strip_prefix(r"\\?\") {
                return PathBuf::from(maradek);
            }
        }
    }
    ut
}

/// A képtár gyökere feloldva, hogy a bejárt útvonalak a Mappakezelő feloldott kizárásaival
/// összevethetők legyenek. A relatív gyökér marad, ahogy megadták: a fa sorai és a mappák
/// útvonalai így nem változnak meg attól, hogy a gyökeret `..`-tal adták meg. Háttérszálon hívandó.
pub(crate) fn feloldott_gyoker(gyoker: &Path) -> PathBuf {
    if gyoker.is_relative() {
        gyoker.to_path_buf()
    } else {
        feloldott_utvonal(gyoker)
    }
}

/// A PicasaPy védelme a leválasztott meghajtó ellen: ha a bejárás egyetlen képet sem talál,
/// a korábbi index megmarad (tényleges törléshez külön eltávolítás kell). A kizárásra is
/// érvényes: ha a közös szabály szerint nem látszó ágak voltak a képtár egyetlen képes részei, a
/// korábbi állapot marad. A szabály bejegyzései feloldottak.
pub(crate) fn kizaras_kiuritene(elozo: &[Mappa], uj: &[Mappa], szabaly: &Lathatosag) -> bool {
    fn kepes(mappa: &Mappa) -> bool {
        !mappa.fotok.is_empty()
    }
    !uj.iter().any(kepes)
        && elozo
            .iter()
            .filter(|mappa| kepes(mappa))
            .any(|mappa| !szabaly.latszik(&feloldott_utvonal(&mappa.ut)))
}

/// A fő gyökér mellett külön bejárandó gyökerek feloldva, ismétlés nélkül: azok a jelöltek,
/// amelyeket sem a fő gyökér, sem egy másik jelölt bejárása nem ér el. A fő gyökér alatti jelölt
/// is ilyen, ha közte és a gyökér között kizárás áll: a kizárt ős alatti figyelt mappa a közös
/// szabály szerint látszik, de a fő gyökér bejárása a kizárt ősnél megáll (#662). A link nevén
/// mentett gyökér feloldva a fő gyökér maga, ezért nem olvasódik be még egyszer, linkes
/// útalakban; a relatív gyökér sem, mert a mentett nyers út és a gyökér feloldott alakja is
/// számít. Háttérszálon hívandó: a fájlrendszert olvassa.
fn kulso_gyokerek(gyoker: &Path, jeloltek: &[String], kizart: &[PathBuf]) -> Vec<PathBuf> {
    let gyoker_feloldva = feloldott_utvonal(gyoker);
    let szabaly = Lathatosag::uj(
        Vec::<PathBuf>::new(),
        kizart
            .iter()
            .filter(|ut| !ut.as_os_str().is_empty())
            .map(|ut| feloldott_utvonal(ut)),
    );
    let mut kulon: Vec<PathBuf> = Vec::new();
    for ut in jeloltek {
        let nyers = Path::new(ut);
        let normal = feloldott_utvonal(nyers);
        let fo_gyoker_alatt = gyoker_alatt(nyers, gyoker)
            || gyoker_alatt(&normal, gyoker)
            || gyoker_alatt(&normal, &gyoker_feloldva);
        // a csak link nevén a gyökér alatti jelöltnél a feloldott alakok nem vethetők össze
        let fo_gyoker_eleri = fo_gyoker_alatt
            && (!gyoker_alatt(&normal, &gyoker_feloldva)
                || szabaly.bejaras_eleri(&gyoker_feloldva, &normal));
        // a lecsatolt figyelt gyökér külön gyökér marad (#1021): a bejárása olvashatatlan
        // részfa jelzéssel jelzi, így a korábbi mappái megmaradnak és jelölve látszanak.
        // Az üresen maradt csatolási pont is ilyen, azonos eszközön is. A hiányzó
        // gyökér is visszatart akkor is, ha a szülője nem üres, ahogy a PicasaPy
        // gyökér szabálya: a levált meghajtó szülője nem üres. Csak az egyértelmű
        // testvér-egyezés bizonyítja az átnevezést, azt az egyesítés vizsgálja.
        let levalasztott = pr_scan::ures_vagy_olvashatatlan(&normal) || !normal.is_dir();
        if (fo_gyoker_eleri && !levalasztott) || kulon.contains(&normal) {
            continue;
        }
        kulon.push(normal);
    }
    let masik_eleri = |ut: &PathBuf| {
        kulon
            .iter()
            .any(|masik| masik != ut && szabaly.bejaras_eleri(masik, ut))
    };
    kulon
        .iter()
        .filter(|ut| !masik_eleri(ut))
        .cloned()
        .collect()
}

/// A képtár és a külön bejárandó gyökérjelöltek (figyelt és a scanlistben befoglalt mappák)
/// mappái. A scanlist kizárt mappái és a fájuk kimaradnak, mint a PicasaPy bejárásából (#360),
/// de a kizárt mappa alatti jelölt külön gyökérként bekerül (#662).
pub(crate) fn fa_beolvas_figyelt_gyokerekkel(
    gyoker: &Path,
    figyelt: &[String],
    kizart: &[String],
) -> Vec<Mappa> {
    let kizart = kizart_utak(kizart);
    let gyoker = feloldott_gyoker(gyoker);
    // gyökér nélkül (az első indítás kérdését lezáró Esc) nincs mit bejárni
    let mut mappak = if gyoker.as_os_str().is_empty() {
        Vec::new()
    } else {
        pr_scan::fa_beolvas_kizarasokkal(&gyoker, &kizart)
    };
    for normal in kulso_gyokerek(&gyoker, figyelt, &kizart) {
        mappak.extend(pr_scan::fa_beolvas_kizarasokkal(&normal, &kizart));
    }
    mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
    mappak
}

pub(crate) fn indit_mappafigyelot_figyelt_gyokerekkel(
    mut gyoker: PathBuf,
    gyorstar: PathBuf,
    ismert: HashSet<PathBuf>,
    mut elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    mut albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    let mut emlek = FigyeloEmlek::uj(ismert);
    let mut elerhetetlen = ElerhetetlenFigyelo::uj();
    indit_figyeloszalat_jelzovel(move |jelzo| {
        // a zár a lépés végéig él: mappaáthelyezés közben a figyelő nem lép (#937)
        let mut athelyezesek = jelzo.athelyezes_zar();
        figyelo_atirasa(
            &mut athelyezesek,
            &mut gyoker,
            &mut elozo,
            &mut emlek.ismert,
        );
        let volt_aktiv = jelzo
            .aktiv_mappa()
            .is_some_and(|ut| elozo.iter().any(|m| m.ut.starts_with(&ut)));
        emlek.torolt = jelzo.torolt_mappak();
        emlek.kert_atvetele(jelzo.ujraolvasando_elvesz());
        let valtozott = mappafigyelo_lepes(&gyoker, &gyorstar, &mut elozo, &mut emlek, &ki)?;
        picasa::ures_aktiv_ellenorzese(jelzo, volt_aktiv, &elozo, &ki)?;
        albumfrissites_kuldese(albumok.as_mut(), &mut elerhetetlen, &elozo, valtozott, &ki)?;
        Some(valtozott)
    })
}

/// Az "egyszer" mappák közül azok, amelyeket egyik figyelt gyökér bejárása sem ér el. A figyelt
/// gyökér alattit a rendes bejárás követi: a PicasaPy is csak a gyökereken kívül olvas egyszer.
pub(crate) fn kulso_egyszeriek(
    gyoker: &Path,
    figyelt: &[String],
    egyszeri: &[String],
    kizart: &[PathBuf],
) -> Vec<PathBuf> {
    let szabaly = Lathatosag::uj(Vec::<PathBuf>::new(), kizart.iter().cloned());
    let gyokerek = std::iter::once(gyoker.to_path_buf())
        .chain(figyelt.iter().map(PathBuf::from))
        .filter(|ut| !ut.as_os_str().is_empty())
        .map(|ut| feloldott_utvonal(&ut))
        .collect::<Vec<_>>();
    egyszeri
        .iter()
        .map(|ut| feloldott_utvonal(Path::new(ut)))
        .filter(|ut| {
            !gyokerek
                .iter()
                .any(|gyoker| szabaly.bejaras_eleri(gyoker, ut))
        })
        .collect()
}

/// A gyökerek bejárása; a részfák kizárásai a saját gyökerükre szűkítve.
fn gyokerek_bejarasa(
    gyokerek: &[PathBuf],
    bejarasi_kizarasok: &[PathBuf],
    egyszeri: &[PathBuf],
) -> Bejaras {
    let mut bejaras = Bejaras::default();
    for ut in gyokerek {
        let feloldott_gyoker = feloldott_utvonal(ut);
        let resz_kizarasok = bejarasi_kizarasok
            .iter()
            .filter(|kizaras| kizaras.starts_with(&feloldott_gyoker))
            .filter(|kizaras| {
                !egyszeri
                    .iter()
                    .any(|egyszeri_ut| egyszeri_ut == *kizaras && egyszeri_ut == &feloldott_gyoker)
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut resz = pr_scan::fa_beolvas_hibaval_kizarasokkal(ut, &resz_kizarasok);
        // az olvasható, de kép nélküli "egyszer" mappa nem leválasztott gyökér: az alatta
        // törölt mappákat nem tarthatja meg
        if egyszeri.contains(&feloldott_gyoker) && std::fs::read_dir(ut).is_ok() {
            resz.olvashatatlan_mappak.retain(|mappa| mappa != ut);
        }
        bejaras.mappak.extend(resz.mappak);
        bejaras
            .olvashatatlan_mappak
            .extend(resz.olvashatatlan_mappak);
        bejaras.olvashatatlan_kepek.extend(resz.olvashatatlan_kepek);
    }
    bejaras
}

/// A kihagyott egyszeri mappákból az látszik, amit sem kizárás, sem külön bejárt mélyebb gyökér
/// nem vesz el.
fn kihagyottak_lathatosaga(
    kihagyott: &[PathBuf],
    befoglalok: &[PathBuf],
    kizart: &[PathBuf],
) -> Lathatosag {
    let kulon_bejart = befoglalok
        .iter()
        .filter(|belso| {
            !kihagyott.contains(belso) && kihagyott.iter().any(|ut| belso.starts_with(ut))
        })
        .cloned();
    Lathatosag::uj(
        kihagyott.iter().cloned(),
        kizart.iter().cloned().chain(kulon_bejart),
    )
}

/// Egy figyelőkör bejárásának eredménye.
struct BejartAllapot {
    gyokerek: Vec<PathBuf>,
    mappak: Vec<Mappa>,
    szabaly: Lathatosag,
    /// A képtáron kívüli egyszeri mappák.
    egyszeri: Vec<PathBuf>,
    /// Maradt elérhető egyszeri mappa, amelyet a kör nem olvasott be.
    egyszeri_kihagyva: bool,
}

/// A képtár mostani mappái. A már beolvasott "egyszer" mappát csak az `ujraolvas` kör olvassa
/// újra, különben a korábbi állapota marad meg, a törölt képei nélkül.
fn bejart_allapot(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &[Mappa],
    emlek: &FigyeloEmlek,
    ujraolvas: bool,
) -> BejartAllapot {
    // a Mappakezelő mentése a következő lépésben már érvényesül
    let scanlista = beallitas_tar::scanlista_beolvas(gyorstar);
    let kizart = kizart_utak(&kizart_a_sajat_adatmappaval(&scanlista.excluded, gyorstar))
        .iter()
        .map(|ut| feloldott_utvonal(ut))
        .collect::<Vec<_>>();
    let mut jeloltek = gyokerjeloltek(
        &beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker),
        &scanlista,
    );
    let egyszeri = kulso_egyszeriek(gyoker, &jeloltek, &scanlista.scanned, &kizart);
    let bejarasi_kizarasok = kizart
        .iter()
        .cloned()
        .chain(egyszeri.iter().cloned())
        .collect::<Vec<_>>();
    let befoglalok = jeloltek
        .iter()
        .map(|ut| feloldott_utvonal(Path::new(ut)))
        .chain(egyszeri.iter().cloned())
        .chain((!gyoker.as_os_str().is_empty()).then(|| feloldott_utvonal(gyoker)))
        .collect::<Vec<_>>();
    let terv = emlek.terv(&egyszeri, elozo, ujraolvas, |ut| {
        mar_beolvasott(ut, elozo, &befoglalok)
    });
    jeloltek.extend(
        terv.olvasando
            .iter()
            .map(|ut| ut.to_string_lossy().into_owned()),
    );
    let mut gyokerek = vec![gyoker.to_path_buf()];
    gyokerek.retain(|ut| !ut.as_os_str().is_empty());
    let mut kulso = kulso_gyokerek(gyoker, &jeloltek, &bejarasi_kizarasok);
    // olvasható "egyszer" mappa alatt a hiányzó figyelt mappa törlés, nem leválasztás (#662)
    kulso.retain(|gyoker| {
        gyoker.is_dir()
            || !egyszeri
                .iter()
                .any(|e| gyoker.starts_with(e) && std::fs::read_dir(e).is_ok())
    });
    gyokerek.extend(kulso.iter().cloned());
    let bejaras = gyokerek_bejarasa(&gyokerek, &bejarasi_kizarasok, &egyszeri);
    let mut mappak = mappak_egyesitese(elozo, bejaras);
    // az átnevezett külső figyelt mappa régi neve nem ragad bent (PicasaPy testvér vizsgálata);
    // a fő gyökérre nem fut, ott a hiányzó gyökér képrácsa megmarad
    mappak.retain(|mappa| {
        !kulso.iter().any(|gyoker| mappa.ut.starts_with(gyoker))
            || !leiras::atnevezett_testver_miatt_kikerul(mappa)
    });
    mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
    let szabaly = Lathatosag::uj(
        gyokerek
            .iter()
            .map(|ut| feloldott_utvonal(ut))
            .chain(egyszeri.iter().cloned()),
        kizart.iter().cloned(),
    );
    let lathato = kihagyottak_lathatosaga(&terv.kihagyott, &befoglalok, &kizart);
    let talalt: HashSet<PathBuf> = mappak.iter().map(|mappa| mappa.ut.clone()).collect();
    mappak.extend(
        maradek(elozo, &terv, &lathato)
            .into_iter()
            .filter(|mappa| !talalt.contains(&mappa.ut)),
    );
    mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    emlek.torolteket_elhagy(&mut mappak);
    let egyszeri_kihagyva = terv
        .kihagyott
        .iter()
        .any(|ut| !terv.levaltak.contains(ut) && ut.is_dir());
    BejartAllapot {
        gyokerek,
        mappak,
        szabaly,
        egyszeri,
        egyszeri_kihagyva,
    }
}

pub(crate) fn mappafigyelo_lepes(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &mut Vec<Mappa>,
    emlek: &mut FigyeloEmlek,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    let gyoker = feloldott_gyoker(gyoker);
    let valtozas = |allapot: &BejartAllapot| {
        if kizaras_kiuritene(elozo, &allapot.mappak, &allapot.szabaly) {
            return None;
        }
        Some(pr_scan::kulonbseg(elozo, &allapot.mappak))
            .filter(|valtozasok| !valtozasok.ures())
            .map(Valtozasok::meglet_ellenorzessel)
    };
    let mut allapot = bejart_allapot(&gyoker, gyorstar, elozo, emlek, false);
    let mut valtozasok = valtozas(&allapot);
    // a felület a teljes listát cseréli: az "egyszer" mappába közben mentett, átnevezett vagy
    // módosított kép csak akkor marad meg benne, ha a mappa ilyenkor újraolvasódik
    if valtozasok.is_some() && allapot.egyszeri_kihagyva {
        allapot = bejart_allapot(&gyoker, gyorstar, elozo, emlek, true);
        valtozasok = valtozas(&allapot);
    }
    emlek.feljegyez(&allapot.egyszeri, elozo, &allapot.mappak);
    let Some(valtozasok) = valtozasok else {
        return Some(false);
    };
    let BejartAllapot {
        gyokerek, mappak, ..
    } = allapot;
    for ut in &gyokerek {
        for al in konyvtar::almappak(ut) {
            if emlek.ismert.insert(al.clone()) {
                naplo(&format!("uj figyelt mappa: {}", al.display()));
            }
        }
    }
    naplo(&format!(
        "figyelt mappavaltozas: +{} mappa, -{} mappa, +{} kep, -{} kep, {} modosult",
        valtozasok.uj_mappak.len(),
        valtozasok.megszunt_mappak.len(),
        valtozasok.uj_kepek.len(),
        valtozasok.megszunt_kepek.len(),
        valtozasok.modosult_kepek.len()
    ));
    let kovetkezo = mappak.clone();
    ki.send(Eredmeny::Valtozasok { valtozasok, mappak }).ok()?;
    *elozo = kovetkezo;
    Some(true)
}
