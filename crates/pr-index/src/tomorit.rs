//! Az index adatbázis tömörítése (#994), a PicasaPy `index/compact.py`
//! mintájára: a szabad listán lévő lapok aránya dönti el, érdemes-e
//! a tömörítés, maga a tömörítés az SQLite `VACUUM` utasítás.
//!
//! A `VACUUM` ideiglenes fájlba dolgozik, és csak a legvégén cserél, ezért
//! megszakításkor vagy hibánál az eredeti adatbázis érintetlen marad. A
//! megszakítást figyelő szál adja: a hívó jelzője igazra áll, a figyelő a
//! megszakítást kéri az SQLite-tól, az megállítja a futó munkát. A `VACUUM`
//! százalékot nem mond, ezért a felület csak azt mutatja, hogy dolgozik,
//! kitalált számot nem.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use rusqlite::{Connection, OpenFlags};

/// Ennyi szabad hely fölött érdemes a tömörítés, százalékban. Az eredeti
/// `compactpercentage` értéke nem derül ki, a PicasaPy döntése a 20 százalék:
/// alatta a tömörítés perceit nem éri meg a visszanyert hely.
pub const TOMORITES_KUSZOB_SZAZALEK: f64 = 20.0;

/// Ilyen sűrűn nézi a figyelő szál a megszakítás jelzőt, és kéri újra a megszakítást, amíg a
/// `VACUUM` le nem áll: az SQLite a még el nem indult utasításra adott kérést elfelejti.
const FIGYELES_KOZ: std::time::Duration = std::time::Duration::from_millis(20);

/// A tömörítés eredménye: a fájl mérete előtte és utána, bájtban.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TomoritesMerleg {
    /// A fájl mérete a tömörítés előtt.
    pub elotte_bajt: u64,
    /// A fájl mérete a tömörítés után.
    pub utana_bajt: u64,
}

impl TomoritesMerleg {
    /// A visszanyert hely bájtban; a tömörítés elvileg sosem növel.
    pub fn megtakaritas_bajt(&self) -> u64 {
        self.elotte_bajt.saturating_sub(self.utana_bajt)
    }
}

/// A tömörítés hibájának oka; mindkét esetben érintetlen az eredeti.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TomoritesHiba {
    /// A felhasználó megszakította a tömörítést.
    Megszakitva,
    /// A tömörítés hibával állt meg; a szöveg a felhasználóé.
    Hiba(String),
}

/// A szabad listán lévő lapok aránya százalékban, 0.0 ha nincs adatbázis
/// vagy a lekérdezés nem sikerül. Csak olvasva nyit, a fájlt nem módosítja.
pub fn pazarlas_szazalek(ut: &Path) -> f64 {
    let Ok(kapcsolat) = Connection::open_with_flags(
        ut,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return 0.0;
    };
    let lapok = kapcsolat
        .query_row("PRAGMA page_count", [], |sor| sor.get::<_, i64>(0))
        .unwrap_or(0);
    let szabad = kapcsolat
        .query_row("PRAGMA freelist_count", [], |sor| sor.get::<_, i64>(0))
        .unwrap_or(0);
    if lapok <= 0 {
        return 0.0;
    }
    100.0 * szabad as f64 / lapok as f64
}

/// Azt adja meg, érdemes-e most a tömörítés: a szabad hely aránya eléri-e
/// a küszöböt.
pub fn erdemes_tomoriteni(ut: &Path) -> bool {
    pazarlas_szazalek(ut) >= TOMORITES_KUSZOB_SZAZALEK
}

/// A haladás jelzője: a hívó kapja a jelzések számát, növekvő sorrendben.
/// Százalékot nem mond, csak azt, hogy a munka halad.
pub type HaladasJelzo = Arc<dyn Fn(u64) + Send + Sync>;

/// A `VACUUM` lefuttatása. Az `ut` az adatbázis útvonala.
///
/// A `megszakitva` jelzőt a hívó állítja igazra a Mégse gombbal; a futás
/// háttérszálon történik, a felület szála nem nyúl a lemezhez. A hívó az
/// index sorát is tartja közben, hogy más író ne nyithassa meg ugyanazt a
/// fájlt írásra. A `haladas` jelző a munka alatt sűrűn szól, ha van.
pub fn tomorit(
    ut: &Path,
    megszakitva: Arc<AtomicBool>,
    haladas: Option<HaladasJelzo>,
) -> Result<TomoritesMerleg, TomoritesHiba> {
    tomorit_kozzel(ut, megszakitva, haladas, FIGYELES_KOZ)
}

