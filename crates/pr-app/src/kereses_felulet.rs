//! A keresősáv felületi bekötése (#355). Ez a modul a felület szálán fut: eseményt továbbít és
//! megjelenít. Az indexet nem éri el: a lekérdezés a keresés háttérszáláé, a gombok szabálya a
//! `szurogombok` modellé, a szűkítés a rácsmodellé.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};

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
#[path = "kereses_szukites.rs"]
mod szukites;
use szinindex::{KeresOka, SzinFeltoltes};

/// A keresőmező hátterének jelzése, ahogy a `keresosav.slint` érti.
const NINCS_KERESES: i32 = 0;
const VAN_TALALAT: i32 = 1;
const NINCS_TALALAT: i32 = 2;

/// A keresés előtti mappa és kijelölés útvonalakkal (#7216).
#[derive(Default)]
pub(crate) struct KeresesElotti {
    pub(crate) mappa: Option<String>,
    pub(crate) kepek: Vec<PathBuf>,
    pub(crate) kurzor: Option<PathBuf>,
}

/// A visszaállítás sorszámai egyszer épített út-azonosító táblából (#1039).
pub(crate) fn visszaallitas_azonositoi<'a>(
    utak: impl Iterator<Item = &'a Path>,
    elotti: &KeresesElotti,
) -> (Vec<usize>, Option<usize>) {
    let tabla: HashMap<&Path, usize> = utak.enumerate().map(|(id, ut)| (ut, id)).collect();
    let sorok = elotti
        .kepek
        .iter()
        .filter_map(|ut| tabla.get(ut.as_path()).copied())
        .collect();
    let kurzor = elotti
        .kurzor
        .as_ref()
        .and_then(|ut| tabla.get(ut.as_path()).copied());
    (sorok, kurzor)
}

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
    /// A keresés előtti állapot, amíg keresés fut; üres mezőnél frissül.
    elotti: Option<KeresesElotti>,
    /// A kilépéskor visszaállítandó állapot, a következő ütemben érvényes.
    visszaallitando_kijeloles: Option<KeresesElotti>,
    /// Igaz, amíg a beírt keresésből nincs kilépés.
    kereses_folyamatban: bool,
    /// A pillanatkép csak a keresés indulásakor készül, nem ütemenként.
    pillanatkep_kell: bool,
    oldalsav: Weak<RefCell<super::oldalsav_felulet::OldalsavKezelo>>,
    szukito_mappa: Option<PathBuf>,
    utolso_talalatok: Option<HashSet<PathBuf>>,
    meres: Option<szukites::Ora>,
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
        felulet.set_helyadat_ikon(ikonok::helyadat());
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
            elotti: None,
            visszaallitando_kijeloles: None,
            kereses_folyamatban: false,
            pillanatkep_kell: false,
            oldalsav: Weak::new(),
            szukito_mappa: None,
            utolso_talalatok: None,
            meres: None,
        }
    }

    /// A program keresője: a keresés a bal hasáb albumlistáját is szűri.
    pub(super) fn uj_oldalsavval(
        app: &AppWindow,
        allapot: &Rc<RefCell<Allapot>>,
        modell: &Rc<RacsModell>,
        oldalsav: &Rc<RefCell<super::oldalsav_felulet::OldalsavKezelo>>,
    ) -> Self {
        Self {
            oldalsav: Rc::downgrade(oldalsav),
            ..Self::uj(app, Rc::clone(allapot), Rc::clone(modell))
        }
    }

    fn albumokat_szinkronizal(&self, app: &AppWindow) {
        if let Some(oldalsav) = self.oldalsav.upgrade() {
            if let Ok(ok) = oldalsav.try_borrow() {
                ok.albumok.szinkronizal(app);
            }
        }
    }

    fn gepeles(&mut self, app: &AppWindow, szoveg: &str) {
        if szoveg.trim().is_empty() {
            // kézzel ürített mező eldobja a pillanatképet (PicasaPy, #1039)
            self.elotti = None;
            self.kereses_folyamatban = false;
            self.pillanatkep_kell = false;
        } else if !self.kereses_folyamatban {
            self.kereses_folyamatban = true;
            // a kilépés még vissza nem állított állapota az új keresés pillanatképe is
            self.elotti = self.visszaallitando_kijeloles.take();
            self.pillanatkep_kell = self.elotti.is_none();
        }
        app.global::<KeresoAllapot>().set_mezo_elhagyva(false);
        self.szukites_torlese(); // új szövegnél a régi találatok is törlődnek (#1115)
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
        // kilépéskor a pillanatkép áll vissza; pillanatkép nélkül, csak
        // szűrő gombbal a kijelölés törlődik (PicasaPy `restoreSearchOrigin`)
        if self.kereses_folyamatban || self.szuro_aktiv() {
            self.visszaallitando_kijeloles = self.elotti.take().or(Some(KeresesElotti::default()));
        }
        self.kereses_folyamatban = false;
        self.pillanatkep_kell = false;
        self.szukites_torlese();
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
        // mappa választása és album nyitása után az új kijelölés marad, a
        // pillanatkép elengedve
        self.elotti = None;
        self.visszaallitando_kijeloles = None;
        self.szukites_torlese();
        self.kereses_folyamatban = false;
        self.pillanatkep_kell = false;
        let szurt_volt = self.allapot.borrow().szurt();
        if self.szuro.nezet() == Nezet::Konyvtar && !szurt_volt {
            return false;
        }
        self.szuro = self.szuro.mindent_torol();
        app.global::<KeresoAllapot>().set_mezo_elhagyva(true);
        self.ervenyesit(app);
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
        crate::felulet::eszkozok_felulet::kereses_megvalaszolva(app, false);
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
        self.meres = Some(szukites::Ora::kereseshez(self.szuro.gomb()));
        if kereso.send(keres).is_ok() {
            self.valaszra_var = true;
            crate::felulet::eszkozok_felulet::kereses_valaszra_var(true);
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

    pub(super) fn rejtettek_latszanak_valtozott(&mut self, app: &AppWindow, latszanak: bool) {
        // A gomb halványodása a látható rács helyadatait kövesse akkor is, ha a szűrő nem aktív.
        self.helyadat_gombot_frissit(app);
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
        crate::felulet::eszkozok_felulet::kereses_valaszra_var(false);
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
            if let Some(kereso) = &self.kereso {
                if kereso.send(KeresoKeres::HelyadatAdatok).is_err() {
                    naplo("a helyadat-lekeres nem indult el");
                }
            }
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
            || kereso.send(KeresoKeres::HelyadatAdatok).is_err()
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
    pub(super) fn helyadat_gombot_frissit(&self, app: &AppWindow) {
        let allapot = self.allapot.borrow();
        let van = allapot.fotok.iter().enumerate().any(|(id, foto)| {
            allapot.foto_helye(id).is_some() && self.helyadatos.contains(&foto.ut)
        });
        let felulet = app.global::<KeresoAllapot>();
        felulet.set_helyadat_van(van);
        felulet.set_helyadat_engedelyezett(
            van || !app.get_aktiv_album().is_empty() || self.szuro.nezet() != Nezet::Konyvtar,
        );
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
        let ora = self.meres.take().unwrap_or_else(szukites::Ora::indit);
        let szoveges = !self.szuro.keresoszoveg().trim().is_empty();
        let szurt_volt = self.allapot.borrow().szurt();
        if utak.is_none() && !szurt_volt {
            self.allapot.borrow_mut().szoveges_kereses_beallit(false);
            let felulet = app.global::<KeresoAllapot>();
            felulet.set_jelzes(NINCS_KERESES);
            felulet.set_szoveges_kereses(false);
            felulet.set_talalat_db(0);
            felulet.set_sav_lathato(false);
            self.opciok_szoveget_frissit(app);
            self.albumokat_szinkronizal(app);
            return None;
        }
        // egy még függőben lévő visszaállítás a valódi hely, nem a rács mostani görgetése
        let fuggoben = self.visszaallitando.take();
        if !szurt_volt {
            self.elotti_gorgetes = fuggoben.unwrap_or_else(|| app.get_gorgetes());
        }
        let teljes = utak.is_none();
        let osszes_db = utak.as_ref().map_or(0, HashSet::len);
        let utak = self.talalatokat_szukit(utak);
        // a PicasaPy a modell újratöltése után a sáv közepén álló képet követi (#718)
        let uj_nezet = {
            let mut allapot = self.allapot.borrow_mut();
            allapot.szoveges_kereses_beallit(szoveges && !teljes);
            let regi_hely = allapot.nezo_rejtett_hely();
            allapot.szurd(utak);
            // szűkítve is az összes találat száma él (#1115)
            allapot.talalat_db_beallit(osszes_db);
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
        crate::felulet::eszkozok_felulet::kereses_megvalaszolva(app, !self.valaszra_var);
        let talalat_db = self.kiirt_talalat_db();
        let jelzes = if self.szuro.keresoszoveg().is_empty() {
            NINCS_KERESES
        } else if talalat_db > 0 {
            VAN_TALALAT
        } else {
            NINCS_TALALAT
        };
        let felulet = app.global::<KeresoAllapot>();
        felulet.set_jelzes(jelzes);
        felulet.set_szoveges_kereses(szoveges && !teljes);
        felulet.set_talalat_db(talalat_db);
        felulet.set_sav_lathato(!teljes);
        felulet.set_sav_szoveg(szukites::sav_szoveg(&self.allapot.borrow(), &ora).into());
        felulet.set_talalat_kifejezes(self.szuro.keresoszoveg().trim().into());
        self.helyadat_gombot_frissit(app);
        self.opciok_szoveget_frissit(app);
        self.albumokat_szinkronizal(app);
        uj_nezet
    }

    /// A keresőbeállítások eredményszövege a PicasaPy `searchBarText` szabálya szerint.
    fn opciok_szoveget_frissit(&self, app: &AppWindow) {
        let felulet = app.global::<KeresoAllapot>();
        let szoveg = if !self.szuro.keresoszoveg().is_empty() {
            if self.nincs_talalat() {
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
                Some(Gomb::Masodpeldany) => {
                    szukites::sav_szoveg(&allapot, &szukites::Ora::Meretlen)
                }
                None => String::new(),
            }
        };
        felulet.set_opciok_szoveg(szoveg.into());
    }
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
                kereses.szukites_torlese();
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
    pub(super) fn kereso_utem(&mut self, app: &AppWindow) {
        {
            let mut kereses = self.kereses.borrow_mut();
            kereses.gorgetest_visszaallit(app);
            if self.kesz_az_indulas() {
                kereses.indulas_befejezodott();
            }
        }
        self.kereses_elotti_allapot(app);
    }

    /// A pillanatkép készül el, kilépés után az áll vissza (#7216).
    fn kereses_elotti_allapot(&mut self, app: &AppWindow) {
        // a visszaállítás a teljes lista megérkezése után áll
        let allapot = self.allapot.borrow();
        let teljes_lista =
            !allapot.szurt() && (app.get_racs_tartalom() > 0.0 || allapot.lathato_db() == 0);
        drop(allapot);
        let vissza = if teljes_lista {
            self.kereses.borrow_mut().visszaallitando_kijeloles.take()
        } else {
            None
        };
        if let Some(elotti) = vissza {
            if let Some(mappa) = elotti
                .mappa
                .as_deref()
                .and_then(|ut| self.allapot.borrow().mappa_index_ut(ut))
            {
                self.valassz_mappat_gorgetes_nelkul(app, mappa);
            }
            let mut kijeloles = crate::kijeloles::Kijeloles::uj();
            let allapot = self.allapot.borrow();
            let (sorok, kurzor) = visszaallitas_azonositoi(
                allapot.fotok.iter().map(|foto| foto.ut.as_path()),
                &elotti,
            );
            drop(allapot);
            kijeloles.visszaallit(sorok, kurzor);
            let kurzor = kijeloles.kurzor();
            self.kijeloles = kijeloles;
            self.kijeloles_frissites(app);
            // a visszaállított kép látható területre görget
            if let Some(kurzor) = kurzor {
                app.set_racs_felhasznalo_gorgetett(true);
                self.kurzorhoz_gorget(app, kurzor);
            }
            return;
        }
        if self.kereses.borrow().visszaallitando_kijeloles.is_some()
            || !self.kereses.borrow().pillanatkep_kell
        {
            return;
        }
        self.pillanatkepet_vesz(app);
    }

    /// A pillanatkép egyszer, a keresés indulásakor, szűkítés előtt (#1039).
    fn pillanatkepet_vesz(&mut self, app: &AppWindow) {
        if !self.kereses.borrow().pillanatkep_kell {
            return;
        }
        self.kereses.borrow_mut().pillanatkep_kell = false;
        let sor = usize::try_from(app.get_aktiv_mappa()).ok();
        let mappa = sor.and_then(|sor| {
            self.oldalsav_kezelo
                .borrow()
                .lista
                .row_data(sor)
                .map(|elem| elem.ut.to_string())
        });
        let allapot = self.allapot.borrow();
        let ut = |id: usize| allapot.fotok.get(id).map(|foto| foto.ut.clone());
        let elotti = KeresesElotti {
            mappa,
            kepek: self
                .kijeloles
                .kijelolt()
                .iter()
                .filter_map(|&id| ut(id))
                .collect(),
            kurzor: self.kijeloles.kurzor().and_then(ut),
        };
        drop(allapot);
        self.kereses.borrow_mut().elotti = Some(elotti);
    }

    /// Album megnyitásakor a keresés törlődik, ahogy a PicasaPy
    /// `openAlbum` útján (#602).
    pub(super) fn kereses_torlese(&self, app: &AppWindow) {
        // album nyitásakor az új kijelölés marad, visszaállítás nincs
        let mut kereses = self.kereses.borrow_mut();
        kereses.elotti = None;
        kereses.kereses_folyamatban = false;
        kereses.pillanatkep_kell = false;
        kereses.torles(app);
        kereses.visszaallitando_kijeloles = None;
    }

    /// A háttérszál válasza: a rács szűkül, és az elrejtett kép kijelölése elvész.
    pub(super) fn keresesi_valasz(
        &mut self,
        app: &AppWindow,
        sorszam: u64,
        talalat: Result<Option<HashSet<PathBuf>>, String>,
    ) {
        // a pillanatkép a szűkítés előtt készül, ha az ütem még nem vette
        self.pillanatkepet_vesz(app);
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

#[cfg(test)]
#[path = "helyadat_974_tesztek.rs"]
mod helyadat_974_tesztek;

#[cfg(test)]
#[path = "kereses_helyadat_tesztek.rs"]
mod helyadat_tesztek;
