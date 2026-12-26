//! A képnéző szerkesztési modellje és műveletei (#546).

use crate::SzerkesztoAllapot;
use image::RgbImage;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Az új előnézet érkezésekor is nyitva maradó eszközök.
const NYITVA_MARADO: [&str; 5] = ["crop", "tilt", "retouch", "redeye", "text"];
const INI_NEVEK: [&str; 2] = [".picasa.ini", "Picasa.ini"];

#[path = "szerkeszto_elonezet.rs"]
mod elonezet;
pub(crate) use elonezet::Elonezet;

#[path = "szerkeszto_param.rs"]
mod param;
use param::EffektPiszkozat;

#[derive(Clone)]
struct Elozmeny {
    lanc: String,
    muvelet: String,
}

/// A megnyitott kép szerkesztési lánca és lépésenkénti előzménye.
#[derive(Default)]
pub(crate) struct Szerkeszto {
    kep_id: Option<usize>,
    foto_ut: Option<PathBuf>,
    lanc: String,
    visszavonas: Vec<Elozmeny>,
    ujra: Vec<Elozmeny>,
    eredeti: Option<Elonezet>,
    crop: Option<String>,
    crop_nyitaskor: Option<String>,
    crop64_nyitaskor: Vec<String>,
    aktiv_eszkoz: String,
    forras_meret: (u32, u32),
    deritofeny_elonezet: Option<f64>,
    deritofeny_csuszka: f64,
    deritofeny_megszakitas_elotti: Option<f64>,
    deritofeny_latogatas_alap: Option<String>,
    effekt_piszkozat: Option<EffektPiszkozat>,
    retouch_piszkozat: retouch::RetouchPiszkozat,
    // None: a csúszka érintetlen (középen áll, az ecset a negyede); a
    // megérintett csúszka nulla állása is valódi érték, nem jelölő (#596).
    retouch_csuszka: Option<f64>,
    retouch_ecset: Option<f64>,
    vorosszem: vorosszem::VorosszemPuffer,
    finom_latogatas: Option<finomhangolas::FinomLatogatas>,
    finom_csuszkak: finomhangolas::FinomErtekek,
    finom_megszakitas_elotti: Option<finomhangolas::FinomErtekek>,
    /// A pipetta mintakérésének generációja: minden lánc-művelet és minden új kérés lépteti.
    minta_generacio: u64,
    /// A vágási javaslatok háttérkérésének sorszáma: csak a legutóbbi kérés válasza érvényes.
    javaslat_sorszam: u64,
    verzio: u64,
    betoltes_verzio: u64,
    kirajzolt_verzio: u64,
}

impl Szerkeszto {
    /// Egy kép saját, már a `.picasa.ini`-ből betöltött láncával indul.
    pub(crate) fn betolt(kep_id: usize, lanc: String) -> Self {
        let crop64_nyitaskor = crop64_lancbol(&lanc);
        let mut szerkeszto = Self {
            deritofeny_csuszka: 0.0,
            kep_id: Some(kep_id),
            lanc,
            crop64_nyitaskor,
            forras_meret: (1, 1),
            ..Self::default()
        };
        let mut prefix = String::new();
        for token in szerkeszto.lanc.split_inclusive(';') {
            let tartalom = token.strip_suffix(';').unwrap_or(token);
            if !tartalom.trim().is_empty() {
                let kulcs = tartalom
                    .split_once('=')
                    .map_or(tartalom, |(nev, _)| nev)
                    .trim();
                szerkeszto.visszavonas.push(Elozmeny {
                    lanc: prefix.clone(),
                    muvelet: muvelet_neve(kulcs),
                });
            }
            prefix.push_str(token);
        }
        szerkeszto
    }

