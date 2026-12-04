//! A tálca vezérlőinek engedélyezése, műveletei és a kiadott parancsok célpontja.

use super::*;

/// A tálcát körülvevő felület pillanatnyi állapota a gombok engedélyezéséhez.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TalcaKontextus {
    /// Nyitva van-e a képnéző.
    pub nezo_nyitva: bool,
    /// A nézőben éppen látható kép, ha van érvényes nézőindex.
    pub nezo_foto: Option<TalcaFoto>,
    /// Igaz, ha a nézőben a nagyítási gombok nem érhetők el (pl. vágás aktív).
    pub nezo_vagas_aktiv: bool,
    /// A fő rács aktuálisan kijelölt képei, kijelölési sorrendben.
    pub racs_kijeloles: Vec<TalcaFoto>,
    /// A rács kurzora (`selectedIndex`): az utoljára kattintott kép, ha érvényes az index.
    /// Üres kijelölési lista mellett is lehet, például Ctrl-kattintással kivett képnél.
    pub racs_kurzor: Option<TalcaFoto>,
    /// Szövegmezőben van-e a fókusz (letiltja a Ctrl+H gyorsbillentyűt).
    pub szovegmezo_fokusz: bool,
    /// Folyamatban van-e Google Fotók-hitelesítés vagy -feltöltés.
    pub feltoltes_folyamatban: bool,
}

impl TalcaKontextus {
    /// Könyvtárnézeti kontextust hoz létre a kijelölt képekkel.
    pub fn konyvtar(racs_kijeloles: Vec<TalcaFoto>) -> Self {
        let racs_kurzor = racs_kijeloles.last().cloned();
        Self {
            racs_kijeloles,
            racs_kurzor,
            ..Self::default()
        }
    }

    /// Képnéző kontextust hoz létre a megjelenített képpel.
    pub fn nezo(foto: TalcaFoto, vagas_aktiv: bool) -> Self {
        Self {
            nezo_nyitva: true,
            nezo_foto: Some(foto),
            nezo_vagas_aktiv: vagas_aktiv,
            ..Self::default()
        }
    }
}

/// Az összes tálca-vezérlő engedélyezési és láthatósági állapota.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TalcaEngedelyezes {
    pub megtartas_gomb: bool,
    pub urites_gomb: bool,
    pub albumhoz_gomb: bool,
    pub megtartas_gyorsbillentyu: bool,
    pub csillag_gomb: bool,
    pub forgat_balra_gomb: bool,
    pub forgat_jobbra_gomb: bool,
    pub nagyito_lathato: bool,
    pub illesztes_lathato: bool,
    pub illesztes_gomb: bool,
    pub tenyleges_meret_lathato: bool,
    pub tenyleges_meret_gomb: bool,
    pub feltoltes_gomb: bool,
    pub nyomtatas_gomb: bool,
    pub email_gomb: bool,
    pub export_gomb: bool,
    pub rendeles_gomb: bool,
    pub megosztas_gomb: bool,
    pub blog_gomb: bool,
    pub kollazs_gomb: bool,
    pub mozgofilm_gomb: bool,
    pub tobbi_gomb: bool,
    pub menu_megjelenites_es_szerkesztes: bool,
    pub menu_kijeloles_megtartasa: bool,
    pub menu_kijeloles_eltavolitasa: bool,
    pub menu_forgatas_jobbra: bool,
    pub menu_forgatas_balra: bool,
    pub menu_kereses_a_lemezen: bool,
    pub menu_tulajdonsagok: bool,
}

/// A tálca vezérlőinek kiváltható műveletei.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TalcaMuvelet {
    Megtartas,
    MegtartasGyorsbillentyu,
    MenuKijelolesMegtartasa,
    Urites,
    UritesMegerosites,
    UritesMegszakitasa,
    /// A spec 13. kiértékelése: ha kell, felteszi a régi elemek kérdését (spec 4.2).
    RegiElemekEllenorzese,
    /// A 4.2 kérdés „Törlés a tálcáról” ága.
    RegiElemekUritesMegerosites,
    /// A 4.2 kérdés „Törlés mellőzése” ága.
    RegiElemekUritesMellozese,
    KijelolesEltavolitasa,
    CsillagKapcsolas,
    ForgatasBalra,
    ForgatasJobbra,
    NezoIllesztes,
    NezoTenylegesMeret,
    FeltoltesGoogleFotokba,
    Nyomtatas,
    Email,
    Exportalas,
    Kollazs,
    Mozgofilm,
    AlbumhozAdas {
        album_kulcs: String,
    },
    MegjelenitesEsSzerkesztes,
    KeresesALemezen,
    Tulajdonsagok,
}

