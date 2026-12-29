//! A Duplikátum-kereső teljes felületi próbái (#630): valódi menünyitás, hatókör-választás,
//! keresés háttérszálon, megtartandó kép kiválasztása, áthelyezés és kukába törlés azonnali
//! index- és rácsfrissítéssel, ±5 px ablakmagasság-eltolással is.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pr_index::Index;
use slint::{ComponentHandle, Model, Rgb8Pixel};

use super::super::racs_tesztek::Proba;
use super::super::InduloAllapot;
use crate::duplikatum_felulet::elhelyezes::Elhelyezes;
use crate::felulet_generalt::DuplikatumAllapot;
use crate::munkasok::INDEX_FAJL;
use crate::racsmodell::Allapot;

struct TesztKonyvtar(PathBuf);

impl TesztKonyvtar {
    fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let idx = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-dedup-ui-{nev}-{}-{idx}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }

    fn mappa(&self, nev: &str) -> Result<PathBuf, String> {
        let ut = self.0.join(nev);
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(ut)
    }
}

impl Drop for TesztKonyvtar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn minta_ut(fajl: &str) -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    Ok(gyoker
        .join("crates/pr-app/referencia/picasapy-dedup/minta")
        .join(fajl))
}

fn masol_minta(minta: &str, cel: &Path) -> Result<(), String> {
    if let Some(szulo) = cel.parent() {
        fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    fs::copy(minta_ut(minta)?, cel).map_err(|h| h.to_string())?;
    Ok(())
}

fn rajzol(proba: &Proba) {
    // a program eseményhurka futtatja a Slint `changed` kezelőit; a próbában kézzel kell
    slint::platform::update_timers_and_animations();
    let meret = proba.ablak.size();
    let szel = meret.width as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * (meret.height as usize)];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|r| {
        r.render(&mut puffer, szel);
    });
}

fn hely(proba: &Proba) -> Elhelyezes {
    let meret = proba.ablak.size();
    Elhelyezes::az_ablakban(meret.width, meret.height)
}

fn lista_hely(proba: &Proba) -> (f32, f32) {
    let hatokor = proba.app.global::<DuplikatumAllapot>().get_hatokor_index();
    hely(proba).lista(hatokor)
}

fn kattints_a_bezarasra(proba: &mut Proba) {
    let (x, y) = hely(proba).bezaras_gomb();
    proba.kattint(x, y, &[]);
}

fn varj_feltetelre(proba: &mut Proba, feltetel: impl FnMut(&Proba) -> bool) -> Result<(), String> {
    varj_ideig(proba, Duration::from_secs(15), feltetel)
}

fn varj_ideig(
    proba: &mut Proba,
    ido: Duration,
    mut feltetel: impl FnMut(&Proba) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + ido;
    while Instant::now() < hatarido {
        proba.kezelo.utem(&proba.app);
        rajzol(proba);
        if feltetel(proba) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let g = proba.app.global::<DuplikatumAllapot>();
    Err(format!(
        "időtúllépés: keres={}, haladás={:?}, csoport={}, hiba={:?}",
        g.get_keres_folyamatban(),
        g.get_haladas_szoveg(),
        g.get_csoportok().row_count(),
        g.get_hiba_szoveg()
    ))
}

fn valodi_eszközok_duplikatum_menu(proba: &mut Proba) -> Result<(), String> {
    proba.menupont_kattintas("menuTools", "menuToolsDedupManager")
}

fn varj_a_keresesre(proba: &mut Proba) -> Result<(), String> {
    varj_feltetelre(proba, |p| {
        !p.app.global::<DuplikatumAllapot>().get_keres_folyamatban()
    })
}

/// A hatókör-választó `index`. tételére kattint (előbb megvárja a futó keresést).
fn valassz_hatokort(proba: &mut Proba, index: i32) -> Result<(), String> {
    varj_a_keresesre(proba)?;
    let (hx, hy) = hely(proba).hatokor();
    proba.kattint(hx, hy, &[]);
    rajzol(proba);
    let (ox, oy) = hely(proba).opcio(index);
    proba.kattint(ox, oy, &[]);
    rajzol(proba);
    Ok(())
}

fn kattints_a_keresesre(proba: &mut Proba) {
    let (kx, ky) = hely(proba).kereses_gomb();
    proba.kattint(kx, ky, &[]);
}

fn keresd_a_teljes_konyvtarat(proba: &mut Proba, csoport_db: usize) -> Result<(), String> {
    valassz_hatokort(proba, 2)?;
    kattints_a_keresesre(proba);
    varj_feltetelre(proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == csoport_db
    })
}

