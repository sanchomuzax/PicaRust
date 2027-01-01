//! Az E-mail beállításai (#983, PicasaPy `mail/...` kulcsok és `OptionsTabEmail.qml`): a
//! tárolt érték, az elfogadott érték és a Beállítások piszkozata.

use slint::ComponentHandle;

use super::ALAPMERET;
use crate::felulet_generalt::{AppWindow, LevelAllapot};
use crate::mappalista_nezet::TaroltErtek;

pub(crate) const KULCS_ALAP_KLIENS: &str = "mail/useDefaultClient";
pub(crate) const KULCS_MERET: &str = "mail/exportSize";
pub(crate) const KULCS_EGY_KEP: &str = "mail/singlePictureOriginal";
pub(crate) const KULCS_TELJES_FILM: &str = "mail/movieFull";

/// A beállításfájl szövegei, ahogy a sorokban állnak.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TaroltLevel {
    alap_kliens: Option<String>,
    meret: Option<String>,
    egy_kep: Option<String>,
    teljes_film: Option<String>,
}

impl TaroltLevel {
    /// Igaz, ha a kulcs az E-mail beállításaié.
    pub(crate) fn ertelmez_kulcs(&mut self, kulcs: &str, ertek: &str) -> bool {
        let hely = match kulcs {
            KULCS_ALAP_KLIENS => &mut self.alap_kliens,
            KULCS_MERET => &mut self.meret,
            KULCS_EGY_KEP => &mut self.egy_kep,
            KULCS_TELJES_FILM => &mut self.teljes_film,
            _ => return false,
        };
        *hely = Some(ertek.to_owned());
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LevelBeallitas {
    /// Kérdés nélkül a rendszer levelezője (`EmailPrepType = 3`); friss profilon hamis.
    pub(crate) alap_kliens: bool,
    /// A mellékletek leghosszabb oldala képpontban; `0`: eredeti méret.
    pub(crate) meret: u32,
    pub(crate) egy_kep_eredeti: bool,
    pub(crate) teljes_film: bool,
}

impl Default for LevelBeallitas {
    fn default() -> Self {
        Self {
            alap_kliens: false,
            meret: ALAPMERET,
            egy_kep_eredeti: false,
            teljes_film: false,
        }
    }
}

impl LevelBeallitas {
    pub(crate) fn taroltbol(tarolt: &TaroltLevel) -> Self {
        let logikai =
            |ertek: &Option<String>| crate::beallitas_tar::logikai_ertek(ertek.as_deref(), false);
        Self {
            alap_kliens: logikai(&tarolt.alap_kliens),
            // hibás vagy negatív értéknél az alapméret (PicasaPy `_meret`)
            meret: tarolt
                .meret
                .as_deref()
                .and_then(|meret| meret.trim().parse().ok())
                .unwrap_or(ALAPMERET),
            egy_kep_eredeti: logikai(&tarolt.egy_kep),
            teljes_film: logikai(&tarolt.teljes_film),
        }
    }

    /// Ha nincs egynél több kijelölt sor, a kapcsoló az eredeti méretet kéri.
    pub(crate) fn kuldesi_meret(self, tobb_sor: bool) -> u32 {
        if !tobb_sor && self.egy_kep_eredeti {
            0
        } else {
            self.meret
        }
    }

    /// Az elfogadott értékek a felület állapotából.
    pub(crate) fn allapotbol(app: &AppWindow) -> Self {
        let l = app.global::<LevelAllapot>();
        Self {
            alap_kliens: l.get_alap_kliens(),
            meret: u32::try_from(l.get_meret()).unwrap_or(ALAPMERET),
            egy_kep_eredeti: l.get_egy_kep_eredeti(),
            teljes_film: l.get_teljes_film(),
        }
    }

    pub(crate) fn elfogadottkent(self, app: &AppWindow) {
        let l = app.global::<LevelAllapot>();
        l.set_alap_kliens(self.alap_kliens);
        l.set_meret(i32::try_from(self.meret).unwrap_or(i32::MAX));
        l.set_egy_kep_eredeti(self.egy_kep_eredeti);
        l.set_teljes_film(self.teljes_film);
    }

    pub(crate) fn piszkozatba(self, app: &AppWindow) {
        let l = app.global::<LevelAllapot>();
        l.set_p_alap_kliens(self.alap_kliens);
        l.set_p_meret(i32::try_from(self.meret).unwrap_or(i32::MAX));
        l.set_p_egy_kep_eredeti(self.egy_kep_eredeti);
        l.set_p_teljes_film(self.teljes_film);
    }

    /// A megnyitás után beolvasott értékek: a piszkozatnak csak a nem szerkesztett mezője
    /// változik.
    pub(crate) fn frissit_nem_szerkesztettet(self, app: &AppWindow, nyitaskori: Self) {
        let l = app.global::<LevelAllapot>();
        if l.get_p_alap_kliens() == nyitaskori.alap_kliens {
            l.set_p_alap_kliens(self.alap_kliens);
        }
        if u32::try_from(l.get_p_meret()) == Ok(nyitaskori.meret) {
            l.set_p_meret(i32::try_from(self.meret).unwrap_or(i32::MAX));
        }
        if l.get_p_egy_kep_eredeti() == nyitaskori.egy_kep_eredeti {
            l.set_p_egy_kep_eredeti(self.egy_kep_eredeti);
        }
        if l.get_p_teljes_film() == nyitaskori.teljes_film {
            l.set_p_teljes_film(self.teljes_film);
        }
    }

    /// Csak a megváltozott kulcsok.
    pub(crate) fn valtozasok(self, regi: Self) -> Vec<(&'static str, TaroltErtek)> {
        let mut ki = Vec::new();
        let logikaiak = [
            (KULCS_ALAP_KLIENS, self.alap_kliens, regi.alap_kliens),
            (KULCS_EGY_KEP, self.egy_kep_eredeti, regi.egy_kep_eredeti),
            (KULCS_TELJES_FILM, self.teljes_film, regi.teljes_film),
        ];
        for (kulcs, uj, elozo) in logikaiak {
            if uj != elozo {
                ki.push((kulcs, TaroltErtek::Logikai(uj)));
            }
        }
        if self.meret != regi.meret {
            ki.push((KULCS_MERET, TaroltErtek::Szoveg(self.meret.to_string())));
        }
        ki
    }
}
