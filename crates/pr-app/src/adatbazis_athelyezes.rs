//! Az adatbázis áthelyezési párbeszédének felület nélküli állapotmodellje.
//!
//! A cél adatforrás alá rendeltségét a modell útvonalból dönti el. A cél
//! mappatípusát, tartalmát és tárolótípusát a hívó adja át.
//!
//! A Default gomb a futó PicasaPy MoveDatabaseDialog.qml fájlja szerint a
//! jelenlegi adatgyökeret választja. Ez eltér a data_location.py
//! XDG-alapértelmezésű visszaállításától, amely csak a költözés utáni
//! felülbírálat törlésére vonatkozik. A PicasaPy QML hálózati helyet támogató
//! tájékoztatása ellentétes a relocate_controller.py és relocate_cel.py
//! tényleges ellenőrzésével; a modell az ellenőrzés hálózati tiltását követi,
//! összhangban az eredeti picasa-fen-dialogs.md figyelmeztetésével.
//!
//! A modell PathBuf értékeket fogad. A QML file:// URL-jét a hívó alakítja
//! helyi útvonallá a PicasaPy formatting.to_local_path mintájára.
//!
//! A modell egy megnyitott párbeszéd életciklusát jelöli. Az `uj` tiszta
//! állapotot ad, mint a QML `open()` függvénye. A már lemezre írt előjegyzést
//! nem olvassa be, mert a modell nem tároló- és fájlkezelő. A PicasaPy külön
//! `Cancel the move` gombja csak a felületen jelenik meg; az eredeti FEN
//! `Cancel` gombja bezárja a párbeszédet. Itt a bezárógomb engedélyezettsége
//! és az előjegyzés memóriabeli visszavonása tartozik a modellhez.
//!
//! A PicasaPy hibajelzése a látható előjegyzést törli, a korábban fájlba írt
//! célt viszont érintetlenül hagyja. Ezért a modell külön kezeli a memóriában
//! tárolt következő célt és az előjegyzés gombokon látható állapotát.

use std::path::{Component, Path, PathBuf};

/// A cél fájlrendszeréről a hívó által megállapított ellenőrzési eredmény.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CelEllenorzes {
    /// A cél létezik és üres, vagy még nem létezik.
    Elfogadhato,
    /// A cél az adatbázis vagy a gyorsítótár jelenlegi helyén belül van.
    ForrasonBelul,
    /// A cél útvonal létező fájlra mutat.
    NemMappa,
    /// A célmappa nem üres.
    NemUres,
    /// A cél hálózati tárolón található.
    Halozati,
}

/// Az áthelyezés indításakor megjeleníthető hiba oka.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AthelyezesiHiba {
    /// Még nincs kiválasztott célmappa.
    NincsValasztottHely,
    /// A cél a jelenlegi adatgyökér vagy gyorsítótár alatt található.
    ForrasonBelul,
    /// A kiválasztott célmappa helyett fájl található.
    NemMappa,
    /// A kiválasztott célmappa nem üres.
    NemUres,
    /// A kiválasztott cél hálózati tárolón található.
    Halozati,
}

/// A párbeszéd gombjainak állapota.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gombok {
    /// A mappaválasztó megnyitása mindig engedélyezett.
    pub bongeszes_engedelyezett: bool,
    /// Az alapértelmezett hely kijelölése mindig engedélyezett.
    pub alapertelmezett_engedelyezett: bool,
    /// Az áthelyezés csak kiválasztott cél és látható előjegyzés hiányában aktív.
    pub athelyezes_engedelyezett: bool,
    /// A párbeszéd bezárása mindig engedélyezett.
    pub bezaras_engedelyezett: bool,
    /// Az előjegyzés visszavonása csak a felületen látható előjegyzés után látható.
    pub elojegyzes_visszavonasa_lathato: bool,
}

/// Az áthelyezési párbeszéd egy példányának állapota.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdatbazisAthelyezes {
    jelenlegi: PathBuf,
    gyorsitotar: PathBuf,
    valasztott: Option<PathBuf>,
    kovetkezo_inditasra: Option<PathBuf>,
    elojegyzes_lathato: bool,
    hiba: Option<AthelyezesiHiba>,
}

impl AdatbazisAthelyezes {
    /// Új állapotot készít a jelenlegi adatgyökérrel és gyorsítótárral.
    pub fn uj(jelenlegi: PathBuf, gyorsitotar: PathBuf) -> Self {
        Self {
            jelenlegi,
            gyorsitotar,
            valasztott: None,
            kovetkezo_inditasra: None,
            elojegyzes_lathato: false,
            hiba: None,
        }
    }

    /// A PicasaPy párbeszédének Default gombja ezt az útvonalat választja ki.
    pub fn alapertelmezett_hely(&self) -> &Path {
        &self.jelenlegi
    }

    /// A jelenleg kijelölt célmappát adja vissza, ha van ilyen.
    pub fn valasztott_hely(&self) -> Option<&Path> {
        self.valasztott.as_deref()
    }

