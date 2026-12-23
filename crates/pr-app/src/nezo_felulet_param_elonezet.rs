//! A paraméteres effektek összevont, előnézete a képterület méretében (#550).

use std::cell::RefCell;

use slint::ComponentHandle;

use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, EffektAllapot};

pub(super) fn meret(app: &AppWindow) -> (u32, u32) {
    // ugyanaz a képterület és méretarány, mint a néző képernyőképpontos rajzolásánál
    let meret = crate::nezo_kijelzo::fizikai_doboz(
        app.get_nezo_kepterulet_szel(),
        app.get_nezo_kepterulet_mag(),
        app.window().scale_factor(),
    );
    crate::munkasok::kepterulet::beallit(meret);
    // az előnézet a forgatás előtti képből készül: negyedfordulatnál cserélt oldalú dobozba (#683)
    crate::munkasok::forras_doboz(meret, app.get_nezo_forgatas().rem_euclid(4) as u8)
}

pub(super) fn kezeld(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: Option<&SzerkesztoMunkas>,
    muvelet: &str,
) -> bool {
    let vegleges = match muvelet {
        "param-preview" => false,
        "param-final" => true,
        _ => return false,
    };
    let Some(munkas) = munkas else { return true };
    let (Some(id), Some(foto)) = ({
        let allapot = allapot.borrow();
        (
            allapot.nezett,
            allapot.nezett.and_then(|id| allapot.fotok.get(id).cloned()),
        )
    }) else {
        return true;
    };
    let (eredeti, lanc, verzio, crop) = {
        let mut szerkeszto = szerkeszto.borrow_mut();
        if szerkeszto.kep_id() != Some(id)
            || szerkeszto.foto_ut() != Some(foto.ut.as_path())
            || !app.global::<EffektAllapot>().get_param_panel_nyitva()
        {
            return true;
        }
        let (Some(eredeti), Some(lanc)) = (
            szerkeszto.elonezet(),
            if vegleges {
                szerkeszto.effekt_piszkozat_vegleges_elonezet()
            } else {
                szerkeszto.effekt_piszkozat_lanc()
            },
        ) else {
            return true;
        };
        (
            eredeti,
            lanc,
            szerkeszto.verzio(),
            szerkeszto.crop().map(str::to_owned),
        )
    };
    app.set_szerkeszto_allapot(szerkeszto.borrow().feluleti_allapot());
    if vegleges {
        munkas.render(id, verzio, eredeti, lanc, crop);
    } else {
        munkas.render_kepernyomerettel(id, verzio, eredeti, lanc, crop, meret(app));
    }
    true
}
