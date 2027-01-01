//! A helyi menük bekötésének tesztjei (#357): valódi jobb kattintás a rács bélyegképén és a
//! bal oldalsáv mappáján, a kirajzolt sorok összevetése a `helyimenu.rs` modellel és a
//! `ui-audit-context-menus.md` tételsorával, a tételek viselkedése valódi egér- és
//! billentyűeseményekkel. A próbapad a menüsoré.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, VecModel};

#[path = "webexport_menu_tesztek.rs"]
mod webexport_menu; // a weboldal-export menüpontjai valódi kattintással (#991)

use super::probapad::{Proba, Rajzolt, MAGAS, SZELES};
use crate::helyimenu::{self, Fajta, Tetel, MUKODO_TETELEK};
use crate::helyimenu_felulet::{
    ALBUMOK_FELTETEL, ALBUM_FELTETELEK, IGAZ_FELTETELEK, MAPPA_FELTETELEK, TARSITAS_FELTETELEK,
};
use crate::menusor_felulet::tetel_parancsa;
use crate::{Cella, HelyiMenuAllapot, MappaElem, MenuAllapot, Sor};

/// A mappanézet egyetlen képénél nem látszó tételek (album-, Emberek- és Windows-feltétel,
/// megőrzött eredeti). A futásidőben épülő csoportok és a feltételes elválasztók sem látszanak.
const REJTETT: [&str; 8] = [
    "contextMenuRemoveFromAlbum",
    "contextMenuRemoveFromPeopleAlbum",
    "contextMenuAddToPeopleAlbumMenu",
    "contextMenuMoveToNewPerson",
    "contextMenuSetAsPeopleAlbumThumbnail",
    "contextMenuOpenWithNative",
    "contextMenuLocateMenu",
    "contextMenuLocateInPicasa",
];

/// A modell többi feltétele: ma hamisak.
const HAMIS_FELTETELEK: [&str; 2] = ["menu.personName !== \"\"", "menu._keresesAlmenu"];

/// A kép menüje a spec 2. szakasza szerint; az üres sor elválasztó.
const KEP_MENU_SPEC: &str = "Megjelenítés és szerkesztés|Hozzáadás az albumhoz||Forgatás jobbra|Forgatás balra||Összes szerkesztés visszavonása||Elrejtés||Áthelyezés új mappába…|Mappa felosztása itt...||Fájl megnyitása|Társítás||Mentés|Visszaállítás||Keresés a lemezen|Törlés a lemezről|Teljes elérési út másolása||Feltöltés a Picasa Webalbumokba...|Feltöltés tiltása||Arcok alaphelyzetbe állítása|";
fn kep_menu_spec() -> Vec<&'static str> {
    KEP_MENU_SPEC.split('|').collect()
}

/// A mappa menüje a spec 1. szakasza szerint; a programnév a felhasználónak PicaRust.
const MAPPA_MENU_SPEC: &str = "Mappaleírás szerkesztése...||Az összes kép kijelölése|Kijelölés törlése|Kiválasztás megfordítása|Áthelyezés gyűjteménybe||Indexképek frissítése|Mappa rendezésének alapja||Mappa elrejtése||Keresés a lemezen|Eltávolítás a PicaRustból...||Mappa áthelyezése...|Mappa törlése...||Feltöltés a Google Fotókba...||Exportálás HTML-oldalként...|Névcímkék hozzáadása";
fn mappa_menu_spec() -> Vec<&'static str> {
    MAPPA_MENU_SPEC.split('|').collect()
}

/// A kép menüje a spec 2. szakasza szerint album-nézetben; az üres sor elválasztó.
const KEP_ALBUM_MENU_SPEC: &str = "Megjelenítés és szerkesztés|Hozzáadás az albumhoz||Forgatás jobbra|Forgatás balra||Összes szerkesztés visszavonása||Elrejtés||Áthelyezés új mappába…||Fájl megnyitása|Társítás||Mentés|Visszaállítás||Keresés a lemezen|Keresés a PicaRustban|Eltávolítás az albumból|Teljes elérési út másolása||Feltöltés a Picasa Webalbumokba...|Feltöltés tiltása||Arcok alaphelyzetbe állítása|";
fn kep_album_menu_spec() -> Vec<&'static str> {
    KEP_ALBUM_MENU_SPEC.split('|').collect()
}

/// A rács a 272;90 ponttól indul: a 105 px-es mappafejléc után következnek a cellák.
fn kep_kozepe(oszlop: u8) -> (f32, f32) {
    (362.0 + 180.0 * f32::from(oszlop), 276.0)
}

struct Helyi {
    proba: Proba,
    megnyitott: Rc<RefCell<Vec<i32>>>,
}

