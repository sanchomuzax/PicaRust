//! Az állapotsor háttérmunka-felirata (#377): mi fut éppen a háttérben, és mikor írjuk ki.
//! A nevek a PicasaPy `app/busy_activity.py`, a küszöbök az `app/busy_registry.py`, a bevitel
//! utáni csend a `face_scan_activity.FaceScanActivityMonitor` szerint.

use std::time::{Duration, Instant};

/// Ennél rövidebb munka fel sem villan (`SHOW_DELAY_MS`).
const MEGJELENESI_KUSZOB: Duration = Duration::from_millis(300);
/// A megjelent jelző ennyi ideig él: addig az újrainduló munka küszöb nélkül látszik
/// (`MIN_VISIBLE_MS`).
const MIN_LATHATOSAG: Duration = Duration::from_millis(500);
/// Felhasználói bevitel után ennyi ideig hallgat a csendben végezhető munka (`IDLE_SECONDS`).
const TETLENSEG: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hattermunka {
    MappakBetoltese,
    ModositottMappak,
    Belyegkepek,
    Arckereses,
    Szinindexeles,
    SzerkesztesiElonezet,
    PoszterKeszites,
}

impl Hattermunka {
    pub(super) fn nev(self) -> &'static str {
        match self {
            Self::MappakBetoltese => "Mappák betöltése",
            Self::ModositottMappak => "Módosult mappák szinkronizálása",
            Self::Belyegkepek => "Bélyegképek készítése",
            Self::Arckereses => "Arcok keresése",
            // a PicasaPy-nak a színindex szálára nincs saját neve: az alap munkanév
            Self::Szinindexeles => "Háttérmunka folyamatban",
            // a PicasaPy `picasapy-editpreview` szálának neve (`Rendering edit preview`)
            Self::SzerkesztesiElonezet => "Szerkesztési előnézet készítése",
            // a PicasaPy `picasapy-poster` szálának neve (`Creating poster`)
            Self::PoszterKeszites => "Poszter készítése",
        }
    }
}

/// A program háttérmunkáinak pillanatfelvétele.
#[derive(Clone, Copy, Default)]
pub(super) struct MunkaHelyzet {
    /// A beolvasott mappák még a rácsba töltődnek.
    pub(super) mappak_toltese: bool,
    /// A gyűjtemény kezdeti beolvasása még tart; csak a fény sáv forrása.
    pub(super) indulo_betoltes: bool,
    /// A kereső szála a módosult mappák indexét frissíti.
    pub(super) modositott_mappak: bool,
    /// A látszó cellák kértek bélyegképet, amely még nem érkezett meg.
    pub(super) lathato_belyegkepek: bool,
    /// A háttérsorban még van bélyegkép.
    pub(super) hatter_belyegkepek: bool,
    pub(super) arckereses: bool,
    /// A színbesorolás munkása fut.
    pub(super) szinindexeles: bool,
    /// A szerkesztő előnézetének számolása vár vagy fut (#658).
    pub(super) szerkesztesi_elonezet: bool,
    /// A Poszter készítése háttérszála fut (#929).
    pub(super) poszter_keszul: bool,
    /// A kollázs készítése fut, a fény sáv forrása (#967).
    pub(super) kollazs_keszul: bool,
    /// A képek exportja fut (#967).
    pub(super) exportalas: bool,
    /// Képek importja fut (#967).
    pub(super) importalas: bool,
    /// Mappák áthelyezése fut (#967).
    pub(super) mappa_athelyezes: bool,
    /// Kötegelt szerkesztés vár vagy fut (#967).
    pub(super) csoportos_szerkesztes: bool,
    /// A duplikátumkeresés fut (#967).
    pub(super) duplikatumkereses: bool,
    /// Képmentés vár vagy fut (#967).
    pub(super) kep_mentes: bool,
    pub(super) nezo_nyitva: bool,
}

#[derive(Default)]
pub(super) struct Hatterjelzo {
    /// A futó munkák indulási sorrendben.
    futok: Vec<Hattermunka>,
    /// Mióta fut legalább egy munka.
    foglalt_ota: Option<Instant>,
    /// Mikor jelent meg a jelző.
    lathato_ota: Option<Instant>,
    /// Mióta fut legalább egy munka a fény sáv számára, akkor is, ha a felirat hallgat.
    sav_foglalt_ota: Option<Instant>,
    /// Mikor jelent meg a fény sáv az infósávon.
    sav_lathato_ota: Option<Instant>,
    utolso_bevitel: Option<Instant>,
}