    /// Új kép nyitásakor azonnal üríti az előző képet, az új INI-lánc betöltéséig.
    pub(crate) fn betoltes_kezdese(&mut self, kep_id: usize) {
        self.kep_id = Some(kep_id);
        self.foto_ut = None;
        self.lanc.clear();
        self.visszavonas.clear();
        self.ujra.clear();
        self.eredeti = None;
        self.crop = None;
        self.crop_nyitaskor = None;
        self.crop64_nyitaskor.clear();
        self.deritofeny_elonezet = None;
        self.deritofeny_csuszka = 0.0;
        self.deritofeny_megszakitas_elotti = None;
        self.deritofeny_latogatas_alap = None;
        self.effekt_piszkozat = None;
        self.retouch_piszkozat = retouch::RetouchPiszkozat::default();
        self.vorosszem_puffer_torlese();
        self.finom_latogatas_lezar();
        if !NYITVA_MARADO.contains(&self.aktiv_eszkoz.as_str()) {
            self.aktiv_eszkoz.clear();
        }
        self.forras_meret = (1, 1);
        self.javaslat_sorszam = self.javaslat_sorszam.wrapping_add(1);
        self.verzio = self.verzio.wrapping_add(1);
        self.betoltes_verzio = self.verzio;
        self.kirajzolt_verzio = self.verzio;
    }

    pub(crate) fn uresre(&mut self) {
        self.kep_id = None;
        self.foto_ut = None;
        self.lanc.clear();
        self.visszavonas.clear();
        self.ujra.clear();
        self.eredeti = None;
        self.crop = None;
        self.crop_nyitaskor = None;
        self.crop64_nyitaskor.clear();
        self.deritofeny_elonezet = None;
        self.deritofeny_csuszka = 0.0;
        self.deritofeny_megszakitas_elotti = None;
        self.deritofeny_latogatas_alap = None;
        self.effekt_piszkozat = None;
        self.retouch_piszkozat = retouch::RetouchPiszkozat::default();
        self.vorosszem_puffer_torlese();
        self.finom_latogatas_lezar();
        self.aktiv_eszkoz.clear();
        self.forras_meret = (1, 1);
        self.javaslat_sorszam = self.javaslat_sorszam.wrapping_add(1);
        self.verzio = self.verzio.wrapping_add(1);
        self.betoltes_verzio = self.verzio;
        self.kirajzolt_verzio = self.verzio;
    }

    /// A háttérszálon feldolgozott kép kerül a szerkesztési munkák alapjául.
    #[cfg(test)]
    pub(crate) fn kep_betoltve(
        &mut self,
        kep_id: usize,
        lanc: String,
        eredeti: Arc<RgbImage>,
    ) -> bool {
        self.kep_betoltve_vagassal(kep_id, lanc, None, None, eredeti)
    }

    pub(crate) fn kep_betoltve_vagassal(
        &mut self,
        kep_id: usize,
        lanc: String,
        crop: Option<String>,
        foto_ut: Option<PathBuf>,
        eredeti: impl Into<Elonezet>,
    ) -> bool {
        if self.kep_id != Some(kep_id) {
            return false;
        }
        let eredeti: Elonezet = eredeti.into();
        let verzio = self.verzio;
        let aktiv = if NYITVA_MARADO.contains(&self.aktiv_eszkoz.as_str()) {
            self.aktiv_eszkoz.clone()
        } else {
            String::new()
        };
        let meret = eredeti.forras_meret;
        // a számláló a képbetöltésen át is nő: a régi kép késői mintája ne kaphasson újra egyező számot
        let minta_generacio = self.minta_generacio.wrapping_add(1);
        let javaslat_sorszam = self.javaslat_sorszam.wrapping_add(1);
        let (retouch_csuszka, retouch_ecset) = (self.retouch_csuszka, self.retouch_ecset);
        let vorosszem = std::mem::take(&mut self.vorosszem);
        *self = Self::betolt(kep_id, lanc);
        self.vorosszem = vorosszem;
        self.vorosszem_puffer_torlese();
        self.retouch_csuszka = retouch_csuszka;
        self.retouch_ecset = retouch_ecset;
        self.minta_generacio = minta_generacio;
        self.javaslat_sorszam = javaslat_sorszam;
        self.foto_ut = foto_ut;
        self.eredeti = Some(eredeti);
        self.crop = crop.clone();
        self.crop_nyitaskor = crop;
        self.aktiv_eszkoz = aktiv;
        self.forras_meret = meret;
        if self.aktiv_eszkoz == "retouch" {
            let _ = self.retouch_megnyitasa();
        }
        self.verzio = verzio.wrapping_add(1);
        self.betoltes_verzio = self.verzio;
        self.kirajzolt_verzio = self.verzio;
        true
    }

