//! A dátummódosító párbeszéd állapota az `AdjustTimestampDialog.qml` szerint: a mezők, a naptár,
//! a mód és az elfogadás. Minden módosítás új példányt ad.

use super::idopont::ido_szoveg;
use super::{uj_idok, Hiba, Idopont, KepIdo, Mod, NaptariNap, UjIdo};

/// A naptárrács hat hete.
const CELLAK: usize = 42;
/// Az időmező nyilai ennyi másodpercet lépnek.
const LEPES_MASODPERC: i64 = 60;
const UTOLSO_MASODPERC: i64 = 86_399;

/// A naptárrács egy cellája; a felirata a nap száma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaptarCella {
    /// A cella napja; a rács szélein a szomszéd hónapoké.
    pub nap: NaptariNap,
    /// Csak a mutatott hónap napja választható.
    pub engedelyezett: bool,
}

/// A megnyitott dátummódosító párbeszéd.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdoParbeszed {
    /// A kijelölt képek rácssorrendben; legalább egy.
    kepek: Vec<KepIdo>,
    elonezeti_sor: usize,
    /// Az első kép ideje a megnyitáskor.
    elso_ideje: Idopont,
    uj_nap: NaptariNap,
    uj_masodperc: u32,
    /// A naptárban mutatott hónap első napja.
    naptar: NaptariNap,
    modja: Mod,
}

impl IdoParbeszed {
    /// Megnyitás a kijelölt képekre (`openForRows`): a rácsban első kép idejéről, eltolás
    /// módban. Üres kijelölésre és értelmezhetetlen idejű első képre a párbeszéd nem nyílik.
    pub fn nyit(kepek: Vec<KepIdo>) -> Result<Self, Hiba> {
        let mut kepek = kepek;
        kepek.sort_by_key(|kep| kep.sor);
        let elso = kepek.first().ok_or(Hiba::UresKijeloles)?;
        let (elonezeti_sor, elso_ideje) = (elso.sor, elso.ido()?);
        let nap = elso_ideje.nap();
        Ok(Self {
            kepek,
            elonezeti_sor,
            elso_ideje,
            uj_nap: nap,
            uj_masodperc: elso_ideje.napi_masodperc(),
            naptar: NaptariNap::honap_eleje(honap_sorszam(nap.ev(), nap.honap())),
            modja: Mod::Eltolas,
        })
    }

    /// Az ablak címe (angol forrásszöveg); darabszám csak több képnél áll benne.
    #[must_use]
    pub fn cim(&self) -> String {
        match self.kepek.len() {
            0 | 1 => "Adjust Photo Date".to_owned(),
            darab => format!("Adjust Photo Date - {darab} items"),
        }
    }

    /// Annak a képnek a sora, amelynek a bélyegképe és ideje az előnézet.
    #[must_use]
    pub fn elonezeti_sor(&self) -> usize {
        self.elonezeti_sor
    }

    /// A jelenlegi dátum (letiltott mező).
    #[must_use]
    pub fn jelenlegi_datum(&self) -> String {
        self.elso_ideje.nap().szoveg()
    }

    /// A jelenlegi idő `óó:pp:mm` alakban (letiltott mező).
    #[must_use]
    pub fn jelenlegi_ido(&self) -> String {
        ido_szoveg(self.elso_ideje.napi_masodperc())
    }

    /// Az új dátum gombjának felirata.
    #[must_use]
    pub fn uj_datum(&self) -> String {
        self.uj_nap.szoveg()
    }

    /// Az új idő mezőjének szövege.
    #[must_use]
    pub fn uj_ido(&self) -> String {
        ido_szoveg(self.uj_masodperc)
    }

    /// A kiválasztott mód.
    #[must_use]
    pub fn modja(&self) -> Mod {
        self.modja
    }

    /// A naptárban mutatott év és hónap (1-12).
    #[must_use]
    pub fn naptar_honapja(&self) -> (i32, u8) {
        (self.naptar.ev(), self.naptar.honap())
    }