/// A modell által kiadott parancs (a 2. mérföldkőben nem ír lemezre).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TalcaParancs {
    Megtartva {
        utak: Vec<PathBuf>,
    },
    UritesMegerositesKeres {
        kerdes_angol: &'static str,
        kerdes_magyar: &'static str,
        igen_angol: &'static str,
        igen_magyar: &'static str,
    },
    UritesMegszakitva,
    Kiuritve,
    RegiElemekUritesKeres {
        kerdes_angol: &'static str,
        kerdes_magyar: &'static str,
        igen_angol: &'static str,
        igen_magyar: &'static str,
        nem_angol: &'static str,
        nem_magyar: &'static str,
    },
    RegiElemekUritesMellozve,
    RegiElemekEltavolitva {
        utak: Vec<PathBuf>,
    },
    /// A tálcán nincs olyan kép, amelyen a művelet dolgozhatna (spec 5.).
    UresTalcaHiba {
        uzenet_angol: &'static str,
        uzenet_magyar: &'static str,
    },
    Eltavolitva {
        utak: Vec<PathBuf>,
    },
    CsillagKapcsolas {
        utak: Vec<PathBuf>,
    },
    ForgatasBalra {
        utak: Vec<PathBuf>,
    },
    ForgatasJobbra {
        utak: Vec<PathBuf>,
    },
    NezoIllesztes,
    NezoTenylegesMeret,
    FeltoltesGoogleFotokba {
        utak: Vec<PathBuf>,
    },
    Nyomtatas {
        utak: Vec<PathBuf>,
    },
    Email {
        utak: Vec<PathBuf>,
    },
    Exportalas {
        utak: Vec<PathBuf>,
    },
    Kollazs {
        utak: Vec<PathBuf>,
    },
    Mozgofilm {
        utak: Vec<PathBuf>,
    },
    AlbumhozAdas {
        album_kulcs: String,
        utak: Vec<PathBuf>,
    },
    MegjelenitesEsSzerkesztes {
        utak: Vec<PathBuf>,
    },
    KeresesALemezen {
        utak: Vec<PathBuf>,
    },
    Tulajdonsagok,
}

impl KepTalca {
    /// Kiszámítja az összes gomb és menütétel engedélyezését.
    pub fn engedelyezes(&self, kontextus: &TalcaKontextus) -> TalcaEngedelyezes {
        let van_talca = !self.ures();
        let van_racs_kijeloles = !kontextus.racs_kijeloles.is_empty();
        let osszes_cel_video = osszes_cel_video(kontextus);
        let nezo_nagyitas = kontextus.nezo_nyitva
            && kontextus.nezo_foto.as_ref().is_some_and(|foto| !foto.video)
            && !kontextus.nezo_vagas_aktiv;
        let van_csillag_cel = kontextus.nezo_nyitva || kontextus.racs_kurzor.is_some();
        let van_nyomtatas_cel = if kontextus.nezo_nyitva {
            kontextus.nezo_foto.is_some()
        } else {
            van_racs_kijeloles
        };
        let konyvtar_kijelolt = !kontextus.nezo_nyitva && van_racs_kijeloles;

        TalcaEngedelyezes {
            megtartas_gomb: konyvtar_kijelolt,
            urites_gomb: van_talca,
            albumhoz_gomb: van_talca,
            megtartas_gyorsbillentyu: konyvtar_kijelolt && !kontextus.szovegmezo_fokusz,
            csillag_gomb: van_csillag_cel,
            forgat_balra_gomb: van_csillag_cel && !osszes_cel_video,
            forgat_jobbra_gomb: van_csillag_cel && !osszes_cel_video,
            nagyito_lathato: !nezo_nagyitas,
            illesztes_lathato: nezo_nagyitas,
            illesztes_gomb: true,
            tenyleges_meret_lathato: nezo_nagyitas,
            tenyleges_meret_gomb: true,
            feltoltes_gomb: van_talca && !kontextus.feltoltes_folyamatban,
            nyomtatas_gomb: van_nyomtatas_cel,
            email_gomb: van_nyomtatas_cel,
            export_gomb: konyvtar_kijelolt,
            rendeles_gomb: false,
            megosztas_gomb: false,
            blog_gomb: false,
            kollazs_gomb: konyvtar_kijelolt,
            mozgofilm_gomb: konyvtar_kijelolt,
            tobbi_gomb: true,
            // A PicasaPy `TrayContextMenu.qml` mind a hét menütétele feltétlen
            // engedélyezett (nincs `enabled` kötés), amit a `keptalca_meres.py` is igazol.
            menu_megjelenites_es_szerkesztes: true,
            menu_kijeloles_megtartasa: true,
            menu_kijeloles_eltavolitasa: true,
            menu_forgatas_jobbra: true,
            menu_forgatas_balra: true,
            menu_kereses_a_lemezen: true,
            menu_tulajdonsagok: true,
        }
    }