impl Helyi {
    /// A menüsor próbapadja négy bélyegképpel (sorszámuk 7..11) a rácsban.
    fn uj() -> Result<Self, String> {
        Self::uj_magassag(MAGAS as u32)
    }

    fn uj_magassag(magassag: u32) -> Result<Self, String> {
        let proba = Proba::uj_magassag(magassag)?;
        let mut cellak = Vec::new();
        for id in 7..11 {
            cellak.push(Cella {
                id,
                ..Cella::default()
            });
        }
        let sorok = vec![
            Sor {
                fejlec: true,
                cim: "egy (4)".into(),
                ..Sor::default()
            },
            Sor {
                teteje: crate::elrendezes::FEJLEC_MAGASSAG,
                cellak: ModelRc::new(VecModel::from(cellak)),
                ..Sor::default()
            },
        ];
        proba.app.set_sorok(ModelRc::new(VecModel::from(sorok)));
        // a rács mappája meg van nyitva, ahogy a PicasaPy képén (#1000)
        proba.app.set_aktiv_mappa(0);
        let megnyitott = Rc::new(RefCell::new(Vec::new()));
        let jegyzet = Rc::clone(&megnyitott);
        proba
            .app
            .on_kep_megnyitva(move |id| jegyzet.borrow_mut().push(id));
        proba.rajz();
        Ok(Self { proba, megnyitott })
    }

    fn jobb_kattint(&self, (x, y): (f32, f32)) {
        self.proba.rajzoltak.borrow_mut().clear();
        self.proba.mutat(x, y);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Right;
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.proba.rajz();
    }

    /// Az oldalsáv mappasorainak közepe: 22 képpontonként a Mappák fejléce alatt, amely az
    /// Albumok szakasz magasságával együtt mozog.
    fn mappasor_kozepe(&self, sor: u8) -> (f32, f32) {
        let elso = self.proba.app.get_mappafejlec_y() + 33.0;
        (60.0, elso + 22.0 * f32::from(sor))
    }

    fn bal_kattint(&self, (x, y): (f32, f32)) {
        self.proba.kattint(x, y);
    }

    /// Valódi kattintás a megnevezett menüsorra.
    fn sorra_kattint(&self, sorok: &[Rajzolt], azonosito: &str) -> Result<(), String> {
        self.proba
            .sorra_kattint(&self.proba.keresd(sorok, azonosito)?);
        Ok(())
    }

    fn nyitva(&self) -> bool {
        self.proba.nyitott() == self.proba.app.global::<HelyiMenuAllapot>().get_jel()
    }

    /// Jobb kattintás után a helyi menü gyökérpaneljának kirajzolt sorai.
    fn menut_nyit(&self, pont: (f32, f32)) -> Result<Vec<Rajzolt>, String> {
        self.jobb_kattint(pont);
        if !self.nyitva() {
            return Err(format!("a jobb kattintás nem nyitott menüt: {pont:?}"));
        }
        let panel = self.proba.app.global::<HelyiMenuAllapot>().get_panel();
        let sorok = self.proba.panel_sorai(panel);
        if sorok.is_empty() {
            return Err("a nyitott helyi menü egy sort sem rajzolt ki".to_string());
        }
        Ok(sorok)
    }

    fn lenyomat(&self) -> (super::probapad::Lenyomat, Vec<i32>) {
        (self.proba.lenyomat(), self.megnyitott.borrow().clone())
    }
}

fn gyokertetelek(menu: &str) -> Result<&'static [Tetel], String> {
    helyimenu::menuk()
        .iter()
        .find(|m| m.azonosito == menu)
        .map(|m| m.tetelek)
        .ok_or_else(|| format!("nincs ilyen helyi menü: {menu}"))
}

fn latszik_allapottal(tetel: &Tetel, album_nezet: bool) -> bool {
    let rejtett_fajta = tetel.fajta == Fajta::Dinamikus
        || (tetel.fajta == Fajta::Elvalaszto && !tetel.feltetel.is_empty());
    if rejtett_fajta || (!album_nezet && REJTETT.contains(&tetel.azonosito)) {
        return false;
    }
    match tetel.feltetel {
        "" | "!menu.nativeOpenWith" | "!menu._keresesAlmenu" | "menu.kijeloltKepekSzama === 1" => {
            true
        }
        "menu.currentFolder !== \"\" && menu.currentAlbumToken === \"\" && menu.personName === \"\""
        | "menu.currentAlbumToken === \"\" && menu.personName === \"\"" => !album_nezet,
        "menu.currentAlbumToken !== \"\""
        | "menu.currentAlbumToken !== \"\" || menu.personName !== \"\"" => album_nezet,
        _ => false,
    }
}

