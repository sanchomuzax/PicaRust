//! A Mappakezelő figyelmeztetéseinek és megerősítéseinek felület nélküli modellje (#335): mikor
//! kérdez a program, mit mond, mit tesz a válasz után, mikor utasít el, és mit tesz az OK, a
//! Mégse, a Bezárás, a Súgó és az Esc.
//!
//! A mérce az eredeti Picasa (`docs/specs/picasa-mappakezelo.md` 5.3, 5.4, 6., 7. és 10. szakasz,
//! `docs/specs/picasa-arcfelismeres.md`), ahol a spec hallgat, a futtatott PicasaPy
//! (`qml/PicasaPy/FolderManagerDialog.qml`, `app/library_controller_folders.py`). A mért táblákat
//! a `tests/mappakezelo_megerosites_meres.py` állítja elő.
//!
//! Ahol a spec a PicasaPy ellenében dönt:
//!
//! - a teljes meghajtó és az arcfelismerés-kizárás kérdésének Igen és Nem gombja van (6.,
//!   gombkészlet: a burkoló 1-es típusa, `0x009bac47`), a PicasaPy Mégse gombja nincs; a kérdés
//!   válasz nélküli bezárása ([`Valasz::Elvetes`], Esc) a PicasaPy szerint semmit nem változtat;
//! - az arcfelismerés-kizárás kérdése csak akkor jön, ha az OK arcot vagy névcímkét törölne (6.,
//!   7.1); a PicasaPy minden kikapcsolásnál kérdez;
//! - a mappa állapotát és arckizártságát a legközelebbi, bejegyzéssel bíró ős adja (4.3, 5.4,
//!   `0x007c5ef0`), a meghajtó gyökeréről is: a külön figyelt vagy kizárt almappa saját bejegyzése
//!   a szülő választása alatt is él. A PicasaPy-ban a szülő függő választása erősebb a gyerek
//!   tárolt bejegyzésénél, a tárolt kizárása a külön figyelt gyereknél, a szülő függő arckapcsolója
//!   a gyerek tárolt kizárásánál, a `/` és a `C:\` bejegyzést pedig nem örökíti;
//! - a „Keresés mindig” a listán még nem álló mappát figyelt ős alatt is a figyelt lista végére
//!   fűzi (14.2, `0x007c2f5b`); a PicasaPy a lefedett mappát nem veszi fel.
//! - a tárolt `Mindig` scanlist-bejegyzést a PicasaPy `stateFor` nem mutatja, ha a mappa nincs a
//!   látható figyelt listában; ez a modell a spec legközelebbi saját bejegyzést választó szabályát
//!   követi (4.3, 5.4).
//! - a tárolt `Egyszer` bejegyzés a már beolvasott mappa almappáin is látszik, hogy a képtárban
//!   szereplő képek mellett ne piros X jelenjen meg (#695), de csak akkor, ha nincs figyelt vagy
//!   függő választással bíró ős: a PicasaPy futtatása szerint figyelt szülő alatt az almappa
//!   „mindig", függő „Eltávolítás" alatt „eltávolítás" (#747). Ilyen ős nélkül az almappa is
//!   „egyszer", a PicasaPy „none" értékétől eltérve, a #695 döntése szerint.
//!
//! Ahol a modell szándékosan a spec eredeti viselkedése helyett a PicasaPy-t követi:
//!
//! - a Súgó helyi súgóablakot nyit, nem böngészőt: a 7.2 szerinti cikk megszűnt, és a szakasz saját
//!   megoldást kér (`docs/decisions/mappakezelo-sugo-es-importgombok.md`);
//! - a figyelt mappa eltávolítása kérdez, Igen, Nem és Mégse gombbal, bár az eredeti ezt a kérdést
//!   sosem mutatja (6.3): tudatosan megtartott többlet
//!   (`docs/decisions/mappakezelo-eltavolitas-megerosito.md`, ADR-005).
//! - a Mappakezelő kérdéseinél látható a „Ne kérdezze meg újra” jelölő, és Igen válasznál az
//!   elnémítási döntés tárolható. A spec ezt nem részletezi, a futó PicasaPy mérése mindhárom
//!   kérdésnél látható jelölőt mutat.
//!
//! Ahol a modell a PicasaPy-tól spec nélkül tér el:
//!
//! - a súgóablak címében sima kötőjel áll;
//! - Esc nyitott súgónál előbb csak a súgót zárja be, a fő párbeszéd és függő változtatásai
//!   nyitva maradnak; a PicasaPy súgóablakának eseményszivárgását nem vesszük át;
//! - a `folderManagerRejectNotice` egyetlen OK gombot modellez. A PicasaPy QML-ben véletlenül
//!   látható üres Nem, Mégse és jelölő vezérlőit nem vesszük át; azok nem részei a modellnek.
//! - nyitott kérdés vagy elutasító ablak mögött a Mégse és a bezárás nem hat; a PicasaPy címsorról
//!   bezárt ablakának kérdése a következő megnyitáskor is ott marad.
//!
//! Ahol a spec hallgat, a modell a PicasaPy mért szövegeit és a megerősítő kérdések „Ne kérdezze
//! meg újra” jelölőjének viselkedését követi. Az elutasító ablak egyetlen OK gombját az integrátor
//! döntése rögzíti; a PicasaPy itt mért többi eleme szándékos eltérés.
//!
//! A modell a mentési modellre (#236, `pr_scan::mappakezelo`) épül: az OK eredménye a vezérlő
//! hívássora és a mentési piszkozat. A modell nem olvas és nem ír lemezt, adatbázist és beállítást
//! sem: az útvonalakat normalizálva, az arcadatot tartalmazó mappákat, a tárolt bejárási
//! bejegyzést ([`Tarolt`]) és az elnémított kérdéseket a hívó adja, a hívásokat és a tárolást a
//! hívó végzi.

