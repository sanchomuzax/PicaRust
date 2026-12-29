//! A menüsor bekötése a főablakba (#350): a `menusor.rs` modellből felépíti a felület
//! (`ui/menusor.slint`) paneljait, és a menüpontokat meg a `gyorsbill.rs` billentyűit ugyanarra
//! a parancsra vezeti.
//!
//! Ami mögött ma nincs funkció, az a menüben tiltott, a billentyűje pedig nem csinál semmit.
//! A képtárat módosító tételek többnyire még tiltottak. A helyi menük (`helyimenu_felulet.rs`,
//! #357) tételei ugyanezen a parancselosztón mennek.
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

use crate::felulet::csoportos_szerkesztes_felulet::{self, jelek, CsoportosParancs};
use crate::felulet::importalas_felulet::kilepest_visszatart;
use crate::felulet_generalt::{BeallitasokAllapot, DuplikatumAllapot, ImportalasAllapot};
use crate::felulet_generalt::{KeresoAllapot, RejtettJelszoAllapot};
use crate::gyorsbill::{self, Hatokor, Kotes, ParancsAzonosito};
use crate::lemezen_megkeres_felulet::{megnyitott_mappa, Cel};
use crate::mappalista_nezet::MenuTetel as MappanezetTetel;
use crate::menusor;
use crate::szovegmenu_felulet::{self, SzovegParancs};
use crate::{
    naplo, AppWindow, AthelyezesAllapot, DiavetitesAllapot, GyujtemenyAllapot, HelyiMenuAllapot,
    IdorendAllapot, MentesAllapot, MenuAllapot, MenuTetel, NezetMenuAllapot, TarsitasAllapot,
};
pub(crate) use panelek::menu_sugo;
use panelek::menuk;
pub use panelek::mnemonik_nelkul;

#[path = "menusor_panelek.rs"]
mod panelek;

#[path = "menusor_felulet_pipa.rs"]
mod pipa;

#[path = "menusor_allapot.rs"]
mod allapot;
use allapot::{billentyu_allapot, ProgramAllapot};
#[path = "menusor_fajl_vagolap.rs"]
mod fajl_vagolap;

