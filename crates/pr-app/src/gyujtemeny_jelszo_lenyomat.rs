//! A beírt jelszó és a tárolandó lenyomat: a Picasa-kompatibilis (hexa MD5) és az erősebb
//! (sózott PBKDF2-HMAC-SHA256) alak, a PicasaPy `hidden_password.py` szerint. Egyik típus sem
//! teszi ki a tartalmát a hibakeresési alakban.
//!
//! # A tárolt körszám elfogadása: eltérés a PicasaPy `int()`-jétől
//!
//! A PicasaPy az erősebb lenyomat körszám mezőjét `int()`-tel olvassa. A modell csak ASCII
//! számjegyekből álló értéket fogad el, 1 és a [`i32::MAX`] között (2 147 483 647). A mért
//! eltérések (`PICASAPY_ELTERO_LENYOMATOK`):
//!
//! - Nem ASCII számjegy és egyéb laza alak: az `int()` elfogadja más írásrendszerek
//!   tizedesjegyeit (`١`, `１`), a `+` előjelet, a környező szóközt és sortörést, valamint a
//!   jegyek közti `_` jelet, és a PicasaPy az ilyen tárolt értékkel is nyit. A modell zárva
//!   marad. Az ok: a PicasaPy a körszámot maga mindig ASCII jegyekkel írja ki, tehát más alak
//!   csak kézi átírásból vagy sérülésből jöhet, és ilyenkor a jelszókapu ne nyisson. A Rust
//!   `parse` a `+` előjelet magától elfogadná, ezért áll előtte külön jegyvizsgálat.
//! - Túl nagy szám: az `int()` tetszőleges nagyságú egészt ad, és a PicasaPy a felső határ
//!   fölött a kivonatoló `OverflowError` kivételével áll meg (a hívás a `try` ágon kívül
//!   esik). A modell nem egyezést mond. Az ok: egy sérült tárolt érték nem állíthatja meg a
//!   programot, és nyitnia sem szabad.
//!
//! A felső határig (a határt is beleértve) a modell, a PicasaPy-hoz hasonlóan, ténylegesen
//! kiszámolja a kivonatot. Egy sérült vagy kézzel átírt, nagy körszámú lenyomat ellenőrzése
//! ezért nagyon sokáig tarthat, ahogy a PicasaPy-ban is.

use std::fmt;

use super::hash;

/// Az erősebb lenyomat előtagja; szándékosan nem 32 hexa jegy, hogy az eredeti Picasa
/// összehasonlítása biztosan ne találjon egyezést.
pub const MODERN_ELOTAG: &str = "picasapy-pbkdf2-sha256$";
/// Az erősebb lenyomat körszáma.
pub const MODERN_KOROK: u32 = 400_000;
/// A só hossza bájtban.
pub const SO_HOSSZ: usize = 16;
/// Az erősebb lenyomat sója; a hívó állítja elő, minden beíráshoz friss véletlenből.
pub type So = [u8; SO_HOSSZ];

/// A Picasa-lenyomat hossza: 16 bájt hexában.
const PICASA_HOSSZ: usize = 32;
/// A tárolt körszám felső határa (a PicasaPy kivonatolója efölött nem számol).
const LEGTOBB_KOR: u32 = i32::MAX.unsigned_abs();

/// A beírt jelszó. Az első NUL jelig tart, ahogy az eredeti számolja a hosszát.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Jelszo(String);

impl Jelszo {
    #[must_use]
    pub fn uj(szoveg: &str) -> Self {
        let eleje = szoveg.split_once('\0').map_or(szoveg, |(eleje, _)| eleje);
        Self(eleje.to_string())
    }

    #[must_use]
    pub fn szoveg(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn ures(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Jelszo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Jelszo(***)")
    }
}

/// A tárolt vagy tárolandó lenyomat; üres, ha nincs jelszó.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Lenyomat(String);

impl Lenyomat {
    /// A tárolóból olvasott érték, változtatás nélkül.
    #[must_use]
    pub fn tarolt(szoveg: &str) -> Self {
        Self(szoveg.to_string())
    }