#[path = "mappakezelo_megerosites_dontes.rs"]
mod dontes;
#[path = "mappakezelo_megerosites_szovegek.rs"]
mod szovegek;
#[path = "mappakezelo_megerosites_utak.rs"]
mod utak;

pub use dontes::{
    beadas_dontes, hatter_dontes, Dontes, Elutasitas, ElutasitasOk, Kerelem, MappaTeny,
};
pub use szovegek::{
    ErtesitesGomb, ErtesitesGombAzonosito, Felirat, Uzenet, ERTESITES_GOMBOK, GOMB_BEZAR,
    GOMB_IGEN, GOMB_MEGSE, GOMB_NEM, GOMB_OK, GOMB_SUGO, JELOLO_NE_KERDEZZE, KERDES_ARC_KIZARAS,
    KERDES_FIGYELT_ELTAVOLITAS, KERDES_TELJES_MEGHAJTO, PARBESZED_GOMBOK, SUGO_CIM, SUGO_SZOVEG,
};
pub use utak::teljes_meghajto;

use pr_scan::mappakezelo::{MappakezeloMentesiTerv, MappakezeloPiszkozat, ScanAllapot};

/// A mappaállapot azonosítója a vezérlő felé.
#[must_use]
pub const fn allapot_azonosito(allapot: ScanAllapot) -> &'static str {
    match allapot {
        ScanAllapot::Mindig => "always",
        ScanAllapot::Egyszer => "once",
        ScanAllapot::Kizar => "none",
    }
}

/// A vezérlő azonosítójának mappaállapota.
#[must_use]
pub fn allapot_azonositobol(azonosito: &str) -> Option<ScanAllapot> {
    [
        ScanAllapot::Mindig,
        ScanAllapot::Egyszer,
        ScanAllapot::Kizar,
    ]
    .into_iter()
    .find(|allapot| allapot_azonosito(*allapot) == azonosito)
}

/// A „Ne kérdezze meg újra” döntés kulcsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kulcs {
    TeljesMeghajto,
    FigyeltEltavolitas,
    ArcKizaras,
}

impl Kulcs {
    pub const MIND: [Self; 3] = [
        Self::TeljesMeghajto,
        Self::FigyeltEltavolitas,
        Self::ArcKizaras,
    ];

