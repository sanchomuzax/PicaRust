//! A menüsor bekötése a főablakba (#350): a `menusor.rs` modellből felépíti a felület
//! (`ui/menusor.slint`) paneljait, és a menüpontokat meg a `gyorsbill.rs` billentyűit ugyanarra
//! a parancsra vezeti.
//!
//! Ami mögött ma nincs funkció, az a menüben tiltott, a billentyűje pedig nem csinál semmit.
//! A képtárat módosító tételek többnyire még tiltottak. A helyi menük (`helyimenu_felulet.rs`,
//! #357) tételei ugyanezen a parancselosztón mennek.
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::rc::Rc;

use crate::felulet::importalas_felulet::bezarast_visszatart;
use crate::felulet_generalt::{BeallitasokAllapot, DuplikatumAllapot, ImportalasAllapot};
use crate::felulet_generalt::{KeresoAllapot, RejtettJelszoAllapot};
use crate::gyorsbill::{self, Felulet, Hatokor, Kotes, Nezettipus, ParancsAzonosito};
use crate::lemezen_megkeres_felulet::Cel;
use crate::mappalista_nezet::MenuTetel as MappanezetTetel;
use crate::menusor::{self, Fajta, Tetel};
use crate::szovegmenu_felulet::{self, SzovegParancs};
use crate::{
    naplo, AppWindow, AthelyezesAllapot, DiavetitesAllapot, GyujtemenyAllapot, HelyiMenuAllapot,
    IdorendAllapot, MentesAllapot, MenuAllapot, MenuCim, MenuPanel, MenuTetel, NezetMenuAllapot,
    SzovegMenuAllapot, TarsitasAllapot,
};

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
    /// Eszközök > Dátum és idő beállítása… (#912).
    IdobelyegBeallitas,
    /// Eszközök > Beállítások… (#874): a beállításablak az Általános füllel.
    Beallitasok,
}

/// A program állapotának az a része, amelytől a menü függ.
#[derive(Debug, Clone)]
struct ProgramAllapot {
    nezo_nyitva: bool,
    nezo_van_celkep: bool,
    mappak: usize,
    aktiv_mappa_van_kep: bool,
    van_kep: bool,
    van_kijeloles: bool,
    van_foto_kijeloles: bool,
    /// Van-e a Mentés céljai között el nem mentett szerkesztés (#872).
    van_mentendo: bool,
    /// Van-e a kijelölésben visszaállítható eredeti kép (#873).
    van_visszaallithato: bool,
    nezo_video: bool,
    tulajdonsag_nyitva: bool,
    diavetites_fut: bool,
    /// Saját album (vagy belső gyűjtemény) látszik a rácsban.
    album_nezet: bool,
    /// A bal oldalsáv nézetmenüjének pipái és engedélyei.
    nezet: NezetMenuAllapot,
    belyegfelirat_mod: String,
    rejtettek_latszanak: bool,
    /// A jobb kattintott szövegmező állapota a menü megnyitásakor.
    szoveg_kijelolve: bool,
    szoveg_nem_ures: bool,
    szoveg_beillesztheto: bool,
    szoveg_visszavonhato: bool,
    /// Csak olvasható mező: a módosító parancsai tiltottak (#874).
    szoveg_csak_olvashato: bool,
    /// A rács bélyegmérete a csúszka szerint.
    cella_meret: f32,
}

