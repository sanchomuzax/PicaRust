//! A vörösszem-automatika háttérszámítása (#598): a felismerési kép a
//! redeye lépés előtti lánc képe, a találatszám is azon fut. Modell nélkül
//! teljes képes tartalék, működő modell arc nélkül üres körlista.

use crate::szerkeszto::Elonezet;
use std::path::PathBuf;

/// Normált szemkör a felismerési képen: x/szélesség, y/magasság,
/// sugár/min(szélesség, magasság).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SzemkorNorm {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) sugar: f64,
}

/// A vörösszem-automatika háttérszálról érkező eredménye (#598).
#[derive(Clone, Debug)]
pub(crate) struct VorosszemAutoEredmeny {
    pub(crate) talalt: i32,
    /// `None`: nincs modell, teljes képes tartalék. `Some(vec![])`: van
    /// modell, de nincs arc, a kép változatlan. `Some(korok)`: szemkörök.
    pub(crate) korok: Option<Vec<SzemkorNorm>>,
    pub(crate) felismeresi_meret: (u32, u32),
    pub(crate) megjelenesi_meret: (u32, u32),
    /// Felismerési képpont -> megjelenítési képpont.
    pub(crate) szem_megjelenes: [f64; 6],
}

/// Egy elindított vörösszem-keresés azonosítója és bemenete.
#[derive(Clone, Debug)]
pub(crate) struct VorosszemKeres {
    pub(crate) sorszam: u64,
    pub(crate) lanc: String,
    pub(crate) crop: Option<String>,
}

pub(crate) struct VorosszemMunka {
    pub(crate) id: usize,
    pub(crate) foto: PathBuf,
    pub(crate) keres: VorosszemKeres,
    pub(crate) eredeti: Elonezet,
}

/// A modell alapértelmezett helye a program mellett, mint a beállításokban.
pub(crate) fn alapertelmezett_modell() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|mappa| mappa.join("yunet.onnx")))
        .unwrap_or_else(|| PathBuf::from("yunet.onnx"))
}

/// A vörösszem-keresés számítása a háttérszálon: a felismerési kép a redeye
/// lépés előtti lánc képe, a találatszám is azon fut. Modell nélkül teljes
/// képes tartalék, működő modell arc nélkül üres körlista.
pub(crate) fn vorosszem_szamitas(
    munka: &VorosszemMunka,
    detektor: Option<&mut pr_faces::arc::Detektor>,
) -> VorosszemAutoEredmeny {
    #[cfg(test)]
    assert!(
        !munka
            .keres
            .lanc
            .contains(crate::szerkeszto_tar::TESZT_OSSZEOMLAS),
        "próbához kért összeomlás"
    );
    let lepesek =
        pr_render::vagas::tenyleges_lepesek(&munka.keres.lanc, munka.keres.crop.as_deref());
    let helyzet =
        pr_render::vagas::vorosszem_helyzet(&lepesek, &munka.eredeti.kep, munka.eredeti.arany);
    let pixel_korok: Option<Vec<(f64, f64, f64)>> = match detektor {
        None => None,
        Some(detektor) => Some(
            detektor
                .szemkorok(&helyzet.felismeresi_kep)
                .unwrap_or_default()
                .iter()
                .map(|kor| (f64::from(kor.x), f64::from(kor.y), f64::from(kor.sugar)))
                .collect(),
        ),
    };
    let talalt =
        pr_render::vagas::foltok_szama(&helyzet.felismeresi_kep, pixel_korok.as_deref()) as i32;
    let (szel, mag) = helyzet.felismeresi_meret;
    let korok = pixel_korok.map(|korok| {
        korok
            .iter()
            .map(|(x, y, sugar)| SzemkorNorm {
                x: x / f64::from(szel.max(1)),
                y: y / f64::from(mag.max(1)),
                sugar: sugar / f64::from(szel.min(mag).max(1)),
            })
            .collect()
    });
    VorosszemAutoEredmeny {
        talalt,
        korok,
        felismeresi_meret: helyzet.felismeresi_meret,
        megjelenesi_meret: helyzet.megjelenesi_meret,
        szem_megjelenes: helyzet.szem_megjelenes,
    }
}

/// Az összeomlott keresés eredménye: nincs találat, a kép változatlan. A PicasaPy vörösszem-szála
/// a kivétel után ugyanígy nulla találatot és üres körlistát ad (`edit_controller_redeye_mixin.py`).
pub(crate) fn talalat_nelkul(munka: &VorosszemMunka) -> VorosszemAutoEredmeny {
    let meret = munka.eredeti.kep.dimensions();
    VorosszemAutoEredmeny {
        talalt: 0,
        korok: Some(Vec::new()),
        felismeresi_meret: meret,
        megjelenesi_meret: meret,
        szem_megjelenes: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    }
}
