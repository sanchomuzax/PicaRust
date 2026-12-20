//! A `.picasa.ini` `crop=` kulcsa és a lánc `crop64` lépései (#549).
//!
//! A `crop64` a láncban szerkesztési előzmény, ezért a [`crate::alkalmaz`] átugorja; a tényleges
//! vágást a kép `crop=` kulcsa adja (PicasaPy `render/chain_crop.py` és `render/chain.py`).

use image::RgbImage;

use crate::geometria::{eltolas, inverz, lepes_matrixa, lepes_merete, szorzat, AZONOSSAG};
use crate::lanc::Lepes;

const VAGAS: &str = "crop64";
const VOROSSZEM: &str = "redeye";

/// Affin leképezés: `x' = m0*x + m1*y + m2`, `y' = m3*x + m4*y + m5`.
pub type Matrix = [f64; 6];

pub use crate::redeye::{foltok_szama, Szemkor};

/// A lánc tényleges lépései a kép `crop=` kulcsához igazítva (PicasaPy `normalize_crop_ops`):
/// kulcs nélkül minden `crop64` kimarad, érvényes kulcsnál az utolsó `crop64` a kulcs értékét
/// kapja, hibás kulcsnál a lánc marad. A láncot az ép előtagig olvassa ([`crate::lanc`]).
pub fn tenyleges_lepesek(lanc: &str, crop: Option<&str>) -> Vec<Lepes> {
    let lepesek = crate::lanc::ertelmez(lanc).lepesek;
    let Some(crop) = crop else {
        return lepesek.into_iter().filter(|l| l.nev != VAGAS).collect();
    };
    let utolso = lepesek.iter().rposition(|l| l.nev == VAGAS);
    if rect64(crop).is_none() {
        return lepesek;
    }
    lepesek
        .into_iter()
        .enumerate()
        .map(|(sorszam, lepes)| {
            if Some(sorszam) == utolso {
                Lepes {
                    parameterek: vec![crop.to_owned()],
                    ..lepes
                }
            } else {
                lepes
            }
        })
        .collect()
}

/// A lépéseket futtatja, mint a [`crate::alkalmaz`], de az utolsó `crop64` vág is: a téglalap az
/// eredeti képre vonatkozik, és a lefutott lépések leképezésével számolódik át. Az `arany` a `kep`
/// és a teljes felbontású fotó aránya: a képpontban megadott keretvastagságok ezzel kicsinyülnek.
pub fn alkalmaz_vagassal(lepesek: &[Lepes], kep: &RgbImage, arany: f64) -> RgbImage {
    let hatalyos = lepesek.iter().rposition(|l| l.nev == VAGAS);
    let mut futas = Futas::uj(kep);
    futas.fut(lepesek, 0, hatalyos, arany);
    futas.kep
}

/// A vörösszem-keresés helyzete egy láncban (PicasaPy
/// `edit/session_regions.py` és `app/edit_preview_redeye.py`).
pub struct VorosszemHelyzet {
    /// A redeye lépés előtti lánc képe: ezen fut a szemkeresés és a
    /// találatszám. Mentett redeye nélkül ez a teljes lánc képe, mert az
    /// új réteg a lánc végére kerül.
    pub felismeresi_kep: RgbImage,
    /// A felismerési kép mérete: a szemkörök és kézi régiók koordinátái
    /// erre vonatkoznak normált alakban.
    pub felismeresi_meret: (u32, u32),
    /// A redeye utáni lépésekkel együtt számolt megjelenítési méret.
    pub megjelenesi_meret: (u32, u32),
    /// Felismerési képpont -> megjelenítési képpont leképezés a keretek
    /// vetítéséhez.
    pub szem_megjelenes: Matrix,
}

