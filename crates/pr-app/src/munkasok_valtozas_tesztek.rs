use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::time::{Duration, Instant};

use super::figyelt_gyokerek::{
    fa_beolvas_figyelt_gyokerekkel, indit_mappafigyelot_figyelt_gyokerekkel,
};
use super::{
    indit_mappafigyelo, konyvtar, mappafigyelo_futas, mappafigyelo_lepes, Eredmeny,
    MAPPAFIGYELO_UTEM,
};
use crate::albumok_olvasas::AlbumForras;

#[path = "munkasok_kizaras_tesztek.rs"]
mod kizaras;
#[path = "munkasok_ures_gyoker_tesztek.rs"]
mod ures_gyoker;

#[test]
fn a_mappafigyelo_az_elso_bejaras_elott_varakozik() {
    let esemenyek = RefCell::new(Vec::new());
    let lepes_db = Cell::new(0);

    mappafigyelo_futas(
        || esemenyek.borrow_mut().push("prioritas".to_owned()),
        |idotartam| {
            esemenyek
                .borrow_mut()
                .push(format!("varakozas:{idotartam:?}"));
        },
        || {
            esemenyek.borrow_mut().push("bejaras".to_owned());
            let db = lepes_db.get() + 1;
            lepes_db.set(db);
            (db == 1).then_some(false)
        },
    );

    assert_eq!(
        *esemenyek.borrow(),
        vec![
            "prioritas".to_owned(),
            format!("varakozas:{MAPPAFIGYELO_UTEM:?}"),
            "bejaras".to_owned(),
            format!("varakozas:{MAPPAFIGYELO_UTEM:?}"),
            "bejaras".to_owned()
        ]
    );
}

struct TesztMappa(PathBuf);

static KOVETKEZO_TESZTMAPPA: AtomicUsize = AtomicUsize::new(0);

impl TesztMappa {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ut = munkafa.join(".tmp").join(format!(
            "picarust-mappafigyelo-{}-{}",
            std::process::id(),
            KOVETKEZO_TESZTMAPPA.fetch_add(1, Ordering::SeqCst)
        ));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl std::ops::Deref for TesztMappa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_mappafigyelo_a_teljes_bejaras_valtozasat_kuldi() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto = album.join("uj.jpg");
    std::fs::write(&foto, b"teszt").map_err(|hiba| hiba.to_string())?;

    let (ki, be) = mpsc::channel();
    indit_mappafigyelo(gyoker.to_path_buf(), HashSet::new(), Vec::new(), ki, None);
    let eredmeny = be
        .recv_timeout(Duration::from_secs(15))
        .map_err(|hiba| format!("nem erkezett meg a mappavaltozas: {hiba}"))?;
    let Eredmeny::Valtozasok { valtozasok, mappak } = eredmeny else {
        return Err("a mappafigyelo nem valtozaslistat kuldott".to_string());
    };

    assert_eq!(valtozasok.uj_mappak, [album]);
    assert_eq!(valtozasok.uj_kepek, [foto]);
    assert_eq!(mappak.len(), 1);
    assert_eq!(mappak[0].fotok.len(), 1);
    Ok(())
}

