//! MP4 és MOV bájtfolyamból kiolvasott videó metaadatok.

/// A PicasaPy atomolvasójával egyező videó mezők.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VideoMetadata {
    /// A fájlkiterjesztés nagybetűs alakja, pont nélkül.
    pub movie_format: Option<String>,
    /// A mintatáblából számított képkockasebesség.
    pub frame_rate: Option<f64>,
    /// A videósáv hossza, vagy annak hiányában a film hossza másodpercben.
    pub duration_seconds: Option<f64>,
}

/// Bájttömbből olvassa ki a videó atom metaadatait.
///
/// A kiterjesztés a `Path.suffix` értéke, a kezdő ponttal együtt. A formátumnév
/// ebből készül, a bájtfolyam atomjainak tartalmától függetlenül.
pub fn olvas(bajtok: &[u8], kiterjesztes: Option<&str>) -> VideoMetadata {
    let mut eredmeny = VideoMetadata {
        movie_format: formatum(kiterjesztes),
        ..VideoMetadata::default()
    };
    let Some(moov) = atomok(bajtok, 0, bajtok.len()).find(|atom| atom.tipus == *b"moov") else {
        return eredmeny;
    };

    let mut film_hossz = None;
    let mut video_sebesseg = None;
    let mut video_hossz = None;
    for atom in atomok(bajtok, moov.adatkezdet, moov.vege) {
        match &atom.tipus {
            b"mvhd" => film_hossz = ido_fejlec(bajtok, atom).1,
            b"trak" => {
                let (sebesseg, hossz) = video_sav(bajtok, atom);
                if video_sebesseg.is_none() && sebesseg.is_some() {
                    video_sebesseg = sebesseg;
                }
                if video_hossz.is_none() && hossz.is_some() {
                    video_hossz = hossz;
                }
            }
            _ => {}
        }
    }
    eredmeny.frame_rate = video_sebesseg;
    eredmeny.duration_seconds = video_hossz.or(film_hossz);
    eredmeny
}

fn formatum(kiterjesztes: Option<&str>) -> Option<String> {
    let kiterjesztes = kiterjesztes?;
    let nev = kiterjesztes.strip_prefix('.').unwrap_or(kiterjesztes);
    if nev.is_empty() {
        None
    } else {
        Some(nev.to_uppercase())
    }
}

#[derive(Clone, Copy)]
struct Atom {
    tipus: [u8; 4],
    adatkezdet: usize,
    vege: usize,
}

struct AtomIter<'a> {
    bajtok: &'a [u8],
    hely: usize,
    vege: usize,
}

fn atomok(bajtok: &[u8], kezdet: usize, vege: usize) -> AtomIter<'_> {
    AtomIter {
        bajtok,
        hely: kezdet,
        vege: vege.min(bajtok.len()),
    }
}

impl Iterator for AtomIter<'_> {
    type Item = Atom;

    fn next(&mut self) -> Option<Self::Item> {
        let fejlec_vege = self.hely.checked_add(8)?;
        if fejlec_vege > self.vege {
            return None;
        }
        let fejlec = self.bajtok.get(self.hely..fejlec_vege)?;
        let meret32 = u32::from_be_bytes(fejlec.get(0..4)?.try_into().ok()?);
        let tipus: [u8; 4] = fejlec.get(4..8)?.try_into().ok()?;
        let (meret, fejlec_meret) = match meret32 {
            0 => (self.vege.checked_sub(self.hely)?, 8usize),
            1 => {
                let kiterjesztett_vege = fejlec_vege.checked_add(8)?;
                let kiterjesztett = self.bajtok.get(fejlec_vege..kiterjesztett_vege)?;
                let meret = u64::from_be_bytes(kiterjesztett.try_into().ok()?);
                (usize::try_from(meret).ok()?, 16usize)
            }
            _ => (usize::try_from(meret32).ok()?, 8usize),
        };
        if meret < fejlec_meret {
            return None;
        }
        let atom_vege = self.hely.checked_add(meret)?;
        if atom_vege > self.vege {
            return None;
        }
        let adatkezdet = self.hely.checked_add(fejlec_meret)?;
        self.hely = atom_vege;
        Some(Atom {
            tipus,
            adatkezdet,
            vege: atom_vege,
        })
    }
}

