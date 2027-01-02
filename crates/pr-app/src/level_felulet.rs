//! Az E-mail küldés felületi oldala (#983): mit küldünk, 20 kép fölött a kérdés, a
//! levelező-választó és a háttérszál. A felület szála lemezt nem érint és képet nem dekódol.

use std::cell::RefCell;
use std::panic::AssertUnwindSafe;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use slint::ComponentHandle;

use super::super::{FeluletiEsemeny, Kezelo};
use crate::felulet_generalt::{KeptalcaAllapot, LevelAllapot};
use crate::keptalca::felulet::{talca_megtartott_utak, talca_utak, TalcaEsemeny};
use crate::level::beallitas::KULCS_ALAP_KLIENS;
use crate::level::{Kuldendo, LevelBeallitas, Mellekletek, Nezet, ELKESZITES, MEGEROSITES_HATAR};
use crate::mappalista_nezet::TaroltErtek;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, HibasavAllapot};

/// Ennyit várunk a küldés előtt a még futó mentésekre; egy nagy csoportos köteg is beleférjen.
const MENTES_VARAKOZAS: Duration = Duration::from_secs(600);
const MENTES_KESIK: &str = "A szerkesztések mentése még nem fejeződött be, a levél nem készült el.";
const MEGSZAKADT: &str = "Az e-mail küldése váratlanul megszakadt.";

#[derive(Default)]
struct Kuldes {
    /// A 20 fölötti kérdés idejére eltett képek: azok mennek, amelyekre a kérdés szólt.
    kerdesben: Option<Kuldendo>,
    folyamatban: bool,
    /// A választó ablak alatt az elkészült mellékletek.
    elokeszitve: Option<Mellekletek>,
}

thread_local! {
    static KULDES: RefCell<Kuldes> = RefCell::new(Kuldes::default());
}

/// Az „előkészítés” jelzése; a sáv a `szoveg`-től látszik, az `ertesites-szoveg` a színét adja.
fn jelzes_mutatasa(app: &AppWindow) {
    let sav = app.global::<HibasavAllapot>();
    sav.set_ertesites_szoveg(ELKESZITES.into());
    sav.set_szoveg(ELKESZITES.into());
}

fn jelzes_torlese(app: &AppWindow) {
    let sav = app.global::<HibasavAllapot>();
    if sav.get_ertesites_szoveg().as_str() == ELKESZITES {
        sav.set_ertesites_szoveg("".into());
    }
    if sav.get_szoveg().as_str() == ELKESZITES {
        sav.set_szoveg("".into());
    }
}

/// A háttérmunka; hiba és pánik esetén is jön válasz, különben a küldés örökre foglalt maradna.
fn hatterben(
    ki: Sender<FeluletiEsemeny>,
    munka: impl FnOnce() -> Result<TalcaEsemeny, String> + Send + 'static,
) {
    std::thread::spawn(move || {
        let esemeny = std::panic::catch_unwind(AssertUnwindSafe(munka))
            .unwrap_or_else(|_| Err(MEGSZAKADT.to_owned()))
            .unwrap_or_else(|hiba| TalcaEsemeny::LevelKesz(Err(hiba)));
        if ki.send(FeluletiEsemeny::Talca(esemeny)).is_err() {
            crate::naplo("e-mail küldés: a felület már bezárult");
        }
    });
}

/// Az épp kért forgatás, effekt még a sorban állhat: a levél csak a kiírásuk után készülhet el.
fn mentesek_bevarasa(sor: &Receiver<()>, munkas: Option<&SzerkesztoMunkas>) -> Result<(), String> {
    // a megszakadt csatorna azt jelenti, hogy nincs mire várni
    if sor.recv_timeout(MENTES_VARAKOZAS) == Err(RecvTimeoutError::Timeout)
        || munkas.and_then(|munkas| munkas.varj_kilepeskor(MENTES_VARAKOZAS)) == Some(false)
    {
        return Err(MENTES_KESIK.to_owned());
    }
    Ok(())
}

impl Kezelo {
    /// A tálca gombja, a Fájl menü és a Ctrl+E közös útja.
    pub(in crate::felulet) fn level_kerve(&mut self, app: &AppWindow) {
        let foglalt = KULDES.with(|kuldes| {
            let kuldes = kuldes.borrow();
            kuldes.folyamatban || kuldes.kerdesben.is_some() || kuldes.elokeszitve.is_some()
        });
        if foglalt {
            return;
        }
        let Some(kuldendo) = self.level_kuldendo(app) else {
            return;
        };
        if kuldendo.utak.len() > MEGEROSITES_HATAR {
            let darab = i32::try_from(kuldendo.utak.len()).unwrap_or(i32::MAX);
            KULDES.with(|kuldes| kuldes.borrow_mut().kerdesben = Some(kuldendo));
            app.global::<KeptalcaAllapot>().set_level_kerdes(darab);
            return;
        }
        self.level_kuldes(app, kuldendo);
    }

    /// A 20 fölötti kérdés válasza; Mégsénél semmi nem készül és semmi nem indul.
    pub(in crate::felulet) fn level_valasz(&mut self, app: &AppWindow, igen: bool) {
        app.global::<KeptalcaAllapot>().set_level_kerdes(0);
        let kuldendo = KULDES.with(|kuldes| kuldes.borrow_mut().kerdesben.take());
        if let (true, Some(kuldendo)) = (igen, kuldendo) {
            self.level_kuldes(app, kuldendo);
        }
    }