    /// Nagyobb képterületre érkezett forrást vesz át; a szerkesztés állapota (lánc, nyitott
    /// eszköz, piszkozatok) nem változik. A visszaadott sorszámmal kell az előnézetet újra kérni.
    pub(crate) fn nagyobb_felbontas_erkezett(
        &mut self,
        kep_id: usize,
        foto: &Path,
        eredeti: Elonezet,
    ) -> Option<u64> {
        if self.kep_id != Some(kep_id) || self.foto_ut.as_deref() != Some(foto) {
            return None;
        }
        self.forras_meret = eredeti.forras_meret;
        self.eredeti = Some(eredeti);
        // a közben készülő, kisebb előnézet ne írhassa felül az újat
        self.kirajzolt_verzio = self.render_verzio_novelese();
        Some(self.render_verzio_novelese())
    }

    pub(crate) fn kep_id(&self) -> Option<usize> {
        self.kep_id
    }

    pub(crate) fn foto_ut(&self) -> Option<&Path> {
        self.foto_ut.as_deref()
    }

    /// Mappaváltozás után a változatlan fotó új rácssorszámát veszi át.
    pub(crate) fn kep_id_frissitese(&mut self, uj_id: Option<usize>) {
        self.kep_id = uj_id;
    }

    pub(crate) fn lanc(&self) -> &str {
        &self.lanc
    }

    pub(crate) fn eredeti(&self) -> Option<Arc<RgbImage>> {
        self.eredeti
            .as_ref()
            .map(|elonezet| Arc::clone(&elonezet.kep))
    }

    /// A forráskép az arányával együtt, a nagy kép rendereléséhez.
    pub(crate) fn elonezet(&self) -> Option<Elonezet> {
        self.eredeti.clone()
    }

    pub(crate) fn crop(&self) -> Option<&str> {
        self.crop.as_deref()
    }

    pub(crate) fn verzio(&self) -> u64 {
        self.verzio
    }

    /// Növeli a háttér-renderek érvényesítési sorszámát.
    pub(crate) fn render_verzio_novelese(&mut self) -> u64 {
        self.verzio = self.verzio.wrapping_add(1);
        self.verzio
    }

    pub(crate) fn eredmeny_ervenyes(&self, _kep_id: usize, verzio: u64) -> bool {
        self.kep_id.is_some() && verzio > self.betoltes_verzio && verzio > self.kirajzolt_verzio
    }

    pub(crate) fn kep_kirajzolva(&mut self, verzio: u64) {
        self.kirajzolt_verzio = self.kirajzolt_verzio.max(verzio);
    }

    /// Igaz, ha a betöltés óta már kirajzolódott szerkesztett előnézet: a késve érkező nyitási
    /// görbe ekkor már nem a látható képé. A puszta renderkérés ehhez kevés: ha az a render
    /// hibát ad, továbbra is a nyitási kép látszik, és a görbéje nem veszhet el.
    pub(crate) fn szerkesztett_kep_latszik(&self) -> bool {
        self.kirajzolt_verzio > self.betoltes_verzio
    }

