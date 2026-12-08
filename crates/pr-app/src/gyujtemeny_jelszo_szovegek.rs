//! A jelszópárbeszéd feliratai. Az angol alak és a magyar fordítás a PicasaPy párbeszédéé
//! (a gombfeliratból a gyorsbillentyű `&` jele kimarad); a [`NINCS_JELSZO`] az eredeti Picasa
//! üzenete, mindkét nyelven.

/// Rögzített felirat angol és magyar alakban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Felirat {
    pub angol: &'static str,
    pub magyar: &'static str,
}

const fn felirat(angol: &'static str, magyar: &'static str) -> Felirat {
    Felirat { angol, magyar }
}

/// A párbeszéd címe.
pub const CIM: Felirat = felirat("Password Entry", "Jelszó megadása");
/// A kérdés jelszó megadásakor és cseréjekor.
pub const KERDES_HASZNALAT: Felirat = felirat(
    "Please enter a password to use for this collection",
    "Adja meg a gyűjteményhez használt jelszót",
);
/// A kérdés a jelszavas gyűjtemény megnyitásakor.
pub const KERDES_MEGNYITAS: Felirat = felirat(
    "Please enter a password to open this collection",
    "Adja meg a gyűjtemény megnyitásához szükséges jelszót",
);
/// Az ismétlő mező halvány súgója.
pub const ELLENORZES_SUGO: Felirat =
    felirat("Please verify your password", "Ellenőrizze a jelszavát");
/// A két új mező eltérése.
pub const NEM_EGYEZNEK: Felirat =
    felirat("The passwords did not match.", "A jelszavak nem egyeztek.");
/// Jelszó megadása vagy módosítása.
pub const GOMB_MEGADAS: Felirat =
    felirat("Add/Change a password...", "Jelszó megadása/módosítása...");
/// A jelszó eltávolítása.
pub const GOMB_TORLES: Felirat = felirat("Remove the password", "A jelszó törlése");
/// A gyűjtemény megnyitása.
pub const GOMB_MEGNYITAS: Felirat = felirat("Open", "Megnyitás");
pub const GOMB_MEGSE: Felirat = felirat("Cancel", "Mégse");
/// Az erősebb védelem jelölője.
pub const KAPCSOLO_EROSEBB: Felirat = felirat(
    "Stronger protection (Picasa cannot open it)",
    "Erősebb védelem (a Picasa nem nyitja meg)",
);
/// A rejtett mappák jelszavának hatóköre.
pub const HATOKOR_FIGYELMEZTETES: Felirat = felirat(
    "This only hides the folders inside PicasaPy. The files stay on the disk and can be opened \
     with any file manager.",
    "Ez csak a PicasaPy-n belül rejti el a mappákat. A fájlok a lemezen maradnak, és bármelyik \
     fájlkezelővel megnyithatók.",
);
/// Az üres új jelszó eredménye.
pub const NINCS_JELSZO: Felirat = felirat("There is no password now.", "Jelenleg nincs jelszó.");
/// A jelszóajánlat címe.
pub const AJANLAT_CIM: Felirat = felirat("Add Password", "Jelszó hozzáadása");
/// A jelszóajánlat kérdése.
pub const AJANLAT_UZENET: Felirat = felirat(
    "The \"Hidden Folders\" collection is not currently password protected.\nWould you like to \
     add a password now?",
    "A \"Rejtett mappák\" gyűjteményt jelenleg nem védi jelszó.\nSzeretne most megadni egy \
     jelszót?",
);
/// Az ajánlatot elfogadó gomb.
pub const AJANLAT_IGEN: Felirat = felirat("Add Password", "Jelszó hozzáadása");
/// Az ajánlatot elutasító gomb.
pub const AJANLAT_NEM: Felirat = felirat("Don't Add Password", "Jelszó hozzáadásának mellőzése");
/// Az ajánlat „ne kérdezze újra” jelölője.
pub const AJANLAT_NE_KERDEZZE: Felirat = felirat("Do not ask me again.", "Ne kérdezzen újra.");