    /// A Picasa-kompatibilis alak: a jelszó UTF-8 bájtjainak MD5-je kisbetűs hexában.
    #[must_use]
    pub fn picasa(jelszo: &Jelszo) -> Self {
        Self(hash::hexa(&hash::md5(jelszo.szoveg().as_bytes())))
    }

    /// Az erősebb, sózott alak, amelyet az eredeti Picasa nem nyit meg. Szándékosan lassú.
    #[must_use]
    pub fn erosebb(jelszo: &Jelszo, so: &So) -> Self {
        let kivonat = hash::pbkdf2_sha256(jelszo.szoveg().as_bytes(), so, MODERN_KOROK);
        Self(format!(
            "{MODERN_ELOTAG}{MODERN_KOROK}${}${}",
            hash::base64(so),
            hash::base64(&kivonat)
        ))
    }

    /// A tárolandó érték. Bizalmas: a hívó csak a tárolónak adhatja.
    #[must_use]
    pub fn szoveg(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn ures(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn picasa_alaku(&self) -> bool {
        self.0.len() == PICASA_HOSSZ
            && self
                .0
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    #[must_use]
    pub fn erosebb_alaku(&self) -> bool {
        self.0.starts_with(MODERN_ELOTAG)
    }

    /// Nyitja-e a jelszó a lenyomatot. Üres vagy ismeretlen alakú értéket semmi nem nyit.
    #[must_use]
    pub fn egyezik(&self, jelszo: &Jelszo) -> bool {
        if let Some(mezok) = self.0.strip_prefix(MODERN_ELOTAG) {
            return erosebb_egyezik(mezok, jelszo);
        }
        self.picasa_alaku() && azonos(self.0.as_bytes(), Self::picasa(jelszo).0.as_bytes())
    }
}

impl fmt::Debug for Lenyomat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.ures() {
            "Lenyomat(nincs)"
        } else if self.picasa_alaku() {
            "Lenyomat(Picasa)"
        } else if self.erosebb_alaku() {
            "Lenyomat(erősebb)"
        } else {
            "Lenyomat(ismeretlen)"
        })
    }
}

/// Összevetés, amely az első eltérő bájtnál nem áll meg.
fn azonos(egyik: &[u8], masik: &[u8]) -> bool {
    egyik.len() == masik.len()
        && egyik
            .iter()
            .zip(masik)
            .fold(0, |elteres, (a, b)| elteres | (a ^ b))
            == 0
}

/// Az előtag utáni `körszám$só$kivonat` mezők ellenőrzése.
fn erosebb_egyezik(mezok: &str, jelszo: &Jelszo) -> bool {
    erosebb_mezok(mezok).is_some_and(|(korok, so, vart)| {
        azonos(
            &hash::pbkdf2_sha256(jelszo.szoveg().as_bytes(), &so, korok),
            &vart,
        )
    })
}

/// A körszám, a só és a kivonat; hibás alaknál semmi.
fn erosebb_mezok(mezok: &str) -> Option<(u32, Vec<u8>, Vec<u8>)> {
    let darabok: Vec<&str> = mezok.split('$').collect();
    let &[korok, so, vart] = darabok.as_slice() else {
        return None;
    };
    if !korok.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let korok = korok
        .parse::<u32>()
        .ok()
        .filter(|korok| (1..=LEGTOBB_KOR).contains(korok))?;
    let so = hash::base64_vissza(so).filter(|so| !so.is_empty())?;
    let vart = hash::base64_vissza(vart).filter(|vart| !vart.is_empty())?;
    Some((korok, so, vart))
}

#[cfg(test)]
mod hatar_tesztek {
    use super::*;

    /// A mezők ellenőrzése által elfogadott körszám; kivonatot nem számol.
    fn elfogadott_korszam(korszam: &str) -> Option<u32> {
        erosebb_mezok(&format!("{korszam}$QUJD$QUJD")).map(|(korok, ..)| korok)
    }

    #[test]
    fn a_korszam_felso_hatara_a_mezok_ellenorzesenel_dol_el() {
        assert_eq!(elfogadott_korszam("2147483647"), Some(2_147_483_647));
        assert_eq!(elfogadott_korszam("2147483648"), None);
    }
}
