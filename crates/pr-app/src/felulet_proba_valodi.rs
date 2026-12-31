//! Próbaablak a program valódi bekötésével (#996): `Kezelo::uj` és a menüsor bekötése.

use super::*;

impl Proba {
    pub(crate) fn valodi(gyoker: PathBuf, gyorstar: PathBuf) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let (eredmeny_ki, be) = mpsc::channel();
        let (arc_ki, arc_be) = mpsc::channel();
        let iro = crate::beallitas_tar::BeallitasIro::indit(gyorstar.clone());
        let kezelo = Kezelo::uj(
            &app,
            gyoker,
            Arc::new(Sorban::uj()),
            (eredmeny_ki, be),
            arc_ki,
            (Some(gyorstar), Some(iro)),
            "none",
        );
        let menupontok = Rc::new(RefCell::new(Vec::new()));
        let jelentesek = Rc::clone(&menupontok);
        app.global::<MenuAllapot>().on_megjelent(
            move |panel, sor, _felirat, _billentyu, x, y, szelesseg, magassag| {
                jelentesek
                    .borrow_mut()
                    .push((panel, sor, x, y, szelesseg, magassag));
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let felulet_ki = kezelo.felulet_ki.clone();
        Ok(Self {
            ablak,
            app,
            kezelo,
            felulet_ki,
            menupontok,
            _arc_be: arc_be,
            _mentes: None,
        })
    }
}
