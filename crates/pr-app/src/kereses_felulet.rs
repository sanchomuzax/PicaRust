//! A keresősáv felületi bekötése (#355). Ez a modul a felület szálán fut: eseményt továbbít és
//! megjelenít. Az indexet nem éri el: a lekérdezés a keresés háttérszáláé, a gombok szabálya a
//! `szurogombok` modellé, a szűkítés a rácsmodellé.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use super::Kezelo;
use crate::felulet_generalt::KeresoAllapot;
use crate::munkasok::{self, Eredmeny, KeresoKeres, Mappa};
use crate::racsmodell::{Allapot, RacsModell};
use crate::szurogombok::{Gomb, Nezet, SzuroAllapot};
use crate::{naplo, AppWindow};

#[path = "kereses_ikonok.rs"]
pub(crate) mod ikonok;

/// A keresőmező hátterének jelzése, ahogy a `keresosav.slint` érti.
const NINCS_KERESES: i32 = 0;
const VAN_TALALAT: i32 = 1;
const NINCS_TALALAT: i32 = 2;

/// A keresősáv állapota a felület szálán.
pub(super) struct KeresesKezelo {
    allapot: Rc<RefCell<Allapot>>,
    modell: Rc<RacsModell>,
    szuro: SzuroAllapot,
    /// A rácsban éppen látszó szűrés.
    racson: SzuroAllapot,
    /// A legutóbbi kérés sorszáma: a régebbi válasz elavult.
    sorszam: u64,
    valaszra_var: bool,
    kereso: Option<Sender<KeresoKeres>>,
    /// Igaz, ha az indulás befejeződött: addig az index és a rács még épül.
    indulas_kesz: bool,
    /// A szűrés előtti görgetés, ahová a teljes rács visszatér.
    elotti_gorgetes: f32,
    /// A még be nem állított visszatérési hely: a teljes rács kirajzolása után érvényes.
    visszaallitando: Option<f32>,
    /// A még meg nem válaszolt állapotsori adatkérések száma.
    fuggo_adatkeresek: usize,
    hiba: Option<String>,
}

impl KeresesKezelo {
    pub(super) fn uj(
        app: &AppWindow,
        allapot: Rc<RefCell<Allapot>>,
        modell: Rc<RacsModell>,
    ) -> Self {
        let felulet = app.global::<KeresoAllapot>();
        felulet.set_csillag_ikon(ikonok::csillag());
        felulet.set_arc_ikon(ikonok::arc());
        felulet.set_video_ikon(ikonok::video());
        felulet.set_nagyito_ikon(ikonok::nagyito());
        Self {
            allapot,
            modell,
            szuro: SzuroAllapot::default(),
            racson: SzuroAllapot::default(),
            sorszam: 0,
            valaszra_var: false,
            kereso: None,
            indulas_kesz: false,
            elotti_gorgetes: 0.0,
            visszaallitando: None,
            fuggo_adatkeresek: 0,
            hiba: None,
        }
    }

    fn gepeles(&mut self, app: &AppWindow, szoveg: &str) {
        self.szuro = self.szuro.kereses(szoveg);
        self.ervenyesit(app);
    }

    fn gombnyomas(&mut self, app: &AppWindow, gomb: Gomb) {
        self.szuro = self.szuro.gombnyomas(gomb);
        self.ervenyesit(app);
    }

    fn torles(&mut self, app: &AppWindow) {
        self.szuro = self.szuro.mindent_torol();
        app.global::<KeresoAllapot>().set_szoveg("".into());
        self.ervenyesit(app);
    }

    /// A gombok azonnal váltanak; a rács a teljes képtárra azonnal, a találatokra a háttérszál
    /// válaszakor áll át.
    fn ervenyesit(&mut self, app: &AppWindow) {
        let felulet = app.global::<KeresoAllapot>();
        let gomb = self.szuro.gomb();
        felulet.set_csillag_aktiv(gomb == Some(Gomb::Csillag));
        felulet.set_arc_aktiv(gomb == Some(Gomb::Arc));
        felulet.set_video_aktiv(gomb == Some(Gomb::Video));
        self.sorszam += 1;
        self.valaszra_var = false;
        self.hiba = None;
        if self.szuro.nezet() == Nezet::Konyvtar {
            self.racsot_szur(app, None);
        } else {
            self.kerest_kuld();
        }
    }