    /// A Default gomb működését modellezi.
    pub fn alapertelmezett(&mut self) {
        self.valasztott = Some(self.jelenlegi.clone());
    }

    /// A mappaválasztó által adott célmappát rögzíti az állapotban.
    pub fn helyet_valaszt(&mut self, cel: PathBuf) {
        self.valasztott = Some(cel);
    }

    /// A gombok pillanatnyi engedélyezési állapotát adja vissza.
    pub fn gombok(&self) -> Gombok {
        let van_cel = self
            .valasztott
            .as_ref()
            .is_some_and(|ut| !ut.as_os_str().is_empty());
        Gombok {
            bongeszes_engedelyezett: true,
            alapertelmezett_engedelyezett: true,
            athelyezes_engedelyezett: van_cel && !self.elojegyzes_lathato,
            bezaras_engedelyezett: true,
            elojegyzes_visszavonasa_lathato: self.elojegyzes_lathato,
        }
    }

    /// A kiválasztott célmappát a következő indításra előjegyzi.
    ///
    /// A hívó a `CelEllenorzes` értékét fájlműveletek nélkül, a saját
    /// célvizsgálatából adja át. A sikeres eredmény csak memóriában rögzül;
    /// a tényleges beállításfájl megírása egy későbbi bekötés feladata.
    pub fn inditasra_elojegyez(
        &mut self,
        ellenorzes: CelEllenorzes,
    ) -> Result<(), AthelyezesiHiba> {
        let Some(cel) = self.normalizalt_valasztott() else {
            let hiba = AthelyezesiHiba::NincsValasztottHely;
            self.elojegyzes_lathato = false;
            self.hiba = Some(hiba);
            return Err(hiba);
        };

        let eredmeny = if self.forras_alatt(&cel) {
            Err(AthelyezesiHiba::ForrasonBelul)
        } else {
            match ellenorzes {
                CelEllenorzes::Elfogadhato => Ok(()),
                CelEllenorzes::ForrasonBelul => Err(AthelyezesiHiba::ForrasonBelul),
                CelEllenorzes::NemMappa => Err(AthelyezesiHiba::NemMappa),
                CelEllenorzes::NemUres => Err(AthelyezesiHiba::NemUres),
                CelEllenorzes::Halozati => Err(AthelyezesiHiba::Halozati),
            }
        };
        match eredmeny {
            Ok(()) => {
                self.hiba = None;
                self.kovetkezo_inditasra = Some(cel);
                self.elojegyzes_lathato = true;
                Ok(())
            }
            Err(hiba) => {
                self.elojegyzes_lathato = false;
                self.hiba = Some(hiba);
                Err(hiba)
            }
        }
    }

    /// A következő indításra memóriában rögzített célmappát adja vissza.
    pub fn kovetkezo_inditasra(&self) -> Option<&Path> {
        self.kovetkezo_inditasra.as_deref()
    }

    /// Az utolsó áthelyezési próbálkozás hibáját adja vissza.
    pub fn hiba(&self) -> Option<&AthelyezesiHiba> {
        self.hiba.as_ref()
    }

    /// A függő áthelyezést törli a modellállapotból.
    pub fn elojegyzes_visszavon(&mut self) {
        self.kovetkezo_inditasra = None;
        self.elojegyzes_lathato = false;
    }

    fn normalizalt_valasztott(&self) -> Option<PathBuf> {
        let ut = self.valasztott.as_ref()?;
        if let Some(szoveg) = ut.to_str() {
            let tisztitott = szoveg.trim();
            if tisztitott.is_empty() {
                return None;
            }
            return Some(PathBuf::from(tisztitott));
        }
        (!ut.as_os_str().is_empty()).then(|| ut.clone())
    }

    fn forras_alatt(&self, cel: &Path) -> bool {
        let cel = feloldott_utvonal(cel);
        [&self.jelenlegi, &self.gyorsitotar].iter().any(|forras| {
            let forras = feloldott_utvonal(forras);
            cel == forras || cel.starts_with(forras)
        })
    }
}

fn feloldott_utvonal(ut: &Path) -> PathBuf {
    let abszolut = if ut.is_absolute() {
        ut.to_path_buf()
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(ut)
    };
    let mut eredmeny = PathBuf::new();
    for resz in abszolut.components() {
        match resz {
            Component::Prefix(_) | Component::RootDir => eredmeny.push(resz.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if eredmeny.file_name().is_some() {
                    eredmeny.pop();
                } else if !eredmeny.has_root() {
                    eredmeny.push(resz.as_os_str());
                }
            }
            Component::Normal(_) => {
                eredmeny.push(resz.as_os_str());
                // a közös segéd Windowson előtag nélküli alakot ad, mint a PicasaPy
                eredmeny = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&eredmeny);
            }
        }
    }
    eredmeny
}

#[cfg(test)]
#[path = "adatbazis_athelyezes_tesztek.rs"]
mod tesztek;
