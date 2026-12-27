//! A néző eseménykezelőinek bekötése: megnyitás, lapozás, bezárás (#391); az állapotsor azonnal frissül.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, ModelRc};

use super::{
    allapotsor::{self, StatusPrioritas},
    racs_felulet::{self, FeluletiEsemeny},
    Kezelo,
};
use crate::beallitas_tar::BeallitasIro;
use crate::felulet_generalt::NezoNagyitasAllapot;
use crate::munkasok::Eredmeny;
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::{MintaKeres, SzerkesztoMunkas};
use crate::{naplo, AppWindow, EffektAllapot, HibasavAllapot, KepalairasAllapot};

#[path = "nezo_meret_figyelo.rs"]
mod meret_figyelo;
use meret_figyelo::nezett_megnyitas;
pub(super) use meret_figyelo::{meretfigyelo_utem, NezoMeretFigyelo};
#[path = "finomhangolas_felulet.rs"]
mod finomhangolas;
#[path = "kepalairas_felulet.rs"]
pub(super) mod kepalairas;
pub(super) use finomhangolas::{minta_erkezett, MintaValasz};
#[path = "nezo_vagas_felulet.rs"]
mod nezo_vagas_felulet;
#[path = "nezo_felulet_param_elonezet.rs"]
mod param_elonezet;
#[path = "nezo_felulet_param_panel.rs"]
mod param_panel;
pub(crate) use nezo_vagas_felulet::szoveg::felirat_atvetel_kihagyva_beallit;
#[cfg(test)]
use param_panel::param_recent_szin;
use param_panel::{effekt_param_esemeny, frissit_effekt_param_panel, EffektParamEsemeny};
pub(crate) use param_panel::{param_minta_erkezett, param_recent_szin_beallit};
#[path = "nezo_felulet_beallitas.rs"]
mod beallitas;
#[path = "nezo_felulet_filmszalag.rs"]
mod filmszalag;
#[path = "ketkep_felulet.rs"]
pub(super) mod ketkep_felulet;
#[path = "nezo_felulet_param_puck.rs"]
mod param_puck;
#[path = "nezo_felulet_param_spektrum.rs"]
mod param_spektrum;
#[path = "nezo_felulet_szin_mru.rs"]
mod szin_mru;
#[path = "vagas_arany_felulet.rs"]
mod vagas_arany_felulet;
pub(super) use beallitas::{egyeni_aranyok_betoltese, enter_beallitas_alkalmazasa, foto_video_e};
pub(super) use filmszalag::{filmszalag_frissites, filmszalag_tartalmazza};
pub(super) use nezo_vagas_felulet::szoveg::atnevezve as szoveg_atnevezve;
pub(super) use nezo_vagas_felulet::szoveg::lathatosag_valtozott as szoveg_lathatosag_valtozott;
pub(super) use nezo_vagas_felulet::vorosszem_szinkron;
#[path = "nezo_szerkeszto_mentes.rs"]
mod szerkeszto_mentes;
impl Kezelo {
    pub(crate) fn nyiss_nezot(&self, app: &AppWindow, id: usize) -> bool {
        megnyitas_frissitessel(
            app,
            &self.allapot,
            id,
            &self.eredmeny_ki,
            &self.sav.prioritas(),
            &self.szerkeszto,
        )
    }

    /// A képernyőkép útja nem köti be a néző visszahívásait, a képaláírás sávja e nélkül üres
    /// maradna (#610).
    pub(crate) fn bekot_kepalairast(&self, app: &AppWindow) {
        kepalairas::bekot(app, &self.allapot, &self.eredmeny_ki, None);
    }

