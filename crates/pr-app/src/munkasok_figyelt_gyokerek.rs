//! A képtáron kívüli, mentett figyelt mappák induló olvasása és figyelése.

use super::*;

/// A bal oldalsáv induló környezete: a mentett nézet, a rendszermappák, a figyelt gyökerek és a
/// Mappakezelőben kizárt mappák. Háttérszálon hívandó.
pub(crate) fn indulo_beallitas(gyorstar: &Path, gyoker: &Path) -> InduloBeallitas {
    let kizart_gyokerek = feloldott_kizarasok(&beallitas_tar::scanlista_beolvas(gyorstar).excluded);
    InduloBeallitas {
        tarolt: beallitas_tar::beolvas(gyorstar),
        rendszer_mappak: beallitas_tar::rendszermappak_feloldasa(),
        fa_rendszermappak: beallitas_tar::fa_rendszermappak(),
        figyelt_gyokerek: beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker),
        kizart_gyokerek,
    }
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
/// érvényes: ha a kizárt ágak voltak a képtár egyetlen képes részei, a korábbi állapot marad.
/// A `kizart` útvonalak feloldottak.
pub(crate) fn kizaras_kiuritene(elozo: &[Mappa], uj: &[Mappa], kizart: &[PathBuf]) -> bool {
    fn kepes(mappa: &Mappa) -> bool {
        !mappa.fotok.is_empty()
    }
    !uj.iter().any(kepes)
        && elozo.iter().filter(|mappa| kepes(mappa)).any(|mappa| {
            kizart
                .iter()
                .any(|ut| !ut.as_os_str().is_empty() && mappa.ut.starts_with(ut))
        })
}

/// A mentett figyelt utak feloldva, a fő gyökéren kívüliek ismétlés nélkül. A link nevén mentett
/// gyökér feloldva a fő gyökér maga, ezért nem olvasódik be még egyszer, linkes útalakban; a
/// relatív gyökér sem, mert a mentett nyers út és a gyökér feloldott alakja is számít.
/// Háttérszálon hívandó: a fájlrendszert olvassa.
fn kulso_gyokerek(gyoker: &Path, figyelt: &[String]) -> Vec<PathBuf> {
    let gyoker_feloldva = feloldott_utvonal(gyoker);
    let mut gyokerek: Vec<PathBuf> = Vec::new();
    for ut in figyelt {
        let nyers = Path::new(ut);
        let normal = feloldott_utvonal(nyers);
        let fo_gyoker_alatt = gyoker_alatt(nyers, gyoker)
            || gyoker_alatt(&normal, gyoker)
            || gyoker_alatt(&normal, &gyoker_feloldva);
        if fo_gyoker_alatt || !normal.is_dir() || gyokerek.contains(&normal) {
            continue;
        }
        gyokerek.push(normal);
    }
    gyokerek
}

/// A képtár és a rajta kívüli figyelt gyökerek mappái. A scanlist kizárt mappái és a fájuk
/// kimaradnak, mint a PicasaPy bejárásából (#360).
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
    for normal in kulso_gyokerek(&gyoker, figyelt) {
        mappak.extend(pr_scan::fa_beolvas_kizarasokkal(&normal, &kizart));
    }
    mappak.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));
    mappak.dedup_by(|bal, jobb| bal.ut == jobb.ut);
    mappak
}

pub(crate) fn indit_mappafigyelot_figyelt_gyokerekkel(
    gyoker: PathBuf,
    gyorstar: PathBuf,
    mut ismert: HashSet<PathBuf>,
    mut elozo: Vec<Mappa>,
    ki: Sender<Eredmeny>,
    mut albumok: Option<AlbumForras>,
) -> Arc<OlvasasJelzo> {
    indit_figyeloszalat(move || {
        let (valtozott, valtozas_esemeny) =
            mappafigyelo_lepes_belso(&gyoker, &gyorstar, &mut elozo, &mut ismert, None)?;
        let lista = albumok
            .as_mut()
            .and_then(|forras| forras.frissites(&elozo, valtozott));
        if let Some(esemeny) = valtozas_esemeny {
            ki.send(esemeny).ok()?;
        }
        if let Some(lista) = lista {
            ki.send(Eredmeny::AlbumAdat(lista, None)).ok()?;
        }
        Some(valtozott)
    })
}

#[cfg(test)]
pub(crate) fn mappafigyelo_lepes(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &mut Vec<Mappa>,
    ismert: &mut HashSet<PathBuf>,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    mappafigyelo_lepes_belso(gyoker, gyorstar, elozo, ismert, Some(ki))
        .map(|(valtozott, _)| valtozott)
}

fn mappafigyelo_lepes_belso(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &mut Vec<Mappa>,
    ismert: &mut HashSet<PathBuf>,
    azonnali_ertesites: Option<&Sender<Eredmeny>>,
) -> Option<(bool, Option<Eredmeny>)> {
    let gyoker = feloldott_gyoker(gyoker);
    let mut gyokerek = vec![gyoker.clone()];
    gyokerek.retain(|ut| !ut.as_os_str().is_empty());
    gyokerek.extend(kulso_gyokerek(
        &gyoker,
        &beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, &gyoker),
    ));
    // a Mappakezelő mentése a következő lépésben már érvényesül
    let kizart = kizart_utak(&kizart_a_sajat_adatmappaval(
        &beallitas_tar::scanlista_beolvas(gyorstar).excluded,
        gyorstar,
    ));
    let mut bejaras = Bejaras::default();
    for ut in &gyokerek {
        let resz = pr_scan::fa_beolvas_hibaval_kizarasokkal(ut, &kizart);
        bejaras.mappak.extend(resz.mappak);
        bejaras
            .olvashatatlan_mappak
            .extend(resz.olvashatatlan_mappak);
        bejaras.olvashatatlan_kepek.extend(resz.olvashatatlan_kepek);
    }
    let mappak = mappak_egyesitese(elozo, bejaras);
    let kizart_feloldva = kizart
        .iter()
        .map(|ut| feloldott_utvonal(ut))
        .collect::<Vec<_>>();
    if kizaras_kiuritene(elozo, &mappak, &kizart_feloldva) {
        return Some((false, None));
    }
    let valtozasok = pr_scan::kulonbseg(elozo, &mappak);
    if valtozasok.ures() {
        return Some((false, None));
    }
    for ut in &gyokerek {
        for al in konyvtar::almappak(ut) {
            if ismert.insert(al.clone()) {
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
    let esemeny = Eredmeny::Valtozasok { valtozasok, mappak };
    let esemeny = if let Some(ki) = azonnali_ertesites {
        ki.send(esemeny).ok()?;
        None
    } else {
        Some(esemeny)
    };
    *elozo = kovetkezo;
    Some((true, esemeny))
}
