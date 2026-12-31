//! A saját mappagyűjtemények listája (#904), a PicasaPy `custom_collections.py` tiszta
//! függvényei. A mappák tagsága a `.picasa.ini`-jükben él; itt csak a nevek, a sorrendjük, a
//! fejlécek csukott állapota, a névszabályok és a menütételek jelentése van.

use std::collections::{BTreeMap, HashSet};

use pr_ini::folder_category::{
    is_custom_collection_category, EXPORTED_PICTURES_CATEGORY, FOLDERS_ON_DISK_CATEGORY,
    HIDDEN_FOLDERS_CATEGORY, OTHER_STUFF_CATEGORY, PROJECTS_CATEGORY, WEB_ALBUMS_CATEGORY,
};

use crate::gyorscimke_beallitas::casefold;

/// Egy saját gyűjtemény a mappalistán.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gyujtemeny {
    pub(crate) nev: String,
    /// A fejléce alatti mappasorok el vannak rejtve.
    pub(crate) csukott: bool,
    /// A mappái képei nem látszanak a rácsban (PicasaPy `setCollectionClosed`).
    pub(crate) bezart: bool,
    /// Csak a mappák besorolásában talált név, amellyel a felhasználó még nem foglalkozott:
    /// mappa nélkül nem látszik.
    pub(crate) talalt: bool,
}

/// Az eredeti Picasa két névhibája.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NevHiba {
    Ervenytelen,
    Foglalt,
}

/// Amit egy gyűjteményes menütétel kér.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuMuvelet {
    /// A mappa besorolása; `None` a Mappák gyűjtemény (a besorolás törlése).
    Athelyezes(Option<String>),
    Uj,
    Atnevezes,
    Torles,
    /// A „Mappa elrejtése" tétel: a rejtett mappát visszahozza, a többit elrejti.
    Elrejtes,
}

/// A beépített gyűjtemények menübeli nevei és `.picasa.ini`-értékei (a Mappáknak nincs értéke).
const BEEPITETT: [(&str, Option<&str>); 6] = [
    ("Exported Pictures", Some(EXPORTED_PICTURES_CATEGORY)),
    ("Folders", None),
    ("Hidden Folders", Some(HIDDEN_FOLDERS_CATEGORY)),
    ("Other Stuff", Some(OTHER_STUFF_CATEGORY)),
    ("Projects", Some(PROJECTS_CATEGORY)),
    ("Web Albums", Some(WEB_ALBUMS_CATEGORY)),
];

const BEEPITETT_TETEL: &str = "folderContextMenuMoveToCollectionBuiltin_";
/// A saját gyűjtemény menütételének előtagja (PicasaPy `objectName`).
pub(crate) const SAJAT_TETEL: &str = "folderContextMenuMoveToCollectionItem_";

/// A nevek összehasonlító alakja.
pub(crate) fn kulcs(nev: &str) -> String {
    casefold(nev)
}

/// Igaz, ha a besorolás a nevű saját gyűjteményt jelenti. A beépített besorolás akkor sem tag, ha
/// a felhasználó ugyanilyen nevű gyűjteményt hozott létre: annak törlése vagy átnevezése nem
/// nyúlhat a beépített szakasz mappáihoz (mért PicasaPy).
pub(crate) fn tagja(kategoria: Option<&str>, nev: &str) -> bool {
    is_custom_collection_category(kategoria) && kategoria.is_some_and(|k| kulcs(k) == kulcs(nev))
}

/// A levágott, elfogadható név, vagy a hiba. Az `atnevezett` az átnevezés alatt álló gyűjtemény:
/// a saját neve nem ütközés.
pub(crate) fn nev_ellenorzes(
    lista: &[Gyujtemeny],
    nev: &str,
    atnevezett: Option<&str>,
) -> Result<String, NevHiba> {
    let nev = nev.trim();
    // a beépített nevet a PicasaPy is elfogadja; a besorolásnál a beépített célt jelenti
    if nev.is_empty() {
        return Err(NevHiba::Ervenytelen);
    }
    let foglalt = lista
        .iter()
        .any(|gy| kulcs(&gy.nev) == kulcs(nev) && Some(gy.nev.as_str()) != atnevezett);
    if foglalt {
        return Err(NevHiba::Foglalt);
    }
    Ok(nev.to_owned())
}

