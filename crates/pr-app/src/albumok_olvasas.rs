//! Az Albumok szakasz adatainak háttérszálas beolvasása az indexből és a `.picasa.ini`-ből.
//!
//! Az [`AlbumForras`] az induló beolvasás után a mappafigyelő szálára kerül, és akkor ad új
//! listát, ha a képek vagy az ini-fájlok változtak.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_index::{
    album_mappa_adatok_mappakbol, mappa_rendezes::MappaRendezesiSor, Hiba, Index,
    IndexAlbumMappaAdat,
};

use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::munkasok::{Mappa, INDEX_FAJL};
use crate::{index_sor, naplo, oldalsav};

/// A mappák ini-fájljai a bejárás szerint (`pr_scan`, `pr_index`).
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];
/// Ennyi egymás utáni indexhiba után a lista index nélkül, az ini-kből készül el. A programon
/// belül az index a közös soron megy (`index_sor`), a zárat csak másik program foghatja, és az
/// átmeneti.
const INDEX_PROBAK: u8 = 3;

/// Az ini-fájlok módosítási ideje és mérete.
type Ujjlenyomat = BTreeMap<PathBuf, (i128, u64)>;

struct IndexEredmeny {
    sorok: Vec<MappaRendezesiSor>,
    lista: AlbumLista,
    csillagos: HashSet<PathBuf>,
    /// Az indexben olvasatlanra jelölt mappák, az induló frissítés után olvasva.
    olvasatlan: HashSet<PathBuf>,
}

/// Az albumlista háttérbeli forrása.
pub(crate) struct AlbumForras {
    index_ut: PathBuf,
    inik: Ujjlenyomat,
    csillagos: HashSet<PathBuf>,
    rejtett_mappak: HashSet<PathBuf>,
    indulo_olvasatlan: HashSet<PathBuf>,
    fuggoben: bool,
    sikertelen: u8,
}

impl AlbumForras {
    pub(crate) fn uj(gyorstar: &Path) -> Self {
        Self {
            index_ut: gyorstar.join(INDEX_FAJL),
            inik: Ujjlenyomat::new(),
            csillagos: HashSet::new(),
            rejtett_mappak: HashSet::new(),
            indulo_olvasatlan: HashSet::new(),
            fuggoben: false,
            sikertelen: 0,
        }
    }

    /// Az induló beolvasás: rendezési sorok, albumlista és a csillagos képek útvonalai.
    pub(crate) fn olvas(
        &mut self,
        mappak: &[Mappa],
    ) -> (Vec<MappaRendezesiSor>, AlbumLista, HashSet<PathBuf>) {
        // az ujjlenyomat az olvasás előtt készül, így a közben történt írás nem vész el
        self.inik = ini_ujjlenyomat(mappak, &self.inik);
        let IndexEredmeny {
            sorok,
            lista,
            csillagos,
            olvasatlan,
        } = self.indexbol(mappak, true).unwrap_or_else(|hiba| {
            naplo(&format!("index-frissitesi hiba, visszaeses: {hiba}"));
            let (lista, csillagos) = index_nelkul(mappak);
            IndexEredmeny {
                sorok: oldalsav::rendezesi_sorok_mappakbol(mappak),
                lista,
                csillagos,
                olvasatlan: HashSet::new(),
            }
        });
        self.csillagos = csillagos.clone();
        self.rejtett_mappak = lista.rejtett_mappak().clone();
        self.indulo_olvasatlan = olvasatlan;
        (sorok, lista, csillagos)
    }

    /// Az induláskor olvasatlan mappák: a tárolt jelölés, az induló frissítés (új képek) után.
    pub(crate) fn indulo_olvasatlan(&self) -> &HashSet<PathBuf> {
        &self.indulo_olvasatlan
    }

    /// Új albumlista, ha a képek vagy az ini-fájlok változtak az előző olvasás óta.
    pub(crate) fn frissites(
        &mut self,
        mappak: &[Mappa],
        kepek_valtoztak: bool,
    ) -> Option<AlbumLista> {
        let inik = ini_ujjlenyomat(mappak, &self.inik);
        self.fuggoben |= kepek_valtoztak || inik != self.inik;
        self.inik = inik;
        if !self.fuggoben {
            return None;
        }
        let (lista, csillagos) = match self.indexbol(mappak, false) {
            Ok(IndexEredmeny {
                lista, csillagos, ..
            }) => {
                self.rejtett_mappak = lista.rejtett_mappak().clone();
                (lista, csillagos)
            }
            Err(hiba) => {
                naplo(&format!("album-frissitesi hiba: {hiba}"));
                self.sikertelen += 1;
                if self.sikertelen < INDEX_PROBAK {
                    return None;
                }
                let jelenlegi: HashSet<PathBuf> =
                    mappak.iter().map(|mappa| mappa.ut.clone()).collect();
                let mut rejtett = rejtett_mappak_az_ini_bol(mappak);
                rejtett.extend(self.rejtett_mappak.intersection(&jelenlegi).cloned());
                index_nelkul_mappakkal(mappak, rejtett)
            }
        };
        self.fuggoben = false;
        self.sikertelen = 0;
        self.csillagos = csillagos;
        self.rejtett_mappak = lista.rejtett_mappak().clone();
        Some(lista)
    }

