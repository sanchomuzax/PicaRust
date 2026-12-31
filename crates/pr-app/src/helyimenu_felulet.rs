//! A helyi menük bekötése (#357): a rács bélyegképén a kép menüje, a bal oldalsáv mappáján a
//! mappáé, az albumsoron az albumé (#971). A tételeket a `helyimenu.rs` modell adja. A menü
//! a menüsor lenyíló paneljén és állapotán rajzol (`ui/menusor.slint`), a választás a menüsor
//! parancselosztóján megy (`menusor_felulet`); itt csak a tételek felépítése és a megnyitás
//! van.
//!
//! Ami mögött ma nincs funkció, az szürke; a képtárba író tételek mind ilyenek.

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};

use crate::helyimenu::{self, Fajta, Tetel};
use crate::megnyitas_ezzel::Program;
use crate::menusor_felulet::{elerheto, menu_sugo, mnemonik_nelkul};
use crate::szovegmenu_felulet;
use crate::{
    gyujtemeny_lista, AppWindow, GyujtemenyAllapot, HelyiMenuAllapot, MenuAllapot, MenuPanel,
    MenuTetel, TarsitasAllapot, TulajdonsagAllapot,
};

#[path = "helyimenu_kulso_mappa.rs"]
mod kulso_mappa;
pub(crate) use kulso_mappa::{kulso_menu_kattintas_tortent, utem};

const KEP_MENU: &str = "photoContextMenu";
const NEZO_MENU: &str = "viewerContextMenu";
const MAPPA_MENU: &str = "folderContextMenu";
const GYUJTEMENY_MENU: &str = "collectionContextMenu";
/// A fanézet köztes, saját kép nélküli mappájának menüje (PicasaPy `hierFolderContextMenu`).
const KOZTES_MAPPA_MENU: &str = "hierFolderContextMenu";
const KEP_MENU_JEL: i32 = 1000;
const MAPPA_MENU_JEL: i32 = 1001;
const SZOVEG_MENU_JEL: i32 = 1002;
const GYUJTEMENY_MENU_JEL: i32 = 1003;
const NEZO_MENU_JEL: i32 = 1004;
/// A Tulajdonságok panel menüje (PicasaPy `propertiesPanelContextMenu`, #972).
const PANEL_MENU: &str = "propertiesPanelContextMenu";
const PANEL_MENU_JEL: i32 = 1005;
/// Az albumsor és a Legutóbb frissítve sor menüje (PicasaPy `AlbumContextMenu` és
/// `RecentlyUpdatedContextMenu`, #971).
const ALBUM_MENU: &str = "albumContextMenu";
const FRISS_MENU: &str = "recentlyUpdatedContextMenu";
const ALBUM_MENU_JEL: i32 = 1006;
const FRISS_MENU_JEL: i32 = 1007;
/// A különleges albumok tokenjei az albumlistában (`albumlista.rs`).
const FRISS_TOKEN: &str = "]updated";
const CSILLAG_TOKEN: &str = "]star";
/// A panel menüjének két feltétele a táblában; a jobb kattintott sor fajtája dönti el.
const PANEL_KULCSSZAVAK: &str = "panel.currentContextType === \"keywords\"";
const PANEL_DATUM: &str = "panel.currentContextType === \"date\"";
/// A rács és a néző menüjének alapértelmezett, félkövér tétele.
const FELKOVER_TETELEK: [&str; 3] = [
    "contextMenuOpen",
    "viewerMenuBackToLibrary",
    "trayMenuViewAndEdit",
];
/// A mentés vizsgálata szerint élő tételek: a Mentés és a Visszaállítás engedélye a háttérben
/// futó próba válasza után is frissül a nyitott helyi menüben (#1000).
const MENTES_TETELEK: [&str; 4] = [
    "contextMenuSave",
    "contextMenuRevert",
    "viewerMenuSave",
    "viewerMenuRevert",
];

/// A képernyőkép-mód megnyitási pontjai: a rács első bélyegképének közepe, illetve az oldalsáv
/// második mappasoráé. Az utóbbi y értéke a Mappák fejléc tetejétől mért, mert fölötte az
/// Albumok szakasz magassága változó.
const KEP_MINTAHELY: (f32, f32) = (310.0, 291.0);
const MAPPA_MINTAHELY: (f32, f32) = (60.0, 55.0);

/// Csak egyetlen kijelölt képnél igaz.
const EGY_KEP: &str = "menu.kijeloltKepekSzama === 1";

/// A modell feltételei közül a keresés-almenü tagadása; a tényleges érték a megőrzött
/// eredeti háttérbeli próbája adja (`eredeti_allapot`, #1000), a felület szála lemezt
/// nem olvas.
pub(crate) const IGAZ_FELTETELEK: &[&str] = &["!menu._keresesAlmenu"];

