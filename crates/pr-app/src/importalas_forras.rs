//! Az importálás forrásai (`docs/specs/picasa-importalas.md`, „Forrásfajták”). A meghajtókat,
//! az eszközöket és a korábbi forrásokat a hívó sorolja fel.

/// Egy csatolt, cserélhető meghajtó.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meghajto {
    utvonal: String,
    nev: String,
    dcim: bool,
}

impl Meghajto {
    /// `dcim`: van-e a gyökérben `DCIM` mappa; ezt a hívó nézi meg.
    #[must_use]
    pub fn uj(utvonal: &str, nev: &str, dcim: bool) -> Self {
        Self {
            utvonal: utvonal.to_string(),
            nev: nev.to_string(),
            dcim,
        }
    }
}

/// A panel forrása.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Forras {
    #[default]
    Nincs,
    Meghajto(Meghajto),
    /// Windows Image Acquisition eszköz a nevével.
    Wia(String),
    /// Korábbi import forrásmappája.
    Elozmeny(String),
    /// Tallózással választott mappa.
    Mappa(String),
    /// Tallózással kijelölt fájlok.
    Fajlok(Vec<String>),
}

fn nem_ures(utvonal: &str) -> Option<String> {
    (!utvonal.is_empty()).then(|| utvonal.to_string())
}

impl Forras {
    /// A forrásfajta angol felirata; `None`, ahol sem a spec, sem a PicasaPy nem ad angol alakot.
    #[must_use]
    pub fn felirat_angol(&self) -> Option<String> {
        match self {
            Self::Meghajto(meghajto) => Some(format!("Removable Drive ({})", meghajto.nev)),
            Self::Wia(nev) => Some(format!("Wia-{nev}")),
            Self::Nincs | Self::Elozmeny(_) | Self::Mappa(_) | Self::Fajlok(_) => None,
        }
    }

    /// A forrásfajta magyar felirata a spec szerint; az előzménynek és a fájloknak nincs.
    #[must_use]
    pub fn felirat_magyar(&self) -> Option<String> {
        match self {
            Self::Nincs => Some("Egyik sem".to_string()),
            Self::Meghajto(meghajto) => Some(format!("Cserélhető meghajtó ({})", meghajto.nev)),
            Self::Wia(nev) => Some(format!("Wia-{nev}")),
            Self::Mappa(_) => Some("Mappa a lemezen".to_string()),
            Self::Elozmeny(_) | Self::Fajlok(_) => None,
        }
    }

    /// A forrásról törlő „After Copying” állások csak a `DCIM` mappás csatolt meghajtónál élnek.
    #[must_use]
    pub fn torolheto(&self) -> bool {
        matches!(self, Self::Meghajto(meghajto) if meghajto.dcim)
    }

    /// A forrás útvonalsora; kijelölt fájloknál az első fájl és a többi száma.
    #[must_use]
    pub fn utvonal_szoveg(&self) -> Option<String> {
        match self {
            Self::Nincs | Self::Wia(_) => None,
            Self::Meghajto(meghajto) => nem_ures(&meghajto.utvonal),
            Self::Elozmeny(utvonal) | Self::Mappa(utvonal) => nem_ures(utvonal),
            Self::Fajlok(fajlok) => fajlok.split_first().map(|(elso, tobbi)| {
                if tobbi.is_empty() {
                    elso.clone()
                } else {
                    format!("{elso} (+{})", tobbi.len())
                }
            }),
        }
    }

    /// Van-e kiválasztott, beolvasható forrás.
    pub(super) fn van(&self) -> bool {
        matches!(self, Self::Wia(_)) || self.utvonal_szoveg().is_some()
    }
}

/// A forráslista, ahogy a hívó felsorolja. A mappa és a fájlok tallózása nem listaelem.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForrasLista {
    meghajtok: Vec<Meghajto>,
    wia: Vec<String>,
    elozmenyek: Vec<String>,
}

impl ForrasLista {
    #[must_use]
    pub fn uj(meghajtok: &[Meghajto], wia: &[&str], elozmenyek: &[&str]) -> Self {
        let szovegek = |lista: &[&str]| lista.iter().map(ToString::to_string).collect();
        Self {
            meghajtok: meghajtok.to_vec(),
            wia: szovegek(wia),
            elozmenyek: szovegek(elozmenyek),
        }
    }

    /// A választható források: „Egyik sem”, a meghajtók, az eszközök, a korábbi források.
    #[must_use]
    pub fn valaszthato(&self) -> Vec<Forras> {
        let meghajtok = self.meghajtok.iter().cloned().map(Forras::Meghajto);
        let eszkozok = self.wia.iter().cloned().map(Forras::Wia);
        let elozmenyek = self.elozmenyek.iter().cloned().map(Forras::Elozmeny);
        [Forras::Nincs]
            .into_iter()
            .chain(meghajtok)
            .chain(eszkozok)
            .chain(elozmenyek)
            .collect()
    }
}
