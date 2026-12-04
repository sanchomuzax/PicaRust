//! A dátummező nyelvi alakja a PicasaPy `_isoToField` és `_fieldToIso` függvénye szerint (#279).
//!
//! A két irány nem szimmetrikus: a mezőbe kiírt hónap- és napnév mindig angol (a Qt a C
//! területtel formáz), a beolvasás viszont a terület hónapneveit keresi. Ha a kiírt szövegben
//! egyik sincs benne (magyar hosszú alaknál csak a november és a december egyezik az angollal),
//! vagy a minta napnevet kér, a dátum nem olvasható vissza, és az OK gomb tiltott marad.

/// A PicasaPy dátummezője ennél kisebb évet nem fogad el.
const LEGKISEBB_EV: u16 = 100;
const LEGNAGYOBB_EV: u16 = 9999;
/// Ennyi `M` vagy `d` jel már nevet kér; ennél hosszabb sorozat a hosszú nevet.
const ROVID_NEV_JELEI: usize = 3;
/// A Qt C területének hónapnevei; a rövid alak az első három betű.
const C_HONAPOK: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// A Qt C területének napnevei hétfőtől; a rövid alak az első három betű.
const C_NAPOK: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// Létező naptári nap a Gergely-naptárban.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Naptarnap {
    ev: u16,
    honap: u8,
    nap: u8,
}

impl Naptarnap {
    /// `None`, ha a nap nem létezik, vagy az év nem 100 és 9999 közötti.
    #[must_use]
    pub fn uj(ev: u16, honap: u8, nap: u8) -> Option<Self> {
        let szoko = ev.is_multiple_of(4) && (!ev.is_multiple_of(100) || ev.is_multiple_of(400));
        let hossz = match honap {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if szoko => 29,
            2 => 28,
            _ => return None,
        };
        let ervenyes = (LEGKISEBB_EV..=LEGNAGYOBB_EV).contains(&ev) && (1..=hossz).contains(&nap);
        ervenyes.then_some(Self { ev, honap, nap })
    }

    /// Az év.
    #[must_use]
    pub fn ev(self) -> u16 {
        self.ev
    }

    /// Az `ÉÉÉÉ-HH-NN` alak; a háromjegyű év a PicasaPy szerint nem kap nullát.
    #[must_use]
    pub fn iso(self) -> String {
        format!("{}-{:02}-{:02}", self.ev, self.honap, self.nap)
    }

    fn c_honapnev(self) -> &'static str {
        C_HONAPOK[usize::from(self.honap - 1)]
    }

    /// A hét napjának neve, Sakamoto módszerével.
    fn c_napnev(self) -> &'static str {
        const ELTOLAS: [u16; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let ev = self.ev - u16::from(self.honap < 3);
        let napok = ELTOLAS[usize::from(self.honap - 1)] + u16::from(self.nap);
        let vasarnaptol = ev + ev / 4 - ev / 100 + ev / 400 + napok;
        C_NAPOK[usize::from((vasarnaptol + 6) % 7)]
    }
}

/// A dátummező tartalmának jelentése.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Datum {
    /// Üres mező: nincs kézi felülírás, a mappa a legrégebbi képe dátumát kapja.
    Automatikus,
    /// A beírt vagy a naptárból választott nap.
    Valasztott(Naptarnap),
    /// Nem értelmezhető szöveg; az OK gomb tiltott.
    Hibas(String),
}

/// A terület hónapnevei januártól, ahogy a hívó a területi adatokból megadja.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HonapNevek {
    /// Rövid, dátumon belüli alak (Qt `monthName`, `ShortFormat`).
    pub rovid: [String; 12],
    /// Hosszú, dátumon belüli alak (Qt `monthName`, `LongFormat`).
    pub hosszu: [String; 12],
    /// Önálló hosszú alak (Qt `standaloneMonthName`).
    pub onallo: [String; 12],
}