/// A modellből várt sorok: felirat és billentyűfelirat (a magyar, ha eltér az angoltól).
fn tetelek_allapottal_sorrendben(tetelek: &[Tetel], album_nezet: bool) -> Vec<&Tetel> {
    let mut sorrend: Vec<&Tetel> = tetelek.iter().collect();
    if album_nezet {
        if let Some(eltavolitas) = sorrend
            .iter()
            .position(|t| t.azonosito == "contextMenuRemoveFromAlbum")
        {
            let tetel = sorrend.remove(eltavolitas);
            if let Some(picasa) = sorrend
                .iter()
                .position(|t| t.azonosito == "contextMenuLocateInPicasa")
            {
                sorrend.insert(picasa + 1, tetel);
            } else {
                sorrend.insert(eltavolitas, tetel);
            }
        }
    }
    sorrend
        .into_iter()
        .filter(|t| latszik_allapottal(t, album_nezet))
        .collect()
}

fn vart_sorok_allapottal(tetelek: &[Tetel], album_nezet: bool) -> Vec<(String, String)> {
    tetelek_allapottal_sorrendben(tetelek, album_nezet)
        .into_iter()
        .map(|t| {
            let billentyu = if t.magyar_gyorsbillentyu.is_empty() {
                t.gyorsbillentyu
            } else {
                t.magyar_gyorsbillentyu
            };
            let felirat =
                crate::menusor_felulet::mnemonik_nelkul(&crate::programnev::felirat(t.magyar));
            (felirat, billentyu.to_string())
        })
        .collect()
}

/// A panel sorai egyeznek a modellel; az almenüket valódi kattintás nyitja.
fn panelt_ellenoriz(
    helyi: &Helyi,
    sorok: &[Rajzolt],
    tetelek: &'static [Tetel],
) -> Result<usize, String> {
    panelt_ellenoriz_allapottal(helyi, sorok, tetelek, false, MAGAS)
}

fn panelt_ellenoriz_allapottal(
    helyi: &Helyi,
    sorok: &[Rajzolt],
    tetelek: &'static [Tetel],
    album_nezet: bool,
    magas: usize,
) -> Result<usize, String> {
    let latott: Vec<(String, String)> = sorok
        .iter()
        .map(|r| (r.felirat.clone(), r.billentyu.clone()))
        .collect();
    assert_eq!(latott, vart_sorok_allapottal(tetelek, album_nezet));
    assert!(
        sorok.windows(2).all(|p| p[0].y < p[1].y),
        "a sorok nem egymás alatt állnak"
    );
    assert!(
        sorok.iter().all(|r| r.x >= 0.0
            && r.y >= 0.0
            && r.x + r.szelesseg <= SZELES as f32 + 0.5
            && r.y + r.magassag <= magas as f32 + 0.5),
        "a panel kilóg az ablakból: {sorok:?}"
    );
    let mut ellenorzott = sorok.len();
    for (sor, tetel) in sorok
        .iter()
        .zip(tetelek_allapottal_sorrendben(tetelek, album_nezet))
    {
        if tetel.fajta != Fajta::Almenu {
            continue;
        }
        let panel = helyi.proba.tetel(sor.panel, sor.sor)?.almenu;
        assert!(panel >= 0, "{} nem almenü", tetel.magyar);
        helyi.proba.rajzoltak.borrow_mut().clear();
        helyi.proba.sorra_kattint(sor);
        assert!(helyi.nyitva(), "az almenü bezárta a menüt");
        let alsorok = helyi.proba.panel_sorai(panel);
        ellenorzott +=
            panelt_ellenoriz_allapottal(helyi, &alsorok, tetel.gyerekek, album_nezet, magas)?;
    }
    Ok(ellenorzott)
}

#[test]
fn jobb_kattintas_a_belyegkepen_a_kep_menujet_nyitja_a_modell_szerint() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    let feliratok: Vec<&str> = sorok.iter().map(|r| r.felirat.as_str()).collect();
    assert_eq!(feliratok[..kep_menu_spec().len()], kep_menu_spec());
    assert_eq!(feliratok[kep_menu_spec().len()..], ["Tulajdonságok"]);
    // a gyökér 29 sora, az album-almenü 4 és a Társítás 1 sora
    let ellenorzott = panelt_ellenoriz(&helyi, &sorok, gyokertetelek("photoContextMenu")?)?;
    assert_eq!(ellenorzott, 29 + 4 + 1);
    Ok(())
}

