//! A képnéző szerkesztési láncának renderelése és mentése.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use slint::ComponentHandle;

use super::param_elonezet;
use crate::munkasok::Foto;
use crate::racsmodell::Allapot;
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, HibasavAllapot};

/// Az előnézet üzeneteinek előtagja a hibasávon.
const ELONEZET_ELOTAG: &str = "Szerkesztési előnézet: ";

/// Az előnézet üzenete a hibasávon: a képre nem került lépés vagy a leállt számolás. Üzenet
/// nélkül, vagyis sikeres új kép után a korábbi előnézeti üzenet lekerül a sávról; más hiba
/// (mentés, olvasás) szövege a helyén marad (#658).
pub(super) fn elonezet_uzenet(app: &AppWindow, uzenet: Option<String>) {
    let hibasav = app.global::<HibasavAllapot>();
    match uzenet {
        Some(szoveg) => hibasav.set_szoveg(format!("{ELONEZET_ELOTAG}{szoveg}").into()),
        None if hibasav.get_szoveg().starts_with(ELONEZET_ELOTAG) => {
            hibasav.set_szoveg("".into());
        }
        None => {}
    }
}

/// Az előnézet számolásának és az ini olvasásának hibája a mentési hiba ablakát nyitja,
/// ahogy a PicasaPy `editSaveFailed` jele (#931); a hibasávra nem kerül, és az előző kép
/// előnézeti üzenete sem marad ott.
pub(super) fn hiba_ablak(app: &AppWindow, foto: Option<&Path>, hiba: &str) {
    elonezet_uzenet(app, None);
    let ini = foto
        .and_then(Path::parent)
        .map_or_else(|| ".picasa.ini".into(), |mappa| mappa.join(".picasa.ini"));
    crate::figyelmezteto_felulet::mentesi_hiba(
        app,
        crate::mentesi_ellenorzes::MentesHibaFaja::Lemez,
        &ini,
        hiba,
    );
}

thread_local! {
    /// Azok a mappák, amelyek olvashatatlan ini-je miatt már jelzés ment (#931): lapozáskor
    /// képenként nem nyílik újra az ablak, mappánként egyszer elég.
    static INI_HIBA_JELZETT: RefCell<HashSet<PathBuf>> = RefCell::new(HashSet::new());
}

/// Igaz, ha a mappa ini hibája miatt most szólunk először; a jelzést fel is jegyzi.
fn ini_hiba_elso_jelzese(mappa: &Path) -> bool {
    INI_HIBA_JELZETT.with(|jelzett| jelzett.borrow_mut().insert(mappa.to_path_buf()))
}

/// Az ini olvasási hibája mappánként egyszer nyit ablakot (#931).
pub(super) fn ini_olvasasi_hiba_ablak(app: &AppWindow, foto: &Path, hiba: &str) {
    if foto.parent().is_some_and(ini_hiba_elso_jelzese) {
        hiba_ablak(app, Some(foto), hiba);
    } else {
        elonezet_uzenet(app, None);
    }
}

/// A mappa ini-je újra olvasható: a következő hiba újra ablakot nyit.
pub(super) fn ini_olvashato(foto: &Path) {
    if let Some(mappa) = foto.parent() {
        INI_HIBA_JELZETT.with(|jelzett| {
            jelzett.borrow_mut().remove(mappa);
        });
    }
}

/// A megnyitás üzenete: a leállt előnézeti számolás ablakot nyit, a képre nem került lépés
/// a hibasávon marad (#658, #931).
pub(super) fn megnyitasi_uzenet(app: &AppWindow, foto: &Path, uzenet: Option<String>) {
    if uzenet.as_deref() == Some(crate::szerkeszto_tar::OSSZEOMLOTT) {
        hiba_ablak(app, Some(foto), crate::szerkeszto_tar::OSSZEOMLOTT);
    } else {
        elonezet_uzenet(app, uzenet);
    }
}

/// A húzás közbeni előnézetet rendereli a lánc mentése nélkül.
pub(super) fn elonezet_kuldese(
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

/// A megváltozott láncot megjeleníti, majd .picasa.ini-be menti.
pub(super) fn mentes_kuldese(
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

/// A Derítőfény csúszka előnézeti, megszakítási és véglegesítési eseményei.
/// `None` = nem a Derítőfény eseménye; `Some(true)` = a lánc mentendő; `Some(false)` = kész.
pub(super) fn fill_esemeny(
    app: &AppWindow,
    szerkeszto: &mut Szerkeszto,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: &Elonezet,
    muvelet: &str,
    ertek: f64,
) -> Option<bool> {
    match muvelet {
        "fill-preview" => {
            let lanc = szerkeszto.deritofeny_elonezet(ertek);
            elonezet_kuldese(app, szerkeszto, munkas, id, eredeti.clone(), lanc);
            Some(false)
        }
        "fill-cancel" => {
            let _ = szerkeszto.deritofeny_megszakitasa();
            let lanc = szerkeszto.lanc().to_owned();
            elonezet_kuldese(app, szerkeszto, munkas, id, eredeti.clone(), lanc);
            Some(false)
        }
        "fill-commit" => {
            let verzio_elotte = szerkeszto.verzio();
            if szerkeszto.deritofeny_veglegesitese(ertek) {
                return Some(true);
            }
            if szerkeszto.verzio() != verzio_elotte {
                let lanc = szerkeszto.lanc().to_owned();
                elonezet_kuldese(app, szerkeszto, munkas, id, eredeti.clone(), lanc);
            } else {
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
            }
            Some(false)
        }
        _ => None,
    }
}

/// A csempék, a Finomhangolás és a visszavonás műveletei; igaz, ha a lánc változott és menteni kell.
pub(super) fn csempe_muvelet(
    app: &AppWindow,
    szerkeszto: &mut Szerkeszto,
    muvelet: &str,
    ertek: f32,
) -> bool {
    match muvelet {
        "enhance" | "autolight" | "autocolor" => szerkeszto.effekt_alkalmazasa(muvelet),
        "finom-veglegesit" => szerkeszto.finom_veglegesitese(),
        "finom-szin-palca" => szerkeszto.finom_szin_palca(),
        "effekt" | "effekt-shift" => crate::effekt_csempek::kattintas(
            szerkeszto,
            app.global::<crate::EffektAllapot>().get_ful(),
            ertek as i32,
            muvelet == "effekt-shift",
        ),
        // a filmszemcsének nincs csempéje, a Kép menü pontja innen fűzi a láncra (#944)
        "menu-grain2" => {
            szerkeszto.lancot_fuz("grain2=1;", "grain2");
            true
        }
        "undo" => szerkeszto.visszavonas(),
        "redo" => szerkeszto.ujra(),
        _ => false,
    }
}