    pub(crate) fn feluleti_allapot(&self) -> SzerkesztoAllapot {
        let fill = self.deritofeny_elonezet.unwrap_or(self.deritofeny_csuszka);
        let finom = self.finom_csuszkak();
        let [r, g, b] = self.finom_semleges_szin().unwrap_or([0, 0, 0]);
        let retouch_cel = self.retouch_fuggo_cel();
        SzerkesztoAllapot {
            finom_fill: finom.fill as f32,
            finom_highlights: finom.highlights as f32,
            finom_shadows: finom.shadows as f32,
            finom_temperature: finom.temperature as f32,
            finom_semleges: slint::Color::from_rgb_u8(r, g, b),
            visszavonas: self.visszavonas_felirat().into(),
            ujra: self.ujra_felirat().into(),
            visszavonhato: self.visszavonhato(),
            ujranezheto: self.ujranezheto(),
            szerkesztheto: self.eredeti.is_some(),
            deritofeny: fill.clamp(0.0, 1.0) as f32,
            utolso_gyorsjavitas: ["enhance", "autolight", "autocolor"]
                .into_iter()
                .find(|nev| self.last_is(nev))
                .unwrap_or("")
                .into(),
            aktiv_eszkoz: self.aktiv_eszkoz.clone().into(),
            van_mentett_vagas: self.hatalyos_crop().is_some(),
            forras_szel: self.forras_meret.0.max(1) as i32,
            forras_mag: self.forras_meret.1.max(1) as i32,
            retouch_csuszka: self.retouch_csuszka() as f32,
            retouch_ecset: self.retouch_ecset() as f32,
            retouch_nagyitas: self.retouch_nagyitas() as f32,
            retouch_cel_van: retouch_cel.is_some(),
            retouch_cel_x: retouch_cel.map_or(0.0, |(x, _)| x as f32),
            retouch_cel_y: retouch_cel.map_or(0.0, |(_, y)| y as f32),
            retouch_alkalmazhato: self.retouch_alkalmazhato(),
            retouch_visszavonhato: self.retouch_visszavonhato(),
            retouch_ujranezheto: self.retouch_ujranezheto(),
            retouch_alaphelyzet: self.retouch_alaphelyzet_engedelyezett(),
        }
    }

    pub(crate) fn aktiv_eszkoz(&self) -> &str {
        &self.aktiv_eszkoz
    }

    pub(crate) fn set_aktiv_eszkoz(&mut self, eszkoz: &str) {
        self.aktiv_eszkoz = eszkoz.to_owned();
    }

    pub(crate) fn forras_meret(&self) -> (u32, u32) {
        self.forras_meret
    }

    pub(crate) fn hatalyos_keret(&self) -> Option<crate::szerkeszto_vagas::VagasKeret> {
        let crop_str = self.hatalyos_crop()?;
        crate::szerkeszto_vagas::rect64_dekodol(crop_str)
    }

    #[cfg(test)]
    pub(crate) fn render_kesz(&self) -> bool {
        self.kirajzolt_verzio >= self.verzio
    }

    /// Próbák hibaüzenetéhez: a legutóbbi, a betöltéskori és a kirajzolt render-sorszám.
    #[cfg(test)]
    pub(crate) fn verziok(&self) -> (u64, u64, u64) {
        (self.verzio, self.betoltes_verzio, self.kirajzolt_verzio)
    }

    pub(crate) fn vagatlan_lanc(&self) -> String {
        crate::szerkeszto_vagas::vagatlan_lanc(&self.lanc)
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
        if self.last_is(nev) {
            return false;
        }
        self.deritofeny_latogatas_lezar();
        let elvalaszto = if self.lanc.is_empty() || self.lanc.ends_with(';') {
            ""
        } else {
            ";"
        };
        self.rogzit(
            format!("{}{elvalaszto}{nev}=1;", self.lanc),
            muvelet_neve(nev),
        );
        true
    }

    /// Egy effektcsempe bejegyzését fűzi a lánc végére (#547); az ismételt kattintás is új réteg.
    pub(crate) fn lancot_fuz(&mut self, bejegyzes: &str, kulcs: &str) {
        let elvalaszto = if self.lanc.is_empty() || self.lanc.ends_with(';') {
            ""
        } else {
            ";"
        };
        self.rogzit(
            format!("{}{elvalaszto}{bejegyzes}", self.lanc),
            muvelet_neve(kulcs),
        );
        self.deritofeny_csuszka = fill_ertek(&self.lanc).unwrap_or(0.0);
    }