#[test]
fn jobb_kattintas_a_mappan_a_mappa_menujet_nyitja_a_mutatonal() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let (x, y) = helyi.mappasor_kozepe(1);
    let sorok = helyi.menut_nyit((x, y))?;
    let feliratok: Vec<&str> = sorok.iter().map(|r| r.felirat.as_str()).collect();
    assert_eq!(feliratok, mappa_menu_spec());
    // a panel bal felső sarka a mutatónál (1 képpontos keret)
    assert_eq!((sorok[0].x, sorok[0].y), (x + 1.0, y + 1.0));
    let ellenorzott = panelt_ellenoriz(&helyi, &sorok, gyokertetelek("folderContextMenu")?)?;
    // a gyökér 22 sora, a gyűjtemény-almenü 8 és a rendezés 6 sora
    assert_eq!(ellenorzott, 22 + 8 + 6);
    // a jobb kattintás nem jelöli ki a mappát (PicasaPy `openFolderContextMenu`)
    assert!(helyi.proba.mappa_valasztasok.borrow().is_empty());
    Ok(())
}

#[test]
fn evszam_es_gyoker_soron_nincs_mappamenu() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let sorok: Vec<MappaElem> = [("2022", "year"), ("Sajátgép", "root"), ("egy", "folder")]
        .into_iter()
        .map(|(nev, fajta)| MappaElem {
            nev: nev.into(),
            fajta: fajta.into(),
            ..MappaElem::default()
        })
        .collect();
    helyi
        .proba
        .app
        .set_mappak(ModelRc::new(VecModel::from(sorok)));
    helyi.proba.rajz();
    for sor in [0, 1] {
        helyi.jobb_kattint(helyi.mappasor_kozepe(sor));
        assert_eq!(helyi.proba.nyitott(), -1, "{sor}. sor");
    }
    helyi.menut_nyit(helyi.mappasor_kozepe(2))?;
    Ok(())
}

#[test]
fn a_bal_gomb_nem_nyit_helyi_menut() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    helyi.bal_kattint(kep_kozepe(0));
    assert_eq!(helyi.proba.nyitott(), -1);
    helyi.bal_kattint(helyi.mappasor_kozepe(1));
    assert_eq!(helyi.proba.nyitott(), -1);
    assert_eq!(*helyi.proba.mappa_valasztasok.borrow(), [1]);
    Ok(())
}

#[test]
fn az_ablak_szelen_a_menu_balra_es_felfele_tolodik() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let (_, y) = kep_kozepe(3);
    let x = 855.0;
    let sorok = helyi.menut_nyit((x, y))?;
    assert!(
        sorok.iter().all(|r| r.x + r.szelesseg <= x),
        "a menü nem a mutató bal oldalán nyílt"
    );
    let utolso = sorok.last().ok_or("nincs sor")?;
    assert_eq!(utolso.y + utolso.magassag, MAGAS as f32 - 1.0);
    Ok(())
}

/// A nyitott helyi menü engedélyezett (nem almenü) és pipált tételei, az almenükével együtt.
fn elo_es_pipalt(helyi: &Helyi) -> (BTreeSet<String>, BTreeSet<String>) {
    let panelek = helyi.proba.app.global::<MenuAllapot>().get_panelek();
    let tetelek: Vec<_> = panelek
        .iter()
        .flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
        .filter(|t| !t.elvalaszto)
        .collect();
    (
        tetelek
            .iter()
            .filter(|t| !t.tiltott && t.almenu < 0)
            .map(|t| t.azonosito.to_string())
            .collect(),
        tetelek
            .iter()
            .filter(|t| t.pipalt)
            .map(|t| t.azonosito.to_string())
            .collect(),
    )
}

/// A kép menüjének élő tételei, ha a képhez nincs társított program.
fn tarsitassal_elo() -> BTreeSet<String> {
    let mut elo = BTreeSet::from([
        "contextMenuCopyFullPath".to_string(),
        "contextMenuOpen".to_string(),
        "contextMenuMove".to_string(),
        "contextMenuSplitFolder".to_string(),
        "contextMenuOpenWithChoose".to_string(),
        "contextMenuLocate".to_string(),
        "contextMenuOpenFile".to_string(),
        "contextMenuProperties".to_string(),
        "contextMenuAddToStarredPhotos".to_string(),
        "contextMenuNewAlbum".to_string(),
        "contextMenuRotateRight".to_string(),
        "contextMenuRotateLeft".to_string(),
    ]);
    elo.insert("contextMenuDelete".to_string());
    elo
}