    /// Ellenőrzi az engedélyezést, végrehajtja a modell állapotváltozását, és visszaadja
    /// a kiadott parancsot. Üres célú parancs sosem megy ki: akkor `None` vagy hiba.
    pub fn vegrehajt(
        &mut self,
        muvelet: TalcaMuvelet,
        kontextus: &TalcaKontextus,
    ) -> Option<TalcaParancs> {
        use TalcaMuvelet as M;
        let eng = self.engedelyezes(kontextus);
        match muvelet {
            M::Megtartas => self.megtartas_parancs(eng.megtartas_gomb, kontextus),
            M::MegtartasGyorsbillentyu => {
                self.megtartas_parancs(eng.megtartas_gyorsbillentyu, kontextus)
            }
            M::MenuKijelolesMegtartasa => {
                self.megtartas_parancs(eng.menu_kijeloles_megtartasa, kontextus)
            }
            M::Urites | M::UritesMegerosites | M::UritesMegszakitasa => {
                self.teljes_urites_parancs(&muvelet, eng.urites_gomb)
            }
            M::RegiElemekEllenorzese
            | M::RegiElemekUritesMegerosites
            | M::RegiElemekUritesMellozese => self.regi_elemek_parancs(&muvelet),
            M::KijelolesEltavolitasa => {
                let utak = self.kijeloles_eltavolitasa(&kontextus.racs_kijeloles);
                nem_ures(utak, |utak| TalcaParancs::Eltavolitva { utak })
            }
            M::CsillagKapcsolas => {
                nem_ures(felso_sor_utak(eng.csillag_gomb, kontextus, false), |utak| {
                    TalcaParancs::CsillagKapcsolas { utak }
                })
            }
            M::ForgatasBalra => nem_ures(
                felso_sor_utak(eng.forgat_balra_gomb, kontextus, true),
                |utak| TalcaParancs::ForgatasBalra { utak },
            ),
            M::ForgatasJobbra => nem_ures(
                felso_sor_utak(eng.forgat_jobbra_gomb, kontextus, true),
                |utak| TalcaParancs::ForgatasJobbra { utak },
            ),
            M::NezoIllesztes => {
                (eng.illesztes_lathato && eng.illesztes_gomb).then_some(TalcaParancs::NezoIllesztes)
            }
            M::NezoTenylegesMeret => (eng.tenyleges_meret_lathato && eng.tenyleges_meret_gomb)
                .then_some(TalcaParancs::NezoTenylegesMeret),
            M::FeltoltesGoogleFotokba => eng.feltoltes_gomb.then(|| {
                talca_vagy_hiba(self.utak(), |utak| TalcaParancs::FeltoltesGoogleFotokba {
                    utak,
                })
            }),
            M::Nyomtatas => nem_ures(
                self.muveletsor_utak(eng.nyomtatas_gomb, kontextus),
                |utak| TalcaParancs::Nyomtatas { utak },
            ),
            M::Email => nem_ures(self.muveletsor_utak(eng.email_gomb, kontextus), |utak| {
                TalcaParancs::Email { utak }
            }),
            M::Exportalas => eng.export_gomb.then(|| self.export_parancs(kontextus)),
            M::Kollazs => nem_ures(self.muveletsor_utak(eng.kollazs_gomb, kontextus), |utak| {
                TalcaParancs::Kollazs { utak }
            }),
            M::Mozgofilm => nem_ures(
                self.muveletsor_utak(eng.mozgofilm_gomb, kontextus),
                |utak| TalcaParancs::Mozgofilm { utak },
            ),
            // Csak szellemelemekkel a PicasaPy `addHeldToAlbum` nem tesz semmit.
            M::AlbumhozAdas { album_kulcs } => {
                let kell = eng.albumhoz_gomb && !album_kulcs.trim().is_empty();
                let utak = if kell { self.utak() } else { Vec::new() };
                nem_ures(utak, |utak| TalcaParancs::AlbumhozAdas {
                    album_kulcs,
                    utak,
                })
            }
            // A PicasaPy `nezdEsSzerkeszd` nézőben nem tesz semmit; könyvtárban a hatásos
            // kijelölés rács szerinti első képét nyitja meg, a modell a jelölteket adja.
            M::MegjelenitesEsSzerkesztes => {
                let jeloltek = if kontextus.nezo_nyitva {
                    Vec::new()
                } else {
                    utvonalak(hatasos_kijeloles(kontextus))
                };
                nem_ures(jeloltek, |utak| TalcaParancs::MegjelenitesEsSzerkesztes {
                    utak,
                })
            }
            M::KeresesALemezen => nem_ures(self.kereses_utak(kontextus), |utak| {
                TalcaParancs::KeresesALemezen { utak }
            }),
            M::Tulajdonsagok => Some(TalcaParancs::Tulajdonsagok),
        }
    }