    fn last_is(&self, nev: &str) -> bool {
        self.lanc
            .split(';')
            .rev()
            .find(|resz| !resz.trim().is_empty())
            .and_then(|resz| resz.split_once('=').map(|(kulcs, _)| kulcs.trim()))
            .is_some_and(|kulcs| kulcs.eq_ignore_ascii_case(nev))
    }

    /// A csúszka mozgása csak a megjelenített előnézetet változtatja.
    pub(crate) fn deritofeny_elonezet(&mut self, ertek: f64) -> String {
        let ertek = normalizalt_fill(ertek);
        if self.deritofeny_elonezet.is_none() {
            self.deritofeny_megszakitas_elotti = Some(self.deritofeny_csuszka);
        }
        self.deritofeny_elonezet = ertek.parse().ok();
        self.deritofeny_csuszka = ertek.parse().unwrap_or(0.0);
        self.verzio = self.verzio.wrapping_add(1);
        let alap = self
            .deritofeny_latogatas_alap
            .as_deref()
            .unwrap_or(&self.lanc);
        fill_lanc(alap, &ertek)
    }

    /// Egérfelengedéskor rögzíti az új réteget; a látogatás későbbi húzásai azt frissítik.
    pub(crate) fn deritofeny_veglegesitese(&mut self, ertek: f64) -> bool {
        let ertek = normalizalt_fill(ertek);
        let ertek_szam = ertek.parse().unwrap_or(0.0);
        let uj_lanc = if ertek_szam == 0.0 {
            fill_lanc(&self.lanc, &ertek)
        } else {
            let alap = self
                .deritofeny_latogatas_alap
                .as_deref()
                .unwrap_or(&self.lanc);
            fill_lanc(alap, &ertek)
        };
        if uj_lanc == self.lanc {
            let mas = self.deritofeny_elonezet.take();
            if mas.is_some_and(|elozo| normalizalt_fill(elozo) != ertek) {
                self.verzio = self.verzio.wrapping_add(1);
            }
            self.deritofeny_megszakitas_elotti = None;
            self.deritofeny_csuszka = if self.deritofeny_latogatas_alap.is_some() {
                fill_ertek(&self.lanc).unwrap_or(0.0)
            } else {
                0.0
            };
            return false;
        }
        if ertek_szam == 0.0 || self.deritofeny_latogatas_alap.is_none() {
            let alap = self.lanc.clone();
            self.rogzit(uj_lanc, "Derítőfény".to_owned());
            self.deritofeny_latogatas_alap = (ertek_szam != 0.0).then_some(alap);
        } else {
            self.minta_ervenytelenitese();
            self.lanc = uj_lanc;
            self.ujra.clear();
            self.crop_frissitese();
            self.verzio = self.verzio.wrapping_add(1);
        }
        self.deritofeny_elonezet = None;
        self.deritofeny_megszakitas_elotti = None;
        self.deritofeny_csuszka = ertek_szam;
        true
    }