    /// A tárolt azonosító.
    #[must_use]
    pub const fn azonosito(self) -> &'static str {
        match self {
            Self::TeljesMeghajto => "watchWholeDrive",
            Self::FigyeltEltavolitas => "removeWatchedFolder",
            Self::ArcKizaras => "removeFacesFromExcludedFolder",
        }
    }

    #[must_use]
    pub fn azonositobol(azonosito: &str) -> Option<Self> {
        Self::MIND
            .into_iter()
            .find(|kulcs| kulcs.azonosito() == azonosito)
    }
}

/// A nyitott megerősítő kérdés.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kerdes {
    /// Teljes meghajtó figyelése. Igen: „Keresés mindig”; Nem: „Eltávolítás”, akármi volt előtte.
    TeljesMeghajto { utvonal: String },
    /// Figyelt mappa eltávolítása. Igen: „Eltávolítás”; Nem: nincs változás.
    FigyeltEltavolitas { utvonal: String },
    /// Az OK arcokat törölne. Igen: mentés; Nem: nincs mentés, a párbeszéd nyitva marad.
    ArcKizaras,
}

impl Kerdes {
    #[must_use]
    pub const fn kulcs(&self) -> Kulcs {
        match self {
            Self::TeljesMeghajto { .. } => Kulcs::TeljesMeghajto,
            Self::FigyeltEltavolitas { .. } => Kulcs::FigyeltEltavolitas,
            Self::ArcKizaras => Kulcs::ArcKizaras,
        }
    }

    /// Az érintett mappa; az arckizárás kérdése nem egyetlen mappára vonatkozik.
    #[must_use]
    pub fn utvonal(&self) -> Option<&str> {
        match self {
            Self::TeljesMeghajto { utvonal } | Self::FigyeltEltavolitas { utvonal } => {
                Some(utvonal)
            }
            Self::ArcKizaras => None,
        }
    }

    /// A kérdés gombjai balról jobbra. A teljes meghajtó és az arckizárás kérdése Igen és Nem pár
    /// (spec 6, a burkoló 1-es típusa, `0x009bac47`); a figyelt mappa eltávolításának kérdését az
    /// eredeti nem mutatja, ezért ott a futó PicasaPy három gombja áll.
    #[must_use]
    pub const fn gombok(&self) -> &'static [Kerdesgomb] {
        match self {
            Self::TeljesMeghajto { .. } | Self::ArcKizaras => IGEN_NEM,
            Self::FigyeltEltavolitas { .. } => IGEN_NEM_MEGSE,
        }
    }

    #[must_use]
    pub const fn szoveg(&self) -> Felirat {
        match self {
            Self::TeljesMeghajto { .. } => KERDES_TELJES_MEGHAJTO,
            Self::FigyeltEltavolitas { .. } => KERDES_FIGYELT_ELTAVOLITAS,
            Self::ArcKizaras => KERDES_ARC_KIZARAS,
        }
    }
}

/// A megerősítő kérdésre adott válasz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Valasz {
    Igen,
    Nem,
    /// Válasz nélküli bezárás.
    Elvetes,
}

/// A megerősítő kérdés egy gombja és a megnyomásának jelentése.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kerdesgomb {
    pub felirat: Felirat,
    pub valasz: Valasz,
}

const fn gomb(felirat: Felirat, valasz: Valasz) -> Kerdesgomb {
    Kerdesgomb { felirat, valasz }
}

const IGEN_NEM: &[Kerdesgomb] = &[gomb(GOMB_IGEN, Valasz::Igen), gomb(GOMB_NEM, Valasz::Nem)];
const IGEN_NEM_MEGSE: &[Kerdesgomb] = &[
    gomb(GOMB_IGEN, Valasz::Igen),
    gomb(GOMB_NEM, Valasz::Nem),
    gomb(GOMB_MEGSE, Valasz::Elvetes),
];

/// A mappára érvényes tárolt bejárási bejegyzés, ahogy a hívó a scanlistből kikeresi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tarolt<'a> {
    /// A mappa, amelyen a bejegyzés áll: maga a kérdezett mappa, vagy egy őse.
    pub gyoker: &'a str,
    pub allapot: ScanAllapot,
}

/// Az OK egy vezérlőhívása. A hívó a teljes sort a mentés zárójelén belül hajtja végre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vezerlohivas {
    Eltavolit(String),
    Figyel(String),
    Allapot(String, ScanAllapot),
    EgyszerBeolvas(String),
    /// Az igaz érték bekapcsolja, a hamis kikapcsolja az arcfelismerést.
    Arcfelismeres(String, bool),
}

