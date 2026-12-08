//! Naiv helyi időpont a Python `datetime` tartományában és alakjaiban, valamint a naptári nap.
//!
//! Az időpontnak nincs időzónája: a PicasaPy a felvételi időt is, a párbeszéd mezőit is helyi,
//! zóna nélküli időként számolja, ezért az eltolás a nyári időszámítás napján is egyszerű
//! naptári számtan.

const MIKRO_PER_MASODPERC: i64 = 1_000_000;
const MASODPERC_PER_NAP: i64 = 86_400;
const MIKRO_PER_NAP: i64 = MASODPERC_PER_NAP * MIKRO_PER_MASODPERC;
/// A Python `datetime` legkisebb és legnagyobb éve.
const ELSO_EV: i32 = 1;
const UTOLSO_EV: i32 = 9999;
/// A 0001-01-01 és az 1970-01-01 között eltelt napok száma.
const NAPOK_1970_IG: i64 = 719_162;
/// A 0000-03-01 és az 1970-01-01 között eltelt napok száma (a naptárszámtan kezdőpontja).
const NAPOK_NULLADIK_MARCIUSTOL: i64 = 719_468;
const NAPOK_PER_400_EV: i64 = 146_097;
/// A tört másodpercből ennyi számjegy számít, a többit a Python eldobja.
const TORT_JEGYEK: usize = 6;

/// Egy nap a proleptikus Gergely-naptárban. A párbeszéd naptára a `datetime` tartományán túl is
/// lapoz, ezért az év itt nincs 1 és 9999 közé szorítva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaptariNap {
    ev: i32,
    honap: u8,
    nap: u8,
}

fn szokoev(ev: i32) -> bool {
    ev % 4 == 0 && (ev % 100 != 0 || ev % 400 == 0)
}

/// A hónap napjainak száma; `None`, ha nincs ilyen hónap.
fn honap_hossza(ev: i32, honap: u8) -> Option<u8> {
    match honap {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if szokoev(ev) => Some(29),
        2 => Some(28),
        _ => None,
    }
}

impl NaptariNap {
    /// `None`, ha a nap nem létezik.
    #[must_use]
    pub fn uj(ev: i32, honap: u8, nap: u8) -> Option<Self> {
        let hossz = honap_hossza(ev, honap)?;
        (1..=hossz)
            .contains(&nap)
            .then_some(Self { ev, honap, nap })
    }

    /// A hónap első napja; a `honap_sorszam` a 0 év januárjától számolt hónapok száma.
    pub(super) fn honap_eleje(honap_sorszam: i64) -> Self {
        let ev = honap_sorszam
            .div_euclid(12)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX));
        Self {
            ev: i32::try_from(ev).unwrap_or_default(),
            honap: u8::try_from(honap_sorszam.rem_euclid(12) + 1).unwrap_or(1),
            nap: 1,
        }
    }

    /// Az év.
    #[must_use]
    pub fn ev(self) -> i32 {
        self.ev
    }

    /// A hónap, 1 és 12 között.
    #[must_use]
    pub fn honap(self) -> u8 {
        self.honap
    }

    /// A hónap napja.
    #[must_use]
    pub fn nap(self) -> u8 {
        self.nap
    }

    /// A párbeszéd `ÉV-HH-NN` alakja; a négynél rövidebb évszám nem kap vezető nullát.
    #[must_use]
    pub fn szoveg(self) -> String {
        format!("{}-{:02}-{:02}", self.ev, self.honap, self.nap)
    }

    /// A 0001-01-01 óta eltelt napok száma.
    pub(super) fn sorszam(self) -> i64 {
        // márciussal kezdődő évekkel a szökőnap az év végére kerül
        let ev = i64::from(self.ev) - i64::from(self.honap <= 2);
        let korszak = ev.div_euclid(400);
        let ev_a_korszakban = ev.rem_euclid(400);
        let honap_marciustol = (i64::from(self.honap) + 9) % 12;
        let nap_az_evben = (153 * honap_marciustol + 2) / 5 + i64::from(self.nap) - 1;
        let nap_a_korszakban =
            ev_a_korszakban * 365 + ev_a_korszakban / 4 - ev_a_korszakban / 100 + nap_az_evben;
        korszak * NAPOK_PER_400_EV + nap_a_korszakban - NAPOK_NULLADIK_MARCIUSTOL + NAPOK_1970_IG
    }

    /// A [`Self::sorszam`] fordítottja.
    pub(super) fn sorszambol(sorszam: i64) -> Self {
        let napok = sorszam - NAPOK_1970_IG + NAPOK_NULLADIK_MARCIUSTOL;
        let korszak = napok.div_euclid(NAPOK_PER_400_EV);
        let n = napok.rem_euclid(NAPOK_PER_400_EV);
        let ev_a_korszakban = (n - n / 1_460 + n / 36_524 - n / 146_096) / 365;
        let nap_az_evben =
            n - (365 * ev_a_korszakban + ev_a_korszakban / 4 - ev_a_korszakban / 100);
        let honap_marciustol = (5 * nap_az_evben + 2) / 153;
        let nap = nap_az_evben - (153 * honap_marciustol + 2) / 5 + 1;
        let honap = (honap_marciustol + 2) % 12 + 1;
        let ev = ev_a_korszakban + korszak * 400 + i64::from(honap <= 2);
        Self {
            ev: i32::try_from(ev).unwrap_or_default(),
            honap: u8::try_from(honap).unwrap_or(1),
            nap: u8::try_from(nap).unwrap_or(1),
        }
    }

    /// A hét napja, hétfőtől 0-val számozva (a 0001-01-01 hétfő).
    pub(super) fn heti_nap(self) -> i64 {
        self.sorszam().rem_euclid(7)
    }
}

