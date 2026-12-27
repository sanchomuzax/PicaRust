//! A rács kijelölési, billentyű- és méreteseményei.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Instant;

use slint::{ComponentHandle, Model, ModelRc};

use crate::beallitas::{MAX_BELYEGMERET, MIN_BELYEGMERET};
use crate::elrendezes;
use crate::kijeloles::CsoportTartomany;
use crate::racsmodell::{Allapot, RacsModell};
use crate::{beallitas_tar::tarolt_cella_meret, mappalista_nezet::TaroltErtek};
use crate::{AppWindow, HelyiMenuAllapot};

use super::{munkasok, Kezelo};

#[path = "racs_felulet_csoport.rs"]
mod csoport;
#[path = "racs_felulet_esemeny.rs"]
mod esemeny;
#[path = "racs_felulet_talca.rs"]
mod talca;
#[cfg(test)]
#[path = "racs_felulet_tulajdonsag_905.rs"]
mod tulajdonsag_905;
pub(super) use csoport::mappa_valasztasa;
use csoport::{album_ugras, csoport_sorbol, csoport_tartomany, mappa_a_kepnel};
pub(crate) use esemeny::FeluletiEsemeny;

/// A rácsot a modellhez köti a látható sorablak két kérdésével együtt: melyik az első látható sor,
/// és milyen magas a lista. A képernyőkép-mód a többi eseményt nem köti be, ezt igen.
pub(super) fn modellt_beallit(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    modell: &Rc<RacsModell>,
) {
    app.set_sorok(ModelRc::from(Rc::clone(modell)));
    // rajzolás közben senki nem írja az állapotot; ha mégis, a lista eleje látszik
    let a = Rc::clone(allapot);
    app.on_racs_elso_sor(move |gorgetes, kepsor, _sor_db| {
        a.try_borrow().map_or(0, |a| {
            i32::try_from(elrendezes::elso_lathato_sor(gorgetes, &a.sorok, kepsor)).unwrap_or(0)
        })
    });
    let a = Rc::clone(allapot);
    app.on_racs_lista_magassag(move |kepsor, _sor_db| {
        a.try_borrow().map_or(0.0, |a| {
            elrendezes::sor_teteje(&a.sorok, a.sorok.len(), kepsor)
        })
    });
}
/// A rács eseményeit köti be (kattintás, Összes kijelölése, méretcsúszka, Ctrl+Home, Ctrl+End).
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    super::athelyezes_felulet::bekot(app, felulet_ki);
    let kep_ki = felulet_ki.clone();
    app.on_kep_kattintas(move |id, ctrl, shift| {
        let _ = kep_ki.send(FeluletiEsemeny::KepKattintas(id as usize, ctrl, shift));
    });
    let minden_ki = felulet_ki.clone();
    app.on_minden_kijeloles(move || {
        let _ = minden_ki.send(FeluletiEsemeny::MindenKijeloles);
    });
    let torles_ki = felulet_ki.clone();
    app.on_kijeloles_torles(move || {
        let _ = torles_ki.send(FeluletiEsemeny::KijelolesTorlese);
    });
    let megforditas_ki = felulet_ki.clone();
    app.on_kijeloles_megfordit(move || {
        let _ = megforditas_ki.send(FeluletiEsemeny::KijelolesMegforditasa);
    });
    let idorend = app.global::<crate::IdorendAllapot>();
    let album_ki = felulet_ki.clone();
    idorend.on_album_mutatas(move |token, kep| {
        let _ = album_ki.send(FeluletiEsemeny::AlbumValasztva(token.into()));
        let _ = album_ki.send(FeluletiEsemeny::KepUtKijeloles(kep.into()));
    });
    let mappa_ki = felulet_ki.clone();
    idorend.on_mappa_albumbol(move |mappa| {
        let mappa = String::from(mappa);
        let _ = mappa_ki.send(FeluletiEsemeny::MappaUtValasztva(mappa.clone()));
        let _ = mappa_ki.send(FeluletiEsemeny::MappaElsoKepe(mappa));
    });
    let meret_ki = felulet_ki.clone();
    app.on_cella_meret_valtozott(move |meret| {
        let _ = meret_ki.send(FeluletiEsemeny::CellaMeret(meret));
    });
    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_konyvtar_szele(move |vegere| {
        let Some(app) = gyenge.upgrade() else { return };
        app.set_racs_felhasznalo_gorgetett(true);
        konyvtar_szelere(&app, &a, vegere);
    });
    let (gyenge, a) = (app.as_weak(), Rc::clone(allapot));
    app.on_album_ugras(move |lefele| {
        let Some(app) = gyenge.upgrade() else { return };
        album_ugras(&app, &a, lefele);
    });
    let leiras_ki = felulet_ki.clone();
    app.on_leiras_szerkesztve(move |mappa, szoveg| {
        if let Ok(mappa) = usize::try_from(mappa) {
            let _ = leiras_ki.send(FeluletiEsemeny::LeirasSzerkesztve(mappa, szoveg.into()));
        }
    });
    let csillag_ki = felulet_ki.clone();
    app.on_fejlec_csillagozottak(move || {
        let _ = csillag_ki.send(FeluletiEsemeny::CsillagozottakKijelolese);
    });
}
/// Ctrl+Home és Ctrl+End: csak a rács görög, a kijelölés és az oldalsáv érintetlen
/// (PicasaPy `LightboxFeed.qml`, `scrollToFeedEdge`).
pub(super) fn konyvtar_szelere(app: &AppWindow, allapot: &RefCell<Allapot>, vegere: bool) {
    if !vegere {
        app.set_gorgetes(0.0);
        return;
    }
    // szűrés közben az utolsó látszó mappa számít
    let utolso = elrendezes::utolso_mappa(&allapot.borrow().sorok);
    if let Some(mappa) = utolso {
        mappa_valasztasa(app, allapot, mappa);
    }
}
/// A Nézet menü feliratmód-parancsait a rács eseménysorába teszi, a többit a mappanézet kezeli.
pub(super) fn bekot_nezet_menu(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<super::oldalsav_felulet::OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    let (gyenge, allapot, oldalsav, felirat_ki) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(oldalsav_kezelo),
        felulet_ki.clone(),
    );
    app.on_nezet_menu_valasztva(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        let azonosito = azonosito.as_str();
        let mod_ertek = crate::belyegfelirat::menu_mod(azonosito).unwrap_or(azonosito);
        if crate::belyegfelirat::MODOK.contains(&mod_ertek) {
            oldalsav.borrow_mut().felirat_mod_felhasznaloi_valtas = true;
            let _ = felirat_ki.send(FeluletiEsemeny::BelyegfeliratMod(mod_ertek.to_owned()));
        } else if azonosito == "menuViewHidden" {
            let _ = felirat_ki.send(FeluletiEsemeny::RejtettKepekKapcsolo);
        } else {
            super::oldalsav_felulet::nezet_menu_valasztas(&app, &allapot, &oldalsav, azonosito);
        }
    });
    let hidden = app.global::<crate::felulet_generalt::RejtettJelszoAllapot>();
    let kezeles_ki = felulet_ki.clone();
    hidden.on_kezeles_kerve(move || {
        let _ = kezeles_ki.send(FeluletiEsemeny::RejtettJelszoKezelesKerve);
    });
    let jelszo_ki = felulet_ki.clone();
    hidden.on_bekuldes(move |jelszo| {
        let _ = jelszo_ki.send(FeluletiEsemeny::RejtettJelszoBekuldes(jelszo.into()));
    });
    let csere_ki = felulet_ki.clone();
    hidden.on_csere_kerve(move || {
        let _ = csere_ki.send(FeluletiEsemeny::RejtettJelszoCsereKerve);
    });
    let torles_ki = felulet_ki.clone();
    hidden.on_torles_kerve(move || {
        let _ = torles_ki.send(FeluletiEsemeny::RejtettJelszoTorlesKerve);
    });
    let megse_ki = felulet_ki.clone();
    hidden.on_megse_kert(move || {
        let _ = megse_ki.send(FeluletiEsemeny::RejtettJelszoMegse);
    });
    let tulajdonsag = app.global::<crate::TulajdonsagAllapot>();
    let tulajdonsag_ki = felulet_ki.clone();
    tulajdonsag.on_kapcsol(move || {
        let _ = tulajdonsag_ki.send(FeluletiEsemeny::TulajdonsagokKapcsol);
    });
}
/// Az induló beállítások között érkező feliratmódot is a rácsra alkalmazza.
pub(super) fn alkalmaz_indulo_beallitas(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    indulo: crate::munkasok::InduloBeallitas,
) {
    let rejtett_beallitas = (
        indulo.tarolt.rejtettek_latszanak.clone(),
        indulo.tarolt.rejtett_jelszo_lenyomat.clone(),
    );
    let szin_mru = indulo.tarolt.szin_mru.clone();
    let mod_ertek = indulo.tarolt.felirat_mod.clone();
    let cella_meret = tarolt_cella_meret(indulo.tarolt.cella_meret.as_deref());
    super::nezo_felulet::enter_beallitas_alkalmazasa(app, &indulo);
    crate::beallitasok_felulet::indulo_beallitas_alkalmazasa(app, &indulo);
    super::nezo_felulet::felirat_atvetel_kihagyva_beallit(&indulo.tarolt);
    let felhasznaloi_valtas = kezelo
        .oldalsav_kezelo
        .borrow()
        .felirat_mod_felhasznaloi_valtas;
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_indulo_beallitas(app, indulo);
    super::nezo_felulet::param_recent_szin_beallit(app, &szin_mru);
    if !felhasznaloi_valtas {
        if let Some(mod_ertek) = mod_ertek {
            kezelo.belyegfelirat_mod_beallit(app, &mod_ertek, false);
        }
    }
    if kezelo.allapot.borrow().mentett_cella_meret.is_none() {
        kezelo.allapot.borrow_mut().mentett_cella_meret = Some(cella_meret);
        app.set_cella_meret(f32::from(cella_meret));
        kezelo.atmeretezes(app);
    }
    super::rejtett_kepek_felulet::indulo_beallitas(kezelo, app, rejtett_beallitas);
}
/// A rácsban megnyitott kép előnézetét azonnal, a teljes képet háttérben kéri.
pub(crate) fn kep_megnyitasa(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<munkasok::Eredmeny>,
) -> bool {
    let (foto, elonezet, megnyitas_sorszam, fuggoben_levo_szerkesztes) = {
        let mut allapot = allapot.borrow_mut();
        let Some((foto, elonezet)) = allapot.megnyit(id) else {
            return false;
        };
        let megnyitas_sorszam = allapot.nagy_kep_sorszam_novel();
        let fuggoben_levo_szerkesztes = allapot.fuggoben_levo_szerkesztes(&foto.ut);
        (foto, elonezet, megnyitas_sorszam, fuggoben_levo_szerkesztes)
    };
    app.set_nezo_cim(foto.ut.display().to_string().into());
    // az előnézet a rács már elforgatott bélyegképe: a forgatás a nagy képpel jön (#683)
    app.set_nezo_forgatas(0);
    crate::nezo_felirat::elonezet_latszik(app, true);
    app.set_nezo_kep(elonezet.unwrap_or_default());
    app.set_nezo_aktualis_video(super::nezo_felulet::foto_video_e(&foto));
    if !app.get_nezo_nyitva() {
        app.set_nezo_nyitva(true);
    }
    crate::hisztogram::megnyitott_kep_betoltese(
        id,
        megnyitas_sorszam,
        foto,
        fuggoben_levo_szerkesztes,
        ki.clone(),
    );
    true
}
impl Kezelo {
    /// A háttérből érkező csillagállapotot átadja a rács modelljének.
    pub(super) fn csillagok_beallit(&mut self, kepek: HashSet<PathBuf>) {
        if self.allapot.borrow_mut().csillagok_beallit(kepek) {
            self.modell.ujraepit();
        }
    }
    /// A rács teendői egy időzítőütemben: a keresés, az üres rács üzenete, az Esc-nek szóló
    /// kijelölésjelzés és az oszlopszám.
    pub(super) fn racs_utem(&mut self, app: &AppWindow) {
        self.atnevezes_utem(app);
        // a keresés utáni visszagörgetés erre a jelzőre vár
        app.set_racs_tartalom(self.allapot.borrow().teljes_magassag());
        self.kereso_utem(app);
        app.set_ures_racs_uzenet(crate::ures_allapot::uzenet_latszik(
            self.indulo.kesz,
            self.mappa_sor.len(),
            self.figyelo_olvasas.olvas(Instant::now()),
            self.allapot.borrow().lathato_db(),
        ));
        // A van_kijeloles csak a rácsé; a tálca külön jelző (#967).
        let van = !self.kijeloles.kijelolt().is_empty();
        app.set_van_kijeloles(van);
        let van_talca = crate::keptalca::felulet::van_talca_tartalom();
        app.global::<crate::AthelyezesAllapot>().set_export_engedelyezett(
            (van || van_talca) && !app.get_nezo_nyitva());
        if let Some(gyorstar) = self.gyorstar.as_deref() {
            let allapot = self.allapot.borrow();
            self.tulajdonsag
                .frissit(app, &allapot, self.kijeloles.kijelolt(), gyorstar);
        }
        self.atmeretezes(app);
    }
    pub(crate) fn kepernyokep_allapot(
        &mut self,
        app: &AppWindow,
        kijelolt: Option<usize>,
        cella_meret: u16,
    ) -> Result<(), String> {
        app.set_cella_meret(f32::from(cella_meret));
        self.atmeretezes(app);
        let Some(id) = kijelolt else { return Ok(()) };
        if id >= self.allapot.borrow().fotok.len() {
            return Err(format!("hibás --kijelolt index: {id}"));
        }
        let (mappa, csoport) = {
            let allapot = self.allapot.borrow();
            let mappa = mappa_a_kepnel(&allapot, id);
            let csoport = mappa.and_then(|mappa| {
                let tartomany = allapot.mappak[mappa].tartomany;
                CsoportTartomany::uj(tartomany.elso, tartomany.elso + tartomany.db - 1)
            });
            (mappa, csoport)
        };
        self.kijeloles.kattintas(id, false, false, csoport);
        if let Some(mappa) = mappa {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
        Ok(())
    }
    pub(super) fn feluleti_esemenyek(&mut self, app: &AppWindow) {
        while let Ok(esemeny) = self.felulet_be.try_recv() {
            self.sav.bevitel(Instant::now());
            let kijeloles_elotte = self
                .van_atnevezes_pillanatkep()
                .then(|| self.kijeloles.clone());
            if self.mappa_mozgas_elutasit(app, &esemeny) {
                continue;
            }
            match esemeny {
                FeluletiEsemeny::MappaValasztva(mappa) => {
                    self.regi_kijeloles_elengedese(app, mappa);
                    self.valassz_mappat(app, mappa);
                }
                FeluletiEsemeny::MappaUtValasztva(ut) => {
                    {
                        let mut ok = self.oldalsav_kezelo.borrow_mut();
                        let mut a = self.allapot.borrow_mut();
                        ok.albumok.vissza_konyvtarba(
                            app,
                            &mut a,
                            &mut self.kijeloles,
                            &self.modell,
                        );
                    }
                    let mappa = self.allapot.borrow().mappa_index_ut(&ut);
                    if let Some(mappa) = mappa {
                        self.kijeloles.mappa_valtas();
                        self.kijeloles_frissites(app);
                        self.valassz_mappat(app, mappa);
                    }
                }
                FeluletiEsemeny::AlbumValasztva(token) => {
                    self.kereses_torlese(app);
                    let mut ok = self.oldalsav_kezelo.borrow_mut();
                    let mut a = self.allapot.borrow_mut();
                    ok.albumok.album_valasztas(
                        app,
                        &mut a,
                        &mut self.kijeloles,
                        &self.modell,
                        &token,
                    );
                    drop((a, ok));
                    // az album-váltás törli a kijelölést, a kép helyi menüje is ezt lássa
                    self.kijeloles_kozzetetele(app);
                }
                FeluletiEsemeny::KepKattintas(id, ctrl, shift) => {
                    self.kep_kattintasa(app, id, ctrl, shift);
                }
                FeluletiEsemeny::KepUtKijeloles(ut) => {
                    let cel = std::path::Path::new(&ut);
                    let id = self.allapot.borrow().fotok.iter().position(|f| f.ut == cel);
                    if let Some(id) = id {
                        self.kep_kattintasa(app, id, false, false);
                    }
                }
                FeluletiEsemeny::MappaElsoKepe(ut) => {
                    let id = {
                        let a = self.allapot.borrow();
                        a.mappa_index_ut(&ut)
                            .and_then(|index| a.mappak.get(index))
                            .map(|mappa| mappa.tartomany)
                            // a szűrt vagy rejtett kép nem jelölhető ki
                            .and_then(|t| {
                                (t.elso..t.elso + t.db).find(|id| a.foto_helye(*id).is_some())
                            })
                    };
                    if let Some(id) = id {
                        self.kep_kattintasa(app, id, false, false);
                    }
                }
                FeluletiEsemeny::BelyegfeliratMod(mod_ertek) => {
                    self.belyegfelirat_mod_beallit(app, &mod_ertek, true);
                }
                FeluletiEsemeny::MindenKijeloles => self.minden_kijeloles(app),
                FeluletiEsemeny::KijelolesMegforditasa => self.kijeloles_megforditasa(app),
                FeluletiEsemeny::KijelolesTorlese => {
                    // ugyanaz a törlés, mint mappaváltáskor
                    self.kijeloles.mappa_valtas();
                    self.kijeloles_frissites(app);
                }
                FeluletiEsemeny::CellaMeret(meret) => {
                    let meret = crate::beallitas_tar::kerekitett_cella_meret(meret);
                    app.set_cella_meret(f32::from(meret));
                    self.atmeretezes(app);
                    // a csúszka már átállította a tulajdonságot, a mentetthez mérünk
                    if self.allapot.borrow().mentett_cella_meret != Some(meret) {
                        self.allapot.borrow_mut().mentett_cella_meret = Some(meret);
                        if let Some(iro) = &self.oldalsav_kezelo.borrow().iro {
                            iro.cella_meretet_ment(meret);
                        }
                    }
                }
                FeluletiEsemeny::PicasaMappakUjratoltese(gyorstar) => {
                    munkasok::picasa::indit_mappak_ujratoltes(
                        self.gyoker.clone(),
                        gyorstar,
                        self.eredmeny_ki.clone(),
                        false,
                    );
                }
                FeluletiEsemeny::ImportUtaniUjratoltes(gyorstar, importalt_gyokerek) => {
                    munkasok::picasa::indit_mappak_ujratoltes_gyokerekkel(
                        self.gyoker.clone(),
                        gyorstar,
                        self.eredmeny_ki.clone(),
                        self.csak_gyoker,
                        importalt_gyokerek,
                    );
                }
                FeluletiEsemeny::LeirasSzerkesztve(mappa, szoveg) => {
                    let ut = self.allapot.borrow().mappa_ut(mappa);
                    if let Some(ut) = ut {
                        self.leiras_iro.ment(ut, szoveg);
                    }
                }
                FeluletiEsemeny::CsillagozottakKijelolese => self.csillagozottak_kijelolese(app),
                FeluletiEsemeny::AthelyezesKerelem(id, cel) => {
                    let utak = self.huzott_utak(id);
                    self.athelyezes.kerelem(utak, cel);
                }
                FeluletiEsemeny::AthelyezesValasz(kod) => {
                    self.athelyezes.valasz(app, kod, self.gyorstar.as_deref())
                }
                FeluletiEsemeny::TorlesKesz(utak) => self.torles_kesz(app, &utak),
                FeluletiEsemeny::AthelyezesUjMappaba(album) => self.uj_mappaba(app, album),
                FeluletiEsemeny::AtnevezesKerelem => self.atnevezes_nyitas(app),
                FeluletiEsemeny::MappaAthelyezesKerelem(ut) => {
                    self.mappa_athelyezes_kerelem(app, ut)
                }
                FeluletiEsemeny::ExportalasKerelem => self.exportalas_nyitas(app),
                // Csak mappára ejtés számít; külső programba húzás nincs.
                FeluletiEsemeny::TalcaHuzasVege(utak, x, y) => {
                    if let Some((_, cel)) = super::athelyezes_felulet::cel_a_pontban(app, x, y) {
                        self.athelyezes.kerelem(utak, cel);
                    }
                }
                FeluletiEsemeny::TalcaParancs(p, utak) => self.talca_parancs(app, p, &utak),
                FeluletiEsemeny::HatterkepKerelem => self.hatterkep_keres(app),
                FeluletiEsemeny::HatterkepValasz(elfogadva) => {
                    self.hatterkep_valasz(app, elfogadva)
                }
                FeluletiEsemeny::ExportalasValasz(kod) => {
                    self.athelyezes
                        .export_valasz(app, kod, self.gyorstar.as_deref())
                }
                FeluletiEsemeny::AthelyezesZeneTallozas => self.athelyezes.zene_tallozas(app),
                FeluletiEsemeny::MappaUjraolvasas(ut) => self.figyelo_olvasas.ujraolvasast_ker(ut),
                FeluletiEsemeny::Gyujtemeny(e) => self.gyujtemeny_esemeny(app, e),
                FeluletiEsemeny::SorokValtoztak(sorok) => {
                    for sor in sorok {
                        self.modell.sor_valtozott(sor);
                    }
                }
                FeluletiEsemeny::EffektusSorokValtoztak(sorok, utak) => {
                    self.effektus_sorok_valtoztak(app, sorok, &utak);
                }
                FeluletiEsemeny::RejtettKepekKapcsolo => {
                    super::rejtett_kepek_felulet::kapcsolo(self, app);
                }
                FeluletiEsemeny::RejtettJelszoKezelesKerve => {
                    super::rejtett_kepek_felulet::jelszo_kezeles_kerese(self, app);
                }
                FeluletiEsemeny::RejtettJelszoImport => {
                    super::rejtett_kepek_felulet::zarj_importalt_jelszoval(self, app);
                }
                FeluletiEsemeny::RejtettJelszoBekuldes(jelszo) => {
                    super::rejtett_kepek_felulet::jelszo_bekuldese(self, app, &jelszo);
                }
                FeluletiEsemeny::RejtettJelszoCsereKerve => {
                    super::rejtett_kepek_felulet::csere_kerese(self, app);
                }
                FeluletiEsemeny::RejtettJelszoTorlesKerve => {
                    super::rejtett_kepek_felulet::torles_kerese(self, app);
                }
                FeluletiEsemeny::RejtettJelszoMegse => {
                    super::rejtett_kepek_felulet::megse(self, app);
                }
                FeluletiEsemeny::TulajdonsagokKapcsol => {
                    let Some(gyorstar) = self.gyorstar.as_deref() else {
                        continue;
                    };
                    let allapot = self.allapot.borrow();
                    self.tulajdonsag
                        .kapcsol(app, &allapot, self.kijeloles.kijelolt(), gyorstar);
                }
            }
            if kijeloles_elotte.is_some_and(|elotte| elotte != self.kijeloles) {
                self.csere_utani_kijeloles_elvetese();
            }
        }
    }
    /// A húzott képek útjai: a teljes kijelölés, ha a lenyomott kép is benne van.
    pub(super) fn huzott_utak(&self, lenyomott: usize) -> Vec<PathBuf> {
        let mut idk = self.kijeloles.kijelolt().to_vec();
        if !idk.contains(&lenyomott) {
            return Vec::new();
        }
        idk.sort_unstable();
        let allapot = self.allapot.borrow();
        idk.iter()
            .filter_map(|&id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
            .collect()
    }
    fn kep_kattintasa(&mut self, app: &AppWindow, id: usize, ctrl: bool, shift: bool) {
        let (mappa, kattintott_csoport, horgony_csoport, horgony_mappa, foto_db) = {
            let allapot = self.allapot.borrow();
            let mappa = mappa_a_kepnel(&allapot, id);
            let horgony = self.kijeloles.horgony().or(self.kijeloles.kurzor());
            let csoport = |sor: usize| {
                allapot.mappak.iter().find_map(|adat| {
                    (sor >= adat.tartomany.elso && sor < adat.tartomany.elso + adat.tartomany.db)
                        .then(|| {
                            CsoportTartomany::uj(
                                adat.tartomany.elso,
                                adat.tartomany.elso + adat.tartomany.db - 1,
                            )
                        })
                        .flatten()
                })
            };
            (
                mappa,
                csoport(id),
                horgony.and_then(csoport),
                horgony.and_then(|index| mappa_a_kepnel(&allapot, index)),
                allapot.fotok.len(),
            )
        };
        if id >= foto_db {
            return;
        }
        // induláskor a képkattintás után a hátralévő tartalom már nem ugorhat a fejlécre (#735)
        app.set_racs_felhasznalo_gorgetett(true);
        if !self.kijeloles.kijelolt().is_empty()
            && self.kijeloles.mappa_valtas_szukseges(kattintott_csoport)
        {
            self.kijeloles.mappa_valtas();
        }
        // A PicasaPy LightboxFeedSelection.qml applyThumbClick (164-173) a levágott végpontra
        // állítja a kurzort, ezért mappahatáron a horgonymappa marad aktív.
        self.kijeloles.kattintas(
            id,
            ctrl,
            shift,
            if shift {
                horgony_csoport.or(kattintott_csoport)
            } else {
                kattintott_csoport
            },
        );
        let aktiv_mappa = shift.then_some(horgony_mappa).flatten().or(mappa);
        if let Some(mappa) = aktiv_mappa {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
    }
    fn belyegfelirat_mod_beallit(&mut self, app: &AppWindow, mod_ertek: &str, mentes: bool) {
        if !self.allapot.borrow_mut().felirat_mod_beallit(mod_ertek) {
            return;
        }
        app.set_belyegfelirat_mod(mod_ertek.into());
        app.set_racs_sor_magassag(self.allapot.borrow().sor_magassag());
        self.modell.ujraepit();
        if mentes {
            if let Some(iro) = &self.oldalsav_kezelo.borrow().iro {
                iro.ment(vec![(
                    crate::belyegfelirat::BEALLITAS_KULCS,
                    TaroltErtek::Szoveg(mod_ertek.to_owned()),
                )]);
            }
        }
    }
    /// A fejléc ☆ gombja a PicasaPy `selectStarred()` szerint (paraméter nélkül hívódik): a
    /// csoportot a kijelölés vagy a mostani mappa adja, nem a megnyomott fejléc. Ha a csoportban
    /// nincs csillagos kép, a kijelölés üres lesz, mint a PicasaPyban.
    fn csillagozottak_kijelolese(&mut self, app: &AppWindow) {
        let Some(mappa) = self.kijelolesi_csoport(app) else {
            return;
        };
        let idk = self.allapot.borrow().csillagos_idk_csoportban(mappa);
        let van_csillagos = !idk.is_empty();
        self.kijeloles.kijelol_listat(idk);
        if van_csillagos {
            self.valassz_mappat_gorgetes_nelkul(app, mappa);
        }
        self.kijeloles_frissites(app);
    }

    /// A PicasaPy `_currentGroup()` sorrendje: a kurzor csoportja, ennek híján a mostani
    /// (oldalsávban választott) mappa, végül a rács első csoportja.
    fn kijelolesi_csoport(&self, app: &AppWindow) -> Option<usize> {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        // szűrés közben a találat nélküli mappa nincs a rácsban, ezért nem lehet célpont
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        self.kijeloles
            .kurzor()
            .and_then(|sor| mappa_a_kepnel(&allapot, sor))
            .or_else(|| aktiv_mappa.filter(a_racsban))
            .or_else(|| (0..allapot.mappak.len()).find(a_racsban))
    }

    fn valassz_mappat_gorgetes_nelkul(&self, app: &AppWindow, mappa: usize) {
        let Some(ut) = self.allapot.borrow().mappa_utja(mappa) else {
            return;
        };
        self.oldalsav_kezelo.borrow_mut().kijelol(app, &ut);
    }

    fn minden_kijeloles(&mut self, app: &AppWindow) {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        // szűrés közben a találat nélküli mappa nincs a rácsban, ezért nem lehet célpont
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        let mappa_csoportja = |mappa: usize| {
            allapot
                .mappak
                .get(mappa)
                .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
        };
        let csoport = aktiv_mappa
            .filter(a_racsban)
            .and_then(mappa_csoportja)
            .or_else(|| {
                self.kijeloles
                    .kurzor()
                    .and_then(|sor| csoport_sorbol(&allapot, sor))
            })
            .or_else(|| {
                (0..allapot.mappak.len())
                    .find(a_racsban)
                    .and_then(mappa_csoportja)
            });
        self.kijeloles
            .minden_kijeloles(allapot.fotok.len(), csoport);
        drop(allapot);
        self.kijeloles_frissites(app);
    }

    fn kijeloles_megforditasa(&mut self, app: &AppWindow) {
        let aktiv_mappa = self.aktiv_mappa_index(app);
        let allapot = self.allapot.borrow();
        let a_racsban = |mappa: &usize| !allapot.racs_szurt() || allapot.fejlec_db(*mappa) > 0;
        let mappa_csoportja = |mappa: usize| {
            allapot
                .mappak
                .get(mappa)
                .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
        };
        let csoport = aktiv_mappa
            .filter(a_racsban)
            .and_then(mappa_csoportja)
            .or_else(|| {
                self.kijeloles
                    .kurzor()
                    .and_then(|sor| csoport_sorbol(&allapot, sor))
            })
            .or_else(|| {
                (0..allapot.mappak.len())
                    .find(a_racsban)
                    .and_then(mappa_csoportja)
            });
        self.kijeloles
            .megfordit_kijelolest(allapot.fotok.len(), csoport);
        drop(allapot);
        self.kijeloles_frissites(app);
    }

    fn aktiv_mappa_index(&self, app: &AppWindow) -> Option<usize> {
        let sor = usize::try_from(app.get_aktiv_mappa()).ok()?;
        let ut = self
            .oldalsav_kezelo
            .borrow()
            .lista
            .row_data(sor)?
            .ut
            .to_string();
        let allapot = self.allapot.borrow();
        // album-nézetben egy mappa több szakaszban is állhat: a kurzoré az elsőbbség
        self.kijeloles
            .kurzor()
            .and_then(|id| mappa_a_kepnel(&allapot, id))
            .filter(|&mappa| allapot.mappa_utja(mappa).as_ref() == Some(&ut))
            .or_else(|| allapot.mappa_index_ut(&ut))
    }

    /// Mappaváltáskor a kijelölés megszűnik (PicasaPy `MainLibrarySelectionState.qml`).
    pub(super) fn regi_kijeloles_elengedese(&mut self, app: &AppWindow, mappa: usize) {
        let uj = self.mappa_csoport(mappa);
        if !self.kijeloles.kijelolt().is_empty() && self.kijeloles.mappa_valtas_szukseges(uj) {
            self.kijeloles.mappa_valtas();
            self.kijeloles_frissites(app);
        }
    }

    fn mappa_csoport(&self, mappa: usize) -> Option<CsoportTartomany> {
        self.allapot
            .borrow()
            .mappak
            .get(mappa)
            .map(|adat| csoport_tartomany(adat.tartomany.elso, adat.tartomany.db))
    }

    pub(super) fn kijeloles_frissites(&mut self, app: &AppWindow) {
        // a szűrés által elrejtett kép nem maradhat kijelölve
        let allapot = self.allapot.borrow();
        if allapot.racs_szurt() {
            self.kijeloles.szukit(|id| allapot.foto_helye(id).is_some());
        }
        drop(allapot);
        let erintett = self
            .allapot
            .borrow_mut()
            .kijeloles_frissit(self.kijeloles.kijelolt());
        for sor in erintett {
            self.modell.sor_valtozott(sor);
        }
        self.kijeloles_kozzetetele(app);
    }

    /// A kép helyi menüje innen tudja a kijelölés első képét és darabszámát.
    pub(crate) fn kijeloles_kozzetetele(&self, app: &AppWindow) {
        let kijelolt = self.kijeloles.kijelolt();
        let kijelolt_db = i32::try_from(kijelolt.len()).unwrap_or(i32::MAX);
        app.set_kijelolt_db(kijelolt_db);
        let elso = kijelolt.iter().min().and_then(|&id| i32::try_from(id).ok());
        let helyi = app.global::<HelyiMenuAllapot>();
        helyi.set_kijelolt_db(kijelolt_db);
        helyi.set_elso_kijelolt(elso.unwrap_or(-1));
        app.set_fokuszalt_kep(
            self.kijeloles
                .kurzor()
                .and_then(|id| i32::try_from(id).ok())
                .unwrap_or(-1),
        );
        app.set_van_foto_kijeloles(crate::mentes_masolat::van_foto_kijeloles(
            &self.allapot.borrow(),
        ));
        crate::keptalca::felulet::szinkron(
            app,
            &self.allapot,
            kijelolt,
            &self.oldalsav_kezelo,
            &self.felulet_ki,
        );
        self.allapotsor(app);
    }

    pub(super) fn atmeretezes(&mut self, app: &AppWindow) {
        let szelesseg = app.get_racs_szelesseg();
        let meret =
            app.get_cella_meret()
                .round()
                .clamp(f32::from(MIN_BELYEGMERET), f32::from(MAX_BELYEGMERET)) as u16;
        let meret_f32 = f32::from(meret);
        if app.get_cella_meret() != meret_f32 {
            app.set_cella_meret(meret_f32);
        }
        let sor_magassag = self.allapot.borrow().sor_magassag_merettel(meret_f32);
        app.set_racs_sor_magassag(sor_magassag);
        let oszlop = elrendezes::oszlopok_merettel(szelesseg, meret_f32);
        let (eddigi_oszlop, eddigi_meret, regi_sor_magassag, regi_sorok) = {
            let a = self.allapot.borrow();
            (a.oszlop, a.cella_meret(), a.sor_magassag(), a.sorok.clone())
        };
        if szelesseg <= 0.0 || (oszlop == eddigi_oszlop && meret == eddigi_meret) {
            return;
        }
        let felso =
            elrendezes::elso_lathato_sor(app.get_gorgetes(), &regi_sorok, regi_sor_magassag);
        let (cel, uj_sorok) = {
            let mut allapot = self.allapot.borrow_mut();
            let cel = allapot.meret_valaszt(meret, oszlop, felso);
            (cel, allapot.sorok.clone())
        };
        self.modell.ujraepit();
        app.set_gorgetes(elrendezes::gorgetes_sorhoz(
            &uj_sorok,
            cel,
            app.get_racs_magassag(),
            sor_magassag,
        ));
    }
}