/// A legutóbb megnyitott helyi menü adatai: a menü neve, a kijelölt képek száma,
/// a helye, párbeszédben nyílt-e, és a panel fajtája.
type UtolsoMenu = (String, i32, f32, f32, bool, &'static str);

thread_local! {
    /// Van-e a nyitott kép- vagy nézőmenü célképének megőrzött eredetije.
    static VAN_EREDETI: Cell<bool> = const { Cell::new(false) };
    /// A legutóbb megnyitott helyi menü adatai az eredeti-próba utáni építéshez.
    static UTOLSO_MENU: RefCell<Option<UtolsoMenu>> = const { RefCell::new(None) };
    /// Igaz, amíg az eredeti-próba válasza építi a nyitott menüt.
    static UJRAEPITES: Cell<bool> = const { Cell::new(false) };
}

/// A háttérben mért eredeti-állapot átvétele: ha a nyitott kép- vagy nézőmenü alakja
/// emiatt változik (lapos Keresés helyett Keresés almenü, vagy fordítva), a menü
/// épül, mint a PicasaPy megnyitáskori próbája után.
pub(crate) fn eredeti_allapot(app: &AppWindow, van: bool) {
    if VAN_EREDETI.with(|allapot| allapot.replace(van)) == van {
        return;
    }
    let allapot = app.global::<MenuAllapot>();
    if allapot.get_nyitott() != app.global::<HelyiMenuAllapot>().get_jel() {
        return;
    }
    let utolso = UTOLSO_MENU.with(|utolso| utolso.borrow().clone());
    if let Some((menu, kijelolt_db, x, y, parbeszed, panel_fajta)) = utolso {
        if matches!(menu.as_str(), KEP_MENU | NEZO_MENU) {
            let nyitott_almenu = |panel: i32| {
                (panel >= 0).then(|| {
                    allapot
                        .get_panelek()
                        .iter()
                        .flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
                        .find(|tetel| tetel.almenu == panel)
                        .map(|tetel| tetel.azonosito.to_string())
                })
            };
            let nyitottak = [
                (allapot.get_al1(), allapot.get_al1_hely(), true),
                (allapot.get_al2(), allapot.get_al2_hely(), false),
            ]
            .map(|(panel, hely, elso)| (nyitott_almenu(panel), hely, elso));
            let helyi = app.global::<HelyiMenuAllapot>();
            let program_panel = usize::try_from(helyi.get_tarsitas_panel())
                .ok()
                .and_then(|panel| allapot.get_panelek().iter().nth(panel))
                .map(|panel| {
                    (
                        panel.tetelek.iter().collect::<Vec<_>>(),
                        panel.meres_tetelek.iter().collect::<Vec<_>>(),
                    )
                });
            UJRAEPITES.with(|ujraepites| ujraepites.set(true));
            nyisd(app, &menu, kijelolt_db, (x, y), parbeszed, panel_fajta);
            UJRAEPITES.with(|ujraepites| ujraepites.set(false));
            if let (Some((tetelek, meres)), Ok(panel)) =
                (program_panel, usize::try_from(helyi.get_tarsitas_panel()))
            {
                let mut panelek: Vec<MenuPanel> = allapot.get_panelek().iter().collect();
                if panel < panelek.len() && tetelek.len() > 1 {
                    panelek[panel] = MenuPanel {
                        tetelek: ModelRc::new(VecModel::from(tetelek)),
                        meres_tetelek: ModelRc::new(VecModel::from(meres)),
                    };
                    allapot.set_panelek(ModelRc::new(VecModel::from(panelek)));
                }
            }
            let vissza = |azonosito: Option<Option<String>>| {
                azonosito.flatten().and_then(|azonosito| {
                    allapot
                        .get_panelek()
                        .iter()
                        .flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
                        .find(|tetel| tetel.azonosito.as_str() == azonosito)
                        .map(|tetel| tetel.almenu)
                        .filter(|panel| *panel >= 0)
                })
            };
            for (azonosito, hely, elso) in nyitottak {
                if let Some(panel) = vissza(azonosito) {
                    if elso {
                        allapot.set_al1(panel);
                        allapot.set_al1_hely(hely);
                    } else {
                        allapot.set_al2(panel);
                        allapot.set_al2_hely(hely);
                    }
                }
            }
        }
    }
}

/// A Társítás feltételei: a natív tétel és a képhez társított programok. A natív tétel
/// (`menu.nativeOpenWith`) a PicasaPy Windowsos menüje; a PicaRust ott is almenüt ad (#395), ezért
/// a natív tétel soha, az almenü mindig látszik.
const NEM_NATIV: &str = "!menu.nativeOpenWith";
const NATIV: &str = "menu.nativeOpenWith";
const VAN_PROGRAM: &str = "menu.openWithApps.length > 0";
#[cfg(test)]
pub(crate) const TARSITAS_FELTETELEK: &[&str] = &[NEM_NATIV, NATIV, VAN_PROGRAM];

/// A Társítás almenü, benne a programok helyét jelölő tétel, és a programtételek azonosítója.
const TARSITAS_ALMENU: &str = "contextMenuOpenWithMenu";
const PROGRAMOK_HELYE: &str = "contextMenuOpenWithInstantiator";
const PROGRAM_TETEL: &str = "contextMenuOpenWithApp";
/// Az „Áthelyezés gyűjteménybe” almenü saját gyűjteményeinek helye (#904).
const GYUJTEMENYEK_HELYE: &str = "folderContextMenuMoveToCollectionRepeater";
/// A tálca „Albumhoz adás” menüje saját albumainak helye (#967).
const TALCA_ALBUMOK_HELYE: &str = "trayAddToAlbumItem-csoport";
const ALBUMOK_HELYE: &str = "contextMenuAddToAlbumRepeater";
const NEZO_ALBUMOK_HELYE: &str = "viewerMenuAddToAlbumItem-csoport";
pub(crate) const ALBUMOK_FELTETEL: &str = "menu.albums.length > 0";
pub(crate) const ALBUM_TETEL: &str = "contextMenuAddToAlbumItem_";
pub(crate) const NEZO_ALBUM_TETEL: &str = "viewerMenuAddToAlbumItem_";
/// A programtétel azonosítójában a program; a tétel mintájánál (`contextMenuOpenWithApp`) üres.
pub fn program_azonosito(tetel: &str) -> Option<&str> {
    let maradek = tetel.strip_prefix(PROGRAM_TETEL)?;
    if maradek.is_empty() {
        Some(maradek)
    } else {
        maradek.strip_prefix('_')
    }
}

/// Amitől a helyi menü tételei függenek.
#[derive(Clone, Copy)]
struct Korulmeny<'a> {
    kijelolt_db: i32,
    album_nezet: bool,
    /// A Tulajdonságok panel jobb kattintott sorának fajtája: a kulcsszavak, a dátum vagy üres.
    panel_fajta: &'static str,
    /// A Keresés almenü látszik a lapos tétel helyett (megőrzött eredeti, #1000).
    kereses_almenu: bool,
    album_db: usize,
    /// A jobb kattintott képhez társított programok.
    programok: &'a [Program],
}