#[test]
fn csak_a_vegrehajthato_tetel_el_a_tobbi_szurke() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    helyi.menut_nyit(kep_kozepe(0))?;
    let (elo, pipalt) = elo_es_pipalt(&helyi);
    assert_eq!(elo, tarsitassal_elo());
    assert!(pipalt.is_empty(), "{pipalt:?}");

    helyi.proba.billentyuzik("Esc")?;
    helyi.proba.app.set_aktiv_mappa(0);
    helyi.proba.app.set_van_kijeloles(true);
    helyi.menut_nyit(helyi.mappasor_kozepe(0))?;
    let (elo, pipalt) = elo_es_pipalt(&helyi);
    assert_eq!(
        elo,
        BTreeSet::from([
            "folderMenuEditDescription".to_string(),
            "folderMenuSelectAll".to_string(),
            "folderMenuClearSelection".to_string(),
            "folderMenuInvertSelection".to_string(),
            "folderMenuExportAsHtml".to_string(),
            "folderMenuLocate".to_string(),
            // a mostani (Mappák) gyűjteménybe nem helyezhető át (#904)
            "folderContextMenuMoveToCollectionBuiltin_ExportedPictures".to_string(),
            "folderContextMenuMoveToCollectionBuiltin_HiddenFolders".to_string(),
            "folderContextMenuMoveToCollectionBuiltin_OtherStuff".to_string(),
            "folderContextMenuMoveToCollectionBuiltin_Projects".to_string(),
            "folderContextMenuMoveToCollectionBuiltin_WebAlbums".to_string(),
            "folderContextMenuNewCollection".to_string(),
            "folderMenuHideFolder".to_string(),
            // a Mappa rendezése almenü hat pontja (#935)
            "folderMenuSortByName".to_string(),
            "folderMenuSortByDate".to_string(),
            "folderMenuSortBySize".to_string(),
            "folderMenuSortByColor".to_string(),
            "folderMenuSortByPriority".to_string(),
            "folderMenuSortReverse".to_string(),
        ])
    );
    // minden mappa a Mappák gyűjteményben van
    assert_eq!(
        pipalt,
        BTreeSet::from(["folderContextMenuMoveToCollectionBuiltin_Folders".to_string()])
    );
    Ok(())
}

#[test]
fn az_alapertelmezett_tetel_felkover_a_tobbi_nem() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    helyi.menut_nyit(kep_kozepe(0))?;
    let felkoverek: Vec<String> = helyi
        .proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .flat_map(|p| p.tetelek.iter().collect::<Vec<_>>())
        .filter(|t| t.felkover)
        .map(|t| t.azonosito.to_string())
        .collect();
    assert_eq!(felkoverek, ["contextMenuOpen"]);
    Ok(())
}

#[test]
fn a_parancsos_helyi_tetelek_a_modell_mukodo_listaja() {
    let parancsos: Vec<&str> = helyimenu::bejar()
        .iter()
        .map(|hely| hely.tetel.azonosito)
        .filter(|azonosito| tetel_parancsa(azonosito).is_some())
        .collect();
    assert_eq!(parancsos, MUKODO_TETELEK);
}

#[test]
fn a_kep_es_mappa_menu_minden_feltetele_el_van_dontve() {
    let modell: BTreeSet<&str> = helyimenu::bejar()
        .iter()
        .filter(|h| ["photoContextMenu", "folderContextMenu"].contains(&h.menu.azonosito))
        .filter(|h| h.tetel.fajta != Fajta::Dinamikus && !h.tetel.feltetel.is_empty())
        .map(|h| h.tetel.feltetel)
        .collect();
    let eldontott: BTreeSet<&str> = IGAZ_FELTETELEK
        .iter()
        .chain(MAPPA_FELTETELEK)
        .chain(ALBUM_FELTETELEK)
        .chain(&["menu.kijeloltKepekSzama === 1"])
        // a Társítás feltételeit a `megnyitas_ezzel_felulet_tesztek.rs` próbálja (#332)
        .chain(TARSITAS_FELTETELEK)
        .chain(&[ALBUMOK_FELTETEL])
        .chain(&HAMIS_FELTETELEK)
        .copied()
        .collect();
    assert_eq!(modell, eldontott);
}

#[test]
fn a_megjelenites_es_szerkesztes_a_jobb_kattintott_kepet_nyitja() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    for (oszlop, id) in [(2, 9), (0, 7)] {
        let sorok = helyi.menut_nyit(kep_kozepe(oszlop))?;
        helyi.megnyitott.borrow_mut().clear();
        helyi.sorra_kattint(&sorok, "contextMenuOpen")?;
        assert_eq!(*helyi.megnyitott.borrow(), [id]);
        assert_eq!(helyi.proba.nyitott(), -1, "a menü nyitva maradt");
    }
    assert_eq!(helyi.proba.kilepesek.get(), 0);
    Ok(())
}

