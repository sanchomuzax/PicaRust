//! Az egyéni képarányok felületi oldala a Vágás panelen (#552): a lista tárolása a felület
//! szálán, a hozzáadás, a törlés és a mentés a beállításfájlba. A lemezolvasás háttérszálon fut,
//! az írás a `BeallitasIro` háttérszálán.

use super::nezo_vagas_felulet::{aktualis_arany, javaslatot_kerni};
use crate::beallitas_tar::{ertek, BeallitasIro};
use crate::felulet_generalt::EgyeniAranyTetel;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::vagas_arany::{
    egyeni_arany_felvetele, egyeni_arany_torlese, egyeni_aranyok_olvasasa, egyeni_aranyok_szovege,
    meret_ertelmezese, meret_szurese, EgyeniArany, BEEPITETT_DARAB, BEEPITETT_KULCSOK,
    KULCS_EGYENI_ARANYOK, KULCS_TORLES_KIHAGYASA, KULCS_UTOLSO_ARANY,
};
use crate::{AppWindow, VagasAllapot};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;

thread_local! {
    /// A pontos (f64) méretek a felület szálán; a Slint modellje csak a megjelenítéshez kell.
    static LISTA: RefCell<Vec<EgyeniArany>> = const { RefCell::new(Vec::new()) };
}

/// Az egyéni arányok jelenlegi listája.
pub(super) fn lista() -> Vec<EgyeniArany> {
    LISTA.with(|lista| lista.borrow().clone())
}

/// Lecseréli a listát, és frissíti a panel modelljét is.
fn beallit(app: &AppWindow, uj: Vec<EgyeniArany>) {
    let tetelek: Vec<EgyeniAranyTetel> = uj
        .iter()
        .map(|arany| EgyeniAranyTetel {
            nev: arany.nev.as_str().into(),
            felirat: arany.felirat().into(),
            arany: (arany.szelesseg / arany.magassag) as f32,
            kulcs: arany.kulcs().into(),
        })
        .collect();
    app.global::<VagasAllapot>()
        .set_egyeni_aranyok(ModelRc::from(Rc::new(VecModel::from(tetelek))));
    LISTA.with(|lista| *lista.borrow_mut() = uj);
}

/// A beállításfájl egyéni arányainak beolvasása háttérszálon; a választ `Eredmeny::VagasEgyeniAranyok`
/// hozza.
pub(super) fn betoltes_inditasa(gyorstar: PathBuf, ki: Sender<Eredmeny>) {
    std::thread::spawn(move || {
        let nyers = ertek(&gyorstar, KULCS_EGYENI_ARANYOK);
        let torles_kihagyva = ertek(&gyorstar, KULCS_TORLES_KIHAGYASA).as_deref() == Some("true");
        let last_ratio_key = ertek(&gyorstar, KULCS_UTOLSO_ARANY)
            .filter(|kulcs| !kulcs.is_empty())
            .unwrap_or_else(|| "Manual".to_owned());
        let _ = ki.send(Eredmeny::VagasEgyeniAranyok {
            lista: egyeni_aranyok_olvasasa(nyers.as_deref()),
            torles_kihagyva,
            last_ratio_key,
        });
    });
}

/// A háttérből betöltött lista átvétele; a közben már felvett tételek megmaradnak.
pub(super) fn betoltve(
    app: &AppWindow,
    mut betoltott: Vec<EgyeniArany>,
    torles_kihagyva: bool,
    last_ratio_key: &str,
) {
    for arany in lista() {
        if !betoltott.contains(&arany) {
            betoltott.push(arany);
        }
    }
    let vagas = app.global::<VagasAllapot>();
    let felhasznaloi_index = vagas.get_arany_index();
    let felhasznalo_valasztott = vagas.get_arany_valasztott();
    beallit(app, betoltott);
    vagas.set_torles_kihagyva(vagas.get_torles_kihagyva() || torles_kihagyva);
    if felhasznalo_valasztott {
        vagas.set_arany_index(felhasznaloi_index);
        return;
    }
    let index = BEEPITETT_KULCSOK
        .iter()
        .position(|kulcs| *kulcs == last_ratio_key)
        .or_else(|| {
            lista()
                .iter()
                .position(|arany| arany.kulcs() == last_ratio_key)
                .map(|index| BEEPITETT_DARAB + index)
        })
        .unwrap_or(0);
    vagas.set_arany_index(i32::try_from(index).unwrap_or(0));
}

/// A PicasaPy `selectAspect` szerint elmenti a látható listából kiválasztott tétel kulcsát.
pub(super) fn kivalasztott_mentese(app: &AppWindow, iro: Option<&BeallitasIro>) {
    let Some(iro) = iro else { return };
    let vagas = app.global::<VagasAllapot>();
    let Ok(index) = usize::try_from(vagas.get_arany_index()) else {
        return;
    };
    let kulcs = if index < BEEPITETT_DARAB {
        BEEPITETT_KULCSOK[index].to_owned()
    } else {
        let tetel = index - BEEPITETT_DARAB;
        let Some(tetel) = vagas.get_egyeni_aranyok().row_data(tetel) else {
            return;
        };
        tetel.kulcs.to_string()
    };
    iro.ment(vec![(KULCS_UTOLSO_ARANY, TaroltErtek::Szoveg(kulcs))]);
}