/// Csak mappanézetben (`aktiv_album` üres, van mappa, nincs Emberek-nézet) igaz feltételek.
pub(crate) const MAPPA_FELTETELEK: &[&str] = &[
    "menu.currentFolder !== \"\" && menu.currentAlbumToken === \"\" && menu.personName === \"\"",
    "menu.currentAlbumToken === \"\" && menu.personName === \"\"",
];

/// Csak album-nézetben (`aktiv_album` nem üres) igaz feltételek.
pub(crate) const ALBUM_FELTETELEK: &[&str] = &[
    "menu.currentAlbumToken !== \"\"",
    "menu.currentAlbumToken !== \"\" || menu.personName !== \"\"",
];

fn felirat(tetel: &Tetel) -> String {
    mnemonik_nelkul(&crate::programnev::felirat(tetel.magyar))
}

/// A tétel felirata a mostani helyzetben: a rejtett mappán az elrejtés megjelenítés
/// (`menu.folderHidden`), albumban a néző törlése az albumból kivétel (`menu.removesFromAlbum`).
fn mostani_felirat(app: &AppWindow, tetel: &Tetel) -> String {
    let valtozat_el = match tetel.azonosito {
        "folderMenuHideFolder" => gyujtemeny_lista::rejtett_besorolas(
            &app.global::<HelyiMenuAllapot>().get_mappa_kategoria(),
        ),
        "contextMenuHide" => kep_rejtett(app, app.global::<HelyiMenuAllapot>().get_kattintott()),
        "viewerMenuHide" => {
            let filmszalag = app.get_nezo_filmszalag();
            (0..filmszalag.row_count()).find_map(|sor| {
                filmszalag
                    .row_data(sor)
                    .filter(|cella| cella.aktualis)
                    .map(|cella| kep_rejtett(app, cella.id))
            }).unwrap_or(false)
        }
        "viewerMenuDelete" => !app.get_aktiv_album().is_empty(),
        _ => false,
    };
    match (valtozat_el, tetel.valtozatok.first()) {
        (true, Some(valtozat)) => mnemonik_nelkul(&crate::programnev::felirat(valtozat.magyar)),
        _ => felirat(tetel),
    }
}

