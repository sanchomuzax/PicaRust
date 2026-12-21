//! A gyűjtemény jelszavának felület nélküli modellje (#329): jelszóbekérés, elfogadás és
//! elutasítás, jelszó megadása, cseréje és törlése, erősebb védelem, tárolandó lenyomat, és a
//! rejtett mappák jelszóajánlata a mappa elrejtése után ([`JelszoAjanlat`]).
//!
//! A mérce az eredeti Picasa (`docs/specs/picasa-mappakezelo.md`, a gyűjtemény jelszaváról szóló
//! szakaszok), ahol a spec hallgat, a futtatott PicasaPy
//! (`app/custom_collections_controller.py`, `app/controller_hidden_folders_mixin.py`,
//! `hidden_password.py`, `qml/PicasaPy/CollectionPasswordDialog.qml`); a mért táblákat a
//! `tests/gyujtemeny_jelszo_meres.py` és a `tests/gyujtemeny_jelszo_ajanlat_meres.py` állítja
//! elő. A rejtett mappák jelszava ugyanez a párbeszéd, [`Cel::RejtettMappak`] céllal.
//!
//! Ahol a kettő eltér, a spec dönt:
//!
//! - rossz jelszóra a bekérő ismétlődik, külön hibaüzenet nélkül, az elutasított mező kiürül
//!   (PicasaPy: `Please provide a valid password`, a spec szerint ez a webszerveré);
//! - az üres új jelszó töröl, és a `There is no password now.` üzenetet adja (PicasaPy: üres új
//!   jelszó nem küldhető be);
//! - a munkamenetben már feloldott gyűjteménynél a csere és a törlés nem kéri a jelenlegi
//!   jelszót (PicasaPy: mindig kéri);
//! - a rejtett mappáknál minden módban látszik, hogy a fájlok a lemezen maradnak;
//! - a jelszó az első NUL jelig tart;
//! - a tárolt erősebb lenyomat körszáma csak ASCII számjegyekből állhat, felső határral (a
//!   PicasaPy `int()`-jétől való eltérést a `lenyomat` almodul fejkommentje írja le).
//!
//! Egy ponton a modell a PicasaPy sajátosságát követi, a spec itt hallgat: felhasználói
//! gyűjteménynél a változatlan jelszóra cserélés csendben nem történik meg (a párbeszéd nyitva
//! marad); a rejtett mappáknál elfogadott.
//!
//! Nyitott: a nem ASCII jelszó egyezése az eredetivel nincs mérve (itt UTF-8 a bemenet).
//!
//! A modell nem olvas és nem ír lemezt, és semmit nem ír a program kimenetére: a tárolt
//! lenyomatot, a feloldottságot és az ajánlat beállítását a hívó adja, a kimenet a [`Lezaras`],
//! az ajánlatnál az [`AjanlatLezaras`]. Tárolni, a só friss véletlenjét előállítani és az
//! üzenetet megmutatni a hívó dolga. Az erősebb lenyomat számítása szándékosan lassú, ezért nem
//! a felület szálára való.

#[path = "gyujtemeny_jelszo_ajanlat.rs"]
mod ajanlat;
#[path = "gyujtemeny_jelszo_hash.rs"]
mod hash;
#[path = "gyujtemeny_jelszo_lenyomat.rs"]
mod lenyomat;
#[path = "gyujtemeny_jelszo_parbeszed.rs"]
mod parbeszed;
#[path = "gyujtemeny_jelszo_szovegek.rs"]
mod szovegek;

pub use ajanlat::{
    AjanlatElem, AjanlatLezaras, AjanlatValasz, JelszoAjanlat, MappaParancs,
    AJANLAT_BEALLITAS_KULCS, AJANLAT_NEMITO_ERTEK,
};
pub use lenyomat::{Jelszo, Lenyomat, So, MODERN_ELOTAG, MODERN_KOROK, SO_HOSSZ};
pub use parbeszed::{JelszoParbeszed, Mezo, Mod, Valasz};
pub use szovegek::{
    Felirat, AJANLAT_CIM, AJANLAT_IGEN, AJANLAT_NEM, AJANLAT_NE_KERDEZZE, AJANLAT_UZENET, CIM,
    ELLENORZES_SUGO, GOMB_MEGADAS, GOMB_MEGNYITAS, GOMB_MEGSE, GOMB_TORLES, HATOKOR_FIGYELMEZTETES,
    KAPCSOLO_EROSEBB, KERDES_HASZNALAT, KERDES_MEGNYITAS, NEM_EGYEZNEK, NINCS_JELSZO,
};

