use super::Bej;

/// A csonka IFD elérhető bejegyzései. A TIFF tábla vége és a következő mutató nem kell hozzá.
fn ifd_reszleges(buf: &[u8], kezd: usize, k: bool) -> Option<Vec<Bej>> {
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

/// A második képleíró tábla (IFD1) bejegyzései. Olvashatatlan táblánál a csonka tábla elérhető
/// része, ha előnézetre mutat; különben vágatlan képnél üres, ahogy a PicasaPy veszi, vágottnál
/// `None`, mert nem tudható, maradt-e régi bélyegkép.
pub(super) fn ifd1_tagek(
    buf: &[u8],
    ifd1_h: u32,
    fogl: &mut Vec<(usize, usize, usize)>,
    k: bool,
    vagott: bool,
) -> Option<Vec<Bej>> {
    let hely = usize::try_from(ifd1_h).ok()?;
    if hely < 8 {
        return Some(Vec::new());
    }
    let tagek = super::ifd_olvas(buf, hely, k)
        .map(|(tagek, _)| tagek)
        .or_else(|| {
            ifd_reszleges(buf, hely, k)
                .filter(|e| !elonezet_tartomanyok(buf, e, buf.len(), k).is_empty())
        });
    match tagek {
        Some(tagek) => {
            super::fogl_hozzaad(fogl, buf, hely, &tagek, buf.len(), k);
            Some(tagek)
        }
        None if vagott => None,
        None => Some(Vec::new()),
    }
}

fn elerheto_adat_tartomany(kezdet: usize, meret: usize, orig_len: usize) -> Option<(usize, usize)> {
    if kezdet >= orig_len || meret == 0 {
        return None;
    }
    let veg = kezdet.saturating_add(meret).min(orig_len);
    // a TIFF-fejléc nem képadat, hibás eltolásnál sem nullázható
    let kezdet = kezdet.max(8);
    (kezdet < veg).then_some((kezdet, veg))
}

pub(super) fn elonezet_tartomanyok(
    buf: &[u8],
    ifd1: &[Bej],
    orig_len: usize,
    k: bool,
) -> Vec<(usize, usize, usize)> {
    let mut ki = Vec::new();
    for (hely, hossz) in tagparok(ifd1, 0x0201, 0x0202) {
        if hely.darab != 1 || hossz.darab != 1 {
            continue;
        }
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
    for (hely, hossz) in tagparok(ifd1, 0x0111, 0x0117) {
        if hely.darab < 1 || hely.darab != hossz.darab {
            continue;
        }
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
    ki
}

/// A hely- és hossztagok sorrendben párosítva; ismételt tagnál mindegyik pár.
fn tagparok(ifd1: &[Bej], hely: u16, hossz: u16) -> impl Iterator<Item = (&Bej, &Bej)> {
    ifd1.iter()
        .filter(move |b| b.tag == hely)
        .zip(ifd1.iter().filter(move |b| b.tag == hossz))
}

/// Minden helytagnak van azonos darabszámú hossztagja.
fn parositott(ifd1: &[Bej], hely: u16, hossz: u16) -> bool {
    ifd1.iter().filter(|b| b.tag == hely).count() == ifd1.iter().filter(|b| b.tag == hossz).count()
        && tagparok(ifd1, hely, hossz).all(|(h, m)| h.darab == m.darab)
}

/// Az előnézet helye és hossza minden párnál kiolvasható egész szám.
fn kiolvashato(buf: &[u8], ifd1: &[Bej], orig_len: usize, k: bool) -> bool {
    let egesz = |b: &Bej| super::egesz_lista(buf, b, orig_len, k).is_some();
    tagparok(ifd1, 0x0201, 0x0202)
        .all(|(h, m)| h.darab == 1 && m.darab == 1 && egesz(h) && egesz(m))
        && tagparok(ifd1, 0x0111, 0x0117).all(|(h, m)| egesz(h) && egesz(m))
}

/// A forrás bélyegképének bájtjai törölve. Hamis, ha maradhatott belőlük: másik mező is használja
/// őket, vagy a tagok nem párosíthatók; vágott képnél ilyenkor az egész szegmens kimarad.
pub(super) fn regi_elonezet_torlese(
    buf: &mut Vec<u8>,
    ifd1: &[Bej],
    orig_len: &mut usize,
    fogl: &[(usize, usize, usize)],
    k: bool,
) -> bool {
    let mut teljes = parositott(ifd1, 0x0201, 0x0202)
        && parositott(ifd1, 0x0111, 0x0117)
        && kiolvashato(buf, ifd1, *orig_len, k);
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
            teljes = false;
            continue;
        }
        if veg == *orig_len && *orig_len == buf.len() {
            buf.truncate(kezdet);
            *orig_len = kezdet;
        } else {
            buf[kezdet..veg].fill(0);
        }
    }
    teljes
}