/// A már felépített rácsmodellből olvassa ki a kép saját rejtett jelzőjét.
fn kep_rejtett(app: &AppWindow, id: i32) -> bool {
    let Ok(id) = usize::try_from(id) else {
        return false;
    };
    let sorok = app.get_sorok();
    for sor in 0..sorok.row_count() {
        let Some(sor) = sorok.row_data(sor) else {
            continue;
        };
        for index in 0..sor.cellak.row_count() {
            if sor.cellak.row_data(index).is_some_and(|cella| {
                usize::try_from(cella.id).ok() == Some(id) && cella.rejtett
            }) {
                return true;
            }
        }
    }
    false
}

/// A futásidőben épülő csoportok a helyükre kerülnek.
fn lathato(tetel: &Tetel, k: Korulmeny<'_>) -> bool {
    if tetel.fajta == Fajta::Dinamikus {
        return false;
    }
    match tetel.feltetel {
        "" => true,
        "menu._keresesAlmenu" => k.kereses_almenu,
        "!menu._keresesAlmenu" => !k.kereses_almenu,
        EGY_KEP => k.kijelolt_db == 1,
        PANEL_KULCSSZAVAK => k.panel_fajta == "kulcsszavak",
        PANEL_DATUM => k.panel_fajta == "datum",
        NEM_NATIV => true,
        NATIV => false,
        VAN_PROGRAM => !k.programok.is_empty(),
        ALBUMOK_FELTETEL => k.album_db > 0,
        feltetel => {
            IGAZ_FELTETELEK.contains(&feltetel)
                || (!k.album_nezet && MAPPA_FELTETELEK.contains(&feltetel))
                || (k.album_nezet && ALBUM_FELTETELEK.contains(&feltetel))
        }
    }
}

fn album_nezet_sorrend(tetelek: &[Tetel], album_nezet: bool) -> Vec<Tetel> {
    let mut sorrend = tetelek.to_vec();
    if !album_nezet {
        return sorrend;
    }

    // Eltérés a kinyert táblától (`helyimenu_tabla.rs`): a Picasa bináris album-menü építője
    // (`0x00731050`) a `Remove from Album` tételt a `Locate in Picasa` után teszi, a törlés helyén.
    let Some(eltavolitas) = sorrend
        .iter()
        .position(|tetel| tetel.azonosito == "contextMenuRemoveFromAlbum")
    else {
        return sorrend;
    };
    let tetel = sorrend.remove(eltavolitas);
    let Some(picasa) = sorrend
        .iter()
        .position(|tetel| tetel.azonosito == "contextMenuLocateInPicasa")
    else {
        sorrend.insert(eltavolitas, tetel);
        return sorrend;
    };
    sorrend.insert(picasa + 1, tetel);
    sorrend
}

/// A jobb kattintott mappa mostani gyűjteménye pipált.
fn pipalt(app: &AppWindow, azonosito: &str) -> bool {
    let helyi = app.global::<HelyiMenuAllapot>();
    gyujtemeny_lista::menu_pipalt(azonosito, &helyi.get_mappa_kategoria())
}

/// Egy saját gyűjtemény tétele; a neve adat, ezért változatlanul jelenik meg.
fn gyujtemeny_eleme(app: &AppWindow, nev: &SharedString) -> MenuTetel {
    let azonosito = format!("{}{nev}", gyujtemeny_lista::SAJAT_TETEL);
    MenuTetel {
        tiltott: !elerheto(app, &azonosito),
        pipalt: pipalt(app, &azonosito),
        azonosito: azonosito.into(),
        felirat: nev.clone(),
        kapcsolhato: true,
        almenu: -1,
        lejjebb: true,
        ..MenuTetel::default()
    }
}

