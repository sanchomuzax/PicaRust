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
use crate::nezo_eszkuz::MegtartottNezo;
use crate::valtozas_alkalmaz::{self, NezoEredmeny, NezoTeendo};
use crate::AppWindow;
use pr_scan::{Lathatosag, Valtozasok};
use slint::{ComponentHandle, Image};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

#[cfg(test)]
#[path = "mappa_torles_942_felulet_tesztek.rs"]
mod mappa_torles_942;
#[path = "konyvtar_valtozas_mappakezelo.rs"]
mod mappakezelo;
#[path = "konyvtar_valtozas_mappa.rs"]
pub(super) mod mappamuvelet;
#[path = "konyvtar_valtozas_nezo.rs"]
mod nezo_atnevezes;
/// A mentett kizárás szűrője: a közös láthatósági szabály (#662), és a háttérben (linken át)
/// nem látszónak talált mappák (#535).
#[derive(Clone)]
pub(crate) struct KizarasSzuro {
    szabaly: Lathatosag,
    mappak: HashSet<PathBuf>,
    /// A programból törölt mappák: a törlés előtt indult bejárás még hozhatja őket (#942).
    torolt: Vec<PathBuf>,
}

impl KizarasSzuro {
    /// Igaz, ha a mappa nem látszik: törölték, a legközelebbi bejegyzése kizárás, vagy a háttérben
    /// kizártnak talált ős alatt áll, és nincs annál mélyebb befoglaló bejegyzése.
    pub(crate) fn erinti(&self, ut: &Path) -> bool {
        self.torolt.iter().any(|torolt| ut.starts_with(torolt))
            || !self.szabaly.latszik(ut)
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
        let oldalsav = self.oldalsav_kezelo.borrow();
        let aktiv = oldalsav.modell.aktiv_ut().map(PathBuf::from);
        let figyelt_gyokerek = oldalsav.befoglalo_gyokerek.clone();
        munkasok::picasa::indit_mappak_osszevetese_gyokerekkel(
            regiek,
            mappak,
            aktiv,
            self.gyoker.clone(),
            figyelt_gyokerek,
            self.eredmeny_ki.clone(),
        );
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
        let Some((valtozasok, mut mappak)) = self.kizaras_szuro().bejarasbol(valtozasok, mappak)
        else {
            return;
        };
        self.mappa_sor.clear();
        if !mappak.is_empty() {
            self.indulo.sikeres_mappabetoltes();
        }
        // a bejárás útvonal szerint adja a listát: a rendezett rács a sorrendjét tartja (#1066)
        self.mappak_racsrendben(&mut mappak);
        self.nezot_megtartva_cserel(app, &valtozasok, mappak, None);
    }

