//! A keresősáv felületi bekötése (#355). Ez a modul a felület szálán fut: eseményt továbbít és
//! megjelenít. Az indexet nem éri el: a lekérdezés a keresés háttérszáláé, a gombok szabálya a
//! `szurogombok` modellé, a szűkítés a rácsmodellé.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use super::Kezelo;
use crate::felulet_generalt::KeresoAllapot;
use crate::munkasok::{self, Eredmeny, KeresoKeres, Mappa, SzinindexJel};
use crate::racsmodell::{Allapot, RacsModell};
use crate::szurogombok::{Gomb, Nezet, SzuroAllapot};
use crate::{naplo, AppWindow, HibasavAllapot};

#[path = "kereses_ikonok.rs"]
pub(crate) mod ikonok;
#[path = "kereses_szinindex.rs"]
pub(crate) mod szinindex;
use szinindex::{KeresOka, SzinFeltoltes};

/// A keresőmező hátterének jelzése, ahogy a `keresosav.slint` érti.
const NINCS_KERESES: i32 = 0;
const VAN_TALALAT: i32 = 1;
const NINCS_TALALAT: i32 = 2;

/// A keresősáv állapota a felület szálán.
pub(super) struct KeresesKezelo {
    allapot: Rc<RefCell<Allapot>>,
    modell: Rc<RacsModell>,
    szuro: SzuroAllapot,
    rejtettek_latszanak: bool,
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
    /// A helyadatos képek útvonalai (#974).
    helyadatos: HashSet<PathBuf>,
    hiba: Option<String>,
    /// A színkeresés gyorsítótárának háttérbeli feltöltése.
    szin: SzinFeltoltes,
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
            rejtettek_latszanak: false,
            racson: SzuroAllapot::default(),
            sorszam: 0,
            valaszra_var: false,
            kereso: None,
            indulas_kesz: false,
            elotti_gorgetes: 0.0,
            visszaallitando: None,
            fuggo_adatkeresek: 0,
            helyadatos: HashSet::new(),
            hiba: None,
            szin: SzinFeltoltes::uj(),
        }
    }

    fn gepeles(&mut self, app: &AppWindow, szoveg: &str) {
        app.global::<KeresoAllapot>().set_mezo_elhagyva(false);
        self.szuro = self.szuro.kereses(szoveg);
        self.ervenyesit(app);
    }

    fn gombnyomas(&mut self, app: &AppWindow, gomb: Gomb) {
        self.szuro = self.szuro.gombnyomas(gomb);
        self.ervenyesit(app);
    }

    pub(super) fn szuro_aktiv(&self) -> bool {
        self.szuro.nezet() != Nezet::Konyvtar
    }

    pub(super) fn torles(&mut self, app: &AppWindow) {
        self.szuro = self.szuro.mindent_torol();
        app.global::<KeresoAllapot>().set_szoveg("".into());
        app.global::<KeresoAllapot>().set_mezo_elhagyva(false);
        self.ervenyesit(app);
    }

    /// A `kilepes` úgy, hogy a rács a szűrés előtti helyére sem ugrik vissza: a hívó görget.
    pub(super) fn kilepes_gorgetes_nelkul(&mut self, app: &AppWindow) {
        if self.kilepes(app) {
            self.visszaallitando = None;
        }
    }

    /// A keresés és a szűrőgomb elhagyása úgy, hogy a mező szövege megmarad (PicasaPy
    /// `selectFolder`). Igaz, ha a rács addig szűrt volt.
    pub(super) fn kilepes(&mut self, app: &AppWindow) -> bool {
        let szurt_volt = self.allapot.borrow().szurt();
        if self.szuro.nezet() == Nezet::Konyvtar && !szurt_volt {
            return false;
        }
        self.szuro = self.szuro.mindent_torol();
        self.ervenyesit(app);
        app.global::<KeresoAllapot>().set_mezo_elhagyva(true);
        szurt_volt
    }

    /// A szűrés megszűnése utáni görgetés: ide áll a teljes rács, amint kirajzolódott.
    pub(super) fn teljes_racs_helye(&mut self, y: f32) {
        self.visszaallitando = Some(y);
    }

    /// A gombok azonnal váltanak; a rács a teljes képtárra azonnal, a találatokra a háttérszál
    /// válaszakor áll át.
    fn ervenyesit(&mut self, app: &AppWindow) {
        let felulet = app.global::<KeresoAllapot>();
        let gomb = self.szuro.gomb();
        felulet.set_csillag_aktiv(gomb == Some(Gomb::Csillag));
        felulet.set_arc_aktiv(gomb == Some(Gomb::Arc));
        felulet.set_video_aktiv(gomb == Some(Gomb::Video));
        felulet.set_helyadat_aktiv(gomb == Some(Gomb::Helyadat));
        felulet.set_dupe_aktiv(gomb == Some(Gomb::Masodpeldany));
        self.helyadat_gombot_frissit(app);
        self.sorszam += 1;
        self.valaszra_var = false;
        self.hiba = None;
        self.szin.felhasznaloi_keres();
        if self.szuro.nezet() == Nezet::Konyvtar {
            // itt a néző zárva van, nincs mit újratölteni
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
            rejtettek_latszanak: self.rejtettek_latszanak,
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

    pub(super) fn szinindex_fut(&self) -> bool {
        self.szin.fut()
    }

    pub(super) fn rejtettek_latszanak_valtozott(&mut self, latszanak: bool) {
        if self.rejtettek_latszanak == latszanak {
            return;
        }
        self.rejtettek_latszanak = latszanak;
        if self.indulas_kesz && self.szuro.nezet() != Nezet::Konyvtar {
            self.sorszam += 1;
            self.valaszra_var = false;
            self.kerest_kuld();
        }
    }

    fn szinindex_jel(&mut self, app: &AppWindow, jel: SzinindexJel) {
        match jel {
            SzinindexJel::Hiany {
                sorszam,
                kesz,
                osszes,
            } if sorszam == self.sorszam => self.szin.hiany(app, kesz, osszes),
            SzinindexJel::Potlas { sorszam } if sorszam == self.sorszam => self.szin.potlas(),
            SzinindexJel::Hiany { .. } | SzinindexJel::Potlas { .. } => {}
            SzinindexJel::Haladas { kesz, osszes } => self.szin.haladas(app, kesz, osszes),
            SzinindexJel::Vege => self.szinindex_vege(app),
        }
    }

    /// A besorolás végén a még nyitott színes keresés magától frissül (PicasaPy
    /// `_refresh_after_color_index`).
    fn szinindex_vege(&mut self, app: &AppWindow) {
        let oka = self.szin.vege(app);
        if pr_index::szintokenes_kereses(self.szuro.keresoszoveg()) {
            self.szin.belso_keres(oka, self.valaszra_var);
            self.sorszam += 1;
            self.kerest_kuld();
        }
    }

    pub(super) fn hibaszoveg(&self) -> Option<String> {
        self.hiba.clone()
    }

    pub(super) fn valasz(
        &mut self,
        app: &AppWindow,
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    ) -> Option<usize> {
        if sorszam != self.sorszam {
            return None;
        }
        self.valaszra_var = false;
        match talalat {
            Ok(utak) => self.racsot_szur(app, utak),
            Err(hiba) => {
                self.hibat_jegyez(hiba);
                None
            }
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

    /// Az áthelyezett mappa útvonalait (#937) a keresőszál írja át, a korábban küldött állapotok
    /// után. Kereső nélkül a nyugta eldobása engedi tovább a várakozót.
    pub(super) fn mappa_athelyezve(
        &self,
        regi: std::path::PathBuf,
        uj: std::path::PathBuf,
        nyugta: std::sync::mpsc::Sender<()>,
    ) {
        if let Some(kereso) = &self.kereso {
            let _ = kereso.send(KeresoKeres::Athelyezes { regi, uj, nyugta });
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
        self.szin.belso_keres(KeresOka::Valtozas, self.valaszra_var);
        self.sorszam += 1;
        self.kerest_kuld();
    }

    /// A kép felirata változott: az index frissül arra a képre, és a látszó keresés újrafut,
    /// hogy az új felirat azonnal találjon (#1024).
    pub(super) fn kep_szovege_valtozott(&mut self, foto: PathBuf) {
        if let Some(kereso) = &self.kereso {
            if kereso.send(KeresoKeres::KepSzovege(foto)).is_err() {
                self.hibat_jegyez("a keresés háttérszála leállt".to_string());
                return;
            }
        }
        self.ujrakeres();
    }

    /// A látszó keresés újrafuttatása indexfrissítés után, például külső ini-módosításkor,
    /// amelynek indexét a figyelő már frissítette.
    pub(super) fn ujrakeres(&mut self) {
        if self.szuro.nezet() == Nezet::Konyvtar {
            return;
        }
        self.sorszam += 1;
        self.valaszra_var = false;
        self.kerest_kuld();
    }

    /// Saját csillagírás után a gyűjtött jellemzők azonnal követik, az indexet a figyelő frissíti
    /// utólag; a bekapcsolt csillagkeresés újraszűr (#987).
    pub(super) fn csillagok_valtoztak(&mut self, uj: &HashMap<PathBuf, bool>) {
        let Some(kereso) = &self.kereso else { return };
        if kereso.send(KeresoKeres::Csillagok(uj.clone())).is_err() {
            self.hibat_jegyez("a keresés háttérszála leállt".to_string());
            return;
        }
        if self.szuro.gomb() == Some(Gomb::Csillag) {
            self.sorszam += 1;
            self.kerest_kuld();
        }
    }

    /// Dolgozik-e még a háttérszál a módosult mappákon.
    pub(super) fn adatkeres_fuggoben(&self) -> bool {
        self.fuggo_adatkeresek > 0
    }

    /// A helyadatos képek halmaza; a gomb állása követi (#974).
    pub(super) fn helyadatos_kepek(&mut self, app: &AppWindow, kepek: HashSet<PathBuf>) {
        self.helyadatos = kepek;
        self.helyadat_gombot_frissit(app);
    }

    /// PicasaPy `geoFilter`: a gomb csak akkor él, ha a látszó képek közt van helyadatos,
    /// vagy már él szűrő. A jel halványabb, ha nincs látszó helyadatos kép.
    fn helyadat_gombot_frissit(&self, app: &AppWindow) {
        let allapot = self.allapot.borrow();
        let van = allapot.fotok.iter().enumerate().any(|(id, foto)| {
            allapot.foto_helye(id).is_some() && self.helyadatos.contains(&foto.ut)
        });
        let felulet = app.global::<KeresoAllapot>();
        felulet.set_helyadat_van(van);
        felulet.set_helyadat_engedelyezett(van || self.szuro.nezet() != Nezet::Konyvtar);
    }

    pub(super) fn adatok_megjottek(&mut self, kerelmek: usize) {
        self.fuggo_adatkeresek = self.fuggo_adatkeresek.saturating_sub(kerelmek);
    }

    #[cfg(test)]
    pub(super) fn teszt_kereso_kuldo(&self) -> Option<Sender<KeresoKeres>> {
        self.kereso.clone()
    }

    #[cfg(test)]
    pub(super) fn teszt_allapot_adatkeres(&mut self) -> Result<(), String> {
        let kereso = self
            .kereso
            .as_ref()
            .ok_or_else(|| "nincs elindított kereső".to_string())?;
        kereso
            .send(KeresoKeres::AllapotAdatok)
            .map_err(|h| h.to_string())?;
        self.fuggo_adatkeresek += 1;
        Ok(())
    }

    /// A rács szűkítése. Új szűrés a rács tetejéről indul, a megismételt a helyén marad, a
    /// teljes képtár pedig a szűrés előtti helyre tér vissza.
    fn racsot_szur(&mut self, app: &AppWindow, utak: Option<HashSet<PathBuf>>) -> Option<usize> {
        let szurt_volt = self.allapot.borrow().szurt();
        if utak.is_none() && !szurt_volt {
            app.global::<KeresoAllapot>().set_jelzes(NINCS_KERESES);
            self.opciok_szoveget_frissit(app);
            return None;
        }
        // egy még függőben lévő visszaállítás a valódi hely, nem a rács mostani görgetése
        let fuggoben = self.visszaallitando.take();
        if !szurt_volt {
            self.elotti_gorgetes = fuggoben.unwrap_or_else(|| app.get_gorgetes());
        }
        let teljes = utak.is_none();
        // a PicasaPy a modell újratöltése után a sáv közepén álló képet követi (#718)
        let uj_nezet = {
            let mut allapot = self.allapot.borrow_mut();
            let regi_hely = allapot.nezo_rejtett_hely();
            allapot.szurd(utak);
            allapot.nezo_helyet_jegyez();
            allapot.nezo_eltolt_horgonyra_valt(regi_hely)
        };
        self.modell.ujraepit();
        super::nezo_felulet::filmszalag_frissites(app, &self.allapot);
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
        self.helyadat_gombot_frissit(app);
        self.opciok_szoveget_frissit(app);
        uj_nezet
    }

    /// A keresőbeállítások eredményszövege a PicasaPy `searchBarText` szabálya szerint.
    fn opciok_szoveget_frissit(&self, app: &AppWindow) {
        let felulet = app.global::<KeresoAllapot>();
        let szoveg = if !self.szuro.keresoszoveg().is_empty() {
            if self.allapot.borrow().lathato_db() == 0 {
                "Nincs találat".to_string()
            } else {
                format!(
                    "Találatok a(z) \"{}\" kifejezésre",
                    self.szuro.keresoszoveg()
                )
            }
        } else {
            let allapot = self.allapot.borrow();
            let darab = ezres(allapot.lathato_db());
            match self.szuro.gomb() {
                Some(Gomb::Csillag) => format!("{darab} találat: csillagozott"),
                Some(Gomb::Arc) => format!("{darab} találat: arc"),
                Some(Gomb::Video) => format!("{darab} találat: mozgófilm"),
                Some(Gomb::Helyadat) => format!("{darab} találat: geocímkével ellátva"),
                Some(Gomb::Masodpeldany) => masodpeldany_szoveg(&allapot),
                None => String::new(),
            }
        };
        felulet.set_opciok_szoveg(szoveg.into());
    }
}

/// A PicasaPy másodpéldány-nézetének sávszövege (`filter_status_text`): a látható mappák és
/// képek száma, valamint a méretük. Az eltelt idő ott is mindig 0.
fn masodpeldany_szoveg(allapot: &Allapot) -> String {
    let latszo = allapot
        .fotok
        .iter()
        .enumerate()
        .filter(|&(id, _)| allapot.foto_helye(id).is_some());
    let mut mappak = HashSet::new();
    let (mut db, mut bajt) = (0_usize, 0_u64);
    for (_, foto) in latszo {
        let adat = allapot.felirat_adatok().get(foto.ut.as_os_str());
        db += 1;
        mappak.insert(foto.ut.parent());
        bajt = bajt.saturating_add(adat.map_or(foto.meret, |adat| adat.meret));
    }
    let gb = format!("{:.1}", bajt as f64 / f64::from(1_u32 << 30)).replace('.', ",");
    format!(
        "{} mappa / {} kép látható (0,000 másodperc) {gb} GB",
        ezres(mappak.len()),
        ezres(db),
    )
}

/// Van-e élő keresés (a PicasaPy `searchText` vizsgálata): az elhagyott mezőszöveg nem számít.
pub(crate) fn kereses_aktiv(app: &AppWindow) -> bool {
    let mezo = app.global::<KeresoAllapot>();
    !mezo.get_mezo_elhagyva() && !mezo.get_szoveg().trim().is_empty()
}

/// Ezres tagolás nem törő szóközzel, 1000-től (PicasaPy `group_digits`).
fn ezres(szam: usize) -> String {
    let jegyek = szam.to_string();
    let mut tagolt = String::with_capacity(jegyek.len() * 2);
    for (sorszam, jel) in jegyek.chars().enumerate() {
        if sorszam > 0 && (jegyek.len() - sorszam).is_multiple_of(3) {
            tagolt.push('\u{a0}');
        }
        tagolt.push(jel);
    }
    tagolt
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
            3 => Gomb::Helyadat,
            _ => return,
        };
        k.borrow_mut().gombnyomas(&app, gomb);
    });

    let (gyenge, k) = (app.as_weak(), Rc::clone(kereses));
    felulet.on_opcio_nyomva(move |sorszam| {
        let Some(app) = gyenge.upgrade() else { return };
        let mut kereses = k.borrow_mut();
        match sorszam {
            0 => kereses.gombnyomas(&app, Gomb::Arc),
            1 => {
                kereses.szuro = kereses.szuro.masodpeldany_nezet();
                kereses.ervenyesit(&app);
            }
            _ => {}
        }
    });

    let gyenge = app.as_weak();
    felulet.on_opciok_gomb(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let nyitva = app.global::<KeresoAllapot>().get_opciok_nyitva();
        app.global::<KeresoAllapot>().set_opciok_nyitva(!nyitva);
    });

    let gyenge = app.as_weak();
    felulet.on_opciok_kulso_kattintas(move || {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<KeresoAllapot>().set_opciok_nyitva(false);
    });

    let k = Rc::clone(kereses);
    app.global::<HibasavAllapot>()
        .on_szinindex_leallitasa(move || k.borrow_mut().szin.leallit());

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

    /// Album megnyitásakor a keresés törlődik, ahogy a PicasaPy
    /// `openAlbum` útján (#602).
    pub(super) fn kereses_torlese(&self, app: &AppWindow) {
        self.kereses.borrow_mut().torles(app);
    }

    /// A háttérszál válasza: a rács szűkül, és az elrejtett kép kijelölése elvész.
    pub(super) fn keresesi_valasz(
        &mut self,
        app: &AppWindow,
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    ) {
        let uj_nezet = self.kereses.borrow_mut().valasz(app, sorszam, talalat);
        if let Some(id) = uj_nezet {
            self.nezo_ujratoltese(app, id);
        }
        let elotte = self.kijeloles.kijelolt().len();
        self.kijeloles_frissites(app);
        if self.kijeloles.kijelolt().len() < elotte {
            crate::helyimenu_felulet::zarj(app); // a nyitott menü rejtett képpel számolna
        }
    }

    /// Elindítja a keresés háttérszálát a gyorstár indexére, és beköti a keresősávot.
    pub(crate) fn inditsd_a_keresot(&mut self, app: &AppWindow, gyorstar: &Path) {
        let index_ut = gyorstar.join(munkasok::INDEX_FAJL);
        let kereso = munkasok::indit_kereso(index_ut.clone(), self.eredmeny_ki.clone());
        {
            let mut kereses = self.kereses.borrow_mut();
            kereses.kereso = Some(kereso);
            kereses.szin.bekot(index_ut, self.eredmeny_ki.clone());
        }
        visszahivasokat_bekot(app, &self.kereses);
    }

    /// A besorolás háttérmunkásának üzenete.
    pub(super) fn szinindex_jel(&self, app: &AppWindow, jel: SzinindexJel) {
        self.kereses.borrow_mut().szinindex_jel(app, jel);
    }

    #[cfg(test)]
    pub(super) fn szin_besorolo_teszthez(&self, besorolo: munkasok::Besorolo) {
        self.kereses.borrow_mut().szin.besorolo = besorolo;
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

/// A helyadat-szűrő gombjának valódi egéreseménnyel hajtott próbája (#974).
#[cfg(test)]
mod helyadat_tesztek {
    use std::time::Instant;

    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{ComponentHandle, LogicalPosition, Model};

    use super::super::mappalista_felulet_tesztek::{rajz, TesztGyorstar};
    use super::*;
    use crate::mappalista_nezet::RendszerMappak;
    use crate::ures_allapot::tesztek::probaablak;

    // Az 1000 képpontos próbaablakban a helyadat-gomb közepe, a csillag gombja után
    // három gombhellyel jobbra.
    const HELYADAT: (f32, f32) = (484.0, 46.5);

    fn lathato(app: &AppWindow, kezelo: &Kezelo) -> Vec<String> {
        let sorok = app.get_sorok();
        let allapot = kezelo.allapot.borrow();
        (0..sorok.row_count())
            .filter_map(|sor| sorok.row_data(sor))
            .flat_map(|sor| {
                (0..sor.cellak.row_count())
                    .filter_map(move |cella| sor.cellak.row_data(cella))
                    .map(|cella| cella.id)
                    .collect::<Vec<_>>()
            })
            .filter_map(|id| allapot.fotok.get(usize::try_from(id).ok()?))
            .filter_map(|foto| foto.ut.file_name())
            .map(|nev| nev.to_string_lossy().into_owned())
            .collect()
    }

    fn var(app: &AppWindow, kezelo: &mut Kezelo, vart: &[&str]) -> Result<(), String> {
        let veg = Instant::now() + Duration::from_secs(15);
        loop {
            kezelo.utem(app);
            if lathato(app, kezelo) == vart {
                return Ok(());
            }
            if Instant::now() > veg {
                return Err(format!(
                    "a rács nem ezt mutatja: {vart:?}, hanem ezt: {:?}",
                    lathato(app, kezelo)
                ));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_helyadat_gomb_csak_az_ervenyes_hellyel_rendelkezo_kepet_mutatja() -> Result<(), String> {
        let mappa = TesztGyorstar::uj("helyadat-974")?;
        let keptar = mappa.0.join("keptar");
        let gyorstar = mappa.0.join("gyorstar");
        let nyaralas = keptar.join("nyaralas");
        std::fs::create_dir_all(&nyaralas).map_err(|hiba| hiba.to_string())?;
        for nev in ["hegy.png", "kutya.png", "tenger.png"] {
            image::RgbImage::from_pixel(48, 36, image::Rgb([40, 90, 160]))
                .save_with_format(nyaralas.join(nev), image::ImageFormat::Png)
                .map_err(|hiba| hiba.to_string())?;
        }
        // Csak a hegy képe kap érvényes helyet, a kutya helye érvénytelen.
        std::fs::write(
            nyaralas.join(".picasa.ini"),
            "[hegy.png]\r\ngeotag=47.497912,19.040235\r\n[kutya.png]\r\ngeotag=rossz\r\n",
        )
        .map_err(|hiba| hiba.to_string())?;

        let (ablak, app) = probaablak()?;
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            RendszerMappak::default(),
            Vec::new(),
        );
        kezelo.inditsd_a_keresot(&app, &gyorstar);
        munkasok::indit_indulo_beolvasas_nezetre(
            keptar,
            gyorstar.clone(),
            gyorstar.join("arcok.tsv"),
            kezelo.eredmeny_kuldo().clone(),
        );
        kezelo.varj_indulora(&app, Duration::from_secs(15))?;
        kezelo.utem(&app);
        rajz(&ablak);
        var(&app, &mut kezelo, &["hegy.png", "kutya.png", "tenger.png"])?;

        let kattint = |app: &AppWindow| {
            let position = LogicalPosition::new(HELYADAT.0, HELYADAT.1);
            let button = PointerEventButton::Left;
            let ablak = app.window();
            ablak.dispatch_event(WindowEvent::PointerMoved { position });
            ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
            ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
            slint::platform::update_timers_and_animations();
        };

        // a gomb csak a helyadatos képek megérkezése után él (#974)
        let veg = Instant::now() + Duration::from_secs(15);
        while !app.global::<KeresoAllapot>().get_helyadat_engedelyezett() {
            kezelo.utem(&app);
            assert!(Instant::now() <= veg, "a helyadat-gomb nem engedélyezett");
            std::thread::sleep(Duration::from_millis(5));
        }
        kattint(&app);
        var(&app, &mut kezelo, &["hegy.png"])?;
        let felulet = app.global::<KeresoAllapot>();
        assert!(felulet.get_helyadat_aktiv(), "a gomb bekapcsolva látszik");
        assert!(
            kezelo.oldalsav_kezelo.borrow().fokusz_tiltott(&app),
            "bekapcsolt helyadat-szűrőnél a rács fókusza nem mozgatja a mappalistát"
        );
        assert_eq!(
            felulet.get_opciok_szoveg().as_str(),
            "1 találat: geocímkével ellátva"
        );

        kattint(&app);
        var(&app, &mut kezelo, &["hegy.png", "kutya.png", "tenger.png"])?;
        assert!(
            !app.global::<KeresoAllapot>().get_helyadat_aktiv(),
            "a második lenyomás kikapcsolja a szűrőt"
        );
        // látszó helyadatos kép és élő szűrő nélkül a gomb nem kattintható (#974)
        kezelo
            .kereses
            .borrow_mut()
            .helyadatos_kepek(&app, HashSet::new());
        assert!(!app.global::<KeresoAllapot>().get_helyadat_engedelyezett());
        kattint(&app);
        kezelo.utem(&app);
        assert!(!app.global::<KeresoAllapot>().get_helyadat_aktiv());
        assert_eq!(
            lathato(&app, &kezelo),
            ["hegy.png", "kutya.png", "tenger.png"]
        );
        Ok(())
    }
}