    pub(crate) fn varj_nagy_kepre(
        &mut self,
        app: &AppWindow,
        hatarido: Duration,
    ) -> Result<(), String> {
        let veg = Instant::now() + hatarido;
        loop {
            let maradek = veg.saturating_duration_since(Instant::now());
            if maradek.is_zero() {
                return Err("a megnyitott nagy kép betöltése időtúllépéssel leállt".to_string());
            }
            let eredmeny = self
                .be
                .recv_timeout(maradek)
                .map_err(|h| format!("a megnyitott nagy kép nem érkezett meg: {h}"))?;
            let nagy_erkezett = matches!(eredmeny, Eredmeny::Nagy { .. });
            self.egy_eredmeny(app, eredmeny);
            if nagy_erkezett {
                // az ütem a teljes sort kiüríti: előbb hívva a várt képet is elvinné
                self.kepernyokep_utem(app);
                return Ok(());
            }
        }
    }
}

/// Előkészíti a szerkesztő állapotát és háttérmunkását az ablak indulásakor.
pub(super) fn indit_szerkesztot(
    app: &AppWindow,
    eredmeny_ki: &Sender<Eredmeny>,
) -> (Rc<RefCell<Szerkeszto>>, Option<SzerkesztoMunkas>) {
    let szerkeszto = Rc::new(RefCell::new(Szerkeszto::default()));
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    let munkas = Some(SzerkesztoMunkas::indit(eredmeny_ki.clone()));
    (szerkeszto, munkas)
}