    pub(crate) fn csillagos_kepek(&self) -> HashSet<PathBuf> {
        self.csillagos.clone()
    }

    fn indexbol(&self, mappak: &[Mappa], indulo: bool) -> Result<IndexEredmeny, Hiba> {
        // az őr az index lezárása után enged tovább
        let _sor = index_sor::sorra_var();
        let mut index = Index::megnyit(&self.index_ut)?;
        index.frissit(mappak)?;
        // a jelölést a frissítés írja (új kép), ezért csak utána olvasható; a keresőszál is
        // frissít, így a jelölés az indexben él, nem az induló összevetésben
        let olvasatlan = if indulo {
            index.olvasatlan_mappak()?
        } else {
            HashSet::new()
        };
        let sorok = index.mappa_rendezesi_sorok(true)?;
        let lathato_mappak: HashSet<PathBuf> = index
            .mappa_rendezesi_sorok(false)?
            .into_iter()
            .map(|sor| PathBuf::from(sor.ut))
            .collect();
        let rejtett_mappak: HashSet<PathBuf> = sorok
            .iter()
            .map(|sor| PathBuf::from(&sor.ut))
            .filter(|ut| !lathato_mappak.contains(ut))
            .collect();
        let (adatok, index_sorrend) = index.album_mappa_adatok_es_index_sorrend(mappak)?;
        let csillagos = index.csillagos_kepek()?.into_iter().collect();
        let idok = index.idorend_idok()?;
        let albumdatumok = index.idorend_albumdatumok()?;
        let rejtett_mappa_kepek = mappak
            .iter()
            .filter(|mappa| rejtett_mappak.contains(&mappa.ut))
            .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
            .collect();
        let mut sajat_rejtettek = HashSet::new();
        for mappa in &rejtett_mappak {
            let kepek = index.kepek_bongeszeshez(mappa)?;
            sajat_rejtettek.extend(kepek.into_iter().filter(|kep| kep.rejtett).map(|k| k.ut));
        }
        let lista = albumlista_beolvas(mappak, Some(&adatok), Some(&index_sorrend), most_ns())
            .idokkal(idok.kepek, idok.helyi_eltolas_mp)
            .albumdatumokkal(albumdatumok)
            .rejtett_mappakkal(rejtett_mappak, rejtett_mappa_kepek)
            .sajat_rejtettekkel(sajat_rejtettek);
        Ok(IndexEredmeny {
            sorok,
            lista,
            csillagos,
            olvasatlan,
        })
    }
}

/// A már felépített indexből ismét lekéri a rejtett mappákat. Háttérszálon hívandó.
pub(crate) fn rejtett_mappak_ujraolvasasa(gyorstar: &Path) -> Result<HashSet<PathBuf>, String> {
    let _sor = index_sor::sorra_var();
    let index_ut = gyorstar.join(INDEX_FAJL);
    // a megnyitás üres indexet hozna létre, és attól minden rejtett kép láthatóvá válna
    if !index_ut.is_file() {
        return Err(format!("nincs index: {}", index_ut.display()));
    }
    let index = Index::megnyit(&index_ut).map_err(|hiba| hiba.to_string())?;
    let minden = index
        .mappa_rendezesi_sorok(true)
        .map_err(|hiba| hiba.to_string())?;
    let lathato: HashSet<PathBuf> = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .collect();
    Ok(minden
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .filter(|ut| !lathato.contains(ut))
        .collect())
}

/// Az indexből újraolvasott rejtett mappák és képek.
#[derive(Debug, Default)]
pub struct RejtettAdatok {
    pub mappak: HashSet<PathBuf>,
    /// Minden rejtett kép, a rejtett mappáké is.
    pub kepek: HashSet<PathBuf>,
    /// Közülük a saját `hidden` jelzőjükkel rejtettek.
    pub sajat: HashSet<PathBuf>,
}

/// A rejtett képek és mappák útvonalait az indexből és a lemezen lévő `.picasa.ini`-kből kéri le.
pub(crate) fn rejtett_adatok_ujraolvasasa(gyorstar: &Path) -> Result<RejtettAdatok, String> {
    rejtett_adatok_ujraolvasasa_mappakkal(gyorstar, &[])
}

