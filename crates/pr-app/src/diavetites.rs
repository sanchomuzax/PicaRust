//! A diavetítés felületfüggetlen modellje (#403), a PicasaPy `SlideshowView.qml`,
//! `slideshow_transition.py` és `slideshow_label_card.py` viselkedése szerint.

use std::path::PathBuf;

use pr_thumbs::belyegkep::Pixelek;

/// A diaidő korlátai másodpercben (PicasaPy `SlideshowSettingsMixin`).
pub const MIN_MASODPERC: u8 = 1;
pub const MAX_MASODPERC: u8 = 20;
pub const ALAP_MASODPERC: u8 = 3;

/// Az átmenet-választó hét eleme a PicasaPy `SlideshowView.qml` sorrendjében és
/// a `picasapy_hu.ts` hivatalos magyar fordításával.
pub const ATMENETEK: [(&str, &str); 7] = [
    ("cut", "Kivágás"),
    ("kenburns", "Pásztázás és nagyítás"),
    ("dissolve", "Szétoszlás"),
    ("wiperight", "Törlés"),
    ("circleout", "Kör"),
    ("pushright", "Tolás"),
    ("rect", "Négyszög"),
];

/// Az alapértelmezett átmenet (`dissolve`) indexe az `ATMENETEK` tömbben.
pub const ALAP_ATMENET_INDEX: usize = 2;

/// A feliratmód ciklusának sorrendje (`SlideshowView.qml:116`).
pub const FELIRAT_MODOK: [&str; 3] = ["caption", "filename", "none"];

/// Egy vetített elem adatai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiaElem {
    pub grid_id: Option<usize>,
    pub ut: PathBuf,
    pub felirat: String,
    pub forgatas: u8,
}

/// Az automatikus léptetés eredménye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LepesEredmeny {
    Valtott(usize),
    ListaVege,
    Leallt,
}

/// A szünet/folytatás kapcsolásának eredménye.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KapcsolasEredmeny {
    CimkartyaFeluszas,
    Folytatva(LepesEredmeny),
    AllapotValtozott,
}

fn gorbe(y: f64) -> f64 {
    if y < 1.0 {
        y - 1.0 + (-y).exp()
    } else {
        let a = (-1.0_f64).exp();
        a + (1.0 - a) * (1.0 - (-(y - 1.0)).exp())
    }
}

/// A Picasa Dissolve alfa-görbéje a `0..=256` tartományban (`slideshow_transition.py`).
pub fn dissolve_alpha256(eltelt_mp: f64, dia_mp: f64) -> u16 {
    if dia_mp <= 0.0 {
        return if eltelt_mp >= 0.0 { 256 } else { 0 };
    }
    let x = (1.5 * eltelt_mp / dia_mp).clamp(0.0, 1.0);
    let y = 8.0 * x;
    let normalizalo = 1.0 / gorbe(8.0);
    let alfa = (256.0 * normalizalo * gorbe(y)) as i64;
    alfa.clamp(0, 256) as u16
}

/// Az Időrend-vetítés első képének szürke címkártya-háttere (`slideshow_label_card.py`).
///
/// A szürkítés a bináris 77/151/28-as luma-képletét, azután a `round(255 * sqrt(i / 255))`
/// gammát és a 95/255-ös sötétítést követi.
pub fn cimkartya_szurkitve(kep: &Pixelek) -> Pixelek {
    let mut rgb = Vec::with_capacity(kep.rgb.len());
    for px in kep.rgb.as_chunks::<3>().0 {
        let luma = (77 * u32::from(px[0]) + 151 * u32::from(px[1]) + 28 * u32::from(px[2])) >> 8;
        let gamma = (255.0 * (f64::from(luma) / 255.0).sqrt()).round();
        let szurke = (gamma * (95.0 / 255.0)).round().clamp(0.0, 255.0) as u8;
        rgb.extend_from_slice(&[szurke, szurke, szurke]);
    }
    Pixelek {
        szel: kep.szel,
        mag: kep.mag,
        rgb,
    }
}

fn elforgatva(forgatas: u8, delta: i32) -> u8 {
    (i32::from(forgatas) + delta).rem_euclid(4) as u8
}