fn ment(iro: Option<&BeallitasIro>, lista: &[EgyeniArany]) {
    if let Some(iro) = iro {
        iro.ment(vec![(
            KULCS_EGYENI_ARANYOK,
            TaroltErtek::Szoveg(egyeni_aranyok_szovege(lista)),
        )]);
    }
}

/// A panel kiválasztott tétele: a kijelölést az új arányhoz igazítja, nyitott Vágás eszköznél
/// pedig új javaslatokat kér a háttérből.
fn kivalaszt(
    app: &AppWindow,
    szerkeszto: &mut Szerkeszto,
    munkas: Option<&SzerkesztoMunkas>,
    index: usize,
) {
    let vagas = app.global::<VagasAllapot>();
    vagas.set_arany_index(i32::try_from(index).unwrap_or(0));
    let arany = aktualis_arany(app, szerkeszto);
    let (szel, mag) = szerkeszto.forras_meret();
    vagas.invoke_illeszt(
        arany as f32,
        i32::try_from(szel).unwrap_or(1),
        i32::try_from(mag).unwrap_or(1),
    );
    if szerkeszto.aktiv_eszkoz() == "crop" {
        javaslatot_kerni(app, szerkeszto, munkas, arany);
    }
}

/// Beköti az egyéni arány párbeszédeit: a felvételt, a törlést és a méretmezők ellenőrzését.
pub(super) fn bekot(
    app: &AppWindow,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    munkas: Option<SzerkesztoMunkas>,
    iro: Option<Rc<BeallitasIro>>,
) {
    beallit(app, Vec::new());
    let vagas = app.global::<VagasAllapot>();
    vagas.set_arany_valasztott(false);
    vagas.on_meret_szuro(|szoveg| meret_szurese(&szoveg).into());
    vagas.on_meret_jo(|szelesseg, magassag| {
        meret_ertelmezese(&szelesseg).is_some() && meret_ertelmezese(&magassag).is_some()
    });

    let (gyenge, sz, munkas_felvetel, iro_felvetel) = (
        app.as_weak(),
        Rc::clone(szerkeszto),
        munkas.clone(),
        iro.clone(),
    );
    vagas.on_egyeni_hozzaad(move |szelesseg, magassag, nev| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<VagasAllapot>().set_parbeszed(0);
        let (Some(szelesseg), Some(magassag)) =
            (meret_ertelmezese(&szelesseg), meret_ertelmezese(&magassag))
        else {
            return;
        };
        let regi = lista();
        let uj = egyeni_arany_felvetele(&regi, szelesseg, magassag, &nev);
        let valtozott = uj != regi;
        // a PicasaPy a hozzáadás után mindig a lista utolsó tételét választja ki
        let utolso = BEEPITETT_DARAB + uj.len() - 1;
        beallit(&app, uj.clone());
        if valtozott {
            ment(iro_felvetel.as_deref(), &uj);
        }
        app.global::<VagasAllapot>().set_arany_forgatva(false);
        kivalaszt(&app, &mut sz.borrow_mut(), munkas_felvetel.as_ref(), utolso);
        kivalasztott_mentese(&app, iro_felvetel.as_deref());
    });

    let (gyenge, sz) = (app.as_weak(), Rc::clone(szerkeszto));
    vagas.on_egyeni_torol(move |index, kihagy| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<VagasAllapot>().set_parbeszed(0);
        if kihagy {
            // a PicasaPy `ConfirmDialog` jelölője: a következő törlés már nem kérdez
            app.global::<VagasAllapot>().set_torles_kihagyva(true);
            if let Some(iro) = iro.as_deref() {
                iro.ment(vec![(KULCS_TORLES_KIHAGYASA, TaroltErtek::Logikai(true))]);
            }
        }
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        let regi = lista();
        let Some(torlendo) = index
            .checked_sub(BEEPITETT_DARAB)
            .and_then(|sorszam| regi.get(sorszam))
        else {
            return;
        };
        let uj = egyeni_arany_torlese(&regi, &torlendo.nev, torlendo.szelesseg, torlendo.magassag);
        // a kiválasztás a lista végére szorul, mint a PicasaPy `selectedPreset`-jében
        let utolso = BEEPITETT_DARAB + uj.len() - 1;
        beallit(&app, uj.clone());
        ment(iro.as_deref(), &uj);
        kivalaszt(
            &app,
            &mut sz.borrow_mut(),
            munkas.as_ref(),
            index.min(utolso),
        );
        kivalasztott_mentese(&app, iro.as_deref());
    });
}