/// Amit az OK végrehajtat: a vezérlőhívások és a mentési piszkozat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mentes {
    hivasok: Vec<Vezerlohivas>,
    piszkozat: MappakezeloPiszkozat,
    arckizart: Vec<String>,
}

impl Mentes {
    #[must_use]
    pub fn hivasok(&self) -> &[Vezerlohivas] {
        &self.hivasok
    }

    #[must_use]
    pub const fn piszkozat(&self) -> &MappakezeloPiszkozat {
        &self.piszkozat
    }

    /// A mentési terv; a figyelt mappák végső listáját a hívások lefutása után a hívó ismeri.
    #[must_use]
    pub fn terv(&self, figyelt: &[String]) -> MappakezeloMentesiTerv {
        self.piszkozat.to_plan(figyelt, &self.arckizart)
    }
}

/// A válasz következménye.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valaszeredmeny {
    pub munkamenet: Munkamenet,
    /// Végrehajtandó mentés, ha a válasz lezárta az OK-t.
    pub mentes: Option<Mentes>,
    /// Elnémítandó kérdés, amelyet a hívónak tárolnia kell.
    pub elnemitando: Option<Kulcs>,
}

/// A Mappakezelő egy munkamenete. Minden művelet új példányt ad.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Munkamenet {
    nyitva: bool,
    sugo: bool,
    figyelt: Vec<String>,
    arckizart: Vec<String>,
    lathato: Vec<String>,
    allapotok: Vec<(String, ScanAllapot)>,
    arcok: Vec<(String, bool)>,
    kerdes: Option<Kerdes>,
    ertesites: Option<Elutasitas>,
    elnemitott: Vec<Kulcs>,
}

impl Munkamenet {
    /// A megnyitott párbeszéd a figyelt és az arcfelismerésből kizárt mappák tárolt listájával.
    #[must_use]
    pub fn nyit(figyelt: &[String], arckizart: &[String], elnemitott: &[Kulcs]) -> Self {
        Self {
            nyitva: true,
            figyelt: figyelt.to_vec(),
            arckizart: arckizart.to_vec(),
            lathato: figyelt.to_vec(),
            elnemitott: elnemitott.to_vec(),
            ..Self::default()
        }
    }

    /// Újranyitás: a függő módosítások elvesznek; a még nem látott elutasítás, a nyitva maradt
    /// súgóablak és az elnémítások megmaradnak.
    #[must_use]
    pub fn ujranyit(&self, figyelt: &[String], arckizart: &[String]) -> Self {
        Self {
            sugo: self.sugo,
            ertesites: self.ertesites.clone(),
            ..Self::nyit(figyelt, arckizart, &self.elnemitott)
        }
    }

    #[must_use]
    pub const fn nyitva(&self) -> bool {
        self.nyitva
    }

    #[must_use]
    pub const fn sugo_nyitva(&self) -> bool {
        self.sugo
    }

    #[must_use]
    pub const fn kerdes(&self) -> Option<&Kerdes> {
        self.kerdes.as_ref()
    }

    /// A látható elutasítás; zárt párbeszédnél nem látszik.
    #[must_use]
    pub fn ertesites(&self) -> Option<&Elutasitas> {
        self.ertesites.as_ref().filter(|_| self.nyitva)
    }

    /// A „Figyelt mappák” lista a függő módosításokkal.
    #[must_use]
    pub fn figyelt_lista(&self) -> &[String] {
        &self.lathato
    }

    #[must_use]
    pub fn fuggo_allapotok(&self) -> &[(String, ScanAllapot)] {
        &self.allapotok
    }

    #[must_use]
    pub fn fuggo_arckapcsolok(&self) -> &[(String, bool)] {
        &self.arcok
    }

    #[must_use]
    pub fn elnemitott(&self) -> &[Kulcs] {
        &self.elnemitott
    }

