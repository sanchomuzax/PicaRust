//! Korlátos zlib-kibontó a PNG szövegdarabokhoz.
//!
//! A Python `zlib.decompressobj().decompress(adat, korlat)` hívását követi, mert a Pillow a
//! tömörített szövegdarabokat így bontja ki: a csonka folyamat az addig kibontott részt adja,
//! a hibás folyamat `zlib.error`, a korlátot meghaladó kimenet `ValueError`.

/// A kibontás kimenetele.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Kibontas {
    /// A kimenet, akkor is, ha a folyamat csonka (vagy a korlátnál pontosan véget ért).
    Kesz(Vec<u8>),
    /// A Python `zlib.error` esete: hibás fejléc, blokk, távolság vagy ellenőrzőösszeg.
    Hibas,
    /// A kimenet túllépné a korlátot (a Python `ValueError` esete).
    Tulnagy,
}

/// A kibontó belső megszakítása.
enum Vege {
    /// Elfogyott a bemenet: a kimenet eddigi része érvényes.
    Csonka,
    Hibas,
    Tulnagy,
}

type Menet<T> = Result<T, Vege>;

const HOSSZ_ALAP: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const HOSSZ_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const TAVOLSAG_ALAP: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const TAVOLSAG_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const HOSSZKOD_SORREND: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// A zlib-folyamat kibontása legfeljebb `korlat` bájtnyi kimenetig.
pub(super) fn kibont(adat: &[u8], korlat: usize) -> Kibontas {
    let mut kibonto = Kibonto {
        bitek: Bitek::uj(adat),
        ki: Vec::new(),
        korlat,
    };
    match kibonto.futtat() {
        Ok(()) | Err(Vege::Csonka) => Kibontas::Kesz(kibonto.ki),
        Err(Vege::Hibas) => Kibontas::Hibas,
        Err(Vege::Tulnagy) => Kibontas::Tulnagy,
    }
}

/// Bitolvasó: a bájtokat a legkisebb helyi érték felől fogyasztja, és számolja a beolvasott bájtokat.
struct Bitek<'a> {
    adat: &'a [u8],
    hely: usize,
    tar: u32,
    db: u32,
}

impl<'a> Bitek<'a> {
    fn uj(adat: &'a [u8]) -> Self {
        Self {
            adat,
            hely: 0,
            tar: 0,
            db: 0,
        }
    }

    fn bit(&mut self) -> Menet<u32> {
        if self.db == 0 {
            self.tar = u32::from(*self.adat.get(self.hely).ok_or(Vege::Csonka)?);
            self.hely += 1;
            self.db = 8;
        }
        let bit = self.tar & 1;
        self.tar >>= 1;
        self.db -= 1;
        Ok(bit)
    }

    fn bitek(&mut self, darab: u32) -> Menet<u32> {
        let mut ertek = 0u32;
        for hely in 0..darab {
            ertek |= self.bit()? << hely;
        }
        Ok(ertek)
    }

    fn bajthatarig(&mut self) {
        self.tar = 0;
        self.db = 0;
    }

    /// Maradt-e még be nem olvasott bájt (a Python `unconsumed_tail` megfelelője).
    fn van_maradek(&self) -> bool {
        self.hely < self.adat.len()
    }

    fn bajt(&mut self) -> Menet<u8> {
        let ertek = *self.adat.get(self.hely).ok_or(Vege::Csonka)?;
        self.hely += 1;
        Ok(ertek)
    }
}

/// Kanonikus Huffman-kód.
struct Kod {
    szamlalo: [u16; 16],
    szimbolumok: Vec<u16>,
    legnagyobb: usize,
    /// Csak a hosszkód-táblánál: ha nincs egyetlen szimbólum sem, a zlib minden kódot 0-nak olvas.
    ures_nulla: bool,
}