/// A Picasa gyors másodpéldány-kulcsához használt MD5.
pub(crate) fn md5(adat: &[u8]) -> [u8; 16] {
    hash::md5(adat)
}

/// Fájl teljes SHA-256 lenyomata kisbetűs hexa alakban.
pub(crate) fn sha256_fajl(ut: &std::path::Path) -> Option<String> {
    let fajl = std::fs::File::open(ut).ok()?;
    hash::sha256_olvasobol(fajl).ok()
}

/// Amit a jelszó kapuz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cel {
    /// Felhasználói gyűjtemény, a nevével.
    Gyujtemeny(String),
    /// A Rejtett mappák gyűjtemény.
    RejtettMappak,
}

/// A gyűjtemény állapota a párbeszéd szemszögéből.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GyujtemenyAllapot {
    pub cel: Cel,
    /// A tárolt lenyomat; üres, ha nincs jelszó.
    pub lenyomat: Lenyomat,
    /// Megadták-e már a jelszót ebben a munkamenetben.
    pub feloldva: bool,
}

impl Default for GyujtemenyAllapot {
    fn default() -> Self {
        Self {
            cel: Cel::RejtettMappak,
            lenyomat: Lenyomat::default(),
            feloldva: false,
        }
    }
}

/// A rejtett képek nézetkapcsolójának válasza.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KapcsoloValasz {
    /// A kapcsoló tárolt értéke erre állítandó.
    Atallit(bool),
    /// Előbb a jelszót kell megadni; a kapcsoló addig nem változik.
    JelszotKer(JelszoParbeszed),
}

/// Mi a teendő a tárolt lenyomattal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tarolas {
    Valtozatlan,
    Beir(Lenyomat),
    Torol,
}

/// A lezárt párbeszéd következménye; a hívó hajtja végre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lezaras {
    pub tarolas: Tarolas,
    /// A gyűjtemény feloldottsága a lezárás után.
    pub feloldva: bool,
    /// A rejtett képek kapcsolójának új tárolt értéke, ha változik.
    pub rejtett_kapcsolo: Option<bool>,
    /// A felhasználónak megmutatandó üzenet.
    pub uzenet: Option<Felirat>,
}

impl GyujtemenyAllapot {
    #[must_use]
    pub fn van_jelszo(&self) -> bool {
        !self.lenyomat.ures()
    }

    /// Zárt-e a gyűjtemény: van jelszava, és még nem adták meg.
    #[must_use]
    pub fn jelszo_kell(&self) -> bool {
        self.van_jelszo() && !self.feloldva
    }

    /// Az állapot a lezárás végrehajtása után.
    #[must_use]
    pub fn alkalmaz(&self, lezaras: &Lezaras) -> Self {
        let lenyomat = match &lezaras.tarolas {
            Tarolas::Valtozatlan => self.lenyomat.clone(),
            Tarolas::Beir(uj) => uj.clone(),
            Tarolas::Torol => Lenyomat::default(),
        };
        Self {
            cel: self.cel.clone(),
            lenyomat,
            feloldva: lezaras.feloldva,
        }
    }

    /// A rejtett mappák látszanak-e: a zárt jelszó a bekapcsolt kapcsolót is felülírja.
    #[must_use]
    pub fn rejtettek_latszanak(&self, tarolt_kapcsolo: bool) -> bool {
        tarolt_kapcsolo && !self.jelszo_kell()
    }

    /// A nézet menü rejtett képek kapcsolója a rejtett mappák állapotán.
    #[must_use]
    pub fn rejtett_kepek_kapcsolo(&self, tarolt_kapcsolo: bool) -> KapcsoloValasz {
        match JelszoParbeszed::kapu(self.clone()) {
            Some(parbeszed) => KapcsoloValasz::JelszotKer(parbeszed),
            None => KapcsoloValasz::Atallit(!self.rejtettek_latszanak(tarolt_kapcsolo)),
        }
    }
}

#[cfg(test)]
#[path = "gyujtemeny_jelszo_ajanlat_tesztek.rs"]
mod ajanlat_tesztek;
#[cfg(test)]
#[path = "gyujtemeny_jelszo_meres_tesztek.rs"]
mod meres_tesztek;
#[cfg(test)]
#[path = "gyujtemeny_jelszo_tesztek.rs"]
mod tesztek;