/// A láncot a [`tenyleges_lepesek`] kimenetéből a redeye lépésnél kettévágja:
/// a felismerési képet rendereli, a redeye utáni lépésekből pedig csak a
/// geometriát számolja (PicasaPy `_post_ops_geometry`), színeffekt nélkül.
pub fn vorosszem_helyzet(lepesek: &[Lepes], kep: &RgbImage, arany: f64) -> VorosszemHelyzet {
    let hatalyos = lepesek.iter().rposition(|l| l.nev == VAGAS);
    let vagas_pont = lepesek
        .iter()
        .position(|l| l.nev == VOROSSZEM)
        .unwrap_or(lepesek.len());
    let mut futas = Futas::uj(kep);
    futas.fut(&lepesek[..vagas_pont], 0, hatalyos, arany);
    let felismeresi_meret = futas.kep.dimensions();
    let kezdo_matrix = futas.eredeti_matrix;
    let mut eredeti_matrix = kezdo_matrix;
    let mut meret = felismeresi_meret;
    let uto_kezdet = (vagas_pont + 1).min(lepesek.len());
    for (sorszam, lepes) in lepesek.iter().enumerate().skip(uto_kezdet) {
        if lepes.nev == VAGAS {
            if Some(sorszam) == hatalyos {
                if let Some(rect) = lepes.parameterek.first().and_then(|nyers| rect64(nyers)) {
                    let (uj_meret, lepes_matrix) =
                        vagas_geometria(rect, kep.dimensions(), eredeti_matrix, meret);
                    meret = uj_meret;
                    eredeti_matrix = szorzat(lepes_matrix, eredeti_matrix);
                }
            }
            continue;
        }
        let lepes = aranyos(lepes, arany);
        let uj_meret = lepes_merete(&lepes, meret);
        eredeti_matrix = szorzat(lepes_matrixa(&lepes, meret, uj_meret), eredeti_matrix);
        meret = uj_meret;
    }
    let szem_megjelenes = inverz(kezdo_matrix)
        .map(|inverz| szorzat(eredeti_matrix, inverz))
        .unwrap_or(AZONOSSAG);
    VorosszemHelyzet {
        felismeresi_kep: futas.kep,
        felismeresi_meret,
        megjelenesi_meret: meret,
        szem_megjelenes,
    }
}

/// A redeye utáni hatályos vágás geometriája: a téglalap az eredeti képre
/// vonatkozik, két átellenes sarka az addigi leképezéssel számolódik át,
/// kerekítve és a jelenlegi méretre vágva (PicasaPy `_post_ops_geometry`).
fn vagas_geometria(
    rect: [f64; 4],
    eredeti: (u32, u32),
    eredeti_matrix: Matrix,
    meret: (u32, u32),
) -> ((u32, u32), Matrix) {
    let [a, b, c, d, e, f] = eredeti_matrix;
    let sarok = |x: f64, y: f64| (a * x + b * y + c, d * x + e * y + f);
    let egyik = sarok(
        rect[0] * f64::from(eredeti.0),
        rect[1] * f64::from(eredeti.1),
    );
    let masik = sarok(
        rect[2] * f64::from(eredeti.0),
        rect[3] * f64::from(eredeti.1),
    );
    let hatar =
        |ertek: f64, meret: u32| ertek.round_ties_even().clamp(0.0, f64::from(meret)) as u32;
    let bal = hatar(egyik.0.min(masik.0), meret.0);
    let jobb = hatar(egyik.0.max(masik.0), meret.0);
    let fent = hatar(egyik.1.min(masik.1), meret.1);
    let lent = hatar(egyik.1.max(masik.1), meret.1);
    (
        (
            (jobb.saturating_sub(bal)).max(1),
            (lent.saturating_sub(fent)).max(1),
        ),
        eltolas(-f64::from(bal), -f64::from(fent)),
    )
}

struct Futas {
    kep: RgbImage,
    eredeti: (u32, u32),
    /// Eredeti -> jelenlegi kép, a vágás előtti állapotban a vágás
    /// téglalapjának átszámításához.
    matrix: Matrix,
    /// Eredeti -> jelenlegi kép a vágás után is, a PicasaPy
    /// `LancHelyzet.eredeti_matrix` szerint.
    eredeti_matrix: Matrix,
    szemcsek: usize,
    alpha: u8,
    /// A kiegyenesítések előtti kép és az egymás utáni kiegyenesítések: ha közvetlenül utánuk
    /// vágunk, a Picasa a forrásablakot vágja ki, és azt dönti újra.
    dontes: Option<(RgbImage, Vec<Lepes>)>,
}

impl Futas {
    fn uj(kep: &RgbImage) -> Self {
        Futas {
            kep: kep.clone(),
            eredeti: kep.dimensions(),
            matrix: AZONOSSAG,
            eredeti_matrix: AZONOSSAG,
            szemcsek: 0,
            alpha: 255,
            dontes: None,
        }
    }

    /// Lépések futtatása; a `kezdo_sorszam` a teljes láncbeli hely, hogy a
    /// hatályos vágás akkor is a helyén fusson, ha csak előtagot futtatunk.
    fn fut(
        &mut self,
        lepesek: &[Lepes],
        kezdo_sorszam: usize,
        hatalyos: Option<usize>,
        arany: f64,
    ) {
        for (sorszam, lepes) in lepesek.iter().enumerate() {
            let sorszam = kezdo_sorszam + sorszam;
            if lepes.nev != VAGAS {
                self.lep(&aranyos(lepes, arany));
            } else if Some(sorszam) == hatalyos {
                if let Some(rect) = lepes.parameterek.first().and_then(|nyers| rect64(nyers)) {
                    self.vag(rect);
                }
            }
        }
    }