/// A nyelvi beállítás rövid dátumalakja Qt-mintával (például `dd.MM.yy` vagy `d MMM yyyy`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatumAlak {
    minta: String,
    honapok: HonapNevek,
}

impl DatumAlak {
    /// Az első évjelölő sorozatot négyjegyű évre cseréli; hónapnevek nélkül indul.
    #[must_use]
    pub fn uj(minta: &str) -> Self {
        let minta = minta.find('y').map_or_else(
            || minta.to_owned(),
            |kezdet| {
                let maradek = minta[kezdet..].trim_start_matches('y');
                format!("{}yyyy{maradek}", &minta[..kezdet])
            },
        );
        Self {
            minta,
            honapok: HonapNevek::default(),
        }
    }

    /// A terület hónapnevei; `MMM` vagy `MMMM` mintánál a beolvasás ezeket keresi.
    #[must_use]
    pub fn with_honapnevek(&self, honapok: HonapNevek) -> Self {
        Self {
            honapok,
            ..self.clone()
        }
    }

    /// A nap a mező nyelvi alakjában, angol nevekkel; az aposztrófok közti rész szó szerint marad.
    #[must_use]
    pub fn formaz(&self, nap: Naptarnap) -> String {
        let mut ki = String::new();
        let mut jelek = self.minta.chars().peekable();
        let mut idezet = false;
        while let Some(jel) = jelek.next() {
            if jel == '\'' {
                if jelek.next_if_eq(&'\'').is_some() {
                    ki.push('\'');
                } else {
                    idezet = !idezet;
                }
                continue;
            }
            if idezet || !matches!(jel, 'y' | 'M' | 'd') {
                ki.push(jel);
                continue;
            }
            let mut hossz = 1;
            while jelek.next_if_eq(&jel).is_some() {
                hossz += 1;
            }
            ki.push_str(&match (jel, hossz) {
                ('y', 4) => format!("{:04}", nap.ev),
                ('y', _) => format!("{:02}", nap.ev % 100),
                ('M', 1) => nap.honap.to_string(),
                ('M', 2) => format!("{:02}", nap.honap),
                ('M', ROVID_NEV_JELEI) => nap.c_honapnev()[..ROVID_NEV_JELEI].to_owned(),
                ('M', _) => nap.c_honapnev().to_owned(),
                (_, 1) => nap.nap.to_string(),
                (_, 2) => format!("{:02}", nap.nap),
                (_, ROVID_NEV_JELEI) => nap.c_napnev()[..ROVID_NEV_JELEI].to_owned(),
                _ => nap.c_napnev().to_owned(),
            });
        }
        ki
    }

    /// A mező szövege: az `ÉÉÉÉ-H-N` alak mindig jó, egyébként a nyelvi alak dönt.
    #[must_use]
    pub fn elemez(&self, szoveg: &str) -> Datum {
        let be = szoveg.trim();
        if be.is_empty() {
            return Datum::Automatikus;
        }
        iso_reszek(be)
            .map(|reszek| reszek.map(str::to_owned))
            .or_else(|| self.helyi_reszek(be))
            .and_then(|[ev, honap, nap]| {
                if ev.len() != 4 {
                    return None;
                }
                Naptarnap::uj(ev.parse().ok()?, honap.parse().ok()?, nap.parse().ok()?)
            })
            .map_or_else(|| Datum::Hibas(szoveg.to_owned()), Datum::Valasztott)
    }

    /// A minta `y`, `M`, `d` sorozatai a hosszukkal; az aposztrófok köztiek is számítanak.
    fn jelolok(&self) -> Vec<(char, usize)> {
        let jelek: Vec<char> = self.minta.chars().collect();
        jelek
            .chunk_by(|elozo, jel| elozo == jel)
            .filter_map(|sorozat| sorozat.first().map(|&jel| (jel, sorozat.len())))
            .filter(|(jel, _)| matches!(jel, 'y' | 'M' | 'd'))
            .collect()
    }

