//! A menüpontok pipája a program állapotából.

use super::ProgramAllapot;
use crate::NezetMenuAllapot;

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
        "menuViewEditControls" => allapot.nezo_nyitva && allapot.bal_fiok_nyitva,
        _ => false,
    }
}

/// A Nézet ▸ Mappanézet pipája és engedélye a bal oldalsáv nézetmenüjének állapotából.
pub(super) fn mappanezet_allapota(
    azonosito: &str,
    nezet: &NezetMenuAllapot,
) -> Option<(bool, bool)> {
    Some(match azonosito {
        "menuViewFlatFolderView" => (nezet.flat_pipa, true),
        "menuViewTreeView" => (nezet.tree_pipa, true),
        "menuViewSortByDate" => (nezet.sort_date_pipa, true),
        "menuViewSortByRecent" => (nezet.sort_recent_pipa, true),
        "menuViewSortBySize" => (nezet.sort_size_pipa, true),
        "menuViewSortByName" => (nezet.sort_name_pipa, true),
        "menuViewSortReverse" => (nezet.sort_reverse_pipa, true),
        "menuFolderSortByChanged" => (nezet.legutobbi_pipa, true),
        "menuViewShortcutDesktop" => (nezet.shortcut_desktop_pipa, nezet.shortcut_desktop_aktiv),
        "menuViewShortcutMyDocuments" => (nezet.shortcut_mydocs_pipa, true),
        "menuViewShortcutMyPictures" => (nezet.shortcut_mypics_pipa, nezet.shortcut_mypics_aktiv),
        "menuViewShortcutMyComputer" => (nezet.shortcut_mycomputer_pipa, true),
        "menuViewAlbumThumbnails" => (nezet.album_thumbs_pipa, nezet.album_thumbs_aktiv),
        "menuViewSimplifiedTreeView" => (nezet.simplified_pipa, true),
        "hierMenuExpandAll" | "hierMenuCollapseAll" => (false, true),
        _ => return None,
    })
}