/// Mint az előző, de sikertelen vagy elavult index mellett a memóriában lévő könyvtár
/// mappáinak `.picasa.ini`-fájljait is figyelembe veszi (#539).
pub(crate) fn rejtett_adatok_ujraolvasasa_mappakkal(
    gyorstar: &Path,
    konyvtar: &[Mappa],
) -> Result<RejtettAdatok, String> {
    use std::collections::{BTreeSet, HashMap};

    let index_ut = gyorstar.join(INDEX_FAJL);
    let (index_mappak, index_kepek, index_hiba) = match rejtett_adatok_indexbol(&index_ut) {
        Ok((mappak, kepek)) => (mappak, kepek, None),
        Err(hiba) => (HashSet::new(), HashMap::new(), Some(hiba)),
    };
    if let Some(hiba) = index_hiba {
        if konyvtar.is_empty() {
            return Err(hiba);
        }
    }

    let mut mappa_kepek: HashMap<PathBuf, Vec<(PathBuf, bool)>> = HashMap::new();
    for (mappa_ut, kepek) in &index_kepek {
        mappa_kepek.insert(mappa_ut.clone(), kepek.clone());
    }
    for mappa in konyvtar {
        let bejegyzes = mappa_kepek.entry(mappa.ut.clone()).or_default();
        let meglevo: HashSet<PathBuf> = bejegyzes.iter().map(|(ut, _)| ut.clone()).collect();
        for foto in &mappa.fotok {
            if !meglevo.contains(&foto.ut) {
                bejegyzes.push((foto.ut.clone(), false));
            }
        }
    }
    let osszes_mappa: BTreeSet<PathBuf> = mappa_kepek
        .keys()
        .cloned()
        .chain(index_mappak.iter().cloned())
        .collect();

    let mut mappak = HashSet::new();
    let mut kepek = HashSet::new();
    let mut sajat = HashSet::new();
    for mappa_ut in osszes_mappa {
        let ini_doc = if mappa_ut.is_dir() {
            ini_dokumentum(&mappa_ut)
        } else {
            None
        };
        let mappa_rejtett = match ini_doc.as_ref() {
            Some(doc) => doc_rejtett_mappa(doc),
            None => index_mappak.contains(&mappa_ut),
        };
        if mappa_rejtett {
            mappak.insert(mappa_ut.clone());
        }
        if let Some(lista) = mappa_kepek.get(&mappa_ut) {
            for (kep_ut, index_rejtett) in lista {
                let sajat_rejtett = match ini_doc.as_ref() {
                    Some(doc) => kep_ut
                        .file_name()
                        .map(|nev| {
                            pr_ini::mezok::photo_fields(doc, &nev.to_string_lossy()).hidden
                        })
                        .unwrap_or(*index_rejtett),
                    None => *index_rejtett,
                };
                if sajat_rejtett {
                    sajat.insert(kep_ut.clone());
                }
                if sajat_rejtett || mappa_rejtett {
                    kepek.insert(kep_ut.clone());
                }
            }
        }
    }
    Ok(RejtettAdatok {
        mappak,
        kepek,
        sajat,
    })
}

type IndexMappaKepek = std::collections::HashMap<PathBuf, Vec<(PathBuf, bool)>>;

fn rejtett_adatok_indexbol(
    index_ut: &Path,
) -> Result<(HashSet<PathBuf>, IndexMappaKepek), String> {
    let _sor = index_sor::sorra_var();
    if !index_ut.is_file() {
        return Err(format!("nincs index: {}", index_ut.display()));
    }
    let index = Index::megnyit(index_ut).map_err(|hiba| hiba.to_string())?;
    let minden = index
        .mappa_rendezesi_sorok(true)
        .map_err(|hiba| hiba.to_string())?;
    let lathato: HashSet<PathBuf> = index
        .mappa_rendezesi_sorok(false)
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .collect();
    let rejtett_mappak: HashSet<PathBuf> = minden
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .filter(|ut| !lathato.contains(ut))
        .collect();
    let mut kepek_mappankent: IndexMappaKepek = std::collections::HashMap::new();
    for mappa in index.mappak().map_err(|hiba| hiba.to_string())? {
        let sorok = index
            .kepek_bongeszeshez(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?
            .into_iter()
            .map(|kep| (kep.ut, kep.rejtett))
            .collect();
        kepek_mappankent.insert(mappa.ut, sorok);
    }
    Ok((rejtett_mappak, kepek_mappankent))
}

fn index_nelkul(mappak: &[Mappa]) -> (AlbumLista, HashSet<PathBuf>) {
    index_nelkul_mappakkal(mappak, rejtett_mappak_az_ini_bol(mappak))
}

fn index_nelkul_mappakkal(
    mappak: &[Mappa],
    rejtett_mappak: HashSet<PathBuf>,
) -> (AlbumLista, HashSet<PathBuf>) {
    let adatok = album_mappa_adatok_mappakbol(mappak);
    let csillagos = adatok
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| foto.csillagos)
        .map(|foto| foto.ut.clone())
        .collect();
    let rejtett_mappa_kepek = mappak
        .iter()
        .filter(|mappa| rejtett_mappak.contains(&mappa.ut))
        .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
        .collect();
    let lista = albumlista_beolvas(mappak, Some(&adatok), None, most_ns())
        .rejtett_mappakkal(rejtett_mappak, rejtett_mappa_kepek);
    (lista, csillagos)
}

