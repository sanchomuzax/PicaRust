//! Mi kerülhet ki a függő olvasott mappák fájljából az indexolvasás után (#664). A lemezt is
//! nézi, ezért csak háttérszálon hívható.

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use pr_index::{Hiba, Index};

use crate::munkasok::{figyelt_gyokerek, Mappa};
use crate::naplo;
use crate::olvasatlan_torles::FuggobenOlvasott;

#[cfg(test)]
std::thread_local! {
    static TESZT_KEPEK_HIBA: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// A próba a megadott mappa indexbeli képeinek olvasását egyszer meghiúsítja.
#[cfg(test)]
pub(super) fn teszt_kepek_hiba_egyszer(mappa: &std::path::Path) {
    TESZT_KEPEK_HIBA.with(|hiba| hiba.replace(Some(mappa.to_path_buf())));
}

/// A függő tételek takarításához szükséges bejárási és láthatósági adatok.
pub(super) struct SzabalyKontextus<'a> {
    mappak_utak: HashSet<&'a Path>,
    befoglalo_gyokerek: Vec<PathBuf>,
    lathatosag: pr_scan::Lathatosag,
    nev_szuro: pr_scan::NevSzuro,
}

impl<'a> SzabalyKontextus<'a> {
    pub(super) fn uj(
        index_ut: &Path,
        gyoker: Option<&Path>,
        csak_gyoker: bool,
        mappak: &'a [Mappa],
    ) -> Self {
        let gyorstar = index_ut.parent().unwrap_or_else(|| Path::new(""));
        let scanlista = crate::beallitas_tar::scanlista_beolvas(gyorstar);
        let figyelt = if csak_gyoker {
            Vec::new()
        } else {
            gyoker.map_or_else(
                || crate::beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, Path::new("")),
                |g| crate::beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, g),
            )
        };
        let befoglalo_szoveg = match gyoker {
            Some(g) if csak_gyoker => vec![figyelt_gyokerek::feloldott_gyoker(g)
                .to_string_lossy()
                .into_owned()],
            Some(g) => figyelt_gyokerek::befoglalo_gyokerek(g, &figyelt, &scanlista),
            None => figyelt_gyokerek::befoglalo_gyokerek(Path::new(""), &figyelt, &scanlista),
        };
        let kizart_szoveg = figyelt_gyokerek::feloldott_kizarasok(
            &figyelt_gyokerek::kizart_a_sajat_adatmappaval(&scanlista.excluded, gyorstar),
        );
        let lathatosag = figyelt_gyokerek::lathatosag(&befoglalo_szoveg, &kizart_szoveg);
        // a függő fájl közös: a parancssori gyökérrel indított program a többi figyelt gyökér
        // sorait is látja, ezért azok is védettek
        let befoglalo_gyokerek = befoglalo_szoveg
            .into_iter()
            .chain(crate::beallitas_tar::figyelt_gyokerek_beolvas(
                gyorstar,
                Path::new(""),
            ))
            .filter(|gyoker| !gyoker.is_empty())
            .map(|gyoker| feloldott_utvonal_mely(Path::new(&gyoker)))
            .collect();
        let mappak_utak = mappak.iter().map(|m| m.ut.as_path()).collect();
        Self {
            mappak_utak,
            befoglalo_gyokerek,
            lathatosag,
            nev_szuro: pr_scan::NevSzuro::alapertelmezett(),
        }
    }

    fn kizart_e(&self, mappa: &Path) -> bool {
        if self.mappak_utak.contains(mappa) {
            return false;
        }
        let feloldott = feloldott_utvonal_mely(mappa);
        !self.lathatosag.latszik(&feloldott)
            || self.nev_szuro.utvonal_kizart(mappa)
            || self.gyoker_alatt_nevszurt(&feloldott)
    }

    /// A névszűrő a legmélyebb befoglaló gyökértől lefelé számít: a külön figyelt mappát a
    /// bejárás akkor is felveszi, ha egy tágabb gyökér alatt `temp` vagy hasonló nevű ős alatt ül.
    fn gyoker_alatt_nevszurt(&self, feloldott: &Path) -> bool {
        self.befoglalo_gyokerek
            .iter()
            .filter_map(|gyoker| feloldott.strip_prefix(gyoker).ok())
            .min_by_key(|relativ| relativ.components().count())
            .is_some_and(|relativ| {
                relativ.components().any(|resz| {
                    let nev = resz.as_os_str().to_string_lossy();
                    nev.starts_with('.') || self.nev_szuro.konyvtar_kizart(&nev)
                })
            })
    }

    fn gyoker_ut(&self, feloldott: &Path) -> bool {
        self.befoglalo_gyokerek.iter().any(|g| g == feloldott)
    }

    fn gyoker_alatt_vagy_azonos(&self, feloldott: &Path) -> bool {
        self.befoglalo_gyokerek
            .iter()
            .any(|g| feloldott.starts_with(g))
    }

    /// Üres figyelt gyökér: a lecsatolt tároló csatolási pontja is így marad vissza, ezért a
    /// PicasaPy (`_gyoker_baja`) sem veszi bizonyítéknak arra, hogy a képek eltűntek.
    fn ures_gyoker(&self, mappa: &Path) -> bool {
        ures_mappa(mappa) && self.gyoker_ut(&feloldott_utvonal_mely(mappa))
    }

    /// Igaz, ha a hiányzó mappa szülője - vagy egy ismert gyökér alatti, nem üres őse - elérhető,
    /// és nem leválasztott csatolási pont. Ha egy figyelt gyökér hiányzik vagy üres, a sor marad.
    fn szulo_elerheto(&self, mappa: &Path) -> bool {
        if self.gyoker_ut(&feloldott_utvonal_mely(mappa)) {
            return false;
        }
        let Some(szulo) = mappa.parent() else {
            return false;
        };
        match std::fs::read_dir(szulo) {
            Ok(_) => {
                return !pr_scan::levalasztottnak_latszik(szulo) && !self.ures_gyoker(szulo);
            }
            Err(hiba) if hiba.kind() == ErrorKind::NotFound => {}
            Err(_) => return false,
        }
        if self.gyoker_ut(&feloldott_utvonal_mely(szulo)) {
            return false;
        }
        for os in szulo.ancestors().skip(1) {
            let feloldott_os = feloldott_utvonal_mely(os);
            match std::fs::read_dir(os) {
                Ok(_) => {
                    return !pr_scan::levalasztottnak_latszik(os)
                        && !ures_mappa(os)
                        && self.gyoker_alatt_vagy_azonos(&feloldott_os);
                }
                Err(hiba) if hiba.kind() == ErrorKind::NotFound => {
                    if self.gyoker_ut(&feloldott_os) {
                        return false;
                    }
                }
                Err(_) => return false,
            }
        }
        false
    }
}