/// A menüpontok és gyorsbillentyűk mögött ma végrehajtható műveletek.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parancs {
    Kilepes,
    VisszaAKonyvtarba,
    OsszesKijelolese,
    KijelolesTorlese,
    KijelolesMegforditasa,
    UgrasAKonyvtarElejere,
    UgrasAzUtolsoMappahoz,
    Mappakezelo,
    /// A Tulajdonságok fiók megnyitása; igaz értéknél a nyitottat bezárja (#905).
    Tulajdonsagok(bool),
    /// A Nézet ▸ Mappanézet tétele, az azonosítójával.
    Mappanezet(&'static str),
    /// A Nézet ▸ Indexkép felirata tétele, a feliratmóddal.
    Belyegfelirat(&'static str),
    /// A rejtett képek és mappák láthatóságának kapcsolója.
    RejtettKepek,
    /// A rejtett mappák jelszavának megadása, cseréje vagy törlése.
    RejtettJelszoKezeles,
    /// A helyi menüben megjelölt kép megnyitása a nézőben (mint a dupla kattintás).
    MegjeloltKepMegnyitasa,
    /// A diavetítés elindítása a kijelölt gyűjteményből vagy az aktuális nézetből (#403).
    Diavetites,
    /// Az Időrend nézet megnyitása.
    Idorend,
    /// A Picasa adatimport párbeszédének megnyitása.
    PicasaAdatImport,
    /// A helyi menü „Társítás...” tétele (Windowson a „Társítás”).
    TarsitasValaszto,
    /// A helyi menü Társítás almenüjének egy programja, az azonosítójával.
    TarsitasProgram(String),
    FajlVagolap(&'static str), // fájl-vágólap, szövegréteg vagy teljes útvonal
    /// A Picasa keresőszín-menüpontjának szűrője.
    SzinKereses(&'static str),
    /// Keresés a lemezen (Ctrl+Enter): a kijelölt képek vagy egy mappa a fájlkezelőben.
    LemezenKereses(Cel),
    /// A szövegmező jobb gombos menüjének egy tétele (#516).
    SzovegMenu(SzovegParancs),
    /// A Nézet ▸ Kis vagy Normál indexképek (#528), a méret képpontban.
    IndexkepMeret(u16),
    /// Az „Áthelyezés új mappába” ablak (#548); igaz, ha a kép helyi menüjéből.
    UjMappaba(bool),
    /// Fájl > Új album (#602): az Album tulajdonságai ablak.
    UjAlbum,
    /// Fájl > Importálás forrása (#629).
    Importalas,
    /// Eszközök > Kísérleti > Másodpéldányok kezelése… (#630).
    DuplikatumKezeles,
    LemezrolTorles,
    MentesMasolat(bool),
    /// Fájl > Mentés (#872): a szerkesztés az eredeti fájlba.
    Mentes,
    /// Fájl > Visszaállítás (#873): a mentett eredeti kép visszamásolása.
    Visszaallitas,
    Atnevezes, // „Fájlok átnevezése” (#599): Fájl és Kép menü, F2, nézőben is
    /// Fájl > Kép exportálása mappába (#738), Ctrl+Shift+S.
    Exportalas,
    /// A mappa besorolása vagy a gyűjtemény kezelése (#904), a menütétel azonosítójával.
    Gyujtemeny(String),
    /// A mappa törlése, eltávolítása, elrejtése és bélyegképfrissítése (#942), az azonosítóval.
    Mappa(String),
    /// Eszközök > Dátum és idő beállítása… (#912).
    /// Igaz értékkel csak a Tulajdonságok panel képe (#1019).
    IdobelyegBeallitas(bool),
    /// Eszközök > Beállítások… (#874): a beállításablak az Általános füllel.
    Beallitasok,
    /// Kép > Csoportos szerkesztés tételei és a csoportos visszavonás (#944).
    Csoportos(CsoportosParancs),
    /// Forgatás, tükrözés és csillag billentyűből és helyi menüből (#987).
    KepJel(CsoportosParancs),
    /// Szerkesztés > Csillagozottak kijelölése: a fejléc csillaggombja.
    CsillagozottakKijelolese,
    /// Szerkesztés > Az összes effektus másolása, beillesztése, visszavonása (#943).
    Effektus(&'static str),
    /// Létrehozás > Poszter készítése… (#929): rácsból; nézőben szürke, mint a PicasaPy-ban.
    Poszter,
    /// A mappa áthelyezése (#937); igaz, ha a mappasor vagy a mappafa helyi menüjéből.
    MappaAthelyezes(bool),
    /// Mappa rendezése (#935): a mód és igaz értékkel a jobb kattintott mappa.
    MappaRendezes(&'static str, bool),
    /// A Mappa ▸ Rendezés ▸ Legutóbbi változtatások kapcsolója (#1066).
    LegutobbiValtoztatasok,
    /// A Mappa tulajdonságai ablak (#968); igaz, ha a mappasor helyi menüjéből.
    MappaTulajdonsag(bool),
    /// Létrehozás > Beállítás háttérképként… (#930).
    Hatterkep,
    /// A képtálca két menüjének tételei (#967).
    Talca(String),
    /// A kép helyi menüje: felvétel a megnevezett albumba (#990).
    AlbumHozzaadas(String),
    /// A kép helyi menüje album-nézetben: kivétel a nyitott albumból (#990).
    AlbumbolKivetel,
}

/// A menüpont parancsa; amelyik mögött nincs funkció, annak nincs.
pub fn tetel_parancsa(azonosito: &str) -> Option<Parancs> {
    if let Some(parancs) = csoportos_szerkesztes_felulet::parancs(azonosito) {
        return Some(Parancs::Csoportos(parancs));
    }
    if let Some(parancs) = jelek::tetel_parancsa(azonosito) {
        return Some(Parancs::KepJel(parancs));
    }
    if crate::gyujtemeny_lista::menu_muvelet(azonosito).is_some() {
        return Some(Parancs::Gyujtemeny(azonosito.to_owned()));
    }
    if crate::mappa_muveletek::menu_muvelet(azonosito).is_some() {
        return Some(Parancs::Mappa(azonosito.to_owned()));
    }
    if let Some(mod_ertek) = crate::belyegfelirat::menu_mod(azonosito) {
        return Some(Parancs::Belyegfelirat(mod_ertek));
    }
    if let Some(token) = azonosito
        .strip_prefix(crate::helyimenu_felulet::ALBUM_TETEL)
        .or_else(|| azonosito.strip_prefix(crate::helyimenu_felulet::NEZO_ALBUM_TETEL))
    {
        return (!token.is_empty()).then(|| Parancs::AlbumHozzaadas(token.to_owned()));
    }
    if let Some(program) = crate::helyimenu_felulet::program_azonosito(azonosito) {
        return Some(Parancs::TarsitasProgram(program.to_owned()));
    }
    if let Some(parancs) = crate::szovegmenu_felulet::tetel_parancsa(azonosito) {
        return Some(Parancs::SzovegMenu(parancs));
    }
    if let Some(parancs) = crate::felulet::mappa_rendezes_felulet::tetel_modja(azonosito) {
        return Some(Parancs::MappaRendezes(parancs.0, parancs.1));
    }
    if let Some(meret) = crate::indexkep_meret::menu_meret(azonosito) {
        return Some(Parancs::IndexkepMeret(meret));
    }
    if let Some(parancs) = fajl_vagolap::tetel_parancsa(azonosito) {
        return Some(parancs);
    }
    if crate::keptalca::felulet::menu_tetel(azonosito) {
        return Some(Parancs::Talca(azonosito.to_owned()));
    }
    match azonosito {
        "select-all" | "folderMenuSelectAll" => Some(Parancs::OsszesKijelolese),
        "select-starred" => Some(Parancs::CsillagozottakKijelolese),
        "c-lear-selection" | "folderMenuClearSelection" => Some(Parancs::KijelolesTorlese),
        "menuEditInvertSelection" | "folderMenuInvertSelection" => {
            Some(Parancs::KijelolesMegforditasa)
        }
        "menuFileExit" => Some(Parancs::Kilepes),
        "menuFileMoveToNewFolder" => Some(Parancs::UjMappaba(false)),
        "menuFileNewAlbum" => Some(Parancs::UjAlbum),
        // a kép menüjéből az album a kijelölt (nézőben a látott) képekkel jön létre (#990)
        "contextMenuNewAlbum" | "viewerMenuNewAlbum" => Some(Parancs::Talca(azonosito.to_owned())),
        "menuFileSave" => Some(Parancs::Mentes),
        "menuFileRevert" | "contextMenuRevert" | "viewerMenuRevert" => Some(Parancs::Visszaallitas),
        "menuFileSaveAs" => Some(Parancs::MentesMasolat(true)),
        "menuFileSaveCopy" => Some(Parancs::MentesMasolat(false)),
        "menuFileRename" | "menuBatchRename" => Some(Parancs::Atnevezes),
        "menuEditCopyEffects" => Some(Parancs::Effektus("menuEditCopyEffects")),
        "menuEditPasteEffects" => Some(Parancs::Effektus("menuEditPasteEffects")),
        "menuEditUndoPasteAllEffects" => Some(Parancs::Effektus("menuEditUndoPasteAllEffects")),
        "menuFileExport" => Some(Parancs::Exportalas),
        "menuToolsAdjustTimestamp" => Some(Parancs::IdobelyegBeallitas(false)),
        "propertiesMenuAdjustTimestamp" => Some(Parancs::IdobelyegBeallitas(true)),
        "contextMenuMove" => Some(Parancs::UjMappaba(true)),
        "contextMenuRemoveFromAlbum" => Some(Parancs::AlbumbolKivetel),
        // a menüfa mintatétele, amelyből albumonként épül sor: album nélkül nem tesz semmit
        "contextMenuAddToAlbumItem" | "viewerMenuAddToAlbumItem" => {
            Some(Parancs::AlbumHozzaadas(String::new()))
        }
        "menuToolsImportFromPicasa" => Some(Parancs::PicasaAdatImport),
        "menuViewHidden" => Some(Parancs::RejtettKepek),
        "collectionMenuPassword" => Some(Parancs::RejtettJelszoKezeles),
        "menuToolsSearchRed" => Some(Parancs::SzinKereses("red")),
        "menuToolsSearchOrange" => Some(Parancs::SzinKereses("orange")),
        "menuToolsSearchYellow" => Some(Parancs::SzinKereses("yellow")),
        "menuToolsSearchGreen" => Some(Parancs::SzinKereses("green")),
        "menuToolsSearchBlue" => Some(Parancs::SzinKereses("blue")),
        "menuToolsSearchPurple" => Some(Parancs::SzinKereses("purple")),
        "menuToolsSearchBlack" => Some(Parancs::SzinKereses("black")),
        "menuViewLibraryView" | "viewerMenuBackToLibrary" => Some(Parancs::VisszaAKonyvtarba),
        "contextMenuOpen" => Some(Parancs::MegjeloltKepMegnyitasa),
        "menuViewSlideshow" | "menuFolderSlideshow" => Some(Parancs::Diavetites),
        "menuFileAddFolder" | "menuToolsFolderManager" => Some(Parancs::Mappakezelo),
        "menuFileImportFrom" => Some(Parancs::Importalas),
        "menuFolderMove" => Some(Parancs::MappaAthelyezes(false)),
        "menuFolderSortByChanged" => Some(Parancs::LegutobbiValtoztatasok),
        "menuFolderEditDescription" => Some(Parancs::MappaTulajdonsag(false)),
        "folderMenuEditDescription" => Some(Parancs::MappaTulajdonsag(true)),
        "folderMenuMoveFolder" | "hierMenuMoveFolder" => Some(Parancs::MappaAthelyezes(true)),
        "menuToolsDedupManager" => Some(Parancs::DuplikatumKezeles),
        "menuViewProperties"
        | "menuPictureProperties"
        | "contextMenuProperties"
        | "viewerMenuProperties" => Some(Parancs::Tulajdonsagok(azonosito.starts_with("viewer"))),
        "menuToolsOptions" => Some(Parancs::Beallitasok),
        "menuCreateWallpaper" => Some(Parancs::Hatterkep),
        "menuCreatePoster" => Some(Parancs::Poszter),
        crate::idorend_felulet::MENUPONT => Some(Parancs::Idorend),
        "menuFileLocate" => Some(Parancs::LemezenKereses(Cel::Kepek)),
        "menuFileDelete" | "contextMenuDelete" | "viewerMenuDelete" => {
            Some(Parancs::LemezrolTorles)
        }
        "contextMenuLocate" => Some(Parancs::LemezenKereses(Cel::HelyiKepek)),
        "menuFolderLocate" => Some(Parancs::LemezenKereses(Cel::Mappa)),
        "folderMenuLocate" | "hierMenuLocateOnDisk" => {
            Some(Parancs::LemezenKereses(Cel::HelyiMappa))
        }
        "contextMenuOpenWithChoose" | "contextMenuOpenWithNative" => {
            Some(Parancs::TarsitasValaszto)
        }
        _ => MappanezetTetel::from_menu_azonosito(azonosito)
            .and(menusor::keres(azonosito))
            .map(|tetel| Parancs::Mappanezet(tetel.azonosito)),
    }
}

/// A menüsor tételének parancsa a mostani nézetben: albumban a törlés tétele kivesz az
/// albumból, ahogy a `Delete` billentyű is (PicasaPy `activateDeleteCommand`, #990).
fn menusor_parancsa(azonosito: &str, album: bool) -> Option<Parancs> {
    if album && matches!(azonosito, "menuFileDelete" | "viewerMenuDelete") {
        return Some(Parancs::AlbumbolKivetel);
    }
    tetel_parancsa(azonosito)
}

/// A Nézet ▸ Mappanézet tételének pipája és engedélye, ugyanabból az állapotból, amelyből a
/// bal oldalsáv nézetmenüje rajzol; más tételnél nincs.
fn mappanezet_allapota(azonosito: &str, nezet: &NezetMenuAllapot) -> Option<(bool, bool)> {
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
        _ => return None,
    })
}

/// A gyorsbillentyű parancsa: amelyiket menüpont is kiírja, az a menüpontét hívja.
pub fn billentyu_parancsa(kotes: &Kotes) -> Option<Parancs> {
    match kotes.parancsazonosito {
        ParancsAzonosito::LemezrolTorles => return Some(Parancs::LemezrolTorles),
        ParancsAzonosito::EltavolitasAlbumbol => return Some(Parancs::AlbumbolKivetel),
        ParancsAzonosito::EltavolitasEmberekAlbumbol => return None,
        ParancsAzonosito::Tulajdonsagok if kotes.hatokor == Hatokor::RacsEsNezo => {
            return Some(Parancs::Tulajdonsagok(true))
        }
        _ => {}
    }
    if let Some(azonosito) = kotes.menutetelek.first() {
        return tetel_parancsa(azonosito);
    }
    if let Some(parancs) = jelek::billentyu_parancsa(kotes.parancsazonosito) {
        return Some(Parancs::KepJel(parancs));
    }
    match kotes.parancsazonosito {
        ParancsAzonosito::VisszateresAKonyvtarba => Some(Parancs::VisszaAKonyvtarba),
        ParancsAzonosito::KijelolesMegtartasa => {
            Some(Parancs::Talca("trayMenuKeepSelection".to_owned()))
        }
        ParancsAzonosito::GorgetesAKonyvtarElejere => Some(Parancs::UgrasAKonyvtarElejere),
        ParancsAzonosito::GorgetesAzUtolsoMappahoz => Some(Parancs::UgrasAzUtolsoMappahoz),
        _ => None,
    }
}

fn torles_engedelyezett(album: bool, nezo: bool, kijeloles: bool) -> bool {
    !album && (nezo || kijeloles)
}

fn engedelyezett(parancs: &Parancs, allapot: &ProgramAllapot) -> bool {
    match parancs {
        // a rendezési tételeken a PicasaPy QML-jében sincs engedélyezési feltétel
        Parancs::Kilepes
        | Parancs::Gyujtemeny(_)
        | Parancs::Talca(_)
        | Parancs::MappaRendezes(..)
        | Parancs::LegutobbiValtoztatasok
        | Parancs::CsillagozottakKijelolese => true,
        // a helyi menü sosem szürke, a billentyű célképét a kötéstábla dönti el; vetítés alatt
        // a PicasaPy-ban csak a tükrözés billentyűje él
        Parancs::KepJel(p) => !allapot.diavetites_fut || matches!(p, CsoportosParancs::Tukrozes(_)),
        // a jobb kattintás kijelölése a következő ütemben érvényesül, ezért nem feltétel
        Parancs::AlbumHozzaadas(_) => !allapot.nezo_nyitva || allapot.nezo_van_celkep,
        Parancs::AlbumbolKivetel => {
            allapot.album_nezet && (!allapot.nezo_nyitva || allapot.nezo_van_celkep)
        }
        Parancs::FajlVagolap(azonosito) => fajl_vagolap::engedelyezett(azonosito, allapot),
        Parancs::Mappa(azonosito) => crate::mappa_muveletek::menu_muvelet(azonosito)
            .is_some_and(|(muvelet, cel)| allapot.mappa_menu.engedelyezett(muvelet, cel)),
        // a jobb kattintás kijelölése a következő ütemben érvényesül, ezért ott nem feltétel
        Parancs::UjMappaba(helyi) => {
            allapot.nezo_van_celkep && allapot.nezo_nyitva
                || (*helyi || allapot.van_kijeloles) && !allapot.nezo_nyitva
        }
        // A PicasaPy mappa nélkül is megnyitja a párbeszédet, majd mentéskor jelez hibát.
        Parancs::UjAlbum => true,
        // a PicasaPy `hasPhotoSelection` szabálya; videót a kezelő is szűr
        Parancs::MentesMasolat(_) if allapot.nezo_nyitva => !allapot.nezo_video,
        Parancs::MentesMasolat(_) => allapot.van_foto_kijeloles,
        Parancs::Mentes => allapot.van_mentendo,
        Parancs::Visszaallitas => allapot.van_visszaallithato,
        Parancs::Poszter if allapot.nezo_nyitva => false,
        // nézőben a látott kép a cél vagy a forrás, kijelölés nélkül is; diavetítés alatt tiltott
        Parancs::Atnevezes | Parancs::Exportalas | Parancs::Poszter => {
            !allapot.diavetites_fut && (allapot.nezo_nyitva || allapot.van_kijeloles)
        }
        Parancs::Mappakezelo => !allapot.nezo_nyitva,
        Parancs::Tulajdonsagok(_)
        | Parancs::IdobelyegBeallitas(_)
        | Parancs::DuplikatumKezeles
        | Parancs::Beallitasok
        | Parancs::PicasaAdatImport
        | Parancs::Importalas => true,
        // nézőben szürke, rácsban kijelölés kell, ahogy a PicasaPyban
        Parancs::Hatterkep => !allapot.nezo_nyitva && allapot.van_kijeloles,
        Parancs::MappaAthelyezes(true) => allapot.helyi_mappa_athelyezheto,
        Parancs::MappaAthelyezes(false) => allapot.aktiv_mappa_athelyezheto,
        Parancs::MappaTulajdonsag(false) => !allapot.album_nezet && allapot.mappak > 0,
        Parancs::MappaTulajdonsag(true) => !allapot.nezo_nyitva,
        Parancs::VisszaAKonyvtarba => allapot.nezo_nyitva,
        Parancs::OsszesKijelolese | Parancs::KijelolesMegforditasa => {
            !allapot.nezo_nyitva && allapot.aktiv_mappa_van_kep
        }
        Parancs::KijelolesTorlese => !allapot.nezo_nyitva && allapot.van_kijeloles,
        Parancs::UgrasAKonyvtarElejere | Parancs::UgrasAzUtolsoMappahoz => {
            !allapot.nezo_nyitva && allapot.mappak > 0
        }
        Parancs::Mappanezet(azonosito) => {
            mappanezet_allapota(azonosito, &allapot.nezet).is_some_and(|(_, elo)| elo)
        }
        Parancs::Belyegfelirat(_) | Parancs::RejtettKepek | Parancs::RejtettJelszoKezeles => true,
        Parancs::Diavetites => allapot.van_kep,
        Parancs::MegjeloltKepMegnyitasa
        | Parancs::Idorend
        | Parancs::TarsitasValaszto
        | Parancs::TarsitasProgram(_)
        | Parancs::LemezenKereses(Cel::HelyiMappa) => !allapot.nezo_nyitva,
        Parancs::LemezenKereses(Cel::Kepek) => allapot.nezo_nyitva || allapot.van_kijeloles,
        Parancs::LemezrolTorles => torles_engedelyezett(
            allapot.album_nezet,
            allapot.nezo_nyitva,
            allapot.van_kijeloles,
        ),
        // a jobb kattintás kijelölése a következő ütemben érvényesül, ezért nem feltétel
        Parancs::LemezenKereses(Cel::HelyiKepek) => !allapot.nezo_nyitva,
        // a PicasaPy `folderLocateEnabled` szabálya
        Parancs::LemezenKereses(Cel::Mappa) => !allapot.album_nezet && allapot.mappak > 0,
        // nézőben is kattintható, a billentyűje ott a kötéstábla szerint nem él
        Parancs::IndexkepMeret(_) | Parancs::SzinKereses(_) => true,
        // a visszavonás kijelöléstől független; a többi tétel nézőben a
        // nézett képre, könyvtárban a kijelölésre hat, paraméterpanelnél
        // és diavetítés alatt szürke
        Parancs::Csoportos(CsoportosParancs::Visszavonas) => {
            csoportos_szerkesztes_felulet::van_visszavonas()
        }
        Parancs::Csoportos(_) => {
            !allapot.diavetites_fut
                && !allapot.param_panel_nyitva
                && if allapot.nezo_nyitva {
                    allapot.nezo_van_celkep
                } else {
                    allapot.van_kijeloles
                }
        }
        // a célkép nézőben a nézett kép, különben a kijelölés (#943)
        Parancs::Effektus("menuEditCopyEffects") => {
            if allapot.nezo_nyitva {
                allapot.nezo_van_celkep
            } else {
                allapot.van_kijeloles
            }
        }
        Parancs::Effektus("menuEditPasteEffects") => {
            allapot.van_masolat
                && if allapot.nezo_nyitva {
                    allapot.nezo_van_celkep
                } else {
                    allapot.van_kijeloles
                }
        }
        Parancs::Effektus(_) => allapot.van_visszavonas,
        Parancs::SzovegMenu(parancs) => {
            szovegmenu_felulet::engedelyezett(
                *parancs,
                allapot.szoveg_kijelolve,
                allapot.szoveg_nem_ures,
                allapot.szoveg_beillesztheto,
                allapot.szoveg_visszavonhato,
            ) && !(allapot.szoveg_csak_olvashato && parancs.modosit())
        }
    }
}

/// Végrehajtható-e most a menüpont (a helyi menü szürkítéséhez).
pub fn elerheto(app: &AppWindow, azonosito: &str) -> bool {
    if azonosito == "viewerMenuDelete" {
        let allapot = ProgramAllapot::olvas(app);
        return allapot.album_nezet || torles_engedelyezett(false, true, true);
    }
    if azonosito == "contextMenuDelete" {
        return torles_engedelyezett(ProgramAllapot::olvas(app).album_nezet, true, true);
    }
    // saját gyűjteménynél a jelszó gyűjteményenkénti, ez még nincs meg: a Rejtett mappák
    // ablakát megnyitni félrevezető volna
    if azonosito == "collectionMenuPassword"
        && app
            .global::<HelyiMenuAllapot>()
            .get_mappa_gyujtemeny_fejlec()
    {
        return false;
    }
    if let Some(muvelet) = crate::gyujtemeny_lista::menu_muvelet(azonosito) {
        let helyi = app.global::<HelyiMenuAllapot>();
        return crate::gyujtemeny_lista::menu_engedelyezett(
            &muvelet,
            &helyi.get_mappa_kategoria(),
            helyi.get_mappa_gyujtemeny_fejlec(),
        );
    }
    tetel_parancsa(azonosito)
        .is_some_and(|parancs| engedelyezett(&parancs, &ProgramAllapot::olvas(app)))
}

pub(crate) fn vegrehajt(app: &AppWindow, parancs: Parancs, kilep: &dyn Fn()) {
    let allapot = ProgramAllapot::olvas(app);
    // a Ctrl+V a szürke menüpontnál is üzen: üres vágólapnál ez mondja meg, miért nincs mit
    let album_tetel =
        matches!(parancs, Parancs::MappaTulajdonsag(false)) && tulajdonsag_nyithato(app);
    let athelyezes = app.global::<AthelyezesAllapot>();
    let menu = app.global::<MenuAllapot>();
    if !engedelyezett(&parancs, &allapot) && !album_tetel
        && !fajl_vagolap::uzen_a_billentyu(&parancs, &allapot)
    {
        return;
    }
    match parancs {
        Parancs::Kilepes => kilep(),
        Parancs::Talca(azonosito) => crate::keptalca::felulet::menu_parancs(app, &azonosito),
        Parancs::FajlVagolap(azonosito) => fajl_vagolap::parancs(app, azonosito),
        // az ablak módját a megnyitás állítja be: nyitott párbeszédnél a kérés hatástalan
        Parancs::UjMappaba(_) => athelyezes.invoke_uj_mappa_kert(false),
        Parancs::UjAlbum => athelyezes.invoke_uj_mappa_kert(true),
        Parancs::LemezrolTorles => athelyezes.invoke_torles_kert(),
        Parancs::MentesMasolat(m) => menu.invoke_mentes_kerve(m),
        Parancs::Mentes => app.global::<MentesAllapot>().invoke_kerve(),
        Parancs::Visszaallitas => app.global::<MentesAllapot>().invoke_vissza_kerve(),
        Parancs::Atnevezes => athelyezes.invoke_atnevezes_kert(),
        Parancs::Exportalas => athelyezes.invoke_export_kert(),
        Parancs::VisszaAKonyvtarba => app.invoke_vissza(),
        Parancs::Gyujtemeny(azonosito) => app
            .global::<GyujtemenyAllapot>()
            .invoke_menu(azonosito.into()),
        Parancs::Mappa(azonosito) => app
            .global::<crate::felulet_generalt::MappaMuveletAllapot>()
            .invoke_menu(azonosito.into()),
        Parancs::OsszesKijelolese => app.invoke_minden_kijeloles(),
        Parancs::KijelolesTorlese => app.invoke_kijeloles_torles(),
        Parancs::KijelolesMegforditasa => app.invoke_kijeloles_megfordit(),
        // a rács görög; az oldalsáv sorszámos kattintása a fa gyökerét becsukná
        Parancs::UgrasAKonyvtarElejere => app.invoke_konyvtar_szele(false),
        Parancs::UgrasAzUtolsoMappahoz => app.invoke_konyvtar_szele(true),
        Parancs::Mappakezelo => app.invoke_mappakezelo_kerve(),
        Parancs::Tulajdonsagok(kapcsol) => crate::tulajdonsag_felulet::parancs(app, kapcsol),
        Parancs::IdobelyegBeallitas(panel_kepe) => {
            app.global::<crate::IdobelyegAllapot>()
                .invoke_nyitas_kerve(panel_kepe);
        }
        Parancs::DuplikatumKezeles => {
            app.global::<DuplikatumAllapot>().invoke_nyitas_kerve();
        }
        Parancs::Beallitasok => {
            // a tárolt érték nyitáskor töltődik be, az elfogadás nem írja felül (#874)
            let allapot = app.global::<BeallitasokAllapot>();
            allapot.set_egy_kattintas(app.get_nezo_egy_kattintas_kilepes());
            allapot.invoke_nyitas_kerve();
        }
        Parancs::Poszter => app.global::<crate::PoszterAllapot>().invoke_nyitas_kerve(),
        Parancs::Mappanezet(azonosito) => app.invoke_nezet_menu_valasztva(azonosito.into()),
        Parancs::LegutobbiValtoztatasok => {
            app.invoke_nezet_menu_valasztva("menuFolderSortByChanged".into())
        }
        Parancs::Belyegfelirat(azonosito) => app.invoke_nezet_menu_valasztva(azonosito.into()),
        Parancs::RejtettKepek => app.invoke_nezet_menu_valasztva("menuViewHidden".into()),
        Parancs::RejtettJelszoKezeles => {
            app.global::<RejtettJelszoAllapot>().invoke_kezeles_kerve();
        }
        Parancs::MegjeloltKepMegnyitasa => {
            app.invoke_kep_megnyitva(app.global::<HelyiMenuAllapot>().get_kep());
        }
        Parancs::Diavetites => app.global::<DiavetitesAllapot>().invoke_indits(),
        Parancs::Idorend => app.global::<IdorendAllapot>().invoke_kapcsol(),
        Parancs::PicasaAdatImport => app.invoke_picasa_import_requested(),
        Parancs::Importalas => app.global::<ImportalasAllapot>().invoke_nyitas_kerve(),
        Parancs::Hatterkep => app
            .global::<crate::felulet_generalt::HatterkepAllapot>()
            .invoke_kerve(),
        Parancs::MappaAthelyezes(helyi) => {
            let ut = if helyi {
                app.global::<HelyiMenuAllapot>().get_mappa_ut()
            } else {
                megnyitott_mappa(app)
                    .map(|ut| ut.to_string_lossy().into_owned().into())
                    .unwrap_or_default()
            };
            athelyezes.invoke_mappa_athelyezes_kert(ut);
        }
        Parancs::MappaTulajdonsag(helyi) => {
            // albumnézetben a menüsor tétele az album azonosítóját adja át (#1038)
            let ut = if helyi {
                app.global::<HelyiMenuAllapot>().get_mappa_ut()
            } else if !app.get_aktiv_album().is_empty() {
                app.get_aktiv_album()
            } else {
                megnyitott_mappa(app)
                    .map(|ut| ut.to_string_lossy().into_owned().into())
                    .unwrap_or_default()
            };
            athelyezes.invoke_mappa_tulajdonsag_kert(ut);
        }
        Parancs::IndexkepMeret(meret) => crate::indexkep_meret::valt(app, meret),
        Parancs::TarsitasValaszto => app.global::<TarsitasAllapot>().invoke_valaszto_kerve(),
        Parancs::TarsitasProgram(program) => {
            app.global::<TarsitasAllapot>()
                .invoke_program_kerve(program.into());
        }
        Parancs::LemezenKereses(cel) => menu.invoke_lemezen_kerve(cel.azonosito().into()),
        Parancs::Effektus(azonosito) => menu.invoke_effektus_kerve(azonosito.into()),
        Parancs::SzovegMenu(parancs) => szovegmenu_felulet::vegrehajt(app, parancs),
        Parancs::MappaRendezes(mod_ertek, helyi) => {
            crate::felulet::mappa_rendezes_felulet::indit(app, mod_ertek, helyi);
        }
        Parancs::Csoportos(parancs) | Parancs::KepJel(parancs) => app
            .global::<MenuAllapot>()
            .invoke_csoportos_kerve(parancs.azonosito().into()),
        Parancs::CsillagozottakKijelolese => app.invoke_fejlec_csillagozottak(),
        Parancs::AlbumHozzaadas(token) => crate::felulet::albumtagsag_felulet::hozzaad(app, &token),
        Parancs::AlbumbolKivetel => crate::felulet::albumtagsag_felulet::kivesz(app),
        Parancs::SzinKereses(szin) => {
            let keresosav = app.global::<KeresoAllapot>();
            let kereses = format!("color:{szin}");
            keresosav.set_szoveg(kereses.clone().into());
            keresosav.invoke_szoveg_valtozott(kereses.into());
        }
    }
}

fn billentyu_erkezett(app: &AppWindow, billentyu: &str, kilep: &dyn Fn()) {
    let menu = app.global::<MenuAllapot>();
    if let Some(betu) = billentyu.strip_prefix("Alt+") {
        // A PicasaPy főmenüsorában az Alt+betű a gyorsbetűs főmenüt nyitja, nyitott menünél
        // átvált rá; tételt nem vált ki (azt a sima betű teszi, lent).
        let betu = betu.to_lowercase();
        let album = !app.get_aktiv_album().is_empty();
        if let Some((index, _)) = menusor::fomenuk().iter().enumerate().find(|(_, tetel)| {
            // albumnézetben a főmenü címe Album, gyorsbetűje a (#1038)
            let felirat = if album && tetel.azonosito == "menuFolder" { "&Album" } else {
                tetel.magyar
            };
            gyorsbetu(felirat).is_some_and(|gyors| gyors == betu)
        }) {
            if let Ok(index) = i32::try_from(index) {
                menu.invoke_nyisd(index);
            }
            return;
        }
    }
    if menu.get_nyitott() >= 0 {
        if billentyu == "Esc" {
            menu.invoke_zarj();
        } else if billentyu.chars().count() == 1 {
            let betu = billentyu.to_lowercase();
            if let Ok(index) = usize::try_from(menu.get_nyitott()) {
                let album = !app.get_aktiv_album().is_empty();
                if let Some(tetel) = menusor::fomenuk().get(index).and_then(|fomenu| {
                    fomenu.gyerekek.iter().find(|tetel| {
                        let felirat = if album && tetel.azonosito == "menuFolderEditDescription" {
                            "&Albumleírás szerkesztése..."
                        } else { tetel.magyar };
                        gyorsbetu(felirat).as_deref() == Some(&betu)
                    })
                }) {
                    if let Some(parancs) = tetel_parancsa(tetel.azonosito) {
                        let allapot = ProgramAllapot::olvas(app);
                        if engedelyezett(&parancs, &allapot) || tetel.azonosito
                            == "menuFolderEditDescription" && tulajdonsag_nyithato(app) {
                            menu.invoke_valaszt(tetel.azonosito.into());
                        }
                    }
                }
            }
        }
        return;
    }
    let program = ProgramAllapot::olvas(app);
    let allapot = billentyu_allapot(&program);
    match gyorsbill::felold(billentyu, allapot).and_then(billentyu_parancsa) {
        Some(parancs) => vegrehajt(app, parancs, kilep),
        None if !program.nezo_nyitva && !program.van_kijeloles => jelek::cel_nelkul(app, billentyu),
        None => {}
    }
}

fn gyorsbetu(felirat: &str) -> Option<String> {
    let mut karakterek = felirat.chars().peekable();
    while let Some(karakter) = karakterek.next() {
        if karakter != '&' {
            continue;
        }
        if karakterek.peek() == Some(&'&') {
            karakterek.next();
            continue;
        }
        return karakterek.next().map(|betu| betu.to_lowercase().to_string());
    }
    None
}

/// A tulajdonságok tétele élő: albumban a Csillagozott kivételével,
/// különben megnyitott mappával, ahogy a PicasaPyban (#1038).
fn tulajdonsag_nyithato(app: &AppWindow) -> bool {
    let album = app.get_aktiv_album();
    if album.is_empty() { megnyitott_mappa(app).is_some() } else { album.as_str() != "]star" }
}

/// Albumnézetben a főmenü címe Album és a leírás tétele az albumé (#1038).
fn menuk_frissen(app: &AppWindow) -> (Vec<crate::MenuCim>, Vec<crate::MenuPanel>) {
    let allapot = ProgramAllapot::olvas(app);
    let (mut cimek, panelek) = menuk(&allapot);
    cimek.iter_mut().filter(|cim| allapot.album_nezet && cim.azonosito == "menuFolder")
        .for_each(|cim| cim.felirat = "Album".into());
    for panel in &panelek {
        for (index, tetel) in panel.tetelek.iter().enumerate() {
            if tetel.azonosito == "menuFolderEditDescription" {
                let felirat = if allapot.album_nezet {
                    crate::programnev::felirat("Albumleírás szerkesztése...")
                } else { tetel.felirat.to_string() };
                let tiltott = !tulajdonsag_nyithato(app);
                let uj = MenuTetel { felirat: felirat.into(), tiltott, ..tetel };
                panel.tetelek.set_row_data(index, uj);
            }
        }
    }
    (cimek, panelek)
}

fn paneleket_frissit(app: &AppWindow) {
    let (cimek, panelek) = menuk_frissen(app);
    let menu = app.global::<MenuAllapot>();
    menu.set_cimek(ModelRc::new(VecModel::from(cimek)));
    menu.set_panelek(ModelRc::new(VecModel::from(panelek)));
}

/// A vágólap háttérszálas eredménye után a nyitott menü engedélyeit frissíti. A sorok helyben
/// változnak: a modell cseréje nyitott menü rajzolása közben leállítaná a programot (#988).
pub(crate) fn frissits(app: &AppWindow) {
    let (cimek, ujak) = menuk_frissen(app);
    let menu = app.global::<MenuAllapot>();
    cimek.into_iter().enumerate()
        .for_each(|(index, cim)| menu.get_cimek().set_row_data(index, cim));
    let regiek = menu.get_panelek();
    for (regi, uj) in regiek.iter().zip(ujak) {
        sorokat_frissit(&regi.tetelek, &uj.tetelek);
        sorokat_frissit(&regi.meres_tetelek, &uj.meres_tetelek);
    }
}

fn sorokat_frissit(regiek: &ModelRc<crate::MenuTetel>, ujak: &ModelRc<crate::MenuTetel>) {
    for (index, (regi, uj)) in regiek.iter().zip(ujak.iter()).enumerate() {
        if regi.azonosito == uj.azonosito && regi != uj {
            regiek.set_row_data(index, uj);
        }
    }
}

/// A menüsor bekötése a főablakba; a Kilépés az eseményhurkot állítja le.
pub fn bekot(app: &AppWindow) {
    bekot_kilepessel(app, || {
        if let Err(hiba) = slint::quit_event_loop() {
            naplo(&format!("a kilépés nem sikerült: {hiba}"));
        }
    });
}

/// A `bekot` a Kilépés műveletével együtt (a teszt ide a saját számlálóját adja).
pub fn bekot_kilepessel(app: &AppWindow, kilep: impl Fn() + 'static) {
    let menu = app.global::<MenuAllapot>();
    let (cimek, panelek) = menuk_frissen(app);
    menu.set_cimek(ModelRc::new(VecModel::from(cimek)));
    menu.set_panelek(ModelRc::new(VecModel::from(panelek)));

    // lenyitás előtt a tiltás és a pipa a mostani állapothoz igazodik
    let gyenge = app.as_weak();
    menu.on_frissites(move || {
        let _ = gyenge.upgrade().map(|app| paneleket_frissit(&app));
    });
    let gyenge = app.as_weak();
    menu.on_rendszer_vagolap_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<AthelyezesAllapot>()
                .invoke_rendszer_vagolap_kerve();
        }
    });

    let kilep = Rc::new(kilep);
    let azonnal = Rc::clone(&kilep);
    app.global::<ImportalasAllapot>().on_foablak_kilepes(move || azonnal());
    // a Kilépés ugyanazt kérdezi, mint az ablak X gombja (#685 futó import, #955 A/A)
    let gyenge = app.as_weak();
    let kilep = Rc::new(move || {
        if !kilepest_visszatart(&gyenge) {
            kilep();
        }
    });
    let (gyenge, menubol) = (app.as_weak(), Rc::clone(&kilep));
    menu.on_valasztva(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        let album = !app.get_aktiv_album().is_empty();
        let parancs =
            menusor_parancsa(&azonosito, album).filter(|_| !jelek::nema_videon(&app, &azonosito));
        let Some(parancs) = parancs else { return };
        match jelek::nezo_forgatasa(&app, &azonosito) {
            Some(forgatas) if engedelyezett(&parancs, &ProgramAllapot::olvas(&app)) => app
                .global::<MenuAllapot>()
                .invoke_csoportos_kerve(forgatas.into()),
            Some(_) => {}
            None => vegrehajt(&app, parancs, menubol.as_ref()),
        }
    });

    let gyenge = app.as_weak();
    menu.on_billentyu(move |szoveg, ctrl, shift, alt, meta| {
        let Some(app) = gyenge.upgrade() else { return };
        if meta {
            return;
        }
        if let Some(billentyu) = billentyu_neve(&szoveg, ctrl, shift, alt) {
            billentyu_erkezett(&app, &billentyu, kilep.as_ref());
        }
    });

    crate::helyimenu_felulet::bekot(app);
    szovegmenu_felulet::bekot(app);
}

/// A megnevezett főmenü lenyitása (a képernyőkép-mód `--menu` kapcsolója): azonosítóval
/// (`menuView`) vagy a magyar feliratával (`Nézet`), a kis- és nagybetű nem számít.
pub fn nyisd(app: &AppWindow, nev: &str) -> Result<(), String> {
    let keresett = nev.to_lowercase();
    let sorszam = menusor::fomenuk()
        .iter()
        .position(|menu| {
            menu.azonosito.to_lowercase() == keresett
                || mnemonik_nelkul(menu.magyar).to_lowercase() == keresett
        })
        .ok_or_else(|| format!("nincs ilyen főmenü: {nev}"))?;
    let sorszam = i32::try_from(sorszam).map_err(|hiba| hiba.to_string())?;
    app.global::<MenuAllapot>().invoke_nyisd(sorszam);
    Ok(())
}

#[path = "menusor_billentyunev.rs"]
mod billentyunev;
pub use billentyunev::billentyu_neve;

#[cfg(test)]
#[path = "menusor_felulet_tesztek.rs"]
pub(crate) mod tesztek;
