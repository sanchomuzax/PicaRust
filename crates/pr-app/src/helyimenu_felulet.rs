//! A helyi menük bekötése (#357): a rács bélyegképén a kép menüje, a bal oldalsáv mappáján a
//! mappáé. A tételeket a `helyimenu.rs` modell adja. A menü a menüsor lenyíló paneljén és
//! állapotán rajzol (`ui/menusor.slint`), a választás a menüsor parancselosztóján megy
//! (`menusor_felulet`); itt csak a tételek felépítése és a megnyitás van.
//!
//! Ami mögött ma nincs funkció, az szürke; a képtárba író tételek mind ilyenek.

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::helyimenu::{self, Fajta, Tetel};
use crate::menusor_felulet::{elerheto, mnemonik_nelkul};
use crate::{AppWindow, HelyiMenuAllapot, MenuAllapot, MenuPanel, MenuTetel};

const KEP_MENU: &str = "photoContextMenu";
const MAPPA_MENU: &str = "folderContextMenu";

/// A képernyőkép-mód megnyitási pontjai: a rács első bélyegképének közepe, illetve az oldalsáv
/// második mappasoráé. Az utóbbi y értéke a Mappák fejléc tetejétől mért, mert fölötte az
/// Albumok szakasz magassága változó.
const KEP_MINTAHELY: (f32, f32) = (310.0, 291.0);
const MAPPA_MINTAHELY: (f32, f32) = (60.0, 55.0);

/// Csak egyetlen kijelölt képnél igaz.
const EGY_KEP: &str = "menu.kijeloltKepekSzama === 1";

/// A modell feltételei (QML-kifejezések) közül azok, amelyek a PicaRust mai állapotában
/// nézettől függetlenül igazak: Linux-szerű Társítás almenüvel, keresés-almenü nélkül (a
/// megőrzött eredetit nem keressük, mert az lemezművelet lenne a felület szálán).
pub(crate) const IGAZ_FELTETELEK: &[&str] = &["!menu.nativeOpenWith", "!menu._keresesAlmenu"];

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

/// A futásidőben épülő csoportoknak (albumok, társított programok) ma nincs forrásuk.
fn lathato(tetel: &Tetel, kijelolt_db: i32, album_nezet: bool) -> bool {
    if tetel.fajta == Fajta::Dinamikus {
        return false;
    }
    let feltetel = tetel.feltetel;
    feltetel.is_empty()
        || IGAZ_FELTETELEK.contains(&feltetel)
        || (feltetel == EGY_KEP && kijelolt_db == 1)
        || (!album_nezet && MAPPA_FELTETELEK.contains(&feltetel))
        || (album_nezet && ALBUM_FELTETELEK.contains(&feltetel))
}

/// Minden mappa a Mappák gyűjteményben van, mert más gyűjtemény még nincs.
fn pipalt(azonosito: &str) -> bool {
    azonosito == "folderContextMenuMoveToCollectionBuiltin_Folders"
}

/// A tételek paneljét (előtte az almenüikét) a `panelek` végére teszi, és a sorszámát adja.
fn panelt_epit(
    app: &AppWindow,
    tetelek: &[Tetel],
    kijelolt_db: i32,
    album_nezet: bool,
    panelek: &mut Vec<MenuPanel>,
) -> i32 {
    let sorok: Vec<MenuTetel> = tetelek
        .iter()
        .filter(|tetel| lathato(tetel, kijelolt_db, album_nezet))
        .map(|tetel| menu_eleme(app, tetel, kijelolt_db, album_nezet, panelek))
        .collect();
    panelek.push(MenuPanel {
        tetelek: ModelRc::new(VecModel::from(sorok)),
    });
    // egy helyi menünek néhány panelje van, a sorszám elfér
    i32::try_from(panelek.len() - 1).unwrap_or(-1)
}

fn menu_eleme(
    app: &AppWindow,
    tetel: &Tetel,
    kijelolt_db: i32,
    album_nezet: bool,
    panelek: &mut Vec<MenuPanel>,
) -> MenuTetel {
    let almenu = match tetel.fajta {
        Fajta::Almenu => panelt_epit(app, tetel.gyerekek, kijelolt_db, album_nezet, panelek),
        _ => -1,
    };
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
        tiltott: !elvalaszto && almenu < 0 && !elerheto(app, tetel.azonosito),
        pipalt: pipalt(tetel.azonosito),
        // a dupla kattintás alapértelmezett művelete (`ui-audit-context-menus.md` 2.)
        felkover: tetel.azonosito == "contextMenuOpen",
        almenu,
    }
}

/// A megnevezett helyi menü megnyitása az ablak adott pontján, ennyi kijelölt képre.
fn nyisd(app: &AppWindow, menu: &str, kijelolt_db: i32, (x, y): (f32, f32)) {
    let Some(menu) = helyimenu::menuk().iter().find(|m| m.azonosito == menu) else {
        return;
    };
    let album_nezet = !app.get_aktiv_album().is_empty();
    let allapot = app.global::<MenuAllapot>();
    allapot.invoke_zarj();
    let mut panelek = Vec::new();
    let gyoker = panelt_epit(app, menu.tetelek, kijelolt_db, album_nezet, &mut panelek);
    allapot.set_panelek(ModelRc::new(VecModel::from(panelek)));
    let helyi = app.global::<HelyiMenuAllapot>();
    helyi.set_panel(gyoker);
    helyi.set_x(x);
    helyi.set_y(y);
    allapot.set_nyitott(helyi.get_jel());
}

/// Bezárja a helyi menüt, ha nyitva van; a menüsor menüjéhez nem nyúl.
pub fn zarj(app: &AppWindow) {
    let allapot = app.global::<MenuAllapot>();
    if allapot.get_nyitott() == app.global::<HelyiMenuAllapot>().get_jel() {
        allapot.invoke_zarj();
    }
}

/// A képernyőkép-mód `--menu` kapcsolója helyi menüre (`photoContextMenu`,
/// `folderContextMenu`); hamis, ha a név nem ezek egyike.
pub fn mintanyitas(app: &AppWindow, nev: &str) -> bool {
    match nev {
        KEP_MENU => {
            app.global::<HelyiMenuAllapot>().set_kep(0);
            nyisd(app, KEP_MENU, 1, KEP_MINTAHELY);
        }
        MAPPA_MENU => {
            let (x, y) = MAPPA_MINTAHELY;
            nyisd(app, MAPPA_MENU, 1, (x, app.get_mappafejlec_y() + y));
        }
        _ => return false,
    }
    true
}

/// A jobb kattintások bekötése; a menüsor bekötése hívja.
pub fn bekot(app: &AppWindow) {
    let helyi = app.global::<HelyiMenuAllapot>();

    let gyenge = app.as_weak();
    helyi.on_kep_kerve(move |id, kijelolt, x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        let db = kep_jobb_kattintas(&app, id, kijelolt);
        nyisd(&app, KEP_MENU, db, (x, y));
    });

    let gyenge = app.as_weak();
    helyi.on_mappa_kerve(move |x, y| {
        let Some(app) = gyenge.upgrade() else { return };
        nyisd(&app, MAPPA_MENU, 1, (x, y));
    });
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
    db.max(1)
}
