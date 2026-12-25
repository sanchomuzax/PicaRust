//! A felirat egeres forgatása és találata (#725): a PicasaPy `text_rotation.py`
//! szögtapadása és az elforgatott doboz geometriája. A mentett `x`, `y` mindig
//! a doboz bal felső sarka, a doboz e körül fordul, és az igazítás a helyét nem
//! változtatja (#843, az eredeti Picasa szerint); nincs 0 és 1 közé vágva.

use crate::szoveg_betuk::felold_betu;
use crate::{AppWindow, SzovegAllapot};
use pr_render::szoveg_horgony::elforgatva;
use pr_render::szoveg_rajzolo::{szoveg_meret, SzovegRajzolasParam};
use slint::{ComponentHandle, Model};
use std::cell::Cell;

/// A PicasaPy találati területe ennyivel nagyobb a doboznál.
const RAHAGYAS: f64 = 6.0;
/// Találat: üres hely, itt új felirat készül.
const URES: i32 = -1;
/// Találat: a szerkesztett felirat doboza.
const SAJAT: i32 = -2;
/// Találat: a kijelölt felirat húzható széle.
const SAV: i32 = -3;
/// Üresre törölt szöveg dobozának szélessége (a PicasaPy 16 képpontos
/// kijelölése a ráhagyás nélkül); a `szoveg_reteg.slint` `rajz-szel` párja.
const URES_SZEL: f64 = 4.0;

/// Egy lágy tapadás: a `periodus` többszöröseinek `turessel` fokos környéke odaugrik.
fn puha_tapadas(fok: f64, periodus: f64, turessel: f64) -> f64 {
    let fok = if fok < 0.0 {
        fok.rem_euclid(360.0)
    } else {
        fok
    };
    let tobbszoros = (fok / periodus).floor();
    let maradek = fok % periodus;
    let atmenet = (maradek - turessel) * periodus / (periodus - 2.0 * turessel);
    tobbszoros * periodus + atmenet.clamp(0.0, periodus)
}

/// A húzás nyers szöge (radián) a PicasaPy két egymás utáni tapadásával. A
/// teljes fordulat nulla: az egyenesbe visszaforgatott felirat újra álló.
fn huzas_szoge(nyers: f64) -> f64 {
    let fok = puha_tapadas(puha_tapadas(nyers.to_degrees(), 45.0, 7.0), 15.0, 3.0);
    let fordulat = fok.rem_euclid(360.0);
    if fordulat.min(360.0 - fordulat) < 1e-6 {
        0.0
    } else {
        fok.to_radians()
    }
}

/// Egy felirat doboza a kirajzolt kép képpontjaiban.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Doboz {
    kozep: (f64, f64),
    szel: f64,
    mag: f64,
    forgatas: f64,
}

impl Doboz {
    fn uj(hely: (f64, f64), forgatas: f64, meret: (f64, f64), kep: (f64, f64)) -> Self {
        let kozepig = elforgatva((meret.0 / 2.0, meret.1 / 2.0), forgatas);
        Self {
            kozep: (hely.0 * kep.0 + kozepig.0, hely.1 * kep.1 + kozepig.1),
            szel: meret.0,
            mag: meret.1,
            forgatas,
        }
    }

    /// Az új szöghöz tartozó mentett pont, amellyel a közép helyben marad.
    fn hely(self, forgatas: f64, kep: (f64, f64)) -> (f64, f64) {
        let kozepig = elforgatva((self.szel / 2.0, self.mag / 2.0), forgatas);
        (
            (self.kozep.0 - kozepig.0) / kep.0,
            (self.kozep.1 - kozepig.1) / kep.1,
        )
    }

    /// A pont az elforgatott dobozon (és a ráhagyásán) belül van-e.
    fn tartalmazza(self, (x, y): (f64, f64), rahagyas: f64) -> bool {
        let (sin, cos) = self.forgatas.sin_cos();
        let (dx, dy) = (x - self.kozep.0, y - self.kozep.1);
        let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
        u.abs() <= self.szel / 2.0 + rahagyas && v.abs() <= self.mag / 2.0 + rahagyas
    }
}