/// Minden szürke sorra és elválasztóra kattint, az almenükben is.
fn tiltottakra_kattint(helyi: &Helyi, sorok: &[Rajzolt]) -> Result<usize, String> {
    let mut kattintott = 0;
    let mut almenuk = Vec::new();
    for sor in sorok {
        let tetel = helyi.proba.tetel(sor.panel, sor.sor)?;
        if tetel.almenu >= 0 {
            almenuk.push((sor.clone(), tetel.almenu));
            continue;
        }
        if !tetel.tiltott && !tetel.elvalaszto {
            continue;
        }
        let elotte = helyi.lenyomat();
        helyi.proba.sorra_kattint(sor);
        assert_eq!(helyi.lenyomat(), elotte, "{}", tetel.felirat);
        assert!(helyi.nyitva(), "a szürke sor bezárta: {}", tetel.felirat);
        kattintott += 1;
    }
    for (sor, panel) in almenuk {
        helyi.proba.rajzoltak.borrow_mut().clear();
        helyi.proba.sorra_kattint(&sor);
        kattintott += tiltottakra_kattint(helyi, &helyi.proba.panel_sorai(panel))?;
    }
    Ok(kattintott)
}

#[test]
fn a_szurke_tetelre_kattintas_semmit_nem_valtoztat() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let kep = helyi.menut_nyit(kep_kozepe(0))?;
    // a gyökérben a Megjelenítés, a két forgatás (#987), a két almenü, a Tulajdonságok (#905) és a
    // Teljes elérési út másolása (#988) és a Mappa felosztása itt (#1000) él, az albumoknál a Csillagozott képek (#987) mellett 2 sor szürke
    // a Társítás... él (#332), ezért az almenüjében nincs szürke sor
    assert_eq!(tiltottakra_kattint(&helyi, &kep)?, 17 + 2);
    helyi.proba.billentyuzik("Esc")?;
    let mappa = helyi.menut_nyit(helyi.mappasor_kozepe(0))?;
    // a mappa parancsai közül az Összes kijelölése, a Megfordítás és a Keresés a lemezen aktív,
    // a Mappa elrejtése, a gyűjteményeknél öt áthelyezési cél, az Új gyűjtemény, a
    // Mappa rendezése almenü hat pontja (#935) és a Mappaleírás szerkesztése (#968) él
    assert_eq!(
        tiltottakra_kattint(&helyi, &mappa)?,
        20 + 8 + 6 - 4 - 6 - 6 - 1 - 1
    );
    assert!(helyi.megnyitott.borrow().is_empty());
    assert!(helyi.proba.nezet_valasztasok.borrow().is_empty());
    assert!(helyi.proba.mappa_valasztasok.borrow().is_empty());
    Ok(())
}

#[test]
fn az_esc_bezarja_es_nyitott_menunel_a_billentyuparancs_nem_fut() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    for pont in [kep_kozepe(0), helyi.mappasor_kozepe(0)] {
        helyi.menut_nyit(pont)?;
        helyi.proba.billentyuzik("Ctrl+End")?;
        assert!(helyi.proba.konyvtar_szelek.borrow().is_empty());
        assert!(helyi.nyitva());
        helyi.proba.billentyuzik("Esc")?;
        assert_eq!(helyi.proba.nyitott(), -1, "az Esc nem zárta a menüt");
        assert_eq!(helyi.proba.visszak.get(), 0, "az Esc továbbjutott");
    }
    helyi.proba.billentyuzik("Ctrl+End")?;
    assert_eq!(*helyi.proba.konyvtar_szelek.borrow(), [true]);
    Ok(())
}

#[test]
fn a_menun_kivuli_kattintas_zar_es_nem_jut_at() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    // bal gombbal az oldalsáv mappáján: zár, nem választ
    helyi.menut_nyit(kep_kozepe(0))?;
    helyi.bal_kattint(helyi.mappasor_kozepe(0));
    assert_eq!(helyi.proba.nyitott(), -1);
    assert!(helyi.proba.mappa_valasztasok.borrow().is_empty());

    // jobb gombbal: zár, és nem nyit másik menüt
    helyi.menut_nyit(kep_kozepe(0))?;
    helyi.jobb_kattint(helyi.mappasor_kozepe(0));
    assert_eq!(helyi.proba.nyitott(), -1);

    // a menüsor címén is csak zár
    helyi.menut_nyit(kep_kozepe(0))?;
    helyi.proba.sorra_kattint(&helyi.proba.cimek[0].clone());
    assert_eq!(helyi.proba.nyitott(), -1);

    // bezárva a kattintás megint a mappasoré
    helyi.bal_kattint(helyi.mappasor_kozepe(0));
    assert_eq!(*helyi.proba.mappa_valasztasok.borrow(), [0]);
    assert!(helyi.megnyitott.borrow().is_empty());
    Ok(())
}

