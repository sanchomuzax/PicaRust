//! A Nézet > Rejtett képek kapcsolója, jelszókapuja és tartós beállítása.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::mpsc::Sender;
use std::thread;

use crate::beallitas_tar::{KULCS_REJTETT_JELSZO, KULCS_REJTETT_KEPEK};
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::gyujtemeny_jelszo::{
    AjanlatLezaras, GyujtemenyAllapot, JelszoParbeszed, Lenyomat, Lezaras, MappaParancs, Mezo,
    Mod, So, Tarolas, Valasz, KERDES_HASZNALAT, KERDES_MEGNYITAS, SO_HOSSZ,
};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::AppWindow;
use slint::ComponentHandle;

use super::Kezelo;

pub(super) fn indulo_beallitas(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    (latszik, lenyomat): (Option<String>, Option<String>),
) {
    kezelo.rejtett_beallitas_betoltve = true;
    let tarolt = latszik.as_deref().is_some_and(igaz);
    let mut jelszo = kezelo.rejtett_jelszo.borrow_mut();
    if !jelszo.van_jelszo() {
        *jelszo = GyujtemenyAllapot {
            lenyomat: lenyomat
                .as_deref()
                .map(Lenyomat::tarolt)
                .unwrap_or_default(),
            ..GyujtemenyAllapot::default()
        };
    }
    let zarolt = jelszo.jelszo_kell();
    drop(jelszo);
    megjelenit(kezelo, app, tarolt && !zarolt);
}

pub(crate) fn kapcsolo(kezelo: &mut Kezelo, app: &AppWindow) {
    if !kezelo.rejtett_beallitas_betoltve {
        return;
    }
    let latszik = app
        .global::<RejtettJelszoAllapot>()
        .get_rejtettek_latszanak();
    if latszik {
        mentes(kezelo, false);
        megjelenit(kezelo, app, false);
        rejtett_mappakat_ujraolvas(kezelo);
        return;
    }

    let jelszo = kezelo.rejtett_jelszo.borrow().clone();
    if let Some(parbeszed) = JelszoParbeszed::kapu(jelszo) {
        kezelo.rejtett_parbeszed = Some(parbeszed.clone());
        szinkronizal_parbeszed(app, &parbeszed, "");
        let felulet = app.global::<RejtettJelszoAllapot>();
        felulet.set_folyamatban(false);
        felulet.set_nyitva(true);
        return;
    }
    mentes(kezelo, true);
    megjelenit(kezelo, app, true);
    rejtett_mappakat_ujraolvas(kezelo);
}

pub(super) fn jelszo_kezeles_kerese(kezelo: &mut Kezelo, app: &AppWindow) {
    let parbeszed = JelszoParbeszed::megnyit(kezelo.rejtett_jelszo.borrow().clone());
    kezelo.rejtett_parbeszed = Some(parbeszed.clone());
    szinkronizal_parbeszed(app, &parbeszed, "");
    let felulet = app.global::<RejtettJelszoAllapot>();
    felulet.set_folyamatban(false);
    felulet.set_nyitva(true);
}

/// A PicasaPy `hiddenPasswordOfferRequested` párbeszédét nyitja elrejtés után.
pub(super) fn jelszoajanlat_kerese(kezelo: &mut Kezelo, app: &AppWindow) {
    let ajanlat = kezelo
        .rejtett_jelszo
        .borrow()
        .jelszoajanlat(
            MappaParancs::Elrejtes,
            kezelo.jelszoajanlat_beallitas.as_deref(),
        );
    let Some(ajanlat) = ajanlat else {
        return;
    };
    let felulet = app.global::<RejtettJelszoAllapot>();
    felulet.set_ajanlat_cim(ajanlat.cim().magyar.into());
    felulet.set_ajanlat_szoveg(ajanlat.uzenet().magyar.into());
    felulet.set_ajanlat_igen(ajanlat.igen_gomb().magyar.into());
    felulet.set_ajanlat_nem(ajanlat.nem_gomb().magyar.into());
    felulet.set_ajanlat_jelolo(ajanlat.jelolo_felirat().magyar.into());
    felulet.set_ajanlat_jelolt(ajanlat.jelolt());
    felulet.set_ajanlat_fokusz(2);
    felulet.set_ajanlat_nyitva(true);
}

