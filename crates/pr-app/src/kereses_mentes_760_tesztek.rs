//! A #760 maradéka: csillagszűrő, illetve keresés mellett mentett kép értesítőjére kattintva a
//! program a szűrésből kilépve a mappához visz. A keresőmező szövege úgy viselkedik, ahogy a
//! futó PicasaPy-ban mérve (`referencia/picasapy-mentes-760-maradek/meres.txt`).

use std::cell::RefCell;

use super::*;
use crate::HibasavAllapot;

/// Az értesítő cellája az 1000x450-es ablakban: jobb szél, alj - 144; a megtekintés-sor pontja.
const ERTESITO_SORA: (f32, f32) = (853.0, 338.0);

impl Proba {
    /// Fájl > Másolat mentése valódi kattintásokkal; megvárja az értesítőt és a becsúszását.
    fn masolatot_ment(&mut self) -> Result<(), String> {
        // a bélyegkép kattintását a program üteme dolgozza fel
        self.pereg();
        let pontok = Rc::new(RefCell::new(Vec::new()));
        let gyujto = Rc::clone(&pontok);
        let menu = self.app.global::<MenuAllapot>();
        menu.on_megjelent(move |panel, sor, _felirat, _billentyu, x, y, sz, m| {
            gyujto.borrow_mut().push((panel, sor, x, y, sz, m));
        });
        menu.set_jelentsen(true);
        self.kattint(FOMENU);
        for _ in 0..3 {
            rajz(&self.ablak);
            std::thread::sleep(Duration::from_millis(3));
            slint::platform::update_timers_and_animations();
        }
        let (panel, sor, tiltott) = (0..)
            .zip(self.app.global::<MenuAllapot>().get_panelek().iter())
            .find_map(|(panel, adatok)| {
                (0..)
                    .zip(adatok.tetelek.iter())
                    .find(|(_, tetel)| tetel.azonosito == "menuFileSaveCopy")
                    .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
            })
            .ok_or("nincs Másolat mentése a menüben")?;
        if tiltott {
            return Err("a Másolat mentése szürke: nincs kijelölt kép".to_string());
        }
        let (.., x, y, sz, m) = pontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel && *s == sor)
            .copied()
            .ok_or("a menütétel nem rajzolódott ki")?;
        self.kattint((x + sz / 2.0, y + m / 2.0));

        let veg = Instant::now() + VARAKOZAS;
        while self
            .app
            .global::<HibasavAllapot>()
            .get_mentesi_cellak()
            .row_count()
            == 0
        {
            if Instant::now() > veg {
                return Err("nem jött értesítés".to_string());
            }
            self.pereg();
        }
        // a 600 ms-os becsúszás valós időben: ütemszámra mérve lassú gépen az értesítő 6
        // másodperce is letelne
        let becsuszott = Instant::now() + Duration::from_millis(700);
        while Instant::now() < becsuszott {
            self.pereg();
        }
        Ok(())
    }

    /// Egy 20 ms-os szelet: időzítők, a program üteme, rajzolás.
    fn pereg(&mut self) {
        std::thread::sleep(Duration::from_millis(20));
        slint::platform::update_timers_and_animations();
        self.kezelo.utem(&self.app);
        rajz(&self.ablak);
    }

    /// Addig ütemez, amíg a rács újra a teljes képtárat mutatja. A másolat is bekerülhet, ezért
    /// nem pontos egyezést vár.
    fn var_teljes_racsot(&mut self) -> Result<(), String> {
        let veg = Instant::now() + VARAKOZAS;
        loop {
            self.pereg();
            let lathato = self.lathato();
            if MIND.iter().all(|nev| lathato.iter().any(|l| l == nev)) {
                return Ok(());
            }
            if Instant::now() > veg {
                return Err(format!("a rács nem a teljes képtár: {lathato:?}"));
            }
        }
    }

    fn ertesitore_kattint(&mut self) -> Result<(), String> {
        self.kattint(ERTESITO_SORA);
        self.pereg();
        self.kivar()?;
        for _ in 0..3 {
            self.pereg();
        }
        Ok(())
    }

    fn aktiv_mappa_neve(&self) -> Option<String> {
        let kezelo = self.kezelo.oldalsav_kezelo.borrow();
        let ut = Path::new(kezelo.modell.aktiv_ut()?);
        ut.file_name().map(|n| n.to_string_lossy().into_owned())
    }
}

#[test]
fn csillagszuro_mellett_mentve_a_kattintas_a_szurobol_kilepve_a_mappahoz_visz() -> Result<(), String>
{
    let mut p = Proba::uj("mentescsillag")?;
    let _orzo = crate::mentes_masolat::bekot(&p.app, &p.kezelo.allapot);
    p.var(&MIND)?;
    p.alacsony_ablak();

    p.kattint(CSILLAG);
    p.var(&["Tenger-reggel.png", "hegy.png"])?;
    rajz(&p.ablak);
    let pont = p.belyegkep_kattintasi_pont(0);
    p.kattint(pont);
    p.masolatot_ment()?;
    assert!(p.gombok().0, "a csillagszűrő a mentéstől kikapcsolt");

    p.ertesitore_kattint()?;

    assert!(!p.gombok().0, "a csillagszűrő bekapcsolva maradt");
    p.var_teljes_racsot()?;
    assert_eq!(p.aktiv_mappa_neve().as_deref(), Some("nyaralas"));
    assert_eq!(p.mezo(), "");
    assert_eq!(p.app.get_gorgetes(), p.utolso_mappa_gorgetese()?);
    Ok(())
}

#[test]
fn kereses_mellett_mentve_a_kattintas_kilep_a_keresesbol_a_szoveg_marad() -> Result<(), String> {
    let mut p = Proba::uj("menteskereses")?;
    let _orzo = crate::mentes_masolat::bekot(&p.app, &p.kezelo.allapot);
    p.var(&MIND)?;
    p.alacsony_ablak();

    p.kattint(MEZO);
    p.gepel("reggel");
    p.var(&["Tenger-reggel.png"])?;
    rajz(&p.ablak);
    let pont = p.belyegkep_kattintasi_pont(0);
    p.kattint(pont);
    p.masolatot_ment()?;

    p.ertesitore_kattint()?;

    p.var_teljes_racsot()?;
    assert_eq!(p.mezo(), "reggel", "a PicasaPy a szöveget a mezőben hagyja");
    assert_eq!(p.aktiv_mappa_neve().as_deref(), Some("nyaralas"));
    assert_eq!(p.app.get_gorgetes(), p.utolso_mappa_gorgetese()?);
    Ok(())
}
