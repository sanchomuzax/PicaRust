//! Az olvasatlan-törlés kilépési mentésének és a függő fájl kezelésének egységtesztjei.

use super::*;

struct TesztKonyvtar(PathBuf);

static KILEPO_OLVASOTTRA_HIBAK: std::sync::OnceLock<Mutex<HashSet<(PathBuf, PathBuf)>>> =
    std::sync::OnceLock::new();

type KozbeniIrasok = HashMap<(PathBuf, PathBuf), Vec<PathBuf>>;

static KILEPO_KOZBENI_IRASOK: std::sync::OnceLock<Mutex<KozbeniIrasok>> =
    std::sync::OnceLock::new();

/// A kilépő szál a mappa olvasottra állítása előtt ezt a megnyitást írja a függő fájlba: így a
/// próba alvás nélkül tud a feldolgozás közben hozzáírni.
pub(super) fn teszt_kilepo_kozbeni_iras(index_ut: &Path, mappa: &Path, kepek: Vec<PathBuf>) {
    KILEPO_KOZBENI_IRASOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert((index_ut.to_path_buf(), mappa.to_path_buf()), kepek);
}

pub(super) fn kilepo_olvasottra_allit(
    index: &mut Index,
    index_ut: &Path,
    mappa: &Path,
) -> Result<bool, String> {
    let kozbeni = KILEPO_KOZBENI_IRASOK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&(index_ut.to_path_buf(), mappa.to_path_buf()));
    if let Some(kepek) = kozbeni {
        super::fuggoben_olvasott_ir(index_ut, &[(mappa.to_path_buf(), kepek)])
            .map_err(|hiba| hiba.to_string())?;
    }
    if KILEPO_OLVASOTTRA_HIBAK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&(index_ut.to_path_buf(), mappa.to_path_buf()))
    {
        return Err("szimulált kilépéskori olvasottra állítási hiba".to_owned());
    }
    index
        .olvasottra_allit(mappa)
        .map_err(|hiba| hiba.to_string())
}

pub(super) fn teszt_kilepo_olvasottra_hiba_egyszer(index_ut: &Path, mappa: &Path) {
    KILEPO_OLVASOTTRA_HIBAK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert((index_ut.to_path_buf(), mappa.to_path_buf()));
}

pub(crate) fn teszt_fuggoben_olvasott_ir(
    index_ut: &Path,
    tetelek: &[(PathBuf, Vec<PathBuf>)],
) -> std::io::Result<()> {
    super::fuggoben_olvasott_ir(index_ut, tetelek)
}

impl TesztKonyvtar {
    fn uj() -> Result<Self, String> {
        static SORSZAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let Some(gyoker) = manifest.ancestors().nth(2) else {
            return Err("a repó gyökere elérhető".to_owned());
        };
        let gyoker = gyoker.join(".tmp").join(format!(
            "pr-538-fuggoben-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztKonyvtar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn lejart_hataridonel_a_hatter_szal_ment_az_indexsor_elott() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("Ékezetes mappa");
    let kep = mappa.join("Árvíztűrő.jpg");
    let varakozas = OlvasatlanTorlesVarakozas::uj(index_ut.clone());
    varakozas
        .ujratorlendo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert("kulcs".to_owned(), (mappa.clone(), vec![kep]));
    varakozas.varando.store(true, Ordering::Release);
    let fajl = fuggoben_olvasott_ut(&index_ut);
    FUGGOBEN_IRAS_SZALAK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&fajl);

    let sor = index_sor::sorra_var(&index_ut);
    let eredmeny = varakozas.varj_kilepeskor(Duration::from_millis(30));
    // a háttérszál terhelt gépen később kap időt; a zár végig nálunk van
    let hatarido = std::time::Instant::now() + Duration::from_secs(10);
    while std::fs::read(&fajl).is_err() && std::time::Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(5));
    }
    let megvan_a_zar_alatt = std::fs::read(&fajl).is_ok();
    let iro_szal = FUGGOBEN_IRAS_SZALAK
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&fajl)
        .cloned();
    drop(sor);
    varakozas.kivar();

    assert_eq!(eredmeny, Some(false), "a határidőnek lejártnak kell lennie");
    assert!(
        megvan_a_zar_alatt,
        "a függő fájlnak az indexsor előtt meg kell lennie"
    );
    assert_eq!(
        iro_szal.as_deref(),
        Some("picarust-olvasottra-kilepes"),
        "a függő fájlt a kilépő háttérszálnak kell kiírnia"
    );
    Ok(())
}