    fn kerest_kuld(&mut self) {
        if !self.indulas_kesz || self.szuro.nezet() == Nezet::Konyvtar {
            return;
        }
        let Some(kereso) = &self.kereso else { return };
        let keres = KeresoKeres::Szures {
            sorszam: self.sorszam,
            szuro: self.szuro.clone(),
        };
        if kereso.send(keres).is_ok() {
            self.valaszra_var = true;
        } else {
            self.hibat_jegyez("a keresés háttérszála leállt".to_string());
        }
    }

    fn hibat_jegyez(&mut self, hiba: String) {
        naplo(&format!("keresesi hiba: {hiba}"));
        self.hiba = Some(format!("A keresés nem sikerült: {hiba}"));
    }

    pub(super) fn hibaszoveg(&self) -> Option<String> {
        self.hiba.clone()
    }

    pub(super) fn valasz(
        &mut self,
        app: &AppWindow,
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    ) {
        if sorszam != self.sorszam {
            return;
        }
        self.valaszra_var = false;
        match talalat {
            Ok(utak) => self.racsot_szur(app, utak),
            Err(hiba) => self.hibat_jegyez(hiba),
        }
    }

    /// A teljes rács kirajzolása után visszagörget a szűrés előtti helyre.
    fn gorgetest_visszaallit(&mut self, app: &AppWindow) {
        if app.get_racs_tartalom() <= 0.0 {
            return;
        }
        if let Some(y) = self.visszaallitando.take() {
            app.set_gorgetes(y);
        }
    }

    /// Az indulás végén elküldi a közben beírt keresést.
    fn indulas_befejezodott(&mut self) {
        if !self.indulas_kesz {
            self.indulas_kesz = true;
            self.kerest_kuld();
        }
    }

    /// A mappafigyelő változása: az index követi, a látszó szűrés újrafut.
    pub(super) fn mappak_valtoztak(&mut self, mappak: Vec<Mappa>) {
        let Some(kereso) = &self.kereso else { return };
        if kereso.send(KeresoKeres::Mappak(mappak)).is_err()
            || kereso.send(KeresoKeres::AllapotAdatok).is_err()
        {
            self.hibat_jegyez("a keresés háttérszála leállt".to_string());
            return;
        }
        self.fuggo_adatkeresek += 1;
        self.sorszam += 1;
        self.kerest_kuld();
    }

    /// Dolgozik-e még a háttérszál a módosult mappákon.
    pub(super) fn adatkeres_fuggoben(&self) -> bool {
        self.fuggo_adatkeresek > 0
    }

    pub(super) fn adatok_megjottek(&mut self, kerelmek: usize) {
        self.fuggo_adatkeresek = self.fuggo_adatkeresek.saturating_sub(kerelmek);
    }

    /// A rács szűkítése. Új szűrés a rács tetejéről indul, a megismételt a helyén marad, a
    /// teljes képtár pedig a szűrés előtti helyre tér vissza.
    fn racsot_szur(&mut self, app: &AppWindow, utak: Option<HashSet<PathBuf>>) {
        let szurt_volt = self.allapot.borrow().szurt();
        if utak.is_none() && !szurt_volt {
            app.global::<KeresoAllapot>().set_jelzes(NINCS_KERESES);
            return;
        }
        // egy még függőben lévő visszaállítás a valódi hely, nem a rács mostani görgetése
        let fuggoben = self.visszaallitando.take();
        if !szurt_volt {
            self.elotti_gorgetes = fuggoben.unwrap_or_else(|| app.get_gorgetes());
        }
        let teljes = utak.is_none();
        self.allapot.borrow_mut().szurd(utak);
        self.modell.ujraepit();
        if teljes {
            // A teljes rács magasságát a következő rácsütem írja be, addig a görgetés a régi,
            // rövidebb tartalom határai közé szorulna. A nullázott magasság jelzi, hogy a
            // visszaállítás még várat magára.
            app.set_racs_tartalom(0.0);
            self.visszaallitando = Some(self.elotti_gorgetes);
        } else if self.racson != self.szuro {
            app.set_gorgetes(0.0);
        }
        self.racson = self.szuro.clone();
        let jelzes = if self.szuro.keresoszoveg().is_empty() {
            NINCS_KERESES
        } else if self.allapot.borrow().lathato_db() > 0 {
            VAN_TALALAT
        } else {
            NINCS_TALALAT
        };
        app.global::<KeresoAllapot>().set_jelzes(jelzes);
    }
}

