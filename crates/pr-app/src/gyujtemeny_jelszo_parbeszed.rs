//! A jelszópárbeszéd (`CollectionPasswordDialog`) állapota és lépései. Minden lépés új értéket
//! ad; a lezárt párbeszéd következménye a [`Lezaras`].

use super::{
    Cel, Felirat, GyujtemenyAllapot, Jelszo, Lenyomat, Lezaras, So, Tarolas, CIM, GOMB_MEGADAS,
    GOMB_MEGNYITAS, HATOKOR_FIGYELMEZTETES, KERDES_HASZNALAT, KERDES_MEGNYITAS, NEM_EGYEZNEK,
    NINCS_JELSZO,
};

/// A párbeszéd üzemmódja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mod {
    /// Még nincs jelszó: új megadása.
    Beallitas,
    /// Van jelszó: megnyitás, csere vagy eltávolítás.
    Kezeles,
    /// A meglévő jelszó cseréje.
    Csere,
}

/// A párbeszéd beviteli mezői.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mezo {
    Jelenlegi,
    Uj,
    Ellenorzes,
}

/// Egy lépés eredménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Valasz {
    Nyitva(JelszoParbeszed),
    Lezarva(Lezaras),
}

/// A nyitott jelszópárbeszéd.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JelszoParbeszed {
    allapot: GyujtemenyAllapot,
    uzemmod: Mod,
    jelenlegi: Jelszo,
    uj: Jelszo,
    ellenorzes: Jelszo,
    erosebb: bool,
}

impl JelszoParbeszed {
    /// A jelszóparancs párbeszéde: jelszó nélkül megadás, meglévő jelszónál kezelés.
    #[must_use]
    pub fn megnyit(allapot: GyujtemenyAllapot) -> Self {
        let uzemmod = if allapot.van_jelszo() {
            Mod::Kezeles
        } else {
            Mod::Beallitas
        };
        Self {
            allapot,
            uzemmod,
            jelenlegi: Jelszo::default(),
            uj: Jelszo::default(),
            ellenorzes: Jelszo::default(),
            erosebb: false,
        }
    }

    /// A gyűjtemény megnyitásakor: csak a zárt, jelszavas gyűjtemény kér jelszót.
    #[must_use]
    pub fn kapu(allapot: GyujtemenyAllapot) -> Option<Self> {
        allapot.jelszo_kell().then(|| Self::megnyit(allapot))
    }

    #[must_use]
    pub fn allapot(&self) -> &GyujtemenyAllapot {
        &self.allapot
    }

    #[must_use]
    pub fn uzemmod(&self) -> Mod {
        self.uzemmod
    }

    /// A jelenlegi jelszót cserénél csak a még fel nem oldott gyűjtemény kéri.
    #[must_use]
    pub fn mezo_lathato(&self, mezo: Mezo) -> bool {
        match mezo {
            Mezo::Jelenlegi => {
                self.uzemmod == Mod::Kezeles
                    || (self.uzemmod == Mod::Csere && self.allapot.jelszo_kell())
            }
            Mezo::Uj | Mezo::Ellenorzes => self.uzemmod != Mod::Kezeles,
        }
    }

    #[must_use]
    pub fn mezo(&self, mezo: Mezo) -> &str {
        match mezo {
            Mezo::Jelenlegi => self.jelenlegi.szoveg(),
            Mezo::Uj => self.uj.szoveg(),
            Mezo::Ellenorzes => self.ellenorzes.szoveg(),
        }
    }

    /// A mező új tartalma; a nem látható mező nem írható.
    #[must_use]
    pub fn with_mezo(&self, mezo: Mezo, ertek: &str) -> Self {
        if !self.mezo_lathato(mezo) {
            return self.clone();
        }
        let ertek = Jelszo::uj(ertek);
        let alap = self.clone();
        match mezo {
            Mezo::Jelenlegi => Self {
                jelenlegi: ertek,
                ..alap
            },
            Mezo::Uj => Self { uj: ertek, ..alap },
            Mezo::Ellenorzes => Self {
                ellenorzes: ertek,
                ..alap
            },
        }
    }

