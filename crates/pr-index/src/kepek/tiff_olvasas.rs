use std::io::{self, Read, Seek, SeekFrom};

use super::{read_exact_or_end, MAX_METAADAT_BAJT};

pub(super) fn tiff_metaadat_elotag<R: Read + Seek>(
    olvaso: &mut R,
    fejlec: Vec<u8>,
) -> io::Result<Vec<u8>> {
    let fajl_meret = olvaso.seek(SeekFrom::End(0))?;
    let bigtiff = fejlec.starts_with(b"II+\0");
    let little = fejlec.starts_with(b"II");
    let mut reszletek = vec![(0_u64, fejlec)];
    let mut olvasott = reszletek[0].1.len() as u64;
    let ifd0 = if bigtiff {
        let Some(fejlec_bovebb) =
            tiff_tartomany_beolvas(olvaso, &mut reszletek, &mut olvasott, fajl_meret, 8, 8)?
        else {
            return tiff_reszletek_osszerak(reszletek);
        };
        tiff_u64(&fejlec_bovebb, 0, little)
    } else {
        tiff_u32(&reszletek[0].1, 4, little).map(u64::from)
    };
    let Some(ifd0) = ifd0.filter(|&offset| offset > 0) else {
        return tiff_reszletek_osszerak(reszletek);
    };

    let mut hatralevo = vec![(ifd0, true)];
    let mut latott = std::collections::HashSet::new();
    while let Some((ifd, elso_ifd)) = hatralevo.pop() {
        if !latott.insert(ifd) || latott.len() > 3 {
            continue;
        }
        let (darab_hossz, bejegyzes_hossz, inline_hossz) = if bigtiff {
            (8_u64, 20_u64, 8_usize)
        } else {
            (2_u64, 12_u64, 4_usize)
        };
        let Some(darab_bajtok) = tiff_tartomany_beolvas(
            olvaso,
            &mut reszletek,
            &mut olvasott,
            fajl_meret,
            ifd,
            darab_hossz,
        )?
        else {
            continue;
        };
        let darab = if bigtiff {
            tiff_u64(&darab_bajtok, 0, little).and_then(|ertek| usize::try_from(ertek).ok())
        } else {
            tiff_u16(&darab_bajtok, 0, little).map(usize::from)
        };
        let Some(darab) = darab else {
            continue;
        };
        let Some(tablazat_kezdet) = ifd.checked_add(darab_hossz) else {
            continue;
        };
        for index in 0..darab {
            let Ok(index) = u64::try_from(index) else {
                break;
            };
            let Some(eltolas) = index.checked_mul(bejegyzes_hossz) else {
                break;
            };
            let Some(kezdet) = tablazat_kezdet.checked_add(eltolas) else {
                break;
            };
            let Some(bejegyzes) = tiff_tartomany_beolvas(
                olvaso,
                &mut reszletek,
                &mut olvasott,
                fajl_meret,
                kezdet,
                bejegyzes_hossz,
            )?
            else {
                break;
            };
            let Some(cimke) = tiff_u16(&bejegyzes, 0, little) else {
                continue;
            };
            let Some(tipus) = tiff_u16(&bejegyzes, 2, little) else {
                continue;
            };
            let darab_elem = if bigtiff {
                tiff_u64(&bejegyzes, 4, little).and_then(|ertek| usize::try_from(ertek).ok())
            } else {
                tiff_u32(&bejegyzes, 4, little).and_then(|ertek| usize::try_from(ertek).ok())
            };
            let Some(darab_elem) = darab_elem else {
                continue;
            };
            let Some(adat_hossz) =
                tiff_tipus_meret(tipus).and_then(|meret| darab_elem.checked_mul(meret))
            else {
                continue;
            };
            if adat_hossz == 0 {
                continue;
            }
            let ertek_mezo_kezdet = if bigtiff { 12 } else { 8 };
            let ertek_mezo_hossz = if bigtiff { 8 } else { 4 };
            let Some(ertek_mezo) =
                bejegyzes.get(ertek_mezo_kezdet..ertek_mezo_kezdet + ertek_mezo_hossz)
            else {
                continue;
            };
            // A Pillow minden mező külső adatát beolvassa, ezért mi is. Az al-IFD-ket
            // viszont csak az Exif- és a GPS-mutatónál követjük.
            let kulso_adat;
            let ertek = if adat_hossz > inline_hossz {
                let eltolas = if bigtiff {
                    tiff_u64(ertek_mezo, 0, little)
                } else {
                    tiff_u32(ertek_mezo, 0, little).map(u64::from)
                };
                let Some(eltolas) = eltolas else {
                    break;
                };
                // A fájlon túlnyúló adatnál a Pillow megáll az IFD-ben.
                if eltolas
                    .checked_add(adat_hossz as u64)
                    .is_none_or(|veg| veg > fajl_meret)
                {
                    break;
                }
                kulso_adat = tiff_tartomany_beolvas(
                    olvaso,
                    &mut reszletek,
                    &mut olvasott,
                    fajl_meret,
                    eltolas,
                    adat_hossz as u64,
                )?;
                kulso_adat.as_deref()
            } else {
                ertek_mezo.get(..adat_hossz)
            };
            // A 16 MiB-os korlát miatt kihagyott adat nem állítja meg a bejárást.
            let Some(ertek) = ertek else {
                continue;
            };
            if !elso_ifd || !matches!(cimke, 0x8769 | 0x8825) {
                continue;
            }
            if let Some(eltolas) = tiff_mutato_eltolas(ertek, tipus, little).filter(|&e| e > 0) {
                hatralevo.push((eltolas, false));
            }
        }
    }
    tiff_reszletek_osszerak(reszletek)
}

