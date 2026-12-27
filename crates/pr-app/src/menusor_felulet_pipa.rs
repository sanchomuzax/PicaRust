//! A menüpontok pipája a program állapotából.

use super::{mappanezet_allapota, ProgramAllapot};

/// A Mappanézet pipái a bal oldalsáv állapotát követik, a két méretétel pipája a rács tényleges
/// méretét. A többi a mai működést írja le: a program a kis képeket is mutatva, magyarul fut, és
/// ezen még nem lehet változtatni.
pub(super) fn pipalt(azonosito: &str, allapot: &ProgramAllapot) -> bool {
    if let Some((pipa, _)) = mappanezet_allapota(azonosito, &allapot.nezet) {
        return pipa;
    }
    if let Some(mod_ertek) = crate::belyegfelirat::menu_mod(azonosito) {
        return allapot.belyegfelirat_mod == mod_ertek;
    }
    if let Some(pipa) =
        crate::indexkep_meret::pipalt(azonosito, allapot.cella_meret, allapot.nezo_nyitva)
    {
        return pipa;
    }
    match azonosito {
        "menuViewEditView" => allapot.nezo_nyitva,
        "menuViewProperties" => allapot.tulajdonsag_nyitva,
        // a Könyvtárnézet pipája a PicasaPyban is állandó
        "menuViewLibraryView" | "menuViewThumbnailsOnly" | "menuLanguageHungarian" => true,
        "menuViewHidden" => allapot.rejtettek_latszanak,
        _ => false,
    }
}