impl ProgramAllapot {
    fn olvas(app: &AppWindow) -> Self {
        let mappalista = app.get_mappak();
        let aktiv_mappa = usize::try_from(app.get_aktiv_mappa())
            .ok()
            .and_then(|index| mappalista.row_data(index))
            .or_else(|| mappalista.row_data(0));
        let nezo_nyitva = app.get_nezo_nyitva();
        let nezo_filmszalag = app.get_nezo_filmszalag();
        let nezo_van_celkep = (0..nezo_filmszalag.row_count()).any(|index| {
            nezo_filmszalag
                .row_data(index)
                .is_some_and(|cella| cella.aktualis)
        });
        let van_mappakep = (0..mappalista.row_count())
            .any(|index| mappalista.row_data(index).is_some_and(|mappa| mappa.db > 0));
        let szoveg = app.global::<SzovegMenuAllapot>();
        Self {
            nezo_nyitva,
            nezo_van_celkep,
            mappak: mappalista.row_count(),
            aktiv_mappa_van_kep: aktiv_mappa.as_ref().is_some_and(|mappa| mappa.db > 0),
            van_kep: nezo_nyitva || van_mappakep || !app.get_aktiv_album().is_empty(),
            van_kijeloles: app.get_van_kijeloles(),
            // a rács üteme a fotójelző frissítése nélkül is törölheti a kijelölést
            van_foto_kijeloles: app.get_van_kijeloles() && app.get_van_foto_kijeloles(),
            nezo_video: app.get_nezo_aktualis_video(),
            tulajdonsag_nyitva: app.global::<crate::TulajdonsagAllapot>().get_nyitva(),
            van_mentendo: app.global::<MentesAllapot>().get_van_menu_mentendo(),
            van_visszaallithato: app.global::<MentesAllapot>().get_van_visszaallithato(),
            diavetites_fut: app.global::<DiavetitesAllapot>().get_nyitva(),
            album_nezet: !app.get_aktiv_album().is_empty(),
            nezet: app.get_nezet_menu(),
            belyegfelirat_mod: app.get_belyegfelirat_mod().to_string(),
            rejtettek_latszanak: app
                .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
                .get_rejtettek_latszanak(),
            szoveg_kijelolve: szoveg.get_kijelolt(),
            szoveg_nem_ures: szoveg.get_nem_ures(),
            szoveg_beillesztheto: szoveg.get_beillesztheto(),
            szoveg_visszavonhato: szoveg.get_visszavonhato(),
            szoveg_csak_olvashato: szoveg.get_csak_olvashato(),
            cella_meret: app.get_cella_meret(),
        }
    }
}