#[test]
fn a_helyi_menu_utan_a_menusor_menuje_a_sajat_teteleit_mutatja() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let kep = helyi.menut_nyit(kep_kozepe(0))?;
    helyi.sorra_kattint(&kep, "contextMenuAddToAlbum")?;
    helyi.proba.billentyuzik("Esc")?;
    let fajl = helyi.proba.menut_nyit(0)?;
    helyi.proba.keresd(&fajl, "menuFileExit")?;
    assert_eq!(helyi.proba.app.global::<MenuAllapot>().get_al1(), -1);
    Ok(())
}

#[test]
fn a_kepernyokep_a_helyi_menut_nyitva_rajzolja() -> Result<(), String> {
    let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("pr-357-kepernyokep-{}", std::process::id()));
    std::fs::create_dir_all(alap.join("keptar")).map_err(|h| h.to_string())?;
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: alap.join("keptar"),
        gyorstar: alap.join("gyorstar"),
        kimenet: alap.join("nezet.png"),
        szelesseg: SZELES as u32,
        magassag: MAGAS as u32,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_string(),
    };
    let kepek: Result<Vec<_>, String> = ["photoContextMenu", "folderContextMenu"]
        .into_iter()
        .map(|menu| {
            crate::kepernyokep::keszit_menuvel(&cel, Some(menu))?;
            let kep = image::open(&cel.kimenet).map_err(|h| h.to_string())?;
            Ok(kep.into_rgb8())
        })
        .collect();
    std::fs::remove_dir_all(&alap).map_err(|h| h.to_string())?;
    let kepek = kepek?;
    // a panel bal kerete a megnyitás pontján: a kép menüje 310;291-nél, a mappáé x = 60-nál,
    // a második mappasor magasságában
    let keret = image::Rgb([0xa7, 0xa7, 0xa7]);
    assert_eq!(*kepek[0].get_pixel(310, 300), keret);
    assert_eq!(*kepek[1].get_pixel(60, 240), keret);
    // a mappamenü nem az Albumok szakaszon nyílik, hanem lejjebb, a mappasorok között
    assert_ne!(*kepek[1].get_pixel(60, 100), keret);
    assert_ne!(*kepek[1].get_pixel(310, 300), keret);
    // a kép menüjében nincs pipálható tétel: a feliratok a kerethez közel kezdődnek, mint a
    // PicasaPy menüjében, nem a menüsor 24 képpontos pipahelye után
    let menu = &kepek[0];
    let felirat_a_bal_szelen = (0..menu.height())
        .filter(|y| *menu.get_pixel(310, *y) == keret)
        .any(|y| (317..328).any(|x| menu.get_pixel(x, y).0[0] < 0x90));
    assert!(felirat_a_bal_szelen);
    Ok(())
}

#[test]
fn album_nezetben_a_kep_menuje_az_album_teteleit_mutatja_a_modell_szerint() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    helyi.proba.app.set_aktiv_album("alb-nyar".into());
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    let feliratok: Vec<&str> = sorok.iter().map(|r| r.felirat.as_str()).collect();
    assert_eq!(
        feliratok[..kep_album_menu_spec().len()],
        kep_album_menu_spec()
    );
    assert_eq!(feliratok[kep_album_menu_spec().len()..], ["Tulajdonságok"]);

    // a gyökér 29 sora, az album-almenü 4 és a Társítás 1 sora
    let ellenorzott = panelt_ellenoriz_allapottal(
        &helyi,
        &sorok,
        gyokertetelek("photoContextMenu")?,
        true,
        MAGAS,
    )?;
    assert_eq!(ellenorzott, 29 + 4 + 1);

    let (elo, _) = elo_es_pipalt(&helyi);
    let mut vart = tarsitassal_elo();
    vart.remove("contextMenuDelete");
    vart.remove("contextMenuSplitFolder"); // albumban nincs megnyitott mappa
    vart.insert("contextMenuRemoveFromAlbum".to_string());
    vart.insert("contextMenuLocateInPicasa".to_string());
    assert_eq!(elo, vart);
    let azonosito = "contextMenuLocateInPicasa";
    let sor = helyi.proba.keresd(&sorok, azonosito)?;
    assert!(
        !helyi.proba.tetel(sor.panel, sor.sor)?.tiltott,
        "{azonosito}"
    );

    // mappanézetbe visszatérve ismét a mappanézet tételei jelennek meg
    helyi.proba.billentyuzik("Esc")?;
    helyi.proba.app.set_aktiv_album("".into());
    let mappa_sorok = helyi.menut_nyit(kep_kozepe(0))?;
    let mappa_feliratok: Vec<&str> = mappa_sorok.iter().map(|r| r.felirat.as_str()).collect();
    assert_eq!(mappa_feliratok[..kep_menu_spec().len()], kep_menu_spec());
    Ok(())
}

