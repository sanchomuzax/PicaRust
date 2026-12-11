//! A Python 3.12 `datetime.fromisoformat` elfogadási szabályai a `contacts.xml` időbélyegeire.
//!
//! A PicasaPy a `modified_time` értéket `fromisoformat`-tal ellenőrzi, és csak az időzónás
//! alakot tartja meg. A CPython C megvalósításának (`_datetimemodule.c`) lépéseit követjük, a
//! furcsaságaival együtt: például az időzóna előtti egyetlen fölösleges karaktert is elfogadja,
//! a kisbetűs `z`-t viszont nem. A viselkedést a `pmp_439_picasapy_meres.py` mért táblája őrzi.

/// A `9999-12-31` sorszáma, ha a `0001-01-01` az első nap.
const UTOLSO_NAP: u32 = 3_652_059;

/// Egy `óó[:pp[:mm[.tört]]]` alakú rész mezői (idő vagy időzóna-eltolás).
struct OraPercMp {
    ora: u32,
    perc: u32,
    mp: u32,
    /// Maradt értelmezetlen karakter a rész után.
    maradt: bool,
}

/// Igaz, ha a PicasaPy az időbélyeget érvényes, időzónás ISO-8601 alaknak veszi.
pub(crate) fn ervenyes_tz_iso8601(szoveg: &str) -> bool {
    idozonas_idopont(szoveg).is_some()
}

fn idozonas_idopont(szoveg: &str) -> Option<()> {
    let bajtok = szoveg.as_bytes();
    let datum_vege = datum_hossz(bajtok)?;
    datum(bajtok, datum_vege)?;
    // A dátum után egyetlen, tetszőleges elválasztó karakter jön (több bájtos is lehet).
    let maradek = szoveg.get(datum_vege..)?;
    let elvalaszto = maradek.chars().next()?;
    ido_es_zona(maradek.as_bytes().get(elvalaszto.len_utf8()..)?)
}

/// Hol végződik a dátumrész (`_find_isoformat_datetime_separator`).
fn datum_hossz(b: &[u8]) -> Option<usize> {
    if b.len() == 7 {
        return Some(7);
    }
    if b.get(4) == Some(&b'-') {
        if b.get(5) != Some(&b'W') {
            return Some(10);
        }
        if b.len() < 8 {
            return None;
        }
        if b.get(8) != Some(&b'-') {
            return Some(8);
        }
        if b.len() == 9 {
            return None;
        }
        // `ÉÉÉÉ-Whh` és utána óra (8), vagy `ÉÉÉÉ-Whh-n` (10): számjegy a 10. helyen az óra.
        let ora_kovetkezik = b.get(10).is_some_and(u8::is_ascii_digit);
        return Some(if ora_kovetkezik { 8 } else { 10 });
    }
    if b.get(4) != Some(&b'W') {
        return Some(8);
    }
    let szamjegyek_utana = b.get(7..).map_or(0, |maradek| {
        maradek.iter().take_while(|c| c.is_ascii_digit()).count()
    });
    let veg = 7 + szamjegyek_utana;
    Some(if veg < 9 {
        veg
    } else if veg.is_multiple_of(2) {
        7
    } else {
        8
    })
}

/// `db` darab számjegy a `hely`-től (`parse_digits`); a `hely` a számjegyek mögé kerül.
fn szamjegyek(b: &[u8], hely: &mut usize, db: usize) -> Option<u32> {
    let mut ertek = 0;
    for _ in 0..db {
        let jegy = b.get(*hely).filter(|c| c.is_ascii_digit())?;
        ertek = ertek * 10 + u32::from(jegy - b'0');
        *hely += 1;
    }
    Some(ertek)
}

/// Egy elvárt kötőjel átlépése.
fn kotojel(b: &[u8], hely: &mut usize) -> Option<()> {
    if b.get(*hely) != Some(&b'-') {
        return None;
    }
    *hely += 1;
    Some(())
}

/// A dátumrész ellenőrzése (`parse_isoformat_date` és a naptári korlátok).
fn datum(b: &[u8], vege: usize) -> Option<()> {
    let mut hely = 0;
    let ev = szamjegyek(b, &mut hely, 4)?;
    let kotojeles = kotojel(b, &mut hely).is_some();
    if b.get(hely) == Some(&b'W') {
        hely += 1;
        let het = szamjegyek(b, &mut hely, 2)?;
        let mut nap = 1;
        if hely < vege {
            if kotojeles {
                kotojel(b, &mut hely)?;
            }
            nap = szamjegyek(b, &mut hely, 1)?;
        }
        return het_datum(ev, het, nap);
    }
    let ho = szamjegyek(b, &mut hely, 2)?;
    if kotojeles {
        kotojel(b, &mut hely)?;
    }
    let nap = szamjegyek(b, &mut hely, 2)?;
    naptari_datum(ev, ho, nap)
}

