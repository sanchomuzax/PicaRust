//! A geotagok törlésének és a hely módosításának megerősítő párbeszédei (#334).
//!
//! Mérce: `docs/specs/picasa-helyek-panel.md` 2., 3. és 5.3. pontja; ahol a spec hallgat, a
//! futtatott PicasaPy `MainDialogs.qml`, `ConfirmDialog.qml` és `geo_controller.py`
//! (`tests/helyek_megerosites_meres.py`).
//!
//! A modell kizárólag memóriában dolgozik: lemezre nem ír és lemezről nem olvas.
//!
//! # Eltérések és megjegyzések a spec és a PicasaPy között
//!
//! - A menübeli törlésnél (`clearGeotagConfirm`) a spec 2. pontja `Igen/Nem` gombokat ír és csak az
//!   első mondatot idézi; a `ClearGeoTag::warn` teljes erőforrása és a `MainDialogs.qml` tartalmazza
//!   a `\n\nOK to proceed?` sort is, valamint a `ConfirmDialog` harmadik (`Cancel`) gombját és a
//!   `Do not ask again` (`"clearGeotag"`) jelölőt.
//! - A térképre ejtés (`dropGeotagConfirm`) magyar szövegéről a spec 5.3 hallgat; a modell a
//!   futtatott PicasaPy `picasapy_hu.ts` fordítását adja (`"Áthelyezi ide..."` / `"Ide teszi..."`).
//! - A `panelClearGeotagConfirm` küszöbszámlálója a PicasaPy `GeoMixin.geotaggedCount` szerint
//!   csak a `.picasa.ini` `geotag=` bejegyzéssel jelölt képeket számolja (`van_geotag`).

#[path = "helyek_megerosites_szovegek.rs"]
pub mod szovegek;

pub use szovegek::{Nyelv, Szoveg};

/// A hely módosításának megerősítési küszöbe (`GeoPanel::geotag_warning_change`, `0x00652585`).
/// Ennél több kijelölt elemnél nyílik megerősítő párbeszéd.
pub const HELY_MODOSITAS_KUSZOB: usize = 20;

/// A panelbeli geotag-törlés megerősítési küszöbe (`GeoPanel::geotag_warning_clear`, `0x006527ad`).
/// Ennél több geocímkézett elemnél nyílik megerősítő párbeszéd.
pub const HELY_TORLES_KUSZOB: usize = 5;

/// Egy kijelölt kép helyadata a megerősítés eldöntéséhez.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KepHely {
    /// A kép sora a rácsban.
    pub sor: usize,
    /// Igaz, ha a képhez tartozik `.picasa.ini` `geotag=` érték (PicasaPy `_van_geo`).
    pub van_geotag: bool,
}

impl KepHely {
    /// Új képleíró létrehozása.
    #[must_use]
    pub const fn uj(sor: usize, van_geotag: bool) -> Self {
        Self { sor, van_geotag }
    }
}

/// A négy geotag- és helyművelet a `MainDialogs.qml` és a spec szerint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HelyMuvelet {
    /// `Tools -> Geotag -> Clear Geotags` (`clearGeotagConfirm`, `ClearGeoTag::warn`).
    MenuGeotagTorles,
    /// A Helyek panel törlőgombja vagy a jelölőbuborék törlése
    /// (`panelClearGeotagConfirm`, `GeoPanel::geotag_warning_clear`).
    PanelGeotagTorles,
    /// A Helyek panel térképre kattintása (`setGeotagConfirm`, `GeoPanel::geotag_warning_change`).
    PanelHelyBeallitas {
        /// A választott szélességi fok.
        szelesseg: f64,
        /// A választott hosszúsági fok.
        hosszusag: f64,
    },
    /// Képek ejtése a Helyek panel térképére (`dropGeotagConfirm`).
    TerkepreEjtes {
        /// Az ejtési pont szélességi foka.
        szelesseg: f64,
        /// Az ejtési pont hosszúsági foka.
        hosszusag: f64,
    },
}

/// A `ConfirmDialog` elnyomható döntéskulcsai (`confirm/<kulcs>/remember`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DontesKulcs {
    /// A menübeli geocímke-törlés (`"clearGeotag"`).
    ClearGeotag,
    /// A panelbeli geocímke-törlés (`"panelClearGeotag"`).
    PanelClearGeotag,
    /// A panelbeli helymódosítás (`"setGeotag"`).
    SetGeotag,
}

