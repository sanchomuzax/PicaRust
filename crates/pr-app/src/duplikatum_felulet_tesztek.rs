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

use super::racs_tesztek::Proba;
use super::InduloAllapot;
use crate::munkasok::INDEX_FAJL;
use crate::racsmodell::Allapot;
use crate::{DuplikatumAllapot, MenuAllapot};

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

fn varj_feltetelre(proba: &mut Proba, mut feltetel: impl FnMut(&Proba) -> bool) -> Result<(), String> {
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
    rajzol(proba);
    let menu = proba.app.global::<MenuAllapot>();
    menu.invoke_nyisd(6);
    rajzol(proba);

    let eszkozok_panel = usize::try_from(menu.get_nyitott())
        .map_err(|_| "nem nyílt meg az Eszközök menü".to_owned())?;
    let (kiserleti_sor, kiserleti_panel) = {
        let panel_adat = menu
            .get_panelek()
            .row_data(eszkozok_panel)
            .ok_or("hiányzik az Eszközök menü panelje")?;
        let sor = panel_adat
            .tetelek
            .iter()
            .position(|t| t.azonosito == "menuToolsExperimental")
            .ok_or("hiányzik a Kísérleti almenü")?;
        let almenu = usize::try_from(
            panel_adat
                .tetelek
                .row_data(sor)
                .ok_or("hiányzik a sor")?
                .almenu,
        )
        .map_err(|_| "a Kísérleti tételnek nincs almenüje".to_owned())?;
        (sor, almenu)
    };
    let (_, _, kx, ky, ksz, km) = proba
        .menupontok
        .borrow()
        .iter()
        .rfind(|m| usize::try_from(m.0).ok() == Some(eszkozok_panel) && usize::try_from(m.1).ok() == Some(kiserleti_sor))
        .copied()
        .ok_or("a Kísérleti menüpont nem rajzolódott ki")?;
    proba.kattint(kx + ksz / 2.0, ky + km / 2.0, &[]);
    rajzol(proba);

    let dedup_sor = {
        let panel_adat = menu
            .get_panelek()
            .row_data(kiserleti_panel)
            .ok_or("hiányzik a Kísérleti almenü panelje")?;
        panel_adat
            .tetelek
            .iter()
            .position(|t| t.azonosito == "menuToolsDedupManager")
            .ok_or("hiányzik a Másodpéldányok kezelése… tétel")?
    };
    let (_, _, dx, dy, dsz, dm) = proba
        .menupontok
        .borrow()
        .iter()
        .rfind(|m| usize::try_from(m.0).ok() == Some(kiserleti_panel) && usize::try_from(m.1).ok() == Some(dedup_sor))
        .copied()
        .ok_or("a Másodpéldányok kezelése menüpont nem rajzolódott ki")?;
    proba.kattint(dx + dsz / 2.0, dy + dm / 2.0, &[]);
    rajzol(proba);
    Ok(())
}

fn betolt_keptar(magassag: u32, alap: &TesztKonyvtar, kuka: Option<PathBuf>) -> Result<(Proba, PathBuf, PathBuf), String> {
    let lib = alap.mappa("Képtár")?;
    let gyorstar = alap.mappa("gyorstar")?;
    let nyari = lib.join("Nyári");
    let hasonlok = lib.join("Hasonlók");
    masol_minta("a1.jpg", &nyari.join("eredeti_a.jpg"))?;
    masol_minta("a2.jpg", &nyari.join("masolat_a.jpg"))?;
    masol_minta("e_mas.png", &nyari.join("egyedi.png"))?;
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
    proba.kezelo.olvasd_be(&gyorstar, &[lib.clone()], true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(15))?;
    Ok((proba, lib, gyorstar))
}