/// A tárolt definíciók a sorrendjükben, utánuk a mappákban talált, még nem ismert gyűjtemények
/// (PicasaPy `merge_custom_collections`).
pub(crate) fn egyesit<'a>(
    definiciok: &[Gyujtemeny],
    talalt_kategoriak: impl Iterator<Item = &'a str>,
) -> Vec<Gyujtemeny> {
    let mut ismert = HashSet::new();
    let mut eredmeny: Vec<Gyujtemeny> = definiciok
        .iter()
        .filter(|gy| ismert.insert(kulcs(&gy.nev)))
        .cloned()
        .collect();
    let mut ujak = BTreeMap::new();
    for nev in talalt_kategoriak.filter(|nev| is_custom_collection_category(Some(nev))) {
        if !ismert.contains(&kulcs(nev)) {
            ujak.entry(kulcs(nev)).or_insert_with(|| nev.to_owned());
        }
    }
    eredmeny.extend(ujak.into_values().map(|nev| Gyujtemeny {
        nev,
        csukott: false,
        bezart: false,
        talalt: true,
    }));
    eredmeny
}

/// A lista egy beállításérték: a fájl soralapú, ezért az elválasztó és a sortörés kódolt.
pub(crate) fn kodol(lista: &[Gyujtemeny]) -> String {
    lista
        .iter()
        .map(|gy| {
            let nev = gy
                .nev
                .replace('%', "%25")
                .replace('|', "%7C")
                .replace('\n', "%0A")
                .replace('\r', "%0D");
            let jel = |igaz: bool| if igaz { '1' } else { '0' };
            // a talált név sosem csukott: a jele a csukott helyén áll
            let elso = if gy.talalt { 't' } else { jel(gy.csukott) };
            format!("{elso}{}{nev}", jel(gy.bezart))
        })
        .collect::<Vec<_>>()
        .join("|")
}

pub(crate) fn dekodol(ertek: &str) -> Vec<Gyujtemeny> {
    ertek
        .split('|')
        .filter_map(|elem| {
            let mut jelek = elem.chars();
            let elso = jelek.next()?;
            let (csukott, talalt) = (elso == '1', elso == 't');
            let bezart = jelek.next()? == '1';
            let nev = jelek
                .as_str()
                .replace("%7C", "|")
                .replace("%0A", "\n")
                .replace("%0D", "\r")
                .replace("%25", "%");
            (!nev.is_empty()).then_some(Gyujtemeny {
                nev,
                csukott,
                bezart,
                talalt,
            })
        })
        .collect()
}

pub(crate) fn hozzaad(lista: &[Gyujtemeny], nev: &str) -> Vec<Gyujtemeny> {
    let mut uj = lista.to_vec();
    uj.push(Gyujtemeny {
        nev: nev.to_owned(),
        csukott: false,
        bezart: false,
        talalt: false,
    });
    egyesit(&uj, std::iter::empty())
}

pub(crate) fn atnevez(lista: &[Gyujtemeny], regi: &str, uj: &str) -> Vec<Gyujtemeny> {
    lista
        .iter()
        .map(|gy| match kulcs(&gy.nev) == kulcs(regi) {
            true => Gyujtemeny {
                nev: uj.to_owned(),
                // a csukottság a névhez tartozik, a bezárt állapot az átnevezést is túléli
                csukott: false,
                talalt: false,
                ..gy.clone()
            },
            false => gy.clone(),
        })
        .collect()
}

pub(crate) fn torol(lista: &[Gyujtemeny], nev: &str) -> Vec<Gyujtemeny> {
    lista
        .iter()
        .filter(|gy| kulcs(&gy.nev) != kulcs(nev))
        .cloned()
        .collect()
}

/// A nevű gyűjtemény(ek) módosítva, a többi változatlan.
fn modositva(
    lista: &[Gyujtemeny],
    nev: &str,
    modosit: impl Fn(&Gyujtemeny) -> Gyujtemeny,
) -> Vec<Gyujtemeny> {
    lista
        .iter()
        .map(|gy| match kulcs(&gy.nev) == kulcs(nev) {
            true => modosit(gy),
            false => gy.clone(),
        })
        .collect()
}

/// A fejléc becsukása a talált nevet nem teszi definícióvá: a PicasaPy ezt csak
/// memóriában tartja, nevet nem ment hozzá.
pub(crate) fn csukott_beallit(lista: &[Gyujtemeny], nev: &str, csukott: bool) -> Vec<Gyujtemeny> {
    modositva(lista, nev, |gy| Gyujtemeny {
        csukott,
        ..gy.clone()
    })
}

pub(crate) fn bezart_beallit(lista: &[Gyujtemeny], nev: &str, bezart: bool) -> Vec<Gyujtemeny> {
    modositva(lista, nev, |gy| Gyujtemeny {
        bezart,
        talalt: false,
        ..gy.clone()
    })
}

/// A talált nevek is definícióvá válnak: a PicasaPy minden saját művelete az egyesített listát menti.
pub(crate) fn rogzitve(lista: &[Gyujtemeny]) -> Vec<Gyujtemeny> {
    lista
        .iter()
        .map(|gy| Gyujtemeny {
            talalt: false,
            ..gy.clone()
        })
        .collect()
}

