use super::Bej;

/// A csonka IFD elérhető bejegyzései. A TIFF tábla vége és a következő mutató nem kell hozzá.
pub(super) fn ifd_reszleges(buf: &[u8], kezd: usize, k: bool) -> Option<Vec<Bej>> {
    if kezd < 8 {
        return None;
    }
    let darab = usize::try_from(super::szam(buf, kezd, 2, k)?).ok()?;
    let bejegyzesek = kezd.checked_add(2)?;
    let elerheto = buf.len().saturating_sub(bejegyzesek) / 12;
    let darab = darab.min(elerheto);
    (0..darab)
        .map(|i| {
            let hely = bejegyzesek + i * 12;
            Some(Bej {
                tag: super::szam(buf, hely, 2, k)? as u16,
                tipus: super::szam(buf, hely + 2, 2, k)? as u16,
                darab: super::szam(buf, hely + 4, 4, k)?,
                hely,
            })
        })
        .collect()
}

fn elerheto_adat_tartomany(kezdet: usize, meret: usize, orig_len: usize) -> Option<(usize, usize)> {
    if kezdet >= orig_len || meret == 0 {
        return None;
    }
    let veg = kezdet.saturating_add(meret).min(orig_len);
    (kezdet < veg).then_some((kezdet, veg))
}

pub(super) fn elonezet_tartomanyok(
    buf: &[u8],
    ifd1: &[Bej],
    orig_len: usize,
    k: bool,
) -> Vec<(usize, usize, usize)> {
    let mut ki = Vec::new();
    if let (Some(hely), Some(hossz)) = (
        ifd1.iter().find(|b| b.tag == 0x0201),
        ifd1.iter().find(|b| b.tag == 0x0202),
    ) {
        if hely.darab == 1 && hossz.darab == 1 {
            if let (Some(k_lista), Some(m_lista)) = (
                super::egesz_lista(buf, hely, orig_len, k),
                super::egesz_lista(buf, hossz, orig_len, k),
            ) {
                if let (Some(&kezdet), Some(&meret)) = (k_lista.first(), m_lista.first()) {
                    if let Some((kezdet, veg)) = elerheto_adat_tartomany(kezdet, meret, orig_len) {
                        ki.push((kezdet, veg, hely.hely));
                    }
                }
            }
        }
    }
    if let (Some(hely), Some(hossz)) = (
        ifd1.iter().find(|b| b.tag == 0x0111),
        ifd1.iter().find(|b| b.tag == 0x0117),
    ) {
        if hely.darab >= 1 && hely.darab == hossz.darab {
            if let (Some(k_lista), Some(m_lista)) = (
                super::egesz_lista(buf, hely, orig_len, k),
                super::egesz_lista(buf, hossz, orig_len, k),
            ) {
                for (kezdet, meret) in k_lista.into_iter().zip(m_lista) {
                    if let Some((kezdet, veg)) = elerheto_adat_tartomany(kezdet, meret, orig_len) {
                        ki.push((kezdet, veg, hely.hely + 1));
                    }
                }
            }
        }
    }
    ki
}

pub(super) fn regi_elonezet_torlese(
    buf: &mut Vec<u8>,
    ifd1: &[Bej],
    orig_len: &mut usize,
    fogl: &[(usize, usize, usize)],
    k: bool,
) {
    let mut tartomanyok = elonezet_tartomanyok(buf, ifd1, *orig_len, k);
    let thumb_kulcsok: Vec<usize> = tartomanyok.iter().map(|t| t.2).collect();
    tartomanyok.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut egyesitett: Vec<(usize, usize)> = Vec::new();
    for (kezdet, veg, _) in tartomanyok {
        if let Some((elozo, utolso)) = egyesitett.last_mut() {
            if veg >= *elozo {
                *elozo = kezdet.min(*elozo);
                *utolso = veg.max(*utolso);
                continue;
            }
        }
        egyesitett.push((kezdet, veg));
    }
    for (kezdet, veg) in egyesitett {
        let mas_adat = fogl
            .iter()
            .any(|f| !thumb_kulcsok.contains(&f.2) && kezdet < f.1 && f.0 < veg);
        if mas_adat || kezdet >= veg || veg > *orig_len {
            continue;
        }
        if veg == *orig_len && *orig_len == buf.len() {
            buf.truncate(kezdet);
            *orig_len = kezdet;
        } else {
            buf[kezdet..veg].fill(0);
        }
    }
}