pub(super) fn jelszoajanlat_bekotese(app: &AppWindow, ki: &Sender<FeluletiEsemeny>) {
    let ki = ki.clone();
    app.global::<RejtettJelszoAllapot>()
        .on_ajanlat_valasz(move |igen, jelolt| {
            let _ = ki.send(FeluletiEsemeny::RejtettJelszoAjanlatValasz(igen, jelolt));
        });
}

pub(super) fn jelszoajanlat_valasz(kezelo: &mut Kezelo, app: &AppWindow, igen: bool, jelolt: bool) {
    app.global::<RejtettJelszoAllapot>()
        .set_ajanlat_nyitva(false);
    let ajanlat = kezelo
        .rejtett_jelszo
        .borrow()
        .jelszoajanlat(
            MappaParancs::Elrejtes,
            kezelo.jelszoajanlat_beallitas.as_deref(),
        );
    let Some(ajanlat) = ajanlat.map(|ajanlat| ajanlat.with_jelolt(jelolt)) else {
        return;
    };
    let lezaras: AjanlatLezaras = if igen {
        ajanlat.elfogadas()
    } else {
        ajanlat.elutasitas()
    };
    if let Some(beallitas) = lezaras.beallitas {
        kezelo.jelszoajanlat_beallitas = Some(beallitas.to_owned());
        if let Some(iro) = kezelo.oldalsav_kezelo.borrow().iro.as_ref().cloned() {
            iro.ment(vec![(
                crate::gyujtemeny_jelszo::AJANLAT_BEALLITAS_KULCS,
                TaroltErtek::Logikai(true),
            )]);
        }
    }
    if let Some(parbeszed) = lezaras.parbeszed {
        kezelo.rejtett_parbeszed = Some(parbeszed.clone());
        szinkronizal_parbeszed(app, &parbeszed, "");
        let felulet = app.global::<RejtettJelszoAllapot>();
        felulet.set_folyamatban(false);
        felulet.set_nyitva(true);
    }
}

pub(super) fn lock_hidden(kezelo: &mut Kezelo, app: &AppWindow) {
    kezelo.rejtett_jelszo.borrow_mut().feloldva = false;
    mentes(kezelo, false);
    megjelenit(kezelo, app, false);
    rejtett_mappakat_ujraolvas(kezelo);
}

pub(super) fn csere_kerese(kezelo: &mut Kezelo, app: &AppWindow) {
    let (folyamatban, jelszo) = {
        let felulet = app.global::<RejtettJelszoAllapot>();
        (felulet.get_folyamatban(), felulet.get_jelszo().to_string())
    };
    if folyamatban || (kezelo.rejtett_jelszo.borrow().jelszo_kell() && jelszo.is_empty()) {
        return;
    }
    let parbeszed = aktualis_parbeszed(kezelo).with_mezo(Mezo::Jelenlegi, &jelszo);
    app.global::<RejtettJelszoAllapot>().set_folyamatban(true);
    let ki = kezelo.eredmeny_kuldo().clone();
    thread::spawn(move || {
        let kovetkezo = parbeszed.csere_kerese();
        let _ = ki.send(Eredmeny::RejtettJelszoCsere(kovetkezo));
    });
}

/// A rejtett mappák és képek újraolvasott listája: a rács, az oldalsáv és a nyitott album is követi.
pub(super) fn adatok_erkeztek(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    adatok: crate::albumok_olvasas::RejtettAdatok,
) {
    let crate::albumok_olvasas::RejtettAdatok {
        mappak,
        kepek,
        sajat,
    } = adatok;
    // ez az olvasás is kezdődhetett a saját elrejtésünk előtt (#1105)
    let (mappak, kepek) = kezelo.sajat_rejtesek_szerint(mappak, kepek, &sajat);
    kezelo.racs_rejtett_adatai(app, kepek.clone(), sajat.clone());
    let album_nezet = {
        let mut oldalsav = kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.albumok.albumlista = oldalsav.albumok.albumlista.clone().rejtett_adatokkal(
            mappak.clone(),
            kepek.clone(),
            sajat,
        );
        oldalsav.rejtett_adatok_beallit(app, mappak, kepek);
        oldalsav.albumok.nezet()
    };
    if let Some(nezet) = album_nezet {
        kezelo.album_nezetet_frissit(app, &nezet);
    }
}

