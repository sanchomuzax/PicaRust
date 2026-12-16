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
    indulo_olvasatlan: HashSet<PathBuf>,
    fuggoben: bool,
    sikertelen: u8,
    index_elmaradt: bool,
    utolso_index_frissult: bool,
}

impl AlbumForras {
    pub(crate) fn uj(gyorstar: &Path) -> Self {
        Self {
            index_ut: gyorstar.join(INDEX_FAJL),
            inik: Ujjlenyomat::new(),
            csillagos: HashSet::new(),
            indulo_olvasatlan: HashSet::new(),
            fuggoben: false,
            sikertelen: 0,
            index_elmaradt: false,
            utolso_index_frissult: false,
        }
    }

    /// Az induló beolvasás: rendezési sorok, albumlista és a csillagos képek útvonalai.
    pub(crate) fn olvas(
        &mut self,
        mappak: &[Mappa],
    ) -> (Vec<MappaRendezesiSor>, AlbumLista, HashSet<PathBuf>) {
        // az ujjlenyomat az olvasás előtt készül, így a közben történt írás nem vész el
        self.inik = ini_ujjlenyomat(mappak, &self.inik);
        let (eredmeny, index_frissult) = match self.indexbol(mappak, true) {
            Ok(eredmeny) => (eredmeny, true),
            Err(hiba) => {
                naplo(&format!("index-frissitesi hiba, visszaeses: {hiba}"));
                let (lista, csillagos) = index_nelkul(mappak);
                (
                    IndexEredmeny {
                        sorok: oldalsav::rendezesi_sorok_mappakbol(mappak),
                        lista,
                        csillagos,
                        olvasatlan: HashSet::new(),
                    },
                    false,
                )
            }
        };
        let IndexEredmeny {
            sorok,
            lista,
            csillagos,
            olvasatlan,
        } = eredmeny;
        self.index_elmaradt = !index_frissult;
        self.utolso_index_frissult = index_frissult;
        self.csillagos = csillagos.clone();
        self.indulo_olvasatlan = olvasatlan;
        (sorok, lista, csillagos)
    }

    /// Az induláskor olvasatlan mappák: a tárolt jelölés, az induló frissítés (új képek) után.
    pub(crate) fn indulo_olvasatlan(&self) -> &HashSet<PathBuf> {
        &self.indulo_olvasatlan
    }

    /// Igaz, ha a legutóbbi `frissites` valóban frissítette az indexet (nem tartalék visszaesés).
    pub(crate) fn utolso_index_frissult(&self) -> bool {
        self.utolso_index_frissult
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
        if !self.fuggoben && !self.index_elmaradt {
            return None;
        }
        let (lista, csillagos, index_frissult) = match self.indexbol(mappak, false) {
            Ok(IndexEredmeny {
                lista, csillagos, ..
            }) => (lista, csillagos, true),
            Err(hiba) => {
                naplo(&format!("album-frissitesi hiba: {hiba}"));
                if !self.fuggoben {
                    return None;
                }
                self.sikertelen += 1;
                if self.sikertelen < INDEX_PROBAK {
                    return None;
                }
                let (lista, csillagos) = index_nelkul(mappak);
                (lista, csillagos, false)
            }
        };
        self.fuggoben = false;
        self.sikertelen = 0;
        self.index_elmaradt = !index_frissult;
        self.utolso_index_frissult = index_frissult;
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
        let fuggoben_olvasott = if indulo {
            crate::olvasatlan_torles::fuggoben_olvasott_beolvas(&self.index_ut)
        } else {
            Vec::new()
        };
        let utolag_olvasottra = utolag_olvasottra_mappak(&index, mappak, &fuggoben_olvasott)?;
        index.frissit(mappak)?;
        for mappa in &utolag_olvasottra {
            index.olvasottra_allit(mappa)?;
        }
        if !fuggoben_olvasott.is_empty() {
            crate::olvasatlan_torles::fuggoben_olvasott_torol(&self.index_ut);
        }
        // a jelölést a frissítés írja (új kép), ezért csak utána olvasható; a keresőszál is
        // frissít, így a jelölés az indexben él, nem az induló összevetésben
        let olvasatlan = if indulo {
            index.olvasatlan_mappak()?
        } else {
            HashSet::new()
        };
        let sorok = index.mappa_rendezesi_sorok(false)?;
        let (adatok, index_sorrend) = index.album_mappa_adatok_es_index_sorrend(mappak)?;
        let csillagos = index.csillagos_kepek()?.into_iter().collect();
        let idok = index.idorend_idok()?;
        let albumdatumok = index.idorend_albumdatumok()?;
        let lista = albumlista_beolvas(mappak, Some(&adatok), Some(&index_sorrend), most_ns())
            .idokkal(idok.kepek, idok.helyi_eltolas_mp)
            .albumdatumokkal(albumdatumok);
        Ok(IndexEredmeny {
            sorok,
            lista,
            csillagos,
            olvasatlan,
        })
    }
}

fn utolag_olvasottra_mappak(
    index: &Index,
    mappak: &[Mappa],
    fuggoben_olvasott: &[(PathBuf, Vec<PathBuf>)],
) -> Result<Vec<PathBuf>, Hiba> {
    let mut torlendo = Vec::new();
    for (mappa, megnyitott_kepek) in fuggoben_olvasott {
        let mut ismert: HashSet<PathBuf> =
            index.kepek(mappa)?.into_iter().map(|kep| kep.ut).collect();
        ismert.extend(megnyitott_kepek.iter().cloned());
        let van_ujabb_kep = mappak
            .iter()
            .find(|elem| elem.ut == *mappa)
            .is_some_and(|elem| elem.fotok.iter().any(|foto| !ismert.contains(&foto.ut)));
        if !van_ujabb_kep {
            torlendo.push(mappa.clone());
        }
    }
    Ok(torlendo)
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
