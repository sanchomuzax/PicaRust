//! A menüsor paneljeinek felépítése a `menusor.rs` modelljéből, a program mostani állapota szerint.

use slint::{ModelRc, VecModel};

use super::allapot::ProgramAllapot;
use super::pipa::pipalt;
use super::{engedelyezett, menusor_parancsa, Parancs};
use crate::menusor::{self, Fajta, Tetel};
use crate::{MenuCim, MenuPanel, MenuTetel};

/// A felirat a `&` gyorsbetűjel nélkül (a `&&` egyetlen `&`).
pub fn mnemonik_nelkul(felirat: &str) -> String {
    felirat
        .split("&&")
        .map(|resz| resz.replace('&', ""))
        .collect::<Vec<_>>()
        .join("&")
}

/// A feltételes és a futásidőben épülő tételeknek ma nincs forrásuk, ezért nem látszanak.
fn lathato(tetel: &Tetel) -> bool {
    tetel.feltetel.is_empty() && tetel.fajta != Fajta::Dinamikus
}

/// A tételek paneljét (előtte az almenüikét) a `panelek` végére teszi, és a sorszámát adja.
/// A `lejjebb` a panel saját soraira szól, az almenüikre nem.
fn panelt_epit(
    tetelek: &[Tetel],
    allapot: &ProgramAllapot,
    panelek: &mut Vec<MenuPanel>,
    lejjebb: bool,
) -> i32 {
    let sorok: Vec<MenuTetel> = tetelek
        .iter()
        .filter(|tetel| lathato(tetel))
        .map(|tetel| MenuTetel {
            lejjebb,
            ..menusor_eleme(tetel, allapot, panelek)
        })
        .collect();
    panelek.push(MenuPanel {
        tetelek: ModelRc::new(VecModel::from(sorok)),
        meres_tetelek: ModelRc::default(),
    });
    // néhány tucat panel van, a sorszám elfér
    i32::try_from(panelek.len() - 1).unwrap_or(-1)
}

fn menusor_eleme(
    tetel: &Tetel,
    allapot: &ProgramAllapot,
    panelek: &mut Vec<MenuPanel>,
) -> MenuTetel {
    let almenu = match tetel.fajta {
        Fajta::Almenu => panelt_epit(tetel.gyerekek, allapot, panelek, false),
        _ => -1,
    };
    let elvalaszto = tetel.fajta == Fajta::Elvalaszto;
    let mukodik = menusor_parancsa(tetel.azonosito, allapot.album_nezet).is_some_and(|parancs| {
        engedelyezett(&parancs, allapot)
            && (parancs != Parancs::AlbumbolKivetel || allapot.nezo_nyitva || allapot.van_kijeloles)
    });
    MenuTetel {
        azonosito: tetel.azonosito.into(),
        felirat: mnemonik_nelkul(&crate::programnev::felirat(&tetel_felirata(tetel, allapot)))
            .into(),
        gyorsbillentyu: tetel.gyorsbillentyu.into(),
        elvalaszto,
        tiltott: !elvalaszto && almenu < 0 && !mukodik,
        sajat: tetel.sajat,
        sugo: menu_sugo(tetel.sajat).into(),
        kapcsolhato: tetel.kapcsolhato,
        pipalt: pipalt(tetel.azonosito, allapot),
        felkover: false,
        almenu,
        lejjebb: false,
    }
}

/// A tétel felirata, ahol a program állapota módosítja.
fn tetel_felirata(tetel: &Tetel, allapot: &ProgramAllapot) -> String {
    match tetel.azonosito {
        "menuFileDelete" if allapot.album_nezet => "Eltávolítás az albumból".to_owned(),
        // a rendszer-tétel a gép területi beállítását is kiírja (PicasaPy `System Default (%1)`)
        "menuLanguageSystem" if !allapot.rendszer_utotag.is_empty() => {
            format!("{} ({})", tetel.magyar, allapot.rendszer_utotag)
        }
        _ => tetel.magyar.to_owned(),
    }
}

/// A PicasaPy saját menütételének súgója PicaRust névvel.
pub(crate) fn menu_sugo(sajat: bool) -> String {
    if sajat {
        crate::programnev::felirat(
            "Ez a PicasaPy kiegészítése - az eredeti Picasában nem volt ilyen.",
        )
    } else {
        String::new()
    }
}

/// A főmenük címei és az összes panel a program mostani állapota szerint.
pub(super) fn menuk(allapot: &ProgramAllapot) -> (Vec<MenuCim>, Vec<MenuPanel>) {
    let mut panelek = Vec::new();
    let cimek = menusor::fomenuk()
        .iter()
        .map(|menu| MenuCim {
            azonosito: menu.azonosito.into(),
            felirat: mnemonik_nelkul(&crate::programnev::felirat(menu.magyar)).into(),
            panel: panelt_epit(
                menu.gyerekek,
                allapot,
                &mut panelek,
                // a Létrehozás (#930) és a Fájl (#1000) sorai is a mért magasságban ülnek
                matches!(menu.azonosito, "menuFile" | "menuEdit" | "menuCreateRoot"),
            ),
        })
        .collect();
    (cimek, panelek)
}