#[test]
fn a_mappafigyelo_nem_kuld_ures_esemenyt_es_tobb_valtozast_kezel() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let elso = album.join("elso.jpg");
    std::fs::write(&elso, b"a").map_err(|hiba| hiba.to_string())?;

    let mut elozo = konyvtar::fa_beolvas(&gyoker);
    let mut ismert = HashSet::new();
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(false)
    );
    assert!(matches!(be.try_recv(), Err(TryRecvError::Empty)));

    let uj = album.join("uj.jpg");
    std::fs::write(&uj, b"uj").map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be
        .try_recv()
        .map_err(|hiba| format!("az új kép eseménye hiányzik: {hiba}"))?
    else {
        return Err("a mappafigyelő nem változáslistát küldött".to_string());
    };
    assert_eq!(valtozasok.uj_kepek.len(), 1);
    assert_eq!(valtozasok.uj_kepek[0], uj);

    std::fs::write(&elso, b"megnovelt tartalom").map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be
        .try_recv()
        .map_err(|hiba| format!("a módosult kép eseménye hiányzik: {hiba}"))?
    else {
        return Err("a mappafigyelő nem változáslistát küldött".to_string());
    };
    assert_eq!(valtozasok.modosult_kepek.len(), 1);
    assert_eq!(valtozasok.modosult_kepek[0], elso);

    std::fs::remove_file(&uj).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be
        .try_recv()
        .map_err(|hiba| format!("a törölt kép eseménye hiányzik: {hiba}"))?
    else {
        return Err("a mappafigyelő nem változáslistát küldött".to_string());
    };
    assert_eq!(valtozasok.megszunt_kepek, [uj]);

    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(false)
    );
    assert!(matches!(be.try_recv(), Err(TryRecvError::Empty)));
    Ok(())
}

#[test]
fn a_kulso_figyelt_mappa_indulaskor_beolvasodik_es_a_hatterfigyelo_koveti() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let gyoker = temp.join("keptar");
    let kulso = temp.join("kulso");
    let gyorstar = temp.join("alkalmazas-adatok");
    std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&kulso).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    let elso = kulso.join("elso.jpg");
    std::fs::write(&elso, b"kep").map_err(|hiba| hiba.to_string())?;
    let figyelt = [kulso.to_string_lossy().into_owned()];
    let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
    std::fs::write(gyorstar.join("watchedfolders.txt"), bajtok).map_err(|hiba| hiba.to_string())?;

    let indulo = fa_beolvas_figyelt_gyokerekkel(&gyoker, &figyelt, &[]);
    // Windowson a beolvasó a figyelt gyökeret kanonikus alakban adhatja vissza
    let azonos =
        |a: &Path, b: &Path| std::fs::canonicalize(a).ok() == std::fs::canonicalize(b).ok();
    assert!(indulo.iter().any(|mappa| azonos(&mappa.ut, &kulso)));
    assert!(indulo
        .iter()
        .any(|mappa| { mappa.fotok.iter().any(|foto| azonos(&foto.ut, &elso)) }));

    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        gyoker.clone(),
        gyorstar,
        HashSet::new(),
        konyvtar::fa_beolvas(&gyoker),
        ki,
        None,
    );
    let uj = kulso.join("utana.jpg");
    std::thread::sleep(Duration::from_millis(100));
    std::fs::write(&uj, b"uj kep").map_err(|hiba| hiba.to_string())?;
    let hatarido = Instant::now() + Duration::from_secs(15);
    while Instant::now() < hatarido {
        let Ok(eredmeny) = be.recv_timeout(Duration::from_millis(250)) else {
            continue;
        };
        if let Eredmeny::Valtozasok { valtozasok, .. } = eredmeny {
            if valtozasok.uj_kepek.contains(&uj) {
                return Ok(());
            }
        }
    }
    Err("a háttérfigyelő nem észlelte a külső mappa új képét".to_owned())
}

#[test]
fn a_futo_mappafigyelo_tovabbitja_a_csillag_be_es_kikapcsolasat() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto = album.join("kep.jpg");
    std::fs::write(&foto, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let ini = album.join(".picasa.ini");
    std::fs::write(&ini, "[kep.jpg]\n").map_err(|hiba| hiba.to_string())?;

    let elozo = konyvtar::fa_beolvas(&gyoker);
    let mut forras = AlbumForras::uj(&gyoker.join("gyorstar"));
    let (_, _, indulok) = forras.olvas(&elozo);
    assert!(indulok.is_empty(), "a kep kezdetben ne legyen csillagos");

    let ismert = konyvtar::almappak(&gyoker).into_iter().collect();
    let (ki, be) = mpsc::channel();
    let figyelo = indit_mappafigyelo(gyoker.to_path_buf(), ismert, elozo, ki, Some(forras));
    std::fs::write(&ini, "[kep.jpg]\nstar=yes\n").map_err(|hiba| hiba.to_string())?;
    csillagvaltozasig(&be, &foto, true)?;

    std::fs::write(&ini, "[kep.jpg]\n").map_err(|hiba| hiba.to_string())?;
    csillagvaltozasig(&be, &foto, false)?;

    drop(be);
    std::fs::write(&ini, "[kep.jpg]\nstar=yes\n").map_err(|hiba| hiba.to_string())?;
    let hatarido = Instant::now() + Duration::from_secs(8);
    while !figyelo.figyelo_leallt() && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(
        figyelo.figyelo_leallt(),
        "a mappafigyelo nem allt le a csatorna zarasakor"
    );
    Ok(())
}

