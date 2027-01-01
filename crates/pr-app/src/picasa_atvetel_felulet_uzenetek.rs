//! A háttérszálak üzeneteinek feldolgozása a felület szálán.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use slint::SharedString;

use crate::gyujtemeny_jelszo::{Cel, GyujtemenyAllapot, Lenyomat};
use crate::mappalista_nezet::TaroltErtek;
use crate::naplo;
use crate::picasa_atvetel::{
    AdatImportEredmeny, Muvelet, NyitasiMod, PicasaAtvetel, INDULASI_AJANLAT_KULCSA,
};
use crate::AppWindow;

use super::fajlmuveletek::{MentesEredmeny, ELUTASITAS_MAR_FIGYELT, ELUTASITAS_NEM_MAPPA};
use super::megjelenites::{
    adatimport_feluletet_frissit, frissit_felderitesi_felulet, javaslatokat_frissit,
};
use super::szalak::{
    inditsd_figyelt_mappak_menteset, inditsd_interaktiv_felderitest, inditsd_picasa_adatimportot,
};
use super::{AdatImportReszlet, Allapot, FelderitesiAdat, FigyeltLista, TallozasiCel, Uzenet};

/// Hová menti a program a figyelt mappákat.
struct MentesiHely<'a> {
    fo_gyoker: &'a Path,
    gyorstar: &'a Path,
}

pub(super) fn uzenetet_feldolgoz(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    uzenet: Uzenet,
    fo_gyoker: &Path,
    gyorstar: &Path,
    ki: &Sender<Uzenet>,
    mappak_ujratoltese: &dyn Fn(),
) {
    match uzenet {
        Uzenet::IndulasiFelderites { mar_megvolt, adat } => {
            indulasi_felderites_kesz(app, allapot, mar_megvolt, adat, ki);
        }
        Uzenet::InteraktivFelderites(eredmeny) => {
            interaktiv_felderites_kesz(app, allapot, eredmeny, ki);
        }
        Uzenet::AdatMappaFelismerve(mappa) => adatmappa_felismerve(app, allapot, mappa),
        Uzenet::TallozasKesz {
            cel,
            valasztott,
            hiba,
        } => {
            let hely = MentesiHely {
                fo_gyoker,
                gyorstar,
            };
            tallozas_kesz(app, allapot, (cel, valasztott, hiba), &hely, ki);
        }
        Uzenet::MentesKesz { eredmeny } => {
            if std::mem::take(&mut allapot.borrow_mut().mappaatvetel_fut) {
                let kimaradt = std::mem::take(&mut allapot.borrow_mut().figyelt_kimaradt);
                app.set_picasa_import_mappak(mappaatvetel_szovege(&eredmeny, kimaradt).into());
            }
            mentes_kesz(eredmeny, mappak_ujratoltese);
        }
        Uzenet::MentesNemIndult(hiba) => {
            // a jelző ezen az ágon is törlődik (#1206)
            if std::mem::take(&mut allapot.borrow_mut().mappaatvetel_fut) {
                // a kimaradt sorok száma ezen az ágon is látszik, és nullázódik (#1206)
                let kimaradt = std::mem::take(&mut allapot.borrow_mut().figyelt_kimaradt);
                // az adatablakban maradunk, különben a mappák sora nem látszik (#1206)
                app.set_picasa_import_mappak(
                    mappaatvetel_szovege(&Err(hiba.clone()), kimaradt).into(),
                );
                app.set_picasa_dialog_mode("adat".into());
                app.set_picasa_dialog_open(true);
                naplo(&format!(
                    "a Picasa figyelt mappáinak mentése nem sikerült: {hiba}"
                ));
            } else {
                mentes_nem_indult(app, &hiba);
            }
        }
        Uzenet::AdatImportReszlet(AdatImportReszlet::Kepek {
            kepek,
            hianyzo_mappak,
        }) => {
            app.set_picasa_import_kepek(kepek_sora_szovege(kepek, hianyzo_mappak).into());
        }
        Uzenet::AdatImportReszlet(AdatImportReszlet::FigyeltMappak(lista)) => match lista {
            FigyeltLista::Utak(utak, kimaradt) => {
                allapot.borrow_mut().mappaatvetel_fut = true;
                allapot.borrow_mut().figyelt_kimaradt = kimaradt;
                inditsd_figyelt_mappak_menteset(
                    ki.clone(),
                    fo_gyoker.to_path_buf(),
                    gyorstar.to_path_buf(),
                    utak,
                );
            }
            FigyeltLista::Ures => app.set_picasa_import_mappak(URES_FIGYELT_LISTA.into()),
            FigyeltLista::NemVehetoAt(kimaradt) => app.set_picasa_import_mappak(
                format!(
                    "A Picasa figyelt mappáinak listáján egy mappa sem vehető át, {kimaradt} sor kimaradt."
                )
                .into(),
            ),
            FigyeltLista::Hianyzo => app.set_picasa_import_mappak(NINCS_FIGYELT_LISTA.into()),
            FigyeltLista::Olvashatatlan(hiba) => {
                app.set_picasa_import_mappak(olvashatatlan_szovege(&hiba).into())
            }
        },
        Uzenet::AdatImportReszlet(reszlet) => adat_import_reszlet(allapot, reszlet),
        Uzenet::AdatImportKesz(eredmeny) => {
            adat_import_kesz(app, allapot, eredmeny, mappak_ujratoltese)
        }
    }
}