/// Kép forgatása az óramutató járásával megegyező `lepes * 90` fokkal.
pub fn forgatott_pixelek(kep: &Pixelek, lepes: u8) -> Pixelek {
    let lepes = lepes % 4;
    if lepes == 0 || kep.szel == 0 || kep.mag == 0 {
        return Pixelek {
            szel: kep.szel,
            mag: kep.mag,
            rgb: kep.rgb.clone(),
        };
    }
    let (sz, m) = (kep.szel as usize, kep.mag as usize);
    let (uj_sz, uj_m) = if lepes % 2 == 1 { (m, sz) } else { (sz, m) };
    let mut rgb = vec![0_u8; uj_sz * uj_m * 3];
    for y in 0..m {
        for x in 0..sz {
            let (ux, uy) = match lepes {
                1 => (m - 1 - y, x),
                2 => (sz - 1 - x, m - 1 - y),
                3 => (y, sz - 1 - x),
                _ => (x, y),
            };
            let forras = (y * sz + x) * 3;
            let cel = (uy * uj_sz + ux) * 3;
            rgb[cel..cel + 3].copy_from_slice(&kep.rgb[forras..forras + 3]);
        }
    }
    Pixelek {
        szel: uj_sz as u32,
        mag: uj_m as u32,
        rgb,
    }
}

/// A képernyővédő mód saját hatása; a kilépés a vetítő korábbi beállításait adja vissza.
#[derive(Debug)]
struct Kepernyovedo {
    hatas: &'static str,
    elesitve: bool,
    masodperc: u8,
    felirat_mod_index: usize,
    loop_mod: bool,
}

/// A diavetítés állapota és logikája.
#[derive(Debug)]
pub struct DiavetitesModell {
    kepernyovedo: Option<Kepernyovedo>,
    diak: Vec<DiaElem>,
    aktualis: Option<usize>,
    nyitva: bool,
    lejatszik: bool,
    loop_mod: bool,
    masodperc: u8,
    atmenet_index: usize,
    felirat_mod_index: usize,
    nagyitas: f32,
    idorendbol: bool,
    gyujtemeny_nev: String,
    cimkartya_fuggo: bool,
    cimkartya_feluszas: bool,
    vezerlok_latszanak: bool,
    space_szunet_vezerlok: bool,
}

impl Default for DiavetitesModell {
    fn default() -> Self {
        Self::uj()
    }
}

impl DiavetitesModell {
    pub fn uj() -> Self {
        Self {
            kepernyovedo: None,
            diak: Vec::new(),
            aktualis: None,
            nyitva: false,
            lejatszik: false,
            loop_mod: false,
            masodperc: ALAP_MASODPERC,
            atmenet_index: ALAP_ATMENET_INDEX,
            felirat_mod_index: 0,
            nagyitas: 0.0,
            idorendbol: false,
            gyujtemeny_nev: String::new(),
            cimkartya_fuggo: false,
            cimkartya_feluszas: false,
            vezerlok_latszanak: false,
            space_szunet_vezerlok: false,
        }
    }

    /// Elindítja a vetítést. Üres listánál hamis visszatéréssel nem nyit meg.
    pub fn indit(
        &mut self,
        diak: Vec<DiaElem>,
        kezdo_index: usize,
        szunetelve: bool,
        idorendbol: bool,
        gyujtemeny_nev: String,
    ) -> bool {
        if diak.is_empty() {
            return false;
        }
        let target = if kezdo_index < diak.len() {
            kezdo_index
        } else {
            0
        };
        self.diak = diak;
        self.aktualis = Some(target);
        self.nyitva = true;
        self.lejatszik = !szunetelve;
        self.nagyitas = 0.0;
        self.idorendbol = idorendbol;
        self.gyujtemeny_nev = if idorendbol {
            gyujtemeny_nev
        } else {
            String::new()
        };
        self.cimkartya_fuggo = szunetelve && idorendbol;
        self.cimkartya_feluszas = false;
        self.space_szunet_vezerlok = false;
        self.vezerlok_latszanak = szunetelve;
        true
    }