#[test]
fn fuggoben_fajl_atomi_irasa_es_hibas_sorokkal_is_beolvashato() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let fajl = fuggoben_olvasott_ut(&index_ut);
    std::fs::write(&fajl, "régi teljes adat").map_err(|hiba| hiba.to_string())?;

    let eredmeny = atomi_fajlba_ir(&fajl, |ideiglenes| {
        std::fs::write(ideiglenes, b"M\tcsont")?;
        Err(std::io::Error::other("szimulált írási hiba"))
    });
    assert!(eredmeny.is_err());
    assert_eq!(
        std::fs::read_to_string(&fajl).map_err(|hiba| hiba.to_string())?,
        "régi teljes adat",
        "a félbeszakadt írás nem ronthatja el a korábbi fájlt"
    );

    let mappa = konyvtar.0.join("Árvíztűrő tükörfúrógép");
    let kep = mappa.join("Ősz.jpg");
    let tetelek = [(mappa.clone(), vec![kep.clone()])];
    fuggoben_olvasott_ir(&index_ut, &tetelek).map_err(|hiba| hiba.to_string())?;
    let mut tartalom = std::fs::read_to_string(&fajl).map_err(|hiba| hiba.to_string())?;
    tartalom.push_str("M\tzz\nK\tc3");
    std::fs::write(&fajl, tartalom).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![kep.clone()],
            ujabb_kep: false,
        }],
        "a csonka utolsó sor és a hibás hexa ne dobja el az érvényes, ékezetes utat"
    );
    Ok(())
}

#[test]
fn ket_kilepes_fuggo_bejegyzesei_zart_indexnel_osszeadodnak_538() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    std::fs::create_dir(&index_ut).map_err(|hiba| hiba.to_string())?;
    let elso = konyvtar.0.join("első mappa");
    let elso_kep = elso.join("a.jpg");
    let masodik = konyvtar.0.join("második mappa");
    let masodik_kep = masodik.join("b.jpg");

    fuggoben_olvasott_ir(&index_ut, &[(elso.clone(), vec![elso_kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;
    fuggoben_olvasott_ir(&index_ut, &[(masodik.clone(), vec![masodik_kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![
            FuggobenOlvasott {
                mappa: elso,
                kepek: vec![elso_kep],
                ujabb_kep: false,
            },
            FuggobenOlvasott {
                mappa: masodik.clone(),
                kepek: vec![masodik_kep.clone()],
                ujabb_kep: false,
            },
        ],
        "a második kilépés nem írhatja felül az első függő bejegyzését"
    );

    let mut elso_feldolgozva = fuggoben_olvasott_beolvas(&index_ut)[0].clone();
    elso_feldolgozva.ujabb_kep = true;
    fuggoben_olvasott_ujabb_kep_jelol(&index_ut, &[elso_feldolgozva.clone()])
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut)[0],
        elso_feldolgozva,
        "a frissítés utáni törlési hiba döntését lemezre kell tenni"
    );
    let (_, pillanat) = fuggoben_olvasott_pillanatfelvetel(&index_ut);
    fuggoben_olvasott_torol(&index_ut, &[elso_feldolgozva], pillanat)
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa: masodik.clone(),
            kepek: vec![masodik_kep.clone()],
            ujabb_kep: false,
        }],
        "csak a sikeresen feldolgozott bejegyzés távolítható el"
    );
    let (_, pillanat) = fuggoben_olvasott_pillanatfelvetel(&index_ut);
    fuggoben_olvasott_torol(
        &index_ut,
        &[FuggobenOlvasott {
            mappa: masodik,
            kepek: vec![masodik_kep],
            ujabb_kep: false,
        }],
        pillanat,
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        !fuggoben_olvasott_ut(&index_ut).exists(),
        "az üres függőfájlt törölni kell"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn nem_utf8_nevu_mappa_a_fuggo_fajlbol_bajtra_pontosan_jon_vissza_538() -> Result<(), String> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    // Latin-2 kódolású "Képek" és "ősz.jpg": Linuxon érvényes fájlnév, de nem UTF-8
    let mappa = konyvtar.0.join(OsString::from_vec(b"K\xe9pek".to_vec()));
    let kep = mappa.join(OsString::from_vec(b"\xf5sz.jpg".to_vec()));

    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa,
            kepek: vec![kep],
            ujabb_kep: false,
        }],
        "az index bájtokkal azonosít, ezért a nem UTF-8 nevű út se torzuljon a függő fájlban"
    );
    Ok(())
}

