//! A szerkesztő előnézeti képe, aránya és eredeti mérete.

use image::{ImageDecoder, RgbImage};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A néző kicsinyített forrásképe és a teljes képhez mért aránya.
#[derive(Clone)]
pub(crate) struct Elonezet {
    pub(crate) kep: Arc<RgbImage>,
    pub(crate) arany: f64,
    pub(crate) forras_meret: (u32, u32),
    /// A fotó útja, ha fájlból jött: a hisztogram görbéje forrása innen
    /// dekódolódik legfeljebb 2560 képpontos méretre, az ablak méretétől függetlenül (#716).
    pub(crate) foto: Option<PathBuf>,
}

impl Elonezet {
    /// A betöltő szálon hívandó: a teljes méretet a fájlból olvassa.
    pub(crate) fn uj(kep: RgbImage, foto: &Path) -> Self {
        let arany = crate::effekt_csempek::elonezeti_arany(&kep, foto);
        let forras_meret = tajolt_forras_meret(foto).unwrap_or_else(|| kep.dimensions());
        Self {
            kep: Arc::new(kep),
            arany,
            forras_meret,
            foto: Some(foto.to_owned()),
        }
    }

    pub(crate) fn kepernyo_meret(&self, max_szel: u32, max_mag: u32) -> (u32, u32) {
        let (szelesseg, magassag) = self.kep.dimensions();
        if szelesseg == 0 || magassag == 0 || max_szel == 0 || max_mag == 0 {
            return (szelesseg, magassag);
        }
        let arany = (f64::from(max_szel) / f64::from(szelesseg))
            .min(f64::from(max_mag) / f64::from(magassag))
            .min(1.0);
        (
            (f64::from(szelesseg) * arany).round().max(1.0) as u32,
            (f64::from(magassag) * arany).round().max(1.0) as u32,
        )
    }

    pub(crate) fn kepernyo_mereture(&self, max_szel: u32, max_mag: u32) -> Self {
        let (szelesseg, magassag) = self.kepernyo_meret(max_szel, max_mag);
        if (szelesseg, magassag) == self.kep.dimensions() {
            return self.clone();
        }
        let arany = (f64::from(szelesseg) / f64::from(self.kep.width()))
            .min(f64::from(magassag) / f64::from(self.kep.height()));
        let kep = pr_render::kepernyo_meret::kicsinyit_triangle(&self.kep, szelesseg, magassag);
        Self {
            kep: Arc::new(kep),
            arany: self.arany * arany,
            forras_meret: self.forras_meret,
            foto: self.foto.clone(),
        }
    }
}

fn tajolt_forras_meret(foto: &Path) -> Option<(u32, u32)> {
    let olvaso = image::ImageReader::open(foto)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut dekoder = olvaso.into_decoder().ok()?;
    let (szel, mag) = dekoder.dimensions();
    let tajolas = dekoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    if matches!(
        tajolas,
        image::metadata::Orientation::Rotate90
            | image::metadata::Orientation::Rotate90FlipH
            | image::metadata::Orientation::Rotate270
            | image::metadata::Orientation::Rotate270FlipH
    ) {
        Some((mag, szel))
    } else {
        Some((szel, mag))
    }
}

impl From<Arc<RgbImage>> for Elonezet {
    /// Kicsinyítés nélküli kép: az arány 1.
    fn from(kep: Arc<RgbImage>) -> Self {
        let forras_meret = kep.dimensions();
        Self {
            kep,
            arany: 1.0,
            forras_meret,
            foto: None,
        }
    }
}

impl super::Szerkeszto {
    /// A külön érkező görbe a nyitott kép egy már kirajzolt verziójáé lehet; a görbék növekvő
    /// verzióval jönnek, így húzás közben a doboz a képet követi. Más kép görbéjét a betöltés
    /// verziója zárja ki: a rácssorszám mappaváltozáskor a futó számolás alatt is módosulhat,
    /// ezért itt sem számít, ahogy a képnél (#716).
    pub(crate) fn gorbe_ervenyes(&self, _kep_id: usize, verzio: u64) -> bool {
        self.kep_id.is_some() && verzio > self.betoltes_verzio && verzio <= self.kirajzolt_verzio
    }
}