    /// Egy effektlépés; a hibás vagy ismeretlen lépés kimarad, mint a [`crate::alkalmaz`]-ban.
    fn lep(&mut self, lepes: &Lepes) {
        // A retusfolt koordinátái az eredeti képre vonatkoznak: vágás vagy
        // kiegyenesítés után a jelenlegi képre kell átszámítani őket (#596).
        let atkepezett;
        let lepes = if lepes.nev == "retouch" && self.matrix != AZONOSSAG {
            atkepezett = retouch_atkepezve(lepes, self.eredeti, self.kep.dimensions(), self.matrix);
            &atkepezett
        } else {
            lepes
        };
        let Ok(uj) = crate::alkalmaz_lepest(&self.kep, lepes, self.szemcsek, self.alpha) else {
            return;
        };
        let elotte = self.kep.dimensions();
        if lepes.nev == "tilt" {
            if self.dontes.is_none() && self.matrix == AZONOSSAG && elotte == self.eredeti {
                self.dontes = Some((self.kep.clone(), Vec::new()));
            }
            if let Some((_, dontesek)) = &mut self.dontes {
                dontesek.push(lepes.clone());
            }
        } else {
            self.dontes = None;
        }
        let lepes_matrix = lepes_matrixa(lepes, elotte, uj.dimensions());
        self.matrix = szorzat(lepes_matrix, self.matrix);
        self.eredeti_matrix = szorzat(lepes_matrix, self.eredeti_matrix);
        self.kep = uj;
        self.alpha = crate::alpha_utan_munkas(&lepes.nev, &lepes.parameterek, self.alpha);
        if crate::szemcse_lepes(&lepes.nev) {
            self.szemcsek += 1;
        }
    }

    /// A vágás; az üres téglalap kimarad.
    fn vag(&mut self, rect: [f64; 4]) {
        let Some((forras, dontesek)) = self.dontes.take() else {
            if let Some((vagott, x0, y0)) = kivag(&self.kep, rect, self.matrix, self.eredeti) {
                self.kep = vagott;
                let eltolas_matrix = [1.0, 0.0, -f64::from(x0), 0.0, 1.0, -f64::from(y0)];
                self.matrix = szorzat(eltolas_matrix, self.matrix);
                self.eredeti_matrix = szorzat(eltolas_matrix, self.eredeti_matrix);
            }
            return;
        };
        if let Some((vagott, x0, y0)) = kivag(&forras, rect, AZONOSSAG, self.eredeti) {
            // a leképezés újraépül: eredeti -> vágott forrás -> újra döntött kép
            self.matrix = [1.0, 0.0, -f64::from(x0), 0.0, 1.0, -f64::from(y0)];
            self.kep = vagott;
            for lepes in &dontesek {
                let elotte = self.kep.dimensions();
                if let Ok(uj) = crate::alkalmaz_lepest(&self.kep, lepes, self.szemcsek, self.alpha)
                {
                    self.matrix =
                        szorzat(lepes_matrixa(lepes, elotte, uj.dimensions()), self.matrix);
                    self.kep = uj;
                }
            }
            self.eredeti_matrix = self.matrix;
        }
    }
}

/// Az eredeti képre vonatkozó téglalap a `matrix` szerint a jelenlegi képből kivágva; a két
/// átellenes sarok átszámítása és a kerekítés a PicasaPy `_apply_crop_op_lekepezve` szerint.
fn kivag(
    kep: &RgbImage,
    rect: [f64; 4],
    matrix: Matrix,
    eredeti: (u32, u32),
) -> Option<(RgbImage, u32, u32)> {
    let [a, b, c, d, e, f] = matrix;
    let [bal, fent, jobb, lent] = rect;
    let (w, h) = (f64::from(eredeti.0), f64::from(eredeti.1));
    let sarok = |x: f64, y: f64| (a * x + b * y + c, d * x + e * y + f);
    let egyik = sarok(bal * w, fent * h);
    let masik = sarok(jobb * w, lent * h);
    let hatar =
        |ertek: f64, meret: u32| ertek.round_ties_even().clamp(0.0, f64::from(meret)) as u32;
    let x0 = hatar(egyik.0.min(masik.0), kep.width());
    let x1 = hatar(egyik.0.max(masik.0), kep.width());
    let y0 = hatar(egyik.1.min(masik.1), kep.height());
    let y1 = hatar(egyik.1.max(masik.1), kep.height());
    (x1 > x0 && y1 > y0).then(|| {
        (
            image::imageops::crop_imm(kep, x0, y0, x1 - x0, y1 - y0).to_image(),
            x0,
            y0,
        )
    })
}