impl Hatterjelzo {
    pub(super) fn bevitel(&mut self, most: Instant) {
        self.utolso_bevitel = Some(most);
    }

    pub(super) fn frissit(&mut self, helyzet: MunkaHelyzet, most: Instant) {
        self.savot_frissit(helyzet, most);
        self.futokat_egyeztet(helyzet, most);
        if self.futok.is_empty() {
            self.foglalt_ota = None;
            if self
                .lathato_ota
                .is_some_and(|ido| most.saturating_duration_since(ido) >= MIN_LATHATOSAG)
            {
                self.lathato_ota = None;
            }
        } else if self.lathato_ota.is_none() {
            let ota = *self.foglalt_ota.get_or_insert(most);
            if most.saturating_duration_since(ota) >= MEGJELENESI_KUSZOB {
                self.lathato_ota = Some(most);
            }
        }
    }

    /// A fény sáv látszik-e az infósávon: a megjelent sáv legalább `MIN_LATHATOSAG`
    /// ideig marad, és az sem hat rá, ha a felirat hallgat (bevitel, nyitott néző), ahogy a
    /// PicasaPy `busy_registry` látható állapota sem a felirattól függ (#967).
    pub(super) fn sav_latszik(&self) -> bool {
        self.sav_lathato_ota.is_some()
    }

    fn savot_frissit(&mut self, helyzet: MunkaHelyzet, most: Instant) {
        // a várakozó automatikus arckeresés a PicasaPy-ban sem futó munka:
        // bevitel után és nyitott nézőnél a jegye lezárul (#967)
        let tetlen = self
            .utolso_bevitel
            .is_none_or(|ido| most.saturating_duration_since(ido) >= TETLENSEG);
        let csendben = tetlen && !helyzet.nezo_nyitva;
        let fut = helyzet.mappak_toltese
            || helyzet.indulo_betoltes
            || helyzet.modositott_mappak
            || helyzet.lathato_belyegkepek
            || helyzet.hatter_belyegkepek
            || (helyzet.arckereses && csendben)
            || helyzet.szinindexeles
            || helyzet.szerkesztesi_elonezet
            || helyzet.poszter_keszul
            || helyzet.kollazs_keszul
            || helyzet.exportalas
            || helyzet.importalas
            || helyzet.mappa_athelyezes
            || helyzet.csoportos_szerkesztes
            || helyzet.duplikatumkereses
            || helyzet.kep_mentes;
        if !fut {
            self.sav_foglalt_ota = None;
            if self
                .sav_lathato_ota
                .is_some_and(|ido| most.saturating_duration_since(ido) >= MIN_LATHATOSAG)
            {
                self.sav_lathato_ota = None;
            }
        } else if self.sav_lathato_ota.is_none() {
            let ota = *self.sav_foglalt_ota.get_or_insert(most);
            if most.saturating_duration_since(ota) >= MEGJELENESI_KUSZOB {
                self.sav_lathato_ota = Some(most);
            }
        }
    }

    /// A kiírandó szöveg; `None`, ha nincs mit mutatni.
    pub(super) fn felirat(&self) -> Option<String> {
        self.felirat_szurovel(|_| true)
    }

    /// A nézőben nem látható arckeresést kihagyó állapot.
    pub(super) fn nezo_felirat(&self) -> Option<String> {
        self.felirat_szurovel(|munka| munka != Hattermunka::Arckereses)
    }

    fn felirat_szurovel(&self, marad: impl Fn(Hattermunka) -> bool) -> Option<String> {
        let lathato: Vec<_> = self
            .futok
            .iter()
            .copied()
            .filter(|&munka| marad(munka))
            .collect();
        self.lathato_ota.and_then(|_| kiirt(&lathato))
    }