/// A panel sorai; az almenük panelje közben a `panelek` végére kerül.
fn sorok(
    app: &AppWindow,
    tetelek: &[Tetel],
    k: Korulmeny<'_>,
    panelek: &mut Vec<MenuPanel>,
) -> (Vec<MenuTetel>, Vec<MenuTetel>) {
    let mut sorok = Vec::new();
    let mut meres_tetelek = Vec::new();
    for tetel in tetelek {
        if tetel.azonosito == PROGRAMOK_HELYE {
            sorok.extend(
                k.programok
                    .iter()
                    .map(|program| program_eleme(app, program)),
            );
        } else if matches!(tetel.azonosito, ALBUMOK_HELYE | NEZO_ALBUMOK_HELYE) {
            let elotag = if tetel.azonosito == ALBUMOK_HELYE {
                ALBUM_TETEL
            } else {
                NEZO_ALBUM_TETEL
            };
            sorok.extend(
                app.get_albumok()
                    .iter()
                    .filter(|a| !a.kulonleges)
                    .map(|a| album_eleme(app, &a, elotag)),
            );
        } else if tetel.azonosito == GYUJTEMENYEK_HELYE {
            let nevek = app.global::<GyujtemenyAllapot>().get_nevek();
            sorok.extend(nevek.iter().map(|nev| gyujtemeny_eleme(app, &nev)));
        } else if tetel.azonosito == TALCA_ALBUMOK_HELYE {
            sorok.extend(crate::keptalca::felulet::album_tetelek());
        } else if tetel.fajta != Fajta::Dinamikus {
            if lathato(tetel, k) {
                sorok.push(menu_eleme(app, tetel, k, panelek));
            } else {
                meres_tetelek.push(menu_meres_eleme(tetel));
            }
        }
    }
    (sorok, meres_tetelek)
}

/// A tételek paneljét (előtte az almenüikét) a `panelek` végére teszi, és a sorszámát adja.
fn panelt_epit(
    app: &AppWindow,
    tetelek: &[Tetel],
    k: Korulmeny<'_>,
    panelek: &mut Vec<MenuPanel>,
) -> i32 {
    let sorrend = album_nezet_sorrend(tetelek, k.album_nezet);
    let (sorok, meres_tetelek) = sorok(app, &sorrend, k, panelek);
    panelek.push(MenuPanel {
        tetelek: ModelRc::new(VecModel::from(sorok)),
        meres_tetelek: ModelRc::new(VecModel::from(meres_tetelek)),
    });
    // egy helyi menünek néhány panelje van, a sorszám elfér
    i32::try_from(panelek.len() - 1).unwrap_or(-1)
}

fn menu_eleme(
    app: &AppWindow,
    tetel: &Tetel,
    k: Korulmeny<'_>,
    panelek: &mut Vec<MenuPanel>,
) -> MenuTetel {
    let almenu = match tetel.fajta {
        Fajta::Almenu => panelt_epit(app, tetel.gyerekek, k, panelek),
        _ => -1,
    };
    if tetel.azonosito == TARSITAS_ALMENU {
        app.global::<HelyiMenuAllapot>().set_tarsitas_panel(almenu);
    }
    let elvalaszto = tetel.fajta == Fajta::Elvalaszto;
    let billentyu = match tetel.magyar_gyorsbillentyu {
        "" => tetel.gyorsbillentyu,
        magyar => magyar,
    };
    MenuTetel {
        azonosito: tetel.azonosito.into(),
        felirat: mostani_felirat(app, tetel).into(),
        gyorsbillentyu: billentyu.into(),
        elvalaszto,
        tiltott: !elvalaszto && almenu < 0 && !elerheto(app, tetel.azonosito),
        sajat: tetel.sajat,
        sugo: menu_sugo(tetel.sajat).into(),
        kapcsolhato: tetel.kapcsolhato,
        pipalt: pipalt(app, tetel.azonosito),
        // a dupla kattintás alapértelmezett művelete (`ui-audit-context-menus.md` 2.)
        felkover: FELKOVER_TETELEK.contains(&tetel.azonosito),
        almenu,
        // a helyi menük és almenüik feliratai a PicasaPy-ban 1 képponttal lejjebb vannak (#935, #1086)
        lejjebb: true,
    }
}

/// A rejtett tétel szélességi adatai; nem épít almenüpanelt, és nem kérdez le műveletállapotot.
fn menu_meres_eleme(tetel: &Tetel) -> MenuTetel {
    let elvalaszto = tetel.fajta == Fajta::Elvalaszto;
    let billentyu = match tetel.magyar_gyorsbillentyu {
        "" => tetel.gyorsbillentyu,
        magyar => magyar,
    };
    MenuTetel {
        azonosito: tetel.azonosito.into(),
        felirat: felirat(tetel).into(),
        gyorsbillentyu: billentyu.into(),
        elvalaszto,
        kapcsolhato: tetel.kapcsolhato,
        felkover: tetel.azonosito == "contextMenuOpen",
        // A mérőréteg csak a nyíl helyét használja, panelazonosítóra nincs szüksége.
        almenu: if tetel.fajta == Fajta::Almenu { 0 } else { -1 },
        ..MenuTetel::default()
    }
}

/// Egy társított program tétele; a neve adat, ezért változatlanul jelenik meg.
fn program_eleme(app: &AppWindow, program: &Program) -> MenuTetel {
    let azonosito = format!("{PROGRAM_TETEL}_{}", program.azonosito);
    MenuTetel {
        tiltott: !elerheto(app, &azonosito),
        azonosito: azonosito.into(),
        felirat: program.nev.as_str().into(),
        almenu: -1,
        lejjebb: true,
        ..MenuTetel::default()
    }
}