/// A `discovery/startupOfferDone` tartós jelzőt csak akkor menti, ha még függőben van.
pub(super) fn indulasi_jelzot_ment(allapot: &mut Allapot) {
    if !std::mem::take(&mut allapot.indulasi_jelzo_mentendo) {
        return;
    }
    if let Some(iro) = allapot.iro.as_ref() {
        iro.ment(vec![(INDULASI_AJANLAT_KULCSA, TaroltErtek::Logikai(true))]);
    }
}

/// Megnyitja az induláskori ajánlatot, és rögzíti a `discovery/startupOfferDone` jelzőt.
pub(super) fn indulasi_ajanlatot_megnyit(app: &AppWindow, allapot: &mut Allapot) {
    allapot.fuggoben_levo_indulasi_ajanlat = false;
    indulasi_jelzot_ment(allapot);
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_feedback(SharedString::default());
    app.set_picasa_dialog_open(true);
}

fn indulasi_felderites_kesz(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    mar_megvolt: bool,
    adat: Option<FelderitesiAdat>,
    ki: &Sender<Uzenet>,
) {
    {
        let mut allapot = allapot.borrow_mut();
        allapot.keres_fut = false;
        allapot.kereses_befejezodott = adat.is_some();
        allapot.keresesi_hiba = None;
        if !mar_megvolt {
            allapot.indulasi_jelzo_mentendo = true;
        }
        if adat.is_some() {
            // az induláskori találat ugyanaz, amit a kézi újranyitás keresése adna
            allapot.interaktiv_kereses_kell = false;
        }
    }
    if let Some(adat) = adat {
        let talalt_telepitesek = adat.telepitesek.len();
        {
            let mut allapot = allapot.borrow_mut();
            allapot.telepitesek.clone_from(&adat.telepitesek);
            allapot.javaslatok.clone_from(&adat.javaslatok);
        }
        javaslatokat_frissit(app, &adat.javaslatok);
        frissit_felderitesi_felulet(app, &allapot.borrow());
        if PicasaAtvetel::parbeszed_nyithato(NyitasiMod::Indulasi, mar_megvolt, talalt_telepitesek)
        {
            let mut allapot_mut = allapot.borrow_mut();
            if allapot_mut.indulasi_ajanlat_halasztva {
                indulasi_jelzot_ment(&mut allapot_mut);
            } else if app.get_picasa_dialog_open() && app.get_picasa_dialog_mode() != "ajanlat" {
                // Az adatablak nyitva van: nem írjuk felül, de megőrizzük az ajánlatot bezárásig.
                allapot_mut.fuggoben_levo_indulasi_ajanlat = true;
            } else if !app.get_picasa_dialog_open() {
                indulasi_ajanlatot_megnyit(app, &mut allapot_mut);
            } else {
                indulasi_jelzot_ment(&mut allapot_mut);
            }
        } else {
            indulasi_jelzot_ment(&mut allapot.borrow_mut());
        }
    } else {
        indulasi_jelzot_ment(&mut allapot.borrow_mut());
        interaktiv_kereses_ha_kell(app, allapot, ki);
    }
    automatikus_import_kereses_utan(&mut allapot.borrow_mut(), ki);
}

