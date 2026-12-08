//! A „Megnyitás ezzel” választás felület nélküli modellje (#332). A modell programot nem indít,
//! lemezhez nem nyúl: a kép útvonalát, a rendszer típustábláját és társításait kapja, és a
//! mutatott listát, az alapértelmezést, valamint a futtatandó parancs argumentumait adja.
//!
//! Mérce: `docs/specs/ui-audit-context-menus.md` 6.3: az eredeti Picasa a listát a Windows
//! héjával töltette fel, a magyar menüfelirat „Társítás”. Ahol a spec hallgat, a futó PicasaPy
//! (`fileops/open_with.py`, `OpenWithDialog.qml`, `PhotoContextMenu.qml`), a
//! `tests/megnyitas_ezzel_meres.py` mérővel mérve.
//!
//! # Viselkedés
//!
//! - Windowson a rendszer saját párbeszéde nyílik ([`ValasztasKeres::Nativ`]).
//! - Máshol a saját választó: a lista első eleme az alapértelmezés ([`Valaszto`]).
//! - A választóban elfogadott program megjegyezhető ([`Valaszto::with_megjegyzett`]): az
//!   újranyitás azt jelöli ki. Windowson a tartós beállítást a héj maga tárolja.
//! - Üres útvonalra a „Társítás...” nem tesz semmit ([`ValasztasKeres::Semmi`]), mint a
//!   PicasaPy menüje (`MainPhotoContextMenu.qml`); a közvetlenül nyitott [`Valaszto`] ilyenkor
//!   üres.
//! - A freedesktop-társításokat a modell minden nem windowsos rendszeren használja: a PicasaPy
//!   `apps_for_file` sem vizsgál platformot, macOS-en is az XDG-könyvtárakat olvassa.
//!
//! # Eltérés a spectől
//!
//! - A spec 6.3 szerint a „Társítás ▸” almenü tartalmát a Windows héja adja. A modell Windowson a
//!   PicasaPy-val egyezően nem almenüt, hanem egyetlen tételt ad, amely a héj párbeszédét nyitja.
//!
//! # Eltérés a PicasaPytól
//!
//! - A #332 jegy kérésére a választás megmarad; a PicasaPy nem jegyez meg semmit, nála az
//!   újranyitás mindig az első sort jelöli ki.
//! - Szándékos, biztonsági eltérés: ha az `Exec` sor nem nevez meg programot (például csak `%f`),
//!   a PicasaPy argumentumlistája magával a képpel kezdődik. A modell ilyenkor nem ad
//!   argumentumlistát, hanem [`Hiba::HibasParancs`] hibát. Mérve: nem futtatható képen a PicasaPy
//!   is az [`INDITASI_HIBA`] üzenettel végzi, futtatható jogú képen viszont a kép tartalma
//!   programként elindul.
//! - Lezáratlan idézőjelnél vagy a sor végén álló `\` jelnél a PicasaPy kezeletlen kivételt dob;
//!   a modell [`Hiba::HibasParancs`] hibát ad.
//!
//! # A hívó dolga
//!
//! - A társítási fájlok beolvasása, a PicasaPy sorrendjében: a `mimeapps.list` előbb a
//!   beállítási könyvtárakból, utána az adatkönyvtárak `applications` mappáiból; a
//!   `mimeinfo.cache` és a `.desktop` fájlok az utóbbiakból, mindenütt a felhasználóé elöl. A
//!   kulcsok kis- és nagybetűje megmarad, az értékek széle levágva. A hibás `mimeapps.list` és
//!   `mimeinfo.cache` kimarad; a hibás `.desktop` fájl viszont mezők nélkül is bekerül, mert a
//!   későbbi, azonos nevűt így is elfedi. A `Removed Associations` szakaszt a PicasaPy sem
//!   olvassa.
//! - A rendszer típustáblájának (`/etc/mime.types`) beolvasása
//!   ([`TipusTabla::with_rendszer`]).
//! - Annak eldöntése, hogy a kép elérhető-e ([`Kep::elerheto`]).
//! - A parancs indítása: a három szabványos csatorna a semmibe, és ahol
//!   [`Parancs::uj_munkamenet`] igaz, a PicaRusttól leválasztva. Ha az indítás nem sikerül, az
//!   üzenet [`INDITASI_HIBA`].
//! - A megjegyzett program tárolása.
//!
//! Mindezt a `megnyitas_ezzel_felulet` modul végzi a háttérszálán.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[path = "megnyitas_ezzel_exec.rs"]
mod exec;
#[path = "megnyitas_ezzel_programok.rs"]
mod programok;