    /// A naptár hat hete hétfőtől, soronként.
    #[must_use]
    pub fn naptar_cellai(&self) -> [NaptarCella; CELLAK] {
        let (ev, honap) = self.naptar_honapja();
        let eleje = NaptariNap::honap_eleje(honap_sorszam(js_ev(ev), honap));
        let elso_cella = eleje.sorszam() - eleje.heti_nap();
        std::array::from_fn(|hely| {
            let nap = NaptariNap::sorszambol(elso_cella + i64::try_from(hely).unwrap_or_default());
            NaptarCella {
                nap,
                engedelyezett: nap.honap() == honap,
            }
        })
    }

    /// A naptár lapozása a megadott számú hónappal (a nyilak egyet lépnek).
    #[must_use]
    pub fn with_naptar_lepes(&self, honapok: i32) -> Self {
        let (ev, honap) = self.naptar_honapja();
        let cel = honap_sorszam(js_ev(ev), honap) + i64::from(honapok);
        Self {
            naptar: NaptariNap::honap_eleje(cel),
            ..self.clone()
        }
    }

    /// Kattintás a naptárrács egy cellájára; tiltott vagy nem létező cellánál nincs változás.
    #[must_use]
    pub fn with_naptar_cella(&self, cella: usize) -> Self {
        let uj_nap = self
            .naptar_cellai()
            .get(cella)
            .filter(|cella| cella.engedelyezett)
            .map_or(self.uj_nap, |cella| cella.nap);
        Self {
            uj_nap,
            ..self.clone()
        }
    }

    /// Az időmezőbe beírt szöveg; a mező csak a teljes `óó:pp:mm` alakot veszi át.
    #[must_use]
    pub fn with_ido_szoveg(&self, szoveg: &str) -> Self {
        Self {
            uj_masodperc: mezo_masodperce(szoveg).unwrap_or(self.uj_masodperc),
            ..self.clone()
        }
    }

    /// Az időmező nyilai: lépésenként egy perc, a nap elején és végén megáll.
    #[must_use]
    pub fn with_ido_lepes(&self, lepesek: i32) -> Self {
        let cel = (i64::from(self.uj_masodperc) + i64::from(lepesek) * LEPES_MASODPERC)
            .clamp(0, UTOLSO_MASODPERC);
        Self {
            uj_masodperc: u32::try_from(cel).unwrap_or_default(),
            ..self.clone()
        }
    }

    /// A rádiógomb választása.
    #[must_use]
    pub fn with_mod(&self, modja: Mod) -> Self {
        Self {
            modja,
            ..self.clone()
        }
    }

    /// Az OK gomb: a PicasaPy-val azonos szövegekből számolja a képek új idejét. Négynél
    /// rövidebb vagy hosszabb évszámnál a szöveg érvénytelen, ezért elutasítás jön.
    pub fn elfogad(&self) -> Result<Vec<UjIdo>, Hiba> {
        uj_idok(
            &self.kepek,
            &self.elso_ideje.elonezet(),
            &format!("{} {}", self.uj_datum(), self.uj_ido()),
            self.modja,
        )
    }
}

fn honap_sorszam(ev: i32, honap: u8) -> i64 {
    i64::from(ev) * 12 + i64::from(honap) - 1
}

/// A JavaScript `new Date(év, ...)` a 0 és 99 közötti évhez 1900-at ad; a QML naptára ezt örökli.
fn js_ev(ev: i32) -> i32 {
    if (0..=99).contains(&ev) {
        ev + 1900
    } else {
        ev
    }
}

/// A teljes `óó:pp:mm` alak másodpercekben, a mező ellenőrző mintája szerint.
fn mezo_masodperce(szoveg: &str) -> Option<u32> {
    let &[o1, o2, b':', p1, p2, b':', m1, m2] = szoveg.as_bytes() else {
        return None;
    };
    let ketjegyu = |tizes: u8, egyes: u8, felso: u32| {
        let ertek = char::from(tizes).to_digit(10)? * 10 + char::from(egyes).to_digit(10)?;
        (ertek < felso).then_some(ertek)
    };
    Some(ketjegyu(o1, o2, 24)? * 3_600 + ketjegyu(p1, p2, 60)? * 60 + ketjegyu(m1, m2, 60)?)
}
