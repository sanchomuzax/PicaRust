//! A néző (nagy nézet) eseménykezelőinek bekötése: megnyitás, lapozás és bezárás (#391).
//! A megnyitás és a lapozás után az állapotsor azonnal a néző sorát írja.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};

use super::allapotsor::{self, StatusPrioritas};
use super::racs_felulet::{self, FeluletiEsemeny};
use super::Kezelo;
use crate::beallitas_tar::BeallitasIro;
use crate::munkasok::{Eredmeny, Foto};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::{MintaKeres, SzerkesztoMunkas};
use crate::{
    naplo, AppWindow, EffektAllapot, HibasavAllapot, KepalairasAllapot, NezoFilmszalagCella,
};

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
#[cfg(test)]
use param_panel::param_recent_szin;
use param_panel::{effekt_param_esemeny, frissit_effekt_param_panel, EffektParamEsemeny};
pub(crate) use param_panel::{param_minta_erkezett, param_recent_szin_beallit};
#[path = "nezo_felulet_param_puck.rs"]
mod param_puck;
#[path = "nezo_felulet_param_spektrum.rs"]
mod param_spektrum;
#[path = "nezo_felulet_szin_mru.rs"]
mod szin_mru;
#[path = "vagas_arany_felulet.rs"]
mod vagas_arany_felulet;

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
            self.kepernyokep_utem(app);
            if nagy_erkezett {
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
            eredeti,
        } => {
            let allapot = allapot.borrow();
            if let Some(aktualis_id) = allapot.nezett.filter(|&aktualis_id| {
                allapot.fotok.get(aktualis_id) == Some(&foto)
                    && allapot.nagy_kep_sorszam() == megnyitas_sorszam
            }) {
                if aktualis_id != id {
                    naplo(&format!(
                        "nagy kép sorszáma mappaváltozás miatt eltolódott: {id} -> {aktualis_id}"
                    ));
                }
                if let Some(hiba) = filters_hiba {
                    app.global::<HibasavAllapot>()
                        .set_szoveg(format!("Szerkesztési lánc olvasási hiba: {hiba}").into());
                }
                if let Some(eredeti) = eredeti {
                    szerkeszto.borrow_mut().kep_betoltve_vagassal(
                        aktualis_id,
                        lanc,
                        crop,
                        Some(foto.ut.clone()),
                        eredeti.clone(),
                    );
                    let mut sz = szerkeszto.borrow_mut();
                    app.set_szerkeszto_allapot(sz.feluleti_allapot());
                    nezo_vagas_felulet::vagas_allapot_szinkron(app, &mut sz, munkas);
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
                    app.set_nezo_kep(kep_slintbe(&kep));
                }
            }
            None
        }
        Eredmeny::SzerkesztoKep { id, verzio, kep } => {
            if szerkeszto.borrow().eredmeny_ervenyes(id, verzio) {
                match kep {
                    Ok(kep) => {
                        szerkeszto.borrow_mut().kep_kirajzolva(verzio);
                        app.set_nezo_kep(kep_slintbe(&kep));
                    }
                    Err(hiba) => app
                        .global::<HibasavAllapot>()
                        .set_szoveg(format!("Szerkesztési előnézet: {hiba}").into()),
                }
            }
            None
        }
        Eredmeny::SzerkesztoMentes {
            id,
            foto,
            mentes_sorszam,
            ini,
            eredmeny,
        } => {
            allapot.borrow_mut().szerkesztes_mentese_befejezodott(
                &foto,
                mentes_sorszam,
                eredmeny.is_ok(),
            );
            if let Err(hiba) = eredmeny {
                naplo(&format!("{id}. kép szerkesztési mentési hiba: {hiba}"));
                app.global::<HibasavAllapot>()
                    .set_szoveg(format!("{}: {hiba}", ini.display()).into());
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
                if let Some(lanc) = sz.vorosszem_auto_eredmeny(sorszam, eredmeny) {
                    if let (Some(munkas), Some(elonezet)) = (munkas, sz.elonezet()) {
                        let verzio = sz.verzio();
                        let crop = sz.crop().map(str::to_owned);
                        app.set_szerkeszto_allapot(sz.feluleti_allapot());
                        nezo_vagas_felulet::vorosszem_szinkron(app, &sz);
                        munkas.render(id, verzio, elonezet, lanc, crop);
                    }
                }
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
        filmszalag_frissites(app, allapot);
        szerkeszto.borrow_mut().betoltes_kezdese(id);
        frissit_effekt_param_panel(app, &szerkeszto.borrow());
        app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
        allapotsor::esemenykori_frissites(app, &allapot.borrow(), prioritas, &[]);
        app.global::<KepalairasAllapot>().invoke_kep_valtott();
    }
    megnyitotta
}

