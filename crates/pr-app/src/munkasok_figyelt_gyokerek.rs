//! A képtáron kívüli, mentett figyelt mappák induló olvasása és figyelése.

use super::*;

pub(crate) fn fa_beolvas_figyelt_gyokerekkel(gyoker: &Path, figyelt: &[String]) -> Vec<Mappa> {
    let mut mappak = konyvtar::fa_beolvas(gyoker);
    let mut gyokerek = HashSet::new();
    for ut in figyelt {
        let ut = Path::new(ut);
        if ut.starts_with(gyoker) || !ut.is_dir() {
            continue;
        }
        let normal = std::fs::canonicalize(ut).unwrap_or_else(|_| ut.to_path_buf());
        if gyokerek.insert(normal.clone()) {
            mappak.extend(konyvtar::fa_beolvas(&normal));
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
    for ut in beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, gyoker) {
        let ut = PathBuf::from(ut);
        if !ut.starts_with(gyoker) && ut.is_dir() && !gyokerek.iter().any(|regi| regi == &ut) {
            gyokerek.push(ut);
        }
    }
    let mut bejaras = Bejaras::default();
    for ut in &gyokerek {
        let resz = pr_scan::fa_beolvas_hibaval(ut);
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