#[test]
fn valodi_ut_menu_hatokor_kereses_megtartas_es_athelyezes_mindharom_magassaggal() -> Result<(), String> {
    for magassag in [675_u32, 680, 685] {
        let alap = TesztKonyvtar::uj(&format!("ut-{magassag}"))?;
        let (mut proba, lib, gyorstar) = betolt_keptar(magassag, &alap, None)?;
        let eredeti_a = lib.join("Nyári").join("eredeti_a.jpg");
        let masolat_a = lib.join("Nyári").join("masolat_a.jpg");

        valodi_eszközok_duplikatum_menu(&mut proba)?;
        let d = proba.app.global::<DuplikatumAllapot>();
        assert!(d.get_nyitva(), "a párbeszéd nem nyílt meg ({magassag}px)");
        assert_eq!(d.get_kijeloles_felirat().as_str(), "Kijelölt képek (nincs)");

        // Hatókör váltása Teljes könyvtárra valódi kattintással.
        let hx = proba.app.get_duplikatum_hatokor_kozep_x();
        let hy = proba.app.get_duplikatum_hatokor_kozep_y();
        proba.kattint(hx, hy, &[]);
        rajzol(&proba);
        let ox = proba.app.get_duplikatum_opcio_alap_x();
        let oy = proba.app.get_duplikatum_opcio_elso_y()
            + 2.0 * proba.app.get_duplikatum_opcio_lepes_y();
        proba.kattint(ox, oy, &[]);
        rajzol(&proba);
        assert_eq!(d.get_hatokor_index(), 2);

        // Keresés indítása a gombon kattintva.
        let kx = proba.app.get_duplikatum_kereses_gomb_kozep_x();
        let ky = proba.app.get_duplikatum_kereses_gomb_kozep_y();
        proba.kattint(kx, ky, &[]);
        varj_feltetelre(&mut proba, |p| {
            let g = p.app.global::<DuplikatumAllapot>();
            !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 2
        })?;

        let elso_csoport = d.get_csoportok().row_data(0).ok_or("hiányzó 0. csoport")?;
        assert_eq!(elso_csoport.cim.as_str(), "Pontos duplikátumok (2 kép)");
        let masodik_csoport = d.get_csoportok().row_data(1).ok_or("hiányzó 1. csoport")?;
        assert!(
            masodik_csoport.cim.as_str().starts_with("Hasonló képek (2, távolság:"),
            "{}",
            masodik_csoport.cim
        );

        // Az 1. helyen lévő (`eredeti_a.jpg`) helyett a 2. (`masolat_a.jpg`) kiválasztása megtartásra.
        let lx = proba.app.get_duplikatum_lista_x();
        let ly = proba.app.get_duplikatum_lista_y();
        proba.kattint(lx + 8.0 + 78.0 + 36.0, ly + 31.0 + 36.0, &[]);
        let friss_csoport = d.get_csoportok().row_data(0).ok_or("hiányzó friss csoport")?;
        assert_eq!(friss_csoport.kivalasztott, 1);

        // Többi áthelyezése a Duplikátumok mappába.
        proba.kattint(lx + 8.0 + 139.0, ly + 125.0 + 14.5, &[]);
        varj_feltetelre(&mut proba, |p| {
            p.app.global::<DuplikatumAllapot>().get_csoportok().row_count() == 1
                && p.kezelo
                    .allapot
                    .borrow()
                    .fotok
                    .iter()
                    .any(|f| f.ut.ends_with(Path::new("Duplikátumok/eredeti_a.jpg")))
        })?;

        assert!(!eredeti_a.exists());
        assert!(masolat_a.is_file());
        assert!(lib.join("Nyári").join("Duplikátumok").join("eredeti_a.jpg").is_file());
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
        let bx = proba.app.get_duplikatum_bezaras_gomb_kozep_x();
        let by = proba.app.get_duplikatum_bezaras_gomb_kozep_y();
        proba.kattint(bx, by, &[]);
        assert!(!d.get_nyitva());
    }
    Ok(())
}

#[test]
fn a_torles_kukaba_frissiti_az_indexet_es_a_racsot_es_ures_uzenet_megjelenik() -> Result<(), String> {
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
    proba.kezelo.duplikatum.teszt_kuka_beallit(Some(kuka.clone()));
    let munkak = Arc::clone(&proba.kezelo.munkak);
    *proba.kezelo.allapot.borrow_mut() = Allapot::uj(4, munkak);
    proba.kezelo.modell.ujraepit();
    proba.kezelo.indulo = InduloAllapot::default();
    proba.kezelo.olvasd_be(&gyorstar, &[lib.clone()], true);
    proba
        .kezelo
        .varj_indulora(&proba.app, Duration::from_secs(15))?;

    valodi_eszközok_duplikatum_menu(&mut proba)?;
    let kx = proba.app.get_duplikatum_kereses_gomb_kozep_x();
    let ky = proba.app.get_duplikatum_kereses_gomb_kozep_y();
    proba.kattint(kx, ky, &[]);
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 1
    })?;

    let lx = proba.app.get_duplikatum_lista_x();
    let ly = proba.app.get_duplikatum_lista_y();
    proba.kattint(lx + 294.0 + 74.0, ly + 125.0 + 14.5, &[]);

    varj_feltetelre(&mut proba, |p| {
        p.app.global::<DuplikatumAllapot>().get_csoportok().row_count() == 0
            && p.kezelo.allapot.borrow().fotok.len() == 1
    })?;

    assert!(mappa.join("egyik.jpg").is_file());
    assert!(!mappa.join("masik.jpg").exists());
    assert!(kuka.join("files").join("masik.jpg").is_file());
    assert!(kuka.join("info").join("masik.jpg.trashinfo").is_file());

    let idx = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    assert_eq!(idx.osszes_kep(true).map_err(|h| h.to_string())?.len(), 1);

    // Újabb keresés: nincs találat üzenet látszik.
    proba.kattint(kx, ky, &[]);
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

    let kx = proba.app.get_duplikatum_kereses_gomb_kozep_x();
    let ky = proba.app.get_duplikatum_kereses_gomb_kozep_y();
    proba.kattint(kx, ky, &[]);
    varj_feltetelre(&mut proba, |p| {
        let g = p.app.global::<DuplikatumAllapot>();
        !g.get_keres_folyamatban() && g.get_csoportok().row_count() == 1
    })?;

    // Ellenőrizzük, hogy a gyorsítótárba (`photo_hashes`) elmentődtek a kiszámolt kulcsok és dHash-ek.
    let idx = Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
    let kepek = idx
        .kepek_mappa_alatt(&lib.join("Nyári"), true)
        .map_err(|h| h.to_string())?;
    let kulcsok: Vec<_> = kepek
        .into_iter()
        .take(2)
        .map(|k| (k.ut, k.mtime_ns, k.meret))
        .collect();
    let dhashek = idx.dhashek_betoltese(&kulcsok).map_err(|h| h.to_string())?;
    assert_eq!(dhashek.len(), 2);
    Ok(())
}