/// A kézi újranyitás az induláskori keresésre várt, de az nem hozott eredményt: most indul a sajátja.
fn interaktiv_kereses_ha_kell(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Uzenet>,
) {
    let (kornyezet, lekepzes) = {
        let mut allapot = allapot.borrow_mut();
        let kell = std::mem::take(&mut allapot.interaktiv_kereses_kell);
        if !kell || allapot.keres_fut {
            return;
        }
        allapot.keres_fut = true;
        allapot.kereses_befejezodott = false;
        allapot.keresesi_hiba = None;
        (allapot.kornyezet.clone(), allapot.lekepzes)
    };
    frissit_felderitesi_felulet(app, &allapot.borrow());
    inditsd_interaktiv_felderitest(ki.clone(), kornyezet, lekepzes);
}

fn interaktiv_felderites_kesz(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    eredmeny: Result<FelderitesiAdat, String>,
    ki: &Sender<Uzenet>,
) {
    let mut allapot = allapot.borrow_mut();
    allapot.keres_fut = false;
    allapot.kereses_befejezodott = true;
    allapot.interaktiv_kereses_kell = false;
    match eredmeny {
        Ok(adat) => {
            allapot.keresesi_hiba = None;
            allapot.telepitesek.clone_from(&adat.telepitesek);
            allapot.javaslatok.clone_from(&adat.javaslatok);
            javaslatokat_frissit(app, &adat.javaslatok);
        }
        Err(hiba) => allapot.keresesi_hiba = Some(hiba),
    }
    frissit_felderitesi_felulet(app, &allapot);
    automatikus_import_kereses_utan(&mut allapot, ki);
}

/// A PicasaPy `detectedDataFolder()` megfelelője: csak a még üres mezőt tölti ki.
fn adatmappa_felismerve(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, mappa: Option<String>) {
    let Some(mappa) = mappa else { return };
    if app.get_picasa_dialog_open()
        && app.get_picasa_dialog_mode() == "adat"
        && app.get_picasa_source_folder().trim().is_empty()
        && !allapot.borrow().varakozo_automatikus_import
    {
        allapot.borrow_mut().adat.forras_mezo.clone_from(&mappa);
        app.set_picasa_source_folder(mappa.into());
    }
}

fn tallozas_kesz(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    (cel, valasztott, hiba): (TallozasiCel, Option<PathBuf>, Option<String>),
    hely: &MentesiHely,
    ki: &Sender<Uzenet>,
) {
    let vart_mod = match cel {
        TallozasiCel::Ajanlat => "ajanlat",
        TallozasiCel::Adat => "adat",
    };
    let dialogus_nyitva_megfelelo_modban =
        app.get_picasa_dialog_open() && app.get_picasa_dialog_mode() == vart_mod;
    if let Some(hiba) = hiba {
        if dialogus_nyitva_megfelelo_modban {
            app.set_picasa_feedback(format!("A mappaválasztó nem indult el: {hiba}").into());
        }
        return;
    }
    let Some(mappa) = valasztott else { return };
    let ut = mappa.to_string_lossy().into_owned();
    if dialogus_nyitva_megfelelo_modban {
        app.set_picasa_feedback(SharedString::default());
    }
    match cel {
        TallozasiCel::Ajanlat => {
            let valasz = PicasaAtvetel::kezi_mappa_kivalasztva(&ut);
            if let Muvelet::FigyeltMappaHozzaadas(utvonal) = valasz.muvelet {
                inditsd_figyelt_mappak_menteset(
                    ki.clone(),
                    hely.fo_gyoker.to_path_buf(),
                    hely.gyorstar.to_path_buf(),
                    vec![utvonal],
                );
            }
            // a PicasaPy `manualFolderDialog.onAccepted` az `addWatchedFolder` után feltétel
            // nélkül bezárja a párbeszédet, az elutasítás üzenetét az importablak nem mutatja
            if valasz.dialogus_lezarul && dialogus_nyitva_megfelelo_modban {
                app.set_picasa_dialog_open(false);
            }
        }
        TallozasiCel::Adat => {
            if dialogus_nyitva_megfelelo_modban {
                allapot.borrow_mut().adat.forras_mezo.clone_from(&ut);
                app.set_picasa_source_folder(ut.into());
            }
        }
    }
}