    /// A mappa látható állapota. A legközelebbi bejegyzés dönt (spec 4.3, 5.4): a függő választás,
    /// a vezérlő tárolt bejegyzése és a látható figyelt lista (4.4/b) közül a legmélyebb gyökerű.
    /// Mindhárom az almappákra is érvényes: a `Mindig` és a `Kizar` a PicasaPy
    /// `folderManagerStateFor` szerint, az `Egyszer` azért, mert a beolvasott mappa almappáinak
    /// képei már a képtárban vannak (#695). Az örökölt `Egyszer` a leggyengébb: figyelt vagy
    /// függő választással bíró ős alatt az ős állapota látszik, ahogy a PicasaPy futtatása mutatja
    /// (#747); a pontosan erre a mappára szóló `Egyszer` a legközelebbi bejegyzésként dönt.
    /// Azonos mappán a függő választás erősebb, ahogy a PicasaPy `stateFor`-ban.
    #[must_use]
    pub fn allapot(&self, utvonal: &str, tarolt: Option<Tarolt<'_>>) -> ScanAllapot {
        if utvonal.is_empty() {
            return ScanAllapot::Egyszer;
        }
        let fuggo = utak::legkozelebbi(&self.allapotok, utvonal);
        let tarolt = tarolt
            .filter(|bejegyzes| utak::alatta(utvonal, bejegyzes.gyoker))
            .map(|bejegyzes| (bejegyzes.gyoker, bejegyzes.allapot));
        let figyelt = utak::legkozelebbi_gyoker(&self.lathato, utvonal)
            .map(|gyoker| (gyoker, ScanAllapot::Mindig));
        let orokolt_egyszer = tarolt.is_some_and(|(gyoker, allapot)| {
            allapot == ScanAllapot::Egyszer && !utak::alatta(gyoker, utvonal)
        });
        if orokolt_egyszer {
            if let Some(allapot) = utak::legmelyebb([fuggo, figyelt].into_iter().flatten()) {
                return allapot;
            }
            return ScanAllapot::Egyszer;
        }
        utak::legmelyebb([fuggo, tarolt, figyelt].into_iter().flatten())
            .unwrap_or(ScanAllapot::Kizar)
    }

    /// Igaz, ha a mappa (maga vagy őse révén) ki van zárva az arcfelismerésből. A legközelebbi
    /// bejegyzés dönt (spec 5.4, `0x007c5ef0`): a függő kapcsoló és a tárolt kizárás közül a
    /// mélyebb gyökerű, ugyanazon a mappán a függő.
    #[must_use]
    pub fn arc_kizart(&self, utvonal: &str) -> bool {
        let fuggo = utak::legkozelebbi(&self.arcok, utvonal)
            .map(|(gyoker, bekapcsolva)| (gyoker, !bekapcsolva));
        let tarolt =
            utak::legkozelebbi_gyoker(&self.arckizart, utvonal).map(|gyoker| (gyoker, true));
        utak::legmelyebb([fuggo, tarolt].into_iter().flatten()).unwrap_or(false)
    }

    /// Igaz, ha a mappa szülője (vagy annak őse) ki van zárva az arcfelismerésből.
    #[must_use]
    pub fn szulo_arc_kizart(&self, utvonal: &str) -> bool {
        utak::szulo(utvonal).is_some_and(|szulo| self.arc_kizart(szulo))
    }

    /// Az arcfelismerés-kapcsoló él: van beolvasott mappa, és a szülője nincs kizárva.
    #[must_use]
    pub fn arckapcsolo_elerheto(&self, utvonal: &str, tarolt: Option<Tarolt<'_>>) -> bool {
        !utvonal.is_empty()
            && self.allapot(utvonal, tarolt) != ScanAllapot::Kizar
            && !self.szulo_arc_kizart(utvonal)
    }

    /// Egy állapot választása a mappára: kérdést nyit, vagy átvezeti a függő módosítások közé.
    #[must_use]
    pub fn valassz(&self, utvonal: &str, allapot: ScanAllapot) -> Self {
        if self.foglalt() || utvonal.is_empty() {
            return self.clone();
        }
        let kerdes = match allapot {
            ScanAllapot::Mindig if teljes_meghajto(utvonal) => Some(Kerdes::TeljesMeghajto {
                utvonal: utvonal.to_owned(),
            }),
            ScanAllapot::Kizar if tartalmazza(&self.figyelt, utvonal) => {
                Some(Kerdes::FigyeltEltavolitas {
                    utvonal: utvonal.to_owned(),
                })
            }
            _ => None,
        };
        match kerdes {
            Some(kerdes) if !self.nema(kerdes.kulcs()) => Self {
                kerdes: Some(kerdes),
                ..self.clone()
            },
            _ => self.atvezet(utvonal, allapot),
        }
    }