/// Egy meglévő album tétele a hozzáadás almenüjében; a neve adat, változatlanul jelenik meg.
fn album_eleme(app: &AppWindow, album: &crate::AlbumElem, elotag: &str) -> MenuTetel {
    let azonosito = format!("{elotag}{}", album.token);
    MenuTetel {
        tiltott: !elerheto(app, &azonosito),
        azonosito: azonosito.into(),
        felirat: album.nev.clone(),
        almenu: -1,
        lejjebb: true,
        ..MenuTetel::default()
    }
}

fn korulmeny<'a>(app: &AppWindow, kijelolt_db: i32, programok: &'a [Program]) -> Korulmeny<'a> {
    Korulmeny {
        kijelolt_db,
        album_nezet: !app.get_aktiv_album().is_empty(),
        panel_fajta: "",
        kereses_almenu: false,
        album_db: app
            .get_albumok()
            .iter()
            .filter(|album| !album.kulonleges)
            .count(),
        programok,
    }
}

/// A nyitott kép-menü Társítás almenüjébe teszi a háttérből megérkezett programokat. Ha a menü
/// közben bezárult, vagy másik menü nyílt meg, nem tesz semmit.
pub fn tarsitas_programok(app: &AppWindow, programok: &[Program]) {
    let helyi = app.global::<HelyiMenuAllapot>();
    let allapot = app.global::<MenuAllapot>();
    if allapot.get_nyitott() != helyi.get_jel() {
        return;
    }
    let Ok(panel) = usize::try_from(helyi.get_tarsitas_panel()) else {
        return;
    };
    let almenu = helyimenu::menuk()
        .iter()
        .filter(|menu| menu.azonosito == KEP_MENU)
        .flat_map(|menu| menu.tetelek)
        .find(|tetel| tetel.azonosito == TARSITAS_ALMENU);
    let mut panelek: Vec<MenuPanel> = allapot.get_panelek().iter().collect();
    let (Some(almenu), true) = (almenu, panel < panelek.len()) else {
        return;
    };
    let k = korulmeny(app, helyi.get_kijelolt_db(), programok);
    let (uj, meres_tetelek) = sorok(app, almenu.gyerekek, k, &mut Vec::new());
    panelek[panel] = MenuPanel {
        tetelek: ModelRc::new(VecModel::from(uj)),
        meres_tetelek: ModelRc::new(VecModel::from(meres_tetelek)),
    };
    allapot.set_panelek(ModelRc::new(VecModel::from(panelek)));
}

/// A háttérből érkező engedélyt a már nyitott helyi menü Visszaállítás tétele is átveszi: a nem
/// kijelölt képen a jobb kattintás előbb jelöl ki, a válasz utána jön.
pub(crate) fn visszaallitas_engedelye(app: &AppWindow) {
    let allapot = app.global::<MenuAllapot>();
    if allapot.get_nyitott() != app.global::<HelyiMenuAllapot>().get_jel() {
        return;
    }
    for panel in allapot.get_panelek().iter() {
        for sor in 0..panel.tetelek.row_count() {
            let Some(tetel) = panel.tetelek.row_data(sor) else {
                continue;
            };
            if MENTES_TETELEK.contains(&tetel.azonosito.as_str()) {
                let tiltott = !elerheto(app, &tetel.azonosito);
                panel
                    .tetelek
                    .set_row_data(sor, MenuTetel { tiltott, ..tetel });
            }
        }
    }
}

/// A menü jele a `MenuAllapot.nyitott` értékében.
fn menu_jele(menu: &str) -> i32 {
    match menu {
        KEP_MENU => KEP_MENU_JEL,
        NEZO_MENU => NEZO_MENU_JEL,
        szovegmenu_felulet::MENU => SZOVEG_MENU_JEL,
        GYUJTEMENY_MENU => GYUJTEMENY_MENU_JEL,
        PANEL_MENU => PANEL_MENU_JEL,
        ALBUM_MENU => ALBUM_MENU_JEL,
        FRISS_MENU => FRISS_MENU_JEL,
        _ => MAPPA_MENU_JEL,
    }
}

/// A szövegmező menüje (#516) az ablak adott pontján; a megnyitáskor a mező állapotát a
/// `SzovegMenuAllapot` már tartalmazza. A párbeszéd mezőjének menüjét a párbeszéd saját rétege
/// rajzolja.
pub(crate) fn szoveg_menut_nyit(app: &AppWindow, parbeszed: bool, pont: (f32, f32)) {
    nyisd(app, szovegmenu_felulet::MENU, 0, pont, parbeszed, "");
}