/// A hét látható szomszédos bélyegképet kéri le a meglévő háttérmunkasorból.
pub(super) fn filmszalag_frissites(app: &AppWindow, allapot: &RefCell<Allapot>) {
    if !app.get_nezo_nyitva() {
        return;
    }
    let cellak = {
        let mut allapot = allapot.borrow_mut();
        let aktualis = allapot.nezett;
        let hely = aktualis.and_then(|id| allapot.foto_helye(id));
        let mappa = aktualis.and_then(|id| mappa_index(&allapot, id));
        let elozo = allapot.nezo_szomszed(-1);
        let kovetkezo = allapot.nezo_szomszed(1);
        (-3_i32..=3)
            .map(|eltolas| {
                let id = match (hely, mappa) {
                    (Some(hely), Some(mappa)) => {
                        if eltolas == -1 {
                            elozo
                        } else if eltolas == 1 {
                            kovetkezo
                        } else {
                            let cel_hely = if eltolas < 0 {
                                hely.checked_sub((-eltolas) as usize)
                            } else {
                                hely.checked_add(eltolas as usize)
                            };
                            cel_hely
                                .and_then(|cel_hely| allapot.foto_a_helyen(cel_hely))
                                .filter(|&id| mappa_index(&allapot, id) == Some(mappa))
                        }
                    }
                    _ => None,
                };
                if let Some(id) = id {
                    let cella = allapot.cella(id);
                    NezoFilmszalagCella {
                        id: id as i32,
                        kep: cella.kep,
                        van: cella.van,
                        aktualis: Some(id) == aktualis,
                    }
                } else {
                    NezoFilmszalagCella {
                        id: -1,
                        kep: Image::default(),
                        van: false,
                        aktualis: false,
                    }
                }
            })
            .collect::<Vec<_>>()
    };
    app.set_nezo_filmszalag(ModelRc::new(VecModel::from(cellak)));
}

fn mappa_index(allapot: &Allapot, id: usize) -> Option<usize> {
    allapot.mappak.iter().position(|mappa| {
        id >= mappa.tartomany.elso && id.saturating_sub(mappa.tartomany.elso) < mappa.tartomany.db
    })
}

fn azonos_mappaban(allapot: &Allapot, elso: usize, masodik: usize) -> bool {
    mappa_index(allapot, elso).is_some() && mappa_index(allapot, elso) == mappa_index(allapot, masodik)
}

pub(super) fn filmszalag_tartalmazza(app: &AppWindow, id: usize) -> bool {
    let filmszalag = app.get_nezo_filmszalag();
    (0..filmszalag.row_count()).any(|sor| {
        filmszalag
            .row_data(sor)
            .is_some_and(|cella| usize::try_from(cella.id).ok() == Some(id))
    })
}

/// Háttérszálon beolvassa a Vágás panel egyéni képarányait a beállításfájlból.
pub(super) fn egyeni_aranyok_betoltese(gyorstar: std::path::PathBuf, ki: Sender<Eredmeny>) {
    vagas_arany_felulet::betoltes_inditasa(gyorstar, ki);
}

pub(super) fn foto_video_e(foto: &Foto) -> bool {
    pr_scan::fajltipusok::media_fajta(&foto.ut) == Some(pr_scan::fajltipusok::Fajta::Video)
}