/// Feldolgozza a nézőhöz és a szerkesztőhöz tartozó háttéreredményeket; a többit visszaadja.
pub(super) fn feldolgoz_eredmenyt(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
    eredmeny: Eredmeny,
) -> Option<Eredmeny> {
    match eredmeny {
        Eredmeny::Nagy {
            id,
            megnyitas_sorszam,
            foto,
            kep,
            lanc,
            crop,
            filters_hiba,
            forgatas,
            figyelmeztetes,
            eredeti,
        } => {
            let allapot = allapot.borrow();
            if let Some(aktualis_id) = nezett_megnyitas(&allapot, &foto, megnyitas_sorszam, id) {
                if let Some(eredeti) = eredeti.as_ref() {
                    let gyorskep = app.global::<crate::GyorsNezoAllapot>();
                    gyorskep.set_fajl_szel(eredeti.forras_meret.0.min(i32::MAX as u32) as i32);
                    gyorskep.set_fajl_mag(eredeti.forras_meret.1.min(i32::MAX as u32) as i32);
                }
                match filters_hiba {
                    Some(hiba) => app
                        .global::<HibasavAllapot>()
                        .set_szoveg(format!("Szerkesztési lánc olvasási hiba: {hiba}").into()),
                    // a képre nem került lépés nem olvasási hiba: előnézeti üzenet (#658)
                    None => szerkeszto_mentes::elonezet_uzenet(app, figyelmeztetes),
                }
                crate::nezo_felirat::forras_beallit(app, eredeti.as_ref());
                // a videó képkockája csak látvány, mint az olvashatatlan képnél: nem szerkeszthető (#715)
                if let Some(eredeti) = eredeti.filter(|_| !foto_video_e(&foto)) {
                    szerkeszto.borrow_mut().kep_betoltve_vagassal(
                        aktualis_id,
                        lanc,
                        crop,
                        Some(foto.ut.clone()),
                        eredeti.clone(),
                    );
                    let mut sz = szerkeszto.borrow_mut();
                    nezo_vagas_felulet::vagas_allapot_szinkron(app, &mut sz, munkas);
                    crate::nezo_eszkuz::retouch_ablak_merete(app, &mut sz, forgatas.into());
                    app.set_szerkeszto_allapot(sz.feluleti_allapot());
                    if sz.aktiv_eszkoz() == "crop" {
                        let vagatlan = sz.vagatlan_lanc();
                        if let (Some(munkas), Some(elonezet)) = (munkas, sz.elonezet()) {
                            let verzio = sz.render_verzio_novelese();
                            drop(sz);
                            munkas.render(id, verzio, elonezet, vagatlan, None);
                            return None;
                        }
                    }
                }
                if let Some(kep) = kep {
                    if !app.global::<crate::GyorsNezoAllapot>().get_forgatas_helyi() {
                        app.set_nezo_forgatas(forgatas.into());
                    }
                    meret_figyelo::video_latvany(foto_video_e(&foto).then(|| foto.ut.clone()));
                    crate::nezo_felirat::elonezet_latszik(app, false);
                    app.set_nezo_kep(kep_slintbe(&kep));
                }
            }
            None
        }
        Eredmeny::SzovegBetoltes { foto, betoltes } => {
            nezo_vagas_felulet::szoveg::nezett_betoltve(app, &allapot.borrow(), &foto, betoltes);
            None
        }
        Eredmeny::SzerkesztoKep {
            id,
            verzio,
            kep,
            figyelmeztetes,
            hisztogram,
        } => {
            if szerkeszto.borrow().eredmeny_ervenyes(id, verzio) {
                match kep {
                    Ok(kep) => {
                        szerkeszto.borrow_mut().kep_kirajzolva(verzio);
                        crate::nezo_felirat::elonezet_latszik(app, false);
                        app.set_nezo_kep(kep_slintbe(&kep));
                        if let Some(gorbe) = hisztogram {
                            app.set_hisztogram_kep(kep_slintbe(&gorbe));
                        }
                        szerkeszto_mentes::elonezet_uzenet(app, figyelmeztetes);
                    }
                    Err(hiba) => szerkeszto_mentes::elonezet_uzenet(app, Some(hiba)),
                }
            }
            None
        }
        Eredmeny::SzerkesztettGorbe { id, verzio, gorbe } => {
            if szerkeszto.borrow().gorbe_ervenyes(id, verzio) {
                app.set_hisztogram_kep(kep_slintbe(&gorbe));
            }
            None
        }
        Eredmeny::NagyHisztogram {
            megnyitas_sorszam,
            foto,
            kep,
        } => {
            crate::hisztogram::nyitasi_gorbe_erkezett(
                app,
                &allapot.borrow(),
                &szerkeszto.borrow(),
                megnyitas_sorszam,
                &foto,
                &kep,
            );
            None
        }
        Eredmeny::KameraAdat {
            megnyitas_sorszam,
            foto,
            bal,
            jobb,
        } => {
            crate::hisztogram::kamera_adat_erkezett(
                app,
                &allapot.borrow(),
                megnyitas_sorszam,
                &foto,
                &bal,
                &jobb,
            );
            None
        }
        Eredmeny::SzerkesztoMentes {
            id,
            foto,
            mentes_sorszam,
            ini,
            eredmeny,
            faja,
        } => {
            allapot
                .borrow_mut()
                .szerkesztes_mentese_befejezodott(mentes_sorszam, eredmeny.is_ok());
            nezo_vagas_felulet::szoveg::mentes_kesz(app, mentes_sorszam, eredmeny.is_ok());
            ketkep_felulet::mentes_erkezett(app, mentes_sorszam, eredmeny.is_ok());
            if let Err(hiba) = eredmeny {
                naplo(&format!(
                    "{id}. kép ({}) szerkesztési mentési hiba: {hiba}",
                    foto.display()
                ));
                crate::figyelmezteto_felulet::mentesi_hiba(app, faja, &ini, &hiba);
            }
            None
        }
        Eredmeny::EffektCsempe(csempe) => {
            crate::effekt_csempek::erkezett(app, &szerkeszto.borrow(), csempe);
            None
        }
        Eredmeny::VagasJavaslatok {
            id,
            foto,
            sorszam,
            javaslatok,
        } => {
            nezo_vagas_felulet::javaslatok_erkeztek(
                app,
                szerkeszto,
                id,
                &foto,
                sorszam,
                &javaslatok,
            );
            None
        }
        Eredmeny::VorosszemAuto {
            id,
            foto,
            sorszam,
            eredmeny,
        } => {
            let mut sz = szerkeszto.borrow_mut();
            if sz.kep_id() == Some(id) && sz.foto_ut() == Some(foto.as_path()) {
                nezo_vagas_felulet::vorosszem_auto_kesz(app, &mut sz, munkas, sorszam, eredmeny);
            }
            None
        }
        Eredmeny::VagasEgyeniAranyok {
            lista,
            torles_kihagyva,
            last_ratio_key,
        } => {
            vagas_arany_felulet::betoltve(app, lista, torles_kihagyva, &last_ratio_key);
            None
        }
        mas => Some(mas),
    }
}

