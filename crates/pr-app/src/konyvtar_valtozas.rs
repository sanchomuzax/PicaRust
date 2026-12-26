//! A háttérből érkező képtárváltozás, albumlista és betöltési darab alkalmazása, album-nézetben
//! is (#362).
use super::{Kezelo, UtemezettMappa};
use crate::album_nezet::FelretettKonyvtar;
use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::duplikatum_felulet::DuplikatumEsemeny;
use crate::duplikatum_felulet::FrissMappa;
use crate::munkasok::picasa::KizartMappak;
use crate::munkasok::{self, Mappa, Munka};
use crate::valtozas_alkalmaz::{self, NezoEredmeny, NezoTeendo};
use crate::AppWindow;
use pr_scan::{Lathatosag, Valtozasok};
use slint::Image;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Instant;

#[path = "konyvtar_valtozas_mappakezelo.rs"]
mod mappakezelo;
#[path = "konyvtar_valtozas_nezo.rs"]
mod nezo_atnevezes;
/// A mentett kizárás szűrője: a közös láthatósági szabály (#662), és a háttérben (linken át)
/// nem látszónak talált mappák (#535).
#[derive(Clone)]
pub(crate) struct KizarasSzuro {
    szabaly: Lathatosag,
    mappak: HashSet<PathBuf>,
}

impl KizarasSzuro {
    /// Igaz, ha a mappa nem látszik: a legközelebbi bejegyzése kizárás, vagy a háttérben
    /// kizártnak talált ős alatt áll, és nincs annál mélyebb befoglaló bejegyzése.
    pub(crate) fn erinti(&self, ut: &Path) -> bool {
        !self.szabaly.latszik(ut)
            || ut
                .ancestors()
                .find(|os| self.mappak.contains(*os))
                .is_some_and(|os| !self.szabaly.befoglalo_melyebben(ut, os))
    }

    fn mappak_nelkul(&self, mappak: Vec<Mappa>) -> Vec<Mappa> {
        mappak
            .into_iter()
            .filter(|mappa| !self.erinti(&mappa.ut))
            .collect()
    }

    /// A beérkező bejárás a kizárt mappák nélkül. `None`, ha csak kizárt kép volt benne: ilyenkor
    /// a korábbi állapot marad, ahogy a mindent kizáró mentésnél is.
    fn bejarasbol(
        &self,
        valtozasok: Valtozasok,
        mappak: Vec<Mappa>,
    ) -> Option<(Valtozasok, Vec<Mappa>)> {
        let volt_kep = van_kep(&mappak);
        let mappak = self.mappak_nelkul(mappak);
        if volt_kep && !van_kep(&mappak) {
            return None;
        }
        let megmarad = |utak: Vec<PathBuf>| -> Vec<PathBuf> {
            utak.into_iter().filter(|ut| !self.erinti(ut)).collect()
        };
        let valtozasok = Valtozasok {
            uj_mappak: megmarad(valtozasok.uj_mappak),
            uj_kepek: megmarad(valtozasok.uj_kepek),
            modosult_kepek: megmarad(valtozasok.modosult_kepek),
            ..valtozasok
        };
        Some((valtozasok, mappak))
    }
}

fn van_kep(mappak: &[Mappa]) -> bool {
    mappak.iter().any(|mappa| !mappa.fotok.is_empty())
}

impl Kezelo {
    /// A háttérből újratöltött képtár összevetése a jelenlegivel.
    pub(super) fn mappak_ujratoltese(&self, mappak: Vec<Mappa>) {
        let regiek = self.teljes_konyvtar();
        let aktiv = self
            .oldalsav_kezelo
            .borrow()
            .modell
            .aktiv_ut()
            .map(PathBuf::from);
        munkasok::picasa::indit_mappak_osszevetese(regiek, mappak, aktiv, self.eredmeny_ki.clone());
    }

    /// A mappafigyelő változása. Album-nézetben a rács a nézetet kapja, az oldalsáv és a
    /// keresés a teljes képtárat.
    pub(super) fn valtozasok_erkeztek(
        &mut self,
        app: &AppWindow,
        valtozasok: Valtozasok,
        mappak: Vec<Mappa>,
    ) {
        // a kizárás mentése előtt indult bejárás még hozhatja a kizárt mappát (#535)
        let Some((valtozasok, mappak)) = self.kizaras_szuro().bejarasbol(valtozasok, mappak) else {
            return;
        };
        self.mappa_sor.clear();
        if !mappak.is_empty() {
            self.indulo.sikeres_mappabetoltes();
        }
        self.konyvtarat_cserel(app, &valtozasok, mappak, None);
    }