    /// A megszűnt munkák kiesnek, az újak a sor végére kerülnek.
    fn futokat_egyeztet(&mut self, helyzet: MunkaHelyzet, most: Instant) {
        let tetlen = self
            .utolso_bevitel
            .is_none_or(|ido| most.saturating_duration_since(ido) >= TETLENSEG);
        // az arckeresés a PicasaPy-ban is hallgat bevitel közben és nyitott nézőnél
        let csendben = tetlen && !helyzet.nezo_nyitva;
        let belyegkepek = helyzet.lathato_belyegkepek || (helyzet.hatter_belyegkepek && csendben);
        for (munka, fut) in [
            (Hattermunka::MappakBetoltese, helyzet.mappak_toltese),
            (Hattermunka::ModositottMappak, helyzet.modositott_mappak),
            (Hattermunka::Belyegkepek, belyegkepek),
            (Hattermunka::Arckereses, helyzet.arckereses && csendben),
            // a besorolást a felhasználó kérte, bevitel közben is látszik
            (Hattermunka::Szinindexeles, helyzet.szinindexeles),
            // a felhasználó a képre vár: a nézőben és bevitel közben is látszik
            (
                Hattermunka::SzerkesztesiElonezet,
                helyzet.szerkesztesi_elonezet,
            ),
            (Hattermunka::PoszterKeszites, helyzet.poszter_keszul),
        ] {
            if !fut {
                self.futok.retain(|&futo| futo != munka);
            } else if !self.futok.contains(&munka) {
                self.futok.push(munka);
            }
        }
    }
}

/// A legfrissebb munka neve, több munkánál a többi darabszámával (`aktivitas_szoveg`).
fn kiirt(munkak: &[Hattermunka]) -> Option<String> {
    let legfrissebb = munkak.last()?.nev();
    Some(match munkak.len() - 1 {
        0 => legfrissebb.to_string(),
        tovabbi => format!("{legfrissebb} (+{tovabbi} további)"),
    })
}

/// A fény sáv széle: a leghosszabb folytonos világos szakasz a sorban (#967).
#[cfg(test)]
pub(crate) fn feny_szele(sor: &[slint::Rgb8Pixel]) -> Option<(usize, usize)> {
    let mut legjobb: Option<(usize, usize)> = None;
    let mut kezdet: Option<usize> = None;
    for (x, keppont) in sor.iter().enumerate() {
        if keppont.r > 105 {
            kezdet.get_or_insert(x);
        } else if let Some(bal) = kezdet.take() {
            if legjobb.is_none_or(|(b, j)| x - bal > j - b + 1) {
                legjobb = Some((bal, x - 1));
            }
        }
    }
    if let Some(bal) = kezdet {
        if legjobb.is_none_or(|(b, j)| sor.len() - bal > j - b + 1) {
            legjobb = Some((bal, sor.len() - 1));
        }
    }
    legjobb
}

#[cfg(test)]
mod sav_tesztek {
    use std::time::{Duration, Instant};

    use super::*;

    fn ezred(kezdet: Instant, ertek: u64) -> Instant {
        kezdet + Duration::from_millis(ertek)
    }
    fn helyzet(mezo: fn(&mut MunkaHelyzet)) -> MunkaHelyzet {
        let mut helyzet = MunkaHelyzet::default();
        mezo(&mut helyzet);
        helyzet
    }

    /// A megjelent fény sáv legalább 500 ezredmásodpercig látszik akkor is, ha a munka
    /// közben véget ér (PicasaPy `busy_registry.py` `MIN_VISIBLE_MS`, #967). A küszöbnél
    /// rövidebb munka utólag sem villan fel, a kollázs készítése is forrás.
    #[test]
    fn a_megjelent_feny_sav_legalabb_otszaz_ezredmasodpercig_latszik() {
        let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
        let mappak = helyzet(|h| h.mappak_toltese = true);
        jelzo.frissit(mappak, t);
        jelzo.frissit(MunkaHelyzet::default(), ezred(t, 299));
        jelzo.frissit(MunkaHelyzet::default(), ezred(t, 1000));
        assert!(!jelzo.sav_latszik(), "a rövid munka utólag felvillant");
        jelzo.frissit(mappak, ezred(t, 1000));
        assert!(!jelzo.sav_latszik(), "a küszöb előtt villan fel a sáv");
        jelzo.frissit(mappak, ezred(t, 1300));
        assert!(jelzo.sav_latszik(), "a küszöb után nincs sáv");
        jelzo.frissit(MunkaHelyzet::default(), ezred(t, 1400));
        assert!(jelzo.sav_latszik(), "a sáv túl korán eltűnt");
        jelzo.frissit(MunkaHelyzet::default(), ezred(t, 1799));
        assert!(jelzo.sav_latszik(), "a sáv 499 ezredmásodpercnél eltűnt");
        jelzo.frissit(MunkaHelyzet::default(), ezred(t, 1800));
        assert!(
            !jelzo.sav_latszik(),
            "a sáv 500 ezredmásodperc után is látszik"
        );
        let kollazs = helyzet(|h| h.kollazs_keszul = true);
        jelzo.frissit(kollazs, ezred(t, 2000));
        jelzo.frissit(kollazs, ezred(t, 2300));
        assert!(jelzo.sav_latszik(), "kollázs készítése közben nincs sáv");
    }