    /// Képernyővédő mód: körbefut, a saját hatásával, 1-30 mp képidővel és a felirat
    /// kapcsolójával (PicasaPy `startScreensaver`).
    pub fn kepernyovedo_indit(
        &mut self,
        diak: Vec<DiaElem>,
        hatas: &'static str,
        masodperc: u8,
        felirat: bool,
    ) -> bool {
        let elozo = Kepernyovedo {
            hatas,
            elesitve: false,
            masodperc: self.masodperc,
            felirat_mod_index: self.felirat_mod_index,
            loop_mod: self.loop_mod,
        };
        if !self.indit(diak, 0, false, false, String::new()) {
            return false;
        }
        self.kepernyovedo = Some(elozo);
        self.loop_mod = true;
        self.masodperc = masodperc.clamp(1, 30);
        self.felirat_mod_index = if felirat { 0 } else { 2 };
        true
    }

    pub fn kepernyovedo_fut(&self) -> bool {
        self.kepernyovedo.is_some()
    }

    pub fn kepernyovedo_elesit(&mut self) {
        if let Some(mod_) = self.kepernyovedo.as_mut() {
            mod_.elesitve = true;
        }
    }

    pub fn kepernyovedo_elesitve(&self) -> bool {
        self.kepernyovedo.as_ref().is_some_and(|mod_| mod_.elesitve)
    }

    pub fn leallit(&mut self) {
        if let Some(elozo) = self.kepernyovedo.take() {
            self.masodperc = elozo.masodperc;
            self.felirat_mod_index = elozo.felirat_mod_index;
            self.loop_mod = elozo.loop_mod;
        }
        self.nyitva = false;
        self.lejatszik = false;
        self.space_szunet_vezerlok = false;
        self.vezerlok_latszanak = false;
        self.cimkartya_fuggo = false;
        self.cimkartya_feluszas = false;
        self.nagyitas = 0.0;
    }

    pub fn nyitva(&self) -> bool {
        self.nyitva
    }

    pub fn lejatszik(&self) -> bool {
        self.lejatszik
    }

    pub fn idorendbol(&self) -> bool {
        self.idorendbol
    }

    pub fn gyujtemeny_nev(&self) -> &str {
        &self.gyujtemeny_nev
    }

    pub fn cimkartya_fuggo(&self) -> bool {
        self.cimkartya_fuggo
    }

    pub fn cimkartya_feluszas(&self) -> bool {
        self.cimkartya_feluszas
    }

    pub fn cimkartya_feluszas_vege(&mut self) {
        self.cimkartya_feluszas = false;
    }

    pub fn vezerlok_latszanak(&self) -> bool {
        self.vezerlok_latszanak
    }

    pub fn set_vezerlok_latszanak(&mut self, latszanak: bool) {
        self.vezerlok_latszanak = latszanak;
    }

    pub fn space_szunet_vezerlok(&self) -> bool {
        self.space_szunet_vezerlok
    }

    pub fn set_space_szunet_vezerlok(&mut self, aktiv: bool) {
        self.space_szunet_vezerlok = aktiv;
    }

    pub fn aktualis_index(&self) -> Option<usize> {
        self.aktualis
    }

    pub fn aktualis_dia(&self) -> Option<&DiaElem> {
        self.aktualis.and_then(|i| self.diak.get(i))
    }

    pub fn diak_ut(&self, index: usize) -> Option<&std::path::Path> {
        self.diak.get(index).map(|d| d.ut.as_path())
    }

    pub fn diak_szama(&self) -> usize {
        self.diak.len()
    }

    pub fn masodperc(&self) -> u8 {
        self.masodperc
    }

    pub fn ido_beallit(&mut self, mp: u8) -> bool {
        if !(MIN_MASODPERC..=MAX_MASODPERC).contains(&mp) || self.masodperc == mp {
            return false;
        }
        self.masodperc = mp;
        true
    }

    pub fn atmenet_index(&self) -> usize {
        self.atmenet_index
    }