    /// A Duplikátum-kereső háttérüzenetei. Feloldás után a rács csak az érintett mappákat veszi
    /// át újra, a PicasaPy `resyncOutputFolder`-e szerint.
    pub(super) fn duplikatum_utem(&mut self, app: &AppWindow) {
        while let Some(esemeny) = self.duplikatum.kovetkezo_esemeny() {
            self.sav.bevitel(Instant::now());
            self.duplikatum_esemeny(app, esemeny);
        }
        self.duplikatum.utem(app);
        self.duplikatum
            .kijeloles_kovetese(app, &self.allapot.borrow(), &self.kijeloles);
        // az induló betöltés közben a csere eldobná a még sorban álló mappákat
        if !self.mappa_sor.is_empty() {
            return;
        }
        let frissek = self.duplikatum.frissek_atvetele();
        self.mappakat_csereli(app, &frissek);
    }

    /// A háttérben újraolvasott mappák átvétele, a képtár többi része változatlan.
    pub(super) fn mappakat_csereli(&mut self, app: &AppWindow, frissek: &[FrissMappa]) {
        if frissek.is_empty() {
            return;
        }
        let regiek = self.teljes_konyvtar();
        let mappak = crate::duplikatum_felulet::mappak_csereje(&regiek, frissek);
        // a feloldás háttérszála csak olvasható mappát ad vissza: ezek és őseik megvannak a
        // lemezen, így a felület szála nem olvas lemezt (#735)
        let valtozasok = Valtozasok {
            letezo_megszunt_mappak: frissek
                .iter()
                .flat_map(|(ut, _)| ut.ancestors())
                .map(Path::to_path_buf)
                .collect(),
            ..pr_scan::kulonbseg(&regiek, &mappak)
        };
        self.valtozasok_erkeztek(app, valtozasok, mappak);
    }

    fn duplikatum_esemeny(&mut self, app: &AppWindow, esemeny: DuplikatumEsemeny) {
        match esemeny {
            DuplikatumEsemeny::Nyitas => {
                self.duplikatum
                    .nyitas(app, &self.allapot.borrow(), &self.kijeloles);
                // a PicasaPy `open()`-je eredmény nélkül azonnal keres
                self.duplikatum_keresese(app);
            }
            DuplikatumEsemeny::Hatokor(idx) => self.duplikatum.hatokor_valtozott(app, idx),
            DuplikatumEsemeny::Kereses => self.duplikatum_keresese(app),
            DuplikatumEsemeny::Megse => self.duplikatum.megse(),
            DuplikatumEsemeny::Megtartando(csoport, tag) => {
                self.duplikatum.megtartando(app, csoport, tag);
            }
            DuplikatumEsemeny::Mappaba(csoport) => {
                self.duplikatum
                    .duplikatumok_mappaba(app, csoport, self.gyorstar.as_deref());
            }
            DuplikatumEsemeny::Kukaba(csoport) => {
                self.duplikatum
                    .lomtarba(app, csoport, self.gyorstar.as_deref());
            }
            DuplikatumEsemeny::Bezaras => self.duplikatum.bezaras(app),
        }
    }

    fn duplikatum_keresese(&mut self, app: &AppWindow) {
        // a kizárt mappa aktív maradhat (#735), a keresés üres eredményt ad rá, nem hibát
        let szuro = self.kizaras_szuro();
        let oldalsav = self.oldalsav_kezelo.borrow();
        let aktiv = oldalsav.modell.aktiv_ut().map(Path::new);
        self.duplikatum.kereses_inditasa_szurovel(
            app,
            &self.allapot.borrow(),
            &self.kijeloles,
            aktiv,
            Some(szuro),
            self.gyorstar.as_deref(),
        );
    }