    /// A megtartás a kijelölési listán dolgozik (`holdRows(selectedIndexes)`).
    fn megtartas_parancs(
        &mut self,
        engedelyezett: bool,
        kontextus: &TalcaKontextus,
    ) -> Option<TalcaParancs> {
        if !engedelyezett || kontextus.racs_kijeloles.is_empty() {
            return None;
        }
        self.megtart(&kontextus.racs_kijeloles);
        Some(TalcaParancs::Megtartva {
            utak: utvonalak(&kontextus.racs_kijeloles),
        })
    }

    /// A teljes ürítés kérdése és két válasza (spec 4.1).
    fn teljes_urites_parancs(
        &mut self,
        muvelet: &TalcaMuvelet,
        engedelyezett: bool,
    ) -> Option<TalcaParancs> {
        match muvelet {
            TalcaMuvelet::Urites if engedelyezett => {
                self.urites_kerdes = Some(self.tartalom.clone());
                Some(TalcaParancs::UritesMegerositesKeres {
                    kerdes_angol: TELJES_URITES_KERDES_ANGOL,
                    kerdes_magyar: TELJES_URITES_KERDES_MAGYAR,
                    igen_angol: TELJES_URITES_IGEN_ANGOL,
                    igen_magyar: TELJES_URITES_IGEN_MAGYAR,
                })
            }
            TalcaMuvelet::UritesMegerosites if engedelyezett && self.urites_kerdes.is_some() => {
                self.urites();
                Some(TalcaParancs::Kiuritve)
            }
            TalcaMuvelet::UritesMegszakitasa => self
                .urites_kerdes
                .take()
                .map(|_| TalcaParancs::UritesMegszakitva),
            _ => None,
        }
    }

    /// A régóta tartott elemek kérdése és két válasza (spec 4.2 és 13.).
    fn regi_elemek_parancs(&mut self, muvelet: &TalcaMuvelet) -> Option<TalcaParancs> {
        match muvelet {
            TalcaMuvelet::RegiElemekEllenorzese => {
                self.regi_elemek_kerdese()
                    .then_some(TalcaParancs::RegiElemekUritesKeres {
                        kerdes_angol: REGI_ELEMEK_URITES_KERDES_ANGOL,
                        kerdes_magyar: REGI_ELEMEK_URITES_KERDES_MAGYAR,
                        igen_angol: REGI_ELEMEK_URITES_IGEN_ANGOL,
                        igen_magyar: REGI_ELEMEK_URITES_IGEN_MAGYAR,
                        nem_angol: REGI_ELEMEK_URITES_NEM_ANGOL,
                        nem_magyar: REGI_ELEMEK_URITES_NEM_MAGYAR,
                    })
            }
            TalcaMuvelet::RegiElemekUritesMegerosites => self
                .regi_elemek_uritese()
                .map(|utak| TalcaParancs::RegiElemekEltavolitva { utak }),
            TalcaMuvelet::RegiElemekUritesMellozese => self
                .regi_elemek_mellozese()
                .then_some(TalcaParancs::RegiElemekUritesMellozve),
            _ => None,
        }
    }