pub(super) fn enter_beallitas_alkalmazasa(
    app: &AppWindow,
    indulo: &crate::munkasok::InduloBeallitas,
) {
    let egy_kattintasos_kilepes = indulo
        .tarolt
        .single_click_exit
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("true") || ertek == "1");
    app.set_nezo_egy_kattintas_kilepes(egy_kattintasos_kilepes);
    let sav_rejtve = indulo
        .tarolt
        .caption_visible
        .as_deref()
        .is_some_and(|ertek| ertek.eq_ignore_ascii_case("false") || ertek == "0");
    app.global::<KepalairasAllapot>()
        .set_sav_latszik(!sav_rejtve);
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
        megnyitas_frissitessel(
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
        if !app.get_nezo_nyitva() || !filmszalag_tartalmazza(&app, id) {
            return;
        }
        let allapot = a.borrow();
        if allapot.nezett == Some(id)
            || allapot.foto_helye(id).is_none()
            || !allapot
                .nezett
                .is_some_and(|aktualis| azonos_mappaban(&allapot, aktualis, id))
        {
            return;
        }
        drop(allapot);
        nezo_vagas_felulet::eszkoz_lapozas_elott(&app);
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
        nezo_vagas_felulet::eszkoz_lapozas_elott(&app);
        megnyitas_frissitessel(
            &app,
            &a,
            id,
            &lapozas_ki,
            &lapozas_prioritas,
            &lapozas_szerkeszto,
        );
    });
    let (gyenge, a, esc_ki, esc_prioritas, esc_szerkeszto) = (
        app.as_weak(),
        Rc::clone(allapot),
        felulet_ki.clone(),
        Rc::clone(prioritas),
        Rc::clone(szerkeszto),
    );
    app.on_vissza(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let nezo_nyitva = app.get_nezo_nyitva();
        let nezet_id = a.borrow().nezett;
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
        app.set_nezo_filmszalag(ModelRc::default());
        app.set_nezo_nyitva(false);
        app.set_nezo_aktualis_video(false);
        app.set_nezo_kep(Image::default());
        crate::effekt_csempek::alaphelyzet(&app);
        esc_szerkeszto.borrow_mut().uresre();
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
            if muvelet == "fill-cancel" {
                let _ = szerkeszto.deritofeny_megszakitasa();
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if muvelet == "fill-close" {
                szerkeszto.deritofeny_latogatas_lezar();
                let _ = szerkeszto.effekt_piszkozat_megse();
                frissit_effekt_param_panel(&app, &szerkeszto);
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            // a Finomhangolás csúszkái húzás közben csak az előnézetet mozgatják (#551)
            if let Some(lanc) =
                szerkeszto.finom_elonezet_muvelettel(muvelet.as_str(), f64::from(ertek))
            {
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if muvelet == "finom-megszakit" {
                let _ = szerkeszto.finom_megszakitasa();
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            let mentes = if let Some(vagas_mentes) = vagas_valasz {
                vagas_mentes
            } else {
                match muvelet.as_str() {
                    "enhance" | "autolight" | "autocolor" => {
                        szerkeszto.effekt_alkalmazasa(muvelet.as_str())
                    }
                    "fill-preview" => {
                        let lanc = szerkeszto.deritofeny_elonezet(f64::from(ertek));
                        elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                        return;
                    }
                    "fill-commit" => szerkeszto.deritofeny_veglegesitese(f64::from(ertek)),
                    "finom-veglegesit" => szerkeszto.finom_veglegesitese(),
                    "finom-szin-palca" => szerkeszto.finom_szin_palca(),
                    "effekt" | "effekt-shift" => crate::effekt_csempek::kattintas(
                        &mut szerkeszto,
                        app.global::<EffektAllapot>().get_ful(),
                        ertek as i32,
                        muvelet == "effekt-shift",
                    ),
                    "undo" => szerkeszto.visszavonas(),
                    "redo" => szerkeszto.ujra(),
                    _ => false,
                }
            };
            if szerkeszto.effekt_piszkozat_aktiv() {
                // a beállítópanel piszkozata csak előnézet, a lánc mentése az Alkalmazáskor jön (#550)
                let lanc = szerkeszto
                    .effekt_piszkozat_lanc()
                    .unwrap_or_else(|| szerkeszto.lanc().to_owned());
                frissit_effekt_param_panel(&app, &szerkeszto);
                elonezet_kuldese(&app, &szerkeszto, munkas, id, eredeti, lanc);
                return;
            }
            if !mentes {
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                return;
            }
            eredeti
        };
        mentes_kuldese(&app, &a, &szerkeszto, munkas, id, &foto, eredeti);
    });
}

/// A húzás közbeni előnézet: új felületi állapot és kép-renderelés, a lánc mentése nélkül.
fn elonezet_kuldese(
    app: &AppWindow,
    szerkeszto: &Szerkeszto,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Elonezet,
    lanc: String,
) {
    let verzio = szerkeszto.verzio();
    let crop = szerkeszto.crop().map(str::to_owned);
    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
    if szerkeszto.effekt_piszkozat_aktiv() {
        munkas.render_kepernyomerettel(id, verzio, eredeti, lanc, crop, param_elonezet::meret(app));
    } else {
        munkas.render(id, verzio, eredeti, lanc, crop);
    }
}

/// A megváltozott lánc megjelenítése és mentése: új felületi állapot, kép-renderelés és ini-írás.
fn mentes_kuldese(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    foto: &Foto,
    eredeti: Elonezet,
) {
    let (lanc, verzio, crop) = {
        let szerkeszto = szerkeszto.borrow();
        (
            szerkeszto.lanc().to_owned(),
            szerkeszto.verzio(),
            szerkeszto.crop().map(str::to_owned),
        )
    };
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    munkas.render(id, verzio, eredeti, lanc.clone(), crop.clone());
    let mentes_sorszam =
        allapot
            .borrow_mut()
            .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), crop.clone());
    munkas.mentes(id, foto, mentes_sorszam, lanc, crop);
}

#[cfg(test)]
#[path = "szerkeszto_felulet_tesztek.rs"]
mod felulet_tesztek;

#[cfg(test)]
#[path = "szerkeszto_vagas_felulet_tesztek.rs"]
mod vagas_felulet_tesztek;