/// A `csoport`. kártya „Többi áthelyezése” gombjára kattint.
fn kattints_az_athelyezesre(proba: &mut Proba, csoport: usize) {
    let (lx, ly) = lista_hely(proba);
    proba.kattint(
        lx + 8.0 + 139.0,
        ly + 172.0 * csoport as f32 + 125.0 + 14.5,
        &[],
    );
}

fn betolt_keptar(
    magassag: u32,
    alap: &TesztKonyvtar,
    kuka: Option<PathBuf>,
) -> Result<(Proba, PathBuf, PathBuf), String> {
    betolt(magassag, alap, kuka, |lib| {
        let nyari = lib.join("Nyári");
        let hasonlok = lib.join("Hasonlók");
        masol_minta("a1.jpg", &nyari.join("eredeti_a.jpg"))?;
        masol_minta("a2.jpg", &nyari.join("masolat_a.jpg"))?;
        masol_minta("b1.jpg", &nyari.join("egyedi.jpg"))?;
        masol_minta("c1.png", &hasonlok.join("h1.png"))?;
        masol_minta("c2_mod.jpg", &hasonlok.join("h2.jpg"))
    })
}

/// A `keszit` által feltöltött képtár indexelve, betöltött főablakkal.
fn betolt(
    magassag: u32,
    alap: &TesztKonyvtar,
    kuka: Option<PathBuf>,
    keszit: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(Proba, PathBuf, PathBuf), String> {
    let lib = alap.mappa("Képtár")?;
    let gyorstar = alap.mappa("gyorstar")?;
    keszit(&lib)?;
    crate::athelyezes::tesztek::datumozas_utvonal_szerint(&lib)?;

    let mappak = pr_scan::fa_beolvas(&lib);
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index.frissit(&mappak).map_err(|h| h.to_string())?;

    let mut proba = Proba::uj(magassag)?;
    proba.kezelo.duplikatum.teszt_kuka_beallit(kuka);
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba.kezelo.gyorstar = Some(gyorstar.clone());
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&lib), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(15))?;
    Ok((proba, lib, gyorstar))
}

#[test]
fn valodi_ut_menu_kereses_megtartas_athelyezes_675() -> Result<(), String> {
    valodi_ut(675)
}

#[test]
fn valodi_ut_menu_kereses_megtartas_athelyezes_680() -> Result<(), String> {
    valodi_ut(680)
}

#[test]
fn valodi_ut_menu_kereses_megtartas_athelyezes_685() -> Result<(), String> {
    valodi_ut(685)
}