    /// A várakozó arckeresés nem ad sávot, ahogy a PicasaPy-ban a jegye lezárul
    /// bevitelkor és nyitott nézőnél; a kollázs sávja viszont felirat nélkül is
    /// látszik bevitel után (#967).
    #[test]
    fn a_felirat_elnemitasa_nem_hat_a_feny_savra() {
        let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
        let arc = helyzet(|h| h.arckereses = true);
        jelzo.bevitel(t);
        jelzo.frissit(arc, t);
        jelzo.frissit(arc, ezred(t, 300));
        assert_eq!(jelzo.felirat(), None, "bevitel után szól a felirat");
        assert!(!jelzo.sav_latszik(), "várakozó arckeresés sávot ad");
        let nezoben = MunkaHelyzet {
            nezo_nyitva: true,
            ..arc
        };
        jelzo.frissit(nezoben, ezred(t, 400));
        assert_eq!(jelzo.nezo_felirat(), None, "nézőben szól a néző felirata");
        assert!(!jelzo.sav_latszik(), "nézőben várakozó arckeresés sávot ad");
        let kollazs = helyzet(|h| h.kollazs_keszul = true);
        jelzo.frissit(kollazs, ezred(t, 400));
        jelzo.frissit(kollazs, ezred(t, 700));
        assert_eq!(jelzo.felirat(), None, "kollázs feliratot kapott");
        assert!(jelzo.sav_latszik(), "bevitel után nincs fény sáv");
    }
    /// Minden forrás önmagában is ad sávot, és a várakozó arckeresés a
    /// csendidő letelte után visszatér (#967).
    #[test]
    fn minden_forras_savot_ad_es_a_csend_utan_visszater() {
        let forrasok: [fn(&mut MunkaHelyzet); 16] = [
            |h| h.mappak_toltese = true,
            |h| h.indulo_betoltes = true,
            |h| h.modositott_mappak = true,
            |h| h.lathato_belyegkepek = true,
            |h| h.hatter_belyegkepek = true,
            |h| h.arckereses = true,
            |h| h.szinindexeles = true,
            |h| h.szerkesztesi_elonezet = true,
            |h| h.poszter_keszul = true,
            |h| h.kollazs_keszul = true,
            |h| h.exportalas = true,
            |h| h.importalas = true,
            |h| h.mappa_athelyezes = true,
            |h| h.csoportos_szerkesztes = true,
            |h| h.duplikatumkereses = true,
            |h| h.kep_mentes = true,
        ];
        for (sorszam, forras) in forrasok.into_iter().enumerate() {
            let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
            let helyzet = helyzet(forras);
            jelzo.frissit(helyzet, t);
            jelzo.frissit(helyzet, ezred(t, 300));
            assert!(jelzo.sav_latszik(), "a {sorszam}. forrás nem ad sávot");
        }
        let (mut jelzo, t) = (Hatterjelzo::default(), Instant::now());
        let arc = helyzet(|h| h.arckereses = true);
        jelzo.bevitel(t);
        jelzo.frissit(arc, ezred(t, 29_999));
        assert!(!jelzo.sav_latszik(), "a csendidő előtt sávot ad");
        jelzo.frissit(arc, ezred(t, 30_000));
        assert!(!jelzo.sav_latszik(), "a küszöb előtt villan fel a sáv");
        jelzo.frissit(arc, ezred(t, 30_300));
        assert!(jelzo.sav_latszik(), "a csendidő után nem tér vissza");
    }
}

#[cfg(test)]
#[path = "hattermunka_tesztek.rs"]
mod tesztek;
