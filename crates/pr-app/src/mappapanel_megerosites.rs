//! A mappapanel megerősítéseinek és célválasztójának felülettől független modellje.
//!
//! Szándékos szövegeltérés: a mappa Picasából eltávolításakor a
//! `picasa-mappakezelo.md` 15.2 szerinti mappanevet írjuk ki, noha a futó
//! PicasaPy teljes útvonalat mutat. A lomtári kérdésben a PicasaPy menükódja
//! csak `/` jelet keres, ez a modell mindkét elválasztót kezeli és záró jel
//! esetén az utolsó nem üres mappanevet veszi.
//!
//! A művelet elérhetőségét a hívó oldali menü és vezérlő szűri, például a
//! különleges albumok, a `Hidden Folders` gyűjtemény és az ismert mappák esetén.

use std::fmt;

/// A mappapanelen kijelölt elem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kijeloles {
    Mappa(String),
    Album { token: String, nev: String },
    Gyujtemeny(String),
    SzemelyAlbum { nev: String, szemely_id: String },
}

/// A mappapanelből indítható művelet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Muvelet {
    AlbumTorlese,
    MappaLomtariTorles,
    MappaEltavolitasa,
    GyujtemenyEltavolitasa,
    GyujtemenyBezarasa { utolso: bool },
    GyujtemenyMegnyitasa,
    SzemelyalbumEltavolitasa,
    MappaAthelyezese,
}

/// A párbeszéd egyik gombjának szerepe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GombValasz {
    Igen,
    Nem,
    Megse,
}

/// A párbeszéd megnyitása után az Enter billentyű útja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterKezeles {
    Gomb(GombValasz),
    Elutasitas,
    Alapertelmezett,
}

/// A párbeszéd szövege melletti ikon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParbeszedIkon {
    Nincs,
    Picasa,
    Info,
}

/// Egy látható párbeszédgomb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gomb {
    pub felirat: String,
    pub valasz: GombValasz,
}

/// A párbeszéd jelölőnégyzete és a kezdeti állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jelolonegyzet {
    pub felirat: String,
    pub bejelolve: bool,
}

/// A felületnek átadandó beállításmódosítási szándék.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreferenciaModositas {
    pub kulcs: String,
    pub ertek: String,
}

/// A párbeszédválasztás tiszta kimenete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValaszKimenet {
    pub muvelet: Option<Parancs>,
    pub elhallgatas_kulcs: Option<String>,
    pub jelolonegyzet_bejelolve: Option<bool>,
    pub preferencia: Option<PreferenciaModositas>,
}

impl ValaszKimenet {
    fn ures() -> Self {
        Self {
            muvelet: None,
            elhallgatas_kulcs: None,
            jelolonegyzet_bejelolve: None,
            preferencia: None,
        }
    }
}

/// A megerősítő párbeszéd megjelenítési és döntési adatai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MegerositoParbeszed {
    pub cim: String,
    pub uzenet: String,
    pub gombok: Vec<Gomb>,
    pub jelolonegyzet: Option<Jelolonegyzet>,
    pub dontesi_kulcs: Option<String>,
    pub fokusz_nyitas_utan: Option<GombValasz>,
    pub enter_kezelese: EnterKezeles,
    pub ikon: ParbeszedIkon,
    igen_muvelet: Parancs,
}

impl MegerositoParbeszed {
    /// A kiválasztott gombhoz ad szándékot, lemezművelet nélkül.
    #[must_use]
    pub fn valaszt(&self, valasz: GombValasz, jelolonegyzet_bejelolve: bool) -> ValaszKimenet {
        let lathato = self.gombok.iter().any(|gomb| gomb.valasz == valasz);
        if valasz != GombValasz::Igen || !lathato {
            return ValaszKimenet::ures();
        }

        let elhallgatas_kulcs = (jelolonegyzet_bejelolve && self.jelolonegyzet.is_some())
            .then(|| self.dontesi_kulcs.clone())
            .flatten();
        ValaszKimenet {
            muvelet: Some(self.igen_muvelet.clone()),
            elhallgatas_kulcs,
            jelolonegyzet_bejelolve: self.jelolonegyzet.as_ref().map(|_| jelolonegyzet_bejelolve),
            preferencia: None,
        }
    }
}

/// A célmappa-választó, amely elfogadáskor visszaadja a célmappát és a szándékokat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappaValaszto {
    pub cim: String,
    pub elfogadas_felirata: String,
    pub megse_felirata: String,
    pub kezdomappa: String,
    forras: String,
}