#[test]
fn a_futo_mappafigyelo_tovabbitja_a_mappaleiras_valtozasat() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let foto = album.join("kep.jpg");
    std::fs::write(&foto, b"tesztkep").map_err(|hiba| hiba.to_string())?;
    let ini = album.join(".picasa.ini");
    std::fs::write(&ini, "[kep.jpg]\n").map_err(|hiba| hiba.to_string())?;

    let elozo = konyvtar::fa_beolvas(&gyoker);
    let mut forras = AlbumForras::uj(&gyoker.join("gyorstar"));
    let _ = forras.olvas(&elozo);

    let ismert = konyvtar::almappak(&gyoker).into_iter().collect();
    let (ki, be) = mpsc::channel();
    let _figyelo = indit_mappafigyelo(gyoker.to_path_buf(), ismert, elozo, ki, Some(forras));

    std::fs::write(&ini, "[Picasa]\ndescription=Külső leírás\n[kep.jpg]\n")
        .map_err(|hiba| hiba.to_string())?;
    leirasvaltozasig(&be, &album, Some("Külső leírás"))?;

    std::fs::write(&ini, "[kep.jpg]\n").map_err(|hiba| hiba.to_string())?;
    leirasvaltozasig(&be, &album, None)?;
    Ok(())
}

fn leirasvaltozasig(
    be: &mpsc::Receiver<Eredmeny>,
    album: &Path,
    vart: Option<&str>,
) -> Result<(), String> {
    let hatarido = std::time::Instant::now() + Duration::from_secs(8);
    while std::time::Instant::now() < hatarido {
        let maradek = hatarido.saturating_duration_since(std::time::Instant::now());
        match be.recv_timeout(maradek) {
            Ok(Eredmeny::MappaLeirasok { leirasok, .. }) => {
                if leirasok.get(album).map(String::as_str) == vart {
                    return Ok(());
                }
            }
            Ok(_) => {}
            Err(hiba) => {
                return Err(format!(
                    "a mappafigyelo nem kuldott leirasfrissitest: {hiba}"
                ));
            }
        }
    }
    Err("a mappafigyelo hataridoig nem kuldott leirasfrissitest".to_string())
}

fn csillagvaltozasig(
    be: &mpsc::Receiver<Eredmeny>,
    foto: &Path,
    csillagos: bool,
) -> Result<(), String> {
    let hatarido = std::time::Instant::now() + Duration::from_secs(8);
    while std::time::Instant::now() < hatarido {
        let maradek = hatarido.saturating_duration_since(std::time::Instant::now());
        match be.recv_timeout(maradek) {
            Ok(Eredmeny::Csillagok { kepek }) => {
                if kepek.contains(foto) == csillagos {
                    return Ok(());
                }
            }
            Ok(_) => {}
            Err(hiba) => {
                return Err(format!(
                    "a mappafigyelo nem kuldott csillagallapotot: {hiba}"
                ));
            }
        }
    }
    Err("a mappafigyelo hataridoig nem kuldott csillagallapotot".to_string())
}