    /// Erősebb védelmet csak a rejtett mappák új jelszava kaphat.
    #[must_use]
    pub fn erosebb_lathato(&self) -> bool {
        self.rejtett() && self.uzemmod != Mod::Kezeles
    }

    #[must_use]
    pub fn erosebb(&self) -> bool {
        self.erosebb
    }

    #[must_use]
    pub fn with_erosebb(&self, erosebb: bool) -> Self {
        if !self.erosebb_lathato() {
            return self.clone();
        }
        Self {
            erosebb,
            ..self.clone()
        }
    }

    /// A kezelőmód két gombja: jelszó megadása vagy módosítása, illetve törlése.
    #[must_use]
    pub fn kezelo_gombok_lathatok(&self) -> bool {
        self.uzemmod == Mod::Kezeles
    }

    #[must_use]
    pub fn cim(&self) -> Felirat {
        CIM
    }

    #[must_use]
    pub fn kerdes(&self) -> Felirat {
        match self.uzemmod {
            Mod::Kezeles => KERDES_MEGNYITAS,
            Mod::Beallitas | Mod::Csere => KERDES_HASZNALAT,
        }
    }

    #[must_use]
    pub fn bekuldes_gomb(&self) -> Felirat {
        match self.uzemmod {
            Mod::Kezeles => GOMB_MEGNYITAS,
            Mod::Beallitas | Mod::Csere => GOMB_MEGADAS,
        }
    }

    /// A rejtett mappáknál végig látszik, hogy a jelszó a fájlokat nem védi.
    #[must_use]
    pub fn figyelmeztetes(&self) -> Option<Felirat> {
        self.rejtett().then_some(HATOKOR_FIGYELMEZTETES)
    }

    /// Az eltérés jelzése, ha mindkét új mező ki van töltve, de nem azonos.
    #[must_use]
    pub fn eltero_jelzes(&self) -> Option<Felirat> {
        (self.uzemmod != Mod::Kezeles
            && !self.uj.ures()
            && !self.ellenorzes.ures()
            && self.uj != self.ellenorzes)
            .then_some(NEM_EGYEZNEK)
    }

    /// Él-e a beküldés gombja. Két üres új mező is beküldhető: az üres új jelszó töröl.
    #[must_use]
    pub fn bekuldheto(&self) -> bool {
        match self.uzemmod {
            Mod::Kezeles => !self.jelenlegi.ures(),
            Mod::Beallitas | Mod::Csere => self.uj == self.ellenorzes,
        }
    }

    /// A beküldés gombja. A só csak az erősebb védelemhez kell.
    #[must_use]
    pub fn bekuldes(&self, so: &So) -> Valasz {
        if !self.bekuldheto() {
            return self.valtozas_nelkul();
        }
        match self.uzemmod {
            Mod::Kezeles => self.megnyitas(),
            Mod::Beallitas => self.beallitas(so),
            Mod::Csere => self.csere(so),
        }
    }

    /// Enter egy mezőben: kezelőmódban a jelenlegi, különben az új mezőkből küld be.
    #[must_use]
    pub fn enter(&self, mezo: Mezo, so: &So) -> Valasz {
        let bekuldo = (mezo == Mezo::Jelenlegi) == (self.uzemmod == Mod::Kezeles);
        if bekuldo && self.mezo_lathato(mezo) {
            self.bekuldes(so)
        } else {
            self.valtozas_nelkul()
        }
    }

    /// A kezelőmód jelszómódosító gombja: zárt gyűjteménynél a helyes jelenlegi jelszó után
    /// vált cseremódra, rossz jelszóra a bekérő ismétlődik.
    #[must_use]
    pub fn csere_kerese(&self) -> Self {
        let zart = self.allapot.jelszo_kell();
        if self.uzemmod != Mod::Kezeles || (zart && self.jelenlegi.ures()) {
            return self.clone();
        }
        if !self.igazolt() {
            return self.jelenlegi_nelkul();
        }
        let jelenlegi = if zart {
            self.jelenlegi.clone()
        } else {
            Jelszo::default()
        };
        Self {
            uzemmod: Mod::Csere,
            jelenlegi,
            uj: Jelszo::default(),
            ellenorzes: Jelszo::default(),
            ..self.clone()
        }
    }

