//! A képtálca feliratai, súgói és párbeszédszövegei (`docs/specs/picasa-keptalca.md`
//! 2., 4. és 5. pont).

/// A képtálca bal oldali paneljének négy alvezérlője (`docs/specs/picasa-keptalca.md` 2. pont).
/// A gombokon nincs felirat, csak ikon és súgószöveg.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScratchVezerlo {
    pub azonosito: &'static str,
    pub van_gombfelirat: bool,
    pub felirat_angol: &'static str,
    pub felirat_magyar: &'static str,
    pub sugo_angol: &'static str,
    pub sugo_magyar: &'static str,
}

/// A négy alvezérlő adatai a spec 2. pontja alapján.
pub const SCRATCH_VEZERLOK: [ScratchVezerlo; 4] = [
    ScratchVezerlo {
        azonosito: "thumbui/scratchlabel",
        van_gombfelirat: false,
        felirat_angol: "Selection",
        felirat_magyar: "Kijelölés",
        sugo_angol: "",
        sugo_magyar: "",
    },
    ScratchVezerlo {
        azonosito: "thumbui/scratchhold",
        van_gombfelirat: false,
        felirat_angol: "",
        felirat_magyar: "",
        sugo_angol: "Hold selected items",
        sugo_magyar: "Kijelölt elemek megőrzése",
    },
    ScratchVezerlo {
        azonosito: "thumbui/scratchclear",
        van_gombfelirat: false,
        felirat_angol: "",
        felirat_magyar: "",
        sugo_angol: "Clear items from the selection",
        sugo_magyar: "Elemek eltávolítása a kijelölésből",
    },
    ScratchVezerlo {
        azonosito: "thumbui/addtobuttcon",
        van_gombfelirat: false,
        felirat_angol: "",
        felirat_magyar: "",
        sugo_angol: "Add selected items to an Album",
        sugo_magyar: "Kijelölt elemek hozzáadása albumhoz",
    },
];

pub const TELJES_URITES_KERDES_ANGOL: &str =
    "This will clear your entire tray. Are you sure you want to do this?";
pub const TELJES_URITES_KERDES_MAGYAR: &str =
    "Ezzel a művelettel a teljes tálcát kiüríti. Biztosan ezt szeretné tenni?";
pub const TELJES_URITES_IGEN_ANGOL: &str = "Clear Tray";
pub const TELJES_URITES_IGEN_MAGYAR: &str = "Törlés a tálcáról";
pub const REGI_ELEMEK_URITES_KERDES_ANGOL: &str =
    "Would you like to clear your old held items from the tray?";
pub const REGI_ELEMEK_URITES_KERDES_MAGYAR: &str =
    "El szeretné távolítani a tálcán régóta tárolt elemeket?";
pub const REGI_ELEMEK_URITES_IGEN_ANGOL: &str = "Clear Tray";
pub const REGI_ELEMEK_URITES_IGEN_MAGYAR: &str = "Törlés a tálcáról";
pub const REGI_ELEMEK_URITES_NEM_ANGOL: &str = "Don't Clear";
pub const REGI_ELEMEK_URITES_NEM_MAGYAR: &str = "Törlés mellőzése";
pub const ORFELTETEL_UZENET_ANGOL: &str = "You must have images in the Picture Tray to do this.";
pub const ORFELTETEL_UZENET_MAGYAR: &str =
    "A művelet elvégzéséhez a képtálcán elemeknek kell lenniük.";