    /// Az arcfelismerés kapcsolása; letiltott kapcsolónál nem történik semmi.
    #[must_use]
    pub fn arckapcsolo(
        &self,
        utvonal: &str,
        bekapcsolva: bool,
        tarolt: Option<Tarolt<'_>>,
    ) -> Self {
        if self.foglalt() || !self.arckapcsolo_elerheto(utvonal, tarolt) {
            return self.clone();
        }
        Self {
            arcok: beallitva(&self.arcok, utvonal, bekapcsolva),
            ..self.clone()
        }
    }

    /// Az újonnan kizárandó mappák; a hívó ezek alatt keresi meg az arcot vagy névcímkét
    /// tartalmazó mappákat az [`Self::ok`] számára.
    #[must_use]
    pub fn fuggo_kizarasok(&self) -> Vec<&str> {
        self.arcok
            .iter()
            .filter(|(utvonal, bekapcsolva)| !bekapcsolva && !tartalmazza(&self.arckizart, utvonal))
            .map(|(utvonal, _)| utvonal.as_str())
            .collect()
    }

    /// Az OK. Az `arcos` az arcot vagy névcímkét tartalmazó mappák listája: ha egy új kizárás
    /// ilyet érint, előbb kérdés jön, és mentés csak az Igen után van.
    #[must_use]
    pub fn ok(&self, arcos: &[String]) -> (Self, Option<Mentes>) {
        if self.foglalt() {
            return (self.clone(), None);
        }
        let torolne = arcos.iter().any(|mappa| {
            let korabban_kizart = self
                .arckizart
                .iter()
                .any(|gyoker| utak::alatta(mappa, gyoker));
            !korabban_kizart && self.arc_kizart(mappa)
        });
        if torolne && !self.nema(Kulcs::ArcKizaras) {
            let kerdez = Self {
                kerdes: Some(Kerdes::ArcKizaras),
                ..self.clone()
            };
            return (kerdez, None);
        }
        (self.elvetve(), Some(self.mentes()))
    }

    /// A nyitott kérdés megválaszolása. A jelölő csak Igen válasznál némít.
    #[must_use]
    pub fn valaszol(&self, valasz: Valasz, ne_kerdezze: bool) -> Valaszeredmeny {
        let nyitott = self
            .kerdes
            .clone()
            .filter(|_| self.nyitva && self.ertesites.is_none());
        let Some(kerdes) = nyitott else {
            return Valaszeredmeny {
                munkamenet: self.clone(),
                mentes: None,
                elnemitando: None,
            };
        };
        let elnemitando = (valasz == Valasz::Igen && ne_kerdezze).then(|| kerdes.kulcs());
        let alap = Self {
            kerdes: None,
            elnemitott: bovitve(&self.elnemitott, elnemitando),
            ..self.clone()
        };
        let (munkamenet, mentes) = match (&kerdes, valasz) {
            (Kerdes::TeljesMeghajto { utvonal }, Valasz::Igen) => {
                (alap.atvezet(utvonal, ScanAllapot::Mindig), None)
            }
            (Kerdes::TeljesMeghajto { utvonal }, Valasz::Nem)
            | (Kerdes::FigyeltEltavolitas { utvonal }, Valasz::Igen) => {
                (alap.atvezet(utvonal, ScanAllapot::Kizar), None)
            }
            (Kerdes::ArcKizaras, Valasz::Igen) => (alap.elvetve(), Some(alap.mentes())),
            _ => (alap, None),
        };
        Valaszeredmeny {
            munkamenet,
            mentes,
            elnemitando,
        }
    }

    /// A Mégse gomb és az ablak bezárása: a függő módosítások elvesznek, mentés nincs.
    #[must_use]
    pub fn megse(&self) -> Self {
        if self.foglalt() {
            return self.clone();
        }
        self.elvetve()
    }