#[test]
fn a_hianyo_gyoker_ismeretlen_reszfakent_megorizi_a_racsot() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = album.join("kep.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let mut elozo = pr_scan::fa_beolvas_hibaval(&gyoker).mappak;
    let mut ismert = HashSet::new();
    let (ki, be) = mpsc::channel();

    std::fs::remove_dir_all(&*gyoker).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(false)
    );

    assert_eq!(elozo.len(), 1);
    assert_eq!(elozo[0].fotok[0].ut, kep);
    assert!(matches!(be.try_recv(), Err(TryRecvError::Empty)));
    Ok(())
}

#[test]
fn a_fajlla_cserelt_gyoker_ismeretlen_reszfakent_megorizi_a_racsot() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = album.join("kep.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let mut elozo = pr_scan::fa_beolvas_hibaval(&gyoker).mappak;
    let mut ismert = HashSet::new();
    let (ki, be) = mpsc::channel();

    std::fs::remove_dir_all(&*gyoker).map_err(|hiba| hiba.to_string())?;
    std::fs::write(&*gyoker, b"nem mappa").map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(false)
    );

    assert_eq!(elozo.len(), 1);
    assert_eq!(elozo[0].fotok[0].ut, kep);
    assert!(matches!(be.try_recv(), Err(TryRecvError::Empty)));
    Ok(())
}