    /// Megszakított egérhúzásnál visszaállítja a legutóbbi mentett előnézetet és csúszkaértéket.
    pub(crate) fn deritofeny_megszakitasa(&mut self) -> bool {
        if self.deritofeny_elonezet.take().is_none() {
            return false;
        }
        self.deritofeny_csuszka = self.deritofeny_megszakitas_elotti.take().unwrap_or(0.0);
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    /// Más művelet vagy fülváltás lezárja az aktuális csúszkalátogatást.
    pub(crate) fn deritofeny_latogatas_lezar(&mut self) {
        self.finom_latogatas_lezar();
        self.deritofeny_latogatas_alap = None;
        self.deritofeny_elonezet = None;
        self.deritofeny_csuszka = 0.0;
        self.deritofeny_megszakitas_elotti = None;
    }

    pub(crate) fn visszavonas(&mut self) -> bool {
        self.deritofeny_latogatas_lezar();
        self.effekt_piszkozat = None;
        self.retouch_piszkozat = retouch::RetouchPiszkozat::default();
        let Some(elotte) = self.visszavonas.pop() else {
            return false;
        };
        self.ujra.push(Elozmeny {
            lanc: self.lanc.clone(),
            muvelet: elotte.muvelet,
        });
        self.lanc = elotte.lanc;
        self.crop_frissitese();
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    pub(crate) fn ujra(&mut self) -> bool {
        self.deritofeny_latogatas_lezar();
        self.effekt_piszkozat = None;
        self.retouch_piszkozat = retouch::RetouchPiszkozat::default();
        let Some(utana) = self.ujra.pop() else {
            return false;
        };
        self.visszavonas.push(Elozmeny {
            lanc: self.lanc.clone(),
            muvelet: utana.muvelet.clone(),
        });
        self.lanc = utana.lanc;
        self.crop_frissitese();
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    pub(crate) fn hatalyos_crop(&self) -> Option<&str> {
        if crop64_lancbol(&self.lanc).is_empty()
            && !crate::szerkeszto_vagas::vegi_crop_frissitheto(&self.lanc)
        {
            None
        } else {
            self.crop.as_deref()
        }
    }

    fn rogzit(&mut self, uj_lanc: String, muvelet: String) {
        self.finom_latogatas_lezar();
        self.visszavonas.push(Elozmeny {
            lanc: self.lanc.clone(),
            muvelet,
        });
        self.lanc = uj_lanc;
        self.ujra.clear();
        self.crop_frissitese();
        self.verzio = self.verzio.wrapping_add(1);
    }

    fn crop_frissitese(&mut self) {
        let jelenlegi = crop64_lancbol(&self.lanc);
        self.crop = if jelenlegi.is_empty() {
            None
        } else if jelenlegi == self.crop64_nyitaskor {
            self.crop_nyitaskor.clone()
        } else {
            crop_lancbol(&self.lanc)
        };
    }
}

pub(crate) fn muvelet_neve(kulcs: &str) -> String {
    match kulcs.to_ascii_lowercase().as_str() {
        "enhance" => "Jó napom van".to_owned(),
        "autolight" | "autocontrast" => "Automatikus kontraszt".to_owned(),
        "autocolor" => "Automatikus szín".to_owned(),
        "crop" | "crop64" => "Vágás".to_owned(),
        "tilt" => "Kiegyenesítés".to_owned(),
        "redeye" => "Vörösszem".to_owned(),
        "retouch" => "Retusálások".to_owned(),
        "text" => "Szöveg".to_owned(),
        "finetune" | "finetune2" => "Finomhangolás".to_owned(),
        "fill" => "Derítőfény".to_owned(),
        // a PicasaPy névtárának csempe nélküli kulcsai
        "desat" => "Szűrt FF".to_owned(),
        "grain2" => "Filmszemcse".to_owned(),
        "focalpixelate" => "Képpontnövelés fókuszban (örökölt)".to_owned(),
        // a többi effekt neve a csempéjéé; az ismeretlen szűrőé a nyers kulcs
        nev => crate::effekt_katalogus::csempe_neve(nev).unwrap_or_else(|| kulcs.to_owned()),
    }
}

fn normalizalt_fill(ertek: f64) -> String {
    let ertek = if ertek.is_finite() {
        ertek.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{ertek:.6}")
}

fn fill_lanc(lanc: &str, ertek: &str) -> String {
    if ertek.parse::<f64>().unwrap_or(0.0) == 0.0 {
        return lanc
            .split_inclusive(';')
            .filter(|resz| {
                !resz
                    .split_once('=')
                    .is_some_and(|(nev, _)| nev.trim().eq_ignore_ascii_case("fill"))
            })
            .collect();
    }
    let elvalaszto = if lanc.is_empty() || lanc.ends_with(';') {
        ""
    } else {
        ";"
    };
    format!("{lanc}{elvalaszto}fill=1,{ertek};")
}

fn fill_ertek(lanc: &str) -> Option<f64> {
    lanc.split(';').rev().find_map(|resz| {
        let (nev, parameterek) = resz.split_once('=')?;
        if !nev.trim().eq_ignore_ascii_case("fill") {
            return None;
        }
        let (_, ertek) = parameterek.split_once(',')?;
        let ertek = ertek.trim().parse::<f64>().ok()?;
        ertek.is_finite().then_some(ertek.clamp(0.0, 1.0))
    })
}

/// A teljes `pr-render` láncot az eredeti képre alkalmazza.
#[cfg(test)]
pub(crate) fn render(kep: &RgbImage, lanc: &str) -> Result<RgbImage, String> {
    pr_render::alkalmaz(lanc, kep).map_err(|hiba| hiba.to_string())
}

/// A filters láncot a külön `crop=` kulccsal együtt jeleníti meg, a teljes lánc újraszámolásával.
/// A program a [`crate::szerkeszto_tar::szamol`] részeredményes útját használja; ez a próbák
/// összehasonlítási alapja.
#[cfg(test)]
pub(crate) fn render_vagassal(
    kep: &RgbImage,
    lanc: &str,
    crop: Option<&str>,
    arany: f64,
) -> Result<RgbImage, String> {
    let lepesek = pr_render::vagas::tenyleges_lepesek(lanc, crop);
    Ok(pr_render::vagas::alkalmaz_vagassal(&lepesek, kep, arany))
}

/// A tárolt lánc kiolvasása. A hiányzó ini vagy filters kulcs üres láncot jelent.
pub(crate) fn filters_olvasasa(ini: &Path, szakasz: &str) -> io::Result<String> {
    let ini = ini_utvonal(ini);
    if ini.exists() && !ini.is_file() {
        std::fs::read(&ini)?;
    }
    let dokumentum = pr_ini::iras::betolt_vagy_ures(&ini)?;
    Ok(dokumentum
        .section(szakasz)
        .and_then(|szakasz| szakasz.get("filters"))
        .unwrap_or("")
        .to_owned())
}

pub(crate) fn crop_olvasasa(ini: &Path, szakasz: &str) -> io::Result<Option<String>> {
    let ini = ini_utvonal(ini);
    let dokumentum = pr_ini::iras::betolt_vagy_ures(&ini)?;
    Ok(dokumentum
        .section(szakasz)
        .and_then(|szakasz| szakasz.get("crop"))
        .map(str::to_owned))
}

/// A `.picasa.ini`-t a közös, mentést készítő író frissíti.
pub(crate) fn filters_mentese(
    ini: &Path,
    szakasz: &str,
    lanc: &str,
    crop: Option<&str>,
) -> io::Result<()> {
    let regi_ini = ini.with_file_name("Picasa.ini");
    if lanc.is_empty() && !ini.is_file() && !regi_ini.is_file() {
        return Ok(());
    }
    let backuphash = aktualis_backuphash()?;
    pr_ini::iras::dokumentum_frissit(ini, true, |dokumentum| {
        let dokumentum = if lanc.is_empty() {
            dokumentum.kulcs_torolve(szakasz, "filters")
        } else {
            dokumentum.ertek_beallitva(szakasz, "filters", lanc)
        }?;
        let dokumentum = if let Some(crop) = crop {
            dokumentum.ertek_beallitva(szakasz, "crop", crop)
        } else {
            dokumentum.kulcs_torolve(szakasz, "crop")
        }?;
        dokumentum.ertek_beallitva(szakasz, "backuphash", &backuphash)
    })?;
    Ok(())
}

fn crop64_lancbol(lanc: &str) -> Vec<String> {
    lanc.split(';')
        .filter_map(|lepes| {
            let (nev, nyers_mezok) = lepes.split_once('=')?;
            if nev != "crop64" {
                return None;
            }
            let (_, parameterek) = nyers_mezok.split_once(',')?;
            Some(parameterek.to_owned())
        })
        .collect()
}

fn ini_utvonal(ini: &Path) -> std::path::PathBuf {
    let Some(mappa) = ini.parent() else {
        return ini.to_path_buf();
    };
    INI_NEVEK
        .iter()
        .map(|nev| mappa.join(nev))
        .find(|jelolt| jelolt.is_file())
        .unwrap_or_else(|| mappa.join(INI_NEVEK[0]))
}

fn crop_lancbol(lanc: &str) -> Option<String> {
    let crop = crop64_lancbol(lanc).pop()?;
    let hex = crop
        .strip_prefix("rect64(")
        .and_then(|ertek| ertek.strip_suffix(')'))
        .unwrap_or(&crop);
    Some(format!("rect64({hex})"))
}

pub(crate) fn aktualis_backuphash() -> io::Result<String> {
    const FILETIME_UNIX_ELTOLAS: u64 = 11_644_473_600;
    const FILETIME_TICK_MASODPERCENKENT: u64 = 10_000_000;
    let unix_masodperc = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let filetime = unix_masodperc
        .checked_add(FILETIME_UNIX_ELTOLAS)
        .and_then(|masodperc| masodperc.checked_mul(FILETIME_TICK_MASODPERCENKENT))
        .ok_or_else(|| io::Error::other("a backuphash időpontja túl nagy"))?;
    let helyi = pr_index::pmp_atvetel::filetime_helyi_iso(filetime)
        .ok_or_else(|| io::Error::other("a helyi időből nem képezhető backuphash"))?;
    let (datum, ido) = helyi
        .split_once('T')
        .ok_or_else(|| io::Error::other("érvénytelen helyi időalak"))?;
    let mut datum_mezok = datum.split('-');
    let ev = parse_mezo(datum_mezok.next())?;
    let ho = parse_mezo(datum_mezok.next())?;
    let nap = parse_mezo(datum_mezok.next())?;
    let mut ido_mezok = ido.split(':');
    let ora = parse_mezo(ido_mezok.next())?;
    let perc = parse_mezo(ido_mezok.next())?;
    let masodperc = parse_mezo(ido_mezok.next())?;
    let ole_napok = napok_szama(ev, ho, nap)
        .checked_add(25_569)
        .ok_or_else(|| io::Error::other("a backuphash dátuma túl nagy"))?;
    let ido_mp = u64::from(ora) * 3_600 + u64::from(perc) * 60 + u64::from(masodperc);
    let ole_datum = (ole_napok as f64) + (ido_mp as f64 / 86_400.0);
    let ertek = ole_datum
        .to_le_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .fold(0_u16, |hash, szo| hash ^ u16::from_le_bytes(*szo));
    Ok(ertek.to_string())
}

fn parse_mezo(mezo: Option<&str>) -> io::Result<u32> {
    mezo.ok_or_else(|| io::Error::other("hiányzó helyi időmező"))?
        .parse()
        .map_err(io::Error::other)
}

fn napok_szama(ev: u32, ho: u32, nap: u32) -> i64 {
    let ev = i64::from(ev) - if ho <= 2 { 1 } else { 0 };
    let era = if ev >= 0 { ev } else { ev - 399 } / 400;
    let ev_ciklusban = ev - era * 400;
    let honap = i64::from(ho);
    let honap_ciklusban = if ho > 2 { honap - 3 } else { honap + 9 };
    let ev_napja = (153 * honap_ciklusban + 2) / 5 + i64::from(nap) - 1;
    let era_napja = ev_ciklusban * 365 + ev_ciklusban / 4 - ev_ciklusban / 100 + ev_napja;
    era * 146_097 + era_napja - 719_468
}

#[path = "szerkeszto_finomhangolas.rs"]
mod finomhangolas;
#[path = "szerkeszto_retouch.rs"]
mod retouch;
#[path = "szerkeszto_vagas_muveletek.rs"]
mod vagas_muveletek;
#[path = "szerkeszto_vorosszem.rs"]
mod vorosszem;

#[cfg(test)]
#[path = "szerkeszto_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "szerkeszto_vagas_tesztek.rs"]
mod vagas_tesztek;