    /// Az Esc a legfelső modális ablakot zárja be: elutasítás, kérdés, súgó; különben a Mégsével
    /// azonos. A súgó bezárása a fő párbeszédet és annak függő módosításait nyitva hagyja.
    #[must_use]
    pub fn esc(&self) -> Self {
        if !self.nyitva {
            self.clone()
        } else if self.ertesites.is_some() {
            self.ertesites_ok()
        } else if self.kerdes.is_some() {
            self.valaszol(Valasz::Elvetes, false).munkamenet
        } else if self.sugo {
            self.sugo_bezar()
        } else {
            self.elvetve()
        }
    }

    /// A Súgó gomb: a súgóablak megnyitása; a függő módosítások maradnak.
    #[must_use]
    pub fn sugo_megnyit(&self) -> Self {
        if self.foglalt() {
            return self.clone();
        }
        Self {
            sugo: true,
            ..self.clone()
        }
    }

    /// A súgóablak Bezárás gombja: csak a súgót zárja be.
    #[must_use]
    pub fn sugo_bezar(&self) -> Self {
        Self {
            sugo: false,
            ..self.clone()
        }
    }

    /// A vezérlő elutasítása futás közben; zárt párbeszéd nem veszi át.
    #[must_use]
    pub fn elutasitva(&self, elutasitas: Elutasitas) -> Self {
        if !self.nyitva {
            return self.clone();
        }
        self.mentesi_elutasitas(elutasitas)
    }

    /// Az OK mentése közben jött elutasítás: a következő megnyitáskor látszik. Több közül az
    /// utolsó marad.
    #[must_use]
    pub fn mentesi_elutasitas(&self, elutasitas: Elutasitas) -> Self {
        Self {
            ertesites: Some(elutasitas),
            ..self.clone()
        }
    }

    /// Az elutasító ablak OK gombja.
    #[must_use]
    pub fn ertesites_ok(&self) -> Self {
        if !self.nyitva {
            return self.clone();
        }
        Self {
            ertesites: None,
            ..self.clone()
        }
    }

    /// Az elutasító ablak egyetlen, látható OK gombja.
    #[must_use]
    pub fn ertesites_valaszol(&self) -> Self {
        if self.ertesites().is_none() {
            return self.clone();
        }
        self.ertesites_ok()
    }

    /// Zárt párbeszéd, vagy egy modális ablak tartja a bemenetet.
    const fn foglalt(&self) -> bool {
        !self.nyitva || self.sugo || self.kerdes.is_some() || self.ertesites.is_some()
    }

    fn nema(&self, kulcs: Kulcs) -> bool {
        self.elnemitott.contains(&kulcs)
    }

    /// Bezárt párbeszéd függő módosítások és kérdés nélkül.
    fn elvetve(&self) -> Self {
        Self {
            nyitva: false,
            lathato: self.figyelt.clone(),
            allapotok: Vec::new(),
            arcok: Vec::new(),
            kerdes: None,
            ..self.clone()
        }
    }

    /// Az állapot átvezetése a függő módosítások közé és a látható figyelt listába: a „Keresés
    /// mindig” a listán még nem álló mappát a végére fűzi (spec 14.2, `0x007c2f5b`), a másik két
    /// választás csak a pontosan egyező bejegyzést veszi le (`0x007c4184`, ill. a PicasaPy).
    fn atvezet(&self, utvonal: &str, allapot: ScanAllapot) -> Self {
        let lathato = if allapot != ScanAllapot::Mindig {
            self.lathato
                .iter()
                .filter(|mappa| *mappa != utvonal)
                .cloned()
                .collect()
        } else if tartalmazza(&self.lathato, utvonal) {
            self.lathato.clone()
        } else {
            [self.lathato.as_slice(), &[utvonal.to_owned()]].concat()
        };
        Self {
            lathato,
            allapotok: beallitva(&self.allapotok, utvonal, allapot),
            ..self.clone()
        }
    }

