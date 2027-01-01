//! A lemezen keresés, a megnyitás és a Picasában keresés menütételeinek célja és engedélye
//! (#527, #967, #1000).

use super::allapot::ProgramAllapot;
use crate::lemezen_megkeres_felulet::Cel;

/// A menütétel célja, ha a tétel ebbe a családba tartozik.
pub(super) fn cel(azonosito: &str) -> Option<Cel> {
    Some(match azonosito {
        "menuFileLocate" | "viewerMenuLocate" | "viewerMenuLocateFile" => Cel::Kepek,
        "contextMenuLocate" | "contextMenuLocateFile" => Cel::HelyiKepek,
        "contextMenuOpenFile" => Cel::HelyiMegnyitas,
        "menuFileOpenInEditor" => Cel::Megnyitas,
        "viewerMenuOpenFile" => Cel::NezoMegnyitas,
        "contextMenuLocateOriginal" | "viewerMenuLocateOriginal" => Cel::Eredeti,
        "contextMenuLocateInPicasa" => Cel::Picasaban,
        "menuFolderLocate" => Cel::Mappa,
        "folderMenuLocate" | "hierMenuLocateOnDisk" => Cel::HelyiMappa,
        _ => return None,
    })
}

/// A célonkénti engedély a PicasaPy QML szabályai szerint.
pub(super) fn engedelyezett(cel: Cel, allapot: &ProgramAllapot) -> bool {
    match cel {
        Cel::Kepek | Cel::Megnyitas | Cel::NezoMegnyitas => {
            allapot.nezo_nyitva || allapot.van_kijeloles
        }
        // a jobb kattintás kijelölése a következő ütemben érvényesül, ezért nem feltétel
        Cel::HelyiKepek | Cel::HelyiMappa | Cel::HelyiMegnyitas => !allapot.nezo_nyitva,
        Cel::Eredeti => true,
        Cel::Picasaban => allapot.album_nezet && !allapot.nezo_nyitva,
        // a PicasaPy `folderLocateEnabled` szabálya: cél nélkül szürke (#1001)
        Cel::Mappa => !allapot.album_nezet && allapot.megnyitott_mappa_van,
    }
}