/// A friss kilépési mentés egyesíti a képeket, de felülírja az előző munkamenet jelzőjét.
#[test]
fn azonos_mappa_kovetkezo_kilepesi_mentese_torli_a_regi_ujabb_kep_jelzot_538() -> Result<(), String>
{
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("közös mappa");
    let elso_kep = mappa.join("a.jpg");
    let masodik_kep = mappa.join("b.jpg");
    let masik_mappa = konyvtar.0.join("másik mappa");
    let masik_kep = masik_mappa.join("c.jpg");

    // a korábbi kilépés után újabb kép érkezett a mappába
    fuggoben_olvasott_ir(&index_ut, &[(mappa.clone(), vec![elso_kep.clone()])])
        .map_err(|hiba| hiba.to_string())?;
    fuggoben_olvasott_ujabb_kep_jelol(
        &index_ut,
        &[FuggobenOlvasott {
            mappa: mappa.clone(),
            kepek: vec![elso_kep.clone()],
            ujabb_kep: true,
        }],
    )
    .map_err(|hiba| hiba.to_string())?;
    // az új megnyitás után a második kilépés mindkét megnyitott képet írja
    fuggoben_olvasott_ir(
        &index_ut,
        &[
            (mappa.clone(), vec![elso_kep.clone(), masodik_kep.clone()]),
            (masik_mappa.clone(), vec![masik_kep.clone()]),
        ],
    )
    .map_err(|hiba| hiba.to_string())?;

    let nyers = std::fs::read_to_string(fuggoben_olvasott_ut(&index_ut))
        .map_err(|hiba| hiba.to_string())?;
    let mappa_sor = format!("M\t{}", hexbe(&mappa));
    let mappasorok: Vec<&str> = nyers
        .lines()
        .filter(|sor| sor.starts_with(&mappa_sor))
        .collect();
    assert_eq!(
        mappasorok,
        vec![mappa_sor.as_str()],
        "az új megnyitás után a korábbi U jelző nem maradhat meg"
    );
    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![
            FuggobenOlvasott {
                mappa,
                kepek: vec![elso_kep, masodik_kep],
                ujabb_kep: false,
            },
            FuggobenOlvasott {
                mappa: masik_mappa,
                kepek: vec![masik_kep],
                ujabb_kep: false,
            },
        ],
        "az összevont bejegyzés minden megnyitott képet egyszer tartalmaz"
    );
    Ok(())
}

/// A korábban összevonás nélkül írt fájl olvasáskor is mappánként egy bejegyzést ad.
#[test]
fn a_tobbszoros_fuggo_bejegyzes_olvasaskor_is_osszevonodik_538() -> Result<(), String> {
    let konyvtar = TesztKonyvtar::uj()?;
    let index_ut = konyvtar.0.join("index.sqlite");
    let mappa = konyvtar.0.join("közös mappa");
    let elso_kep = mappa.join("a.jpg");
    let masodik_kep = mappa.join("b.jpg");
    let tartalom = format!(
        "M\t{mappa}\nK\t{elso}\nM\t{mappa}\tU\nK\t{elso}\nK\t{masodik}\n",
        mappa = hexbe(&mappa),
        elso = hexbe(&elso_kep),
        masodik = hexbe(&masodik_kep),
    );
    std::fs::write(fuggoben_olvasott_ut(&index_ut), tartalom).map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        fuggoben_olvasott_beolvas(&index_ut),
        vec![FuggobenOlvasott {
            mappa,
            kepek: vec![elso_kep, masodik_kep],
            ujabb_kep: true,
        }],
        "ha bármelyik bejegyzésnél van újabb kép, az összevont mappa is jelölt"
    );
    Ok(())
}
