//! A képnéző szerkesztési modellje és műveletei (#546).

use crate::SzerkesztoAllapot;
use image::RgbImage;
use std::io;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone)]
struct Elozmeny {
    lanc: String,
    muvelet: String,
}

/// A megnyitott kép szerkesztési lánca és lépésenkénti előzménye.
#[derive(Default)]
pub(crate) struct Szerkeszto {
    kep_id: Option<usize>,
    lanc: String,
    visszavonas: Vec<Elozmeny>,
    ujra: Vec<Elozmeny>,
    eredeti: Option<Arc<RgbImage>>,
    deritofeny_elonezet: Option<f64>,
    deritofeny_csuszka: f64,
    verzio: u64,
}

impl Szerkeszto {
    /// Egy kép saját, már a `.picasa.ini`-ből betöltött láncával indul.
    pub(crate) fn betolt(kep_id: usize, lanc: String) -> Self {
        let mut szerkeszto = Self {
            kep_id: Some(kep_id),
            lanc,
            ..Self::default()
        };
        let mut prefix = String::new();
        for token in szerkeszto.lanc.split_inclusive(';') {
            if token.is_empty() {
                continue;
            }
            let kulcs = token.split_once('=').map_or(token, |(nev, _)| nev).trim();
            szerkeszto.visszavonas.push(Elozmeny {
                lanc: prefix.clone(),
                muvelet: muvelet_neve(kulcs),
            });
            prefix.push_str(token);
        }
        szerkeszto
    }

    /// Új kép nyitásakor azonnal üríti az előző képet, az új INI-lánc betöltéséig.
    pub(crate) fn betoltes_kezdese(&mut self, kep_id: usize) {
        self.kep_id = Some(kep_id);
        self.lanc.clear();
        self.visszavonas.clear();
        self.ujra.clear();
        self.eredeti = None;
        self.deritofeny_elonezet = None;
        self.deritofeny_csuszka = 0.0;
        self.verzio = self.verzio.wrapping_add(1);
    }

    pub(crate) fn uresre(&mut self) {
        self.kep_id = None;
        self.lanc.clear();
        self.visszavonas.clear();
        self.ujra.clear();
        self.eredeti = None;
        self.deritofeny_elonezet = None;
        self.deritofeny_csuszka = 0.0;
        self.verzio = self.verzio.wrapping_add(1);
    }

    /// A háttérszálon feldolgozott kép kerül a szerkesztési munkák alapjául.
    pub(crate) fn kep_betoltve(
        &mut self,
        kep_id: usize,
        lanc: String,
        eredeti: Arc<RgbImage>,
    ) -> bool {
        if self.kep_id != Some(kep_id) {
            return false;
        }
        let verzio = self.verzio;
        *self = Self::betolt(kep_id, lanc);
        self.eredeti = Some(eredeti);
        self.verzio = verzio.wrapping_add(1);
        true
    }

    pub(crate) fn kep_id(&self) -> Option<usize> {
        self.kep_id
    }

    pub(crate) fn lanc(&self) -> &str {
        &self.lanc
    }

    pub(crate) fn eredeti(&self) -> Option<Arc<RgbImage>> {
        self.eredeti.as_ref().map(Arc::clone)
    }

    pub(crate) fn verzio(&self) -> u64 {
        self.verzio
    }

    pub(crate) fn eredmeny_ervenyes(&self, kep_id: usize, verzio: u64) -> bool {
        self.kep_id == Some(kep_id) && self.verzio == verzio
    }

    pub(crate) fn feluleti_allapot(&self) -> SzerkesztoAllapot {
        let fill = self.deritofeny_elonezet.unwrap_or(self.deritofeny_csuszka);
        SzerkesztoAllapot {
            visszavonas: self.visszavonas_felirat().into(),
            ujra: self.ujra_felirat().into(),
            visszavonhato: self.visszavonhato(),
            ujranezheto: self.ujranezheto(),
            szerkesztheto: self.eredeti.is_some(),
            deritofeny: fill.clamp(0.0, 1.0) as f32,
        }
    }

    pub(crate) fn visszavonas_felirat(&self) -> String {
        self.visszavonas.last().map_or_else(
            || "Visszavonás".to_owned(),
            |elozmeny| format!("Visszavonás: {}", elozmeny.muvelet),
        )
    }

    pub(crate) fn ujra_felirat(&self) -> String {
        self.ujra.last().map_or_else(
            || "Újra".to_owned(),
            |elozmeny| format!("Újra: {}", elozmeny.muvelet),
        )
    }

    pub(crate) fn visszavonhato(&self) -> bool {
        !self.visszavonas.is_empty()
    }

    pub(crate) fn ujranezheto(&self) -> bool {
        !self.ujra.is_empty()
    }

    /// A három elkészült, egykattintásos javítást fűzi a Picasa-lánc végére.
    pub(crate) fn effekt_alkalmazasa(&mut self, nev: &str) -> bool {
        if !matches!(nev, "enhance" | "autolight" | "autocolor") {
            return false;
        }
        self.rogzit(format!("{nev}=1;"), muvelet_neve(nev));
        true
    }

