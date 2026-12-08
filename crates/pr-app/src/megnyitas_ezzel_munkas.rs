//! A Társítás háttérszála (#332): itt van minden lemezművelet és programindítás. A kéréseket
//! sorban végzi, a válaszokat a felület szála az időzítőjével veszi át.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use super::emlek;
use crate::megnyitas_ezzel::{
    Hiba, Kep, Kornyezet, Parancs, Program, Programlista, Rendszer, TipusTabla, ValasztasKeres,
    Valaszto, INDITASI_HIBA,
};

/// Amit a lemezről egy képhez tudni kell.
pub struct Tarsitasok {
    /// Meglévő fájl, vagy hálózati útvonal.
    pub elerheto: bool,
    pub tipusok: TipusTabla,
    pub programok: Programlista,
    /// A `LANG` értéke: a programnevek nyelve.
    pub nyelv: String,
}

/// A társítások olvasója.
pub trait Forras: Send {
    fn olvas(&self, kep: &Path) -> Tarsitasok;
}

/// A parancs indítója.
pub trait Indito: Send {
    fn indit(&self, parancs: &Parancs) -> io::Result<()>;
}

/// A háttérszál eszközei.
pub struct Szolgaltatasok {
    pub rendszer: Rendszer,
    pub forras: Box<dyn Forras>,
    pub indito: Box<dyn Indito>,
    /// A megjegyzett választás fájlja.
    pub emlek: PathBuf,
}

pub(super) enum Keres {
    /// A helyi menü almenüjének listája.
    Menu { sorszam: u64, kep: PathBuf },
    /// A választó tartalma.
    Valaszto { sorszam: u64, kep: PathBuf },
    /// Egy program indítása a képre; `jegyezd`: a sikeres választás maradjon meg.
    Inditas {
        kep: PathBuf,
        azonosito: String,
        jegyezd: bool,
    },
    /// A rendszer saját „Megnyitás ezzel” párbeszéde.
    Hej { kep: PathBuf },
    /// Visszajelzés, amikor minden korábbi kérés elkészült.
    Szinkron(Sender<()>),
}

pub(super) enum Valasz {
    Menu {
        sorszam: u64,
        programok: Vec<Program>,
    },
    Valaszto {
        sorszam: u64,
        valaszto: Valaszto,
    },
    /// A sikertelen megnyitás üzenete.
    Hiba(String),
}

/// Elindítja a háttérszálat; a kérések küldőjének eldobásakor a szál leáll.
pub(super) fn indit(szolgaltatasok: Szolgaltatasok) -> (Sender<Keres>, Receiver<Valasz>) {
    let (keres_ki, keres_be) = mpsc::channel();
    let (valasz_ki, valasz_be) = mpsc::channel();
    let szal = std::thread::Builder::new()
        .name("tarsitas".into())
        .spawn(move || {
            for keres in keres_be {
                if let Some(valasz) = szolgaltatasok.elvegez(keres) {
                    // a felület már nem figyel: a sorban álló indítások azért még elkészülnek
                    let _ = valasz_ki.send(valasz);
                }
            }
        });
    if let Err(hiba) = szal {
        crate::naplo(&format!("a Társítás szála nem indult el: {hiba}"));
    }
    (keres_ki, valasz_be)
}

fn kornyezet(rendszer: Rendszer, tarsitasok: &Tarsitasok) -> Kornyezet<'_> {
    Kornyezet {
        rendszer,
        tipusok: &tarsitasok.tipusok,
        programok: &tarsitasok.programok,
        nyelv: &tarsitasok.nyelv,
    }
}

impl Szolgaltatasok {
    fn elvegez(&self, keres: Keres) -> Option<Valasz> {
        match keres {
            Keres::Menu { sorszam, kep } => {
                let t = self.forras.olvas(&kep);
                let programok = kornyezet(self.rendszer, &t).programok_a_kephez(Kep {
                    ut: &kep,
                    elerheto: t.elerheto,
                });
                Some(Valasz::Menu { sorszam, programok })
            }
            Keres::Valaszto { sorszam, kep } => Some(Valasz::Valaszto {
                sorszam,
                valaszto: self.valaszto(&kep),
            }),
            Keres::Inditas {
                kep,
                azonosito,
                jegyezd,
            } => self.inditas(&kep, &azonosito, jegyezd).map(Valasz::Hiba),
            Keres::Hej { kep } => self.hej(&kep).map(Valasz::Hiba),
            Keres::Szinkron(kesz) => {
                // a várakozó közben feladhatta
                let _ = kesz.send(());
                None
            }
        }
    }

    fn valaszto(&self, kep: &Path) -> Valaszto {
        let t = self.forras.olvas(kep);
        let megjegyzett = t
            .tipusok
            .tipus(kep)
            .and_then(|tipus| emlek::olvas(&self.emlek, tipus));
        Valaszto::nyit(
            &kornyezet(self.rendszer, &t),
            Kep {
                ut: kep,
                elerheto: t.elerheto,
            },
        )
        .with_megjegyzett(megjegyzett.as_deref())
    }

    /// A program indítása a friss listából; hiba esetén az üzenet.
    fn inditas(&self, kep: &Path, azonosito: &str, jegyezd: bool) -> Option<String> {
        let t = self.forras.olvas(kep);
        let parancs = kornyezet(self.rendszer, &t).inditas(
            Kep {
                ut: kep,
                elerheto: t.elerheto,
            },
            azonosito,
        );
        if let Err(uzenet) = self.futtat(parancs, kep) {
            return Some(uzenet);
        }
        if let Some(tipus) = t.tipusok.tipus(kep).filter(|_| jegyezd) {
            if let Err(hiba) = emlek::irj(&self.emlek, tipus, azonosito) {
                crate::naplo(&format!("a választott program nem jegyezhető meg: {hiba}"));
            }
        }
        None
    }

    fn hej(&self, kep: &Path) -> Option<String> {
        let t = self.forras.olvas(kep);
        let keres = kornyezet(self.rendszer, &t).valasztas_keres(Kep {
            ut: kep,
            elerheto: t.elerheto,
        });
        let ValasztasKeres::Nativ(parancs) = keres else {
            return None;
        };
        self.futtat(parancs, kep).err()
    }

    fn futtat(&self, parancs: Result<Parancs, Hiba>, kep: &Path) -> Result<(), String> {
        let parancs = parancs.map_err(|hiba| hiba.uzenet(kep).magyar)?;
        self.indito.indit(&parancs).map_err(|hiba| {
            crate::naplo(&format!("a program nem indult el: {hiba}"));
            INDITASI_HIBA.magyar.to_owned()
        })
    }
}
