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
    uj_kepek: Vec<PathBuf>,
}

/// Az albumlista háttérbeli forrása.
pub(crate) struct AlbumForras {
    index_ut: PathBuf,
    inik: Ujjlenyomat,
    csillagos: HashSet<PathBuf>,
    indulo_uj_kepek: Vec<PathBuf>,
    fuggoben: bool,
    sikertelen: u8,
}

impl AlbumForras {
    pub(crate) fn uj(gyorstar: &Path) -> Self {
        Self {
            index_ut: gyorstar.join(INDEX_FAJL),
            inik: Ujjlenyomat::new(),
            csillagos: HashSet::new(),
            indulo_uj_kepek: Vec::new(),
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
            uj_kepek,
        } = self.indexbol(mappak, true).unwrap_or_else(|hiba| {
            naplo(&format!("index-frissitesi hiba, visszaeses: {hiba}"));
            let (lista, csillagos) = index_nelkul(mappak);
            IndexEredmeny {
                sorok: oldalsav::rendezesi_sorok_mappakbol(mappak),
                lista,
                csillagos,
                uj_kepek: Vec::new(),
            }
        });
        self.csillagos = csillagos.clone();
        self.indulo_uj_kepek = uj_kepek;
        (sorok, lista, csillagos)
    }

    pub(crate) fn indulo_uj_kepek(&self) -> &[PathBuf] {
        &self.indulo_uj_kepek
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
            }) => (lista, csillagos),
            Err(hiba) => {
                naplo(&format!("album-frissitesi hiba: {hiba}"));
                self.sikertelen += 1;
                if self.sikertelen < INDEX_PROBAK {
                    return None;
                }
                index_nelkul(mappak)
            }
        };
        self.fuggoben = false;
        self.sikertelen = 0;
        self.csillagos = csillagos;
        Some(lista)
    }

    pub(crate) fn csillagos_kepek(&self) -> HashSet<PathBuf> {
        self.csillagos.clone()
    }

    fn indexbol(&self, mappak: &[Mappa], indulo: bool) -> Result<IndexEredmeny, Hiba> {
        // az őr az index lezárása után enged tovább
        let _sor = index_sor::sorra_var();
        let mut index = Index::megnyit(&self.index_ut)?;
        let regi_kepek = if indulo {
            let mut regi_kepek = HashSet::new();
            for mappa in index.mappak()? {
                regi_kepek.extend(index.kepek(&mappa.ut)?.into_iter().map(|kep| kep.ut));
            }
            regi_kepek
        } else {
            HashSet::new()
        };
        index.frissit(mappak)?;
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
        let uj_kepek = if indulo {
            mappak
                .iter()
                .flat_map(|mappa| &mappa.fotok)
                .filter(|foto| !regi_kepek.contains(&foto.ut))
                .map(|foto| foto.ut.clone())
                .collect()
        } else {
            Vec::new()
        };
        let (adatok, index_sorrend) = index.album_mappa_adatok_es_index_sorrend(mappak)?;
        let csillagos = index.csillagos_kepek()?.into_iter().collect();
        let idok = index.idorend_idok()?;
        let albumdatumok = index.idorend_albumdatumok()?;
        let rejtett_mappa_kepek = mappak
            .iter()
            .filter(|mappa| rejtett_mappak.contains(&mappa.ut))
            .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
            .collect();
        let lista = albumlista_beolvas(mappak, Some(&adatok), Some(&index_sorrend), most_ns())
            .idokkal(idok.kepek, idok.helyi_eltolas_mp)
            .albumdatumokkal(albumdatumok)
            .rejtett_mappakkal(rejtett_mappak, rejtett_mappa_kepek);
        Ok(IndexEredmeny {
            sorok,
            lista,
            csillagos,
            uj_kepek,
        })
    }
}

/// A már felépített indexből ismét lekéri a rejtett mappákat. Háttérszálon hívandó.
pub(crate) fn rejtett_mappak_ujraolvasasa(gyorstar: &Path) -> Result<HashSet<PathBuf>, String> {
    let _sor = index_sor::sorra_var();
    let index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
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

/// A rejtett képek és mappák útvonalait az indexből ismét lekéri.
pub(crate) fn rejtett_adatok_ujraolvasasa(
    gyorstar: &Path,
) -> Result<(HashSet<PathBuf>, HashSet<PathBuf>), String> {
    let mappak = rejtett_mappak_ujraolvasasa(gyorstar)?;
    let _sor = index_sor::sorra_var();
    let index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    let mut kepek = HashSet::new();
    for mappa in index.mappak().map_err(|hiba| hiba.to_string())? {
        for kep in index
            .kepek_bongeszeshez(&mappa.ut)
            .map_err(|hiba| hiba.to_string())?
        {
            if kep.rejtett || mappak.contains(&mappa.ut) {
                kepek.insert(kep.ut);
            }
        }
    }
    Ok((mappak, kepek))
}

fn index_nelkul(mappak: &[Mappa]) -> (AlbumLista, HashSet<PathBuf>) {
    let adatok = album_mappa_adatok_mappakbol(mappak);
    let csillagos = adatok
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| foto.csillagos)
        .map(|foto| foto.ut.clone())
        .collect();
    (
        albumlista_beolvas(mappak, Some(&adatok), None, most_ns()),
        csillagos,
    )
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