    /// A csúszka mozgása csak a megjelenített előnézetet változtatja.
    pub(crate) fn deritofeny_elonezet(&mut self, ertek: f64) -> String {
        let ertek = normalizalt_fill(ertek);
        self.deritofeny_elonezet = ertek.parse().ok();
        self.deritofeny_csuszka = ertek.parse().unwrap_or(0.0);
        self.verzio = self.verzio.wrapping_add(1);
        fill_lanc(&self.lanc, ertek)
    }

    /// Egérfelengedéskor a csúszka értékét egy visszavonható lépésként rögzíti.
    pub(crate) fn deritofeny_veglegesitese(&mut self, ertek: f64) -> bool {
        let ertek = normalizalt_fill(ertek);
        self.deritofeny_csuszka = ertek.parse().unwrap_or(0.0);
        let uj_lanc = fill_lanc(&self.lanc, ertek);
        if uj_lanc == self.lanc {
            self.deritofeny_elonezet = None;
            return false;
        }
        self.rogzit(uj_lanc, "Derítőfény".to_owned());
        self.deritofeny_elonezet = None;
        true
    }

    pub(crate) fn visszavonas(&mut self) -> bool {
        let Some(elotte) = self.visszavonas.pop() else {
            return false;
        };
        self.ujra.push(Elozmeny {
            lanc: self.lanc.clone(),
            muvelet: elotte.muvelet,
        });
        self.lanc = elotte.lanc;
        self.deritofeny_elonezet = None;
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    pub(crate) fn ujra(&mut self) -> bool {
        let Some(utana) = self.ujra.pop() else {
            return false;
        };
        self.visszavonas.push(Elozmeny {
            lanc: self.lanc.clone(),
            muvelet: utana.muvelet.clone(),
        });
        self.lanc = utana.lanc;
        self.deritofeny_elonezet = None;
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    fn rogzit(&mut self, uj_lanc: String, muvelet: String) {
        self.visszavonas.push(Elozmeny {
            lanc: self.lanc.clone(),
            muvelet,
        });
        self.lanc = uj_lanc;
        self.ujra.clear();
        self.verzio = self.verzio.wrapping_add(1);
    }
}

fn muvelet_neve(kulcs: &str) -> String {
    match kulcs.to_ascii_lowercase().as_str() {
        "enhance" => "Jó napom van".to_owned(),
        "autolight" | "autocontrast" => "Automatikus kontraszt".to_owned(),
        "autocolor" => "Automatikus szín".to_owned(),
        "fill" => "Derítőfény".to_owned(),
        nev => nev.to_owned(),
    }
}

fn normalizalt_fill(ertek: f64) -> String {
    let ertek = if ertek.is_finite() {
        ertek.clamp(0.0, 1.0)
    } else {
        0.0
    };
    ertek.to_string()
}

fn fill_lanc(lanc: &str, ertek: String) -> String {
    let csere = format!("fill=1,{ertek};");
    let mut reszek: Vec<&str> = lanc.split_inclusive(';').collect();
    if let Some(index) = reszek.iter().rposition(|resz| {
        resz.split_once('=')
            .is_some_and(|(nev, _)| nev.trim().eq_ignore_ascii_case("fill"))
    }) {
        reszek[index] = &csere;
        reszek.concat()
    } else {
        format!("{lanc}{csere}")
    }
}

/// A teljes `pr-render` láncot az eredeti képre alkalmazza.
pub(crate) fn render(kep: &RgbImage, lanc: &str) -> Result<RgbImage, String> {
    pr_render::alkalmaz(lanc, kep).map_err(|hiba| hiba.to_string())
}

/// A tárolt lánc kiolvasása. A hiányzó ini vagy filters kulcs üres láncot jelent.
pub(crate) fn filters_olvasasa(ini: &Path, szakasz: &str) -> io::Result<String> {
    let bajtok = match std::fs::read(ini) {
        Ok(bajtok) => bajtok,
        Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        Err(hiba) => return Err(hiba),
    };
    let dokumentum = pr_ini::IniDocument::parse(&bajtok)
        .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))?;
    Ok(dokumentum
        .section(szakasz)
        .and_then(|szakasz| szakasz.get("filters"))
        .unwrap_or("")
        .to_owned())
}

/// A `.picasa.ini`-t a közös, mentést készítő író frissíti.
pub(crate) fn filters_mentese(ini: &Path, szakasz: &str, lanc: &str) -> io::Result<()> {
    if lanc.is_empty() && !ini.is_file() {
        return Ok(());
    }
    pr_ini::iras::dokumentum_frissit(ini, true, |dokumentum| {
        if lanc.is_empty() {
            dokumentum.kulcs_torolve(szakasz, "filters")
        } else {
            dokumentum.ertek_beallitva(szakasz, "filters", lanc)
        }
    })?;
    Ok(())
}

#[cfg(test)]
#[path = "szerkeszto_tesztek.rs"]
mod tesztek;