/// A tömörítés a figyelő szál megadott ütemével.
fn tomorit_kozzel(
    ut: &Path,
    megszakitva: Arc<AtomicBool>,
    haladas: Option<HaladasJelzo>,
    figyeles_koz: std::time::Duration,
) -> Result<TomoritesMerleg, TomoritesHiba> {
    let elotte_bajt = std::fs::metadata(ut)
        .map_err(|_| TomoritesHiba::Hiba("Az adatbázis nem található.".to_owned()))?
        .len();
    if megszakitva.load(Ordering::Relaxed) {
        return Err(TomoritesHiba::Megszakitva);
    }
    let kapcsolat = Connection::open(ut).map_err(|hiba| TomoritesHiba::Hiba(hiba.to_string()))?;
    if let Some(jelzo) = &haladas {
        jelzo(1);
    }
    if megszakitva.load(Ordering::Relaxed) {
        return Err(TomoritesHiba::Megszakitva);
    }
    let kesz = Arc::new(AtomicBool::new(false));
    let figyelo = {
        let jelzo = Arc::clone(&megszakitva);
        let kesz = Arc::clone(&kesz);
        let megszakito = kapcsolat.get_interrupt_handle();
        std::thread::spawn(move || {
            let mut jelzesek = 1u64;
            while !kesz.load(Ordering::Relaxed) {
                let leall = jelzo.load(Ordering::Relaxed);
                if leall {
                    megszakito.interrupt();
                }
                std::thread::sleep(figyeles_koz);
                if !leall && !kesz.load(Ordering::Relaxed) {
                    jelzesek += 1;
                    if let Some(haladas) = &haladas {
                        haladas(jelzesek);
                    }
                }
            }
        })
    };
    let eredmeny = kapcsolat.execute_batch("VACUUM");
    kesz.store(true, Ordering::Relaxed);
    let _ = figyelo.join();
    match eredmeny {
        Ok(()) => {
            let utana_bajt = std::fs::metadata(ut)
                .map(|adat| adat.len())
                .unwrap_or(elotte_bajt);
            Ok(TomoritesMerleg {
                elotte_bajt,
                utana_bajt,
            })
        }
        Err(hiba) if megszakitva.load(Ordering::Relaxed) => {
            let _ = hiba;
            Err(TomoritesHiba::Megszakitva)
        }
        Err(hiba) => Err(TomoritesHiba::Hiba(hiba.to_string())),
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use std::path::PathBuf;

    fn proba_ut(nev: &str) -> PathBuf {
        std::env::temp_dir().join(format!("picarust-994-{nev}-{}.db", std::process::id()))
    }

    /// Adatbázis sok törölt sorral: a szabad listán lapok vannak.
    fn pazarlo_adatbazis(ut: &Path) -> Result<(), String> {
        let _ = std::fs::remove_file(ut);
        let kapcsolat = Connection::open(ut).map_err(|hiba| hiba.to_string())?;
        kapcsolat
            .execute_batch("CREATE TABLE proba (adat BLOB)")
            .map_err(|hiba| hiba.to_string())?;
        let toltelek = vec![7u8; 4096];
        for _ in 0..200 {
            kapcsolat
                .execute("INSERT INTO proba (adat) VALUES (?1)", [&toltelek])
                .map_err(|hiba| hiba.to_string())?;
        }
        kapcsolat
            .execute_batch("DELETE FROM proba WHERE rowid > 10")
            .map_err(|hiba| hiba.to_string())?;
        Ok(())
    }

    #[test]
    fn a_pazarlas_a_torles_utan_merheto_es_a_tomorites_visszaadja() -> Result<(), String> {
        let ut = proba_ut("pazarlas");
        pazarlo_adatbazis(&ut)?;
        assert!(
            pazarlas_szazalek(&ut) >= TOMORITES_KUSZOB_SZAZALEK,
            "a törölt sorok lapjai a szabad listán vannak"
        );
        assert!(
            erdemes_tomoriteni(&ut),
            "a küszöb fölött érdemes a tömörítés"
        );
        let merleg = tomorit(&ut, Arc::new(AtomicBool::new(false)), None)
            .map_err(|hiba| format!("{hiba:?}"))?;
        assert!(
            merleg.utana_bajt < merleg.elotte_bajt,
            "a tömörítés kisebb fájlt ad: {merleg:?}"
        );
        assert_eq!(
            merleg.megtakaritas_bajt(),
            merleg.elotte_bajt - merleg.utana_bajt
        );
        assert!(
            pazarlas_szazalek(&ut) < TOMORITES_KUSZOB_SZAZALEK,
            "tömörítés után nincs érdemi szabad hely"
        );
        let _ = std::fs::remove_file(&ut);
        Ok(())
    }

    #[test]
    fn a_megszakitott_tomorites_erintetlenul_hagyja_az_adatbazist() -> Result<(), String> {
        let ut = proba_ut("megszakitas");
        pazarlo_adatbazis(&ut)?;
        let elotte = std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len();
        let eredmeny = tomorit(&ut, Arc::new(AtomicBool::new(true)), None);
        assert_eq!(eredmeny, Err(TomoritesHiba::Megszakitva));
        let kapcsolat = Connection::open(&ut).map_err(|hiba| hiba.to_string())?;
        let sorok: i64 = kapcsolat
            .query_row("SELECT count(*) FROM proba", [], |sor| sor.get(0))
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(sorok, 10, "az adatbázis olvasható maradt");
        assert_eq!(
            std::fs::metadata(&ut)
                .map_err(|hiba| hiba.to_string())?
                .len(),
            elotte,
            "a fájl mérete nem változott"
        );
        let _ = std::fs::remove_file(&ut);
        Ok(())
    }

    fn sorok_szama(ut: &Path) -> Result<i64, String> {
        let kapcsolat = Connection::open(ut).map_err(|hiba| hiba.to_string())?;
        kapcsolat
            .query_row("SELECT count(*) FROM proba", [], |sor| sor.get(0))
            .map_err(|hiba| hiba.to_string())
    }

    #[test]
    fn az_uj_adatbazist_nem_erdemes_tomoriteni() -> Result<(), String> {
        let ut = proba_ut("uj");
        let _ = std::fs::remove_file(&ut);
        let kapcsolat = Connection::open(&ut).map_err(|hiba| hiba.to_string())?;
        kapcsolat
            .execute_batch("CREATE TABLE proba (adat BLOB)")
            .map_err(|hiba| hiba.to_string())?;
        drop(kapcsolat);
        assert!(
            !erdemes_tomoriteni(&ut),
            "az új adatbázisban nincs szabad hely"
        );
        let _ = std::fs::remove_file(&ut);
        Ok(())
    }

    #[test]
    fn az_adatok_megmaradnak_a_tomorites_utan() -> Result<(), String> {
        let ut = proba_ut("adatok");
        pazarlo_adatbazis(&ut)?;
        let elotte = sorok_szama(&ut)?;
        tomorit(&ut, Arc::new(AtomicBool::new(false)), None).map_err(|hiba| format!("{hiba:?}"))?;
        assert_eq!(sorok_szama(&ut)?, elotte, "a sorok száma nem változott");
        assert_eq!(elotte, 10);
        let _ = std::fs::remove_file(&ut);
        Ok(())
    }

    #[test]
    fn a_haladas_jelzesei_novekvo_sorrendben_jonnek() -> Result<(), String> {
        let ut = proba_ut("haladas");
        pazarlo_adatbazis(&ut)?;
        let jelzesek = Arc::new(std::sync::Mutex::new(Vec::new()));
        let gyujto = Arc::clone(&jelzesek);
        let jelzo: HaladasJelzo = Arc::new(move |szam| {
            if let Ok(mut lista) = gyujto.lock() {
                lista.push(szam);
            }
        });
        tomorit(&ut, Arc::new(AtomicBool::new(false)), Some(jelzo))
            .map_err(|hiba| format!("{hiba:?}"))?;
        let lista = jelzesek.lock().map_err(|hiba| hiba.to_string())?;
        assert!(!lista.is_empty(), "a haladás legalább egyszer szól");
        assert!(
            lista.windows(2).all(|par| par[0] < par[1]),
            "a jelzések száma nő: {lista:?}"
        );
        let _ = std::fs::remove_file(&ut);
        Ok(())
    }

    /// Futás közbeni Mégse: a jelzőt maga a haladásjelzés állítja, amikor a `VACUUM` már dolgozik.
    #[test]
    fn a_futas_kozben_kert_megszakitas_megallitja_a_tomoritest() -> Result<(), String> {
        const SOROK: i64 = 2000;
        let ut = proba_ut("futas-kozben");
        let _ = std::fs::remove_file(&ut);
        {
            let kapcsolat = Connection::open(&ut).map_err(|hiba| hiba.to_string())?;
            kapcsolat
                .execute_batch(&format!(
                    "CREATE TABLE proba (adat BLOB);
                     WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {SOROK})
                     INSERT INTO proba SELECT randomblob(16384) FROM n;"
                ))
                .map_err(|hiba| hiba.to_string())?;
        }
        let elotte = std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len();
        let megszakitva = Arc::new(AtomicBool::new(false));
        let gomb = Arc::clone(&megszakitva);
        let jelzo: HaladasJelzo = Arc::new(move |szam| {
            if szam >= 2 {
                gomb.store(true, Ordering::Relaxed);
            }
        });
        // sűrű figyelés: gyors gépen a tömörítés a 20 ezredmásodperces ütem előtt végezne
        let koz = std::time::Duration::from_micros(100);
        let eredmeny = tomorit_kozzel(&ut, megszakitva, Some(jelzo), koz);
        let utana = std::fs::metadata(&ut)
            .map_err(|hiba| hiba.to_string())?
            .len();
        let sorok = sorok_szama(&ut)?;
        let _ = std::fs::remove_file(&ut);
        assert_eq!(eredmeny, Err(TomoritesHiba::Megszakitva));
        assert_eq!((utana, sorok), (elotte, SOROK), "az eredeti érintetlen");
        Ok(())
    }

    #[test]
    fn hianyzo_adatbazisnal_nincs_pazarlas_es_hiba_jelentkezik() -> Result<(), String> {
        let ut = proba_ut("hianyzo");
        let _ = std::fs::remove_file(&ut);
        assert_eq!(pazarlas_szazalek(&ut), 0.0);
        assert!(!erdemes_tomoriteni(&ut));
        assert!(matches!(
            tomorit(&ut, Arc::new(AtomicBool::new(false)), None),
            Err(TomoritesHiba::Hiba(_))
        ));
        Ok(())
    }
}