impl MappaValaszto {
    /// A cél megjegyzését és az áthelyezési szándékot adja vissza.
    ///
    /// Az önmagára választást is visszaadja: a futtató előbb megjegyzi a célt,
    /// majd a forrás és cél egyezésekor lemezművelet nélkül befejezi.
    pub fn valaszt(&self, cel: &str) -> Result<ValaszKimenet, Hiba> {
        if cel.is_empty() {
            return Err(Hiba::UresCel);
        }
        Ok(ValaszKimenet {
            muvelet: Some(Parancs::MappaAthelyezese {
                forras: self.forras.clone(),
                cel: cel.to_owned(),
            }),
            elhallgatas_kulcs: None,
            jelolonegyzet_bejelolve: None,
            preferencia: Some(PreferenciaModositas {
                kulcs: "Preferences/MoveFolderLastPath".to_owned(),
                ertek: cel.to_owned(),
            }),
        })
    }

    /// A megszakítás nem indít műveletet, és nem jegyez meg új célmappát.
    #[must_use]
    pub fn lemond(&self) -> ValaszKimenet {
        ValaszKimenet::ures()
    }
}

/// A mappapanelhez szükséges, már ellenőrzött környezeti adat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModellKornyezet {
    /// Létező mappának ellenőrzött `Preferences/MoveFolderLastPath` érték.
    pub utolso_athelyezesi_cel: Option<String>,
}

/// A felületnek átadandó megerősítés, mappaválasztó vagy azonnali parancs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Elokeszites {
    Megerosites(MegerositoParbeszed),
    MappaValaszto(MappaValaszto),
    Azonnali(Parancs),
}

impl Elokeszites {
    /// Igaz, ha a művelet előtt megerősítő párbeszédet kell nyitni.
    #[must_use]
    pub const fn megerositest_ker(&self) -> bool {
        matches!(self, Self::Megerosites(_))
    }
}

/// A későbbi felületnek átadott műveleti szándék; ez a típus nem hajt végre írást.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parancs {
    AlbumTorlese { token: String },
    MappaLomtariTorles { ut: String },
    MappaEltavolitasa { ut: String },
    GyujtemenyEltavolitasa { nev: String },
    GyujtemenyAllapot { nev: String, bezart: bool },
    SzemelyalbumEltavolitasa { nev: String, szemely_id: String },
    MappaAthelyezese { forras: String, cel: String },
}

impl Parancs {
    /// A parancs stabil azonosítója a futtatott PicasaPy-mintákhoz.
    #[must_use]
    pub const fn azonosito(&self) -> &'static str {
        match self {
            Self::AlbumTorlese { .. } => "album_torlese",
            Self::MappaLomtariTorles { .. } => "mappa_lomtárba",
            Self::MappaEltavolitasa { .. } => "mappa_konyvtarbol",
            Self::GyujtemenyEltavolitasa { .. } => "gyujtemeny_eltavolitasa",
            Self::GyujtemenyAllapot { bezart: true, .. } => "gyujtemeny_bezarasa",
            Self::GyujtemenyAllapot { bezart: false, .. } => "gyujtemeny_megnyitasa",
            Self::SzemelyalbumEltavolitasa { .. } => "szemelyalbum_eltavolitasa",
            Self::MappaAthelyezese { .. } => "mappa_athelyezese",
        }
    }
}

/// Hibás kijelölés vagy hiányzó útvonal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hiba {
    NemIlloKijeloles,
    UresAzonosito,
    UresCel,
}

impl fmt::Display for Hiba {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NemIlloKijeloles => f.write_str("a kijelölés nem illik a művelethez"),
            Self::UresAzonosito => f.write_str("a kijelölt elem azonosítója üres"),
            Self::UresCel => f.write_str("az áthelyezés célmappája üres"),
        }
    }
}

impl std::error::Error for Hiba {}

/// A kijelölés és a művelet alapján párbeszédet vagy végrehajtható szándékot készít.
///
/// Az elhallgatott kulcsok a PicasaPy `confirmSettings` állapotát tükrözik.
/// A függvény csak értékeket állít elő, fájlt vagy adatbázist nem módosít.
pub fn modellez(
    kijeloles: Kijeloles,
    muvelet: Muvelet,
    elhallgatott_kulcsok: &[&str],
) -> Result<Elokeszites, Hiba> {
    modellez_kornyezettel(
        kijeloles,
        muvelet,
        elhallgatott_kulcsok,
        &ModellKornyezet::default(),
    )
}

