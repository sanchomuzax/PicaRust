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

fn varj_feltetelre(
    proba: &mut Proba,
    mut feltetel: impl FnMut(&Proba) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(15);
    while Instant::now() < hatarido {
        proba.kezelo.utem(&proba.app);
        rajzol(proba);
        if feltetel(proba) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("időtúllépés a felületi állapot várakozásakor".to_owned())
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
    let lib = alap.mappa("Képtár")?;
    let gyorstar = alap.mappa("gyorstar")?;
    let nyari = lib.join("Nyári");
    let hasonlok = lib.join("Hasonlók");
    masol_minta("a1.jpg", &nyari.join("eredeti_a.jpg"))?;
    masol_minta("a2.jpg", &nyari.join("masolat_a.jpg"))?;
    masol_minta("b1.jpg", &nyari.join("egyedi.jpg"))?;
    masol_minta("c1.png", &hasonlok.join("h1.png"))?;
    masol_minta("c2_mod.jpg", &hasonlok.join("h2.jpg"))?;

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
    varj_a_keresesre(&mut proba)?;
    kattints_a_keresesre(&mut proba);
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 1
    })?;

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
