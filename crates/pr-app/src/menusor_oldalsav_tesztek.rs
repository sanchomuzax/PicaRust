//! A menüsor (#350) és a bal oldalsáv (#342) együtt, a valódi `Kezelo`-n: a menüpont és a
//! gyorsbillentyű az oldalsáv modelljét és a rács görgetését változtatja.

use slint::platform::{Key, WindowEvent};
use slint::{Global, Model, SharedString};

use super::mappalista_felulet_tesztek::{rajz, teszt_mappa, TesztGyorstar};
use super::*;
use crate::elrendezes;
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;
use crate::MenuAllapot;

#[path = "helyimenu_kezelo_tesztek.rs"]
mod helyimenu_kezelo;

struct Proba {
    app: AppWindow,
    kezelo: Kezelo,
    _gyorstar: TesztGyorstar,
}

impl Proba {
    /// Negyven egyképes mappa (a rácsuk jóval magasabb az ablaknál), bekötött menüsorral.
    fn uj(nev: &str) -> Result<Self, String> {
        let gyorstar = TesztGyorstar::uj(nev)?;
        let (ablak, app) = probaablak()?;
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            PathBuf::from("/teszt"),
            gyorstar.0.clone(),
            RendszerMappak::default(),
            Vec::new(),
        );
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let mappak = (0..40)
            .map(|i| {
                teszt_mappa(
                    &format!("/teszt/keptar/m{i:02}"),
                    vec![(1, 1_646_092_800_000_000_000)],
                )
            })
            .collect();
        kezelo.teszt_betolt(&app, mappak)?;
        rajz(&ablak);
        Ok(Self {
            app,
            kezelo,
            _gyorstar: gyorstar,
        })
    }

    fn menupont(&self, azonosito: &str) {
        MenuAllapot::get(&self.app).invoke_valaszt(azonosito.into());
    }

    fn ctrl(&self, billentyu: Key) {
        let ablak = self.app.window();
        let ctrl = SharedString::from(Key::Control);
        let szoveg = SharedString::from(billentyu);
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: szoveg.clone(),
        });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
    }

    fn oldalsav_nevei(&self) -> Vec<String> {
        let lista = self.kezelo.oldalsav_lista();
        (0..lista.row_count())
            .filter_map(|i| lista.row_data(i))
            .map(|e| e.nev.to_string())
            .collect()
    }

    /// A rács görgetése, amellyel az utolsó mappa fejléce a lehető legfeljebb kerül.
    fn utolso_mappa_gorgetese(&self) -> Result<f32, String> {
        let allapot = self.kezelo.allapot.borrow();
        let utolso = allapot
            .mappak
            .len()
            .checked_sub(1)
            .ok_or("nincs mappa a rácsban")?;
        let sor = elrendezes::mappa_sora(&allapot.sorok, utolso).ok_or("nincs fejlécsor")?;
        Ok(elrendezes::gorgetes_sorhoz(
            &allapot.sorok,
            sor,
            self.app.get_racs_magassag(),
            allapot.sor_magassag(),
        ))
    }
}

#[test]
fn a_menusor_mappanezet_pontja_atvaltja_az_oldalsavot_es_a_pipat() -> Result<(), String> {
    let p = Proba::uj("menusor-fa")?;
    assert!(!p.app.get_fa_nezet());

    p.menupont("menuViewTreeView");
    assert!(p.app.get_fa_nezet());
    assert_eq!(p.app.get_mappafejlec().as_str(), "Sajátgép");
    assert_eq!(p.oldalsav_nevei()[0], "Sajátgép");

    // lenyitáskor a menüsor a friss állapotot mutatja
    MenuAllapot::get(&p.app).invoke_nyisd(2);
    let tetelek: Vec<_> = MenuAllapot::get(&p.app)
        .get_panelek()
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .collect();
    let tetel = |azonosito: &str| {
        tetelek
            .iter()
            .find(|t| t.azonosito == azonosito)
            .ok_or_else(|| format!("nincs ilyen tétel: {azonosito}"))
    };
    assert!(tetel("menuViewTreeView")?.pipalt);
    assert!(!tetel("menuViewFlatFolderView")?.pipalt);
    assert!(
        tetel("menuViewAlbumThumbnails")?.tiltott,
        "fanézetben az indexképek kapcsolója tiltott"
    );
    Ok(())
}

#[test]
fn ctrl_end_az_utolso_mappahoz_ctrl_home_a_racs_elejere_gorget() -> Result<(), String> {
    let mut p = Proba::uj("menusor-szele")?;
    p.menupont("menuViewTreeView");
    // a kattintás a kép mappáját teszi aktívvá, ezért az alapállapotot utána olvassuk
    p.app.invoke_kep_kattintas(1, false, false);
    p.kezelo.utem(&p.app);
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [1]);
    let oldalsav = p.oldalsav_nevei();
    let aktiv = p.app.get_aktiv_mappa();
    let vege = p.utolso_mappa_gorgetese()?;
    assert!(vege < 0.0, "a próbarács nem görgethető");

    p.ctrl(Key::End);
    p.kezelo.utem(&p.app);
    assert_eq!(p.app.get_gorgetes(), vege);
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [1]);
    p.ctrl(Key::Home);
    p.kezelo.utem(&p.app);
    assert_eq!(p.app.get_gorgetes(), 0.0);
    // a kijelölés sem változik (#1147)
    assert_eq!(p.kezelo.kijeloles.kijelolt(), [1]);

    // csak a rács görög: a fa nem csukódik be
    assert_eq!(p.oldalsav_nevei(), oldalsav);
    assert_eq!(p.app.get_aktiv_mappa(), aktiv);
    Ok(())
}

/// A Mentés felületpróbái (#872) itt kapnak helyet: a `Proba` csak a `felulet` alól érhető el.
#[path = "mentes_eredeti_felulet_tesztek.rs"]
mod mentes_eredeti;