/// A környezet megadásával állítja össze a párbeszédet vagy a műveleti szándékot.
pub fn modellez_kornyezettel(
    kijeloles: Kijeloles,
    muvelet: Muvelet,
    elhallgatott_kulcsok: &[&str],
    kornyezet: &ModellKornyezet,
) -> Result<Elokeszites, Hiba> {
    match (kijeloles, muvelet) {
        (Kijeloles::Album { token, nev }, Muvelet::AlbumTorlese) => {
            if token.trim().is_empty() {
                return Err(Hiba::UresAzonosito);
            }
            let token = token.trim().to_owned();
            Ok(Elokeszites::Megerosites(megerosites(
                "Delete Album",
                format!("Are you sure you want to delete the album \"{nev}\"?"),
                vec![
                    gomb("Delete Album", GombValasz::Igen),
                    gomb("No", GombValasz::Nem),
                ],
                None,
                None,
                Beallitasok {
                    fokusz: Some(GombValasz::Nem),
                    enter: EnterKezeles::Gomb(GombValasz::Nem),
                    ikon: ParbeszedIkon::Nincs,
                },
                Parancs::AlbumTorlese { token },
            )))
        }
        (Kijeloles::Mappa(ut), Muvelet::MappaLomtariTorles) => {
            ervenyes_mappa(&ut)?;
            let nev = mappa_nev(&ut);
            Ok(Elokeszites::Megerosites(megerosites(
                "Delete Folder",
                format!(
                    "Are you sure you want to move the folder \"{nev}\" and its contents to the Recycle Bin?"
                ),
                vec![
                    gomb("Delete Folder", GombValasz::Igen),
                    gomb("No", GombValasz::Nem),
                ],
                None,
                None,
                Beallitasok {
                    fokusz: Some(GombValasz::Nem),
                    enter: EnterKezeles::Gomb(GombValasz::Nem),
                    ikon: ParbeszedIkon::Nincs,
                },
                Parancs::MappaLomtariTorles { ut },
            )))
        }
        (Kijeloles::Mappa(ut), Muvelet::MappaEltavolitasa) => {
            ervenyes_mappa(&ut)?;
            let parancs = Parancs::MappaEltavolitasa { ut: ut.clone() };
            if elhallgatva(elhallgatott_kulcsok, "removeFolder") {
                return Ok(Elokeszites::Azonnali(parancs));
            }
            Ok(Elokeszites::Megerosites(megerosites(
                "Confirm",
                format!(
                    "Do you want to remove the folder \"{}\" and its subfolders?",
                    mappa_nev(&ut)
                ),
                vec![
                    gomb("Remove Folder", GombValasz::Igen),
                    gomb("Cancel", GombValasz::Megse),
                ],
                None,
                Some("removeFolder"),
                Beallitasok {
                    fokusz: Some(GombValasz::Igen),
                    enter: EnterKezeles::Gomb(GombValasz::Igen),
                    ikon: ParbeszedIkon::Picasa,
                },
                parancs,
            )))
        }
        (Kijeloles::Gyujtemeny(nev), Muvelet::GyujtemenyEltavolitasa) => {
            ervenyes_nev(&nev)?;
            let parancs = Parancs::GyujtemenyEltavolitasa { nev: nev.clone() };
            if elhallgatva(elhallgatott_kulcsok, "removeCollection") {
                return Ok(Elokeszites::Azonnali(parancs));
            }
            Ok(Elokeszites::Megerosites(megerosites(
                "",
                format!(
                    "Are you sure you want to remove the collection “{nev}”? All folders in it will be moved to the collection “Folders on Disk”."
                ),
                vec![
                    gomb("Yes", GombValasz::Igen),
                    gomb("No", GombValasz::Nem),
                    gomb("Cancel", GombValasz::Megse),
                ],
                Some(Jelolonegyzet {
                    felirat: "Do not ask again".to_owned(),
                    bejelolve: false,
                }),
                Some("removeCollection"),
                Beallitasok {
                    fokusz: None,
                    enter: EnterKezeles::Alapertelmezett,
                    ikon: ParbeszedIkon::Nincs,
                },
                parancs,
            )))
        }
        (Kijeloles::Gyujtemeny(nev), Muvelet::GyujtemenyBezarasa { utolso }) => {
            ervenyes_nev(&nev)?;
            let parancs = Parancs::GyujtemenyAllapot {
                nev: nev.clone(),
                bezart: true,
            };
            let kulcs = "view/dontAskOnLastCollectionClose";
            if !utolso || elhallgatva(elhallgatott_kulcsok, kulcs) {
                return Ok(Elokeszites::Azonnali(parancs));
            }
            Ok(Elokeszites::Megerosites(megerosites(
                "Close Last Collection?",
                "You are about to close your last collection. No pictures will be shown in the thumbnail area. Do you want to continue?\n\nTo open a collection, double-click its name or click the icon next to it.".to_owned(),
                vec![
                    gomb("Close Collection", GombValasz::Igen),
                    gomb("No", GombValasz::Nem),
                    gomb("Cancel", GombValasz::Megse),
                ],
                Some(Jelolonegyzet {
                    felirat: "Do not ask again".to_owned(),
                    bejelolve: false,
                }),
                Some(kulcs),
                Beallitasok {
                    fokusz: None,
                    enter: EnterKezeles::Alapertelmezett,
                    ikon: ParbeszedIkon::Nincs,
                },
                parancs,
            )))
        }
        (Kijeloles::Gyujtemeny(nev), Muvelet::GyujtemenyMegnyitasa) => {
            ervenyes_nev(&nev)?;
            Ok(Elokeszites::Azonnali(Parancs::GyujtemenyAllapot {
                nev,
                bezart: false,
            }))
        }
        (Kijeloles::SzemelyAlbum { nev, szemely_id }, Muvelet::SzemelyalbumEltavolitasa) => {
            ervenyes_nev(&nev)?;
            let szemely_id = szemely_id.trim().to_owned();
            Ok(Elokeszites::Megerosites(megerosites(
                "Remove People",
                format!("Are you sure you want to delete the people album \"{nev}\"?"),
                vec![
                    gomb("Delete Album", GombValasz::Igen),
                    gomb("Cancel", GombValasz::Megse),
                ],
                Some(Jelolonegyzet {
                    felirat: "Delete tagged faces from synced Picasa Web albums, too".to_owned(),
                    bejelolve: false,
                }),
                None,
                Beallitasok {
                    fokusz: Some(GombValasz::Megse),
                    enter: EnterKezeles::Elutasitas,
                    ikon: ParbeszedIkon::Nincs,
                },
                Parancs::SzemelyalbumEltavolitasa { nev, szemely_id },
            )))
        }
        (Kijeloles::Mappa(forras), Muvelet::MappaAthelyezese) => {
            ervenyes_mappa(&forras)?;
            let kezdomappa = kornyezet
                .utolso_athelyezesi_cel
                .as_deref()
                .filter(|ut| !ut.trim().is_empty())
                .unwrap_or(&forras)
                .to_owned();
            Ok(Elokeszites::MappaValaszto(MappaValaszto {
                cim: "Browse for Folder".to_owned(),
                elfogadas_felirata: "OK".to_owned(),
                megse_felirata: "Cancel".to_owned(),
                kezdomappa,
                forras,
            }))
        }
        _ => Err(Hiba::NemIlloKijeloles),
    }
}

