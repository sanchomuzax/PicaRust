//! A „Mentés visszaállítása” párbeszéd állapota (#310, a PicasaPy `BackupHost.qml` szerint).

use super::{qml_szerint_ures, szovegek, Nyelv};

/// Az elindítandó visszaállítás; a mezők tartalma levágás nélkül.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VisszaallitasKeres {
    /// Mentési mappa vagy az első lemezkép.
    pub forras: String,
    pub cel: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VisszaallitoParbeszed {
    nyitva: bool,
    forras: String,
    cel: String,
    hibaszoveg: String,
    fut: bool,
}

impl VisszaallitoParbeszed {
    /// Minden nyitás üres mezőkkel indul.
    pub fn nyit() -> Self {
        Self {
            nyitva: true,
            forras: String::new(),
            cel: String::new(),
            hibaszoveg: String::new(),
            fut: false,
        }
    }

    pub fn with_forras(&self, forras: &str) -> Self {
        Self {
            forras: forras.to_owned(),
            ..self.clone()
        }
    }

    pub fn with_cel(&self, cel: &str) -> Self {
        Self {
            cel: cel.to_owned(),
            ..self.clone()
        }
    }

    pub fn forras(&self) -> &str {
        &self.forras
    }

    pub fn cel(&self) -> &str {
        &self.cel
    }

    pub fn hibaszoveg(&self) -> &str {
        &self.hibaszoveg
    }

    pub fn nyitva(&self) -> bool {
        self.nyitva
    }

    pub fn fut(&self) -> bool {
        self.fut
    }

    /// A „Visszaállítás” gomb engedélye. Üres mező nem tiltja: a kattintás ad hibaszöveget.
    pub fn gomb_engedelyezett(&self) -> bool {
        self.nyitva && !self.fut
    }

    pub fn megse_engedelyezett(&self) -> bool {
        self.nyitva && !self.fut
    }

    /// A „Visszaállítás” megnyomása: az új állapot, és ha indulhat, a kérés.
    pub fn inditas(&self, nyelv: Nyelv) -> (Self, Option<VisszaallitasKeres>) {
        if !self.gomb_engedelyezett() {
            return (self.clone(), None);
        }
        if qml_szerint_ures(&self.forras) || qml_szerint_ures(&self.cel) {
            let hianyos = Self {
                hibaszoveg: szovegek::VISSZA_HIANYZIK.nyelven(nyelv).to_owned(),
                ..self.clone()
            };
            return (hianyos, None);
        }
        let futo = Self {
            hibaszoveg: String::new(),
            fut: true,
            ..self.clone()
        };
        let keres = VisszaallitasKeres {
            forras: self.forras.clone(),
            cel: self.cel.clone(),
        };
        (futo, Some(keres))
    }

    /// A kész visszaállítás bezárja a párbeszédet; a szöveg a sáv állapotsorába kerül.
    pub fn siker(&self, nyelv: Nyelv, visszaallitott: usize, kihagyott: usize) -> (Self, String) {
        let zart = Self {
            nyitva: false,
            fut: false,
            ..self.clone()
        };
        (
            zart,
            visszaallitas_siker_uzenet(nyelv, visszaallitott, kihagyott),
        )
    }

    /// A vezérlő hibája: a nyitott párbeszéd nyitva marad, és megmutatja.
    pub fn hiba(&self, uzenet: &str) -> Self {
        if !self.nyitva {
            return self.clone();
        }
        Self {
            hibaszoveg: uzenet.to_owned(),
            fut: false,
            ..self.clone()
        }
    }

    pub fn megse(&self) -> Self {
        if !self.megse_engedelyezett() {
            return self.clone();
        }
        Self {
            nyitva: false,
            ..self.clone()
        }
    }
}

pub fn visszaallitas_siker_uzenet(nyelv: Nyelv, visszaallitott: usize, kihagyott: usize) -> String {
    szovegek::VISSZA_SIKER
        .nyelven(nyelv)
        .replace("%1", &visszaallitott.to_string())
        .replace("%2", &kihagyott.to_string())
}

/// A sikertelen visszaállítás szövege a hiba részletével.
pub fn visszaallitas_hiba_uzenet(nyelv: Nyelv, reszlet: &str) -> String {
    szovegek::VISSZA_HIBA.nyelven(nyelv).replace("%1", reszlet)
}