/// A saját `hidden=yes` írásának azonnali rács- és nézőhatása, majd a rejtett albumadatok
/// háttérszálas újraolvasása.
pub(super) fn sajat_rejtes_valtozott(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    utak: &[std::path::PathBuf],
    rejtett: bool,
) {
    let (valtozott, uj_nezet) = {
        let mut allapot = kezelo.allapot.borrow_mut();
        let regi_hely = allapot.nezo_rejtett_hely();
        let valtozott = if rejtett {
            allapot.sajat_rejtett_hozzaad(utak)
        } else {
            allapot.sajat_rejtett_eltavolit(utak)
        };
        allapot.nezo_helyet_jegyez();
        (valtozott, allapot.nezo_eltolt_horgonyra_valt(regi_hely))
    };
    if let Some(id) = uj_nezet {
        kezelo.nezo_ujratoltese(app, id);
    }
    if valtozott {
        kezelo.modell.ujraepit();
        kezelo.kijeloles_frissites(app);
        super::nezo_felulet::filmszalag_frissites(app, &kezelo.allapot);
    }
    rejtett_mappakat_ujraolvas(kezelo);
}

pub(super) fn csere_valasz(kezelo: &mut Kezelo, app: &AppWindow, parbeszed: JelszoParbeszed) {
    app.global::<RejtettJelszoAllapot>().set_folyamatban(false);
    let hiba = if parbeszed.uzemmod() == Mod::Csere {
        ""
    } else {
        "Adjon meg érvényes jelszót."
    };
    kezelo.rejtett_parbeszed = Some(parbeszed.clone());
    szinkronizal_parbeszed(app, &parbeszed, hiba);
}

pub(super) fn torles_kerese(kezelo: &mut Kezelo, app: &AppWindow) {
    let (folyamatban, jelszo) = {
        let felulet = app.global::<RejtettJelszoAllapot>();
        (felulet.get_folyamatban(), felulet.get_jelszo().to_string())
    };
    if folyamatban {
        return;
    }
    let parbeszed = aktualis_parbeszed(kezelo).with_mezo(Mezo::Jelenlegi, &jelszo);
    app.global::<RejtettJelszoAllapot>().set_folyamatban(true);
    let ki = kezelo.eredmeny_kuldo().clone();
    thread::spawn(move || {
        let valasz = parbeszed.eltavolitas();
        let _ = ki.send(Eredmeny::RejtettJelszo(valasz));
    });
}

pub(super) fn jelszo_bekuldese(kezelo: &mut Kezelo, app: &AppWindow, jelszo: &str) {
    let (folyamatban, uj, ellenorzes, erosebb) = {
        let felulet = app.global::<RejtettJelszoAllapot>();
        (
            felulet.get_folyamatban(),
            felulet.get_uj_jelszo().to_string(),
            felulet.get_ellenorzes().to_string(),
            felulet.get_erosebb(),
        )
    };
    if folyamatban {
        return;
    }
    let alap = aktualis_parbeszed(kezelo);
    let parbeszed = match alap.uzemmod() {
        Mod::Kezeles => alap.with_mezo(Mezo::Jelenlegi, jelszo),
        Mod::Beallitas | Mod::Csere => alap
            .with_mezo(Mezo::Jelenlegi, jelszo)
            .with_mezo(Mezo::Uj, &uj)
            .with_mezo(Mezo::Ellenorzes, &ellenorzes)
            .with_erosebb(erosebb),
    };
    app.global::<RejtettJelszoAllapot>().set_folyamatban(true);
    let ki = kezelo.eredmeny_kuldo().clone();
    let so = friss_so();
    thread::spawn(move || {
        let valasz = parbeszed.bekuldes(&so);
        let _ = ki.send(Eredmeny::RejtettJelszo(valasz));
    });
}