fn rejtett_mappak_az_ini_bol(mappak: &[Mappa]) -> HashSet<PathBuf> {
    mappak
        .iter()
        .filter(|mappa| picasa_ini_rejtett_mappa(&mappa.ut))
        .map(|mappa| mappa.ut.clone())
        .collect()
}

fn ini_dokumentum(mappa: &Path) -> Option<pr_ini::IniDocument> {
    INI_NEVEK
        .iter()
        .map(|nev| mappa.join(nev))
        .find(|ut| ut.is_file())
        .and_then(|ut| std::fs::read(ut).ok())
        .and_then(|bajtok| pr_ini::IniDocument::parse(&bajtok).ok())
}

fn doc_rejtett_mappa(dokumentum: &pr_ini::IniDocument) -> bool {
    dokumentum
        .section("Picasa")
        .and_then(|szakasz| {
            ["P2category", "category"]
                .into_iter()
                .filter_map(|kulcs| szakasz.get(kulcs))
                .map(str::trim)
                .find(|ertek| !ertek.is_empty())
                .map(|ertek| ertek.eq_ignore_ascii_case("Hidden Folders"))
        })
        .unwrap_or(false)
}

fn picasa_ini_rejtett_mappa(mappa: &Path) -> bool {
    ini_dokumentum(mappa)
        .as_ref()
        .is_some_and(doc_rejtett_mappa)
}

fn most_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

fn ini_ujjlenyomat(mappak: &[Mappa], elozo: &Ujjlenyomat) -> Ujjlenyomat {
    let mut uj = Ujjlenyomat::new();
    for mappa in mappak {
        let elerheto = mappa.ut.is_dir();
        for ut in INI_NEVEK.iter().map(|nev| mappa.ut.join(nev)) {
            let adat = if elerheto {
                std::fs::metadata(&ut)
                    .ok()
                    .map(|a| (pr_scan::modositasi_ido_ns(&a), a.len()))
            } else {
                // leválasztott meghajtó: az ini hiánya nem változás
                elozo.get(&ut).copied()
            };
            if let Some(adat) = adat {
                uj.insert(ut, adat);
            }
        }
    }
    uj
}

/// Összeállítja az albumlistát a háttérből kapott indexelt és `.picasa.ini` adatokból.
pub(crate) fn albumlista_beolvas(
    mappak: &[Mappa],
    index_adatok: Option<&[IndexAlbumMappaAdat]>,
    index_sorrend: Option<&[PathBuf]>,
    most_ns: u128,
) -> AlbumLista {
    let tartalek;
    let forras = match index_adatok {
        Some(adatok) => adatok,
        None => {
            tartalek = album_mappa_adatok_mappakbol(mappak);
            &tartalek
        }
    };
    let rejtettek = forras
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| foto.rejtett)
        .map(|foto| foto.ut.clone())
        .collect();
    let atalakitott: Vec<AlbumMappaAdat> = forras
        .iter()
        .map(|mappa| AlbumMappaAdat {
            albumok: mappa
                .albumok
                .iter()
                .map(|a| AlbumDefinicio::uj(&a.token, a.nev.as_deref()))
                .collect(),
            fotok: mappa
                .fotok
                .iter()
                .map(|f| AlbumFotoAdat {
                    ut: f.ut.clone(),
                    modositva_ns: f.modositva_ns,
                    felvetel_mp: f.felvetel_mp,
                    kezi_datum_mp: f.kezi_datum_mp,
                    csillagos: f.csillagos,
                    album_tokenek: f.album_tokenek.clone(),
                    albumorder: f.albumorder.clone(),
                })
                .collect(),
        })
        .collect();
    let lista = match index_sorrend {
        Some(sorrend) => albumlista::osszeallit_index_sorrenddel(&atalakitott, most_ns, sorrend),
        None => albumlista::osszeallit(&atalakitott, most_ns),
    };
    lista.rejtettekkel(rejtettek)
}

#[cfg(test)]
#[path = "albumok_olvasas_tesztek.rs"]
mod tesztek;