fn ido_fejlec(bajtok: &[u8], atom: Atom) -> (Option<u32>, Option<f64>) {
    let Some(valtozat) = bajtok.get(atom.adatkezdet) else {
        return (None, None);
    };
    let (teljes_meret, idoskala_offset, hossz_offset, nincs_hossz) = match valtozat {
        0 => (20usize, 12usize, 16usize, u64::from(u32::MAX)),
        1 => (32usize, 20usize, 24usize, u64::MAX),
        _ => return (None, None),
    };
    let Some(adatvege) = atom.adatkezdet.checked_add(teljes_meret) else {
        return (None, None);
    };
    let Some(adat) = bajtok.get(atom.adatkezdet..adatvege) else {
        return (None, None);
    };
    if adatvege > atom.vege {
        return (None, None);
    }
    let idoskala = u32::from_be_bytes(match adat.get(idoskala_offset..idoskala_offset + 4) {
        Some(ertek) => match ertek.try_into() {
            Ok(ertek) => ertek,
            Err(_) => return (None, None),
        },
        None => return (None, None),
    });
    let hossz = if *valtozat == 0 {
        u64::from(u32::from_be_bytes(
            match adat.get(hossz_offset..hossz_offset + 4) {
                Some(ertek) => match ertek.try_into() {
                    Ok(ertek) => ertek,
                    Err(_) => return (None, None),
                },
                None => return (None, None),
            },
        ))
    } else {
        u64::from_be_bytes(match adat.get(hossz_offset..hossz_offset + 8) {
            Some(ertek) => match ertek.try_into() {
                Ok(ertek) => ertek,
                Err(_) => return (None, None),
            },
            None => return (None, None),
        })
    };
    let idoskala = (idoskala > 0).then_some(idoskala);
    let hossz = if idoskala.is_none() || hossz == nincs_hossz {
        None
    } else {
        let masodperc = hossz as f64 / f64::from(idoskala.unwrap_or(0));
        masodperc.is_finite().then_some(masodperc)
    };
    (idoskala, hossz)
}

fn video_sav(bajtok: &[u8], trak: Atom) -> (Option<f64>, Option<f64>) {
    for atom in atomok(bajtok, trak.adatkezdet, trak.vege) {
        if atom.tipus != *b"mdia" {
            continue;
        }
        let mut handler = None;
        let mut idoskala = None;
        let mut hossz = None;
        let mut stts = None;
        for gyermek in atomok(bajtok, atom.adatkezdet, atom.vege) {
            match &gyermek.tipus {
                b"hdlr" => handler = handler_tipus(bajtok, gyermek),
                b"mdhd" => {
                    (idoskala, hossz) = ido_fejlec(bajtok, gyermek);
                }
                b"minf" => {
                    for minf in atomok(bajtok, gyermek.adatkezdet, gyermek.vege) {
                        if minf.tipus != *b"stbl" {
                            continue;
                        }
                        for stbl in atomok(bajtok, minf.adatkezdet, minf.vege) {
                            if stbl.tipus == *b"stts" {
                                stts = Some(stbl);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if handler != Some(*b"vide") {
            continue;
        }
        let sebesseg = match (stts, idoskala) {
            (Some(stts), Some(idoskala)) => kepkocka_sebesseg(bajtok, stts, idoskala),
            _ => None,
        };
        return (sebesseg, hossz);
    }
    (None, None)
}

fn handler_tipus(bajtok: &[u8], atom: Atom) -> Option<[u8; 4]> {
    let adatvege = atom.adatkezdet.checked_add(12)?;
    let adat = bajtok.get(atom.adatkezdet..adatvege)?;
    if adatvege > atom.vege {
        return None;
    }
    adat.get(8..12)?.try_into().ok()
}

fn kepkocka_sebesseg(bajtok: &[u8], atom: Atom, idoskala: u32) -> Option<f64> {
    let fejlec_vege = atom.adatkezdet.checked_add(8)?;
    let fejlec = bajtok.get(atom.adatkezdet..fejlec_vege)?;
    let bejegyzesek = u32::from_be_bytes(fejlec.get(4..8)?.try_into().ok()?);
    let szabad = atom.vege.checked_sub(fejlec_vege)?;
    if usize::try_from(bejegyzesek).ok()? > szabad / 8 {
        return None;
    }
    let mut hely = fejlec_vege;
    let mut mintaszam = 0u128;
    let mut eltelt_ido = 0u128;
    for _ in 0..bejegyzesek {
        let bejegyzes_vege = hely.checked_add(8)?;
        let bejegyzes = bajtok.get(hely..bejegyzes_vege)?;
        let db = u32::from_be_bytes(bejegyzes.get(0..4)?.try_into().ok()?);
        let lepes = u32::from_be_bytes(bejegyzes.get(4..8)?.try_into().ok()?);
        mintaszam = mintaszam.checked_add(u128::from(db))?;
        let futas = u128::from(db).checked_mul(u128::from(lepes))?;
        eltelt_ido = eltelt_ido.checked_add(futas)?;
        hely = bejegyzes_vege;
    }
    if mintaszam == 0 || eltelt_ido == 0 {
        return None;
    }
    let szamlalo = mintaszam.checked_mul(u128::from(idoskala))?;
    let sebesseg = szamlalo as f64 / eltelt_ido as f64;
    (sebesseg.is_finite() && sebesseg > 0.0).then_some(sebesseg)
}
