//! A keresés háttérszálának tesztjei (#355) valódi indexszel.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use super::*;
use crate::szurogombok::Gomb;

static SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        let ut = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!(
                "pr-355-szal-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::SeqCst)
            ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Proba {
    kuldo: Sender<KeresoKeres>,
    valaszok: Receiver<Eredmeny>,
    keptar: PathBuf,
    sorszam: u64,
    _mappa: TesztMappa,
}

fn fajlt_ir(ut: &Path, tartalom: &[u8]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    std::fs::write(ut, tartalom).map_err(|h| h.to_string())
}

impl Proba {
    fn uj() -> Result<Self, String> {
        let mappa = TesztMappa::uj()?;
        let keptar = mappa.0.join("keptar");
        for nev in ["a/tenger.jpg", "a/hegy.jpg", "b/tenger.mp4", "b/nyers.nef"] {
            fajlt_ir(&keptar.join(nev), b"teszt")?;
        }
        fajlt_ir(
            &keptar.join("a/.picasa.ini"),
            b"[tenger.jpg]\r\nstar=yes\r\nfaces=rect64(1),ffffffffffffffff\r\n",
        )?;
        let index_ut = mappa.0.join("index.sqlite");
        Index::megnyit(&index_ut)
            .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&keptar)))
            .map_err(|h| h.to_string())?;
        let (ki, valaszok) = mpsc::channel();
        Ok(Self {
            kuldo: indit_kereso(index_ut, ki),
            valaszok,
            keptar,
            sorszam: 0,
            _mappa: mappa,
        })
    }

    /// A kért állapot látszó képei a képtárhoz viszonyítva; `None` a teljes képtár.
    fn keres(&mut self, szuro: SzuroAllapot) -> Result<Option<BTreeSet<String>>, String> {
        self.sorszam += 1;
        self.kuldo
            .send(KeresoKeres::Szures {
                sorszam: self.sorszam,
                szuro,
            })
            .map_err(|h| h.to_string())?;
        let valasz = self
            .valaszok
            .recv_timeout(Duration::from_secs(10))
            .map_err(|h| h.to_string())?;
        let Eredmeny::Kereses { sorszam, talalat } = valasz else {
            return Err("nem keresési válasz érkezett".to_string());
        };
        assert_eq!(sorszam, self.sorszam, "a válasz a kérés sorszámát viszi");
        Ok(talalat?.map(|utak| {
            utak.iter()
                .filter_map(|ut| ut.strip_prefix(&self.keptar).ok())
                .map(|ut| ut.to_string_lossy().replace('\\', "/"))
                .collect()
        }))
    }
}

fn nevek<const N: usize>(nevek: [&str; N]) -> Option<BTreeSet<String>> {
    Some(nevek.iter().map(|nev| (*nev).to_string()).collect())
}

#[test]
fn a_szoveg_a_nev_talalatait_adja_az_ures_allapot_a_teljes_keptarat() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let alap = SzuroAllapot::default();
    assert_eq!(p.keres(alap.clone())?, None);
    assert_eq!(
        p.keres(alap.kereses("teng"))?,
        nevek(["a/tenger.jpg", "b/tenger.mp4"])
    );
    assert_eq!(p.keres(alap.kereses("nincsilyen"))?, nevek([]));
    Ok(())
}

#[test]
fn a_gombok_az_index_csillagat_es_fajtajat_a_modell_szerint_szurik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let alap = SzuroAllapot::default();
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Csillag))?,
        nevek(["a/tenger.jpg"])
    );
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4"])
    );
    // az arcadat nincs az indexben: az arcgomb a felületen tiltott
    assert_eq!(p.keres(alap.gombnyomas(Gomb::Arc))?, nevek([]));
    assert_eq!(
        p.keres(alap.kereses("tenger").gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4"])
    );
    assert_eq!(
        p.keres(alap.kereses("hegy").gombnyomas(Gomb::Csillag))?,
        nevek([])
    );
    Ok(())
}

