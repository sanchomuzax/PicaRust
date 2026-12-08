//! A Mappakezelő kérdéseinek, elutasításainak, gombjainak és súgójának szövegei (#335).
//!
//! Forrás a futó PicasaPy angol szövege és magyar szótára. A három kérdés magyar alakja a
//! `docs/specs/picasa-mappakezelo.md` 6. szakaszának szövege, a program neve helyén `PicasaPy`.
//! A `%1` az útvonal helyőrzője.

/// Rögzített szöveg angol és magyar alakban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Felirat {
    pub angol: &'static str,
    pub magyar: &'static str,
}

/// Összeállított szöveg angol és magyar alakban.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uzenet {
    pub angol: String,
    pub magyar: String,
}

impl Felirat {
    /// A `%1` helyőrző kitöltése mindkét nyelven.
    #[must_use]
    pub fn behelyettesitve(self, ertek: &str) -> Uzenet {
        Uzenet {
            angol: self.angol.replace("%1", ertek),
            magyar: self.magyar.replace("%1", ertek),
        }
    }
}

const fn felirat(angol: &'static str, magyar: &'static str) -> Felirat {
    Felirat { angol, magyar }
}

pub const KERDES_TELJES_MEGHAJTO: Felirat = felirat(
    "Watching an entire drive can slow down the system. It would be better to select several \
     sub-folders. Are you sure you want to do this?",
    "Egy teljes meghajtó figyelése lelassíthatja a rendszert. Jobb lenne több almappát \
     kiválasztani. Biztosan ezt kívánja tenni?",
);
pub const KERDES_FIGYELT_ELTAVOLITAS: Felirat = felirat(
    "If you remove a watched folder, new items that you add to that folder on disk will not be \
     automatically added to PicasaPy. Are you sure you want to do this?",
    "Ha egy figyelt mappát eltávolít, a lemezen oda mentett új fájlokat a PicasaPy nem veszi fel \
     automatikusan. Biztosan ezt szeretné?",
);
pub const KERDES_ARC_KIZARAS: Felirat = felirat(
    "Are you sure you want to remove all faces and name tags from excluded folders?",
    "Biztosan eltávolítja az összes arcot és névcímkét a kihagyott mappákból?",
);

pub(super) const ELUTASITAS_MAR_FIGYELT: Felirat = felirat(
    "This folder is already being watched:\n%1",
    "Ezt a mappát már figyeli a program:\n%1",
);
pub(super) const ELUTASITAS_NEM_MAPPA: Felirat = felirat(
    "This folder cannot be opened:\n%1",
    "Ez a mappa nem nyitható meg:\n%1",
);
pub(super) const ELUTASITAS_NEM_VEHETO: Felirat = felirat(
    "The folder could not be added:\n%1",
    "A mappát nem sikerült hozzáadni:\n%1",
);

pub const GOMB_IGEN: Felirat = felirat("Yes", "Igen");
pub const GOMB_NEM: Felirat = felirat("No", "Nem");
pub const GOMB_OK: Felirat = felirat("OK", "OK");
pub const GOMB_MEGSE: Felirat = felirat("Cancel", "Mégse");
pub const GOMB_SUGO: Felirat = felirat("Help", "Súgó");
pub const GOMB_BEZAR: Felirat = felirat("Close", "Bezárás");
pub const JELOLO_NE_KERDEZZE: Felirat = felirat("Do not ask again", "Ne kérdezze meg újra");

/// Az elutasító ablak egyik látható gombja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ErtesitesGomb {
    pub azonosito: ErtesitesGombAzonosito,
    pub felirat: Felirat,
}

/// Az elutasító ablak QML-gombja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErtesitesGombAzonosito {
    Ok,
}

impl ErtesitesGombAzonosito {
    /// A futó PicasaPy vezérlőazonosítója.
    #[must_use]
    pub const fn qml_azonosito(self) -> &'static str {
        match self {
            Self::Ok => "YesButton",
        }
    }
}

/// Az elutasító ablak egyetlen, tájékoztató OK gombja.
pub const ERTESITES_GOMBOK: [ErtesitesGomb; 1] = [ErtesitesGomb {
    azonosito: ErtesitesGombAzonosito::Ok,
    felirat: GOMB_OK,
}];

/// A párbeszéd alsó gombsora, balról jobbra.
pub const PARBESZED_GOMBOK: [Felirat; 3] = [GOMB_OK, GOMB_MEGSE, GOMB_SUGO];

pub const SUGO_CIM: Felirat = felirat("Folder Manager - Help", "Mappakezelő - Súgó");
pub const SUGO_SZOVEG: Felirat = felirat(
    "Scan Always keeps watching the folder: pictures you add to it later show up on their own.\n\n\
     Scan Once takes the pictures that are in the folder now and then forgets about it.\n\n\
     Remove from PicasaPy takes the folder out of your library. The pictures stay on your disk.\n\n\
     Face detection is separate: you can watch a folder and still keep faces in it out of the \
     library.",
    "A „Keresés mindig\" tovább figyeli a mappát: a később bele tett képek maguktól \
     megjelennek.\n\nA „Keresés egyszer\" a most a mappában lévő képeket veszi át, utána \
     elfelejti a mappát.\n\nAz „Eltávolítás a PicasaPy-ból\" kiveszi a mappát a könyvtárból. A \
     képek a lemezen maradnak.\n\nAz arcfelismerés ettől független: egy mappa lehet figyelt úgy \
     is, hogy az arcokat kihagyja a könyvtárból.",
);