#[test]
fn az_ures_gyoker_ismeretlen_reszfakent_megorizi_a_racsot() -> Result<(), String> {
    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    let kep = album.join("kep.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let mut elozo = pr_scan::fa_beolvas_hibaval(&gyoker).mappak;
    let mut ismert = HashSet::new();
    let (ki, be) = mpsc::channel();

    std::fs::remove_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        mappafigyelo_lepes(&gyoker, &mut elozo, &mut ismert, &ki),
        Some(false)
    );

    assert_eq!(elozo.len(), 1);
    assert_eq!(elozo[0].fotok[0].ut, kep);
    assert!(matches!(be.try_recv(), Err(TryRecvError::Empty)));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_gyoker_atmeneti_olvashatatlansaga_megoriz_es_visszaallas_utan_nincs_tomeges_uj_kep(
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let gyoker = TesztMappa::uj()?;
    let kep = gyoker.join("kep.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let elozo = konyvtar::fa_beolvas(&gyoker);
    let eredeti_mod = std::fs::metadata(&*gyoker)
        .map_err(|hiba| hiba.to_string())?
        .permissions()
        .mode();
    std::fs::set_permissions(&*gyoker, std::fs::Permissions::from_mode(0o000))
        .map_err(|hiba| hiba.to_string())?;
    let visszaallito = EngedelyVisszaallito {
        ut: gyoker.to_path_buf(),
        mod_: eredeti_mod,
    };

    let bejaras = hibas_bejaras_engedelyhibaval(&gyoker, &gyoker)?;
    assert_eq!(bejaras.olvashatatlan_mappak.len(), 1);
    assert_eq!(bejaras.olvashatatlan_mappak[0].as_path(), &*gyoker);
    let mappak = super::mappak_egyesitese(&elozo, bejaras);
    assert!(pr_scan::kulonbseg(&elozo, &mappak).ures());

    drop(visszaallito);
    let vissza = pr_scan::fa_beolvas_hibaval(&gyoker);
    let mappak = super::mappak_egyesitese(&elozo, vissza);
    let valtozasok = pr_scan::kulonbseg(&elozo, &mappak);
    assert!(valtozasok.ures());
    assert_eq!(mappak[0].fotok[0].ut, kep);
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_almappa_atmeneti_olvashatatlansaga_csak_az_elerheto_testvereket_frissiti(
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    let masik = gyoker.join("masik");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&masik).map_err(|hiba| hiba.to_string())?;
    let regi_kep = album.join("regi.jpg");
    std::fs::write(&regi_kep, b"regi").map_err(|hiba| hiba.to_string())?;
    let elozo = konyvtar::fa_beolvas(&gyoker);
    let eredeti_mod = std::fs::metadata(&album)
        .map_err(|hiba| hiba.to_string())?
        .permissions()
        .mode();
    std::fs::set_permissions(&album, std::fs::Permissions::from_mode(0o000))
        .map_err(|hiba| hiba.to_string())?;
    let visszaallito = EngedelyVisszaallito {
        ut: album.clone(),
        mod_: eredeti_mod,
    };
    let uj_kep = masik.join("uj.jpg");
    std::fs::write(&uj_kep, b"uj").map_err(|hiba| hiba.to_string())?;

    let bejaras = hibas_bejaras_engedelyhibaval(&gyoker, &album)?;
    assert_eq!(bejaras.olvashatatlan_mappak.len(), 1);
    assert_eq!(bejaras.olvashatatlan_mappak[0], album);
    let mappak = super::mappak_egyesitese(&elozo, bejaras);
    let valtozasok = pr_scan::kulonbseg(&elozo, &mappak);
    assert_eq!(valtozasok.uj_kepek, [uj_kep]);
    assert!(valtozasok.megszunt_kepek.is_empty());

    drop(visszaallito);
    let elozo_visszaallaskor = mappak.clone();
    let vissza = pr_scan::fa_beolvas_hibaval(&gyoker);
    let mappak = super::mappak_egyesitese(&elozo_visszaallaskor, vissza);
    assert!(pr_scan::kulonbseg(&elozo_visszaallaskor, &mappak)
        .uj_kepek
        .is_empty());
    assert_eq!(
        mappak.iter().map(|mappa| mappa.fotok.len()).sum::<usize>(),
        2
    );
    Ok(())
}

#[test]
fn a_husz_ezer_fajlos_bejaras_idejet_rogziti() -> Result<(), String> {
    const FAJL_DB: usize = 20_000;
    const REFERENCIA_MS: u128 = 465;
    const MAXIMALIS_SOKSZOROS: u128 = 10;

    let gyoker = TesztMappa::uj()?;
    let album = gyoker.join("album");
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    for sorszam in 0..FAJL_DB {
        std::fs::write(album.join(format!("{sorszam:05}.jpg")), b"")
            .map_err(|hiba| hiba.to_string())?;
    }

    let kezdet = Instant::now();
    let bejaras = pr_scan::fa_beolvas_hibaval(&gyoker);
    let eltelt_ms = kezdet.elapsed().as_millis();
    let kep_db = bejaras
        .mappak
        .iter()
        .map(|mappa| mappa.fotok.len())
        .sum::<usize>();
    assert_eq!(kep_db, FAJL_DB);
    assert!(
        eltelt_ms <= REFERENCIA_MS * MAXIMALIS_SOKSZOROS,
        "a 20 000 fájlos bejárás {eltelt_ms} ms, a referencia tízszerese felett"
    );

    use std::io::Write;
    writeln!(
        std::io::stdout().lock(),
        "{FAJL_DB} fajl bejarasa: {eltelt_ms} ms"
    )
    .map_err(|hiba| hiba.to_string())?;
    Ok(())
}

#[test]
fn a_mappafigyelo_prioritast_allit_es_egy_utem_utan_lep() {
    let prioritas_allitva = Cell::new(false);
    let varakozasok = Cell::new(0);
    let lepesek = Cell::new(0);

    mappafigyelo_futas(
        || prioritas_allitva.set(true),
        |ido| {
            assert!(prioritas_allitva.get());
            assert_eq!(ido, Duration::from_secs(1));
            varakozasok.set(varakozasok.get() + 1);
        },
        || {
            assert!(prioritas_allitva.get());
            assert_eq!(varakozasok.get(), 1);
            lepesek.set(lepesek.get() + 1);
            None
        },
    );

    assert_eq!(varakozasok.get(), 1);
    assert_eq!(lepesek.get(), 1);
}

#[cfg(unix)]
struct EngedelyVisszaallito {
    ut: PathBuf,
    mod_: u32,
}

#[cfg(unix)]
impl Drop for EngedelyVisszaallito {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.ut, std::fs::Permissions::from_mode(self.mod_));
    }
}