pub use exec::parancs_argumentumai;
pub use programok::{levagott, terkoz, DesktopFajl, MimeApps, Program, Programlista, TipusTabla};

/// A választás módját eldöntő rendszer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rendszer {
    Windows,
    Egyeb,
}

impl Rendszer {
    /// A PicasaPy `has_native_open_with` szabálya a Python `sys.platform` nevére: a héj
    /// párbeszéde a `win` kezdetű neveken jön.
    pub fn platformbol(platform: &str) -> Self {
        if platform.starts_with("win") {
            Self::Windows
        } else {
            Self::Egyeb
        }
    }

    /// A rendszer, amelyre a program fordult. A nem windowsos célok közt a szabály nem tesz
    /// különbséget, ezért mind a `linux` néven szerepel.
    pub fn futo() -> Self {
        Self::platformbol(if cfg!(windows) { "win32" } else { "linux" })
    }
}

/// Egy felirat mindkét nyelven.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Felirat {
    pub angol: &'static str,
    pub magyar: &'static str,
}

const fn felirat(angol: &'static str, magyar: &'static str) -> Felirat {
    Felirat { angol, magyar }
}

/// A választó címe.
pub const VALASZTO_CIM: Felirat = felirat("Open With...", "Társítás...");
/// A választó elfogadó gombja.
pub const MEGNYITAS_GOMB: Felirat = felirat("Open", "Megnyitás");
/// A választó elvető gombja.
pub const MEGSE_GOMB: Felirat = felirat("Cancel", "Mégse");
/// Az üres lista helyén álló mondat.
pub const URES_LISTA: Felirat = felirat(
    "No application is associated with this file type.",
    "Ehhez a fájltípushoz nincs társított alkalmazás.",
);
/// A helyi menü almenüjének címe.
pub const MENU_CIM: Felirat = felirat("Open With", "Társítás");
/// A helyi menü tétele ott, ahol a héj párbeszéde nyílik.
pub const MENU_NATIV: Felirat = felirat("Open With", "Társítás");
/// Az almenü utolsó tétele, amely a választót nyitja.
pub const MENU_VALASZTO: Felirat = felirat("Open With...", "Társítás...");
/// A sikertelen indítás üzenete.
pub const INDITASI_HIBA: Felirat = felirat(
    "Unable to open application",
    "Nem lehet megnyitni az alkalmazást",
);
/// A sikertelen megnyitás ablakának címe.
pub const HIBAABLAK_CIM: Felirat = felirat("File operation failed", "A fájlművelet nem sikerült");

/// A megnyitandó kép.
#[derive(Debug, Clone, Copy)]
pub struct Kep<'a> {
    pub ut: &'a Path,
    /// Meglévő fájl, vagy hálózati útvonal (azt a PicasaPy nem ellenőrzi előre).
    pub elerheto: bool,
}

impl Kep<'_> {
    fn hasznalhato(&self) -> bool {
        self.elerheto && !self.ut.as_os_str().is_empty()
    }
}

/// A modell bemenete a képen kívül.
#[derive(Debug, Clone, Copy)]
pub struct Kornyezet<'a> {
    pub rendszer: Rendszer,
    pub tipusok: &'a TipusTabla,
    pub programok: &'a Programlista,
    /// A `LANG` környezeti változó értéke; a programnevek nyelve.
    pub nyelv: &'a str,
}