/// Menü, hatókör, keresés, megtartandó kép, áthelyezés és bezárás valódi kattintásokkal.
/// A próbák magasságonként külön futnak: egy tesztszálon egyszer állítható be platform.
fn valodi_ut(magassag: u32) -> Result<(), String> {
    let alap = TesztKonyvtar::uj(&format!("ut-{magassag}"))?;
    let (mut proba, lib, gyorstar) = betolt_keptar(magassag, &alap, None)?;
    let eredeti_a = lib.join("Nyári").join("eredeti_a.jpg");
    let masolat_a = lib.join("Nyári").join("masolat_a.jpg");

    valodi_eszközok_duplikatum_menu(&mut proba)?;
    assert!(
        proba.app.global::<DuplikatumAllapot>().get_nyitva(),
        "a párbeszéd nem nyílt meg ({magassag}px)"
    );
    assert_eq!(
        proba
            .app
            .global::<DuplikatumAllapot>()
            .get_kijeloles_felirat()
            .as_str(),
        "Kijelölt képek (nincs)"
    );
    varj_a_keresesre(&mut proba)?;

    // Hatókör váltása Teljes könyvtárra valódi kattintással.
    valassz_hatokort(&mut proba, 2)?;
    assert_eq!(
        proba.app.global::<DuplikatumAllapot>().get_hatokor_index(),
        2
    );

    // Keresés indítása a gombon kattintva.
    kattints_a_keresesre(&mut proba);
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 2
    })?;

    let csoportok = proba.app.global::<DuplikatumAllapot>().get_csoportok();
    let elso_csoport = csoportok.row_data(0).ok_or("hiányzó 0. csoport")?;
    assert_eq!(elso_csoport.cim.as_str(), "Pontos duplikátumok (2 kép)");
    let masodik_csoport = csoportok.row_data(1).ok_or("hiányzó 1. csoport")?;
    assert!(
        masodik_csoport
            .cim
            .as_str()
            .starts_with("Hasonló képek (2, távolság:"),
        "{}",
        masodik_csoport.cim
    );

    // Az 1. helyen lévő (`eredeti_a.jpg`) helyett a 2. (`masolat_a.jpg`) kiválasztása megtartásra.
    rajzol(&proba);
    let (lx, ly) = lista_hely(&proba);
    proba.kattint(lx + 8.0 + 78.0 + 36.0, ly + 31.0 + 36.0, &[]);
    let friss_csoport = proba
        .app
        .global::<DuplikatumAllapot>()
        .get_csoportok()
        .row_data(0)
        .ok_or("hiányzó friss csoport")?;
    assert_eq!(friss_csoport.kivalasztott, 1);

    // Többi áthelyezése a Duplikátumok mappába.
    proba.kattint(lx + 8.0 + 139.0, ly + 125.0 + 14.5, &[]);
    varj_feltetelre(&mut proba, |p| {
        p.app
            .global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count()
            == 1
            && p.kezelo
                .allapot
                .borrow()
                .fotok
                .iter()
                .any(|f| f.ut.ends_with(Path::new("Duplikátumok/eredeti_a.jpg")))
    })?;

    assert!(!eredeti_a.exists());
    assert!(masolat_a.is_file());
    assert!(lib
        .join("Nyári")
        .join("Duplikátumok")
        .join("eredeti_a.jpg")
        .is_file());
    assert!(!proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .any(|f| f.ut == eredeti_a));

    let idx = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    let index_kepek = idx.osszes_kep(true).map_err(|h| h.to_string())?;
    assert!(index_kepek
        .iter()
        .any(|k| k.ut == lib.join("Nyári").join("Duplikátumok").join("eredeti_a.jpg")));
    assert!(!index_kepek.iter().any(|k| k.ut == eredeti_a));

    // Bezárás gomb valódi kattintása.
    kattints_a_bezarasra(&mut proba);
    assert!(!proba.app.global::<DuplikatumAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn a_torles_kukaba_frissiti_az_indexet_es_a_racsot_es_ures_uzenet_megjelenik() -> Result<(), String>
{
    let alap = TesztKonyvtar::uj("kuka")?;
    let kuka = alap.mappa("Kuka")?;
    let lib = alap.mappa("Képtár")?;
    let gyorstar = alap.mappa("gyorstar")?;
    let mappa = lib.join("Mappa");
    masol_minta("a1.jpg", &mappa.join("egyik.jpg"))?;
    masol_minta("a2.jpg", &mappa.join("masik.jpg"))?;

    let mappak = pr_scan::fa_beolvas(&lib);
    let mut index = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    index.frissit(&mappak).map_err(|h| h.to_string())?;

    let mut proba = Proba::uj(680)?;
    proba
        .kezelo
        .duplikatum
        .teszt_kuka_beallit(Some(kuka.clone()));
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba.kezelo.gyorstar = Some(gyorstar.clone());
    proba
        .kezelo
        .olvasd_be(&gyorstar, std::slice::from_ref(&lib), true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(15))?;

    valodi_eszközok_duplikatum_menu(&mut proba)?;
    keresd_a_teljes_konyvtarat(&mut proba, 1)?;

    let (lx, ly) = lista_hely(&proba);
    proba.kattint(lx + 294.0 + 74.0, ly + 125.0 + 14.5, &[]);

    varj_feltetelre(&mut proba, |p| {
        p.app
            .global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count()
            == 0
            && p.kezelo.allapot.borrow().fotok.len() == 1
    })?;

    assert!(
        proba.app.global::<DuplikatumAllapot>().get_nincs_talalat(),
        "az utolsó csoport feloldása után hiányzik az üres üzenet"
    );
    assert!(mappa.join("egyik.jpg").is_file());
    assert!(!mappa.join("masik.jpg").exists());
    assert!(kuka.join("files").join("masik.jpg").is_file());
    assert!(kuka.join("info").join("masik.jpg.trashinfo").is_file());

    let idx = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    assert_eq!(idx.osszes_kep(true).map_err(|h| h.to_string())?.len(), 1);

    // Újabb keresés: nincs találat üzenet látszik.
    kattints_a_keresesre(&mut proba);
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_nincs_talalat()
    })?;
    Ok(())
}