/// Megnyitja a képet a nézőben, és ha sikerült, az állapotsort is azonnal frissíti.
fn megnyitas_frissitessel(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<Eredmeny>,
    prioritas: &StatusPrioritas,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
) -> bool {
    // a dekódolás a képterület fizikai méretét kapja meg megnyitás előtt (#627)
    let ablak = app.window().size().to_logical(app.window().scale_factor());
    crate::munkasok::kepterulet::beallit(crate::munkasok::kepterulet::fizikai(
        ablak.width,
        ablak.height,
        app.window().scale_factor(),
    ));
    let megnyitotta = racs_felulet::kep_megnyitasa(app, allapot, id, ki);
    if megnyitotta {
        app.global::<NezoNagyitasAllapot>().invoke_illeszt();
        crate::gyorsnezo_932::kep_megnyitva(app, allapot);
        crate::hisztogram::doboz_uritese(app);
        filmszalag::filmszalag_frissites(app, allapot);
        szerkeszto.borrow_mut().betoltes_kezdese(id);
        frissit_effekt_param_panel(app, &szerkeszto.borrow());
        nezo_vagas_felulet::vorosszem_szinkron(app, &szerkeszto.borrow());
        app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
        allapotsor::esemenykori_frissites(app, &allapot.borrow(), prioritas, &[]);
        app.global::<KepalairasAllapot>().invoke_kep_valtott();
    }
    megnyitotta
}