const NINCS_FIGYELT_LISTA: &str = "A Picasa figyelt mappáinak listája nem található.";
const URES_FIGYELT_LISTA: &str = "A Picasa figyelt mappáinak listája üres.";

/// Az ablak sora arról, hány kép adata jött át; a nulla is kimondva, a nem található
/// képek mappáinak száma is (#1206).
fn kepek_sora_szovege(kepek: usize, hianyzo_mappak: usize) -> String {
    let mut szoveg = if kepek == 0 {
        "Egy kép adata sem jött át".to_string()
    } else {
        format!("{kepek} kép adata jött át")
    };
    if hianyzo_mappak > 0 {
        szoveg.push_str(&format!(", {hianyzo_mappak} képmappa nem található"));
    }
    szoveg.push('.');
    szoveg
}

/// A figyelt lista olvasási hibája az okkal elöl: hosszú útvonalnál az egysoros sor
/// vége vágódik le, az ok nem (#1206).
fn olvashatatlan_szovege(hiba: &str) -> String {
    let elotag = "A Picasa figyelt mappáinak listája nem olvasható";
    match hiba.rsplit_once(": ") {
        Some((ut, ok)) => format!("{elotag}: {ok} ({ut})"),
        None => format!("{elotag}: {hiba}"),
    }
}

/// A hosszú útvonal sorokra törése: a címsor megjelenített alakjában így a hiba oka is
/// látszik, nem vágja le az útvonal közepén (#1206).
pub(super) fn hiba_szovege_tordelve(hiba: &str) -> String {
    let mut szoveg = String::with_capacity(hiba.len());
    for betu in hiba.chars() {
        szoveg.push(betu);
        if betu == '\\' || betu == '/' {
            szoveg.push('\u{200b}');
        }
    }
    szoveg
}

/// Az ablak sora arról, mi lett a Picasa figyelt mappáival (#1206).
fn mappaatvetel_szovege(eredmeny: &Result<MentesEredmeny, String>, kimaradt: usize) -> String {
    let eredmeny = match eredmeny {
        Ok(eredmeny) => eredmeny,
        // a mentés hibája mellett a kimaradt sorok száma is látszik (#1206)
        Err(hiba) => {
            let vege = if kimaradt > 0 {
                format!(", {kimaradt} sor kimaradt a listáról.")
            } else {
                String::new()
            };
            return format!("A figyelt mappákat nem sikerült átvenni: {hiba}{vege}");
        }
    };
    let elutasitva = |vart: &str| {
        eredmeny
            .elutasitott
            .iter()
            .filter(|(_, ok)| *ok == vart)
            .count()
    };
    let mut reszek = Vec::new();
    for (darab, szoveg) in [
        (eredmeny.felvett.len(), "figyelt mappa átvéve"),
        (elutasitva(ELUTASITAS_MAR_FIGYELT), "már a listában volt"),
        (elutasitva(ELUTASITAS_NEM_MAPPA), "most nem érhető el"),
        (kimaradt, "sor kimaradt a listáról"),
    ] {
        if darab > 0 {
            reszek.push(format!("{darab} {szoveg}"));
        }
    }
    if reszek.is_empty() {
        return "Mappák: egy sem vehető át.".to_string();
    }
    format!("Mappák: {}.", reszek.join(", "))
}

/// A mentés eredménye: a felvett mappák újraolvastatják a képtárat, a többi csak a naplóba kerül.
fn mentes_kesz(eredmeny: Result<MentesEredmeny, String>, mappak_ujratoltese: &dyn Fn()) {
    match eredmeny {
        Ok(eredmeny) => {
            if eredmeny.valtozott() {
                mappak_ujratoltese();
            }
            for (utvonal, ok) in &eredmeny.elutasitott {
                naplo(&format!(
                    "a Picasa átvétel elutasított egy mappát ({ok}): {utvonal}"
                ));
            }
        }
        // a mentés hibája a PicasaPyban sem látszik az ablakban: csak a napló kapja
        Err(hiba) => naplo(&format!(
            "a Picasa figyelt mappáinak mentése nem sikerült: {hiba}"
        )),
    }
}