    pub fn atmenet_kulcs(&self) -> &'static str {
        if let Some(mod_) = &self.kepernyovedo {
            return mod_.hatas;
        }
        ATMENETEK
            .get(self.atmenet_index)
            .map_or("dissolve", |(k, _)| *k)
    }

    pub fn atmenet_valaszt(&mut self, index: usize) -> bool {
        if index >= ATMENETEK.len() || self.atmenet_index == index {
            return false;
        }
        self.atmenet_index = index;
        true
    }

    pub fn felirat_mod(&self) -> &'static str {
        FELIRAT_MODOK[self.felirat_mod_index]
    }

    pub fn felirat_mod_leptet(&mut self) {
        self.felirat_mod_index = (self.felirat_mod_index + 1) % FELIRAT_MODOK.len();
    }

    pub fn aktualis_felirat(&self) -> String {
        let Some(dia) = self.aktualis_dia() else {
            return String::new();
        };
        if !self.nyitva {
            return String::new();
        }
        match self.felirat_mod() {
            "none" => String::new(),
            "filename" => dia
                .ut
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned(),
            _ => dia.felirat.clone(),
        }
    }

    pub fn nagyitas(&self) -> f32 {
        self.nagyitas
    }

    pub fn set_nagyitas(&mut self, ertek: f32) {
        self.nagyitas = ertek.clamp(0.0, 1.0);
    }

    pub fn forgat_aktualis(&mut self, delta: i32) -> Option<usize> {
        let idx = self.aktualis?;
        let dia = self.diak.get_mut(idx)?;
        dia.forgatas = elforgatva(dia.forgatas, delta);
        Some(idx)
    }

    /// A megadott kép diájának forgatása, akkor is, ha már nem az az aktuális (#987).
    pub fn forgat_ut(&mut self, ut: &std::path::Path, delta: i32) {
        for dia in self.diak.iter_mut().filter(|dia| dia.ut == ut) {
            dia.forgatas = elforgatva(dia.forgatas, delta);
        }
    }

    pub fn loop_mod(&self) -> bool {
        self.loop_mod
    }

    pub fn set_loop_mod(&mut self, aktiv: bool) {
        self.loop_mod = aktiv;
    }

    pub fn kovetkezo_index(&self, from: usize, step: isize) -> Option<usize> {
        let n = self.diak.len();
        if n == 0 {
            return None;
        }
        let next = from as isize + step;
        if next < 0 || next >= n as isize {
            if !self.loop_mod {
                return None;
            }
            Some(next.rem_euclid(n as isize) as usize)
        } else {
            Some(next as usize)
        }
    }

    pub fn kezi_index(&self, from: usize, step: isize) -> Option<usize> {
        let n = self.diak.len();
        if n == 0 {
            return None;
        }
        let next = from as isize + step;
        if next < 0 {
            return None;
        }
        if next >= n as isize {
            Some(0)
        } else {
            Some(next as usize)
        }
    }

    pub fn lista_vegen(&self) -> bool {
        self.nyitva
            && !self.diak.is_empty()
            && self
                .aktualis
                .is_some_and(|i| self.kovetkezo_index(i, 1).is_none())
    }

    pub fn leptet_automatikusan(&mut self) -> LepesEredmeny {
        let Some(most) = self.aktualis else {
            self.leallit();
            return LepesEredmeny::Leallt;
        };
        match self.kovetkezo_index(most, 1) {
            Some(kov) => {
                self.aktualis = Some(kov);
                self.nagyitas = 0.0;
                LepesEredmeny::Valtott(kov)
            }
            None => {
                if self.diak.is_empty() {
                    self.leallit();
                    LepesEredmeny::Leallt
                } else {
                    LepesEredmeny::ListaVege
                }
            }
        }
    }

    pub fn leptet_kezileg(&mut self, irany: isize) -> Option<usize> {
        let most = self.aktualis?;
        let cel = self.kezi_index(most, irany)?;
        self.aktualis = Some(cel);
        self.nagyitas = 0.0;
        Some(cel)
    }

    pub fn lejatszas_kapcsol(&mut self) -> KapcsolasEredmeny {
        let folytat = !self.lejatszik;
        if !self.idorendbol {
            if folytat {
                self.vezerlok_latszanak = false;
                self.space_szunet_vezerlok = false;
            } else {
                self.space_szunet_vezerlok = true;
                self.vezerlok_latszanak = true;
            }
        }
        self.lejatszik = folytat;
        if self.lejatszik && self.cimkartya_fuggo {
            self.cimkartya_fuggo = false;
            self.cimkartya_feluszas = true;
            KapcsolasEredmeny::CimkartyaFeluszas
        } else if self.lejatszik && !self.idorendbol {
            KapcsolasEredmeny::Folytatva(self.leptet_automatikusan())
        } else {
            KapcsolasEredmeny::AllapotValtozott
        }
    }
}

#[cfg(test)]
#[path = "diavetites_tesztek.rs"]
mod tesztek;