    pub(in crate::felulet) fn level_kesz(&mut self, app: &AppWindow, eredmeny: Result<(), String>) {
        KULDES.with(|kuldes| kuldes.borrow_mut().folyamatban = false);
        jelzes_torlese(app);
        if let Err(hiba) = eredmeny {
            app.global::<HibasavAllapot>().set_szoveg(hiba.into());
        }
    }

    /// A mellékletek elkészültek, és nincs megjegyzett levelező: jön a választó.
    pub(in crate::felulet) fn level_valaszto_nyit(
        &mut self,
        app: &AppWindow,
        mellekletek: Mellekletek,
        nev: Option<String>,
    ) {
        KULDES.with(|kuldes| {
            let mut kuldes = kuldes.borrow_mut();
            kuldes.folyamatban = false;
            kuldes.elokeszitve = Some(mellekletek);
        });
        jelzes_torlese(app);
        let allapot = app.global::<LevelAllapot>();
        allapot.set_kliens_nev(nev.unwrap_or_default().into());
        allapot.set_megjegyzes(false);
        allapot.set_sugo(false);
        allapot.set_valaszto_nyitva(true);
    }

    /// Az előkészítés kész: a jelzés a levelező indítása alatt (Windowson a nyitott levélszerkesztő
    /// mögött) már nem látszik, a küldés viszont a válaszig foglalt (PicasaPy `preparingChanged`).
    pub(in crate::felulet) fn level_elkeszult(&mut self, app: &AppWindow) {
        jelzes_torlese(app);
    }

    /// A választó válasza: a rendszer levelezője, vagy küldés nélküli bezárás.
    pub(in crate::felulet) fn level_valaszto_valasz(&mut self, app: &AppWindow, kuldes: bool) {
        let allapot = app.global::<LevelAllapot>();
        allapot.set_valaszto_nyitva(false);
        let elokeszitve = KULDES.with(|allas| allas.borrow_mut().elokeszitve.take());
        let (true, Some(mellekletek)) = (kuldes, elokeszitve) else {
            return;
        };
        if allapot.get_megjegyzes() {
            allapot.set_alap_kliens(true);
            if let Some(iro) = self.oldalsav_kezelo.borrow().iro.clone() {
                iro.ment(vec![(KULCS_ALAP_KLIENS, TaroltErtek::Logikai(true))]);
            }
        }
        KULDES.with(|allas| allas.borrow_mut().folyamatban = true);
        let indito = crate::level::indito();
        hatterben(self.felulet_ki.clone(), move || {
            crate::level::elindit(indito.as_ref(), &mellekletek)?;
            Ok(TalcaEsemeny::LevelKesz(Ok(())))
        });
    }

    fn level_kuldendo(&self, app: &AppWindow) -> Option<Kuldendo> {
        let nezo_nyitva = app.get_nezo_nyitva();
        let (nezet, van_celkep, van_kijeloles, tobb_sor) = {
            let allapot = self.allapot.borrow();
            if nezo_nyitva {
                let nezett = allapot.nezo_celkep_ut();
                let van = nezett.is_some();
                (Nezet::Nezo { nezett }, van, false, false)
            } else {
                let kijelolt = allapot.kijelolt_utak();
                let van = !kijelolt.is_empty();
                let tobb_sor = kijelolt.len() > 1;
                (Nezet::Racs { kijelolt }, false, van, tobb_sor)
            }
        };
        if !crate::level::engedelyezett(nezo_nyitva, van_celkep, van_kijeloles) {
            return None;
        }
        let utak = crate::level::kuldendo_utak(talca_utak(), talca_megtartott_utak(), nezet);
        (!utak.is_empty()).then_some(Kuldendo { utak, tobb_sor })
    }

    fn level_kuldes(&mut self, app: &AppWindow, kuldendo: Kuldendo) {
        KULDES.with(|kuldes| kuldes.borrow_mut().folyamatban = true);
        jelzes_mutatasa(app);
        let beallitas = LevelBeallitas::allapotbol(app);
        let (kesz_ki, kesz_be) = mpsc::channel();
        crate::felulet::csoportos_szerkesztes_felulet::jelzes_ha_kesz(kesz_ki);
        let munkas = self.szerkeszto_munkas.clone();
        let gyorstar = self.gyorstar.clone();
        let indito = crate::level::indito();
        let elkeszult_ki = self.felulet_ki.clone();
        hatterben(self.felulet_ki.clone(), move || {
            mentesek_bevarasa(&kesz_be, munkas.as_ref())?;
            let mellekletek =
                crate::level::elokeszit(indito.as_ref(), kuldendo, gyorstar.as_deref(), beallitas)?;
            if beallitas.alap_kliens {
                if elkeszult_ki
                    .send(FeluletiEsemeny::Talca(TalcaEsemeny::LevelElkeszult))
                    .is_err()
                {
                    crate::naplo("e-mail küldés: a felület már bezárult");
                }
                crate::level::elindit(indito.as_ref(), &mellekletek)?;
                Ok(TalcaEsemeny::LevelKesz(Ok(())))
            } else {
                let nev = indito.levelezo_neve();
                Ok(TalcaEsemeny::LevelValasztoNyit(mellekletek, nev))
            }
        });
    }
}
