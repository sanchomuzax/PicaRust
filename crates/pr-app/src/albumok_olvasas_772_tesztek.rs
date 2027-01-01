//! Átmeneti indexmegnyitási hiba nem tünteti el az albumkártyák dátumát (#772). Az albumok
//! rögzített Időrend-dátuma és a képek ideje csak az indexben él: nélkülük a kártya a lista
//! végére kerül.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::megnyitas::{teszt_megnyitasi_hibak, teszt_megnyitasi_hibak_maradek};
use super::AlbumForras;
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};

struct Gyoker(PathBuf);

static GYOKER_SORSZAM: AtomicU64 = AtomicU64::new(0);

impl Gyoker {
    fn uj() -> Result<Self, String> {
        let sorszam = GYOKER_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-772-{}-{sorszam}", std::process::id()));
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }

    /// Kétképes mappa, mindkét kép a „Nyári album” tagja.
    fn mappa(&self) -> Result<Mappa, String> {
        let ut = self.0.join("kepek");
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            ut.join(".picasa.ini"),
            "[.album:nyar]\nname=Nyári album\ntoken=nyar\n\
             [a.jpg]\nalbums=nyar\n[b.jpg]\nalbums=nyar\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        let mut fotok = Vec::new();
        for nev in ["a.jpg", "b.jpg"] {
            let kep = ut.join(nev);
            std::fs::write(&kep, b"tesztkep").map_err(|hiba| hiba.to_string())?;
            fotok.push(Foto {
                ut: kep,
                meret: 8,
                mtime_ns: 1_700_000_000_000_000_000,
            });
        }
        Ok(Mappa {
            ut,
            nev: "kepek".to_owned(),
            fotok,
        })
    }
}

impl Drop for Gyoker {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn egyszeri_megnyitasi_hiba_utan_az_album_datuma_megmarad_772() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa()?];
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));

    teszt_megnyitasi_hibak(1);
    let (_, lista, _) = forras.olvas(&mappak);

    assert!(
        forras.utolso_index_frissult(),
        "egyetlen hiba után az index nélküli tartalék jött"
    );
    assert!(
        lista.albumdatum("nyar").is_some(),
        "az album dátum nélkül maradt"
    );
    Ok(())
}

#[test]
fn tartos_megnyitasi_hibanal_az_ujraprobalas_korlatos_772() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa()?];
    let mut forras = AlbumForras::uj(&gyoker.0.join("gyorstar"));

    teszt_megnyitasi_hibak(u32::MAX);
    forras.olvas(&mappak);
    let probak = u32::MAX - teszt_megnyitasi_hibak_maradek();
    teszt_megnyitasi_hibak(0);

    assert!(!forras.utolso_index_frissult());
    assert!(
        (2..=5).contains(&probak),
        "egy beolvasás {probak} megnyitást próbált"
    );
    Ok(())
}

#[test]
fn tartos_hibanal_a_tartaleklista_megtartja_az_elozo_datumokat_772() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mut mappak = [gyoker.mappa()?];
    let gyorstar = gyoker.0.join("gyorstar");
    let index_ut = gyorstar.join(INDEX_FAJL);
    let mut forras = AlbumForras::uj(&gyorstar);
    let (_, jo, _) = forras.olvas(&mappak);
    let megmarado = mappak[0].fotok[0].ut.clone();
    let torolt = mappak[0].fotok[1].ut.clone();
    assert!(jo.albumdatum("nyar").is_some());
    assert!(jo.ido(&megmarado).is_some());

    // az index tartósan nem nyitható meg, közben az egyik kép eltűnik
    std::fs::rename(&index_ut, gyorstar.join("index.sqlite.bak"))
        .map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_file(&torolt).map_err(|hiba| hiba.to_string())?;
    mappak[0].fotok.pop();

    assert!(forras.frissites(&mappak, true).is_none());
    assert!(forras.frissites(&mappak, false).is_none());
    let tartalek = forras
        .frissites(&mappak, false)
        .ok_or("a harmadik hiba után nem jött tartaléklista")?;

    assert!(!forras.utolso_index_frissult());
    assert_eq!(tartalek.albumdatum("nyar"), jo.albumdatum("nyar"));
    assert_eq!(tartalek.ido(&megmarado), jo.ido(&megmarado));
    assert_eq!(tartalek.helyi_eltolas_mp(), jo.helyi_eltolas_mp());
    assert!(
        tartalek.ido(&torolt).is_none(),
        "a törölt kép ideje nyújtaná az Időrend dátumsávját"
    );
    Ok(())
}

#[test]
fn a_frissites_mappasorai_ujabb_lekerdezes_nelkul_atvehetok_1112() -> Result<(), String> {
    let gyoker = Gyoker::uj()?;
    let mappak = [gyoker.mappa()?];
    let gyorstar = gyoker.0.join("gyorstar");
    let mut forras = AlbumForras::uj(&gyorstar);
    forras.olvas(&mappak);
    assert!(
        forras.frissites(&mappak, true).is_some(),
        "a frissítés nem adott listát"
    );

    // az index eltűnése után is megvannak a frissítés közben lekérdezett sorok: az átvétel
    // nem nyitja meg és nem kérdezi végig újra az indexet
    std::fs::remove_file(gyorstar.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    let sorok = forras
        .utolso_mappa_sorok()
        .ok_or("a frissítés mappasorai hiányoznak")?;
    assert_eq!(sorok.len(), 1);
    assert_eq!(sorok[0].ut, mappak[0].ut.display().to_string());
    assert!(sorok[0].datum.is_some(), "a mappa dátuma hiányzik");
    assert!(forras.utolso_index_frissult());
    Ok(())
}