fn szokoev(ev: u32) -> bool {
    (ev.is_multiple_of(4) && !ev.is_multiple_of(100)) || ev.is_multiple_of(400)
}

fn naptari_datum(ev: u32, ho: u32, nap: u32) -> Option<()> {
    if ev == 0 || !(1..=12).contains(&ho) {
        return None;
    }
    let napok = match ho {
        2 if szokoev(ev) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=napok).contains(&nap).then_some(())
}

/// Az `ÉÉÉÉ-Whh-n` alak: létező hét és a naptárba eső nap (`iso_to_ymd`).
fn het_datum(ev: u32, het: u32, nap: u32) -> Option<()> {
    if ev == 0 || !(1..=53).contains(&het) || !(1..=7).contains(&nap) {
        return None;
    }
    let elozo = ev - 1;
    let januar_elseje = elozo * 365 + elozo / 4 - elozo / 100 + elozo / 400 + 1;
    // 0 a hétfő
    let elso_hetnap = (januar_elseje + 6) % 7;
    let van_53_het = elso_hetnap == 3 || (elso_hetnap == 2 && szokoev(ev));
    if het == 53 && !van_53_het {
        return None;
    }
    let atlepes = if elso_hetnap > 3 { 7 } else { 0 };
    let elso_hetfo = januar_elseje + atlepes - elso_hetnap;
    let sorszam = elso_hetfo + (het - 1) * 7 + nap - 1;
    (1..=UTOLSO_NAP).contains(&sorszam).then_some(())
}

/// Az idő és az időzóna (`parse_isoformat_time`); `Some`, ha érvényes és időzónás.
fn ido_es_zona(t: &[u8]) -> Option<()> {
    let jel = t.iter().position(|c| matches!(c, b'Z' | b'+' | b'-'))?;
    let ido = ora_perc_mp(t, jel)?;
    if ido.ora > 23 || ido.perc > 59 || ido.mp > 59 {
        return None;
    }
    if t.get(jel) == Some(&b'Z') {
        return (jel + 1 == t.len()).then_some(());
    }
    let zona = t.get(jel + 1..)?;
    let eltolas = ora_perc_mp(zona, zona.len())?;
    if eltolas.maradt {
        return None;
    }
    // A Python időzónája szigorúan egy napnál kisebb eltolás.
    (eltolas.ora * 3600 + eltolas.perc * 60 + eltolas.mp < 86_400).then_some(())
}

/// A `parse_hh_mm_ss_ff` lépései; `vege` a rész vége (az időzóna jele vagy a szöveg vége).
fn ora_perc_mp(t: &[u8], vege: usize) -> Option<OraPercMp> {
    let mut mezok = [0_u32; 3];
    let mut hely = 0;
    let mut kettospontos = true;
    let mut sorszam = 0;
    while sorszam < mezok.len() {
        mezok[sorszam] = szamjegyek(t, &mut hely, 2)?;
        let jel = t.get(hely).copied();
        hely += 1;
        if sorszam == 0 {
            kettospontos = jel == Some(b':');
        }
        sorszam += 1;
        if hely >= vege {
            let [ora, perc, mp] = mezok;
            return Some(OraPercMp {
                ora,
                perc,
                mp,
                maradt: jel.is_some(),
            });
        }
        if kettospontos && jel == Some(b':') {
            continue;
        }
        if matches!(jel, Some(b'.' | b',')) {
            break;
        }
        if kettospontos {
            return None;
        }
        hely -= 1;
    }
    // Törtrész: legfeljebb hat jegy számít, a további számjegyek átugorhatók.
    let db = vege.saturating_sub(hely).min(6);
    szamjegyek(t, &mut hely, db)?;
    while t.get(hely).is_some_and(u8::is_ascii_digit) {
        hely += 1;
    }
    let [ora, perc, mp] = mezok;
    Some(OraPercMp {
        ora,
        perc,
        mp,
        maradt: t.get(hely).is_some(),
    })
}