/// A nap másodperceinek `óó:pp:mm` alakja.
pub(super) fn ido_szoveg(masodperc: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        masodperc / 3_600,
        masodperc % 3_600 / 60,
        masodperc % 60
    )
}

/// Naiv helyi időpont mikroszekundum pontossággal, 0001-01-01 és 9999-12-31 között.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Idopont {
    /// Mikroszekundumok 0001-01-01 00:00:00 óta.
    mikro: i64,
}

impl Idopont {
    /// `None`, ha a nap a `datetime` tartományán kívül esik, vagy a napszak érvénytelen.
    #[must_use]
    pub fn uj(nap: NaptariNap, ora: u8, perc: u8, masodperc: u8, mikro: u32) -> Option<Self> {
        let ervenyes = (ELSO_EV..=UTOLSO_EV).contains(&nap.ev)
            && ora < 24
            && perc < 60
            && masodperc < 60
            && i64::from(mikro) < MIKRO_PER_MASODPERC;
        let napszak = i64::from(ora) * 3_600 + i64::from(perc) * 60 + i64::from(masodperc);
        ervenyes.then(|| Self {
            mikro: nap.sorszam() * MIKRO_PER_NAP + napszak * MIKRO_PER_MASODPERC + i64::from(mikro),
        })
    }

    /// A Python `datetime.fromisoformat` a katalógus és a párbeszéd által előállított alakokra:
    /// `ÉÉÉÉ-HH-NN`, utána elhagyhatóan egy tetszőleges elválasztó jel és `óó[:pp[:mm]]`, tört
    /// résszel. A Python által még elfogadott tömör (`ÉÉÉÉHHNN`, `óóppmm`), heti és időzónás
    /// alakot nem fogadja el: ilyet sem a katalógus, sem a párbeszéd nem ír.
    #[must_use]
    pub fn elemez(szoveg: &str) -> Option<Self> {
        let (ev, maradek) = szamjegyek(szoveg, 4)?;
        let (honap, maradek) = szamjegyek(maradek.strip_prefix('-')?, 2)?;
        let (nap, maradek) = szamjegyek(maradek.strip_prefix('-')?, 2)?;
        let nap = NaptariNap::uj(
            i32::try_from(ev).ok()?,
            u8::try_from(honap).ok()?,
            u8::try_from(nap).ok()?,
        )?;
        let mut jelek = maradek.chars();
        let (ora, perc, masodperc, mikro) = match jelek.next() {
            None => (0, 0, 0, 0),
            Some(_elvalaszto) => napszak(jelek.as_str())?,
        };
        Self::uj(nap, ora, perc, masodperc, mikro)
    }