/// A megnevezett helyi menü megnyitása az ablak adott pontján, ennyi kijelölt képre.
fn nyisd(
    app: &AppWindow,
    menu: &str,
    kijelolt_db: i32,
    (x, y): (f32, f32),
    parbeszed: bool,
    panel_fajta: &'static str,
) {
    let Some(menu) = helyimenu::menuk().iter().find(|m| m.azonosito == menu) else {
        return;
    };
    let allapot = app.global::<MenuAllapot>();
    allapot.invoke_zarj();
    allapot.set_helyi_jel(menu_jele(menu.azonosito));
    let helyi = app.global::<HelyiMenuAllapot>();
    helyi.set_parbeszed_menu(parbeszed);
    helyi.set_tarsitas_panel(-1);
    helyi.set_felfele(false);
    if matches!(menu.azonosito, KEP_MENU | NEZO_MENU) && !UJRAEPITES.with(Cell::get) {
        VAN_EREDETI.with(|allapot| allapot.set(false));
    }
    UTOLSO_MENU.with(|utolso| {
        *utolso.borrow_mut() = Some((
            menu.azonosito.to_string(),
            kijelolt_db,
            x,
            y,
            parbeszed,
            panel_fajta,
        ));
    });
    let mut panelek = Vec::new();
    // a társított programok a háttérből, a megnyitás után érkeznek
    let mut k = korulmeny(app, kijelolt_db, &[]);
    k.panel_fajta = panel_fajta;
    k.kereses_almenu =
        VAN_EREDETI.with(Cell::get) && (menu.azonosito == NEZO_MENU || kijelolt_db == 1);
    let gyoker = panelt_epit(app, menu.tetelek, k, &mut panelek);
    allapot.set_panelek(ModelRc::new(VecModel::from(panelek)));
    helyi.set_panel(gyoker);
    helyi.set_x(x);
    helyi.set_y(y);
    allapot.set_nyitott(helyi.get_jel());
    if menu.azonosito == KEP_MENU && !UJRAEPITES.with(Cell::get) {
        app.global::<TarsitasAllapot>()
            .invoke_menu_nyilt(helyi.get_kattintott());
    }
}

/// A képtálca két menüje (#967): a helyi menü a mutatónál, az „Albumhoz adás” menü a gombja
/// fölött.
pub(crate) fn talca_menut_nyit(app: &AppWindow, menu: &str, pont: (f32, f32), felfele: bool) {
    nyisd(app, menu, 1, pont, false, "");
    app.global::<HelyiMenuAllapot>().set_felfele(felfele);
}

/// Bezárja a helyi menüt, ha nyitva van; a menüsor menüjéhez nem nyúl.
pub fn zarj(app: &AppWindow) {
    let allapot = app.global::<MenuAllapot>();
    if allapot.get_nyitott() == app.global::<HelyiMenuAllapot>().get_jel() {
        allapot.invoke_zarj();
    }
}

/// A rács cseréjekor zárja be a helyi menüt, mert a megjelölt kép sorszáma elavulhatott. A mappa
/// menüje útvonallal, az albumé és a Legutóbb frissítve soré tokennel dolgozik, ezért ezek
/// nyitva maradnak, mint a PicasaPy-ban (#942, #971).
pub(crate) fn racscsere(app: &AppWindow) {
    let jel = app.global::<HelyiMenuAllapot>().get_jel();
    if !matches!(jel, MAPPA_MENU_JEL | ALBUM_MENU_JEL | FRISS_MENU_JEL) {
        zarj(app);
    }
}

/// A képernyőkép-mód `--menu` kapcsolója helyi menüre (`photoContextMenu`,
/// `folderContextMenu`, `albumContextMenu`, `recentlyUpdatedContextMenu`); hamis, ha a név
/// nem ezek egyike.
pub fn mintanyitas(app: &AppWindow, nev: &str) -> bool {
    match nev {
        KEP_MENU => {
            let helyi = app.global::<HelyiMenuAllapot>();
            helyi.set_kep(0);
            helyi.set_kattintott(0);
            nyisd(app, KEP_MENU, 1, KEP_MINTAHELY, false, "");
        }
        MAPPA_MENU => {
            let (x, y) = MAPPA_MINTAHELY;
            nyisd(
                app,
                MAPPA_MENU,
                1,
                (x, app.get_mappafejlec_y() + y),
                false,
                "",
            );
        }
        // az albumsorok menüje az első albumsor magasságában (#971)
        ALBUM_MENU | FRISS_MENU => {
            nyisd(app, nev, 1, (60.0, 97.0), false, "");
        }
        _ => return false,
    }
    true
}