    /// A függő módosításokból a vezérlő hívássora, a mért sorrendben.
    fn hivasok(&self) -> Vec<Vezerlohivas> {
        let eltunt = self
            .figyelt
            .iter()
            .filter(|mappa| !tartalmazza(&self.lathato, mappa))
            .map(|mappa| Vezerlohivas::Eltavolit(mappa.clone()));
        let uj = self
            .lathato
            .iter()
            .filter(|mappa| !tartalmazza(&self.figyelt, mappa))
            .map(|mappa| Vezerlohivas::Figyel(mappa.clone()));
        let allapotok = self
            .allapotok
            .iter()
            .map(|(mappa, allapot)| Vezerlohivas::Allapot(mappa.clone(), *allapot));
        let utohivasok = self
            .allapotok
            .iter()
            .filter_map(|(mappa, allapot)| match allapot {
                ScanAllapot::Egyszer => Some(Vezerlohivas::EgyszerBeolvas(mappa.clone())),
                ScanAllapot::Kizar if !tartalmazza(&self.figyelt, mappa) => {
                    Some(Vezerlohivas::Eltavolit(mappa.clone()))
                }
                _ => None,
            });
        let arcok = self
            .arcok
            .iter()
            .map(|(mappa, be)| Vezerlohivas::Arcfelismeres(mappa.clone(), *be));
        eltunt
            .chain(uj)
            .chain(allapotok)
            .chain(utohivasok)
            .chain(arcok)
            .collect()
    }

    /// A hívássor és a belőle következő mentési piszkozat: minden eltávolítás sírkövet kap, az
    /// arckapcsoló pedig csak tényleges listaváltozást jegyez fel.
    fn mentes(&self) -> Mentes {
        let hivasok = self.hivasok();
        let kezdet = (MappakezeloPiszkozat::default(), self.arckizart.clone());
        let (piszkozat, arckizart) =
            hivasok
                .iter()
                .fold(kezdet, |(piszkozat, kizart), hivas| match hivas {
                    Vezerlohivas::Eltavolit(mappa) => (piszkozat.with_tombstone(mappa), kizart),
                    Vezerlohivas::Arcfelismeres(mappa, be)
                        if *be == tartalmazza(&kizart, mappa) =>
                    {
                        (
                            piszkozat.with_face_change(mappa, *be),
                            atkapcsolva(&kizart, mappa, *be),
                        )
                    }
                    _ => (piszkozat, kizart),
                });
        Mentes {
            hivasok,
            piszkozat,
            arckizart,
        }
    }
}

fn tartalmazza(lista: &[String], utvonal: &str) -> bool {
    lista.iter().any(|elem| elem == utvonal)
}

/// A kulcs értékének cseréje a helyén, vagy új pár a lista végén.
fn beallitva<T: Copy>(parok: &[(String, T)], utvonal: &str, ertek: T) -> Vec<(String, T)> {
    let megvan = parok.iter().any(|(kulcs, _)| kulcs == utvonal);
    let cserelt = parok.iter().map(|(kulcs, regi)| {
        let uj = if kulcs == utvonal { ertek } else { *regi };
        (kulcs.clone(), uj)
    });
    let hozzaadott = (!megvan).then(|| (utvonal.to_owned(), ertek));
    cserelt.chain(hozzaadott).collect()
}

fn bovitve(kulcsok: &[Kulcs], uj: Option<Kulcs>) -> Vec<Kulcs> {
    let hozzaadott = uj.filter(|kulcs| !kulcsok.contains(kulcs));
    kulcsok.iter().copied().chain(hozzaadott).collect()
}

/// A kizárt lista a kapcsoló után: bekapcsoláskor lekerül róla a mappa, kikapcsoláskor felkerül.
fn atkapcsolva(kizart: &[String], utvonal: &str, bekapcsolva: bool) -> Vec<String> {
    let tobbi = kizart.iter().filter(|mappa| *mappa != utvonal).cloned();
    let hozzaadott = (!bekapcsolva).then(|| utvonal.to_owned());
    tobbi.chain(hozzaadott).collect()
}

#[cfg(test)]
#[path = "mappakezelo_megerosites_tesztek.rs"]
mod mappakezelo_megerosites_tesztek;

#[cfg(test)]
#[path = "mappakezelo_megerosites_meres_tesztek.rs"]
mod mappakezelo_megerosites_meres_tesztek;