    /// A naptári nap.
    #[must_use]
    pub fn nap(self) -> NaptariNap {
        NaptariNap::sorszambol(self.mikro / MIKRO_PER_NAP)
    }

    /// Az éjfél óta eltelt egész másodpercek.
    #[must_use]
    pub fn napi_masodperc(self) -> u32 {
        u32::try_from(self.mikro % MIKRO_PER_NAP / MIKRO_PER_MASODPERC).unwrap_or_default()
    }

    /// A másodperc tört része mikroszekundumban.
    #[must_use]
    pub fn mikroszekundum(self) -> u32 {
        u32::try_from(self.mikro % MIKRO_PER_MASODPERC).unwrap_or_default()
    }

    /// A Python `isoformat()` alakja.
    #[must_use]
    pub fn iso(self) -> String {
        let nap = self.nap();
        let tort = match self.mikroszekundum() {
            0 => String::new(),
            mikro => format!(".{mikro:06}"),
        };
        format!(
            "{:04}-{:02}-{:02}T{}{tort}",
            nap.ev,
            nap.honap,
            nap.nap,
            ido_szoveg(self.napi_masodperc())
        )
    }

    /// Az előnézet alakja: `strftime("%Y-%m-%d %H:%M:%S")` Linuxon, tört rész nélkül.
    #[must_use]
    pub fn elonezet(self) -> String {
        format!(
            "{} {}",
            self.nap().szoveg(),
            ido_szoveg(self.napi_masodperc())
        )
    }

    /// `self + (cel - alap)`; `None`, ha az eredmény kívül esik a tartományon.
    pub(super) fn eltolva(self, alap: Self, cel: Self) -> Option<Self> {
        // mindhárom tag a tartományon belüli, az összeg elfér 64 biten
        let mikro = self.mikro + (cel.mikro - alap.mikro);
        let utolso = NaptariNap::uj(UTOLSO_EV, 12, 31)?.sorszam();
        (0..(utolso + 1) * MIKRO_PER_NAP)
            .contains(&mikro)
            .then_some(Self { mikro })
    }
}

/// Pontosan `darab` ASCII számjegy a szöveg elejéről, és a maradék.
fn szamjegyek(szoveg: &str, darab: usize) -> Option<(u32, &str)> {
    let eleje = szoveg.get(..darab)?;
    if !eleje.bytes().all(|bajt| bajt.is_ascii_digit()) {
        return None;
    }
    Some((eleje.parse().ok()?, &szoveg[darab..]))
}

/// `óó[:pp[:mm]]`, utána elhagyhatóan `.` vagy `,` és legalább egy számjegy.
fn napszak(szoveg: &str) -> Option<(u8, u8, u8, u32)> {
    let (ora, mut maradek) = szamjegyek(szoveg, 2)?;
    let mut tovabbi = [0_u32; 2];
    for mezo in &mut tovabbi {
        let Some(utana) = maradek.strip_prefix(':') else {
            break;
        };
        (*mezo, maradek) = szamjegyek(utana, 2)?;
    }
    let mikro = if maradek.is_empty() {
        0
    } else {
        tort_resz(maradek.strip_prefix(['.', ','])?)?
    };
    let [perc, masodperc] = tovabbi;
    Some((
        u8::try_from(ora).ok()?,
        u8::try_from(perc).ok()?,
        u8::try_from(masodperc).ok()?,
        mikro,
    ))
}

/// A tört másodperc mikroszekundumban; a hatodik utáni jegyek elvesznek.
fn tort_resz(jegyek: &str) -> Option<u32> {
    if jegyek.is_empty() || !jegyek.bytes().all(|bajt| bajt.is_ascii_digit()) {
        return None;
    }
    let ertekes = &jegyek[..jegyek.len().min(TORT_JEGYEK)];
    format!("{ertekes:0<TORT_JEGYEK$}").parse().ok()
}
