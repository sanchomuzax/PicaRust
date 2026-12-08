//! Az importálás előnézete: a jelöltek, a kizárás, a csillag, a forgatás, a lapozás és a
//! rácsbeli importkijelölés (PicasaPy `import_source_controller` és `ImportSourceDialog.qml`).
//! Minden művelet új példányt ad.

/// A beolvasás egy jelöltje.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jelolt {
    utvonal: String,
    masodpeldany: bool,
}

impl Jelolt {
    #[must_use]
    pub fn uj(utvonal: &str, masodpeldany: bool) -> Self {
        Self {
            utvonal: utvonal.to_string(),
            masodpeldany,
        }
    }
}

/// Egy jelölt az előnézetben, a felhasználó jelöléseivel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kep {
    utvonal: String,
    masodpeldany: bool,
    kizart: bool,
    csillag: bool,
    kijelolt: bool,
    forgatas: u8,
}

impl Kep {
    #[must_use]
    pub fn utvonal(&self) -> &str {
        &self.utvonal
    }

    #[must_use]
    pub const fn masodpeldany(&self) -> bool {
        self.masodpeldany
    }

    #[must_use]
    pub const fn kizart(&self) -> bool {
        self.kizart
    }

    #[must_use]
    pub const fn csillag(&self) -> bool {
        self.csillag
    }

    #[must_use]
    pub const fn kijelolt(&self) -> bool {
        self.kijelolt
    }

    /// Az óramutató járása szerinti negyedfordulatok száma (0..=3).
    #[must_use]
    pub const fn forgatas(&self) -> u8 {
        self.forgatas
    }
}

/// Az előnézet állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elonezet {
    kepek: Vec<Kep>,
    aktualis: usize,
    auto_kizaras: bool,
}

impl Elonezet {
    /// Friss beolvasás: bekapcsolt „Exclude Duplicates” mellett a másodpéldányok kizárva.
    #[must_use]
    pub fn uj(jeloltek: &[Jelolt], auto_kizaras: bool) -> Self {
        let kepek = jeloltek
            .iter()
            .map(|jelolt| Kep {
                utvonal: jelolt.utvonal.clone(),
                masodpeldany: jelolt.masodpeldany,
                kizart: auto_kizaras && jelolt.masodpeldany,
                csillag: false,
                kijelolt: false,
                forgatas: 0,
            })
            .collect();
        Self {
            kepek,
            aktualis: 0,
            auto_kizaras,
        }
    }

    #[must_use]
    pub fn kepek(&self) -> &[Kep] {
        &self.kepek
    }

    #[must_use]
    pub const fn auto_kizaras(&self) -> bool {
        self.auto_kizaras
    }

    /// A nagy előnézetben látható kép.
    #[must_use]
    pub fn aktualis(&self) -> Option<&Kep> {
        self.kepek.get(self.aktualis)
    }

    #[must_use]
    pub const fn aktualis_sorszam(&self) -> usize {
        self.aktualis
    }

    /// A kijelölt képek száma, a kizártakkal együtt.
    #[must_use]
    pub fn kijelolt_darab(&self) -> usize {
        self.kepek.iter().filter(|kep| kep.kijelolt).count()
    }

    #[must_use]
    pub fn elozo_engedett(&self) -> bool {
        !self.kepek.is_empty() && self.aktualis > 0
    }

    #[must_use]
    pub fn kovetkezo_engedett(&self) -> bool {
        self.aktualis.saturating_add(1) < self.kepek.len()
    }

    pub(super) fn masodpeldany_darab(&self) -> usize {
        self.kepek.iter().filter(|kep| kep.masodpeldany).count()
    }

    #[must_use]
    pub fn masodpeldany_szoveg(&self) -> Option<String> {
        let darab = self.masodpeldany_darab();
        (darab > 0).then(|| format!("{darab} of those are duplicates already in PicasaPy"))
    }