    pub(super) fn torles_kesz(&mut self, app: &AppWindow, toroltek: &[PathBuf]) {
        let torolt: HashSet<&Path> = toroltek.iter().map(PathBuf::as_path).collect();
        let elso_kijelolt = {
            let a = self.allapot.borrow();
            app.get_nezo_nyitva()
                .then_some(a.nezett)
                .flatten()
                .filter(|id| {
                    a.fotok
                        .get(*id)
                        .is_some_and(|f| torolt.contains(f.ut.as_path()))
                })
                .unwrap_or_else(|| self.kijeloles.kijelolt().iter().min().copied().unwrap_or(0))
        };
        let beragadt_nezo = {
            let a = self.allapot.borrow();
            // a kép után nincs több látszó kép: a nagy kép az utolsó marad
            let utolso = app.get_nezo_nyitva()
                && a.nezett.is_some_and(|id| {
                    (id + 1..a.fotok.len()).all(|kov| a.foto_helye(kov).is_none())
                        && a.fotok
                            .get(id)
                            .is_some_and(|f| torolt.contains(f.ut.as_path()))
                });
            utolso.then(|| (app.get_nezo_cim(), app.get_nezo_kep()))
        };
        let mut mappak = self.allapot.borrow().konyvtar_pillanatkep();
        for mappa in &mut mappak {
            mappa.fotok.retain(|f| !torolt.contains(f.ut.as_path()));
        }
        let valtozasok = Valtozasok {
            megszunt_kepek: toroltek.to_vec(),
            ..Default::default()
        };
        let munkak = self.racsot_cserel(app, &valtozasok, &mappak);
        self.hatterbe_kuld(munkak);
        if let Some((cim, kep)) = beragadt_nezo {
            app.set_nezo_cim(cim);
            app.set_nezo_kep(kep);
        }
        let allapot = self.allapot.borrow();
        let db = allapot.fotok.len();
        let lathato = |id: &usize| allapot.foto_helye(*id).is_some();
        let kovetkezo = (elso_kijelolt.min(db)..db)
            .find(lathato)
            .or_else(|| (0..elso_kijelolt.min(db)).rev().find(lathato));
        drop(allapot);
        self.kijeloles
            .kijelol_listat(kovetkezo.into_iter().collect());
        self.kijeloles_frissites(app);
    }

    /// A kizárás háttérszálon feloldott eredménye. Az éppen látható képtárból veszi ki a kizárt
    /// mappákat, ezért a mentés óta érkezett kép megmarad (#535). Az aktív mappa nem vált (#735).
    pub(super) fn kizaras_erkezett(&mut self, app: &AppWindow, eredmeny: KizartMappak) {
        {
            let oldalsav = self.oldalsav_kezelo.borrow();
            if oldalsav.kizart_gyokerek != eredmeny.kizart
                || oldalsav.befoglalo_gyokerek != eredmeny.befoglalo
            {
                return; // közben újabb mentés jött, ennek az eredménye elavult
            }
        }
        self.kizaras = Some(eredmeny);
        self.oldalsav_kezelo
            .borrow_mut()
            .mappakezelo_kizaras_megjott();
        let szuro = self.kizaras_szuro();
        let betoltott = self.teljes_konyvtar();
        let teljes = self.sorban_allokkal(betoltott.clone());
        let teljes_db = teljes.len();
        let volt_kep = van_kep(&teljes);
        let maradt = szuro.mappak_nelkul(teljes);
        // nincs mit kivenni, vagy minden kizárt lenne: a korábbi állapot marad
        if maradt.len() == teljes_db || (volt_kep && !van_kep(&maradt)) {
            // a rács nem változik, de a Mappakezelő utáni görgetés itt zárul le (#735)
            self.mappakezelo_gorgetes_frissites(app);
            return;
        }
        let betoltott = szuro.mappak_nelkul(betoltott);
        self.konyvtarat_cserel(app, &Valtozasok::default(), maradt, Some(&betoltott));
    }

    /// A betöltés sorában álló mappadarabok nélkül a lista még nem a teljes képtár.
    fn sorban_allokkal(&self, mut mappak: Vec<Mappa>) -> Vec<Mappa> {
        for utemezett in &self.mappa_sor {
            match mappak.last_mut() {
                Some(utolso) if utolso.ut == utemezett.mappa.ut => {
                    utolso.fotok.extend_from_slice(&utemezett.mappa.fotok);
                }
                _ => mappak.push(utemezett.mappa.clone()),
            }
        }
        mappak
    }