pub(super) fn jelszo_valasz(kezelo: &mut Kezelo, app: &AppWindow, valasz: Valasz) {
    app.global::<RejtettJelszoAllapot>().set_folyamatban(false);
    match valasz {
        Valasz::Nyitva(parbeszed) => {
            kezelo.rejtett_parbeszed = Some(parbeszed.clone());
            szinkronizal_parbeszed(app, &parbeszed, "Adjon meg érvényes jelszót.");
        }
        Valasz::Lezarva(lezaras) => {
            let allapot = kezelo.rejtett_jelszo.borrow().alkalmaz(&lezaras);
            *kezelo.rejtett_jelszo.borrow_mut() = allapot;
            mentes_lezaras(kezelo, &lezaras);
            if let Some(latszik) = lezaras.rejtett_kapcsolo {
                megjelenit(kezelo, app, latszik);
                rejtett_mappakat_ujraolvas(kezelo);
            }
            kezelo.rejtett_parbeszed = None;
            let felulet = app.global::<RejtettJelszoAllapot>();
            felulet.set_jelszo(Default::default());
            felulet.set_uj_jelszo(Default::default());
            felulet.set_ellenorzes(Default::default());
            felulet.set_erosebb(false);
            felulet.set_hiba(Default::default());
            felulet.set_nyitva(false);
        }
    }
}

pub(super) fn megse(kezelo: &mut Kezelo, app: &AppWindow) {
    let felulet = app.global::<RejtettJelszoAllapot>();
    if felulet.get_folyamatban() {
        return;
    }
    kezelo.rejtett_parbeszed = None;
    felulet.set_jelszo(Default::default());
    felulet.set_uj_jelszo(Default::default());
    felulet.set_ellenorzes(Default::default());
    felulet.set_erosebb(false);
    felulet.set_hiba(Default::default());
    felulet.set_nyitva(false);
}

pub(super) fn zarj_importalt_jelszoval(kezelo: &mut Kezelo, app: &AppWindow) {
    if kezelo.rejtett_jelszo.borrow().jelszo_kell() {
        lock_hidden(kezelo, app);
    }
}

fn aktualis_parbeszed(kezelo: &Kezelo) -> JelszoParbeszed {
    kezelo
        .rejtett_parbeszed
        .clone()
        .unwrap_or_else(|| JelszoParbeszed::megnyit(kezelo.rejtett_jelszo.borrow().clone()))
}

fn szinkronizal_parbeszed(app: &AppWindow, parbeszed: &JelszoParbeszed, hiba: &str) {
    let felulet = app.global::<RejtettJelszoAllapot>();
    let mod_szoveg = match parbeszed.uzemmod() {
        Mod::Beallitas => "set",
        Mod::Kezeles => "manage",
        Mod::Csere => "change",
    };
    let kerdes = match parbeszed.uzemmod() {
        Mod::Kezeles => KERDES_MEGNYITAS.magyar,
        Mod::Beallitas | Mod::Csere => KERDES_HASZNALAT.magyar,
    };
    felulet.set_jelenlegi_latszik(parbeszed.mezo_lathato(Mezo::Jelenlegi));
    felulet.set_uj_latszik(parbeszed.mezo_lathato(Mezo::Uj));
    felulet.set_kezelo_gombok_latszanak(parbeszed.kezelo_gombok_lathatok());
    felulet.set_erosebb_latszik(parbeszed.erosebb_lathato());
    felulet.set_jelszo(parbeszed.mezo(Mezo::Jelenlegi).into());
    felulet.set_uj_jelszo(parbeszed.mezo(Mezo::Uj).into());
    felulet.set_ellenorzes(parbeszed.mezo(Mezo::Ellenorzes).into());
    felulet.set_erosebb(parbeszed.erosebb());
    felulet.set_kerdes(kerdes.into());
    felulet.set_hiba(hiba.into());
    felulet.set_uzemmod(mod_szoveg.into());
}

fn friss_so() -> So {
    let mut so = [0u8; SO_HOSSZ];
    let elso = RandomState::new().build_hasher().finish().to_le_bytes();
    let masodik = RandomState::new().build_hasher().finish().to_le_bytes();
    so[..8].copy_from_slice(&elso);
    so[8..].copy_from_slice(&masodik);
    so
}

