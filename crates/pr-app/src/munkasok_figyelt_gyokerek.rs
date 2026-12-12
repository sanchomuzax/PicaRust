//! A képtáron kívüli, mentett figyelt mappák induló olvasása és figyelése.

use super::*;

/// A bal oldalsáv induló környezete: a mentett nézet, a rendszermappák, a figyelt gyökerek és a
/// Mappakezelőben kizárt mappák. Háttérszálon hívandó.
pub(crate) fn indulo_beallitas(gyorstar: &Path, gyoker: &Path) -> InduloBeallitas {
    InduloBeallitas {
        tarolt: beallitas_tar::beolvas(gyorstar),
        rendszer_mappak: beallitas_tar::rendszermappak_feloldasa(),
        fa_rendszermappak: beallitas_tar::fa_rendszermappak(),
        figyelt_gyokerek: beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker),
        kizart_gyokerek: feloldott_kizarasok(&beallitas_tar::scanlista_beolvas(gyorstar).excluded),
    }
}

/// A scanlistben tárolt kizárásokat ugyanazzal a feloldóval alakítja az oldalsáv előtagjaivá,
/// amelyet a képtár bejárása is használ.
pub(crate) fn feloldott_kizarasok(kizart: &[String]) -> Vec<String> {
    kizart
        .iter()
        .map(|ut| pr_scan::bejaras_szabalyok::feloldott_utvonal(Path::new(ut)))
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

/// A képtár és a rajta kívüli figyelt gyökerek mappái. A scanlist kizárt mappái és a fájuk
/// kimaradnak, mint a PicasaPy bejárásából (#360).
pub(crate) fn fa_beolvas_figyelt_gyokerekkel(
    gyoker: &Path,
    figyelt: &[String],
    kizart: &[String],
) -> Vec<Mappa> {
    let kizart = kizart_utak(kizart);
    // gyökér nélkül (az első indítás kérdését lezáró Esc) nincs mit bejárni
    let mut mappak = if gyoker.as_os_str().is_empty() {
        Vec::new()
    } else {
        pr_scan::fa_beolvas_kizarasokkal(gyoker, &kizart)
    };
    let mut gyokerek = HashSet::new();
    for ut in figyelt {
        let ut = Path::new(ut);
        if gyoker_alatt(ut, gyoker) || !ut.is_dir() {
            continue;
        }
        let normal = std::fs::canonicalize(ut).unwrap_or_else(|_| ut.to_path_buf());
        if gyokerek.insert(normal.clone()) {
            mappak.extend(pr_scan::fa_beolvas_kizarasokkal(&normal, &kizart));
        }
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
        let valtozott = mappafigyelo_lepes(&gyoker, &gyorstar, &mut elozo, &mut ismert, &ki)?;
        let lista = albumok
            .as_mut()
            .and_then(|forras| forras.frissites(&elozo, valtozott));
        if let Some(lista) = lista {
            ki.send(Eredmeny::AlbumAdat(lista, None)).ok()?;
        }
        Some(valtozott)
    })
}

fn mappafigyelo_lepes(
    gyoker: &Path,
    gyorstar: &Path,
    elozo: &mut Vec<Mappa>,
    ismert: &mut HashSet<PathBuf>,
    ki: &Sender<Eredmeny>,
) -> Option<bool> {
    let mut gyokerek = vec![gyoker.to_path_buf()];
    gyokerek.retain(|ut| !ut.as_os_str().is_empty());
    for ut in beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker) {
        let ut = PathBuf::from(ut);
        if !gyoker_alatt(&ut, gyoker) && ut.is_dir() && !gyokerek.iter().any(|regi| regi == &ut) {
            gyokerek.push(ut);
        }
    }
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
    let valtozasok = pr_scan::kulonbseg(elozo, &mappak);
    if valtozasok.ures() {
        return Some(false);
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
    ki.send(Eredmeny::Valtozasok { valtozasok, mappak }).ok()?;
    *elozo = kovetkezo;
    Some(true)
}
