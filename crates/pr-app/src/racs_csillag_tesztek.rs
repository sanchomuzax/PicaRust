//! A képtári index csillagja a rács modelljében és a kirajzolt cellán.

use super::feladat::Sorban;
use super::racsmodell::{Allapot, RacsModell};
use super::ures_allapot::tesztek::probaablak;
use image::{ImageFormat, Rgb, RgbImage};
use pr_index::Index;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{ComponentHandle, Model, ModelRc, PhysicalSize, Rgb8Pixel};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

struct ProbaKonyvtar(PathBuf);

impl ProbaKonyvtar {
    fn uj() -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let gyoker = munkafa
            .join(".tmp")
            .join(format!("picarust-csillag-racs-{}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self(gyoker))
    }

    fn kep(&self, nev: &str, szin: [u8; 3]) -> Result<(), String> {
        let kep = RgbImage::from_pixel(2, 2, Rgb(szin));
        kep.save_with_format(self.0.join(nev), ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())
    }
}

impl Drop for ProbaKonyvtar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn sarga_hatarok(
    pixelek: &[Rgb8Pixel],
    szeles: usize,
    bal: usize,
    jobb: usize,
    felso: usize,
    also: usize,
) -> Option<(usize, usize, usize, usize)> {
    let pontok = pixelek
        .iter()
        .enumerate()
        .filter_map(|(index, pixel)| {
            let x = index % szeles;
            let y = index / szeles;
            (x >= bal
                && x < jobb
                && y >= felso
                && y < also
                && pixel.r > pixel.g
                && pixel.g.saturating_sub(pixel.b) > 5)
                .then_some((x, y))
        })
        .collect::<Vec<_>>();
    let bal = pontok.iter().map(|(x, _)| *x).min()?;
    let jobb = pontok.iter().map(|(x, _)| *x).max()?;
    let felso = pontok.iter().map(|(_, y)| *y).min()?;
    let also = pontok.iter().map(|(_, y)| *y).max()?;
    Some((bal, felso, jobb, also))
}

fn rajz(ablak: &MinimalSoftwareWindow, szeles: usize, magas: usize) -> Vec<Rgb8Pixel> {
    let mut pixelek = vec![Rgb8Pixel::default(); szeles * magas];
    slint::platform::update_timers_and_animations();
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut pixelek, szeles);
    });
    pixelek
}

#[test]
fn az_index_csillagja_a_megfelelo_racsmodell_cellan_latszik() -> Result<(), String> {
    let konyvtar = ProbaKonyvtar::uj()?;
    konyvtar.kep("a-csillagos.png", [40, 90, 150])?;
    konyvtar.kep("b-sima.png", [150, 90, 40])?;
    std::fs::write(
        konyvtar.0.join(".picasa.ini"),
        "[a-csillagos.png]\nstar=yes\n\n[b-sima.png]\n",
    )
    .map_err(|hiba| hiba.to_string())?;

    let mappak = pr_scan::fa_beolvas(&konyvtar.0);
    let mappa = mappak
        .first()
        .cloned()
        .ok_or_else(|| "a generált képtár bejárása üres lett".to_string())?;
    let mut index =
        Index::megnyit(&konyvtar.0.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    let csillagos = index
        .csillagos_kepek()
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .collect::<HashSet<PathBuf>>();

    let munkak = Arc::new(Sorban::uj());
    let allapot = Rc::new(RefCell::new(Allapot::uj(2, munkak)));
    allapot.borrow_mut().hozzaad(mappa, 2);
    allapot.borrow_mut().csillagok_beallit(csillagos);
    let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
    let cellsor = modell
        .row_data(1)
        .ok_or_else(|| "a rács képsora nem épült fel".to_string())?;
    let cella_csillagok = (0..cellsor.cellak.row_count())
        .filter_map(|index| cellsor.cellak.row_data(index))
        .map(|cella| cella.csillag)
        .collect::<Vec<_>>();
    assert_eq!(cella_csillagok, [true, false]);

    let (ablak, app) = probaablak()?;
    app.set_sorok(ModelRc::from(Rc::clone(&modell)));
    let gyoker_sor = app
        .get_sorok()
        .row_data(1)
        .ok_or_else(|| "a megjelenítő nem kapta meg a rács képsorát".to_string())?;
    let gyoker_csillagok = (0..gyoker_sor.cellak.row_count())
        .filter_map(|index| gyoker_sor.cellak.row_data(index))
        .map(|cella| cella.csillag)
        .collect::<Vec<_>>();
    assert_eq!(gyoker_csillagok, [true, false]);
    let cella_meret = app.get_cella_meret().round() as usize;
    let elso_cella_bal = 230 + 8;
    let cella_szel = cella_meret + 18;
    let kep_meret = 15;
    let csillag_x = elso_cella_bal + cella_meret - 9;
    let csillag_jobb = csillag_x + kep_meret;
    let kep_jobb = elso_cella_bal + 9 + cella_meret;
    assert_eq!(kep_jobb - csillag_jobb, 3, "a jelvény jobb oldali margója");
    for magas in [675, 680, 685] {
        ablak.set_size(PhysicalSize::new(1000, magas));
        let pixelek = rajz(&ablak, 1000, magas as usize);
        let racs_y = app.global::<super::MenuAllapot>().get_magassag() + 22.0;
        let kep_teteje = (racs_y + app.get_racs_sor_magassag() + 9.0).round() as usize;
        let kep_alja = kep_teteje + cella_meret;
        let csillag_y = kep_alja - 18;
        let csillag_alja = csillag_y + kep_meret;
        assert_eq!(kep_alja - csillag_alja, 3, "a jelvény alsó margója");
        let elso = sarga_hatarok(
            &pixelek,
            1000,
            csillag_x,
            csillag_jobb,
            csillag_y,
            csillag_alja,
        );
        let masodik = sarga_hatarok(
            &pixelek,
            1000,
            csillag_x + cella_szel,
            csillag_jobb + cella_szel,
            csillag_y,
            csillag_alja,
        );
        let Some((min_x, min_y, max_x, max_y)) = elso else {
            return Err(format!(
                "a csillagos cellán nem rajzolódott ki jelvény: második={masodik:?}"
            ));
        };
        assert!(min_x <= csillag_x + 2 && max_x >= csillag_jobb - 3);
        assert!(min_y <= csillag_y + 2 && max_y >= csillag_alja - 3);
        assert_eq!(masodik, None, "a csillag nélküli cellára is jelvény került");
    }
    Ok(())
}