    fn kizaras_szuro(&self) -> KizarasSzuro {
        let oldalsav = self.oldalsav_kezelo.borrow();
        let mappak = self
            .kizaras
            .as_ref()
            .filter(|kizaras| {
                kizaras.kizart == oldalsav.kizart_gyokerek
                    && kizaras.befoglalo == oldalsav.befoglalo_gyokerek
            })
            .map(|kizaras| kizaras.mappak.clone())
            .unwrap_or_default();
        KizarasSzuro {
            szabaly: oldalsav.lathatosag(),
            mappak,
        }
    }

    /// A betöltés darabjaiból elhagyja a mentett kizárás alá esőket.
    pub(super) fn kizartak_nelkul(&self, mappak: Vec<UtemezettMappa>) -> Vec<UtemezettMappa> {
        let szuro = self.kizaras_szuro();
        mappak
            .into_iter()
            .filter(|utemezett| !szuro.erinti(&utemezett.mappa.ut))
            .collect()
    }

    /// Az új képtárat átadja az oldalsávnak, a rácsnak és a keresésnek. `betoltott` a rácsba már
    /// bekerült rész, ha a teljes lista a sorban álló mappákat is tartalmazza.
    fn konyvtarat_cserel(
        &mut self,
        app: &AppWindow,
        valtozasok: &Valtozasok,
        teljes: Vec<Mappa>,
        betoltott: Option<&[Mappa]>,
    ) {
        let racsba = betoltott.unwrap_or(&teljes);
        // az átnevezés felismeréséhez a csere előtti képtár kell, de csak ha az aktív mappa eltűnt
        let regi = self
            .oldalsav_kezelo
            .borrow()
            .aktiv_eltunhetett(valtozasok)
            .then(|| self.teljes_konyvtar());
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            if let Some(regi) = &regi {
                oldalsav.aktiv_a_valtozas_utan(valtozasok, regi, &teljes);
            }
            oldalsav.uj_kepek_erkeztek(&valtozasok.uj_kepek);
            oldalsav.alkalmaz_mappak(app, &teljes);
            oldalsav.albumok.konyvtar_valtozott(racsba);
            oldalsav.albumok.nezet()
        };
        let mut munkak = self.racsot_cserel(app, valtozasok, nezet.as_deref().unwrap_or(racsba));
        if let Some(nezet) = &nezet {
            munkak.extend(nezeten_kivuli_munkak(valtozasok, racsba, nezet));
        }
        self.hatterbe_kuld(munkak);
        // album-nézetben a rácson kívüli változás is adhat új borítót, ezért mindig kér (#352)
        self.kuldd_borito_munkakat();
        self.mappakezelo_gorgetes_frissites(app);
        self.kereses.borrow_mut().mappak_valtoztak(teljes);
    }

    /// A rács csak akkor épül újra, ha a rejtett képek változtak: az újraépítés elveszi a fókuszt a
    /// szerkesztés alatt álló leírásmezőtől.
    pub(super) fn racs_rejtett_adatai(
        &mut self,
        app: &AppWindow,
        rejtettek: HashSet<PathBuf>,
        sajat_rejtettek: HashSet<PathBuf>,
    ) {
        let (valtozott, uj_nezet) = {
            let mut allapot = self.allapot.borrow_mut();
            let regi_hely = allapot.nezo_rejtett_hely();
            let valtozott = allapot.rejtett_adatok_beallit(rejtettek, sajat_rejtettek);
            allapot.nezo_helyet_jegyez();
            (valtozott, allapot.nezo_eltolt_horgonyra_valt(regi_hely))
        };
        if let Some(id) = uj_nezet {
            self.nezo_ujratoltese(app, id);
        }
        if valtozott {
            self.modell.ujraepit();
            self.kijeloles_frissites(app);
            super::nezo_felulet::filmszalag_frissites(app, &self.allapot);
        }
    }

    /// A pótló indexolvasás utáni olvasatlan mappákat átadja a felületnek.
    pub(super) fn olvasatlan_mappak_erkeztek(&mut self, app: &AppWindow, mappak: HashSet<PathBuf>) {
        let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
        oldalsav.olvasatlan_betoltese(&mappak);
        oldalsav.szinkronizal(app);
    }

    /// Új albumlista a háttérből; az induló lista hozza a mappafigyelőnek szánt forrást is.
    pub(super) fn album_adat_erkezett(
        &mut self,
        app: &AppWindow,
        lista: AlbumLista,
        forras: Option<AlbumForras>,
        index_frissult: bool,
    ) {
        let frissites_eredmeny = forras.is_none() && index_frissult;
        let rejtett_kepek = lista.rejtettek().clone();
        let rejtett_mappak = lista.rejtett_mappak().clone();
        self.racs_rejtett_adatai(app, rejtett_kepek.clone(), lista.sajat_rejtettek().clone());
        self.oldalsav_kezelo.borrow_mut().rejtett_adatok_beallit(
            app,
            rejtett_mappak,
            rejtett_kepek,
        );
        let indulo_olvasatlan = forras
            .as_ref()
            .map(|albumok| albumok.indulo_olvasatlan().clone())
            .unwrap_or_default();
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            if !indulo_olvasatlan.is_empty() {
                oldalsav.olvasatlan_betoltese(&indulo_olvasatlan);
                oldalsav.szinkronizal(app);
            }
            if frissites_eredmeny {
                let lezarhato = !self.kereses.borrow().adatkeres_fuggoben();
                oldalsav.index_frissites_kesz(lezarhato);
            }
            oldalsav.albumok.forras_atvetele(forras);
            oldalsav.albumok.alkalmaz(app, lista);
            oldalsav.albumok.nezet()
        };
        if let Some(nezet) = nezet {
            self.album_nezetet_frissit(app, &nezet);
        }
    }

    /// A teljes képtár: album-nézetben a rács csak az album részhalmaza, a teljes képtár a
    /// félretett könyvtárban van. Az újraolvasás összevetése ezt használja, különben az albumon
    /// kívüli képek újnak látszanának.
    pub(super) fn teljes_konyvtar(&self) -> Vec<Mappa> {
        let felretett = self
            .oldalsav_kezelo
            .borrow()
            .albumok
            .felretett()
            .map(FelretettKonyvtar::mappak_masolata);
        felretett.unwrap_or_else(|| self.allapot.borrow().konyvtar_pillanatkep())
    }

    /// Betöltés album-nézet alatt: a darabok a félretett képtárba kerülnek, a rács az albumé
    /// marad.
    pub(super) fn felvesz_album_mellett(&mut self, app: &AppWindow, mappak: Vec<UtemezettMappa>) {
        let munkak: Vec<Munka> = mappak
            .iter()
            .flat_map(|utemezett| &utemezett.mappa.fotok)
            .map(|foto| gyorstar_munka(foto.clone()))
            .collect();
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav
                .albumok
                .betoltott(mappak.into_iter().map(|utemezett| utemezett.mappa));
            oldalsav.albumok.nezet()
        };
        self.indulo.sikeres_mappabetoltes();
        if let Some(nezet) = nezet {
            self.album_nezetet_frissit(app, &nezet);
        }
        self.hatterbe_kuld(munkak);
        self.kuldd_borito_munkakat();
    }

    /// Csak akkor cseréli az album-rácsot, ha a képei megváltoztak.
    pub(super) fn album_nezetet_frissit(&mut self, app: &AppWindow, nezet: &[Mappa]) {
        if !self.ugyanazok_a_kepek(nezet) {
            let munkak = self.racsot_cserel(app, &Valtozasok::default(), nezet);
            self.hatterbe_kuld(munkak);
        }
    }

    fn ugyanazok_a_kepek(&self, mappak: &[Mappa]) -> bool {
        let uj = mappak.iter().flat_map(|mappa| &mappa.fotok);
        self.allapot.borrow().fotok.iter().eq(uj)
    }

    /// Lecseréli a rács tartalmát, igazítja a kijelölést és a nézőt, és visszaadja az új és a
    /// módosult képek munkáit.
    fn racsot_cserel(
        &mut self,
        app: &AppWindow,
        valtozasok: &Valtozasok,
        mappak: &[Mappa],
    ) -> Vec<Munka> {
        self.atnevezes_modellcsere_elott(mappak);
        let mas_kepek = !self.ugyanazok_a_kepek(mappak);
        let alkalmazas = valtozas_alkalmaz::alkalmaz(
            &mut self.allapot.borrow_mut(),
            &mut self.kijeloles,
            valtozasok,
            mappak,
        );
        let kijeloles_sorai = self
            .allapot
            .borrow_mut()
            .kijeloles_frissit(self.kijeloles.kijelolt());
        // a kép helyi menüje a megmaradt kijelöléssel számoljon (#357)
        self.kijeloles_kozzetetele(app);
        if alkalmazas.racs_frissult || mas_kepek {
            self.modell.ujraepit();
            crate::helyimenu_felulet::zarj(app); // a megjelölt sorszám elavulhatott
        } else {
            for sor in kijeloles_sorai {
                self.modell.sor_valtozott(sor);
            }
        }
        self.nezot_igazit(app, &alkalmazas.nezo);
        if app.get_nezo_nyitva() {
            self.allapotsor(app);
        }
        alkalmazas.munkak
    }

    pub(super) fn nezo_ujratoltese(&self, app: &AppWindow, id: usize) {
        let Some(foto) = self.allapot.borrow().fotok.get(id).cloned() else {
            return;
        };
        self.nezot_igazit(app, &NezoEredmeny::Ujratoltendo { id, foto });
    }

    pub(super) fn nezot_igazit(&self, app: &AppWindow, nezo: &NezoEredmeny) {
        match valtozas_alkalmaz::feluleti_nezo_dontes(nezo, app.get_nezo_nyitva()) {
            NezoTeendo::NemTeendo => {
                if app.get_nezo_nyitva() && matches!(nezo, NezoEredmeny::Valtozatlan) {
                    if let Some(uj_id) = self.allapot.borrow().nezett {
                        let mut szerkeszto = self.szerkeszto.borrow_mut();
                        if szerkeszto.kep_id().is_some() && szerkeszto.kep_id() != Some(uj_id) {
                            szerkeszto.kep_id_frissitese(Some(uj_id));
                        }
                    }
                }
            }
            NezoTeendo::Ujratoltes => {
                if let NezoEredmeny::Ujratoltendo { id, foto } = nezo {
                    // másik fotóra váltás: ugyanaz, mint a lapozáskor (#718)
                    if app.get_nezo_cim().as_str() != foto.ut.display().to_string() {
                        crate::nezo_eszkuz::eszkoz_lapozas_elott(app);
                        self.nyiss_nezot(app, *id);
                    } else {
                        let mut szerkeszto = self.szerkeszto.borrow_mut();
                        szerkeszto.betoltes_kezdese(*id);
                        app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                        super::nezo_felulet::vorosszem_szinkron(app, &szerkeszto);
                        drop(szerkeszto);
                        app.set_nezo_kep(Image::default());
                        crate::hisztogram::doboz_uritese(app);
                        let (sorszam, szerkesztes) = {
                            let mut allapot = self.allapot.borrow_mut();
                            let sorszam = allapot.nagy_kep_sorszam_novel();
                            let szerkesztes = allapot.fuggoben_levo_szerkesztes(&foto.ut);
                            (sorszam, szerkesztes)
                        };
                        crate::hisztogram::megnyitott_kep_betoltese(
                            *id,
                            sorszam,
                            foto.clone(),
                            szerkesztes,
                            self.eredmeny_ki.clone(),
                        );
                    }
                }
            }
            NezoTeendo::Atnevezes => self.atnevezett_nezot_igazit(app, nezo),
            NezoTeendo::Kiurites => {
                let mut szerkeszto = self.szerkeszto.borrow_mut();
                szerkeszto.uresre();
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                drop(szerkeszto);
                app.set_nezo_cim(String::new().into());
                app.set_nezo_kep(Image::default());
                crate::hisztogram::doboz_uritese(app);
            }
        }
        if app.get_nezo_nyitva() {
            super::nezo_felulet::filmszalag_frissites(app, &self.allapot);
        }
    }

    /// Arckeresésre és bélyegképre küldi a képeket.
    fn hatterbe_kuld(&mut self, munkak: Vec<Munka>) {
        for munka in &munkak {
            let foto = &munka.foto;
            if !munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok) {
                self.arc_szamlalo.osszes.fetch_add(1, Ordering::SeqCst);
                let _ = self.arc_ki.send(foto.clone());
            }
        }
        self.munkak.hatter(munkak);
    }
}