/// Mi van a pontban, a PicasaPy rétegrendje szerint: legfelül a szerkesztett
/// felirat szövege (ott a beviteli mező áll), alatta a ráhagyásos találatok
/// közül a később felvett, a kijelölt blokk is a saját sorszámán. A `sajat`
/// sorszáma `None`, ha a piszkozat még nincs elmentve.
fn talalat_keres(
    pont: (f64, f64),
    sajat: Option<(Doboz, Option<usize>)>,
    tobbi: &[(i32, Doboz)],
) -> i32 {
    if sajat.is_some_and(|(doboz, _)| doboz.tartalmazza(pont, 0.0)) {
        return SAJAT;
    }
    let masik = tobbi
        .iter()
        .rev()
        .find(|(_, doboz)| doboz.tartalmazza(pont, RAHAGYAS))
        .map(|(index, _)| *index);
    match sajat.filter(|(doboz, _)| doboz.tartalmazza(pont, RAHAGYAS)) {
        Some((_, Some(sorszam))) => masik
            .filter(|&index| usize::try_from(index).is_ok_and(|index| index > sorszam))
            .unwrap_or(SAV),
        Some((_, None)) => masik.unwrap_or(SAJAT),
        None => masik.unwrap_or(URES),
    }
}

/// A felirat dobozának mérete a `kep_mag` magas képen, ahogy a rajzoló méri.
fn doboz_meret(
    tartalom: &str,
    betutipus: &str,
    (felkover, dolt): (bool, bool),
    meret: f64,
    kep_mag: f64,
) -> (f64, f64) {
    let betu = felold_betu(betutipus, felkover, dolt);
    szoveg_meret(&SzovegRajzolasParam {
        tartalom,
        betu_bajtok: betu.bajtok.as_slice(),
        subfont: betu.subfont,
        betu_px: (meret * kep_mag / 360.0).round().max(1.0),
        szintetikus_felkover: betu.szintetikus_felkover,
        szintetikus_dolt: betu.szintetikus_dolt,
        alahuzott: false,
        igazitas: 0,
        kitolto_rgb: 0,
        korvonal_rgb: 0,
        korvonal_vastagsag: 0.0,
        csak_korvonal: false,
        atlatszosag: 1.0,
        forgatas: 0.0,
        kurzor: None,
        kijeloles: None,
    })
}

/// A szerkesztett felirat doboza, ha van helye; üres szövegnél keskeny, egy sor magas.
fn sajat_doboz(globalis: &SzovegAllapot<'_>, kep: (f64, f64)) -> Option<Doboz> {
    let tartalom = globalis.get_tartalom();
    if !globalis.get_van_hely() {
        return None;
    }
    let (szel, mag) = doboz_meret(
        &tartalom,
        &globalis.get_betutipus(),
        (globalis.get_felkover(), globalis.get_dolt()),
        f64::from(globalis.get_meret()),
        kep.1,
    );
    let meret = (if tartalom.is_empty() { URES_SZEL } else { szel }, mag);
    Some(Doboz::uj(
        (f64::from(globalis.get_x()), f64::from(globalis.get_y())),
        f64::from(globalis.get_forgatas()),
        meret,
        kep,
    ))
}

/// A képen látszó többi (mentett) felirat doboza, a sorszámával.
fn tobbi_doboz(globalis: &SzovegAllapot<'_>, kep: (f64, f64)) -> Vec<(i32, Doboz)> {
    globalis
        .get_blokkok()
        .iter()
        .filter(|blokk| !blokk.tartalom.is_empty())
        .map(|blokk| {
            let meret = doboz_meret(
                &blokk.tartalom,
                &blokk.betutipus,
                (blokk.felkover, blokk.dolt),
                f64::from(blokk.meret),
                kep.1,
            );
            let doboz = Doboz::uj(
                (f64::from(blokk.x), f64::from(blokk.y)),
                f64::from(blokk.forgatas),
                meret,
                kep,
            );
            (blokk.index, doboz)
        })
        .collect()
}

/// A kirajzolt kép `(x, y)` pontjának találata a `kep` méretű képen; a
/// `sorszam` a szerkesztett blokk helye a listában.
pub(super) fn talalat(
    app: &AppWindow,
    pont: (f64, f64),
    kep: (f64, f64),
    sorszam: Option<usize>,
) -> i32 {
    let globalis = app.global::<SzovegAllapot>();
    // az üresre törölt mentett felirat megfogható, az új, még üres hely nem: ott a kattintás áthelyez
    let sajat = sajat_doboz(&globalis, kep)
        .filter(|_| sorszam.is_some() || !globalis.get_tartalom().is_empty())
        .map(|doboz| (doboz, sorszam));
    talalat_keres(pont, sajat, &tobbi_doboz(&globalis, kep))
}