#[test]
fn a_kijeloles_hatokor_es_a_gyorstar_betoltes_mukodik() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("kijelolt")?;
    let (mut proba, lib, gyorstar) = betolt_keptar(680, &alap, None)?;

    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[slint::platform::Key::Control])?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;

    let d = proba.app.global::<DuplikatumAllapot>();
    assert_eq!(d.get_kijeloles_felirat().as_str(), "Kijelölt képek (2)");
    assert_eq!(d.get_hatokor_index(), 0);

    varj_a_keresesre(&mut proba)?;
    kattints_a_keresesre(&mut proba);
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 1
    })?;

    // Ellenőrizzük, hogy a gyorsítótárba (`photo_hashes`) elmentődtek a kiszámolt kulcsok és dHash-ek.
    let kijeloltek: Vec<PathBuf> = {
        let a = proba.kezelo.allapot.borrow();
        let ut = |id: usize| a.fotok.get(id).map(|foto| foto.ut.clone());
        proba.kijelolt().into_iter().filter_map(ut).collect()
    };
    let idx = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    let kulcsok: Vec<_> = idx
        .kepek_mappa_alatt(&lib, true)
        .map_err(|h| h.to_string())?
        .into_iter()
        .filter(|k| kijeloltek.contains(&k.ut))
        .map(|k| (k.ut, k.mtime_ns, k.meret))
        .collect();
    assert_eq!(kulcsok.len(), 2);
    let dhashek = idx.dhashek_betoltese(&kulcsok).map_err(|h| h.to_string())?;
    assert_eq!(dhashek.len(), 2);
    Ok(())
}

#[test]
fn megnyitaskor_a_kereses_magatol_elindul() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("auto")?;
    let (mut proba, _lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[slint::platform::Key::Control])?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    // a Keresés gombra nem kattintunk
    varj_feltetelre(&mut proba, |p| {
        p.app
            .global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count()
            > 0
    })
}

#[test]
fn a_bezaras_a_futo_athelyezes_alatt_nem_ragasztja_be_a_muveleteket() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("beragad")?;
    let (mut proba, lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    let athelyezett = lib.join("Nyári").join("Duplikátumok").join("masolat_a.jpg");

    valodi_eszközok_duplikatum_menu(&mut proba)?;
    keresd_a_teljes_konyvtarat(&mut proba, 2)?;
    kattints_az_athelyezesre(&mut proba, 0);
    // bezárás, mielőtt a háttérszál végezne
    kattints_a_bezarasra(&mut proba);
    assert!(!proba.app.global::<DuplikatumAllapot>().get_nyitva());
    varj_feltetelre(&mut proba, |p| {
        p.kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|f| f.ut == athelyezett)
    })?;

    // a következő művelet sem maradhat el némán (a menüsor címe egy próbában csak egyszer
    // jelenti a helyét, ezért itt a menüparancs hívását ismételjük)
    proba
        .app
        .global::<DuplikatumAllapot>()
        .invoke_nyitas_kerve();
    proba.kezelo.utem(&proba.app);
    keresd_a_teljes_konyvtarat(&mut proba, 2)?;
    kattints_az_athelyezesre(&mut proba, 1);
    varj_feltetelre(&mut proba, |p| {
        p.app
            .global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count()
            == 1
    })
}

