//! A képtáron kívüli, mentett figyelt mappák induló olvasása és figyelése.

use super::*;
use pr_scan::scanlist::ScanList;
use pr_scan::Lathatosag;
use std::collections::HashMap;

/// A bal oldalsáv induló környezete: a mentett nézet, a rendszermappák, a figyelt gyökerek és a
/// Mappakezelőben kizárt mappák. Háttérszálon hívandó.
pub(crate) fn indulo_beallitas(gyorstar: &Path, gyoker: &Path) -> InduloBeallitas {
    let scanlista = beallitas_tar::scanlista_beolvas(gyorstar);
    let figyelt_gyokerek = beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker);
    InduloBeallitas {
        tarolt: beallitas_tar::beolvas(gyorstar),
        rendszer_mappak: beallitas_tar::rendszermappak_feloldasa(),
        fa_rendszermappak: beallitas_tar::fa_rendszermappak(),
        befoglalo_gyokerek: befoglalo_gyokerek(gyoker, &figyelt_gyokerek, &scanlista),
        figyelt_gyokerek,
        kizart_gyokerek: feloldott_kizarasok(&scanlista.excluded),
    }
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

/// Windowson a `canonicalize` `\\?\` előtagú alakot ad, a Python `Path.resolve()` (és így a
/// PicasaPy) nem; az előtag nélküli alak a felületen és a mentett kizárásokban is összevethető.
fn elotag_nelkul(ut: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        let szoveg = ut.to_string_lossy();
        if let Some(maradek) = szoveg.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{maradek}"));
        }
        if let Some(maradek) = szoveg.strip_prefix(r"\\?\") {
            return PathBuf::from(maradek);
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
        if fo_gyoker_eleri || !normal.is_dir() || kulon.contains(&normal) {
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
    gyoker: PathBuf,
    gyorstar: PathBuf,
    ismert: HashSet<PathBuf>,
    mut elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    mut albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    let mut ismert: HashMap<PathBuf, Option<u64>> = ismert
        .into_iter()
        .map(|ut| {
            let kotet = kotet_azonosito(&ut);
            (ut, kotet)
        })
        .collect();
    indit_figyeloszalat(move || {
        let valtozott = mappafigyelo_lepes(&gyoker, &gyorstar, &mut elozo, &mut ismert, &ki)?;
        let frissites = albumok.as_mut().and_then(|forras| {
            forras.frissites(&elozo, valtozott).map(|lista| {
                (
                    lista,
                    forras.utolso_index_frissult(),
                    forras.indulo_olvasatlan().clone(),
                    forras.olvasatlan_potlas_jelentendo(),
                )
            })
        });
        if let Some((lista, index_frissult, olvasatlan, potlas_jelentendo)) = frissites {
            if index_frissult && potlas_jelentendo {
                ki.send(Eredmeny::OlvasatlanMappak(olvasatlan)).ok()?;
            }
            let eredmeny = if index_frissult {
                Eredmeny::AlbumAdat(lista, None)
            } else {
                Eredmeny::AlbumAdatIndexNelkul(lista)
            };
            ki.send(eredmeny).ok()?;
        }
        Some(valtozott)
    })
}

/// Az "egyszer" mappák közül azok, amelyeket egyik figyelt gyökér bejárása sem ér el. A figyelt
/// gyökér alattit a rendes bejárás követi: a PicasaPy is csak a gyökereken kívül olvas egyszer.
fn kulso_egyszeriek(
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

/// Az "egyszer" mappa saját tartalma már a képtárban van. A mélyebb, külön befoglalt mappák
/// (a képtár, figyelt, "mindig" vagy másik "egyszer") képei nem számítanak bele.
fn mar_beolvasott(egyszeri: &Path, elozo: &[Mappa], befoglalok: &[PathBuf]) -> bool {
    let melyebbek = befoglalok
        .iter()
        .filter(|ut| ut.as_path() != egyszeri && ut.starts_with(egyszeri))
        .collect::<Vec<_>>();
    elozo.iter().any(|mappa| {
        mappa.ut.starts_with(egyszeri) && !melyebbek.iter().any(|ut| mappa.ut.starts_with(ut))
    })
}

fn sajat_kepe_van(egyszeri: &Path, elozo: &[Mappa]) -> bool {
    elozo
        .iter()
        .any(|mappa| mappa.ut == egyszeri && !mappa.fotok.is_empty())
}

#[cfg(unix)]
fn kotet_azonosito(ut: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;

    let mut jelolt = Some(ut);
    while let Some(ut) = jelolt {
        if let Ok(metaadat) = std::fs::metadata(ut) {
            return Some(metaadat.dev());
        }
        jelolt = ut.parent();
    }
    None
}

#[cfg(windows)]
fn kotet_azonosito(ut: &Path) -> Option<u64> {
    use std::hash::{Hash, Hasher};

    let ut = ut.to_string_lossy();
    let ut = if let Some(maradek) = ut.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{maradek}")
    } else if let Some(maradek) = ut.strip_prefix(r"\\?\") {
        maradek.to_owned()
    } else {
        ut.into_owned()
    };
    let gyoker = if ut.as_bytes().get(1) == Some(&b':') {
        format!(r"{}\", &ut[..2])
    } else if let Some(maradek) = ut.strip_prefix(r"\\") {
        let mut reszek = maradek.split('\\').filter(|resz| !resz.is_empty());
        let gep = reszek.next()?;
        let megosztas = reszek.next()?;
        format!(r"\\{gep}\{megosztas}")
    } else {
        return None;
    };
    if !Path::new(&gyoker).is_dir() {
        return None;
    }
    let mut kivonat = std::collections::hash_map::DefaultHasher::new();
    gyoker.to_lowercase().hash(&mut kivonat);
    Some(kivonat.finish())
}

fn levallt_kotet(ut: &Path, elozo: &[Mappa], regi_kotet: u64) -> bool {
    if kotet_azonosito(ut) == Some(regi_kotet) {
        return false;
    }
    !elozo
        .iter()
        .filter(|mappa| mappa.ut.starts_with(ut))
        .flat_map(|mappa| &mappa.fotok)
        .any(|foto| foto.ut.is_file())
}

/// Egy figyelőkör bejárásának eredménye.
struct BejartAllapot {
    gyokerek: Vec<PathBuf>,
    mappak: Vec<Mappa>,
    szabaly: Lathatosag,
    /// Az első próbálkozás is jelölődik akkor, ha a mappa még üres.
    egyszeri_olvasva: Vec<PathBuf>,
}

/// A képtár mappái és a változatlan, külső egyszeri gyökerek korábbi képei.
fn bejart_allapot(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &[Mappa],
    ismert: &HashMap<PathBuf, Option<u64>>,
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
    let kihagyott_egyszeriek = egyszeri
        .iter()
        .filter(|ut| {
            let mar_olvasott = mar_beolvasott(ut, elozo, &befoglalok) || ismert.contains_key(*ut);
            let regi_kotet = ismert.get(*ut).copied().flatten();
            regi_kotet.is_some_and(|kotet| levallt_kotet(ut, elozo, kotet))
                || (mar_olvasott && !sajat_kepe_van(ut, elozo))
        })
        .cloned()
        .collect::<Vec<_>>();
    let olvasando = egyszeri
        .iter()
        .filter(|ut| ut.is_dir() && !kihagyott_egyszeriek.contains(*ut))
        .cloned()
        .collect::<Vec<_>>();
    let egyszeri_olvasva = olvasando.clone();
    jeloltek.extend(olvasando.iter().map(|ut| ut.to_string_lossy().into_owned()));
    let mut gyokerek = vec![gyoker.to_path_buf()];
    gyokerek.retain(|ut| !ut.as_os_str().is_empty());
    gyokerek.extend(kulso_gyokerek(gyoker, &jeloltek, &bejarasi_kizarasok));
    let mut bejaras = Bejaras::default();
    for ut in &gyokerek {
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
    let mut mappak = mappak_egyesitese(elozo, bejaras);
    mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
    mappak.retain(|mappa| {
        !egyszeri.iter().any(|egyszeri_ut| {
            if !mappa.ut.starts_with(egyszeri_ut) || egyszeri_ut.is_dir() {
                return false;
            }
            !ismert
                .get(egyszeri_ut)
                .copied()
                .flatten()
                .is_some_and(|kotet| levallt_kotet(egyszeri_ut, elozo, kotet))
        })
    });
    let szabaly = Lathatosag::uj(
        gyokerek
            .iter()
            .map(|ut| feloldott_utvonal(ut))
            .chain(egyszeri.iter().cloned()),
        kizart.iter().cloned(),
    );
    let kihagyott_belso_gyokerek = befoglalok
        .iter()
        .filter(|belso| {
            kihagyott_egyszeriek
                .iter()
                .any(|egyszeri_ut| *belso != egyszeri_ut && belso.starts_with(egyszeri_ut))
        })
        .cloned()
        .collect::<Vec<_>>();
    let kihagyott_kizarasok = kizart
        .iter()
        .cloned()
        .chain(kihagyott_belso_gyokerek)
        .collect::<Vec<_>>();
    let kihagyott_egyszeri_szabaly = Lathatosag::uj(
        kihagyott_egyszeriek.iter().cloned(),
        kihagyott_kizarasok.iter().cloned(),
    );
    let talalt: HashSet<PathBuf> = mappak.iter().map(|mappa| mappa.ut.clone()).collect();
    mappak.extend(
        elozo
            .iter()
            .filter(|regi| {
                (!kihagyott_egyszeriek.is_empty()
                    && kihagyott_egyszeriek
                        .iter()
                        .any(|egyszeri_ut| regi.ut.starts_with(egyszeri_ut))
                    && kihagyott_egyszeri_szabaly.latszik(&feloldott_utvonal(&regi.ut)))
                    || (!egyszeri
                        .iter()
                        .any(|egyszeri_ut| regi.ut.starts_with(egyszeri_ut))
                        && szabaly.latszik(&feloldott_utvonal(&regi.ut))
                        && regi.ut.is_dir())
            })
            .filter(|regi| !talalt.contains(&regi.ut))
            .map(|regi| {
                let mut mappa = regi.clone();
                if !kihagyott_egyszeri_szabaly.latszik(&mappa.ut) {
                    mappa.fotok.retain(|foto| foto.ut.is_file());
                }
                mappa
            })
            // a kiürült mappa kimarad, mint a rendes bejárásból
            .filter(|mappa| !mappa.fotok.is_empty()),
    );
    mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    BejartAllapot {
        gyokerek,
        mappak,
        szabaly,
        egyszeri_olvasva,
    }
}

pub(crate) fn mappafigyelo_lepes(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &mut Vec<Mappa>,
    ismert: &mut HashMap<PathBuf, Option<u64>>,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    let gyoker = feloldott_gyoker(gyoker);
    let valtozas = |allapot: &BejartAllapot| {
        if kizaras_kiuritene(elozo, &allapot.mappak, &allapot.szabaly) {
            return None;
        }
        Some(pr_scan::kulonbseg(elozo, &allapot.mappak)).filter(|valtozasok| !valtozasok.ures())
    };
    let allapot = bejart_allapot(&gyoker, gyorstar, elozo, ismert);
    for ut in &allapot.egyszeri_olvasva {
        ismert
            .entry(ut.clone())
            .or_insert_with(|| kotet_azonosito(ut));
    }
    let Some(valtozasok) = valtozas(&allapot) else {
        return Some(false);
    };
    // a már egyszer beolvasott külső gyökér a korábbi képeivel marad a listában;
    // a háttérfigyelő nem járja be újra, ha egy másik gyökér változik.
    let BejartAllapot {
        gyokerek, mappak, ..
    } = allapot;
    for ut in &gyokerek {
        for al in konyvtar::almappak(ut) {
            if !ismert.contains_key(&al) {
                ismert.insert(al.clone(), kotet_azonosito(&al));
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