/// A rácsban nem látszó kép munkája: a bélyegkép csak a gyorstárba készül el.
fn gyorstar_munka(foto: munkasok::Foto) -> Munka {
    Munka {
        id: 0,
        foto,
        mutat: false,
    }
}

/// Az album-nézetben nem látszó új és módosult képek munkái.
fn nezeten_kivuli_munkak(valtozasok: &Valtozasok, mappak: &[Mappa], nezet: &[Mappa]) -> Vec<Munka> {
    let latszo: HashSet<&Path> = nezet
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .map(|foto| foto.ut.as_path())
        .collect();
    let valtozott: HashSet<&Path> = valtozasok
        .uj_kepek
        .iter()
        .chain(&valtozasok.modosult_kepek)
        .map(PathBuf::as_path)
        .collect();
    mappak
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| valtozott.contains(foto.ut.as_path()))
        .filter(|foto| !latszo.contains(foto.ut.as_path()))
        .map(|foto| gyorstar_munka(foto.clone()))
        .collect()
}

#[cfg(test)]
#[path = "kizaras_sorrend_tesztek.rs"]
mod kizaras_sorrend;

/// A gyökér közvetlen almappái, amelyek alatt a mappák már ismertek.
pub(super) fn ismert_almappak(gyoker: &Path, mappak: &[Mappa]) -> HashSet<PathBuf> {
    mappak
        .iter()
        .filter_map(|m| m.ut.strip_prefix(gyoker).ok())
        .filter_map(|r| r.components().next())
        .map(|c| gyoker.join(c))
        .collect()
}