    /// A helyi alak `[év, hónap, nap]` része. Megtalált hónapnév mellett a többi jelölő a
    /// minta sorrendjében egy-egy számcsoport; név nélkül a hónap is szám.
    fn helyi_reszek(&self, be: &str) -> Option<[String; 3]> {
        let jelolok = self.jelolok();
        let talalat = jelolok
            .iter()
            .find(|&&(jel, hossz)| jel == 'M' && hossz >= ROVID_NEV_JELEI)
            .and_then(|&(_, hossz)| self.honapnev_keres(be, hossz));
        let maradek = talalat.as_ref().map_or(be, |(_, maradek)| maradek.as_str());
        let szamjelolok: Vec<char> = jelolok
            .iter()
            .map(|&(jel, _)| jel)
            .filter(|&jel| talalat.is_none() || jel != 'M')
            .collect();
        let szamok: Vec<&str> = maradek
            .split(|c: char| !c.is_ascii_digit())
            .filter(|resz| !resz.is_empty())
            .collect();
        // talált hónapnévnél a mintában pontosan egy hónapjelölő állhat
        if szamok.len() != szamjelolok.len()
            || szamjelolok.len() + usize::from(talalat.is_some()) != jelolok.len()
        {
            return None;
        }
        let keres = |jel| {
            let hely = szamjelolok.iter().rposition(|&s| s == jel)?;
            szamok.get(hely).map(|&szam| szam.to_owned())
        };
        let honap = match &talalat {
            Some((honap, _)) => honap.to_string(),
            None => keres('M')?,
        };
        Some([keres('y')?, honap, keres('d')?])
    }

    /// Az első hónap (januártól), amelynek dátumbeli vagy önálló neve szerepel a szövegben,
    /// és a szöveg a név nélkül. A sorrend számít: japánul az `1月` a `11月` része.
    fn honapnev_keres(&self, be: &str, hossz: usize) -> Option<(u8, String)> {
        let jelek: Vec<char> = be.chars().collect();
        let kicsiben = kisbetus(be);
        let datumbeli = if hossz > ROVID_NEV_JELEI {
            &self.honapok.hosszu
        } else {
            &self.honapok.rovid
        };
        (1u8..)
            .zip(datumbeli.iter().zip(&self.honapok.onallo))
            .find_map(|(honap, (datumon_belul, onalloan))| {
                [datumon_belul, onalloan].into_iter().find_map(|nev| {
                    let keresett = kisbetus(nev);
                    if keresett.is_empty() {
                        return None;
                    }
                    let kezdet = kicsiben
                        .windows(keresett.len())
                        .position(|ablak| ablak == keresett)?;
                    let maradek = jelek[..kezdet]
                        .iter()
                        .chain(&jelek[kezdet + keresett.len()..])
                        .collect();
                    Some((honap, maradek))
                })
            })
    }
}

/// Jelenként kisbetűsített szöveg, hogy a helyek az eredetiével egyezzenek.
fn kisbetus(szoveg: &str) -> Vec<char> {
    szoveg
        .chars()
        .map(|jel| jel.to_lowercase().next().unwrap_or(jel))
        .collect()
}

/// Az `ÉÉÉÉ-H-N` alak három része.
fn iso_reszek(be: &str) -> Option<[&str; 3]> {
    let mut reszek = be.split('-');
    let harom = [reszek.next()?, reszek.next()?, reszek.next()?];
    let szam = |resz: &str, hosszak: std::ops::RangeInclusive<usize>| {
        hosszak.contains(&resz.len()) && resz.bytes().all(|b| b.is_ascii_digit())
    };
    let jo = reszek.next().is_none()
        && szam(harom[0], 4..=4)
        && szam(harom[1], 1..=2)
        && szam(harom[2], 1..=2);
    jo.then_some(harom)
}