/// A mentő szál nem indult el: ez nem a mentés hibája, a felhasználó látja, hogy nem történt mentés.
fn mentes_nem_indult(app: &AppWindow, hiba: &str) {
    let uzenet = format!("A Picasa figyelt mappáinak mentése nem sikerült: {hiba}");
    app.set_picasa_dialog_mode("ajanlat".into());
    app.set_picasa_feedback(uzenet.clone().into());
    app.set_picasa_dialog_open(true);
    naplo(&uzenet);
}

/// A sikeres átvétel után a képtár újraolvasódik, mint a PicasaPy `importFinished` jelére
/// (`application_startup_qml.py:283-285`): az átvett adatok a rácsban is látszanak.
fn adat_import_kesz(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    eredmeny: Result<Option<AdatImportEredmeny>, String>,
    mappak_ujratoltese: &dyn Fn(),
) {
    let sikeres = matches!(eredmeny, Ok(Some(_)));
    // a képszám sora hibánál is marad: a már átvett képek száma kimondva (#1206)
    {
        let mut allapot = allapot.borrow_mut();
        allapot.adat.futas_beallit(false);
        match eredmeny {
            Ok(Some(eredmeny)) => allapot.adat.sikeres_befejezes(eredmeny),
            Ok(None) => allapot.adat.nincs_telepites(),
            Err(hiba) => {
                // A PicasaPy a váratlan hibát naplózza is; a hiányzó kézi forrás nem az.
                if hiba != crate::picasa_atvetel::HIBA_KOD_KEZI_FORRAS_KELL {
                    (allapot.szolgaltatasok.naplozo)(&format!("A Picasa-import elakadt: {hiba}"));
                }
                allapot.adat.hibaval_leallt(&hiba);
            }
        }
        adatimport_feluletet_frissit(app, &allapot.adat);
    }
    if sikeres {
        mappak_ujratoltese();
    }
}

/// Egy db3-mappa mellékága: a PicasaPy is mappánként, futás közben kezeli
/// (`picasa_import_controller.py`, `application_startup_qml.py:289`).
fn adat_import_reszlet(allapot: &Rc<RefCell<Allapot>>, reszlet: AdatImportReszlet) {
    match reszlet {
        // a mappák felvételét a hívó indítja, mert ahhoz a mentés helye is kell
        AdatImportReszlet::FigyeltMappak(_) | AdatImportReszlet::Kepek { .. } => {}
        AdatImportReszlet::Figyelmeztetes(sor) => (allapot.borrow().szolgaltatasok.naplozo)(&sor),
        AdatImportReszlet::RejtettJelszo(lenyomat) => {
            let zaras = {
                let allapot = allapot.borrow();
                rejtett_jelszo_atvetele(&allapot, lenyomat)
                    .then(|| allapot.rejtett_jelszo_import_utan.clone())
                    .flatten()
            };
            if let Some(zaras) = zaras {
                zaras();
            }
        }
    }
}

fn rejtett_jelszo_atvetele(allapot: &Allapot, lenyomat: String) -> bool {
    let mut rejtett_jelszo = allapot.rejtett_jelszo.borrow_mut();
    if rejtett_jelszo.van_jelszo() {
        return false;
    }
    *rejtett_jelszo = GyujtemenyAllapot {
        cel: Cel::RejtettMappak,
        lenyomat: Lenyomat::tarolt(&lenyomat),
        feloldva: false,
    };
    // A PicasaPy átvételkor a rejtettek mutatását is kikapcsolja (`lockHidden`).
    if let Some(iro) = allapot.iro.as_ref() {
        iro.ment(vec![
            (
                super::kiegeszites::HIDDEN_PWD_KEY,
                TaroltErtek::Szoveg(lenyomat),
            ),
            (
                super::kiegeszites::SHOW_HIDDEN_KEY,
                TaroltErtek::Logikai(false),
            ),
        ]);
    }
    true
}