#[test]
fn az_uj_mappaallapot_a_kovetkezo_keresesben_mar_latszik() -> Result<(), String> {
    let mut p = Proba::uj()?;
    let alap = SzuroAllapot::default();
    // a gombhoz gyűjtött jellemzők is elévülnek a változással
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4"])
    );
    fajlt_ir(&p.keptar.join("c/uj.mp4"), b"teszt")?;
    p.kuldo
        .send(KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)))
        .map_err(|h| h.to_string())?;
    assert_eq!(p.keres(alap.kereses("uj"))?, nevek(["c/uj.mp4"]));
    assert_eq!(
        p.keres(alap.gombnyomas(Gomb::Video))?,
        nevek(["b/tenger.mp4", "c/uj.mp4"])
    );
    Ok(())
}

#[test]
fn a_nem_nyithato_index_hibauzenetet_ad_nem_ures_talalatot() -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    let (ki, valaszok) = mpsc::channel();
    // az index helyén lévő mappa nem hozható létre, mert a szülője egy fájl
    let fajl = mappa.0.join("fajl");
    fajlt_ir(&fajl, b"nem mappa")?;
    let kuldo = indit_kereso(fajl.join("index.sqlite"), ki);
    kuldo
        .send(KeresoKeres::Szures {
            sorszam: 7,
            szuro: SzuroAllapot::default().kereses("x"),
        })
        .map_err(|h| h.to_string())?;
    let valasz = valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    assert!(matches!(
        valasz,
        Eredmeny::Kereses {
            sorszam: 7,
            talalat: Err(_)
        }
    ));
    Ok(())
}

#[test]
fn az_allapotsor_adatait_a_friss_indexbol_adja() -> Result<(), String> {
    let p = Proba::uj()?;
    fajlt_ir(&p.keptar.join("c/uj.mp4"), b"hosszabb teszt")?;
    for keres in [
        KeresoKeres::Mappak(pr_scan::fa_beolvas(&p.keptar)),
        KeresoKeres::AllapotAdatok,
    ] {
        p.kuldo.send(keres).map_err(|h| h.to_string())?;
    }
    let valasz = p
        .valaszok
        .recv_timeout(Duration::from_secs(10))
        .map_err(|h| h.to_string())?;
    let Eredmeny::AllapotAdatok {
        adatok: Some(adatok),
        kerelmek: 1,
    } = valasz
    else {
        return Err("nem az állapotsor adatai érkeztek".to_string());
    };
    assert_eq!(adatok.len(), 5);
    let uj = adatok.get(p.keptar.join("c").join("uj.mp4").as_os_str());
    assert_eq!(uj.map(|adat| adat.meret), Some(14));
    Ok(())
}

#[test]
fn az_osszevont_allapotsori_keresekre_egy_valasz_jon_a_darabszammal_hibanal_is(
) -> Result<(), String> {
    let mappa = TesztMappa::uj()?;
    let fajl = mappa.0.join("fajl");
    fajlt_ir(&fajl, b"nem mappa")?;
    let (ki, valaszok) = mpsc::channel();
    // a kérések a szál indulása előtt felgyűlnek, a küldő zárása után a szál leáll
    let (kuldo, be) = mpsc::channel();
    for _ in 0..2 {
        kuldo
            .send(KeresoKeres::AllapotAdatok)
            .map_err(|h| h.to_string())?;
    }
    drop(kuldo);

    Kereso::uj(fajl.join("index.sqlite")).futtat(&be, &ki);

    let valasz = valaszok.try_recv().map_err(|h| h.to_string())?;
    assert!(matches!(
        valasz,
        Eredmeny::AllapotAdatok {
            adatok: None,
            kerelmek: 2
        }
    ));
    assert!(valaszok.try_recv().is_err());
    Ok(())
}