fn ures_mappa(mappa: &Path) -> bool {
    std::fs::read_dir(mappa).is_ok_and(|mut tartalom| tartalom.next().is_none())
}

/// A még nem létező út is feloldható: a legmélyebb létező őse szerint, relatív útnál is
/// abszolút alakban, hogy a gyökerekkel összevethető legyen.
fn feloldott_utvonal_mely(ut: &Path) -> PathBuf {
    if ut.is_relative() {
        return match std::path::absolute(ut) {
            Ok(teljes) => feloldott_utvonal_mely(&teljes),
            Err(_) => ut.to_path_buf(),
        };
    }
    if ut.exists() {
        return figyelt_gyokerek::feloldott_utvonal(ut);
    }
    match (ut.parent(), ut.file_name()) {
        (Some(szulo), Some(nev)) => feloldott_utvonal_mely(szulo).join(nev),
        _ => ut.to_path_buf(),
    }
}

/// A feldolgozott tételek és az első hiba. Egy mappa sikertelen képolvasása csak azt a mappát
/// hagyja ki; a hibát a hívó a többi takarítása után adja vissza.
pub(super) fn feldolgozott_tetelek<'a>(
    index: &Index,
    tetelek: impl Iterator<Item = &'a FuggobenOlvasott>,
    ujabb_mappak: &HashSet<PathBuf>,
    kontextus: &SzabalyKontextus<'_>,
) -> (Vec<FuggobenOlvasott>, Option<Hiba>) {
    let mut feldolgozott = Vec::new();
    let mut elso_hiba = None;
    for tetel in tetelek {
        match feldolgozott_tetel(index, tetel, ujabb_mappak.contains(&tetel.mappa), kontextus) {
            Ok(tetel) => feldolgozott.push(tetel),
            Err(hiba) => {
                naplo(&format!(
                    "a függő olvasott mappa képeinek olvasása nem sikerült: {hiba}"
                ));
                elso_hiba.get_or_insert(hiba);
            }
        }
    }
    (feldolgozott, elso_hiba)
}

/// A feldolgozott tétel: a függő fájlból az indexben már meglévő, a kizárt mappákhoz tartozó
/// és a lemezről eltűnt kép kerülhet ki.
fn feldolgozott_tetel(
    index: &Index,
    tetel: &FuggobenOlvasott,
    ujabb_kep: bool,
    kontextus: &SzabalyKontextus<'_>,
) -> Result<FuggobenOlvasott, Hiba> {
    #[cfg(test)]
    if TESZT_KEPEK_HIBA.with(|hiba| {
        hiba.borrow_mut()
            .take_if(|mappa| *mappa == tetel.mappa)
            .is_some()
    }) {
        return Err(Hiba::Lekerdezes("szimulált képolvasási hiba".to_owned()));
    }
    let mut elintezett: HashSet<PathBuf> = index
        .kepek(&tetel.mappa)?
        .into_iter()
        .map(|kep| kep.ut)
        .collect();
    if kontextus.kizart_e(&tetel.mappa) {
        elintezett.extend(tetel.kepek.iter().cloned());
    } else {
        elintezett.extend(eltunt_kepek(tetel, kontextus));
    }
    Ok(FuggobenOlvasott {
        ujabb_kep: tetel.ujabb_kep || ujabb_kep,
        ..tetel.csak_ezekkel(&elintezett)
    })
}

/// A tétel biztosan eltűnt képei. Az olvasási hiba, az üres figyelt gyökér és a csatolási
/// határon ülő, üresen maradt csatolási pont (`levalasztottnak_latszik`) nem hiány. Ismert
/// korlát, mint a PicasaPy-ban: a figyelt gyökér alá csatolt, lecsatolás után a szülővel azonos
/// eszközön ülő megosztás egyszerűen üres mappának számít.
fn eltunt_kepek(tetel: &FuggobenOlvasott, kontextus: &SzabalyKontextus<'_>) -> Vec<PathBuf> {
    if pr_scan::levalasztottnak_latszik(&tetel.mappa) || kontextus.ures_gyoker(&tetel.mappa) {
        return Vec::new();
    }
    match std::fs::read_dir(&tetel.mappa) {
        Ok(_) => tetel
            .kepek
            .iter()
            .filter(|kep| nem_talalhato(kep))
            .cloned()
            .collect(),
        Err(hiba)
            if hiba.kind() == ErrorKind::NotFound && kontextus.szulo_elerheto(&tetel.mappa) =>
        {
            tetel.kepek.clone()
        }
        Err(_) => Vec::new(),
    }
}

fn nem_talalhato(kep: &Path) -> bool {
    std::fs::symlink_metadata(kep).is_err_and(|hiba| hiba.kind() == ErrorKind::NotFound)
}