impl DontesKulcs {
    /// A `QSettings` / beállítás-tár szerinti kulcsnév.
    #[must_use]
    pub const fn kulcs(self) -> &'static str {
        match self {
            Self::ClearGeotag => "clearGeotag",
            Self::PanelClearGeotag => "panelClearGeotag",
            Self::SetGeotag => "setGeotag",
        }
    }
}

/// A `confirmSettings`-ből kiolvasott „Ne kérdezze meg újra” elnyomási állapotok.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ElnyomottKerdesek {
    pub clear_geotag: bool,
    pub panel_clear_geotag: bool,
    pub set_geotag: bool,
}

impl ElnyomottKerdesek {
    /// Igaz, ha az adott döntéskulcs el van nyomva.
    #[must_use]
    pub const fn elnyomva(&self, kulcs: DontesKulcs) -> bool {
        match kulcs {
            DontesKulcs::ClearGeotag => self.clear_geotag,
            DontesKulcs::PanelClearGeotag => self.panel_clear_geotag,
            DontesKulcs::SetGeotag => self.set_geotag,
        }
    }

    /// Beállítja a döntéskulcs elnyomását.
    pub fn beallit(&mut self, kulcs: DontesKulcs, ertek: bool) {
        match kulcs {
            DontesKulcs::ClearGeotag => self.clear_geotag = ertek,
            DontesKulcs::PanelClearGeotag => self.panel_clear_geotag = ertek,
            DontesKulcs::SetGeotag => self.set_geotag = ertek,
        }
    }
}

/// A geotag-törlés kiindulópontja (a spec 2. pontja különválasztja a menüt és a panelt).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TorlesForras {
    /// `Eszközök -> Geocímke -> Geocímkék törlése` (`ClearGeoTag::warn`).
    Menu,
    /// A Helyek panel törlőgombja vagy jelölőbuborékja (`cleargeotag:`).
    Panel,
}

/// A választás vagy közvetlen indítás után végrehajtandó művelet.
#[derive(Clone, Debug, PartialEq)]
pub enum Teendo {
    /// Nincs teendő (üres kijelölés, elutasítás vagy megszakítás).
    Semmi,
    /// A kijelölt sorok `geotag` adatának törlése (`clearGeotagRows`).
    GeotagTorles {
        /// A kijelölt képek rácssorai.
        sorok: Vec<usize>,
        /// Melyik útról indult (menü vagy Helyek panel).
        forras: TorlesForras,
    },
    /// A kijelölt sorok helyének beállítása (`setGeotagRows`).
    HelyBeallitas {
        /// A kijelölt képek rácssorai.
        sorok: Vec<usize>,
        /// A beállítandó szélességi fok.
        szelesseg: f64,
        /// A beállítandó hosszúsági fok.
        hosszusag: f64,
    },
}

/// A megnyíló párbeszéd fajtája a `MainDialogs.qml` azonosítói szerint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParbeszedFajta {
    ClearGeotagConfirm,
    PanelClearGeotagConfirm,
    SetGeotagConfirm,
    DropGeotagConfirm,
}

/// A párbeszédben választható gomb-műveletek.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Valasz {
    /// Elfogadás (`Yes` vagy `(OK)`).
    Elfogad,
    /// Elutasítás (`No`; a `dropGeotagConfirm` nem kínálja).
    Elutasit,
    /// Megszakítás (`Cancel` vagy párbeszéd bezárása).
    Megse,
}

/// Egy megjelenített gomb leírása.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParbeszedGomb {
    /// A gombhoz tartozó válasz.
    pub valasz: Valasz,
    /// A gomb felirata angolul és magyarul.
    pub felirat: Szoveg,
}

/// A párbeszéd lezárása utáni eredmény (a modell lemezre nem ír).
#[derive(Clone, Debug, PartialEq)]
pub struct ValaszEredmeny {
    /// A végrehajtandó helyművelet (`Semmi` elutasítás vagy megszakítás esetén).
    pub teendo: Teendo,
    /// Ha `Some(kulcs)`, a hívónak el kell mentenie a „Ne kérdezze meg újra” elnyomást.
    pub elnyomas_mentese: Option<DontesKulcs>,
}

/// A megnyitandó megerősítő párbeszéd teljes állapota.
#[derive(Clone, Debug, PartialEq)]
pub struct MegerositoParbeszed {
    fajta: ParbeszedFajta,
    kijelolt_db: usize,
    geotagos_db: usize,
    teendo: Teendo,
}

impl MegerositoParbeszed {
    /// A párbeszéd fajtája.
    #[must_use]
    pub const fn fajta(&self) -> ParbeszedFajta {
        self.fajta
    }

