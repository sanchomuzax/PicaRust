//! A paraméteres effektek összevont, kis felbontású előnézete (#550).

use std::cell::RefCell;

use slint::ComponentHandle;

use crate::racsmodell::Allapot;
use crate::szerkeszto::Szerkeszto;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{AppWindow, EffektAllapot};

const PARAM_ELONEZET_MAX: (u32, u32) = (192, 128);

pub(super) fn meret(app: &AppWindow) -> (u32, u32) {
    let ablak = app
        .window()
        .size()
        .to_logical(app.window().scale_factor());
    (
        ((ablak.width - 280.0).max(1.0) as u32).min(PARAM_ELONEZET_MAX.0),
        ((ablak.height - 46.0).max(1.0) as u32).min(PARAM_ELONEZET_MAX.1),
    )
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