impl Kornyezet<'_> {
    /// A kép típusához társított programok; az első az alapértelmezés. Üres, ha a kép nem
    /// érhető el, a típusa ismeretlen, vagy nincs hozzá társítás.
    pub fn programok_a_kephez(&self, kep: Kep<'_>) -> Vec<Program> {
        if !kep.hasznalhato() {
            return Vec::new();
        }
        self.tipusok
            .tipus(kep.ut)
            .map(|tipus| self.programok.programok(tipus, self.nyelv))
            .unwrap_or_default()
    }

    /// A helyi menü „Társítás” része.
    pub fn menu(&self, kep: Kep<'_>) -> TarsitasMenu {
        match self.rendszer {
            Rendszer::Windows => TarsitasMenu::Nativ,
            Rendszer::Egyeb => TarsitasMenu::Almenu(self.programok_a_kephez(kep)),
        }
    }

    /// A „Társítás...” tétel hatása.
    pub fn valasztas_keres(&self, kep: Kep<'_>) -> ValasztasKeres {
        if kep.ut.as_os_str().is_empty() {
            return ValasztasKeres::Semmi;
        }
        match self.rendszer {
            Rendszer::Windows => ValasztasKeres::Nativ(hej_parbeszed(kep)),
            Rendszer::Egyeb => ValasztasKeres::Valaszto(Valaszto::nyit(self, kep)),
        }
    }

    /// A megnevezett program indítása a képre; a programot a friss listában keresi.
    pub fn inditas(&self, kep: Kep<'_>, azonosito: &str) -> Result<Parancs, Hiba> {
        if !kep.hasznalhato() {
            return Err(Hiba::NincsFajl);
        }
        let program = self
            .programok_a_kephez(kep)
            .into_iter()
            .find(|program| program.azonosito == azonosito)
            .ok_or(Hiba::NincsProgram)?;
        Ok(Parancs {
            argv: parancs_argumentumai(&program.exec, kep.ut)?,
            uj_munkamenet: true,
        })
    }
}

/// A Windows héj „Megnyitás ezzel” párbeszédét nyitó parancs.
fn hej_parbeszed(kep: Kep<'_>) -> Result<Parancs, Hiba> {
    if !kep.hasznalhato() {
        return Err(Hiba::NincsFajl);
    }
    Ok(Parancs {
        argv: vec![
            OsString::from("rundll32.exe"),
            OsString::from("shell32.dll,OpenAs_RunDLL"),
            kep.ut.as_os_str().to_owned(),
        ],
        uj_munkamenet: false,
    })
}

/// A futtatandó parancs leírása; az indítás a hívóé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parancs {
    /// A program és az argumentumai, elemenként; héjon nem megy át.
    pub argv: Vec<OsString>,
    pub uj_munkamenet: bool,
}

/// Miért nincs futtatandó parancs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hiba {
    NincsFajl,
    /// A megnevezett program nincs (már) a kép listájában.
    NincsProgram,
    /// Az `Exec` sorból nem áll elő biztonságosan futtatható parancs.
    HibasParancs,
}

impl Hiba {
    /// A felhasználónak mutatott üzenet. A hiányzó fájl üzenete a PicasaPyban nincs fordítva.
    pub fn uzenet(self, ut: &Path) -> Uzenet {
        match self {
            Self::NincsFajl => {
                let szoveg = format!("nincs ilyen fájl: {}", ut.display());
                Uzenet {
                    angol: szoveg.clone(),
                    magyar: szoveg,
                }
            }
            Self::NincsProgram | Self::HibasParancs => Uzenet {
                angol: INDITASI_HIBA.angol.to_owned(),
                magyar: INDITASI_HIBA.magyar.to_owned(),
            },
        }
    }
}

/// Egy üzenet mindkét nyelven.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uzenet {
    pub angol: String,
    pub magyar: String,
}

/// A helyi menü „Társítás” része.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TarsitasMenu {
    /// Egyetlen tétel, amely a héj párbeszédét nyitja.
    Nativ,
    /// Almenü a társított programokkal és a választóval.
    Almenu(Vec<Program>),
}