#[cfg(unix)]
fn hibas_bejaras_engedelyhibaval(
    gyoker: &Path,
    ismeretlen_ut: &Path,
) -> Result<pr_scan::Bejaras, String> {
    let olvashatatlan = if std::fs::read_dir(ismeretlen_ut).is_err() {
        pr_scan::fa_beolvas_hibaval(gyoker).olvashatatlan_mappak
    } else {
        // Rootként a jogosultság elvételével (chmod) okozott olvasási hiba nem reprodukálható.
        // A gyerekfolyamat (uid/gid 65534) külön ellenőrzi, hogy eléri a szülőmappát és a
        // célmappára valódi PermissionDenied hibát kap.
        use std::os::unix::fs::PermissionsExt;
        use std::os::unix::process::CommandExt;
        if let Some(szulo) = gyoker.parent() {
            let _ = std::fs::set_permissions(szulo, std::fs::Permissions::from_mode(0o755));
        }
        if gyoker != ismeretlen_ut {
            std::fs::set_permissions(gyoker, std::fs::Permissions::from_mode(0o755))
                .map_err(|hiba| hiba.to_string())?;
        }
        let exe = std::env::current_exe().map_err(|hiba| hiba.to_string())?;
        let output = Command::new(exe)
            .arg("permission_scan_child")
            .env("PICARUST_PERMISSION_SCAN_PATH", ismeretlen_ut)
            .env("PICARUST_PERMISSION_SCAN_ROOT", gyoker)
            .uid(65534)
            .gid(65534)
            .output()
            .map_err(|hiba| hiba.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "a jogosultsági próbagyerek nem észlelte a hibát (stdout: {}, stderr: {})",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        vec![ismeretlen_ut.to_path_buf()]
    };
    let mut bejaras = pr_scan::fa_beolvas_hibaval(gyoker);
    bejaras
        .mappak
        .retain(|mappa| mappa.ut != ismeretlen_ut && !mappa.ut.starts_with(ismeretlen_ut));
    bejaras.olvashatatlan_mappak = olvashatatlan;
    Ok(bejaras)
}

#[cfg(unix)]
#[test]
fn permission_scan_child() -> Result<(), String> {
    let Ok(ut) = std::env::var("PICARUST_PERMISSION_SCAN_PATH") else {
        return Ok(());
    };
    let ut = PathBuf::from(ut);
    let szulo = ut
        .parent()
        .ok_or_else(|| format!("a célmappának nincs szülője: {}", ut.display()))?;
    std::fs::read_dir(szulo).map_err(|hiba| {
        format!(
            "a gyerekfolyamat nem éri el a szülőmappát ({}): {hiba}",
            szulo.display()
        )
    })?;
    let adat = std::fs::symlink_metadata(&ut).map_err(|hiba| {
        format!(
            "a gyerekfolyamat nem éri el a célmappát ({}): {hiba}",
            ut.display()
        )
    })?;
    assert!(adat.is_dir(), "a célútvonal nem mappa: {}", ut.display());
    match std::fs::read_dir(&ut) {
        Ok(_) => {
            return Err(format!(
                "a célmappa olvasható maradt a gyerekfolyamatban: {}",
                ut.display()
            ));
        }
        Err(hiba) => assert_eq!(
            hiba.kind(),
            std::io::ErrorKind::PermissionDenied,
            "a célmappára nem PermissionDenied hiba érkezett ({}): {hiba}",
            ut.display()
        ),
    }

    let gyoker = std::env::var("PICARUST_PERMISSION_SCAN_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| ut.clone());
    if gyoker != ut {
        std::fs::read_dir(&gyoker).map_err(|hiba| {
            format!(
                "a gyerekfolyamat nem éri el a gyökérkönyvtárat ({}): {hiba}",
                gyoker.display()
            )
        })?;
        let bejaras = pr_scan::fa_beolvas_hibaval(&gyoker);
        assert_eq!(bejaras.olvashatatlan_mappak, [ut]);
    } else {
        let bejaras = pr_scan::fa_beolvas_hibaval(&ut);
        assert_eq!(bejaras.olvashatatlan_mappak, [ut]);
    }
    Ok(())
}