    /// A nagy előnézet kizáró gombjának felirata; kép nélkül a gomb tiltott.
    #[must_use]
    pub fn kizaro_felirat(&self) -> Option<&'static str> {
        self.aktualis()
            .map(|kep| if kep.kizart { "Include" } else { "Exclude" })
    }

    /// Az importálandó képek: a ki nem zártak, igény szerint csak a kijelöltek.
    pub(super) fn tetelek(&self, csak_kijelolt: bool) -> Vec<Kep> {
        self.kepek
            .iter()
            .filter(|kep| !kep.kizart && (!csak_kijelolt || kep.kijelolt))
            .cloned()
            .collect()
    }

    fn atirva(&self, atiras: impl Fn(usize, Kep) -> Kep) -> Self {
        let kepek = self
            .kepek
            .iter()
            .cloned()
            .enumerate()
            .map(|(sorszam, kep)| atiras(sorszam, kep))
            .collect();
        Self {
            kepek,
            aktualis: self.aktualis,
            auto_kizaras: self.auto_kizaras,
        }
    }

    fn egyet_atirva(&self, utvonal: &str, atiras: impl Fn(Kep) -> Kep) -> Self {
        self.atirva(|_, kep| {
            if kep.utvonal == utvonal {
                atiras(kep)
            } else {
                kep
            }
        })
    }

    /// Az „Exclude Duplicates” kapcsoló; csak a tényleges váltás nyúl a másodpéldányokhoz.
    #[must_use]
    pub fn with_auto_kizaras(&self, be: bool) -> Self {
        if be == self.auto_kizaras {
            return self.clone();
        }
        let atirt = self.atirva(|_, kep| {
            if kep.masodpeldany {
                Kep { kizart: be, ..kep }
            } else {
                kep
            }
        });
        Self {
            auto_kizaras: be,
            ..atirt
        }
    }

    #[must_use]
    pub fn with_csillag(&self, utvonal: &str) -> Self {
        self.egyet_atirva(utvonal, |kep| Kep {
            csillag: !kep.csillag,
            ..kep
        })
    }

    /// Forgatás `negyed` negyedfordulattal; a pozitív az óramutató járása szerinti.
    #[must_use]
    pub fn with_forgatas(&self, utvonal: &str, negyed: i64) -> Self {
        let lepes = negyed.rem_euclid(4);
        self.egyet_atirva(utvonal, |kep| {
            let uj = (i64::from(kep.forgatas) + lepes).rem_euclid(4);
            Kep {
                forgatas: u8::try_from(uj).unwrap_or_default(),
                ..kep
            }
        })
    }

    #[must_use]
    pub fn with_kizaras(&self, utvonal: &str) -> Self {
        self.egyet_atirva(utvonal, |kep| Kep {
            kizart: true,
            ..kep
        })
    }

    #[must_use]
    pub fn with_bevonas(&self, utvonal: &str) -> Self {
        self.egyet_atirva(utvonal, |kep| Kep {
            kizart: false,
            ..kep
        })
    }

    #[must_use]
    pub fn with_mind_kizarva(&self) -> Self {
        self.atirva(|_, kep| Kep {
            kizart: true,
            ..kep
        })
    }

    #[must_use]
    pub fn with_mind_bevonva(&self) -> Self {
        self.atirva(|_, kep| Kep {
            kizart: false,
            ..kep
        })
    }

    /// Lapozás; a listán kívülre mutató lépés nem mozdít.
    #[must_use]
    pub fn with_lepes(&self, lepes: i64) -> Self {
        let cel = isize::try_from(lepes)
            .ok()
            .and_then(|lepes| self.aktualis.checked_add_signed(lepes))
            .filter(|cel| *cel < self.kepek.len());
        Self {
            aktualis: cel.unwrap_or(self.aktualis),
            ..self.clone()
        }
    }

    /// Kattintás a rácsban: a kép importkijelölése vált, és ő lesz az aktuális.
    #[must_use]
    pub fn with_kijeloles_valtas(&self, sorszam: usize) -> Self {
        if sorszam >= self.kepek.len() {
            return self.clone();
        }
        let atirt = self.atirva(|hely, kep| {
            if hely == sorszam {
                Kep {
                    kijelolt: !kep.kijelolt,
                    ..kep
                }
            } else {
                kep
            }
        });
        Self {
            aktualis: sorszam,
            ..atirt
        }
    }
}