fn tiff_mutato_eltolas(bajtok: &[u8], tipus: u16, little: bool) -> Option<u64> {
    match tipus {
        3 => tiff_u16(bajtok, 0, little).map(u64::from),
        4 | 13 => tiff_u32(bajtok, 0, little).map(u64::from),
        6 => u64::try_from(i8::from_ne_bytes([*bajtok.first()?])).ok(),
        8 => {
            let ertek = tiff_u16(bajtok, 0, little)?;
            u64::try_from(match little {
                true => i16::from_le_bytes(ertek.to_le_bytes()),
                false => i16::from_be_bytes(ertek.to_be_bytes()),
            })
            .ok()
        }
        9 => {
            let ertek = tiff_u32(bajtok, 0, little)?;
            u64::try_from(match little {
                true => i32::from_le_bytes(ertek.to_le_bytes()),
                false => i32::from_be_bytes(ertek.to_be_bytes()),
            })
            .ok()
        }
        16 => tiff_u64(bajtok, 0, little),
        _ => None,
    }
}

fn tiff_tartomany_beolvas<R: Read + Seek>(
    olvaso: &mut R,
    reszletek: &mut Vec<(u64, Vec<u8>)>,
    olvasott: &mut u64,
    fajl_meret: u64,
    offset: u64,
    hossz: u64,
) -> io::Result<Option<Vec<u8>>> {
    let Some(veg) = offset.checked_add(hossz) else {
        return Ok(None);
    };
    let Some(uj_olvasott) = olvasott.checked_add(hossz) else {
        return Ok(None);
    };
    if veg > fajl_meret || veg > MAX_METAADAT_BAJT || uj_olvasott > MAX_METAADAT_BAJT {
        return Ok(None);
    }
    let Ok(hossz) = usize::try_from(hossz) else {
        return Ok(None);
    };
    let mut adat = vec![0; hossz];
    olvaso.seek(SeekFrom::Start(offset))?;
    if !read_exact_or_end(olvaso, &mut adat)? {
        return Ok(None);
    }
    *olvasott = uj_olvasott;
    reszletek.push((offset, adat.clone()));
    Ok(Some(adat))
}

fn tiff_reszletek_osszerak(reszletek: Vec<(u64, Vec<u8>)>) -> io::Result<Vec<u8>> {
    let mut hossz = 0_u64;
    for (offset, adat) in &reszletek {
        let Some(veg) = offset.checked_add(adat.len() as u64) else {
            return Ok(Vec::new());
        };
        hossz = hossz.max(veg);
    }
    if hossz > MAX_METAADAT_BAJT {
        return Ok(Vec::new());
    }
    let Ok(hossz) = usize::try_from(hossz) else {
        return Ok(Vec::new());
    };
    let mut elotag = vec![0; hossz];
    for (offset, adat) in reszletek {
        let Ok(kezdet) = usize::try_from(offset) else {
            return Ok(Vec::new());
        };
        let Some(veg) = kezdet.checked_add(adat.len()) else {
            return Ok(Vec::new());
        };
        let Some(cel) = elotag.get_mut(kezdet..veg) else {
            return Ok(Vec::new());
        };
        cel.copy_from_slice(&adat);
    }
    Ok(elotag)
}

fn tiff_tipus_meret(tipus: u16) -> Option<usize> {
    match tipus {
        1 | 2 | 6 | 7 => Some(1),
        3 | 8 => Some(2),
        4 | 9 | 11 | 13 => Some(4),
        5 | 10 | 12 | 16 => Some(8),
        _ => None,
    }
}

fn tiff_u16(bajtok: &[u8], hely: usize, little: bool) -> Option<u16> {
    let ertek: [u8; 2] = bajtok.get(hely..hely.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(ertek)
    } else {
        u16::from_be_bytes(ertek)
    })
}

fn tiff_u32(bajtok: &[u8], hely: usize, little: bool) -> Option<u32> {
    let ertek: [u8; 4] = bajtok.get(hely..hely.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(ertek)
    } else {
        u32::from_be_bytes(ertek)
    })
}

fn tiff_u64(bajtok: &[u8], hely: usize, little: bool) -> Option<u64> {
    let ertek: [u8; 8] = bajtok.get(hely..hely.checked_add(8)?)?.try_into().ok()?;
    Some(if little {
        u64::from_le_bytes(ertek)
    } else {
        u64::from_be_bytes(ertek)
    })
}