/// Az adatimport a futó keresésre vár: amint az lezárult, indul. A PicasaPy
/// `PicasaImportController` csak a telepítéseket keresi (`discover_installations()`), a
/// `WatchedFolders.txt`-t nem olvassa, ezért a keresés hibája az importot nem állítja le: ha a
/// keresés hibával zárult, az importszál maga keresi meg újra a telepítéseket.
fn automatikus_import_kereses_utan(allapot: &mut Allapot, ki: &Sender<Uzenet>) {
    if !allapot.varakozo_automatikus_import || allapot.keres_fut {
        return;
    }
    allapot.varakozo_automatikus_import = false;
    let telepitesek = if allapot.keresesi_hiba.is_some() {
        Vec::new()
    } else {
        allapot.telepitesek.clone()
    };
    inditsd_picasa_adatimportot(
        ki.clone(),
        Muvelet::AutomatikusAdatAtvetel,
        telepitesek,
        allapot.kornyezet.clone(),
        Arc::clone(&allapot.szolgaltatasok.adatimport),
    );
}

#[cfg(test)]
mod tesztek {
    use std::cell::{Cell, RefCell};
    use std::path::Path;
    use std::rc::Rc;
    use std::time::Duration;

    use crate::beallitas_tar::{self, BeallitasIro};
    use crate::gyujtemeny_jelszo::{Cel, GyujtemenyAllapot, Jelszo, Lenyomat};

    use super::{
        adat_import_reszlet, mappaatvetel_szovege, uzenetet_feldolgoz, AdatImportReszlet, Allapot,
        FigyeltLista, MentesEredmeny, Uzenet,
    };

    #[test]
    fn az_importalt_rejtett_jelszo_atvetele_ment_es_hivja_a_zarast() -> Result<(), String> {
        let gyorstar = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-461-import-jelszo-{}", std::process::id()));
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        let iro = Rc::new(BeallitasIro::indit(gyorstar.clone()));
        let hivas_db = Rc::new(Cell::new(0usize));
        let hivas_klon = Rc::clone(&hivas_db);
        let lenyomat = Lenyomat::picasa(&Jelszo::uj("titok"));

        let allapot = Rc::new(RefCell::new(Allapot {
            iro: Some(Rc::clone(&iro)),
            rejtett_jelszo: Rc::new(RefCell::new(GyujtemenyAllapot::default())),
            rejtett_jelszo_import_utan: Some(Rc::new(move || {
                hivas_klon.set(hivas_klon.get() + 1);
            })),
            ..Allapot::default()
        }));

        adat_import_reszlet(
            &allapot,
            AdatImportReszlet::RejtettJelszo(lenyomat.szoveg().to_owned()),
        );
        assert_eq!(hivas_db.get(), 1);
        {
            let tarolt = allapot.borrow().rejtett_jelszo.borrow().clone();
            assert_eq!(tarolt.cel, Cel::RejtettMappak);
            assert_eq!(tarolt.lenyomat.szoveg(), lenyomat.szoveg());
            assert!(!tarolt.feloldva);
        }

        // Már meglévő jelszónál az importált lenyomat nem írja felül és nem zár újra.
        let masik = Lenyomat::picasa(&Jelszo::uj("masik"));
        adat_import_reszlet(
            &allapot,
            AdatImportReszlet::RejtettJelszo(masik.szoveg().to_owned()),
        );
        assert_eq!(hivas_db.get(), 1);
        assert_eq!(
            allapot.borrow().rejtett_jelszo.borrow().lenyomat.szoveg(),
            lenyomat.szoveg()
        );

        assert!(iro.varj_hataridovel(Duration::from_secs(2)));
        let beolvasott = beallitas_tar::beolvas(&gyorstar);
        assert_eq!(
            beolvasott.rejtett_jelszo_lenyomat.as_deref(),
            Some(lenyomat.szoveg())
        );
        assert_eq!(beolvasott.rejtettek_latszanak.as_deref(), Some("false"));
        drop(allapot);
        drop(iro);
        let _ = std::fs::remove_dir_all(&gyorstar);
        Ok(())
    }