    /// A párbeszéd ablaka címe (`dropGeotagConfirm` esetén üres).
    #[must_use]
    pub const fn cim(&self) -> Szoveg {
        match self.fajta {
            ParbeszedFajta::ClearGeotagConfirm | ParbeszedFajta::PanelClearGeotagConfirm => {
                szovegek::TORLES_CIM
            }
            ParbeszedFajta::SetGeotagConfirm => szovegek::MODOSITAS_CIM,
            ParbeszedFajta::DropGeotagConfirm => szovegek::URES_CIM,
        }
    }

    /// A párbeszéd fő kérdésszövege a kért nyelven.
    #[must_use]
    pub fn uzenet(&self, nyelv: Nyelv) -> String {
        match self.fajta {
            ParbeszedFajta::ClearGeotagConfirm => {
                szovegek::MENU_TORLES_UZENET.nyelven(nyelv).to_owned()
            }
            ParbeszedFajta::PanelClearGeotagConfirm => szovegek::PANEL_TORLES_UZENET
                .nyelven(nyelv)
                .replace("%1", &self.geotagos_db.to_string()),
            ParbeszedFajta::SetGeotagConfirm => szovegek::MODOSITAS_UZENET
                .nyelven(nyelv)
                .replace("%1", &self.kijelolt_db.to_string()),
            ParbeszedFajta::DropGeotagConfirm => {
                let mozgas = self.geotagos_db > 0;
                if self.kijelolt_db == 1 {
                    let sablon = if mozgas {
                        szovegek::EJTES_ATHELYEZ_EGY
                    } else {
                        szovegek::EJTES_TESZ_EGY
                    };
                    sablon.nyelven(nyelv).to_owned()
                } else {
                    let sablon = if mozgas {
                        szovegek::EJTES_ATHELYEZ_TOBB
                    } else {
                        szovegek::EJTES_TESZ_TOBB
                    };
                    sablon
                        .nyelven(nyelv)
                        .replace("%d", &self.kijelolt_db.to_string())
                }
            }
        }
    }

    /// A megjelenő gombok a megjelenítési sorrendjükben.
    #[must_use]
    pub fn gombok(&self) -> Vec<ParbeszedGomb> {
        match self.fajta {
            ParbeszedFajta::ClearGeotagConfirm
            | ParbeszedFajta::PanelClearGeotagConfirm
            | ParbeszedFajta::SetGeotagConfirm => vec![
                ParbeszedGomb {
                    valasz: Valasz::Elfogad,
                    felirat: szovegek::IGEN,
                },
                ParbeszedGomb {
                    valasz: Valasz::Elutasit,
                    felirat: szovegek::NEM,
                },
                ParbeszedGomb {
                    valasz: Valasz::Megse,
                    felirat: szovegek::MEGSE,
                },
            ],
            ParbeszedFajta::DropGeotagConfirm => vec![
                ParbeszedGomb {
                    valasz: Valasz::Elfogad,
                    felirat: szovegek::OK_ZAROJELBEN,
                },
                ParbeszedGomb {
                    valasz: Valasz::Megse,
                    felirat: szovegek::MEGSE,
                },
            ],
        }
    }

    /// Igaz, ha a párbeszédben megjelenik a „Ne kérdezze meg újra” jelölőnégyzet.
    #[must_use]
    pub const fn van_ne_kerdezze(&self) -> bool {
        self.dontes_kulcs().is_some()
    }

    /// A „Ne kérdezze meg újra” jelölőnégyzet felirata, ha látható.
    #[must_use]
    pub const fn ne_kerdezze_felirat(&self) -> Option<Szoveg> {
        if self.van_ne_kerdezze() {
            Some(szovegek::NE_KERDEZZE)
        } else {
            None
        }
    }

    /// A `confirmSettings`-beli döntéskulcs, ha a párbeszéd elnyomható.
    #[must_use]
    pub const fn dontes_kulcs(&self) -> Option<DontesKulcs> {
        match self.fajta {
            ParbeszedFajta::ClearGeotagConfirm => Some(DontesKulcs::ClearGeotag),
            ParbeszedFajta::PanelClearGeotagConfirm => Some(DontesKulcs::PanelClearGeotag),
            ParbeszedFajta::SetGeotagConfirm => Some(DontesKulcs::SetGeotag),
            ParbeszedFajta::DropGeotagConfirm => None,
        }
    }

