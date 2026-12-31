//! A rács gumikeretes kijelölése és a bélyegkép rámutatási kerete (#966).
//!
//! A PicasaPy mérce: kijelölt képről fogd és vidd indul, egyébként a húzás
//! gumikeret. A kijelölés húzás közben követi a keretet, a Shift a
//! korábbi kijelöléshez fűz, a Ctrl fordítja a keretbe esőket. A keret a
//! kezdő mappa csoportján belül jelöl ki, a `.picasa.ini` fájlba nem ír.

use std::sync::mpsc::Sender;

use crate::elrendezes::{self, SorTipus};
use crate::racsmodell::Allapot;
use crate::AppWindow;

use super::esemeny::{FeluletiEsemeny, Keret};
use super::Kezelo;

/// A gumikeret visszahívásait köti be.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let ki = felulet_ki.clone();
    app.on_lasszo(move |mappa, x1, y1, x2, y2, ctrl, shift, vege| {
        if let Ok(mappa) = usize::try_from(mappa) {
            let keret = (mappa, x1, y1, x2, y2, ctrl, shift, vege);
            let _ = ki.send(FeluletiEsemeny::Lasszo(keret));
        }
    });
}

impl Kezelo {
    /// A gumikeret aktuális állását alkalmazza a kijelölésre.
    pub(super) fn lasszo(&mut self, app: &AppWindow, keret: Keret) {
        let (mappa, x1, y1, x2, y2, ctrl, shift, vege) = keret;
        // az üres kattintás távoli sarokkal érkezik a felületről, húzás
        // nélkül; a találat nélküli húzás valódi keret, nem kattintás
        let ures_kattintas = x1 <= -10000.0 && y1 <= -10000.0;
        let talalatok = {
            let allapot = self.allapot.borrow();
            talalatok(
                &allapot,
                mappa,
                app.get_racs_szelesseg(),
                app.get_cella_meret(),
                app.get_racs_sor_magassag(),
                (x1, y1, x2, y2),
            )
        };
        if vege {
            self.kijeloles.lasszo_felengedes(&talalatok, shift, ctrl);
            if ures_kattintas && !shift && !ctrl {
                // üres kattintás: a kurzor is törlődik, ahogy a PicasaPy
                // `clearSelection` művelete; találat nélküli húzásnál a
                // kurzor marad, ahogy a PicasaPy `applyLasso` művelete szerint
                self.kijeloles.mappa_valtas();
            }
            if !talalatok.is_empty() {
                // a kurzor képének mappája lesz az aktív mappa görgetés
                // nélkül, különben a Ctrl+A másik mappát jelöl ki; találat
                // nélkül a mappa nem vált
                self.valassz_mappat_gorgetes_nelkul(app, mappa);
            }
        } else {
            self.kijeloles.lasszo_frissit(&talalatok, shift, ctrl);
        }
        self.kijeloles_frissites(app);
    }
}