/// A menüpont parancsa; amelyik mögött nincs funkció, annak nincs.
pub fn tetel_parancsa(azonosito: &str) -> Option<Parancs> {
    if crate::gyujtemeny_lista::menu_muvelet(azonosito).is_some() {
        return Some(Parancs::Gyujtemeny(azonosito.to_owned()));
    }
    if let Some(mod_ertek) = crate::belyegfelirat::menu_mod(azonosito) {
        return Some(Parancs::Belyegfelirat(mod_ertek));
    }
    if let Some(program) = crate::helyimenu_felulet::program_azonosito(azonosito) {
        return Some(Parancs::TarsitasProgram(program.to_owned()));
    }
    if let Some(parancs) = crate::szovegmenu_felulet::tetel_parancsa(azonosito) {
        return Some(Parancs::SzovegMenu(parancs));
    }
    if let Some(meret) = crate::indexkep_meret::menu_meret(azonosito) {
        return Some(Parancs::IndexkepMeret(meret));
    }
    match azonosito {
        "select-all" | "folderMenuSelectAll" => Some(Parancs::OsszesKijelolese),
        "c-lear-selection" | "folderMenuClearSelection" => Some(Parancs::KijelolesTorlese),
        "menuEditInvertSelection" | "folderMenuInvertSelection" => {
            Some(Parancs::KijelolesMegforditasa)
        }
        "menuFileExit" => Some(Parancs::Kilepes),
        "menuFileMoveToNewFolder" => Some(Parancs::UjMappaba(false)),
        "menuFileNewAlbum" => Some(Parancs::UjAlbum),
        "menuFileSave" => Some(Parancs::Mentes),
        "menuFileRevert" | "contextMenuRevert" | "viewerMenuRevert" => Some(Parancs::Visszaallitas),
        "menuFileSaveAs" => Some(Parancs::MentesMasolat(true)),
        "menuFileSaveCopy" => Some(Parancs::MentesMasolat(false)),
        "menuFileRename" | "menuBatchRename" => Some(Parancs::Atnevezes),
        "menuFileExport" => Some(Parancs::Exportalas),
        "menuToolsAdjustTimestamp" => Some(Parancs::IdobelyegBeallitas),
        "contextMenuMove" => Some(Parancs::UjMappaba(true)),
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
        "menuToolsDedupManager" => Some(Parancs::DuplikatumKezeles),
        "menuViewProperties"
        | "menuPictureProperties"
        | "contextMenuProperties"
        | "viewerMenuProperties" => Some(Parancs::Tulajdonsagok(azonosito.starts_with("viewer"))),
        "menuToolsOptions" => Some(Parancs::Beallitasok),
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
        ParancsAzonosito::EltavolitasAlbumbol | ParancsAzonosito::EltavolitasEmberekAlbumbol => {
            return None
        }
        ParancsAzonosito::Tulajdonsagok if kotes.hatokor == Hatokor::RacsEsNezo => {
            return Some(Parancs::Tulajdonsagok(true))
        }
        _ => {}
    }
    if let Some(azonosito) = kotes.menutetelek.first() {
        return tetel_parancsa(azonosito);
    }
    match kotes.parancsazonosito {
        ParancsAzonosito::VisszateresAKonyvtarba => Some(Parancs::VisszaAKonyvtarba),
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
        Parancs::Kilepes | Parancs::Gyujtemeny(_) => true,
        // a jobb kattintás kijelölése a következő ütemben érvényesül, ezért ott nem feltétel
        Parancs::UjMappaba(helyi) => {
            if allapot.nezo_nyitva {
                allapot.nezo_van_celkep
            } else {
                *helyi || allapot.van_kijeloles
            }
        }
        // A PicasaPy mappa nélkül is megnyitja a párbeszédet, majd mentéskor jelez hibát.
        Parancs::UjAlbum => true,
        // a PicasaPy `hasPhotoSelection` szabálya; videót a kezelő is szűr
        Parancs::MentesMasolat(_) if allapot.nezo_nyitva => !allapot.nezo_video,
        Parancs::MentesMasolat(_) => allapot.van_foto_kijeloles,
        Parancs::Mentes => allapot.van_mentendo,
        Parancs::Visszaallitas => allapot.van_visszaallithato,
        // nézőben a látott kép a cél, kijelölés nélkül is; diavetítés alatt tiltott
        Parancs::Atnevezes => {
            !allapot.diavetites_fut && (allapot.nezo_nyitva || allapot.van_kijeloles)
        }
        // nézőben a látott kép a forrás; a rácsban kijelölés nélkül tiltott; diavetítés alatt is
        Parancs::Exportalas => {
            !allapot.diavetites_fut && (allapot.nezo_nyitva || allapot.van_kijeloles)
        }
        Parancs::Mappakezelo => !allapot.nezo_nyitva,
        Parancs::Tulajdonsagok(_)
        | Parancs::IdobelyegBeallitas
        | Parancs::DuplikatumKezeles
        | Parancs::Beallitasok
        | Parancs::PicasaAdatImport
        | Parancs::Importalas => true,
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
    if matches!(azonosito, "contextMenuDelete" | "viewerMenuDelete") {
        let allapot = ProgramAllapot::olvas(app);
        return torles_engedelyezett(allapot.album_nezet, true, true);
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

/// A Mappanézet pipái a bal oldalsáv állapotát követik, a két méretétel pipája a rács tényleges
/// méretét. A többi a mai működést írja le: a program a kis képeket is mutatva, magyarul fut, és
/// ezen még nem lehet változtatni.
fn pipalt(azonosito: &str, allapot: &ProgramAllapot) -> bool {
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
fn panelt_epit(tetelek: &[Tetel], allapot: &ProgramAllapot, panelek: &mut Vec<MenuPanel>) -> i32 {
    let sorok: Vec<MenuTetel> = tetelek
        .iter()
        .filter(|tetel| lathato(tetel))
        .map(|tetel| menusor_eleme(tetel, allapot, panelek))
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
        Fajta::Almenu => panelt_epit(tetel.gyerekek, allapot, panelek),
        _ => -1,
    };
    let elvalaszto = tetel.fajta == Fajta::Elvalaszto;
    let mukodik =
        tetel_parancsa(tetel.azonosito).is_some_and(|parancs| engedelyezett(&parancs, allapot));
    MenuTetel {
        azonosito: tetel.azonosito.into(),
        felirat: mnemonik_nelkul(&crate::programnev::felirat(
            if tetel.azonosito == "menuFileDelete" && allapot.album_nezet {
                "Eltávolítás az albumból"
            } else {
                tetel.magyar
            },
        ))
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
fn menuk(allapot: &ProgramAllapot) -> (Vec<MenuCim>, Vec<MenuPanel>) {
    let mut panelek = Vec::new();
    let cimek = menusor::fomenuk()
        .iter()
        .map(|menu| MenuCim {
            azonosito: menu.azonosito.into(),
            felirat: mnemonik_nelkul(&crate::programnev::felirat(menu.magyar)).into(),
            panel: panelt_epit(menu.gyerekek, allapot, &mut panelek),
        })
        .collect();
    (cimek, panelek)
}

fn billentyunev(karakter: char) -> Option<String> {
    const NEVESEK: &[(Key, &str)] = &[
        (Key::Escape, "Esc"),
        (Key::Return, "Enter"),
        (Key::Delete, "Delete"),
        (Key::Home, "Home"),
        (Key::End, "End"),
        (Key::LeftArrow, "Left"),
        (Key::RightArrow, "Right"),
        (Key::Tab, "Tab"),
        // a Shift+Tab külön karakterként érkezik
        (Key::Backtab, "Tab"),
        (Key::F1, "F1"),
        (Key::F2, "F2"),
        (Key::F3, "F3"),
        (Key::F4, "F4"),
        (Key::F5, "F5"),
        (Key::F6, "F6"),
        (Key::F7, "F7"),
        (Key::F8, "F8"),
        (Key::F9, "F9"),
        (Key::F10, "F10"),
        (Key::F11, "F11"),
        (Key::F12, "F12"),
    ];
    if let Some((_, nev)) = NEVESEK.iter().find(|(k, _)| char::from(*k) == karakter) {
        return Some((*nev).to_string());
    }
    karakter
        .is_ascii_alphanumeric()
        .then(|| karakter.to_ascii_uppercase().to_string())
}

/// A Slint billentyűeseményéből a kötéstábla billentyűneve, például `Ctrl+Shift+O`.
pub fn billentyu_neve(szoveg: &str, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
    // az AltGr Ctrl+Alt-ként érkezik: karaktert ír, nem parancs
    if ctrl && alt {
        return None;
    }
    let mut karakterek = szoveg.chars();
    let (Some(karakter), None) = (karakterek.next(), karakterek.next()) else {
        return None;
    };
    let elotag: String = [(ctrl, "Ctrl+"), (alt, "Alt+"), (shift, "Shift+")]
        .into_iter()
        .filter_map(|(lenyomva, nev)| lenyomva.then_some(nev))
        .collect();
    billentyunev(karakter).map(|nev| elotag + &nev)
}

/// A billentyű feloldásához a program mostani állapota. A keresőmező a saját billentyűit maga
/// kapja, ezért ide szövegmező fókusza nélkül érkezik esemény (a `kereses_aktiv` csak a mező
/// fókuszában számítana). Ami még nincs a programban (projektlap, képtálca), az nem aktív.
fn billentyu_allapot(allapot: &ProgramAllapot) -> gyorsbill::Allapot {
    gyorsbill::Allapot {
        felulet: if allapot.nezo_nyitva {
            Felulet::Nezo
        } else {
            Felulet::Racs
        },
        nezettipus: if allapot.album_nezet {
            Nezettipus::Album
        } else {
            Nezettipus::Mappa
        },
        szovegmezo_fokuszban: false,
        keresomezo_fokuszban: false,
        kereses_aktiv: false,
        diavetites_fut: allapot.diavetites_fut,
        aktiv_konyvtari_mappa: true,
        van_nyitott_projektlap: false,
        aktualis_mappa_utvonala_nem_ures: allapot.mappak > 0,
        // a kötések csak azt nézik, van-e kijelölés
        kijelolt_sorok: usize::from(allapot.van_kijeloles),
        aktualis_nezet_ures: !allapot.aktiv_mappa_van_kep,
        nezoben_aktualis_kep: allapot.nezo_nyitva,
        megnyitott_sajat_album_ures: false,
        mentetlen_szerkesztes_a_celban: allapot.van_mentendo,
        beillesztes_engedelyezett: false,
        talcaban_van_kijeloles: false,
    }
}

pub(crate) fn vegrehajt(app: &AppWindow, parancs: Parancs, kilep: &dyn Fn()) {
    let allapot = ProgramAllapot::olvas(app);
    if !engedelyezett(&parancs, &allapot) {
        return;
    }
    match parancs {
        Parancs::Kilepes => kilep(),
        // az ablak módját a megnyitás állítja be: nyitott párbeszédnél a kérés hatástalan
        Parancs::UjMappaba(_) => app
            .global::<AthelyezesAllapot>()
            .invoke_uj_mappa_kert(false),
        Parancs::UjAlbum => app.global::<AthelyezesAllapot>().invoke_uj_mappa_kert(true),
        Parancs::LemezrolTorles => app.global::<AthelyezesAllapot>().invoke_torles_kert(),
        Parancs::MentesMasolat(m) => app.global::<MenuAllapot>().invoke_mentes_kerve(m),
        Parancs::Mentes => app.global::<MentesAllapot>().invoke_kerve(),
        Parancs::Visszaallitas => app.global::<MentesAllapot>().invoke_vissza_kerve(),
        Parancs::Atnevezes => app.global::<AthelyezesAllapot>().invoke_atnevezes_kert(),
        Parancs::Exportalas => app.global::<AthelyezesAllapot>().invoke_export_kert(),
        Parancs::VisszaAKonyvtarba => app.invoke_vissza(),
        Parancs::Gyujtemeny(azonosito) => app
            .global::<GyujtemenyAllapot>()
            .invoke_menu(azonosito.into()),
        Parancs::OsszesKijelolese => app.invoke_minden_kijeloles(),
        Parancs::KijelolesTorlese => app.invoke_kijeloles_torles(),
        Parancs::KijelolesMegforditasa => app.invoke_kijeloles_megfordit(),
        // a rács görög; az oldalsáv sorszámos kattintása a fa gyökerét becsukná
        Parancs::UgrasAKonyvtarElejere => app.invoke_konyvtar_szele(false),
        Parancs::UgrasAzUtolsoMappahoz => app.invoke_konyvtar_szele(true),
        Parancs::Mappakezelo => app.invoke_mappakezelo_kerve(),
        Parancs::Tulajdonsagok(kapcsol) => crate::tulajdonsag_felulet::parancs(app, kapcsol),
        Parancs::IdobelyegBeallitas => {
            app.global::<crate::IdobelyegAllapot>()
                .invoke_nyitas_kerve();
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
        Parancs::Mappanezet(azonosito) => app.invoke_nezet_menu_valasztva(azonosito.into()),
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
        Parancs::IndexkepMeret(meret) => crate::indexkep_meret::valt(app, meret),
        Parancs::TarsitasValaszto => app.global::<TarsitasAllapot>().invoke_valaszto_kerve(),
        Parancs::TarsitasProgram(program) => {
            app.global::<TarsitasAllapot>()
                .invoke_program_kerve(program.into());
        }
        Parancs::LemezenKereses(cel) => {
            app.global::<MenuAllapot>()
                .invoke_lemezen_kerve(cel.azonosito().into());
        }
        Parancs::SzovegMenu(parancs) => szovegmenu_felulet::vegrehajt(app, parancs),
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
        if let Some((index, _)) = menusor::fomenuk()
            .iter()
            .enumerate()
            .find(|(_, tetel)| gyorsbetu(tetel.magyar).is_some_and(|gyors| gyors == betu))
        {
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
                if let Some(tetel) = menusor::fomenuk().get(index).and_then(|fomenu| {
                    fomenu
                        .gyerekek
                        .iter()
                        .find(|tetel| gyorsbetu(tetel.magyar).as_deref() == Some(&betu))
                }) {
                    if let Some(parancs) = tetel_parancsa(tetel.azonosito) {
                        let allapot = ProgramAllapot::olvas(app);
                        if engedelyezett(&parancs, &allapot) {
                            menu.invoke_valaszt(tetel.azonosito.into());
                        }
                    }
                }
            }
        }
        return;
    }
    let allapot = billentyu_allapot(&ProgramAllapot::olvas(app));
    if let Some(parancs) = gyorsbill::felold(billentyu, allapot).and_then(billentyu_parancsa) {
        vegrehajt(app, parancs, kilep);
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
        return karakterek
            .next()
            .map(|betu| betu.to_lowercase().to_string());
    }
    None
}

fn paneleket_frissit(app: &AppWindow) {
    let (_, panelek) = menuk(&ProgramAllapot::olvas(app));
    app.global::<MenuAllapot>()
        .set_panelek(ModelRc::new(VecModel::from(panelek)));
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
    let (cimek, panelek) = menuk(&ProgramAllapot::olvas(app));
    menu.set_cimek(ModelRc::new(VecModel::from(cimek)));
    menu.set_panelek(ModelRc::new(VecModel::from(panelek)));

    // lenyitás előtt a tiltás és a pipa a mostani állapothoz igazodik
    let gyenge = app.as_weak();
    menu.on_frissites(move || {
        if let Some(app) = gyenge.upgrade() {
            paneleket_frissit(&app);
        }
    });

    let kilep = Rc::new(kilep);
    let azonnal = Rc::clone(&kilep);
    app.global::<ImportalasAllapot>()
        .on_foablak_kilepes(move || azonnal());
    // futó import alatt a Kilépés is a bezárási kérdést teszi fel, mint az ablak X gombja (#685)
    let gyenge = app.as_weak();
    let kilep = Rc::new(move || {
        if !bezarast_visszatart(&gyenge) {
            kilep();
        }
    });
    let (gyenge, menubol) = (app.as_weak(), Rc::clone(&kilep));
    menu.on_valasztva(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        if let Some(parancs) = tetel_parancsa(&azonosito) {
            vegrehajt(&app, parancs, menubol.as_ref());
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

#[cfg(test)]
#[path = "menusor_felulet_tesztek.rs"]
mod tesztek;