/// A kép megnyitása (kattintás), a lapozás (nyilak) és a bezárás (Esc) visszahívásai.
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Eredmeny>,
    felulet_ki: &Sender<FeluletiEsemeny>,
    prioritas: &StatusPrioritas,
    szerkeszto: (
        &Rc<RefCell<Szerkeszto>>,
        Option<SzerkesztoMunkas>,
        Option<Rc<BeallitasIro>>,
    ),
) {
    let (szerkeszto, szerkeszto_munkas, iro) = szerkeszto;
    crate::nezo_kijelzo::bekot(app);
    let ketkep = (ki, prioritas, iro.clone());
    ketkep_felulet::bekot(app, allapot, szerkeszto, szerkeszto_munkas.clone(), ketkep);
    app.global::<EffektAllapot>()
        .set_param_szinpaletta(crate::effekt_szinpaletta::kep());
    let (gyenge, a, nyitas_ki, nyitas_prioritas, nyitas_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        ketkep_felulet::kep_megnyitva(
            &app,
            &a,
            id as usize,
            &nyitas_ki,
            &nyitas_prioritas,
            &nyitas_szerkeszto,
        );
    });
    let (gyenge, a, filmszalag_ki, filmszalag_prioritas, filmszalag_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_nezo_filmszalag_kep_megnyitva(move |id| {
        let Some(app) = gyenge.upgrade() else { return };
        let Ok(id) = usize::try_from(id) else { return };
        if !app.get_nezo_nyitva() {
            return;
        }
        let allapot = a.borrow();
        let horgony = allapot.nezo_horgony();
        // a horgonyra koppintva a PicasaPy sem vált képet
        if horgony == Some(id)
            || allapot.foto_helye(id).is_none()
            || !horgony.is_some_and(|horgony| filmszalag::azonos_mappaban(&allapot, horgony, id))
        {
            return;
        }
        drop(allapot);
        if ketkep_felulet::kerdez(&app, Some(id)) {
            return;
        }
        crate::nezo_eszkuz::eszkoz_lapozas_elott(&app);
        megnyitas_frissitessel(
            &app,
            &a,
            id,
            &filmszalag_ki,
            &filmszalag_prioritas,
            &filmszalag_szerkeszto,
        );
    });
    let (gyenge, a, lapozas_ki, lapozas_prioritas, lapozas_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_nezo_lapozas(move |irany| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(id) = a.borrow().nezo_szomszed(irany) else {
            return;
        };
        if ketkep_felulet::kerdez(&app, Some(id)) {
            return;
        }
        crate::nezo_eszkuz::eszkoz_lapozas_elott(&app);
        megnyitas_frissitessel(
            &app,
            &a,
            id,
            &lapozas_ki,
            &lapozas_prioritas,
            &lapozas_szerkeszto,
        );
    });
    // A nyomva tartott nyíl ismétlő üteme; hogy a gomb még le van-e nyomva, a Slint-oldali
    // ütemező nézi (#718).
    let (ism_app, ism_allapot) = (app.as_weak(), Rc::clone(allapot));
    app.on_nezo_nyil_tartott(move |irany| {
        let Some(app) = ism_app.upgrade() else { return };
        let van_szomszed = ism_allapot.borrow().nezo_szomszed(irany).is_some();
        if app.get_nezo_nyitva() && van_szomszed {
            app.invoke_nezo_lapozas(irany);
        }
    });
    let esc_munkas = szerkeszto_munkas.clone();
    let (gyenge, a, esc_ki, esc_prioritas, esc_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        felulet_ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        if app.global::<crate::GyorsNezoAllapot>().get_aktiv() {
            app.window().set_fullscreen(false);
            app.global::<crate::GyorsNezoAllapot>().set_aktiv(false);
        }
        let nezo_nyitva = app.get_nezo_nyitva();
        if nezo_nyitva && ketkep_felulet::kerdez(&app, None) {
            return;
        }
        // rejtett nézett képnél a sáv közepén álló kép lesz kijelölve, mint a PicasaPy-ban (#718)
        let nezet_id = ketkep_felulet::bezarasi_kep(&app, &a.borrow());
        // nyitott néző nélkül ez az Esc a könyvtárban: a kijelölést törli
        if nezo_nyitva {
            if let Some(id) = nezet_id {
                let _ = esc_ki.send(FeluletiEsemeny::KepKattintas(id, false, false));
            }
        } else {
            let _ = esc_ki.send(FeluletiEsemeny::KijelolesTorlese);
        }
        // a félbehagyott feliratot még a nézett kép ismeretében kell lezárni
        app.global::<KepalairasAllapot>().invoke_lezaras();
        a.borrow_mut().nezett = None;
        if nezo_nyitva {
            crate::hisztogram::doboz_uritese(&app);
            // a görbe teljes felbontású forrása bezárás után nem marad a memóriában (#716)
            if let Some(munkas) = &esc_munkas {
                munkas.gorbe_tar_uritese();
            }
        }
        app.set_nezo_filmszalag(ModelRc::default());
        app.set_nezo_nyitva(false);
        app.set_nezo_aktualis_video(false);
        app.set_nezo_kep(Image::default());
        crate::effekt_csempek::alaphelyzet(&app);
        ketkep_felulet::nezo_bezarva(&app, &a, &esc_szerkeszto, esc_munkas.as_ref());
        esc_szerkeszto.borrow_mut().uresre();
        nezo_vagas_felulet::szoveg::kep_bezarva(&app);
        frissit_effekt_param_panel(&app, &esc_szerkeszto.borrow());
        nezo_vagas_felulet::vagas_allapot_szinkron(&app, &mut esc_szerkeszto.borrow_mut(), None);
        app.set_szerkeszto_allapot(esc_szerkeszto.borrow().feluleti_allapot());
        // a közben törölt kép nem kijelölhető, ilyenkor a rács összesítése jár a sávra
        let kijelolt: Vec<usize> = nezet_id
            .filter(|&id| id < a.borrow().fotok.len())
            .into_iter()
            .collect();
        allapotsor::esemenykori_frissites(&app, &a.borrow(), &esc_prioritas, &kijelolt);
    });
    let gyenge = app.as_weak();
    app.global::<EffektAllapot>()
        .on_valasztva(move |sorszam, shift| {
            let Some(app) = gyenge.upgrade() else { return };
            let muvelet = if shift { "effekt-shift" } else { "effekt" };
            app.invoke_szerkeszto_esemeny(muvelet.into(), sorszam as f32);
        });
    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_csuszka(move |index, ertek| {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(
                &app,
                &a,
                &ed,
                mw.as_ref(),
                EffektParamEsemeny::Csuszka(index as usize, f64::from(ertek)),
                None,
            );
        });

    kepalairas::bekot(app, allapot, ki, iro.clone());
    param_puck::bekot(app, allapot, szerkeszto, szerkeszto_munkas.clone());
    param_spektrum::bekot(
        app,
        allapot,
        szerkeszto,
        szerkeszto_munkas.clone(),
        iro.clone(),
    );

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_jelolo(move |index, ertek| {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(
                &app,
                &a,
                &ed,
                mw.as_ref(),
                EffektParamEsemeny::Jelolo(index as usize, ertek),
                None,
            );
        });

    let (gyenge, a, ed, mw, szin_mru_iro) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
        iro.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_szin(move |index, szin| {
            let Some(app) = gyenge.upgrade() else { return };
            effekt_param_esemeny(
                &app,
                &a,
                &ed,
                mw.as_ref(),
                EffektParamEsemeny::Szin(index as usize, szin.as_str()),
                szin_mru_iro.as_deref(),
            );
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>()
        .on_param_minta(move |index, nx, ny| {
            let Some(app) = gyenge.upgrade() else { return };
            let Some(munkas) = mw.as_ref() else { return };
            if index < 0 {
                return;
            }
            let Some(id) = a.borrow().nezett else { return };
            let Some(foto) = a.borrow().fotok.get(id).cloned() else {
                return;
            };
            let mut szerkeszto = ed.borrow_mut();
            if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
                return;
            }
            let (Some(eredeti), Some(alap)) =
                (szerkeszto.elonezet(), szerkeszto.effekt_piszkozat_lanc())
            else {
                return;
            };
            let generacio = szerkeszto.minta_kerese();
            munkas.minta(MintaKeres {
                id,
                foto: foto.ut,
                alap,
                generacio,
                eredeti,
                crop: szerkeszto.crop().map(str::to_owned),
                nx: f64::from(nx),
                ny: f64::from(ny),
                param_index: Some(index as usize),
            });
            app.global::<EffektAllapot>().set_param_pipetta_cel(-1);
        });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>().on_param_alkalmaz(move || {
        let Some(app) = gyenge.upgrade() else { return };
        effekt_param_esemeny(
            &app,
            &a,
            &ed,
            mw.as_ref(),
            EffektParamEsemeny::Alkalmaz,
            None,
        );
    });

    let (gyenge, a, ed, mw) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    app.global::<EffektAllapot>().on_param_megse(move || {
        let Some(app) = gyenge.upgrade() else { return };
        effekt_param_esemeny(&app, &a, &ed, mw.as_ref(), EffektParamEsemeny::Megse, None);
    });

    finomhangolas::bekot_pipettat(app, allapot, szerkeszto, szerkeszto_munkas.clone());

    let sz_vagas = Rc::clone(szerkeszto);
    let munkas_vagas = szerkeszto_munkas.clone();
    nezo_vagas_felulet::bekot_vagas_visszahivasok(
        app,
        allapot,
        ki,
        prioritas,
        &sz_vagas,
        munkas_vagas,
        iro,
    );

    let (gyenge, a, szerkeszto, munkas) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas,
    );
    app.on_szerkeszto_esemeny(move |muvelet, ertek| {
        let Some(app) = gyenge.upgrade() else { return };
        if param_elonezet::kezeld(&app, &a, &szerkeszto, munkas.as_ref(), &muvelet) {
            return;
        }
        if app.global::<EffektAllapot>().get_param_panel_nyitva()
            && matches!(muvelet.as_str(), "undo" | "redo")
        {
            return;
        }
        let Some(munkas) = munkas.as_ref() else {
            return;
        };
        let Some(id) = a.borrow().nezett else { return };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };

        let eredeti_ellenorzott = {
            let sz = szerkeszto.borrow();
            if sz.kep_id() != Some(id) || sz.foto_ut() != Some(foto.ut.as_path()) {
                None
            } else {
                sz.elonezet()
            }
        };
        let Some(eredeti) = eredeti_ellenorzott else {
            match muvelet.as_str() {
                "text-lapozas" => {
                    nezo_vagas_felulet::szoveg::lapozas(&app, &mut szerkeszto.borrow_mut());
                }
                "retouch-cancel" => {
                    let mut sz = szerkeszto.borrow_mut();
                    let _ = sz.retouch_megse();
                    app.set_szerkeszto_allapot(sz.feluleti_allapot());
                }
                _ if muvelet.ends_with("-cancel") => {
                    nezo_vagas_felulet::forras_nelkuli_megse(&app, &mut szerkeszto.borrow_mut());
                }
                _ => {}
            }
            return;
        };
        let vagas_valasz = nezo_vagas_felulet::esemeny_kezelese(
            &app,
            &a,
            &szerkeszto,
            munkas,
            id,
            eredeti.clone(),
            (muvelet.as_str(), ertek),
        );
        if let Some(false) = vagas_valasz {
            return;
        }

        let eredeti = {
            let mut szerkeszto = szerkeszto.borrow_mut();
            if muvelet == "fill-close" {
                szerkeszto.deritofeny_latogatas_lezar();
                let _ = szerkeszto.effekt_piszkozat_megse();
                frissit_effekt_param_panel(&app, &szerkeszto);
                let lanc = szerkeszto.lanc().to_owned();
                szerkeszto_mentes::elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            // a Finomhangolás csúszkái húzás közben csak az előnézetet mozgatják (#551)
            if let Some(lanc) =
                szerkeszto.finom_elonezet_muvelettel(muvelet.as_str(), f64::from(ertek))
            {
                szerkeszto_mentes::elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if muvelet == "finom-megszakit" {
                let _ = szerkeszto.finom_megszakitasa();
                let lanc = szerkeszto.lanc().to_owned();
                szerkeszto_mentes::elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            let mentes = if let Some(vagas_mentes) = vagas_valasz {
                vagas_mentes
            } else if let Some(fill_mentes) = szerkeszto_mentes::fill_esemeny(
                &app,
                &mut szerkeszto,
                munkas,
                id,
                &eredeti,
                muvelet.as_str(),
                f64::from(ertek),
            ) {
                if !fill_mentes {
                    return;
                }
                true
            } else {
                szerkeszto_mentes::csempe_muvelet(&app, &mut szerkeszto, muvelet.as_str(), ertek)
            };
            if szerkeszto.effekt_piszkozat_aktiv() {
                // a beállítópanel piszkozata csak előnézet, a lánc mentése az Alkalmazáskor jön (#550)
                let lanc = szerkeszto
                    .effekt_piszkozat_lanc()
                    .unwrap_or_else(|| szerkeszto.lanc().to_owned());
                frissit_effekt_param_panel(&app, &szerkeszto);
                szerkeszto_mentes::elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if !mentes {
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                return;
            }
            eredeti
        };
        szerkeszto_mentes::mentes_kuldese(&app, &a, &szerkeszto, munkas, id, &foto, eredeti);
    });
}
#[cfg(test)]
#[path = "szerkeszto_felulet_tesztek.rs"]
mod felulet_tesztek;

#[cfg(test)]
#[path = "szerkeszto_vagas_felulet_tesztek.rs"]
mod vagas_felulet_tesztek;