/// A kerettel metsző képek azonosítói a kezdő mappa csoportjában.
///
/// A téglalap rács koordinátában érkezik. Az egyenlő koordináták
/// eggyel nő, ahogy a PicasaPy, különben a cella határán húzott
/// keret egyetlen képet sem fogna be.
fn talalatok(
    allapot: &Allapot,
    mappa: usize,
    racs_szelesseg: f32,
    cella_meret: f32,
    sor_magassag: f32,
    teglalap: (f32, f32, f32, f32),
) -> Vec<usize> {
    let (x1, y1, x2, y2) = teglalap;
    if ![x1, y1, x2, y2, racs_szelesseg, sor_magassag]
        .iter()
        .all(|ertek| ertek.is_finite())
        || sor_magassag <= 0.0
    {
        return Vec::new();
    }
    let bal = x1.min(x2);
    let jobb = if x1.max(x2) == bal {
        bal + 1.0
    } else {
        x1.max(x2)
    };
    let felso = y1.min(y2);
    let also = if y1.max(y2) == felso {
        felso + 1.0
    } else {
        y1.max(y2)
    };
    let oszlopok = elrendezes::oszlopok_merettel(racs_szelesseg, cella_meret);
    let cella_szelesseg = (racs_szelesseg / oszlopok as f32).floor();
    if cella_szelesseg <= 0.0 {
        return Vec::new();
    }
    let mut talalatok = Vec::new();
    let mut jelenlegi_mappa = usize::MAX;
    for (index, sor) in allapot.sorok.iter().enumerate() {
        match sor {
            SorTipus::Fejlec {
                mappa: fejlec_mappa,
            } => jelenlegi_mappa = *fejlec_mappa,
            SorTipus::Kepek { elso, db } => {
                if jelenlegi_mappa != mappa {
                    continue;
                }
                let teteje = elrendezes::sor_teteje_fejleccel(
                    &allapot.sorok,
                    index,
                    sor_magassag,
                    allapot.fejlec_magassag(),
                );
                if felso >= teteje + sor_magassag || also <= teteje {
                    continue;
                }
                for oszlop in 0..*db {
                    let cella_bal = oszlop as f32 * cella_szelesseg;
                    if bal < cella_bal + cella_szelesseg && jobb > cella_bal {
                        if let Some(id) = allapot.foto_a_helyen(elso + oszlop) {
                            talalatok.push(id);
                        }
                    }
                }
            }
        }
    }
    talalatok
}