#[derive(Debug, Clone, Copy)]
struct Beallitasok {
    fokusz: Option<GombValasz>,
    enter: EnterKezeles,
    ikon: ParbeszedIkon,
}

fn megerosites(
    cim: &str,
    uzenet: String,
    gombok: Vec<Gomb>,
    jelolonegyzet: Option<Jelolonegyzet>,
    dontesi_kulcs: Option<&str>,
    beallitasok: Beallitasok,
    igen_muvelet: Parancs,
) -> MegerositoParbeszed {
    MegerositoParbeszed {
        cim: cim.to_owned(),
        uzenet,
        gombok,
        jelolonegyzet,
        dontesi_kulcs: dontesi_kulcs.map(str::to_owned),
        fokusz_nyitas_utan: beallitasok.fokusz,
        enter_kezelese: beallitasok.enter,
        ikon: beallitasok.ikon,
        igen_muvelet,
    }
}

fn gomb(felirat: &str, valasz: GombValasz) -> Gomb {
    Gomb {
        felirat: felirat.to_owned(),
        valasz,
    }
}

fn mappa_nev(ut: &str) -> &str {
    ut.rsplit(['/', '\\'])
        .find(|tag| !tag.is_empty())
        .unwrap_or(ut)
}

fn ervenyes_mappa(ut: &str) -> Result<(), Hiba> {
    if ut.is_empty() {
        Err(Hiba::UresAzonosito)
    } else {
        Ok(())
    }
}

fn ervenyes_nev(nev: &str) -> Result<(), Hiba> {
    if nev.is_empty() {
        Err(Hiba::UresAzonosito)
    } else {
        Ok(())
    }
}

fn elhallgatva(kulcsok: &[&str], kulcs: &str) -> bool {
    kulcsok.contains(&kulcs)
}

#[cfg(test)]
#[path = "mappapanel_megerosites_tesztek.rs"]
mod tesztek;