    /// A kezelőmód törlő gombja.
    #[must_use]
    pub fn eltavolitas(&self) -> Valasz {
        if self.uzemmod != Mod::Kezeles {
            return self.valtozas_nelkul();
        }
        if !self.igazolt() {
            return self.elutasitva();
        }
        self.modositva(Tarolas::Torol, None)
    }

    /// Mégse: sem a tároló, sem a feloldottság nem változik.
    #[must_use]
    pub fn megse(&self) -> Lezaras {
        Lezaras {
            tarolas: Tarolas::Valtozatlan,
            feloldva: self.allapot.feloldva,
            rejtett_kapcsolo: None,
            uzenet: None,
        }
    }

    fn rejtett(&self) -> bool {
        self.allapot.cel == Cel::RejtettMappak
    }

    /// A módosítás joga: feloldott gyűjteménynél megvan, zártnál a jelenlegi jelszó adja.
    fn igazolt(&self) -> bool {
        !self.allapot.jelszo_kell() || self.allapot.lenyomat.egyezik(&self.jelenlegi)
    }

    fn valtozas_nelkul(&self) -> Valasz {
        Valasz::Nyitva(self.clone())
    }

    fn jelenlegi_nelkul(&self) -> Self {
        Self {
            jelenlegi: Jelszo::default(),
            ..self.clone()
        }
    }

    /// Rossz jelszó: a bekérő ismétlődik, külön hibaüzenet nélkül.
    fn elutasitva(&self) -> Valasz {
        Valasz::Nyitva(self.jelenlegi_nelkul())
    }

    fn megnyitas(&self) -> Valasz {
        if !self.allapot.lenyomat.egyezik(&self.jelenlegi) {
            return self.elutasitva();
        }
        Valasz::Lezarva(Lezaras {
            feloldva: true,
            rejtett_kapcsolo: self.rejtett().then_some(true),
            ..self.megse()
        })
    }

    fn beallitas(&self, so: &So) -> Valasz {
        if self.uj.ures() {
            return Valasz::Lezarva(Lezaras {
                uzenet: Some(NINCS_JELSZO),
                ..self.megse()
            });
        }
        // az új jelszó azonnal zár
        Valasz::Lezarva(Lezaras {
            tarolas: Tarolas::Beir(self.uj_lenyomat(so)),
            feloldva: false,
            rejtett_kapcsolo: self.rejtett().then_some(false),
            uzenet: None,
        })
    }

    fn csere(&self, so: &So) -> Valasz {
        if !self.igazolt() {
            return self.elutasitva();
        }
        if self.uj.ures() {
            return self.modositva(Tarolas::Torol, Some(NINCS_JELSZO));
        }
        let lenyomat = self.uj_lenyomat(so);
        // a PicasaPy sajátossága: felhasználói gyűjteménynél a változatlan érték nem íródik be,
        // és a párbeszéd nyitva marad
        if !self.rejtett() && lenyomat == self.allapot.lenyomat {
            return self.valtozas_nelkul();
        }
        self.modositva(Tarolas::Beir(lenyomat), None)
    }

    /// Csere vagy törlés után a felhasználói gyűjtemény feloldva marad, a rejtett mappák
    /// zárulnak, és a kapcsolójuk kikapcsol.
    fn modositva(&self, tarolas: Tarolas, uzenet: Option<Felirat>) -> Valasz {
        Valasz::Lezarva(Lezaras {
            tarolas,
            feloldva: !self.rejtett(),
            rejtett_kapcsolo: self.rejtett().then_some(false),
            uzenet,
        })
    }

    fn uj_lenyomat(&self, so: &So) -> Lenyomat {
        if self.erosebb {
            Lenyomat::erosebb(&self.uj, so)
        } else {
            Lenyomat::picasa(&self.uj)
        }
    }
}