#[cfg(test)]
mod tesztek {
    use crate::felulet::racs_tesztek::Proba;
    use crate::AthelyezesAllapot;
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, LogicalPosition};

    use crate::felulet_generalt::KeresoAllapot;

    impl Proba {
        /// Elengedi a kijelölést; az Escape a rácson nem törli (PicasaPy, #1039).
        pub(in crate::felulet) fn kijeloles_nelkul(&mut self) {
            self.kezelo.kijeloles = crate::kijeloles::Kijeloles::uj();
            self.kezelo.kijeloles_frissites(&self.app);
            self.kezelo.utem(&self.app);
        }
    }

    fn mutato(p: &mut Proba, x: f32, y: f32) {
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        p.kezelo.utem(&p.app);
    }
    fn nyom(p: &mut Proba, x: f32, y: f32) {
        mutato(p, x, y);
        p.app.window().dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
    }
    fn enged(p: &mut Proba, x: f32, y: f32) {
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
    }
    fn huz(p: &mut Proba, honnan: (f32, f32), hova: (f32, f32)) {
        nyom(p, honnan.0, honnan.1);
        mutato(p, hova.0, hova.1);
        enged(p, hova.0, hova.1);
    }
    fn billentyu(p: &mut Proba, billentyu: Key, le: bool) {
        let text = billentyu.into();
        p.app.window().dispatch_event(if le {
            WindowEvent::KeyPressed { text }
        } else {
            WindowEvent::KeyReleased { text }
        });
    }
    fn keppont(p: &mut Proba, x: usize, y: usize) -> [i32; 3] {
        p.ablak.request_redraw();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        p.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let keppont = puffer[y * 1000 + x];
        [
            i32::from(keppont.r),
            i32::from(keppont.g),
            i32::from(keppont.b),
        ]
    }

    #[test]
    fn gumikeret_kuszobe_forditott_iranya_es_csonka_sora() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        let c0 = p.cella_kozepe(0)?;
        let c1 = p.cella_kozepe(1)?;
        let c2 = p.cella_kozepe(2)?;
        let c3 = p.cella_kozepe(3)?;
        // 8 képpont még kattintás: Shift mellett tartomány a horgonytól
        p.kattint(c0.0, c0.1, &[]);
        nyom(&mut p, c2.0, c2.1);
        mutato(&mut p, c2.0 + 4.0, c2.1 + 4.0);
        billentyu(&mut p, Key::Shift, true);
        enged(&mut p, c2.0 + 4.0, c2.1 + 4.0);
        billentyu(&mut p, Key::Shift, false);
        assert_eq!(p.kijelolt(), [0, 1, 2], "a 8 képpontos út kattintás");
        // 9 képpont már keret: Shift mellett csak a keretbe eső kép adódik hozzá
        p.kattint(c0.0, c0.1, &[]);
        nyom(&mut p, c2.0, c2.1);
        mutato(&mut p, c2.0 + 5.0, c2.1 + 4.0);
        billentyu(&mut p, Key::Shift, true);
        enged(&mut p, c2.0 + 5.0, c2.1 + 4.0);
        billentyu(&mut p, Key::Shift, false);
        assert_eq!(p.kijelolt(), [0, 2], "a 9 képpontos út gumikeret");
        // fordított irányban húzott keret is kijelöl
        huz(&mut p, c3, c1);
        assert_eq!(p.kijelolt(), [1, 2, 3], "fordított irányú keret");
        // a cella margója és felirata is a kép területe
        p.kattint(c0.0 - 88.0, c0.1 - 80.0, &[]);
        assert_eq!(p.kijelolt(), [0], "kattintás a cella margóján");
        p.kattint(c1.0, c1.1 + 78.0, &[]);
        assert_eq!(p.kijelolt(), [1], "kattintás a feliratra");
        // a csonka utolsó sor üres része üres terület: a kurzor is törlődik
        p.kattint(c3.0, c0.1 + 162.0, &[]);
        assert!(p.kijelolt().is_empty(), "üres kattintás a csonka sorban");
        assert_eq!(p.app.get_fokuszalt_kep(), -1, "a kurzor is törlődik");
        // a keret az utolsó sor üres cellájától indul visszafelé
        huz(&mut p, (c3.0, c0.1 + 162.0), (c0.0, c0.1 + 162.0));
        assert_eq!(p.kijelolt(), [4, 5], "keret a csonka sor üres cellájától");
        Ok(())
    }

    #[test]
    fn gumikeret_modositoi_es_a_kijelolt_kep_mozgatasa() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        let c0 = p.cella_kozepe(0)?;
        let c2 = p.cella_kozepe(2)?;
        let c3 = p.cella_kozepe(3)?;
        p.kattint(c0.0, c0.1, &[]);
        // lenyomáskor a horgony és az aktív mappa nem íródik át
        nyom(&mut p, c2.0, c2.1);
        assert_eq!(p.kijelolt(), [0], "lenyomáskor még nincs kijelölés");
        assert_eq!(p.kezelo.kijeloles.horgony(), Some(0), "a horgony marad");
        // a Shift mozdulat közben is számít
        billentyu(&mut p, Key::Shift, true);
        mutato(&mut p, c3.0, c3.1);
        assert_eq!(p.kijelolt(), [0, 2, 3], "Shift keret közben");
        enged(&mut p, c3.0, c3.1);
        billentyu(&mut p, Key::Shift, false);
        // a Ctrl fordítja a keretbe esőket
        p.kattint(c0.0, c0.1, &[]);
        p.kattint(c0.0 + 182.0, c0.1, &[Key::Control]);
        assert_eq!(p.kijelolt(), [0, 1]);
        nyom(&mut p, c2.0, c2.1);
        billentyu(&mut p, Key::Control, true);
        mutato(&mut p, c0.0, c0.1);
        assert_eq!(p.kijelolt(), [2], "Ctrl keret fordít");
        enged(&mut p, c0.0, c0.1);
        billentyu(&mut p, Key::Control, false);
        // kijelölt képről módosítóval is kép mozgatása indul, nem keret
        p.kattint(c0.0, c0.1, &[]);
        billentyu(&mut p, Key::Control, true);
        nyom(&mut p, c0.0, c0.1);
        mutato(&mut p, c0.0 + 30.0, c0.1);
        assert!(
            p.app.global::<AthelyezesAllapot>().get_huzas(),
            "kép mozgatása indul"
        );
        assert_eq!(p.kijelolt(), [0], "a kijelölés nem változik");
        enged(&mut p, c0.0 + 30.0, c0.1);
        billentyu(&mut p, Key::Control, false);
        Ok(())
    }

    #[test]
    fn gumikeret_mappaja_aktiv_lesz() -> Result<(), String> {
        let mut p = Proba::ket_mappas()?;
        let c0 = p.cella_kozepe(0)?;
        p.kattint(c0.0, c0.1, &[]);
        assert_eq!(p.aktiv_mappa_ut().as_deref(), Some("album"));
        let c6 = p.cella_kozepe(6)?;
        huz(&mut p, c6, (c6.0 + 182.0, c6.1));
        assert_eq!(p.kijelolt(), [6, 7], "keret a második mappában");
        assert_eq!(
            p.aktiv_mappa_ut().as_deref(),
            Some("masodik"),
            "a keret mappája aktív"
        );
        p.ctrl_a();
        assert_eq!(p.kijelolt(), [6, 7], "a Ctrl+A a keret mappáját jelöli ki");
        Ok(())
    }

    /// Húzás közbeni görgetés: a keret a rögzített mappában nő tovább.
    #[test]
    fn gumikeret_gorgetes_kozben_is_tart() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        let c1 = p.cella_kozepe(1)?;
        let c2 = p.cella_kozepe(2)?;
        nyom(&mut p, c1.0, c1.1);
        mutato(&mut p, c2.0, c2.1);
        assert_eq!(p.kijelolt(), [1, 2]);
        p.app.set_gorgetes(-162.0);
        mutato(&mut p, c2.0 + 1.0, c2.1);
        assert_eq!(
            p.kijelolt(),
            [1, 2, 5],
            "görgetés alatt a keret követi a rácsot"
        );
        enged(&mut p, c2.0 + 1.0, c2.1);
        Ok(())
    }

    /// Húzás közben a kiinduló sor kigördül a látható sorok közül: a felengedés akkor is lezárja a keretet.
    #[test]
    fn gumikeret_a_kiindulo_sor_kigorgetese_utan_is_lezarul() -> Result<(), String> {
        let mut p = Proba::ket_mappas()?;
        let c0 = p.cella_kozepe(0)?;
        // a sáv belseje a végső görgetésnél, keret nélkül, külön ablakban: szálanként egy nyílhat
        let belso = ((c0.0 + 91.0) as usize, (c0.1 - 30.0) as usize);
        let nyugalmi = std::thread::spawn(move || -> Result<[i32; 3], String> {
            let mut q = Proba::ket_mappas()?;
            q.app.set_gorgetes(-400.0);
            Ok(keppont(&mut q, belso.0, belso.1))
        })
        .join()
        .map_err(|_| "a nyugalmi kép szála elbukott")??;
        nyom(&mut p, c0.0, c0.1);
        mutato(&mut p, c0.0 + 182.0, c0.1);
        assert_eq!(p.kijelolt(), [0, 1]);
        for eltolas in [-200.0, -330.0, -400.0] {
            p.app.set_gorgetes(eltolas);
            mutato(&mut p, c0.0 + 183.0, c0.1);
            let _ = keppont(&mut p, belso.0, belso.1);
        }
        enged(&mut p, c0.0 + 183.0, c0.1);
        assert_eq!(
            keppont(&mut p, belso.0, belso.1),
            nyugalmi,
            "a keret sávja beragadt"
        );
        // a következő kattintás a szokásos módon választ
        let c6 = p.cella_kozepe(6)?;
        p.kattint(c6.0, c6.1, &[]);
        assert_eq!(p.kijelolt(), [6]);
        Ok(())
    }

    #[test]
    fn ures_huzas_kurzort_es_mappat_nem_bant_ures_kattintas_kurzort_torol() -> Result<(), String> {
        let mut p = Proba::ket_mappas()?;
        let c6 = p.cella_kozepe(6)?;
        // kijelölés a második mappában, a kurzor a keret utolsó képén
        huz(&mut p, c6, (c6.0 + 182.0, c6.1));
        assert_eq!(p.kijelolt(), [6, 7]);
        assert_eq!(p.app.get_fokuszalt_kep(), 7, "a kurzor a keret végén");
        assert_eq!(p.aktiv_mappa_ut().as_deref(), Some("masodik"));
        // találat nélküli húzás az üres cellák fölött: a kijelölés
        // ürül, de a kurzor és az aktív mappa marad
        huz(&mut p, (c6.0 + 364.0, c6.1), (c6.0 + 520.0, c6.1 + 60.0));
        assert!(p.kijelolt().is_empty(), "üres húzás után nincs kijelölés");
        assert_eq!(p.app.get_fokuszalt_kep(), 7, "üres húzás kurzort nem töröl");
        assert_eq!(
            p.aktiv_mappa_ut().as_deref(),
            Some("masodik"),
            "üres húzás mappát nem vált"
        );
        // üres kattintás a másik mappa üres celláján: a kurzor törlődik,
        // az aktív mappa nem vált
        p.kattint(c6.0 + 364.0, c6.1, &[]);
        assert_eq!(
            p.app.get_fokuszalt_kep(),
            -1,
            "üres kattintás kurzort töröl"
        );
        assert_eq!(
            p.aktiv_mappa_ut().as_deref(),
            Some("masodik"),
            "üres kattintás mappát nem vált"
        );
        // találatnál a kurzor képének mappája lesz aktív
        let c0 = p.cella_kozepe(0)?;
        huz(&mut p, c0, (c0.0 + 182.0, c0.1));
        assert_eq!(p.kijelolt(), [0, 1]);
        assert_eq!(p.aktiv_mappa_ut().as_deref(), Some("album"));
        Ok(())
    }

    /// A keret a rács határán túl is vág, a cella határán húzott vonal
    /// csak a határ jobb, illetve alsó oldalán lévő cellát jelöli ki,
    /// ahogy a PicasaPy szigorú metszése.
    #[test]
    fn gumikeret_racson_tul_vag_es_hataron_nem_terjed() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        let c0 = p.cella_kozepe(0)?;
        let c3 = p.cella_kozepe(3)?;
        let ures_cella = (c3.0, c0.1 + 162.0);
        // húzás a rács jobb és alsó határán túlra: minden kép kijelölt
        huz(&mut p, c0, (c3.0 + 400.0, c0.1 + 500.0));
        assert_eq!(p.kijelolt(), [0, 1, 2, 3, 4, 5], "keret a határon túl");
        // kijelölt képről mozgatás indulna, ezért minden keret előtt üres a kijelölés
        p.kattint(ures_cella.0, ures_cella.1, &[]);
        assert!(p.kijelolt().is_empty());
        // húzás balra és fel a határon túlra sem omlik össze
        huz(&mut p, ures_cella, (10.0, 10.0));
        assert_eq!(p.kijelolt(), [0, 1, 2, 3, 4, 5], "keret visszafelé");
        p.kattint(ures_cella.0, ures_cella.1, &[]);
        // pontosan a cella határára húzott függőleges vonal csak a
        // jobb oldali cellát jelöli ki
        huz(
            &mut p,
            (c0.0 + 91.0, c0.1 - 40.0),
            (c0.0 + 91.0, c0.1 + 40.0),
        );
        assert_eq!(p.kijelolt(), [1], "vonal a cella határán");
        p.kattint(ures_cella.0, ures_cella.1, &[]);
        // pontosan a sor határára húzott vízszintes vonal csak az
        // alsó sort jelöli ki
        huz(
            &mut p,
            (c0.0 - 40.0, c0.1 + 81.0),
            (c0.0 + 40.0, c0.1 + 81.0),
        );
        assert_eq!(p.kijelolt(), [4], "vonal a sor határán");
        Ok(())
    }

    #[test]
    fn gumikeret_a_kezdo_mappan_belul_marad() -> Result<(), String> {
        let mut p = Proba::ket_mappas()?;
        // a cella keresése görget: a második mappa képének helye a rács tartalmában mérve
        let c6 = p.cella_kozepe(6)?;
        let c6_tartalom = c6.1 - p.app.get_gorgetes();
        let c0 = p.cella_kozepe(0)?;
        let c6_most = c6_tartalom + p.app.get_gorgetes();
        assert!(c6_most > c0.1, "a második mappa lejjebb áll");
        huz(&mut p, c0, (c6.0 + 182.0, c6_most));
        assert_eq!(p.kijelolt(), [0, 1, 4, 5], "a második mappa képe kimarad");
        Ok(())
    }

    /// A futó PicasaPy a rács szélén nem görget gumikeret közben
    /// (`tests/gumikeret_szel_picasapy.py`): a rács a helyén marad.
    #[test]
    fn gumikeret_a_szelen_nem_gorget() -> Result<(), String> {
        use crate::ures_allapot::tesztek::ProbaOra;
        use std::time::Duration;

        let ora = ProbaOra::megallit();
        let mut p = Proba::hosszu_mappa()?;
        let c0 = p.cella_kozepe(0)?;
        let also = 90.0 + p.app.get_racs_magassag();
        nyom(&mut p, c0.0, c0.1);
        // a felső széli méréskor a rács már legörgetve áll, különben nem lenne hova görgetnie
        for (y, kezdo) in [(also - 10.0, 0.0), (also + 10.0, 0.0), (100.0, -324.0)] {
            p.app.set_gorgetes(kezdo);
            mutato(&mut p, c0.0, y);
            let elotte = p.app.get_gorgetes();
            assert!((elotte - kezdo).abs() < 0.01, "a kezdő hely: {elotte}");
            ora.tovabb(Duration::from_secs(2));
            p.kezelo.utem(&p.app);
            let most = p.app.get_gorgetes();
            assert!((most - elotte).abs() < 0.01, "a szélen elgörgetett: {most}");
            assert!(!p.kijelolt().is_empty(), "a keret nem jelöl ki");
        }
        enged(&mut p, c0.0, 100.0);
        Ok(())
    }

    /// A futó PicasaPy-ban az Escape húzás közben nem tesz semmit: a
    /// keret és a kijelölés marad, a további mozgást is követi.
    #[test]
    fn gumikeretet_az_escape_nem_szakitja_meg() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        let c0 = p.cella_kozepe(0)?;
        let c1 = p.cella_kozepe(1)?;
        let c2 = p.cella_kozepe(2)?;
        let c3 = p.cella_kozepe(3)?;
        p.kattint(c0.0, c0.1, &[]);
        assert_eq!(p.kijelolt(), [0]);
        nyom(&mut p, c2.0, c2.1);
        mutato(&mut p, c3.0, c3.1);
        assert_eq!(p.kijelolt(), [2, 3], "a keret kijelöl húzás közben");
        billentyu(&mut p, Key::Escape, true);
        billentyu(&mut p, Key::Escape, false);
        p.kezelo.utem(&p.app);
        assert_eq!(p.kijelolt(), [2, 3], "az Escape elvette a kijelölést");
        mutato(&mut p, c1.0, c1.1);
        assert_eq!(p.kijelolt(), [1, 2], "a keret Escape után is követ");
        enged(&mut p, c1.0, c1.1);
        assert_eq!(p.kijelolt(), [1, 2], "a felengedés megtartja");
        billentyu(&mut p, Key::Escape, true);
        billentyu(&mut p, Key::Escape, false);
        p.kezelo.utem(&p.app);
        assert_eq!(p.kijelolt(), [1, 2], "keresés nélkül az Escape nem töröl");
        Ok(())
    }

    /// Keresés közben az Escape húzás alatt is kilép a keresésből, és a keret eltűnik.
    #[test]
    fn gumikeret_kozben_az_escape_a_keresesbol_kilep() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        p.kep_kattintas(0, &[])?;
        let kereso = p.app.global::<KeresoAllapot>();
        kereso.set_csillag_aktiv(true);
        let kilepes = std::rc::Rc::new(std::cell::Cell::new(0));
        let szamlalo = kilepes.clone();
        kereso.on_torles(move || szamlalo.set(szamlalo.get() + 1));
        nyom(&mut p, 700.0, 300.0);
        mutato(&mut p, 900.0, 450.0);
        let keret = keppont(&mut p, 850, 320);
        assert!(keret[2] - keret[0] > 35, "látszó keret: {keret:?}");
        billentyu(&mut p, Key::Escape, true);
        billentyu(&mut p, Key::Escape, false);
        assert_eq!(kilepes.get(), 1, "az Escape nem lépett ki a keresésből");
        let utana = keppont(&mut p, 850, 320);
        assert!(utana[2] - utana[0] < 30, "a keret megmaradt: {utana:?}");
        p.kezelo.utem(&p.app);
        assert_eq!(p.kijelolt(), [0], "a húzás előtti kijelölés");
        // a gomb még nyomva van: a mozgás és a felengedés sem éleszti újra a keretet
        mutato(&mut p, 890.0, 440.0);
        let utana = keppont(&mut p, 850, 320);
        assert!(utana[2] - utana[0] < 30, "a keret újraéledt: {utana:?}");
        enged(&mut p, 890.0, 440.0);
        assert_eq!(p.kijelolt(), [0]);
        // az új húzás a mostani kijelölésből indul
        nyom(&mut p, 700.0, 300.0);
        mutato(&mut p, 900.0, 450.0);
        let uj = keppont(&mut p, 850, 320);
        assert!(uj[2] - uj[0] > 35, "az új húzásnak van kerete: {uj:?}");
        enged(&mut p, 900.0, 450.0);
        Ok(())
    }

    #[test]
    fn gumikeret_szine_attetszo_es_nem_log_ki_a_racsbol() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        nyom(&mut p, 700.0, 300.0);
        mutato(&mut p, 900.0, 450.0);
        let keret = keppont(&mut p, 850, 320);
        assert!(
            keret[2] - keret[0] > 35 && keret[0] > 170,
            "áttetsző kék keret: {keret:?}"
        );
        mutato(&mut p, 100.0, 450.0);
        let oldalsav = keppont(&mut p, 150, 380);
        assert!(
            oldalsav[2] - oldalsav[0] < 30,
            "a keret nem rajzolódik az oldalsáv fölé: {oldalsav:?}"
        );
        // a rács 272;90 és 994;548 között áll: a fehér margó keret nélkül marad minden oldalon
        for ((hova_x, hova_y), (x, y)) in [
            ((900.0, 670.0), (850, 555)),
            ((900.0, 670.0), (850, 665)),
            ((900.0, 78.0), (850, 84)),
            ((999.0, 450.0), (997, 380)),
        ] {
            mutato(&mut p, hova_x, hova_y);
            let kint = keppont(&mut p, x, y);
            assert!(
                kint[2] - kint[0] < 30,
                "a keret kilóg a rácsból ({x};{y}): {kint:?}"
            );
        }
        mutato(&mut p, 900.0, 670.0);
        enged(&mut p, 900.0, 670.0);
        Ok(())
    }

    fn ablak_kep(p: &mut Proba) -> Result<image::RgbImage, String> {
        p.ablak.request_redraw();
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
        p.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        let nyers: Vec<u8> = puffer
            .iter()
            .flat_map(|pont| [pont.r, pont.g, pont.b])
            .collect();
        image::RgbImage::from_raw(1000, 680, nyers)
            .ok_or_else(|| "a kirajzolt puffer mérete nem egyezik".to_string())
    }

    /// A gumikeret sávja és a bélyegkép rámutatási kerete a PicasaPy
    /// offscreen képéhez mérve; a referenciát a
    /// `gumikeret_kep_picasapy.py` készíti, hiánya bukás.
    #[test]
    fn gumikeret_es_ramutatasi_keret_kepe_a_picasapyval_egyezik() -> Result<(), String> {
        use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
        use std::io::Write;

        // a keret áttetsző kékje a fehértől legfeljebb 51-gyel tér el: a szokásos 64-es küszöbnél a
        // hiányzó keret is egyezne
        const KUSZOB: u8 = 24;
        let mut p = Proba::uj(680)?;
        // a mérce első bélyegképe 144x108-as, a kártya mérete ehhez igazodik
        let foto = p.kezelo.allapot.borrow().fotok[0].clone();
        let belyeg = pr_thumbs::belyegkep::Pixelek::from(image::RgbImage::new(144, 108));
        p.kezelo
            .allapot
            .borrow_mut()
            .kep_erkezett(0, &foto, Some(belyeg));
        p.kezelo.modell.sor_valtozott(1);
        let c0 = p.cella_kozepe(0)?;
        let nyugalmi = ablak_kep(&mut p)?;
        // rámutatás az első bélyegképre: a kártya bal kerete a környezetével
        mutato(&mut p, c0.0, c0.1);
        let ramutatas = ablak_kep(&mut p)?;
        // gumikeret az üres cellák fölött, húzás közben
        nyom(&mut p, 660.0, 420.0);
        mutato(&mut p, 940.0, 520.0);
        let gumikeret = ablak_kep(&mut p)?;
        enged(&mut p, 940.0, 520.0);

        let esetek: [(&str, &image::RgbImage, [u32; 4], &str); 2] = [
            (
                "racs-gumikeret",
                &gumikeret,
                [660, 420, 280, 100],
                "picasapy-gumikeret/gumikeret.png",
            ),
            (
                "racs-ramutatasi-keret",
                &ramutatas,
                [281, 241, 9, 130],
                "picasapy-gumikeret/ramutatasi-keret.png",
            ),
        ];
        let mut kimenet = std::io::stdout();
        for (nev, kep, [x, y, szel, mag], referencia_nev) in esetek {
            let referencia = image::open(picasapy_referencia_fajl(referencia_nev)?)
                .map_err(|hiba| format!("{referencia_nev} nem olvasható: {hiba}"))?
                .into_rgb8();
            let kivagas = image::imageops::crop_imm(kep, x, y, szel, mag).to_image();
            let elteres = kepek_osszevetese(&kivagas, &referencia, KUSZOB)?;
            writeln!(
                kimenet,
                "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
                elteres.eltero_pixel, elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
            assert!(
                elteres.eltero_arany() <= 0.05,
                "{nev}: eltérés 5% felett: {}/{}",
                elteres.eltero_pixel,
                elteres.osszes_pixel
            );
            // ellenpróba: a keret nélküli rajz nem mehet át
            let ures = image::imageops::crop_imm(&nyugalmi, x, y, szel, mag).to_image();
            let hianyzo = kepek_osszevetese(&ures, &referencia, KUSZOB)?;
            assert!(
                hianyzo.eltero_arany() > 0.05,
                "{nev}: a keret nélküli kép is átmenne: {}/{}",
                hianyzo.eltero_pixel,
                hianyzo.osszes_pixel
            );
        }
        // a rámutatási keret pontos színe
        let keret = [168, 200, 222];
        assert_eq!(ramutatas.get_pixel(285, 300).0, keret, "rámutatva kék");
        assert_ne!(nyugalmi.get_pixel(285, 300).0, keret, "nyugalomban szürke");
        Ok(())
    }
}
