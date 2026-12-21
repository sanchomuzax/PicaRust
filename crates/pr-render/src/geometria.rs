//! Hova kerül egy lépés után a bemenet egy pontja (PicasaPy `render/op_geometry.py` és
//! `render/chain_geometry.py`). A `crop64` téglalapja az eredeti képre vonatkozik, ezért a vágás
//! a lefutott lépések leképezésével számolja át. A színeffektek a képet nem mozdítják.

use crate::effektek::{_effekt_dropshadow as arnyek, _effekt_tilt as dontes};
use crate::lanc::Lepes;

/// Affin leképezés: `x' = m0*x + m1*y + m2`, `y' = m3*x + m4*y + m5`.
pub(crate) type Matrix = [f64; 6];
pub(crate) const AZONOSSAG: Matrix = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// Előbb a `belso`, utána a `kulso`.
pub(crate) fn szorzat(kulso: Matrix, belso: Matrix) -> Matrix {
    let [a, b, c, d, e, f] = kulso;
    let [g, h, i, j, k, l] = belso;
    [
        a * g + b * j,
        a * h + b * k,
        a * i + b * l + c,
        d * g + e * j,
        d * h + e * k,
        d * i + e * l + f,
    ]
}

pub(crate) fn eltolas(dx: f64, dy: f64) -> Matrix {
    [1.0, 0.0, dx, 0.0, 1.0, dy]
}

pub(crate) fn inverz([a, b, c, d, e, f]: Matrix) -> Option<Matrix> {
    let det = a * e - b * d;
    if det == 0.0 {
        return None;
    }
    let (ia, ib, id, ie) = (e / det, -b / det, -d / det, a / det);
    Some([ia, ib, -(ia * c + ib * f), id, ie, -(id * c + ie * f)])
}

fn szam(lepes: &Lepes, index: usize, alap: f64) -> f64 {
    lepes
        .parameterek
        .get(index)
        .and_then(|nyers| nyers.trim().parse::<f64>().ok())
        .filter(|ertek| ertek.is_finite())
        .unwrap_or(alap)
}

/// A sikeresen lefutott lépés leképezése a bemenete (`elotte`) és a kimenete (`utana`) méretéből.
pub(crate) fn lepes_matrixa(lepes: &Lepes, elotte: (u32, u32), utana: (u32, u32)) -> Matrix {
    match lepes.nev.as_str() {
        // körben azonos keret (a feliratsáv alul van): a fél szélességnövekmény az eltolás
        "border" | "museummatte" => {
            let keret = (f64::from(utana.0) - f64::from(elotte.0)) / 2.0;
            eltolas(keret, keret)
        }
        "dropshadow" => arnyek_eltolasa(
            szam(lepes, 0, 4.0),
            szam(lepes, 1, 90.0),
            szam(lepes, 2, 10.0),
        ),
        "polaroid" => polaroid(szam(lepes, 0, 5.0), elotte, utana),
        "cinemascope" if szam(lepes, 0, 1.0) != 0.0 => cinemascope(elotte),
        "tilt" => tilt(lepes, elotte),
        _ => AZONOSSAG,
    }
}

/// A lépés kimeneti mérete a PicasaPy `op_geometria` táblája szerint, a
/// képpontok renderelése nélkül. A keretvastagságok itt már az előnézeti
/// arányra vannak igazítva (a hívó `aranyos` lépése).
pub(crate) fn lepes_merete(lepes: &Lepes, elotte: (u32, u32)) -> (u32, u32) {
    let (w, h) = elotte;
    let vastagsag = |index: usize, alap: f64| {
        let ertek = szam(lepes, index, alap).trunc();
        if ertek <= 0.0 {
            0
        } else {
            ertek.min(f64::from(u32::MAX)) as u32
        }
    };
    match lepes.nev.as_str() {
        "border" => {
            let keret = vastagsag(0, 20.0).saturating_add(vastagsag(1, 5.0));
            let szazalek = szam(lepes, 5, 0.0).clamp(0.0, 100.0);
            let felirat_max = f64::from(h) / 6.0;
            let felirat = (f64::from(felirat_max as f32) * szazalek / 100.0)
                .trunc()
                .clamp(0.0, f64::from(u32::MAX)) as u32;
            (
                w.saturating_add(keret.saturating_mul(2)),
                h.saturating_add(keret.saturating_mul(2))
                    .saturating_add(felirat),
            )
        }
        "museummatte" => {
            let keret = vastagsag(0, 25.0).saturating_add(vastagsag(1, 40.0));
            (
                w.saturating_add(keret.saturating_mul(2)),
                h.saturating_add(keret.saturating_mul(2)),
            )
        }
        "dropshadow" => arnyek::dropshadow_margo(
            szam(lepes, 0, 4.0),
            szam(lepes, 1, 90.0),
            szam(lepes, 2, 10.0),
        )
        .map_or(elotte, |(_, _, (bal, fent, jobb, lent))| {
            (
                w.saturating_add(bal).saturating_add(jobb),
                h.saturating_add(fent).saturating_add(lent),
            )
        }),
        "polaroid" => {
            let szog = szam(lepes, 0, 5.0);
            let oldal = f64::from(w.min(h));
            let oldalt = (oldal * 0.0645).round_ties_even();
            let fent = (oldal * 0.0968).round_ties_even();
            let lent = (oldal * 0.258).round_ties_even();
            let (bal, fent_m, jobb, lent_m) = arnyek::dropshadow_margo(3.0, 90.0 - szog, 8.0)
                .map_or((0, 0, 0, 0), |(_, _, margok)| margok);
            let szel = oldal + 2.0 * oldalt + f64::from(bal) + f64::from(jobb);
            let mag = oldal + fent + lent + f64::from(fent_m) + f64::from(lent_m);
            let (sin, cos) = szog.to_radians().sin_cos();
            (
                (szel * cos.abs() + mag * sin.abs()).floor().max(0.0) as u32,
                (szel * sin.abs() + mag * cos.abs()).floor().max(0.0) as u32,
            )
        }
        "cinemascope" if szam(lepes, 0, 1.0) != 0.0 => {
            let vagott = (f64::from(w) / 1.7).round_ties_even().min(f64::from(h));
            if vagott <= 0.0 {
                return elotte;
            }
            let uj = (vagott * 0.95).round_ties_even().max(1.0);
            let sav = (vagott * 0.15).round_ties_even();
            (w, (uj + 2.0 * sav).max(0.0) as u32)
        }
        _ => elotte,
    }
}