    /// A képtár cseréje; a nyitott néző megtartja a közben törölt nagy képet.
    fn nezot_megtartva_cserel(
        &mut self,
        app: &AppWindow,
        valtozasok: &Valtozasok,
        teljes: Vec<Mappa>,
        betoltott: Option<&[Mappa]>,
    ) {
        let torolt_nezett = {
            let allapot = self.allapot.borrow();
            app.get_nezo_nyitva()
                .then_some(allapot.nezett)
                .flatten()
                .and_then(|id| allapot.fotok.get(id))
                .filter(|foto| valtozasok.megszunt_kepek.contains(&foto.ut))
                .map(|_| MegtartottNezo::uj(app))
        };
        self.konyvtarat_cserel(app, valtozasok, teljes, betoltott);
        if let Some(torolt) = torolt_nezett {
            // a PicasaPy megtartja a törölt nagy képet, ha a sorszámán nem áll másik kép (#718)
            let van_masik = {
                let allapot = self.allapot.borrow();
                allapot
                    .nezett
                    .is_some_and(|id| allapot.fotok.get(id).is_some())
            };
            if !van_masik {
                torolt.visszaallit(app, &self.szerkeszto);
            }
        }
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
        // a törölt kép azonosítója és a látott sorrendbeli helye: keresés közben a kettő más
        let (elso_kijelolt, elso_hely) = {
            let a = self.allapot.borrow();
            let nezett = app
                .get_nezo_nyitva()
                .then_some(a.nezett)
                .flatten()
                .filter(|id| {
                    a.fotok
                        .get(*id)
                        .is_some_and(|f| torolt.contains(f.ut.as_path()))
                });
            let idk = nezett.map_or_else(|| self.kijeloles.kijelolt().to_vec(), |id| vec![id]);
            let hely = idk.iter().filter_map(|&id| a.foto_helye(id)).min();
            (idk.iter().min().copied().unwrap_or(0), hely)
        };
        let beragadt_nezo = {
            let a = self.allapot.borrow();
            // a kép után nincs több látszó kép: a nagy kép az utolsó marad
            let utolso = app.get_nezo_nyitva()
                && a.nezett.is_some_and(|id| {
                    let utana_nincs = a.foto_helye(id).map_or_else(
                        || (id + 1..a.fotok.len()).all(|kov| a.foto_helye(kov).is_none()),
                        |hely| hely + 1 >= a.lathato_db(),
                    );
                    // a gyorsnéző megadott sorrendjében a rács vége után is lehet utód
                    a.gyorsnezo_marad_kep(&torolt)
                        .map_or(utana_nincs, |marad| !marad)
                        && a.fotok
                            .get(id)
                            .is_some_and(|f| torolt.contains(f.ut.as_path()))
                });
            utolso.then(|| MegtartottNezo::uj(app))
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
        if let Some(torolt) = beragadt_nezo {
            torolt.visszaallit(app, &self.szerkeszto);
        }
        let allapot = self.allapot.borrow();
        let db = allapot.fotok.len();
        let lathato = |id: &usize| allapot.foto_helye(*id).is_some();
        // ugyanazon a látott helyen álló kép, a lista végén az utolsó
        let kovetkezo = match elso_hely {
            Some(hely) => allapot
                .lathato_db()
                .checked_sub(1)
                .and_then(|utolso| allapot.foto_a_helyen(hely.min(utolso))),
            None => (elso_kijelolt.min(db)..db)
                .find(lathato)
                .or_else(|| (0..elso_kijelolt.min(db)).rev().find(lathato)),
        };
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
    pub(super) fn sorban_allokkal(&self, mut mappak: Vec<Mappa>) -> Vec<Mappa> {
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
            torolt: self.figyelo_olvasas.torolt_jegyzek(),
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
    pub(super) fn konyvtarat_cserel(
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

    /// A rács mappáinak új sorrendje. A mappalista a saját adataiból már rendezett: a rácsból nem
    /// épülhet újra, mert ami ott nincs (például a még be nem töltött mappa), kiesne belőle.
    pub(super) fn racsot_atrendez(&mut self, app: &AppWindow, mappak: Vec<Mappa>) {
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.albumok.konyvtar_valtozott(&mappak);
            oldalsav.albumok.nezet()
        };
        let racsba = nezet.as_deref().unwrap_or(&mappak);
        let munkak = self.racsot_cserel(app, &Valtozasok::default(), racsba);
        self.hatterbe_kuld(munkak);
        self.mappakezelo_gorgetes_frissites(app);
        self.kereses.borrow_mut().mappak_valtoztak(mappak);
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

    /// A háttérszál mérése a most nem elérhető mappákról (#1021); csak változásnál rajzol újra.
    pub(super) fn elerhetetlen_mappak_erkeztek(
        &mut self,
        app: &AppWindow,
        mappak: &HashSet<PathBuf>,
    ) {
        let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
        if oldalsav.modell.elerhetetlen_betoltese(mappak) {
            oldalsav.szinkronizal(app);
        }
        oldalsav.elerhetetlen_meres(app);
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
        // az elrejtés előtt kezdett olvasás nem hozhatja vissza az elrejtett mappát (#1105)
        let lista = self.sajat_rejtesek_listaja(lista);
        let rejtett_kepek = lista.rejtettek().clone();
        let rejtett_mappak = lista.rejtett_mappak().clone();
        self.allapot
            .borrow_mut()
            .rejtett_mappak_beallit(rejtett_mappak.clone());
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

    /// A csillagra szűrt nézet a saját írás után azonnal követi a csillagot (PicasaPy
    /// `_refresh_view`): a keresés újraszűr, a Csillagozott képek albumból a levett csillagú kép
    /// kiesik. A teljes albumlistát a figyelő következő olvasása hozza.
    pub(super) fn csillag_valtozott(&mut self, app: &AppWindow, uj: &HashMap<PathBuf, bool>) {
        self.kereses.borrow_mut().csillagok_valtoztak(uj);
        let levett: HashSet<&Path> = uj
            .iter()
            .filter(|(_, csillag)| !**csillag)
            .map(|(ut, _)| ut.as_path())
            .collect();
        if levett.is_empty() {
            return;
        }
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.albumok.csillag_levetele(app, &levett);
            oldalsav.albumok.nezet()
        };
        if let Some(nezet) = nezet {
            self.album_nezetet_frissit(app, &nezet);
        }
    }

    /// Csak akkor cseréli az album-rácsot, ha a képei megváltoztak.
    pub(super) fn album_nezetet_frissit(&mut self, app: &AppWindow, nezet: &[Mappa]) {
        if !self.ugyanazok_a_kepek(nezet) {
            let kivett = self.kivett_nezett_megorzese(app, nezet);
            let munkak = self.racsot_cserel(app, &Valtozasok::default(), nezet);
            self.hatterbe_kuld(munkak);
            self.kivett_nezett_visszaallitasa(app, kivett);
        }
    }

    fn ugyanazok_a_kepek(&self, mappak: &[Mappa]) -> bool {
        let uj = mappak.iter().flat_map(|mappa| &mappa.fotok);
        self.allapot.borrow().fotok.iter().eq(uj)
    }

    /// A rács sorai és a képek útja a látott sorrendben.
    fn racs_rendje(&self) -> (Vec<crate::elrendezes::SorTipus>, Vec<PathBuf>) {
        let allapot = self.allapot.borrow();
        let utak = allapot.fotok.iter().map(|foto| foto.ut.clone());
        (allapot.sorok.clone(), utak.collect())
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
        let regi_rend = self.racs_rendje();
        // a képaláírás a sáv középső képéé
        let (megszunt_cel, atnevezesek) = {
            let allapot = self.allapot.borrow();
            let cel = allapot.nezo_celkep_ut();
            (
                cel.filter(|ut| valtozasok.megszunt_kepek.contains(ut)),
                allapot.atnevezesek_szama(),
            )
        };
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
        let (megszunt, modosult) = (&valtozasok.megszunt_kepek, &valtozasok.modosult_kepek);
        crate::keptalca::felulet::konyvtar_valtozott(app, megszunt, modosult);
        // a kép helyi menüje a megmaradt kijelöléssel számoljon (#357)
        self.kijeloles_kozzetetele(app);
        if alkalmazas.racs_frissult || mas_kepek {
            if self.racs_rendje() == regi_rend {
                // helyben frissül: az újraépítés a folyamatban lévő húzást is elvinné (#970)
                let sorok = self.allapot.borrow().sorok.len();
                (0..sorok).for_each(|sor| self.modell.sor_valtozott(sor));
            } else {
                self.modell.ujraepit();
            }
            crate::helyimenu_felulet::racscsere(app);
        } else {
            for sor in kijeloles_sorai {
                self.modell.sor_valtozott(sor);
            }
        }
        // a törölt kép félbehagyott képaláírása elvész, az átnevezetté és a nézetből csak kikerülté
        // nem
        let torolt_cel = megszunt_cel
            .is_some_and(|ut| self.allapot.borrow().mai_ut(ut.clone(), atnevezesek) == ut);
        let kepalairas = app.global::<crate::KepalairasAllapot>();
        if torolt_cel {
            kepalairas.invoke_elvetes();
        } else if matches!(alkalmazas.nezo, NezoEredmeny::Kiuritendo { .. }) {
            kepalairas.invoke_lezaras();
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
                    // másik fotóra váltás háttérből: a Retusálás, a döntés és
                    // a Szöveg nyitva marad az új képen (#922)
                    if app.get_nezo_cim().as_str() != foto.ut.display().to_string() {
                        crate::nezo_eszkuz::eszkoz_hattervaltas_elott(app);
                        self.nyiss_nezot(app, *id);
                    } else {
                        // ugyanaz az út, más tartalom: a belőle dekódolt teljes kép elavult
                        crate::nezo_megjelenitett::fajl_valtozott();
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
            crate::gyorsnezo_932::lapozogombok_frissit(app, &self.allapot);
        }
    }

    /// Arckeresésre és bélyegképre küldi a képeket.
    fn hatterbe_kuld(&mut self, munkak: Vec<Munka>) {
        for munka in &munkak {
            let foto = &munka.foto;
            if !munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok) {
                self.arc_szamlalo.hatterbe(foto.clone(), &self.arc_ki);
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
#[path = "konyvtar_torles_tesztek.rs"]
mod torles_tesztek;