/// A retusfolt eredeti képre mért mezőit a jelenlegi képre számítja át a
/// lefutott lépések mátrixával; a hibás folt változatlan marad, azt az effekt
/// úgyis kihagyja.
fn retouch_atkepezve(
    lepes: &Lepes,
    eredeti: (u32, u32),
    jelenlegi: (u32, u32),
    matrix: Matrix,
) -> Lepes {
    let [a, b, c, d, e, f] = matrix;
    let (ew, eh) = (f64::from(eredeti.0), f64::from(eredeti.1));
    let (jw, jh) = (f64::from(jelenlegi.0), f64::from(jelenlegi.1));
    let skala = (a * e - b * d).abs().sqrt();
    let kodol = |ertek: f64| -> String {
        let mezo = (ertek.clamp(0.0, 1.0) * 65536.0).round().min(65535.0) as u32;
        format!("{mezo:04x}")
    };
    let parameterek = lepes
        .parameterek
        .iter()
        .map(|nyers| {
            let nyers = nyers.trim();
            if nyers.len() != 20 || !nyers.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
                return nyers.to_owned();
            }
            let mezo = |index: usize| -> f64 {
                u32::from_str_radix(&nyers[index * 4..index * 4 + 4], 16)
                    .map_or(0.0, |ertek| f64::from(ertek) / 65536.0)
            };
            let pont = |nx: f64, ny: f64| -> (f64, f64) {
                let (x, y) = (nx * ew, ny * eh);
                ((a * x + b * y + c) / jw, (d * x + e * y + f) / jh)
            };
            let cel = pont(mezo(0), mezo(1));
            let forras = pont(mezo(2), mezo(3));
            let sugar = mezo(4) * ew.min(eh) * skala / jw.min(jh);
            format!(
                "{}{}{}{}{}",
                kodol(cel.0),
                kodol(cel.1),
                kodol(forras.0),
                kodol(forras.1),
                kodol(sugar)
            )
        })
        .collect();
    Lepes {
        nev: lepes.nev.clone(),
        parameterek,
    }
}

/// `rect64(<hex>)` vagy `<hex>`: bal, felső, jobb és alsó határ a [0, 1) tartományban.
fn rect64(nyers: &str) -> Option<[f64; 4]> {
    let nyers = nyers.trim();
    let belso = nyers
        .strip_prefix("rect64(")
        .and_then(|belso| belso.strip_suffix(')'))
        .unwrap_or(nyers);
    if belso.len() > 16 || !belso.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
        return None;
    }
    let ertek = u64::from_str_radix(belso, 16).ok()?;
    Some([48, 32, 16, 0].map(|eltolas| ((ertek >> eltolas) & 0xffff) as f64 / 65536.0))
}

/// A keretvastagságok a kép és a teljes felbontás arányában (PicasaPy `elonezeti_arany`).
fn aranyos(lepes: &Lepes, arany: f64) -> Lepes {
    let (alapok, arany, egeszre) = match lepes.nev.as_str() {
        // a Border előbb csonkolja az értéket, és float32 aránnyal szoroz
        "border" => ([20.0, 5.0], f64::from(arany as f32), true),
        "museummatte" => ([25.0, 40.0], arany, false),
        _ => return lepes.clone(),
    };
    if !(arany > 0.0 && arany < 1.0) {
        return lepes.clone();
    }
    let skalaz = |ertek: f64| {
        let ertek = if egeszre { ertek.trunc() } else { ertek };
        format!("{}", (ertek * arany).trunc().max(0.0))
    };
    let vastagsagok = alapok.iter().enumerate().map(|(sorszam, &alap)| {
        lepes.parameterek.get(sorszam).map_or_else(
            || skalaz(alap),
            |nyers| {
                crate::picasapy_float(nyers)
                    .filter(|ertek| ertek.is_finite())
                    .map_or_else(|| nyers.clone(), skalaz)
            },
        )
    });
    Lepes {
        nev: lepes.nev.clone(),
        parameterek: vastagsagok
            .chain(lepes.parameterek.iter().skip(alapok.len()).cloned())
            .collect(),
    }
}

#[cfg(test)]
#[path = "vagas_tesztek.rs"]
mod tesztek;