/// A jobb kattintások bekötése; a menüsor bekötése hívja.
pub fn bekot(app: &AppWindow) {
    let helyi = app.global::<HelyiMenuAllapot>();
    let valasz_ki = kulso_mappa::bekot();

    let gyenge = app.as_weak();
    helyi.on_kep_kerve(move |id, kijelolt, x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let db = kep_jobb_kattintas(&app, id, kijelolt);
        nyisd(&app, KEP_MENU, db, (x, y), false, "");
    });

    let gyenge = app.as_weak();
    helyi.on_nezo_kerve(move |x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        // a néző menüje a nézett képé; a rácsbeli célsorszámok itt nem értelmesek
        let helyi = app.global::<HelyiMenuAllapot>();
        helyi.set_kep(-1);
        helyi.set_kattintott(-1);
        nyisd(&app, NEZO_MENU, 1, (x, y), false, "");
    });

    // a Tulajdonságok panel jobb gombja (#972): a dátum tétele párbeszédet nyit, a kulcsszavak szürke
    let gyenge = app.as_weak();
    app.global::<TulajdonsagAllapot>()
        .on_panel_menu_kerve(move |fajta, x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            let fajta = match fajta.as_str() {
                "kulcsszavak" => "kulcsszavak",
                "datum" => "datum",
                _ => return,
            };
            nyisd(&app, PANEL_MENU, 1, (x, y), false, fajta);
        });

    let gyenge = app.as_weak();
    let valasz_ki = valasz_ki.clone();
    helyi.on_mappa_kerve(move |x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let helyi = app.global::<HelyiMenuAllapot>();
        let ut = helyi.get_mappa_ut().to_string();
        let exportalt = helyi.get_mappa_exportalt();
        helyi.set_mappa_exportalt(false);
        let sorszam = kulso_menu_kattintas_tortent();
        // a képtár mappáinak besorolását a modell már ismeri, lemezről olvasni nem szabad
        if !exportalt || app.get_mappak().iter().any(|sor| sor.ut == ut) {
            mappa_menut_nyit(&app, x, y);
            return;
        }

        // Az Exportált képek listájának különálló célmappái a saját ini-jükből kapják a pipát.
        app.global::<MenuAllapot>().invoke_zarj();
        kulso_mappa::olvasast_ker(&app, sorszam, ut, (x, y), &valasz_ki);
    });

    // az albumsor jobb kattintása (#971): a rendes album a saját menüjét, a Legutóbb
    // frissítve sor a sajátját nyitja, a Csillagozott képek sornál a PicasaPy sem nyit
    // menüt. A kijelölés és a nyitott nézet nem változik, a tételek parancsa még nincs
    // bekötve, ezért szürkék.
    let gyenge = app.as_weak();
    helyi.on_album_kerve(move |token, x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let menu = match token.as_str() {
            CSILLAG_TOKEN => return,
            FRISS_TOKEN => FRISS_MENU,
            _ => ALBUM_MENU,
        };
        nyisd(&app, menu, 1, (x, y), false, "");
    });
}

fn mappa_menut_nyit(app: &AppWindow, x: f32, y: f32) {
    let helyi = app.global::<HelyiMenuAllapot>();
    let menu = if helyi.get_mappa_rejtett() || helyi.get_mappa_gyujtemeny_fejlec() {
        GYUJTEMENY_MENU
    } else if helyi.get_mappa_koztes() {
        KOZTES_MAPPA_MENU
    } else {
        MAPPA_MENU
    };
    nyisd(app, menu, 1, (x, y), false, "");
}

/// A jobb kattintás kijelölése a PicasaPy szerint (`openPhotoContextMenu`): a nem kijelölt kép
/// lesz az egyetlen kijelölt (mint sima bal kattintásnál), a kijelöltön a kijelölés marad.
/// Megjegyzi a megnyitandó képet (a kijelöltek közül a rács szerinti elsőt), és a kijelölt
/// képek számát adja vissza.
fn kep_jobb_kattintas(app: &AppWindow, id: i32, kijelolt: bool) -> i32 {
    let helyi = app.global::<HelyiMenuAllapot>();
    let (db, elso) = if kijelolt {
        (helyi.get_kijelolt_db(), helyi.get_elso_kijelolt())
    } else {
        app.invoke_kep_kattintas(id, false, false);
        (1, id)
    };
    helyi.set_kep(if elso < 0 { id } else { elso });
    // a Társítás a kattintott képre vonatkozik (a PicasaPy `fileOpTargetRow` sora)
    helyi.set_kattintott(id);
    db.max(1)
}