impl TarsitasMenu {
    /// Az almenü sorai; a natív tételnek nincsenek.
    pub fn almenu_sorai(&self) -> Vec<AlmenuSor> {
        let Self::Almenu(programok) = self else {
            return Vec::new();
        };
        let elvalaszto = (!programok.is_empty()).then_some(AlmenuSor::Elvalaszto);
        programok
            .iter()
            .cloned()
            .map(AlmenuSor::Program)
            .chain(elvalaszto)
            .chain([AlmenuSor::Valaszto])
            .collect()
    }
}

/// A „Társítás” almenü egy sora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlmenuSor {
    Program(Program),
    Elvalaszto,
    /// A „Társítás...” tétel.
    Valaszto,
}

/// A „Társítás...” tétel hatása.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValasztasKeres {
    /// Üres útvonalra nem történik semmi.
    Semmi,
    /// A héj párbeszéde nyílik.
    Nativ(Result<Parancs, Hiba>),
    /// A saját választó nyílik.
    Valaszto(Valaszto),
}

/// A saját választó állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Valaszto {
    ut: PathBuf,
    programok: Vec<Program>,
    kijelolt: Option<usize>,
}

impl Valaszto {
    /// A megnyíló választó: a lista a nyitás pillanatáé, az első sora kijelölve.
    pub fn nyit(kornyezet: &Kornyezet<'_>, kep: Kep<'_>) -> Self {
        let programok = kornyezet.programok_a_kephez(kep);
        Self {
            ut: kep.ut.to_owned(),
            kijelolt: (!programok.is_empty()).then_some(0),
            programok,
        }
    }

    /// A kép, amelyre a választó nyílt.
    pub fn ut(&self) -> &Path {
        &self.ut
    }

    /// A mutatott lista.
    pub fn programok(&self) -> &[Program] {
        &self.programok
    }

    /// A kijelölt sor.
    pub fn kijelolt(&self) -> Option<usize> {
        self.kijelolt
    }

    /// A kijelölt program.
    pub fn kijelolt_program(&self) -> Option<&Program> {
        self.kijelolt.and_then(|sor| self.programok.get(sor))
    }

    /// Él-e a „Megnyitás” gomb.
    pub fn megnyithato(&self) -> bool {
        self.kijelolt_program().is_some()
    }

    /// A lista helyett az [`URES_LISTA`] mondat látszik-e.
    pub fn ures(&self) -> bool {
        self.programok.is_empty()
    }

    /// A választó a megadott sor kijelölésével; a listán kívüli sor nem változtat.
    pub fn with_kijeloles(&self, sor: usize) -> Self {
        let kijelolt = if sor < self.programok.len() {
            Some(sor)
        } else {
            self.kijelolt
        };
        Self {
            kijelolt,
            ..self.clone()
        }
    }

    /// A választó a megjegyzett program kijelölésével; ha az nincs (már) a listában, a
    /// kijelölés nem változik.
    pub fn with_megjegyzett(&self, azonosito: Option<&str>) -> Self {
        azonosito
            .and_then(|a| self.programok.iter().position(|p| p.azonosito == a))
            .map_or_else(|| self.clone(), |sor| self.with_kijeloles(sor))
    }

    /// A „Megnyitás” gomb: a kijelölt program indítása a friss környezetből. `None`, ha nincs
    /// kijelölés.
    pub fn megnyitas(
        &self,
        kornyezet: &Kornyezet<'_>,
        elerheto: bool,
    ) -> Option<Result<Parancs, Hiba>> {
        let program = self.kijelolt_program()?;
        let kep = Kep {
            ut: &self.ut,
            elerheto,
        };
        Some(kornyezet.inditas(kep, &program.azonosito))
    }
}

#[cfg(test)]
#[path = "megnyitas_ezzel_meres_tesztek.rs"]
mod meres_tesztek;
#[cfg(test)]
#[path = "megnyitas_ezzel_tesztek.rs"]
mod tesztek;