pub(super) fn rejtett_mappakat_ujraolvas(kezelo: &Kezelo) {
    let Some(gyorstar) = kezelo.gyorstar.clone() else {
        return;
    };
    let mappak = kezelo.teljes_konyvtar();
    crate::munkasok::indit_rejtett_mappak_ujraolvasast_mappakkal(
        gyorstar,
        mappak,
        kezelo.eredmeny_kuldo().clone(),
    );
}

fn megjelenit(kezelo: &mut Kezelo, app: &AppWindow, latszik: bool) {
    app.global::<RejtettJelszoAllapot>()
        .set_rejtettek_latszanak(latszik);
    let uj_nezet = {
        let mut allapot = kezelo.allapot.borrow_mut();
        let regi_hely = allapot.nezo_rejtett_hely();
        allapot.rejtettek_latszanak(latszik);
        allapot.nezo_helyet_jegyez();
        allapot.nezo_eltolt_horgonyra_valt(regi_hely)
    };
    if let Some(id) = uj_nezet {
        kezelo.nezo_ujratoltese(app, id);
    }
    kezelo.modell.ujraepit();
    super::nezo_felulet::filmszalag_frissites(app, &kezelo.allapot);
    kezelo.kijeloles_frissites(app);
    let album_nezet = {
        let mut oldalsav = kezelo.oldalsav_kezelo.borrow_mut();
        oldalsav.rejtettek_latszanak(app, latszik);
        oldalsav.albumok.nezet()
    };
    if let Some(nezet) = album_nezet {
        kezelo.album_nezetet_frissit(app, &nezet);
    }
    kezelo
        .kereses
        .borrow_mut()
        .rejtettek_latszanak_valtozott(latszik);
}

fn mentes(kezelo: &Kezelo, latszik: bool) {
    if let Some(iro) = kezelo.oldalsav_kezelo.borrow().iro.as_ref() {
        iro.ment(vec![(KULCS_REJTETT_KEPEK, TaroltErtek::Logikai(latszik))]);
    }
}

fn mentes_lezaras(kezelo: &Kezelo, lezaras: &Lezaras) {
    let Some(iro) = kezelo.oldalsav_kezelo.borrow().iro.as_ref().cloned() else {
        return;
    };
    let mut valtozasok = Vec::new();
    let mut torlendo = Vec::new();
    if let Some(latszik) = lezaras.rejtett_kapcsolo {
        valtozasok.push((KULCS_REJTETT_KEPEK, TaroltErtek::Logikai(latszik)));
    }
    match &lezaras.tarolas {
        Tarolas::Valtozatlan => {}
        Tarolas::Beir(lenyomat) => valtozasok.push((
            KULCS_REJTETT_JELSZO,
            TaroltErtek::Szoveg(lenyomat.szoveg().to_owned()),
        )),
        Tarolas::Torol => torlendo.push(KULCS_REJTETT_JELSZO),
    }
    iro.ment_es_torol(valtozasok, torlendo);
}

fn igaz(ertek: &str) -> bool {
    matches!(
        ertek.trim().to_ascii_lowercase().as_str(),
        "true" | "1" | "yes"
    )
}

#[cfg(test)]
mod tesztek {
    use super::{friss_so, igaz};
    use crate::gyujtemeny_jelszo::SO_HOSSZ;

    #[test]
    fn az_igaz_felismeri_a_tarolt_logikai_alakokat() {
        for igen in ["true", "1", "yes", " TRUE ", "\tYeS\n"] {
            assert!(igaz(igen), "{igen:?} igaz kell legyen");
        }
        for nem in ["", "false", "0", "no", "2", "off"] {
            assert!(!igaz(nem), "{nem:?} hamis kell legyen");
        }
    }

    #[test]
    fn a_friss_so_hossza_egyezik_es_nem_allas_nulla() {
        let elso = friss_so();
        let masodik = friss_so();
        assert_eq!(elso.len(), SO_HOSSZ);
        assert_ne!(elso, [0u8; SO_HOSSZ]);
        assert_ne!(elso, masodik);
    }
}