#[test]
fn a_nyitott_ablak_alatt_a_billentyuk_nem_hatnak_a_racsra() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("modalis")?;
    let (mut proba, _lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    proba.kep_kattintas(0, &[])?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    varj_a_keresesre(&mut proba)?;

    proba.billentyu(slint::platform::Key::Escape);
    assert_eq!(proba.kijelolt(), vec![0], "az Esc a takart rácson hatott");
    // a PicasaPy ablakát az Esc nem zárja
    assert!(proba.app.global::<DuplikatumAllapot>().get_nyitva());
    proba.ctrl_a();
    assert_eq!(proba.kijelolt(), vec![0], "a Ctrl+A a takart rácson hatott");
    Ok(())
}

#[test]
fn ketnel_kevesebb_kijelolt_kepnel_figyelmeztet_es_nem_keres() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("egy-kep")?;
    let (mut proba, _lib, _gyorstar) = betolt_keptar(680, &alap, None)?;
    proba.kep_kattintas(0, &[])?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    assert_eq!(
        proba
            .app
            .global::<DuplikatumAllapot>()
            .get_kijeloles_felirat()
            .as_str(),
        "Kijelölt képek (nincs)"
    );
    valassz_hatokort(&mut proba, 0)?;
    let csoportok_elotte = proba
        .app
        .global::<DuplikatumAllapot>()
        .get_csoportok()
        .row_count();
    kattints_a_keresesre(&mut proba);
    let g = proba.app.global::<DuplikatumAllapot>();
    assert_eq!(
        g.get_hiba_szoveg().as_str(),
        "Jelölj ki legalább két képet a rácsban, vagy válassz másik hatókört."
    );
    assert!(!g.get_keres_folyamatban(), "elindult a keresés");
    assert_eq!(g.get_csoportok().row_count(), csoportok_elotte);
    Ok(())
}

fn gorgess(proba: &Proba, x: f32, y: f32, delta_y: f32) {
    proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
            position: slint::LogicalPosition::new(x, y),
            delta_x: 0.0,
            delta_y,
        });
}

fn tarolt_lenyomatok(gyorstar: &Path, lib: &Path) -> Result<usize, String> {
    let idx = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    let kulcsok: Vec<_> = idx
        .kepek_mappa_alatt(lib, true)
        .map_err(|h| h.to_string())?
        .into_iter()
        .map(|k| (k.ut, k.mtime_ns, k.meret))
        .collect();
    let lenyomatok = idx.dhashek_betoltese(&kulcsok).map_err(|h| h.to_string())?;
    Ok(lenyomatok.len())
}

fn csoport_meretek(proba: &Proba) -> Vec<usize> {
    let csoportok = proba.app.global::<DuplikatumAllapot>().get_csoportok();
    csoportok.iter().map(|cs| cs.kepek.row_count()).collect()
}