    /// A választás utáni teendő és az esetleges elnyomás-mentés kiszámítása.
    ///
    /// A `ConfirmDialog` alapértelmezett `rememberOnDenied = false` szabálya miatt
    /// elutasításkor és megszakításkor sem ment elnyomást.
    #[must_use]
    pub fn valaszol(&self, valasz: Valasz, ne_kerdezze_pipalva: bool) -> ValaszEredmeny {
        match valasz {
            Valasz::Elfogad => ValaszEredmeny {
                teendo: self.teendo.clone(),
                elnyomas_mentese: if ne_kerdezze_pipalva {
                    self.dontes_kulcs()
                } else {
                    None
                },
            },
            Valasz::Elutasit | Valasz::Megse => ValaszEredmeny {
                teendo: Teendo::Semmi,
                elnyomas_mentese: None,
            },
        }
    }
}

/// A művelet indításának eredménye.
#[derive(Clone, Debug, PartialEq)]
pub enum InditasDontes {
    /// Üres kijelölés: sem párbeszéd, sem művelet nem indul.
    Semmi,
    /// Küszöb alatt vagy elnyomott kérdésnél a művelet megerősítés nélkül futhat.
    Azonnal(Teendo),
    /// A felhasználó megerősítése szükséges a végrehajtás előtt.
    MegerositesSzukseges(MegerositoParbeszed),
}

/// Eldönti, hogy a kijelölt képekből és műveletből szükséges-e megerősítő párbeszéd,
/// milyen szöveggel és gombokkal nyíljon meg, illetve mi fusson küszöb alatt vagy elnyomáskor.
#[must_use]
pub fn indit(
    muvelet: HelyMuvelet,
    kijelolt: &[KepHely],
    elnyomottak: &ElnyomottKerdesek,
) -> InditasDontes {
    if kijelolt.is_empty() {
        return InditasDontes::Semmi;
    }

    let sorok: Vec<usize> = kijelolt.iter().map(|kep| kep.sor).collect();
    let kijelolt_db = kijelolt.len();
    let geotagos_db = kijelolt.iter().filter(|kep| kep.van_geotag).count();

    match muvelet {
        HelyMuvelet::MenuGeotagTorles => {
            let teendo = Teendo::GeotagTorles {
                sorok,
                forras: TorlesForras::Menu,
            };
            if elnyomottak.elnyomva(DontesKulcs::ClearGeotag) {
                InditasDontes::Azonnal(teendo)
            } else {
                InditasDontes::MegerositesSzukseges(MegerositoParbeszed {
                    fajta: ParbeszedFajta::ClearGeotagConfirm,
                    kijelolt_db,
                    geotagos_db,
                    teendo,
                })
            }
        }
        HelyMuvelet::PanelGeotagTorles => {
            let teendo = Teendo::GeotagTorles {
                sorok,
                forras: TorlesForras::Panel,
            };
            if geotagos_db <= HELY_TORLES_KUSZOB
                || elnyomottak.elnyomva(DontesKulcs::PanelClearGeotag)
            {
                InditasDontes::Azonnal(teendo)
            } else {
                InditasDontes::MegerositesSzukseges(MegerositoParbeszed {
                    fajta: ParbeszedFajta::PanelClearGeotagConfirm,
                    kijelolt_db,
                    geotagos_db,
                    teendo,
                })
            }
        }
        HelyMuvelet::PanelHelyBeallitas {
            szelesseg,
            hosszusag,
        } => {
            let teendo = Teendo::HelyBeallitas {
                sorok,
                szelesseg,
                hosszusag,
            };
            if kijelolt_db <= HELY_MODOSITAS_KUSZOB || elnyomottak.elnyomva(DontesKulcs::SetGeotag)
            {
                InditasDontes::Azonnal(teendo)
            } else {
                InditasDontes::MegerositesSzukseges(MegerositoParbeszed {
                    fajta: ParbeszedFajta::SetGeotagConfirm,
                    kijelolt_db,
                    geotagos_db,
                    teendo,
                })
            }
        }
        HelyMuvelet::TerkepreEjtes {
            szelesseg,
            hosszusag,
        } => InditasDontes::MegerositesSzukseges(MegerositoParbeszed {
            fajta: ParbeszedFajta::DropGeotagConfirm,
            kijelolt_db,
            geotagos_db,
            teendo: Teendo::HelyBeallitas {
                sorok,
                szelesseg,
                hosszusag,
            },
        }),
    }
}

#[cfg(test)]
#[path = "helyek_megerosites_tesztek.rs"]
mod tesztek;