    fn uzenetet_kuld(app: &crate::AppWindow, allapot: &Rc<RefCell<Allapot>>, uzenet: Uzenet) {
        let (ki, _be) = std::sync::mpsc::channel();
        uzenetet_feldolgoz(
            app,
            allapot,
            uzenet,
            Path::new("/tmp"),
            Path::new("/tmp"),
            &ki,
            &|| {},
        );
    }

    #[test]
    fn a_figyelt_lista_harom_szovege_kulon_1206() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let allapot = Rc::new(RefCell::new(Allapot::default()));
        let mut szovegek = Vec::new();
        for lista in [
            FigyeltLista::Ures,
            FigyeltLista::Hianyzo,
            FigyeltLista::Olvashatatlan("próba".to_string()),
            FigyeltLista::NemVehetoAt(2),
        ] {
            uzenetet_kuld(
                &app,
                &allapot,
                Uzenet::AdatImportReszlet(AdatImportReszlet::FigyeltMappak(lista)),
            );
            szovegek.push(app.get_picasa_import_mappak().to_string());
        }
        assert_eq!(
            szovegek,
            [
                "A Picasa figyelt mappáinak listája üres.",
                "A Picasa figyelt mappáinak listája nem található.",
                "A Picasa figyelt mappáinak listája nem olvasható: próba",
                "A Picasa figyelt mappáinak listáján egy mappa sem vehető át, 2 sor kimaradt.",
            ]
        );
        Ok(())
    }

    #[test]
    fn a_kepek_szama_nullaval_is_kimondva_1206() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let allapot = Rc::new(RefCell::new(Allapot::default()));
        uzenetet_kuld(
            &app,
            &allapot,
            Uzenet::AdatImportReszlet(AdatImportReszlet::Kepek {
                kepek: 0,
                hianyzo_mappak: 0,
            }),
        );
        assert_eq!(app.get_picasa_import_kepek(), "Egy kép adata sem jött át.");
        // nulla kép és hiányzó képmappa együtt is kimondva (#1206)
        let reszlet = AdatImportReszlet::Kepek {
            kepek: 0,
            hianyzo_mappak: 1,
        };
        uzenetet_kuld(&app, &allapot, Uzenet::AdatImportReszlet(reszlet));
        assert_eq!(
            app.get_picasa_import_kepek(),
            "Egy kép adata sem jött át, 1 képmappa nem található."
        );
        uzenetet_kuld(
            &app,
            &allapot,
            Uzenet::AdatImportReszlet(AdatImportReszlet::Kepek {
                kepek: 3,
                hianyzo_mappak: 2,
            }),
        );
        assert_eq!(
            app.get_picasa_import_kepek(),
            "3 kép adata jött át, 2 képmappa nem található."
        );
        // későbbi hiba után is marad a már átvett képek száma (#1206)
        uzenetet_kuld(
            &app,
            &allapot,
            Uzenet::AdatImportKesz(Err("próba".to_string())),
        );
        assert_eq!(
            app.get_picasa_import_kepek(),
            "3 kép adata jött át, 2 képmappa nem található."
        );
        Ok(())
    }

    #[test]
    fn a_mentes_nem_indult_torli_a_jelzot_es_a_mappak_soraban_latszik_1206() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let allapot = Rc::new(RefCell::new(Allapot {
            mappaatvetel_fut: true,
            figyelt_kimaradt: 2,
            ..Allapot::default()
        }));
        app.set_picasa_dialog_mode("ajanlat".into());
        app.set_picasa_dialog_open(false);
        uzenetet_kuld(&app, &allapot, Uzenet::MentesNemIndult("próba".to_string()));
        assert!(!allapot.borrow().mappaatvetel_fut);
        assert_eq!(allapot.borrow().figyelt_kimaradt, 0);
        // a sor csak adat módban látszik, ezért az ablak abban nyílik (#1206)
        assert_eq!(app.get_picasa_dialog_mode().as_str(), "adat");
        assert!(app.get_picasa_dialog_open());
        assert_eq!(
            app.get_picasa_import_mappak(),
            "A figyelt mappákat nem sikerült átvenni: próba, 2 sor kimaradt a listáról."
        );
        Ok(())
    }

    #[test]
    fn az_ures_menteseredmeny_szovege_kimondva_1206() {
        let eredmeny = MentesEredmeny {
            felvett: Vec::new(),
            elutasitott: Vec::new(),
            lathatova_valt: false,
        };
        assert_eq!(
            mappaatvetel_szovege(&Ok(eredmeny), 0),
            "Mappák: egy sem vehető át."
        );
        let eredmeny = MentesEredmeny {
            felvett: Vec::new(),
            elutasitott: Vec::new(),
            lathatova_valt: false,
        };
        assert_eq!(
            mappaatvetel_szovege(&Ok(eredmeny), 2),
            "Mappák: 2 sor kimaradt a listáról."
        );
        // a mentés hibája mellett a kimaradt sorok száma is látszik (#1206)
        assert_eq!(
            mappaatvetel_szovege(&Err("próba".to_string()), 2),
            "A figyelt mappákat nem sikerült átvenni: próba, 2 sor kimaradt a listáról."
        );
        assert_eq!(
            mappaatvetel_szovege(&Err("próba".to_string()), 0),
            "A figyelt mappákat nem sikerült átvenni: próba"
        );
    }

    /// Hosszú útvonalnál a hiba oka sorokra törhető, nem vágódik le (#1206).
    #[test]
    fn a_hosszu_utvonal_hibaoka_sorokra_torheto_1206() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let allapot = Rc::new(RefCell::new(Allapot::default()));
        let ut = format!(r"C:\Users\{}\Google\Picasa2\db3", "hosszu.nev.".repeat(8));
        uzenetet_kuld(
            &app,
            &allapot,
            Uzenet::AdatImportKesz(Err(format!(
                "Nem található thumbindex.db. Megadott mappa: {ut}"
            ))),
        );
        // a címsor tiszta szöveg marad, a sorokra törhető alak külön tulajdonságban áll (#1206)
        let cimsor = app.get_picasa_import_headline().to_string();
        assert_eq!(
            cimsor,
            format!(
                "Az átvétel nem fejeződött be: Nem található thumbindex.db. Megadott mappa: {ut}"
            )
        );
        let tordelt = app.get_picasa_import_headline_tordelt().to_string();
        assert!(tordelt.contains("\\\u{200b}Google"), "{tordelt}");
        assert!(tordelt.ends_with("db3"), "{tordelt}");
        Ok(())
    }

    /// Hosszú útvonalnál a figyelt lista hibájának oka áll elöl, nem vágódik le (#1206).
    #[test]
    fn a_figyelt_lista_hibaoka_hosszu_utvonalnal_elol_all_1206() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let allapot = Rc::new(RefCell::new(Allapot::default()));
        let ut = format!(
            r"C:\Users\{}\Google\Picasa2Albums\WatchedFolders.txt",
            "hosszu.nev.".repeat(8)
        );
        let lista = FigyeltLista::Olvashatatlan(format!("{ut}: hozzáférés megtagadva"));
        uzenetet_kuld(
            &app,
            &allapot,
            Uzenet::AdatImportReszlet(AdatImportReszlet::FigyeltMappak(lista)),
        );
        let vart = format!(
            "A Picasa figyelt mappáinak listája nem olvasható: hozzáférés megtagadva ({ut})"
        );
        assert_eq!(app.get_picasa_import_mappak(), vart);
        Ok(())
    }

    /// A képszám sora a meglévő sorok alatt áll, azok helye nem változik (#1206).
    #[test]
    fn a_kepsor_a_meglevo_sorok_alatt_all_1206() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        app.set_picasa_dialog_mode("adat".into());
        app.set_picasa_dialog_open(true);
        app.set_picasa_import_headline("Kész.".into());
        app.set_picasa_import_result_visible(true);
        app.set_picasa_import_result("eredmény".into());
        app.set_picasa_import_skipped("kihagyott".into());
        app.set_picasa_import_mappak("mappák".into());
        // kitöltött képszámmal is a régi sorok helyén maradnak (#1206)
        app.set_picasa_import_kepek("1 kép adata jött át.".into());
        assert_eq!(app.get_picasa_import_skipped_y(), 97.0);
        assert_eq!(app.get_picasa_import_kepek_y(), 147.0);
        Ok(())
    }
}