/// A keresősáv eseményeit a kezelőhöz köti.
fn visszahivasokat_bekot(app: &AppWindow, kereses: &Rc<RefCell<KeresesKezelo>>) {
    let felulet = app.global::<KeresoAllapot>();

    let (gyenge, k) = (app.as_weak(), Rc::clone(kereses));
    felulet.on_szoveg_valtozott(move |szoveg| {
        let Some(app) = gyenge.upgrade() else { return };
        k.borrow_mut().gepeles(&app, szoveg.as_str());
    });

    let (gyenge, k) = (app.as_weak(), Rc::clone(kereses));
    felulet.on_gomb_nyomva(move |sorszam| {
        let Some(app) = gyenge.upgrade() else { return };
        let gomb = match sorszam {
            0 => Gomb::Csillag,
            1 => Gomb::Arc,
            2 => Gomb::Video,
            _ => return,
        };
        k.borrow_mut().gombnyomas(&app, gomb);
    });

    let (gyenge, k) = (app.as_weak(), Rc::clone(kereses));
    felulet.on_torles(move || {
        let Some(app) = gyenge.upgrade() else { return };
        k.borrow_mut().torles(&app);
    });
}

impl Kezelo {
    /// A keresősáv teendői egy időzítőütemben. A keresés az indulás végén kezdhet: addigra az
    /// index és a rács is teljes.
    pub(super) fn kereso_utem(&self, app: &AppWindow) {
        let mut kereses = self.kereses.borrow_mut();
        kereses.gorgetest_visszaallit(app);
        if self.kesz_az_indulas() {
            kereses.indulas_befejezodott();
        }
    }

    /// A háttérszál válasza: a rács szűkül, és az elrejtett kép kijelölése elvész.
    pub(super) fn keresesi_valasz(
        &mut self,
        app: &AppWindow,
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    ) {
        self.kereses.borrow_mut().valasz(app, sorszam, talalat);
        let elotte = self.kijeloles.kijelolt().len();
        self.kijeloles_frissites(app);
        if self.kijeloles.kijelolt().len() < elotte {
            crate::helyimenu_felulet::zarj(app); // a nyitott menü rejtett képpel számolna
        }
    }

    /// Elindítja a keresés háttérszálát a gyorstár indexére, és beköti a keresősávot.
    pub(crate) fn inditsd_a_keresot(&mut self, app: &AppWindow, gyorstar: &Path) {
        let kereso = munkasok::indit_kereso(
            gyorstar.join(munkasok::INDEX_FAJL),
            self.eredmeny_ki.clone(),
        );
        self.kereses.borrow_mut().kereso = Some(kereso);
        visszahivasokat_bekot(app, &self.kereses);
    }

    /// Egy keresőszó beírása kívülről (képernyőkép-mód), mintha a felhasználó gépelte volna.
    pub(crate) fn keress(&self, app: &AppWindow, szoveg: &str) {
        app.global::<KeresoAllapot>().set_szoveg(szoveg.into());
        self.kereses.borrow_mut().gepeles(app, szoveg);
    }

    /// Megvárja a folyamatban lévő keresés válaszát; a hibás keresés hibát ad.
    pub(crate) fn varj_keresesre(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        while self.kereses.borrow().valaszra_var {
            let maradek = veg.saturating_duration_since(Instant::now());
            let eredmeny: Eredmeny = self
                .be
                .recv_timeout(maradek)
                .map_err(|hiba| format!("a keresés válasza nem érkezett meg: {hiba}"))?;
            self.egy_eredmeny(app, eredmeny);
        }
        self.kereses.borrow().hibaszoveg().map_or(Ok(()), Err)
    }
}

#[cfg(test)]
#[path = "kereses_felulet_tesztek.rs"]
mod tesztek;