impl Kod {
    /// A kód felépítése a zlib `inflate_table` szabályaival: a túlfoglalt halmaz hiba, a hiányos
    /// csak akkor érvényes, ha egyetlen egybites kódot tartalmaz (és nem hosszkód-tábla).
    fn epit(hosszak: &[u8], hosszkod_tabla: bool) -> Menet<Self> {
        let mut szamlalo = [0u16; 16];
        for hossz in hosszak {
            let db = szamlalo.get_mut(usize::from(*hossz)).ok_or(Vege::Hibas)?;
            *db += 1;
        }
        let legnagyobb = (1..16usize)
            .rev()
            .find(|hossz| szamlalo.get(*hossz).is_some_and(|db| *db > 0))
            .unwrap_or(0);
        if legnagyobb > 0 {
            let mut szabad = 1i32;
            for hossz in 1..16usize {
                szabad <<= 1;
                szabad -= i32::from(szamlalo.get(hossz).copied().unwrap_or(0));
                if szabad < 0 {
                    return Err(Vege::Hibas);
                }
            }
            if szabad > 0 && (hosszkod_tabla || legnagyobb != 1) {
                return Err(Vege::Hibas);
            }
        }
        let mut szimbolumok = Vec::with_capacity(hosszak.len());
        for hossz in 1..16u8 {
            for (szimbolum, jel) in hosszak.iter().enumerate() {
                if *jel == hossz {
                    szimbolumok.push(u16::try_from(szimbolum).map_err(|_| Vege::Hibas)?);
                }
            }
        }
        Ok(Self {
            szamlalo,
            szimbolumok,
            legnagyobb,
            ures_nulla: hosszkod_tabla && legnagyobb == 0,
        })
    }

    /// Egy szimbólum dekódolása; érvénytelen kódnál `Hibas`.
    fn dekodol(&self, bitek: &mut Bitek<'_>) -> Menet<u16> {
        if self.ures_nulla {
            bitek.bit()?;
            return Ok(0);
        }
        let mut kod = 0i32;
        let mut elso = 0i32;
        let mut index = 0i32;
        for hossz in 1..16usize {
            kod |= i32::try_from(bitek.bit()?).map_err(|_| Vege::Hibas)?;
            let db = i32::from(self.szamlalo.get(hossz).copied().unwrap_or(0));
            if kod - db < elso {
                let hely = usize::try_from(index + (kod - elso)).map_err(|_| Vege::Hibas)?;
                return self.szimbolumok.get(hely).copied().ok_or(Vege::Hibas);
            }
            index += db;
            elso += db;
            elso <<= 1;
            kod <<= 1;
            if hossz >= self.legnagyobb {
                break;
            }
        }
        Err(Vege::Hibas)
    }
}

struct Kibonto<'a> {
    bitek: Bitek<'a>,
    ki: Vec<u8>,
    korlat: usize,
}