thread_local! {
    /// A forgatás kezdetekor rögzített doboz és képméret: a közép ebből marad.
    static HUZAS: Cell<Option<(Doboz, (f64, f64))>> = const { Cell::new(None) };
}

/// A fogantyú megfogása.
pub(super) fn huzas_kezdet(app: &AppWindow, kep: (f64, f64)) {
    let doboz = sajat_doboz(&app.global::<SzovegAllapot>(), kep);
    HUZAS.with(|huzas| huzas.set(doboz.map(|doboz| (doboz, kep))));
}

/// A húzás nyers szögéhez tartozó `(x, y, forgatás)`.
pub(super) fn huzas(nyers: f64) -> Option<(f64, f64, f64)> {
    let (doboz, kep) = HUZAS.with(Cell::get)?;
    let forgatas = huzas_szoge(nyers);
    let (x, y) = doboz.hely(forgatas, kep);
    Some((x, y, forgatas))
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn tdd725_a_tapadas_a_picasapy_szerint() {
        // a PicasaPy `snap_text_rotation_degrees` értékei
        for (nyers, vart) in [
            (0.0, 0.0),
            (2.0, 0.0),
            (50.0, 45.0),
            // az átmenet: se a nyers, se a kerek szög
            (20.0, 16.451_612_903_225_808),
            (25.0, 28.548_387_096_774_192),
            (88.0, 90.0),
            (-90.0, 270.0),
            (400.0, 405.0),
            // teljes fordulat: a PicasaPy 360-at tárol, nálunk ez az álló felirat
            (-0.5, 0.0),
            (359.0, 0.0),
        ] {
            let kapott = huzas_szoge(f64::to_radians(nyers)).to_degrees();
            assert!((kapott - vart).abs() < 1e-9, "{nyers}: {kapott}");
        }
    }

    #[test]
    fn tdd725_forgatva_a_kozep_marad_es_a_pont_nincs_vagva() {
        let kep = (600.0, 400.0);
        let doboz = Doboz::uj((0.02, 0.01), 0.0, (200.0, 50.0), kep);
        let (x, y) = doboz.hely(std::f64::consts::FRAC_PI_2, kep);
        let forgatott = Doboz::uj((x, y), std::f64::consts::FRAC_PI_2, (200.0, 50.0), kep);
        assert!((forgatott.kozep.0 - doboz.kozep.0).abs() < 1e-9);
        assert!((forgatott.kozep.1 - doboz.kozep.1).abs() < 1e-9);
        assert!(y < 0.0, "a kép fölé lóg: {y}");
        let vissza = forgatott.hely(0.0, kep);
        assert!((vissza.0 - 0.02).abs() < 1e-9 && (vissza.1 - 0.01).abs() < 1e-9);
    }

    #[test]
    fn tdd725_a_talalat_az_elforgatott_doboz_es_a_sorrend() {
        let kep = (600.0, 400.0);
        let negyed = std::f64::consts::FRAC_PI_4;
        let sajat = Doboz::uj((0.1, 0.1), negyed, (200.0, 40.0), kep);
        let (kx, ky) = sajat.kozep;
        let szomszed = Doboz::uj((0.6, 0.6), 0.0, (100.0, 40.0), kep);
        let tobbi = [(3, szomszed)];
        let keres = |pont| talalat_keres(pont, Some((sajat, Some(0))), &tobbi);
        assert_eq!(keres((kx + 60.0, ky + 60.0)), SAJAT);
        assert_eq!(keres((kx + 60.0, ky - 60.0)), URES, "a befoglaló sarka");
        assert_eq!(keres((370.0, 250.0)), 3);
        let perem = (kx - 23.0 / 2.0_f64.sqrt(), ky + 23.0 / 2.0_f64.sqrt());
        assert_eq!(keres(perem), SAV);
        assert_eq!(talalat_keres(perem, Some((sajat, None)), &tobbi), SAJAT);
        // a ráhagyásban a később felvett van felül, a korábbi nem
        let alatta = Doboz::uj((0.1, 0.1), negyed, (200.0, 40.0), kep);
        let fedett = |sorszam| talalat_keres(perem, Some((sajat, Some(sorszam))), &[(1, alatta)]);
        assert_eq!(fedett(0), 1);
        assert_eq!(fedett(2), SAV);
    }
}
