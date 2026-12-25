//! A felirat egeres forgatása és találata (#725): a PicasaPy `text_rotation.py`
//! szögtapadása és az elforgatott doboz geometriája. A mentett `x`, `y`
//! elforgatva a befoglaló bal felső sarka, álló feliratnál az igazítás
//! horgonypontja; egyik sincs 0 és 1 közé vágva.

use crate::szoveg_betuk::felold_betu;
use crate::{AppWindow, SzovegAllapot};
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

/// Az igazítás aránya: álló feliratnál ennyivel balra indul a doboz a ponttól.
fn arany(igazitas: i32, forgatas: f64) -> f64 {
    match igazitas {
        1 if forgatas == 0.0 => 0.5,
        2 if forgatas == 0.0 => 1.0,
        _ => 0.0,
    }
}

/// Az elforgatott doboz tengelyirányú befoglalója.
fn befoglalo((szel, mag): (f64, f64), forgatas: f64) -> (f64, f64) {
    let (sin, cos) = forgatas.sin_cos();
    (
        szel * cos.abs() + mag * sin.abs(),
        szel * sin.abs() + mag * cos.abs(),
    )
}

impl Doboz {
    fn uj(
        hely: (f64, f64),
        forgatas: f64,
        igazitas: i32,
        meret: (f64, f64),
        kep: (f64, f64),
    ) -> Self {
        let (bef_szel, bef_mag) = befoglalo(meret, forgatas);
        Self {
            kozep: (
                hely.0 * kep.0 - arany(igazitas, forgatas) * meret.0 + bef_szel / 2.0,
                hely.1 * kep.1 + bef_mag / 2.0,
            ),
            szel: meret.0,
            mag: meret.1,
            forgatas,
        }
    }

    /// Az új szöghöz tartozó mentett pont, amellyel a közép helyben marad.
    fn hely(self, forgatas: f64, igazitas: i32, kep: (f64, f64)) -> (f64, f64) {
        let (bef_szel, bef_mag) = befoglalo((self.szel, self.mag), forgatas);
        (
            (self.kozep.0 - bef_szel / 2.0 + arany(igazitas, forgatas) * self.szel) / kep.0,
            (self.kozep.1 - bef_mag / 2.0) / kep.1,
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

/// Mi van a pontban: a szerkesztett doboz, egy másik felirat (sorszám, a
/// későbbi van felül), a kijelölt széle vagy semmi.
fn talalat_keres(pont: (f64, f64), sajat: Option<(Doboz, bool)>, tobbi: &[(i32, Doboz)]) -> i32 {
    if sajat.is_some_and(|(doboz, _)| doboz.tartalmazza(pont, 0.0)) {
        return SAJAT;
    }
    if let Some((index, _)) = tobbi
        .iter()
        .rev()
        .find(|(_, doboz)| doboz.tartalmazza(pont, RAHAGYAS))
    {
        return *index;
    }
    match sajat {
        Some((doboz, kijelolt)) if doboz.tartalmazza(pont, RAHAGYAS) => {
            if kijelolt {
                SAV
            } else {
                SAJAT
            }
        }
        _ => URES,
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

/// A szerkesztett felirat doboza, ha van látszó szövege.
fn sajat_doboz(globalis: &SzovegAllapot<'_>, kep: (f64, f64)) -> Option<Doboz> {
    let tartalom = globalis.get_tartalom();
    if !globalis.get_van_hely() || tartalom.is_empty() {
        return None;
    }
    let meret = doboz_meret(
        &tartalom,
        &globalis.get_betutipus(),
        (globalis.get_felkover(), globalis.get_dolt()),
        f64::from(globalis.get_meret()),
        kep.1,
    );
    Some(Doboz::uj(
        (f64::from(globalis.get_x()), f64::from(globalis.get_y())),
        f64::from(globalis.get_forgatas()),
        globalis.get_igazitas(),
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
                blokk.igazitas,
                meret,
                kep,
            );
            (blokk.index, doboz)
        })
        .collect()
}

/// A kirajzolt kép `(x, y)` pontjának találata a `kep` méretű képen.
pub(super) fn talalat(app: &AppWindow, pont: (f64, f64), kep: (f64, f64)) -> i32 {
    let globalis = app.global::<SzovegAllapot>();
    let sajat = sajat_doboz(&globalis, kep).map(|doboz| (doboz, globalis.get_kijelolt()));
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
pub(super) fn huzas(app: &AppWindow, nyers: f64) -> Option<(f64, f64, f64)> {
    let (doboz, kep) = HUZAS.with(Cell::get)?;
    let forgatas = huzas_szoge(nyers);
    let igazitas = app.global::<SzovegAllapot>().get_igazitas();
    let (x, y) = doboz.hely(forgatas, igazitas, kep);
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
        for igazitas in 0..3 {
            let doboz = Doboz::uj((0.02, 0.01), 0.0, igazitas, (200.0, 50.0), kep);
            let (x, y) = doboz.hely(std::f64::consts::FRAC_PI_2, igazitas, kep);
            let forgatott = Doboz::uj(
                (x, y),
                std::f64::consts::FRAC_PI_2,
                igazitas,
                (200.0, 50.0),
                kep,
            );
            assert!((forgatott.kozep.0 - doboz.kozep.0).abs() < 1e-9);
            assert!((forgatott.kozep.1 - doboz.kozep.1).abs() < 1e-9);
            assert!(y < 0.0, "a kép fölé lóg: {y}");
            let vissza = forgatott.hely(0.0, igazitas, kep);
            assert!((vissza.0 - 0.02).abs() < 1e-9 && (vissza.1 - 0.01).abs() < 1e-9);
        }
    }

    #[test]
    fn tdd725_a_talalat_az_elforgatott_doboz_es_a_sorrend() {
        let kep = (600.0, 400.0);
        let negyed = std::f64::consts::FRAC_PI_4;
        let sajat = Doboz::uj((0.1, 0.1), negyed, 0, (200.0, 40.0), kep);
        let (kx, ky) = sajat.kozep;
        let szomszed = Doboz::uj((0.6, 0.6), 0.0, 0, (100.0, 40.0), kep);
        let tobbi = [(3, szomszed)];
        let keres = |pont| talalat_keres(pont, Some((sajat, true)), &tobbi);
        assert_eq!(keres((kx + 60.0, ky + 60.0)), SAJAT);
        assert_eq!(keres((kx + 60.0, ky - 60.0)), URES, "a befoglaló sarka");
        assert_eq!(keres((370.0, 250.0)), 3);
        let perem = (kx - 23.0 / 2.0_f64.sqrt(), ky + 23.0 / 2.0_f64.sqrt());
        assert_eq!(keres(perem), SAV);
        assert_eq!(talalat_keres(perem, Some((sajat, false)), &tobbi), SAJAT);
    }
}