#[path = "helyimenu_felosztas_1000_tesztek.rs"]
mod felosztas_1000;
#[path = "helyimenu_mappa_szin_tesztek.rs"]
mod mappa_szin;
#[path = "helyimenu_szoveg_1086_tesztek.rs"]
mod szoveg_1086;

#[test]
fn az_albumhoz_adas_es_kivetel_valodi_kattintassal_kerest_kuld() -> Result<(), String> {
    use crate::felulet::albumtagsag_felulet::proba_kornyezet;
    use crate::felulet::racs_felulet::FeluletiEsemeny;
    use crate::keptalca::felulet::TalcaEsemeny;
    let helyi = Helyi::uj()?;
    let almenut = |sorok: &[Rajzolt], azon: &str| -> Result<Vec<Rajzolt>, String> {
        helyi.sorra_kattint(sorok, azon)?;
        let sor = helyi.proba.keresd(sorok, azon)?;
        Ok(helyi
            .proba
            .panel_sorai(helyi.proba.tetel(sor.panel, sor.sor)?.almenu))
    };
    drop(proba_kornyezet(&helyi.proba.app));
    helyi
        .proba
        .app
        .set_albumok(ModelRc::new(VecModel::from(Vec::<crate::AlbumElem>::new())));
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    let almenu = almenut(&sorok, "contextMenuAddToAlbum")?;
    let feliratok: Vec<&str> = almenu.iter().map(|r| r.felirat.as_str()).collect();
    assert_eq!(
        feliratok,
        ["Csillagozott képek", "Képernyővédő", "", "Új album…"]
    );
    let uj = helyi.proba.keresd(&almenu, "contextMenuNewAlbum")?;
    assert!(
        !helyi.proba.tetel(uj.panel, uj.sor)?.tiltott,
        "az Új album szürke"
    );
    helyi.proba.billentyuzik("Esc")?;
    let be = proba_kornyezet(&helyi.proba.app);
    let kepek: Vec<PathBuf> = ["a.jpg", "b.jpg"]
        .map(|nev| Path::new("proba").join(nev))
        .to_vec();
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    let almenu = almenut(&sorok, "contextMenuAddToAlbum")?;
    let feliratok: Vec<&str> = almenu.iter().map(|r| r.felirat.as_str()).collect();
    assert_eq!(
        feliratok,
        [
            "Nyár",
            "",
            "Csillagozott képek",
            "Képernyővédő",
            "",
            "Új album…"
        ]
    );
    helyi.sorra_kattint(&almenu, "contextMenuAddToAlbumItem_alb-nyar")?;
    match be.try_recv() {
        Ok(FeluletiEsemeny::Talca(TalcaEsemeny::AlbumhozAd(token, utak))) => {
            assert_eq!((token.as_str(), &utak), ("alb-nyar", &kepek));
        }
        _ => return Err("nem ment ki a hozzáadás kérése".to_owned()),
    }
    helyi.proba.app.set_aktiv_album("alb-nyar".into());
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    helyi.sorra_kattint(&sorok, "contextMenuRemoveFromAlbum")?;
    let helyi_allapot = helyi.proba.app.global::<HelyiMenuAllapot>();
    assert!(
        helyi_allapot.get_album_kivetel_kerdes(),
        "a kivétel nem kért megerősítést"
    );
    helyi.bal_kattint((631.0, 389.0));
    assert!(
        !helyi_allapot.get_album_kivetel_kerdes(),
        "a Mégse nem zárta az ablakot"
    );
    assert!(be.try_recv().is_err(), "a Mégse is kivételt kért");
    for token in ["alb-nyar", "]star"] {
        helyi.proba.app.set_aktiv_album(token.into());
        let sorok = helyi.menut_nyit(kep_kozepe(0))?;
        helyi.sorra_kattint(&sorok, "contextMenuRemoveFromAlbum")?;
        helyi.bal_kattint((486.0, 389.0));
        match be.try_recv() {
            Ok(FeluletiEsemeny::Talca(TalcaEsemeny::AlbumbolKivesz(kert, utak))) => {
                assert_eq!((kert.as_str(), &utak), (token, &kepek));
            }
            _ => return Err(format!("{token}: nem ment ki a kivétel kérése")),
        }
    }
    Ok(())
}