impl Kibonto<'_> {
    fn futtat(&mut self) -> Menet<()> {
        self.fejlec()?;
        loop {
            let utolso = self.bitek.bit()?;
            match self.bitek.bitek(2)? {
                0 => self.tarolt()?,
                1 => self.rogzitett()?,
                2 => self.dinamikus()?,
                _ => return Err(Vege::Hibas),
            }
            if utolso == 1 {
                break;
            }
        }
        self.bitek.bajthatarig();
        let mut ellenorzo = [0u8; 4];
        for bajt in &mut ellenorzo {
            *bajt = self.bitek.bajt()?;
        }
        if u32::from_be_bytes(ellenorzo) != adler32(&self.ki) {
            return Err(Vege::Hibas);
        }
        Ok(())
    }

    fn fejlec(&mut self) -> Menet<()> {
        let cmf = u32::from(self.bitek.bajt()?);
        let flg = u32::from(self.bitek.bajt()?);
        if ((cmf << 8) | flg) % 31 != 0 || cmf & 0x0f != 8 || cmf >> 4 > 7 {
            return Err(Vege::Hibas);
        }
        if flg & 0x20 != 0 {
            for _ in 0..4 {
                self.bitek.bajt()?;
            }
            return Err(Vege::Hibas);
        }
        Ok(())
    }

    /// A kimenet megtelt, és még kellene írni: a maradék bemenet dönt a korlát túllépéséről.
    fn tele(&self) -> Vege {
        if self.bitek.van_maradek() {
            Vege::Tulnagy
        } else {
            Vege::Csonka
        }
    }

    fn tarolt(&mut self) -> Menet<()> {
        self.bitek.bajthatarig();
        let hossz = u32::from(self.bitek.bajt()?) | (u32::from(self.bitek.bajt()?) << 8);
        let negalt = u32::from(self.bitek.bajt()?) | (u32::from(self.bitek.bajt()?) << 8);
        if hossz != negalt ^ 0xffff {
            return Err(Vege::Hibas);
        }
        let mut hatra = usize::try_from(hossz).map_err(|_| Vege::Hibas)?;
        while hatra > 0 {
            if self.ki.len() >= self.korlat {
                return Err(self.tele());
            }
            let bajt = self.bitek.bajt()?;
            self.ki.push(bajt);
            hatra -= 1;
        }
        Ok(())
    }

    fn rogzitett(&mut self) -> Menet<()> {
        let mut hosszak = [8u8; 288];
        for (szimbolum, hossz) in hosszak.iter_mut().enumerate() {
            *hossz = match szimbolum {
                0..=143 => 8,
                144..=255 => 9,
                256..=279 => 7,
                _ => 8,
            };
        }
        let hosszkod = Kod::epit(&hosszak, false)?;
        let tavolsagkod = Kod::epit(&[5u8; 32], false)?;
        self.blokk(&hosszkod, &tavolsagkod)
    }

    fn dinamikus(&mut self) -> Menet<()> {
        let hosszak_db = usize::try_from(self.bitek.bitek(5)?).map_err(|_| Vege::Hibas)? + 257;
        let tavolsagok_db = usize::try_from(self.bitek.bitek(5)?).map_err(|_| Vege::Hibas)? + 1;
        let hosszkodok_db = usize::try_from(self.bitek.bitek(4)?).map_err(|_| Vege::Hibas)? + 4;
        if hosszak_db > 286 || tavolsagok_db > 30 {
            return Err(Vege::Hibas);
        }
        let mut kodhosszak = [0u8; 19];
        for sorrend in HOSSZKOD_SORREND.iter().take(hosszkodok_db) {
            let ertek = u8::try_from(self.bitek.bitek(3)?).map_err(|_| Vege::Hibas)?;
            *kodhosszak.get_mut(*sorrend).ok_or(Vege::Hibas)? = ertek;
        }
        let kodhossz_kod = Kod::epit(&kodhosszak, true)?;
        let hosszak = self.hosszak_olvas(&kodhossz_kod, hosszak_db + tavolsagok_db)?;
        let (hossz_resz, tavolsag_resz) = hosszak.split_at(hosszak_db);
        if hossz_resz.get(256).copied().unwrap_or(0) == 0 {
            return Err(Vege::Hibas);
        }
        let hosszkod = Kod::epit(hossz_resz, false)?;
        let tavolsagkod = Kod::epit(tavolsag_resz, false)?;
        self.blokk(&hosszkod, &tavolsagkod)
    }

    fn hosszak_olvas(&mut self, kod: &Kod, osszes: usize) -> Menet<Vec<u8>> {
        let mut hosszak: Vec<u8> = Vec::with_capacity(osszes);
        while hosszak.len() < osszes {
            let szimbolum = kod.dekodol(&mut self.bitek)?;
            let (ertek, ismetles) = match szimbolum {
                0..=15 => (u8::try_from(szimbolum).map_err(|_| Vege::Hibas)?, 1usize),
                16 => {
                    let darab = usize::try_from(self.bitek.bitek(2)?).map_err(|_| Vege::Hibas)?;
                    let elozo = *hosszak.last().ok_or(Vege::Hibas)?;
                    (elozo, 3 + darab)
                }
                17 => (
                    0,
                    3 + usize::try_from(self.bitek.bitek(3)?).map_err(|_| Vege::Hibas)?,
                ),
                _ => (
                    0,
                    11 + usize::try_from(self.bitek.bitek(7)?).map_err(|_| Vege::Hibas)?,
                ),
            };
            if hosszak.len() + ismetles > osszes {
                return Err(Vege::Hibas);
            }
            hosszak.extend(std::iter::repeat_n(ertek, ismetles));
        }
        Ok(hosszak)
    }

    fn blokk(&mut self, hosszkod: &Kod, tavolsagkod: &Kod) -> Menet<()> {
        loop {
            let szimbolum = usize::from(hosszkod.dekodol(&mut self.bitek)?);
            if szimbolum < 256 {
                if self.ki.len() >= self.korlat {
                    return Err(self.tele());
                }
                self.ki
                    .push(u8::try_from(szimbolum).map_err(|_| Vege::Hibas)?);
                continue;
            }
            if szimbolum == 256 {
                return Ok(());
            }
            let kod = szimbolum - 257;
            let alap = *HOSSZ_ALAP.get(kod).ok_or(Vege::Hibas)?;
            let extra = u32::from(*HOSSZ_EXTRA.get(kod).ok_or(Vege::Hibas)?);
            let hossz = usize::from(alap)
                + usize::try_from(self.bitek.bitek(extra)?).map_err(|_| Vege::Hibas)?;
            let tav_kod = usize::from(tavolsagkod.dekodol(&mut self.bitek)?);
            let tav_alap = *TAVOLSAG_ALAP.get(tav_kod).ok_or(Vege::Hibas)?;
            let tav_extra = u32::from(*TAVOLSAG_EXTRA.get(tav_kod).ok_or(Vege::Hibas)?);
            let tavolsag = usize::from(tav_alap)
                + usize::try_from(self.bitek.bitek(tav_extra)?).map_err(|_| Vege::Hibas)?;
            if tavolsag > self.ki.len() {
                return Err(Vege::Hibas);
            }
            self.masol(tavolsag, hossz)?;
        }
    }

    /// A korábbi kimenet `tavolsag` bájtra levő részének másolása; a korlátnál megáll.
    ///
    /// Az átfedő másolás (a távolság kisebb a hossznál) az ismétlődő minta duplázódó szakaszaival
    /// készül, mert minden `tavolsag` többszörösénél korábbi bájt ugyanazt az értéket adja.
    fn masol(&mut self, tavolsag: usize, hossz: usize) -> Menet<()> {
        let hely = self.korlat.saturating_sub(self.ki.len());
        let darab = hossz.min(hely);
        let mut maradt = darab;
        let mut szakasz = tavolsag;
        while maradt > 0 {
            let kezdet = self.ki.len().checked_sub(szakasz).ok_or(Vege::Hibas)?;
            let hossz_most = maradt.min(szakasz);
            self.ki.extend_from_within(kezdet..kezdet + hossz_most);
            maradt -= hossz_most;
            szakasz = szakasz.saturating_mul(2);
        }
        if darab < hossz {
            return Err(self.tele());
        }
        Ok(())
    }
}

/// Az Adler-32 ellenőrzőösszeg; nyolcas csoportokban számol, hogy fejlesztői fordításban is gyors legyen.
fn adler32(adat: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for darab in adat.chunks(5552) {
        let (nyolcasok, maradek) = darab.as_chunks::<8>();
        for [b0, b1, b2, b3, b4, b5, b6, b7] in nyolcasok {
            a += u32::from(*b0);
            b += a;
            a += u32::from(*b1);
            b += a;
            a += u32::from(*b2);
            b += a;
            a += u32::from(*b3);
            b += a;
            a += u32::from(*b4);
            b += a;
            a += u32::from(*b5);
            b += a;
            a += u32::from(*b6);
            b += a;
            a += u32::from(*b7);
            b += a;
        }
        for bajt in maradek {
            a += u32::from(*bajt);
            b += a;
        }
        a %= 65_521;
        b %= 65_521;
    }
    (b << 16) | a
}