/// Egy folytatható keresés a valódi Mégse gombbal; a takart rács közben nem görög.
#[test]
fn a_megse_gomb_leallitja_a_keresest_es_a_kovetkezo_folytatja() -> Result<(), String> {
    const DARAB: usize = 200;
    let alap = TesztKonyvtar::uj("megse")?;
    let (mut proba, lib, gyorstar) = betolt(680, &alap, None, |lib| {
        let bajtok = fs::read(minta_ut("a1.jpg")?).map_err(|h| h.to_string())?;
        for i in 0..DARAB {
            // eltérő méret: a bájtra azonos réteg nem olvas, csak a lenyomat dolgozik
            let mut sajat = bajtok.clone();
            sajat.resize(bajtok.len() + i, 0);
            fs::write(lib.join(format!("k{i:03}.jpg")), sajat).map_err(|h| h.to_string())?;
        }
        Ok(())
    })?;
    // két kijelölt kép: a megnyitáskor induló keresés csak ezt a kettőt elemzi
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[slint::platform::Key::Control])?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    valassz_hatokort(&mut proba, 2)?;
    kattints_a_keresesre(&mut proba);
    // kirajzolás nélkül vár: az elemzés rövidebb lehet, mint egy teljes hibakereső kirajzolás
    let hatarido = Instant::now() + Duration::from_secs(15);
    while !proba
        .app
        .global::<DuplikatumAllapot>()
        .get_haladas_szoveg()
        .starts_with("Képek elemzése")
    {
        if Instant::now() > hatarido {
            return Err("az elemzés haladása nem látszott".to_owned());
        }
        std::thread::sleep(Duration::from_millis(1));
        proba.kezelo.utem(&proba.app);
    }
    let (mx, my) = hely(&proba).megse_gomb(2);
    proba.kattint(mx, my, &[]);
    varj_a_keresesre(&mut proba)?;
    assert_eq!(
        csoport_meretek(&proba),
        [2],
        "a Mégse a kijelölt pár korábbi találatát hagyja meg"
    );
    let reszben = tarolt_lenyomatok(&gyorstar, &lib)?;
    assert!(
        reszben > 2 && reszben < DARAB,
        "részleges elemzés várt: {reszben}"
    );

    kattints_a_keresesre(&mut proba);
    varj_ideig(&mut proba, Duration::from_secs(120), |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && csoport_meretek(p) == [DARAB]
    })?;
    assert_eq!(tarolt_lenyomatok(&gyorstar, &lib)?, DARAB);
    Ok(())
}

/// A párbeszéd melletti görgetés nem éri el a takart rácsot.
#[test]
fn a_nyitott_ablak_melletti_gorgetes_nem_mozgatja_a_racsot() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("gorgetes")?;
    let (mut proba, _lib, _gyorstar) = betolt(680, &alap, None, |lib| {
        for i in 0..60 {
            masol_minta("a1.jpg", &lib.join(format!("k{i:02}.jpg")))?;
        }
        Ok(())
    })?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    rajzol(&proba);
    gorgess(&proba, 900.0, 400.0, -300.0);
    rajzol(&proba);
    assert_eq!(
        proba.app.get_gorgetes(),
        0.0,
        "a görgetés átjutott a rácsra"
    );

    // ellenpróba: bezárás után ugyanez a görgetés mozgatja a rácsot
    kattints_a_bezarasra(&mut proba);
    rajzol(&proba);
    gorgess(&proba, 900.0, 400.0, -300.0);
    rajzol(&proba);
    assert!(
        proba.app.get_gorgetes() != 0.0,
        "a próba görgetése semmit sem mozgat"
    );
    Ok(())
}

