//! A geotag-törlési és helymódosítási megerősítő párbeszédek szövegei (#334).
//!
//! Forrás: `docs/specs/picasa-helyek-panel.md` 2., 3. és 5.3. pont, valamint a futtatott
//! PicasaPy `MainDialogs.qml`, `ConfirmDialog.qml` és `picasapy_hu.ts`
//! (`tests/helyek_megerosites_meres.py`).

/// Nyelv a párbeszéd-feliratok lekérdezéséhez.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Nyelv {
    /// Angol forrásnyelv.
    Angol,
    /// Magyar fordítás.
    Magyar,
}

/// Kétnyelvű statikus felirat.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Szoveg {
    /// Angol szöveg (`qsTr` forrása).
    pub angol: &'static str,
    /// Magyar szöveg (`picasapy_hu.ts` fordítása).
    pub magyar: &'static str,
}

impl Szoveg {
    /// A felirat a kért nyelven.
    #[must_use]
    pub const fn nyelven(self, nyelv: Nyelv) -> &'static str {
        match nyelv {
            Nyelv::Angol => self.angol,
            Nyelv::Magyar => self.magyar,
        }
    }
}

const fn sz(angol: &'static str, magyar: &'static str) -> Szoveg {
    Szoveg { angol, magyar }
}

pub const URES_CIM: Szoveg = sz("", "");
pub const TORLES_CIM: Szoveg = sz("Clear Geotags", "Geocímkék törlése");
pub const MODOSITAS_CIM: Szoveg = sz("Change Location", "Hely módosítása");

pub const IGEN: Szoveg = sz("Yes", "Igen");
pub const NEM: Szoveg = sz("No", "Nem");
pub const MEGSE: Szoveg = sz("Cancel", "Mégse");
pub const OK_ZAROJELBEN: Szoveg = sz("(OK)", "(OK)");
pub const NE_KERDEZZE: Szoveg = sz("Do not ask again", "Ne kérdezze meg újra");

/// `ClearGeoTag::warn` (a teljes erőforrás-szöveg tartalmazza a záró `OK to proceed?` kérdést).
pub const MENU_TORLES_UZENET: Szoveg = sz(
    "You are about to erase all geographic location information (i.e., latitude and longitude) from the selected photos.\n\nOK to proceed?",
    "Törölni készül a kijelölt fotók összes, földrajzi helyre utaló adatát (a szélességet és a hosszúságot).\n\nFolytatja?",
);

/// `GeoPanel::geotag_warning_clear` sablon (`%1` = geocímkézett elemek száma).
pub const PANEL_TORLES_UZENET: Szoveg = sz(
    "You have more than a few items selected.\n\nAre you sure you want to clear the locations for all %1 items?",
    "Több elemet is kijelölt.\n\nBiztosan törölni szeretné az összes (%1) elem helyét?",
);

/// `GeoPanel::geotag_warning_change` sablon (`%1` = teljes kijelölés elemszáma).
pub const MODOSITAS_UZENET: Szoveg = sz(
    "You have more than a few items selected.\n\nAre you sure you want to change the location of all %1 items?",
    "Több elemet is kijelölt.\n\nBiztosan módosítani szeretné az összes (%1) elem helyét?",
);

pub const EJTES_ATHELYEZ_EGY: Szoveg = sz("Move photo here?", "Áthelyezi ide a képet?");
pub const EJTES_ATHELYEZ_TOBB: Szoveg =
    sz("Move %d photos here?", "Áthelyezi ide mind a %d képet?");
pub const EJTES_TESZ_EGY: Szoveg = sz("Put photo here?", "Ide teszi a képet?");
pub const EJTES_TESZ_TOBB: Szoveg = sz("Put %d photos here?", "Ide teszi mind a %d képet?");
