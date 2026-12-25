//! A TrueType út betűkészlete (#751): a kért betű és a hiányzó jelekre a
//! tartalék betű, a betűk közti igazítással együtt. A mérés, a rajz és a
//! kurzor ugyanezt a helyszámítást használja.

use super::{TtfForras, TARTALEK_BETU};
use crate::szoveg_betu_ttf::GposKern;
use ab_glyph::{Font, FontRef, GlyphId};

/// Egy betűforrás a kért betűmérethez tartozó méretezéssel.
struct Betu<'a> {
    ttf: TtfForras<'a>,
    gpos: Option<GposKern<'a>>,
    kern: Option<FontRef<'a>>,
    /// Betűegységből képpont: a betűméret az em-négyzet oldala, mint a Qt-ben.
    skala: f64,
    h_metrics: u16,
}

impl<'a> Betu<'a> {
    fn uj(bajtok: &'a [u8], subfont: u32, ttf: TtfForras<'a>, betu_px: f64) -> Self {
        let skala = betu_px / f64::from(ttf.units_per_em());
        let (_, _, _, h_metrics) = ttf.metrikak();
        Self {
            ttf,
            gpos: GposKern::betolt(bajtok, subfont),
            kern: FontRef::try_from_slice_and_index(bajtok, subfont).ok(),
            skala,
            h_metrics,
        }
    }

    fn elorelepes(&self, gid: u16) -> f64 {
        f64::from(self.ttf.elorelepes(gid, self.h_metrics)) * self.skala
    }

    fn igazitas(&self, elozo: u16, aktualis: u16) -> f64 {
        if let Some(gpos) = &self.gpos {
            return f64::from(gpos.igazitas(elozo, aktualis)) * self.skala;
        }
        self.kern.as_ref().map_or(0.0, |betu| {
            f64::from(betu.kern_unscaled(GlyphId(elozo), GlyphId(aktualis))) * self.skala
        })
    }
}

/// Egy jel helye a sorban, a sor elejétől mérve.
pub(super) struct Jel {
    pub(super) x: f64,
    pub(super) tartalek: bool,
    pub(super) gid: u16,
}

pub(super) struct Keszlet<'a> {
    fo: Betu<'a>,
    tartalek: Option<Betu<'static>>,
}

impl<'a> Keszlet<'a> {
    pub(super) fn uj(bajtok: &'a [u8], subfont: u32, ttf: TtfForras<'a>, betu_px: f64) -> Self {
        Self {
            fo: Betu::uj(bajtok, subfont, ttf, betu_px),
            tartalek: TtfForras::betolt(TARTALEK_BETU, 0)
                .map(|ttf| Betu::uj(TARTALEK_BETU, 0, ttf, betu_px)),
        }
    }

    /// A betű, amelyből a jel rajzolódik: a tartalék csak akkor, ha a kért
    /// betűben nincs meg, a tartalékban viszont igen.
    fn valaszt(&self, jel: char) -> (bool, u16) {
        let gid = self.fo.ttf.glifa_id(jel);
        if gid == 0 {
            if let Some(gid) = self
                .tartalek
                .as_ref()
                .map(|betu| betu.ttf.glifa_id(jel))
                .filter(|&gid| gid != 0)
            {
                return (true, gid);
            }
        }
        (false, gid)
    }

    fn betu(&self, tartalek: bool) -> &Betu<'_> {
        match &self.tartalek {
            Some(betu) if tartalek => betu,
            _ => &self.fo,
        }
    }

    /// A sor jeleinek helye és a sor teljes szélessége. Betűk közti igazítás
    /// csak azonos betűforrásból jövő szomszédok között van.
    pub(super) fn sor(&self, sor: &str) -> (Vec<Jel>, f64) {
        let mut jelek = Vec::new();
        let mut x = 0.0_f64;
        let mut elozo: Option<(bool, u16)> = None;
        for jel in sor.chars() {
            let (tartalek, gid) = self.valaszt(jel);
            let betu = self.betu(tartalek);
            if let Some((elozo_tartalek, elozo_gid)) = elozo {
                if elozo_tartalek == tartalek {
                    x += betu.igazitas(elozo_gid, gid);
                }
            }
            jelek.push(Jel { x, tartalek, gid });
            x += betu.elorelepes(gid);
            elozo = Some((tartalek, gid));
        }
        (jelek, x)
    }

    /// A jel kontúrjai betűegységben, és a hozzájuk tartozó méretezés.
    pub(super) fn konturok(&self, jel: &Jel) -> (Vec<Vec<(f64, f64)>>, f64) {
        let betu = self.betu(jel.tartalek);
        (betu.ttf.konturok(jel.gid, 0, betu.skala), betu.skala)
    }
}

fn ket_bajt(bajtok: &[u8], hely: usize) -> Option<[u8; 2]> {
    bajtok.get(hely..hely.checked_add(2)?)?.try_into().ok()
}

fn negy_bajt(bajtok: &[u8], hely: usize) -> Option<[u8; 4]> {
    bajtok.get(hely..hely.checked_add(4)?)?.try_into().ok()
}

fn hely32(bajtok: &[u8], hely: usize) -> Option<usize> {
    usize::try_from(u32::from_be_bytes(negy_bajt(bajtok, hely)?)).ok()
}

/// Az aláhúzás tetejének mélysége az alapvonal alatt és a vastagsága, az
/// em-méret hányadaként, a betűfájl `post` táblájából (a Qt is ebből rajzol).
/// `None`, ha a tábla hiányzik vagy nem ad pozitív vastagságot.
pub(super) fn alahuzas_meretek(bajtok: &[u8], subfont: u32) -> Option<(f64, f64)> {
    let kezdet = if bajtok.starts_with(b"ttcf") {
        hely32(bajtok, 12 + 4 * usize::try_from(subfont).ok()?)?
    } else {
        0
    };
    let darab = u16::from_be_bytes(ket_bajt(bajtok, kezdet.checked_add(4)?)?);
    let tabla = |nev: &[u8; 4]| {
        (0..usize::from(darab))
            .map(|i| kezdet + 12 + 16 * i)
            .find(|&bejegyzes| negy_bajt(bajtok, bejegyzes) == Some(*nev))
            .and_then(|bejegyzes| hely32(bajtok, bejegyzes + 8))
    };
    let em = u16::from_be_bytes(ket_bajt(bajtok, tabla(b"head")?.checked_add(18)?)?);
    let post = tabla(b"post")?;
    let hely = i16::from_be_bytes(ket_bajt(bajtok, post.checked_add(8)?)?);
    let vastag = i16::from_be_bytes(ket_bajt(bajtok, post.checked_add(10)?)?);
    (em > 0 && vastag > 0).then(|| {
        (
            -f64::from(hely) / f64::from(em),
            f64::from(vastag) / f64::from(em),
        )
    })
}