/// A mappa besorolásának menübeli neve (PicasaPy `folderCollectionName`).
pub(crate) fn menu_nev(kategoria: &str) -> String {
    if kategoria.is_empty() || kulcs(kategoria) == kulcs(FOLDERS_ON_DISK_CATEGORY) {
        return "Folders".to_owned();
    }
    BEEPITETT
        .iter()
        .find(|(_, ertek)| ertek.is_some_and(|ertek| kulcs(ertek) == kulcs(kategoria)))
        .map_or_else(|| kategoria.to_owned(), |(menu, _)| (*menu).to_owned())
}

/// A gyűjtemény nevéhez tartozó besorolás (PicasaPy `moveFolderToCollection`): a beépített angol
/// név a beépített célt jelenti, `None` a Mappák (a besorolás törlése).
pub(crate) fn nev_besorolasa(nev: &str) -> Option<String> {
    BEEPITETT
        .iter()
        .find(|(menu, _)| kulcs(menu) == kulcs(nev))
        .map_or_else(
            || Some(nev.to_owned()),
            |(_, ertek)| ertek.map(str::to_owned),
        )
}

/// A menütétel művelete. Az Exportált képek és a Webalbumok besorolás a mappa helyén nem
/// változtat, de a `.picasa.ini`-be bekerül, mint a PicasaPy-ban.
pub(crate) fn menu_muvelet(azonosito: &str) -> Option<MenuMuvelet> {
    if let Some(nev) = azonosito.strip_prefix(SAJAT_TETEL) {
        return Some(MenuMuvelet::Athelyezes(nev_besorolasa(nev)));
    }
    if let Some(nev) = azonosito.strip_prefix(BEEPITETT_TETEL) {
        let tomor = |szoveg: &str| szoveg.replace(' ', "");
        return BEEPITETT
            .iter()
            .find(|(menu, _)| tomor(menu) == nev)
            .map(|(_, ertek)| MenuMuvelet::Athelyezes(ertek.map(str::to_owned)));
    }
    match azonosito {
        "folderContextMenuNewCollection" => Some(MenuMuvelet::Uj),
        "collectionMenuRename" => Some(MenuMuvelet::Atnevezes),
        "collectionMenuRemove" => Some(MenuMuvelet::Torles),
        "folderMenuHideFolder" => Some(MenuMuvelet::Elrejtes),
        _ => None,
    }
}

/// Rejtett-e a mappa a besorolása szerint.
pub(crate) fn rejtett_besorolas(kategoria: &str) -> bool {
    kulcs(kategoria) == kulcs(HIDDEN_FOLDERS_CATEGORY)
}

/// Pipás-e az áthelyezés tétele a mappa mostani besorolásánál (PicasaPy `folderCollectionName`).
pub(crate) fn menu_pipalt(azonosito: &str, kategoria: &str) -> bool {
    matches!(
        menu_muvelet(azonosito),
        Some(MenuMuvelet::Athelyezes(cel))
            if kulcs(&menu_nev(cel.as_deref().unwrap_or(""))) == kulcs(&menu_nev(kategoria))
    )
}

/// Kattintható-e a művelet: a gyűjtemény fejlécén a gyűjtemény kezelhető, a mappán a
/// besorolása, a mostani gyűjteményébe pedig nem helyezhető át újra. A rejtett mappa tételei is
/// élnek, mint a PicasaPy-ban; az áthelyezést maga a művelet utasítja el (`hidden-move`).
pub(crate) fn menu_engedelyezett(muvelet: &MenuMuvelet, kategoria: &str, fejlec: bool) -> bool {
    match muvelet {
        MenuMuvelet::Athelyezes(cel) => {
            !fejlec && kulcs(&menu_nev(cel.as_deref().unwrap_or(""))) != kulcs(&menu_nev(kategoria))
        }
        MenuMuvelet::Uj => !fejlec,
        MenuMuvelet::Elrejtes => !fejlec,
        MenuMuvelet::Atnevezes | MenuMuvelet::Torles => fejlec,
    }
}

/// A névkérő hibaüzenete.
pub(crate) fn nev_hiba_szovege(hiba: NevHiba, nev: &str) -> String {
    match hiba {
        NevHiba::Ervenytelen => format!("A(z) „{nev}” nem érvényes gyűjteménynév"),
        NevHiba::Foglalt => format!("Már van „{nev}” nevű gyűjteményed."),
    }
}

#[cfg(test)]
#[path = "gyujtemeny_lista_tesztek.rs"]
mod tesztek;