/// A lista alján feloldott csoport után a megmaradtak a tetejétől látszanak.
#[test]
fn a_lista_rovidulese_utan_a_maradek_csoportok_a_tetejen_latszanak() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("rovidul")?;
    let (mut proba, _lib, _gyorstar) = betolt(680, &alap, None, |lib| {
        for (minta, torzs, kit) in [
            ("a1.jpg", "a", "jpg"),
            ("b1.jpg", "b", "jpg"),
            ("c1.png", "c1", "png"),
            ("c2_mod.jpg", "c2", "jpg"),
        ] {
            masol_minta(minta, &lib.join(format!("{torzs}.{kit}")))?;
            masol_minta(minta, &lib.join(format!("{torzs}_m.{kit}")))?;
        }
        Ok(())
    })?;
    valodi_eszközok_duplikatum_menu(&mut proba)?;
    keresd_a_teljes_konyvtarat(&mut proba, 5)?;

    rajzol(&proba);
    let (lx, ly) = lista_hely(&proba);
    gorgess(&proba, lx + 300.0, ly + 100.0, -5000.0);
    rajzol(&proba);
    // az utolsó, négyképes hasonló csoport gombja: a feloldás három csoportot szüntet meg
    proba.kattint(lx + 8.0 + 139.0, ly + 184.0 + 125.0 + 14.5, &[]);
    varj_feltetelre(&mut proba, |p| {
        p.app
            .global::<DuplikatumAllapot>()
            .get_csoportok()
            .row_count()
            == 2
    })?;
    rajzol(&proba);
    proba.kattint(lx + 8.0 + 78.0 + 36.0, ly + 31.0 + 36.0, &[]);
    let elso = proba
        .app
        .global::<DuplikatumAllapot>()
        .get_csoportok()
        .row_data(0)
        .ok_or("hiányzó 0. csoport")?;
    assert_eq!(elso.kivalasztott, 1, "a lista a tartalom alatt maradt");
    Ok(())
}

/// A PicasaPy `showAlbum` megtartja a mappát, ezért album-nézetben is a korábban választott
/// mappa a keresés helye, nem az album első mappája.
#[test]
fn album_nezetben_a_mappa_hatokor_a_korabban_valasztott_mappat_keresi() -> Result<(), String> {
    let alap = TesztKonyvtar::uj("album")?;
    let (mut proba, lib, _gyorstar) = betolt(680, &alap, None, |lib| {
        masol_minta("a1.jpg", &lib.join("A").join("a.jpg"))?;
        masol_minta("a2.jpg", &lib.join("A").join("a_m.jpg"))?;
        masol_minta("b1.jpg", &lib.join("B").join("b.jpg"))?;
        masol_minta("b1.jpg", &lib.join("B").join("b_m.jpg"))
    })?;
    let b_kep = proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|f| f.ut.starts_with(lib.join("B")))
        .ok_or("nincs kép a B mappában")?;
    proba.kep_kattintas(b_kep, &[])?;

    let adatok = crate::albumlista::AlbumMappaAdat {
        albumok: vec![crate::albumlista::AlbumDefinicio::uj("alb-a", Some("A"))],
        fotok: ["a.jpg", "a_m.jpg"]
            .into_iter()
            .map(|nev| crate::albumlista::AlbumFotoAdat {
                ut: lib.join("A").join(nev),
                modositva_ns: 0,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: vec!["alb-a".to_owned()],
                albumorder: None,
            })
            .collect(),
    };
    let oldalsav = std::rc::Rc::clone(&proba.kezelo.oldalsav_kezelo);
    let modell = std::rc::Rc::clone(&proba.kezelo.modell);
    oldalsav
        .borrow_mut()
        .albumok
        .alkalmaz(&proba.app, crate::albumlista::osszeallit(&[adatok], 0));
    oldalsav.borrow_mut().albumok.album_valasztas(
        &proba.app,
        &mut proba.kezelo.allapot.borrow_mut(),
        &mut proba.kezelo.kijeloles,
        &modell,
        "alb-a",
    );
    assert_eq!(
        proba.kezelo.allapot.borrow().lathato_db(),
        2,
        "nem album-nézet"
    );

    valodi_eszközok_duplikatum_menu(&mut proba)?;
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 1
    })?;
    let csoport = proba
        .app
        .global::<DuplikatumAllapot>()
        .get_csoportok()
        .row_data(0)
        .ok_or("hiányzó csoport")?;
    let utak: Vec<String> = csoport.kepek.iter().map(|k| k.ut.to_string()).collect();
    assert!(
        utak.iter()
            .all(|ut| Path::new(ut).starts_with(lib.join("B"))),
        "nem a választott mappában keresett: {utak:?}"
    );
    Ok(())
}

#[path = "duplikatum_felulet_660_tesztek.rs"]
mod jegy_660;

#[path = "duplikatum_lenyilo_tesztek.rs"]
mod lenyilo;