#[cfg(test)]
mod torles_tesztek {
    use super::super::*;
    use crate::felulet::racs_felulet::FeluletiEsemeny;
    use crate::munkasok::{Foto, Mappa};
    use crate::ures_allapot::tesztek::probaablak;
    use slint::PhysicalSize;
    use std::sync::atomic::{AtomicUsize, Ordering};
    type Proba = (
        Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
        AppWindow,
        Kezelo,
        PathBuf,
    );
    fn torles_proba() -> Result<Proba, String> {
        // a próbák egyszerre futnak: közös mappában egymás alól törölnék a fájlokat (#913)
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = std::env::temp_dir().join(format!(
            "pr-torles-racs-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&gyoker);
        let gyorstar = gyoker.join("gyorstar");
        std::fs::create_dir_all(&gyorstar).map_err(|e| e.to_string())?;
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            gyoker.clone(),
            gyorstar,
            Default::default(),
            Vec::new(),
        );
        let mappa_ut = gyoker.join("mappa");
        let fotok: Vec<Foto> = ["a.jpg", "b.jpg", "c.jpg"]
            .iter()
            .map(|nev| Foto {
                ut: mappa_ut.join(nev),
                meret: 4,
                mtime_ns: 0,
            })
            .collect();
        let mappa = Mappa {
            ut: mappa_ut.clone(),
            nev: "mappa".to_owned(),
            fotok,
        };
        kezelo.teszt_betolt_figyelo_nelkul(&app, vec![mappa])?;
        Ok((ablak, app, kezelo, mappa_ut))
    }
    fn torles_kesz(kezelo: &mut Kezelo, app: &AppWindow, ut: PathBuf) {
        let _ = kezelo
            .felulet_ki
            .send(FeluletiEsemeny::TorlesKesz(vec![ut]));
        kezelo.utem(app);
    }
    fn torles_utak(kezelo: &Kezelo) -> Vec<String> {
        kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
            .collect()
    }
    #[test]
    fn a_torles_kesz_frissiti_a_racsot_es_a_kijelolest() -> Result<(), String> {
        let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
        assert_eq!(torles_utak(&kezelo), ["a.jpg", "b.jpg", "c.jpg"]);
        kezelo.kijeloles.kijelol_listat(vec![1]);
        torles_kesz(&mut kezelo, &app, mappa_ut.join("b.jpg"));
        assert_eq!(
            torles_utak(&kezelo),
            ["a.jpg", "c.jpg"],
            "törölt sor maradt"
        );
        assert_eq!(kezelo.kijeloles.kijelolt(), [1], "nem lépett a következőre");
        torles_kesz(&mut kezelo, &app, mappa_ut.join("c.jpg"));
        assert_eq!(torles_utak(&kezelo), ["a.jpg"]);
        assert_eq!(kezelo.kijeloles.kijelolt(), [0], "nem az előző a kijelölt");
        Ok(())
    }
    /// Kikapcsolt Rejtett képek mellett a nézőben törölt kép után nem a rejtett nyílik meg (#718).
    #[test]
    fn a_torles_utan_nem_rejtett_kep_nyilik_meg() -> Result<(), String> {
        let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
        let rejtett = HashSet::from([mappa_ut.join("b.jpg")]);
        kezelo.allapot.borrow_mut().rejtettek_beallit(rejtett);
        app.set_nezo_nyitva(true);
        kezelo.allapot.borrow_mut().nezett = Some(0);
        app.set_nezo_cim(mappa_ut.join("a.jpg").display().to_string().into());
        torles_kesz(&mut kezelo, &app, mappa_ut.join("a.jpg"));
        assert!(
            app.get_nezo_cim().ends_with("c.jpg"),
            "néző: {}",
            app.get_nezo_cim()
        );
        // az utolsó látszó kép törlése után a rejtett megint nem léphet elő
        torles_kesz(&mut kezelo, &app, mappa_ut.join("c.jpg"));
        assert_eq!(torles_utak(&kezelo), ["b.jpg"]);
        assert!(
            app.get_nezo_cim().ends_with("c.jpg"),
            "néző: {}",
            app.get_nezo_cim()
        );
        Ok(())
    }
    /// Ha a törölt kép után már csak rejtett kép áll, a nagy kép az utolsó marad (#718).
    #[test]
    fn az_utolso_latszo_kep_torlese_utan_a_nagy_kep_marad() -> Result<(), String> {
        let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
        let rejtett = HashSet::from([mappa_ut.join("c.jpg")]);
        kezelo.allapot.borrow_mut().rejtettek_beallit(rejtett);
        app.set_nezo_nyitva(true);
        kezelo.allapot.borrow_mut().nezett = Some(1);
        app.set_nezo_cim(mappa_ut.join("b.jpg").display().to_string().into());
        torles_kesz(&mut kezelo, &app, mappa_ut.join("b.jpg"));
        assert_eq!(torles_utak(&kezelo), ["a.jpg", "c.jpg"]);
        assert!(
            app.get_nezo_cim().ends_with("b.jpg"),
            "néző: {}",
            app.get_nezo_cim()
        );
        Ok(())
    }
    #[test]
    fn a_nezo_aga_torles_utan() -> Result<(), String> {
        let (_ablak, app, mut kezelo, mappa_ut) = torles_proba()?;
        app.set_nezo_nyitva(true);
        kezelo.allapot.borrow_mut().nezett = Some(1);
        app.set_nezo_cim(mappa_ut.join("b.jpg").display().to_string().into());
        kezelo.kijeloles.kijelol_listat(vec![1]);
        kezelo.kijeloles.kijelol_listat(vec![0]);
        torles_kesz(&mut kezelo, &app, mappa_ut.join("b.jpg"));
        assert_eq!(torles_utak(&kezelo), ["a.jpg", "c.jpg"]);
        assert_eq!(kezelo.kijeloles.kijelolt(), [1], "régi rácsindexből indult");
        assert!(
            app.get_nezo_cim().ends_with("c.jpg"),
            "néző: {}",
            app.get_nezo_cim()
        );
        let ismert = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
            &[10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120],
            2,
            2,
        );
        app.set_nezo_kep(slint::Image::from_rgb8(ismert));
        let kep_elotte = app
            .get_nezo_kep()
            .to_rgb8()
            .ok_or("nincs kép")?
            .as_bytes()
            .to_vec();
        torles_kesz(&mut kezelo, &app, mappa_ut.join("c.jpg"));
        assert_eq!(torles_utak(&kezelo), ["a.jpg"]);
        assert!(app.get_nezo_nyitva(), "a néző bezárult");
        assert!(
            app.get_nezo_cim().ends_with("c.jpg"),
            "útvonal: {}",
            app.get_nezo_cim()
        );
        assert_eq!(
            app.get_nezo_kep().to_rgb8().ok_or("eltűnt")?.as_bytes(),
            kep_elotte.as_slice(),
            "a beragadt kép tartalma megváltozott"
        );
        Ok(())
    }
}