fn arnyek_eltolasa(tavolsag: f64, szog: f64, blur: f64) -> Matrix {
    arnyek::dropshadow_margo(tavolsag, szog, blur).map_or(AZONOSSAG, |(_, _, margok)| {
        eltolas(f64::from(margok.0), f64::from(margok.1))
    })
}

/// Négyzetes középvágás, aszimmetrikus keret, vetett árnyék, majd forgatás.
fn polaroid(szog: f64, elotte: (u32, u32), utana: (u32, u32)) -> Matrix {
    let (w, h) = (f64::from(elotte.0), f64::from(elotte.1));
    let oldal = w.min(h);
    let kozepvagas = eltolas(-((w - oldal) / 2.0).floor(), -((h - oldal) / 2.0).floor());
    let oldalt = (oldal * 0.0645).round_ties_even();
    let fent = (oldal * 0.0968).round_ties_even();
    let lent = (oldal * 0.258).round_ties_even();
    let keret = szorzat(eltolas(oldalt, fent), kozepvagas);
    let arnyek_nelkul = (oldal + 2.0 * oldalt, oldal + fent + lent);
    let Ok((_, _, (bal, fent_m, jobb, lent_m))) = arnyek::dropshadow_margo(3.0, 90.0 - szog, 8.0)
    else {
        return keret;
    };
    let arnyekkal = szorzat(eltolas(f64::from(bal), f64::from(fent_m)), keret);
    let szel = arnyek_nelkul.0 + f64::from(bal) + f64::from(jobb);
    let mag = arnyek_nelkul.1 + f64::from(fent_m) + f64::from(lent_m);
    let kozepre = szorzat(eltolas(0.5 - szel / 2.0, 0.5 - mag / 2.0), arnyekkal);
    let (sin, cos) = szog.to_radians().sin_cos();
    let forgatva = szorzat([cos, -sin, 0.0, sin, cos, 0.0], kozepre);
    szorzat(
        eltolas(
            f64::from(utana.0) / 2.0 - 0.5,
            f64::from(utana.1) / 2.0 - 0.5,
        ),
        forgatva,
    )
}

/// Levágás 1,7:1 arányra, függőleges zsugorítás, majd fekete sáv alul és felül.
fn cinemascope(elotte: (u32, u32)) -> Matrix {
    let (w, h) = (f64::from(elotte.0), f64::from(elotte.1));
    let vagott = (w / 1.7).round_ties_even().min(h);
    if vagott <= 0.0 {
        return AZONOSSAG;
    }
    let felso = ((h - vagott) / 2.0).floor().max(0.0);
    let uj = (vagott * 0.95).round_ties_even().max(1.0);
    let zsugoritva = szorzat([1.0, 0.0, 0.0, 0.0, uj / vagott, 0.0], eltolas(0.0, -felso));
    szorzat(eltolas(0.0, (vagott * 0.15).round_ties_even()), zsugoritva)
}

/// A kiegyenesítés méretet nem változtat; a mátrixa cél -> forrás, képpontközepes koordinátában.
fn tilt(lepes: &Lepes, elotte: (u32, u32)) -> Matrix {
    let parameter = lepes
        .parameterek
        .first()
        .and_then(|nyers| crate::picasapy_float(nyers))
        .unwrap_or(0.0);
    let [m0, m1, m2, m3, m4, m5] =
        dontes::tilt_matrix(elotte.0, elotte.1, parameter.clamp(-1.0, 1.0) * 0.2);
    let cel_forras = [
        m0,
        m1,
        m2 + 0.5 * (m0 + m1) - 0.5,
        m3,
        m4,
        m5 + 0.5 * (m3 + m4) - 0.5,
    ];
    inverz(cel_forras).unwrap_or(AZONOSSAG)
}