    /// A tálca alatti műveletsor célja a tálca tartalma (spec 8., `trayexec`, és 21.).
    /// Látszó elem nélkül a spec nem mondja meg a célt: a PicasaPy a rács kijelölésére,
    /// nézőben a megjelenített képre esik vissza.
    fn muveletsor_utak(&self, engedelyezett: bool, kontextus: &TalcaKontextus) -> Vec<PathBuf> {
        if !engedelyezett {
            return Vec::new();
        }
        let talcarol = self.utak();
        if !talcarol.is_empty() {
            talcarol
        } else if kontextus.nezo_nyitva {
            utvonalak(kontextus.nezo_foto.as_slice())
        } else {
            utvonalak(&kontextus.racs_kijeloles)
        }
    }

    /// Az export csak üres tálcánál nyúl a rácshoz: a csak szellemelemes tálca hiba
    /// (PicasaPy `exportHeld`, `noimages`).
    fn export_parancs(&self, kontextus: &TalcaKontextus) -> TalcaParancs {
        let utak = if self.ures() {
            utvonalak(&kontextus.racs_kijeloles)
        } else {
            self.utak()
        };
        talca_vagy_hiba(utak, |utak| TalcaParancs::Exportalas { utak })
    }

    /// A tálca saját kijelölése (spec 19.), ennek híján a rács hatásos kijelölése.
    fn kereses_utak(&self, kontextus: &TalcaKontextus) -> Vec<PathBuf> {
        let talcarol = self.talca_kijelolt_utak();
        if talcarol.is_empty() {
            return utvonalak(hatasos_kijeloles(kontextus));
        }
        talcarol
    }
}

/// A rács hatásos kijelölése (PicasaPy `effectiveRows`): a lista, ennek híján a kurzor.
fn hatasos_kijeloles(kontextus: &TalcaKontextus) -> &[TalcaFoto] {
    if kontextus.racs_kijeloles.is_empty() {
        kontextus.racs_kurzor.as_slice()
    } else {
        &kontextus.racs_kijeloles
    }
}

/// A csillag és a forgatás célja. Ezek nem a tálca alatti sorban ülnek, a spec nem mond
/// célt; a PicasaPy `TrayTopRow.qml` szerint nézőben a megjelenített kép, egynél több
/// kijelölt képnél a lista, különben a kurzor.
fn felso_sor_utak(engedelyezett: bool, kontextus: &TalcaKontextus, csak_kep: bool) -> Vec<PathBuf> {
    if !engedelyezett {
        return Vec::new();
    }
    let celok = if kontextus.nezo_nyitva {
        kontextus.nezo_foto.as_slice()
    } else if kontextus.racs_kijeloles.len() > 1 {
        &kontextus.racs_kijeloles
    } else {
        kontextus.racs_kurzor.as_slice()
    };
    celok
        .iter()
        .filter(|foto| !csak_kep || !foto.video)
        .map(|foto| foto.ut.clone())
        .collect()
}

/// Igaz, ha a forgatás tiltott, mert minden hatásos cél videó.
fn osszes_cel_video(kontextus: &TalcaKontextus) -> bool {
    let celok = if kontextus.nezo_nyitva {
        kontextus.nezo_foto.as_slice()
    } else {
        hatasos_kijeloles(kontextus)
    };
    !celok.is_empty() && celok.iter().all(|foto| foto.video)
}

fn utvonalak(fotok: &[TalcaFoto]) -> Vec<PathBuf> {
    fotok.iter().map(|foto| foto.ut.clone()).collect()
}

/// Cél nélkül nem megy ki parancs.
fn nem_ures(
    utak: Vec<PathBuf>,
    parancs: impl FnOnce(Vec<PathBuf>) -> TalcaParancs,
) -> Option<TalcaParancs> {
    (!utak.is_empty()).then(|| parancs(utak))
}

/// Cél nélkül a spec 5. őrfeltételének üzenete megy ki a parancs helyett.
fn talca_vagy_hiba(
    utak: Vec<PathBuf>,
    parancs: impl FnOnce(Vec<PathBuf>) -> TalcaParancs,
) -> TalcaParancs {
    nem_ures(utak, parancs).unwrap_or(TalcaParancs::UresTalcaHiba {
        uzenet_angol: ORFELTETEL_UZENET_ANGOL,
        uzenet_magyar: ORFELTETEL_UZENET_MAGYAR,
    })
}
