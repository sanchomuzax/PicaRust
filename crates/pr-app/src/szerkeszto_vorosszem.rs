//! A Vörösszem eszköz pufferállapota (#598), a PicasaPy
//! `edit_controller_redeye_mixin.py` viselkedése szerint.
//!
//! Megnyitáskor a puffer a mentett kézi régiókkal indul, és az automatika
//! háttérszálon indul el, ini-írás és visszavonási lépés nélkül. A keresés a
//! redeye lépés előtti lánc képén fut: működő YuNet-modell arc esetén
//! `eye64(...)` szemköröket ad, arc nélkül semmit nem változtat a képen,
//! modell nélkül pedig a PicasaPy teljes képes tartaléka, `autofull64()`
//! jelöléssel. A kézi régiók és szemkörök koordinátái a felismerési kép
//! normált koordinátái; a keretek a redeye utáni lépések geometriájával
//! vetítődnek a megjelenített képre, a húzás pedig visszafelé. Alkalmazáskor
//! a bejegyzés a meglévő `redeye` réteg helyén cserélődik (a továbbiak
//! eldobódnak), különben a lánc végére kerül.

use super::Szerkeszto;
use crate::szerkeszto_munkas::{SzemkorNorm, VorosszemAutoEredmeny, VorosszemKeres};
use crate::szerkeszto_vagas::{rect64_dekodol, rect64_kodol, VagasKeret};

const AZONOSSAG: [f64; 6] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A nyitott eszköz még nem alkalmazott állapota.
#[derive(Clone)]
pub(crate) struct VorosszemPuffer {
    regiok: Vec<VagasKeret>,
    korok: Vec<SzemkorNorm>,
    teljes_kep: bool,
    talalt: i32,
    auto_ujra: bool,
    alaphelyzet_uzenet: bool,
    keretek_rejtve: bool,
    figyelmeztetes: bool,
    felismeresi_meret: Option<(u32, u32)>,
    megjelenesi_meret: Option<(u32, u32)>,
    szem_megjelenes: [f64; 6],
    keres_sorszam: u64,
    keres_lanc: Option<String>,
    keres_crop: Option<Option<String>>,
}

impl Default for VorosszemPuffer {
    fn default() -> Self {
        Self {
            regiok: Vec::new(),
            korok: Vec::new(),
            teljes_kep: false,
            talalt: -1,
            auto_ujra: false,
            alaphelyzet_uzenet: false,
            keretek_rejtve: false,
            figyelmeztetes: false,
            felismeresi_meret: None,
            megjelenesi_meret: None,
            szem_megjelenes: AZONOSSAG,
            keres_sorszam: 0,
            keres_lanc: None,
            keres_crop: None,
        }
    }
}

impl VorosszemPuffer {
    #[cfg(test)]
    pub(crate) fn regiok(&self) -> &[VagasKeret] {
        &self.regiok
    }

    #[cfg(test)]
    pub(crate) fn korok(&self) -> &[SzemkorNorm] {
        &self.korok
    }

    pub(crate) fn talalt(&self) -> i32 {
        self.talalt
    }

    pub(crate) fn auto_ujra(&self) -> bool {
        self.auto_ujra
    }

    pub(crate) fn alaphelyzet_uzenet(&self) -> bool {
        self.alaphelyzet_uzenet
    }

    pub(crate) fn keretek_rejtve(&self) -> bool {
        self.keretek_rejtve
    }

    pub(crate) fn figyelmeztetes(&self) -> bool {
        self.figyelmeztetes
    }

    /// Az alkalmazható régiók száma: kézi régiók és automatikus szemkörök.
    /// A teljes képes tartalék önmagában nem régió, ahogy a PicasaPy
    /// `redeyeRegionCount` számolja.
    pub(crate) fn regio_darab(&self) -> usize {
        self.regiok.len() + self.korok.len()
    }

    /// Az Alaphelyzet gomb él, ha van visszavehető automatikus vagy kézi
    /// javítás a pufferben. Találat nélküli képen (modell arc nélkül, kézi
    /// régió híján) tiltott.
    pub(crate) fn alaphelyzet_elerheto(&self) -> bool {
        !self.regiok.is_empty() || !self.korok.is_empty() || self.teljes_kep
    }

    /// A megjelenített képre vetített keretek normált koordinátákkal:
    /// előbb az automatikus négyzetek, felettük a kézi keretek.
    pub(crate) fn keretek(&self) -> Vec<VagasKeret> {
        let mut keretek = self.auto_keretek();
        keretek.extend(self.kezi_keretek());
        keretek
    }

    fn meretek(&self) -> ((u32, u32), (u32, u32)) {
        (
            self.felismeresi_meret.unwrap_or((1, 1)),
            self.megjelenesi_meret.unwrap_or((1, 1)),
        )
    }

    fn kezi_keretek(&self) -> Vec<VagasKeret> {
        let (felismeresi, megjelenesi) = self.meretek();
        self.regiok
            .iter()
            .map(|regio| teglalap_vetitese(*regio, self.szem_megjelenes, felismeresi, megjelenesi))
            .collect()
    }

    /// Az automatikus szemkörök négyzetes keretei (PicasaPy
    /// `_redeye_auto_rectangles`): a kör négyzetének sarkai vetítődnek, az
    /// oldal a vetített szélesség és magasság nagyobbika, a négyzet a
    /// vetített középpont körül áll, a kép szélére vágva.
    fn auto_keretek(&self) -> Vec<VagasKeret> {
        let (felismeresi, megjelenesi) = self.meretek();
        let (szel, mag) = (f64::from(felismeresi.0), f64::from(felismeresi.1));
        let (cel_szel, cel_mag) = (f64::from(megjelenesi.0), f64::from(megjelenesi.1));
        if szel <= 0.0 || mag <= 0.0 || cel_szel <= 0.0 || cel_mag <= 0.0 {
            return Vec::new();
        }
        self.korok
            .iter()
            .map(|kor| {
                let kozep = (kor.x * szel, kor.y * mag);
                let sugar = kor.sugar * szel.min(mag);
                let sarkok = [
                    (kozep.0 - sugar, kozep.1 - sugar),
                    (kozep.0 + sugar, kozep.1 - sugar),
                    (kozep.0 + sugar, kozep.1 + sugar),
                    (kozep.0 - sugar, kozep.1 + sugar),
                ];
                let vetitett: Vec<(f64, f64)> = sarkok
                    .iter()
                    .map(|pont| pont_vetitese(*pont, self.szem_megjelenes))
                    .collect();
                let vetitett_kozep = pont_vetitese(kozep, self.szem_megjelenes);
                let vetitett_szel = vetitett.iter().map(|p| p.0).fold(f64::MIN, f64::max)
                    - vetitett.iter().map(|p| p.0).fold(f64::MAX, f64::min);
                let vetitett_mag = vetitett.iter().map(|p| p.1).fold(f64::MIN, f64::max)
                    - vetitett.iter().map(|p| p.1).fold(f64::MAX, f64::min);
                let oldal = vetitett_szel.max(vetitett_mag);
                let bal = (vetitett_kozep.0 - oldal / 2.0).max(0.0);
                let felso = (vetitett_kozep.1 - oldal / 2.0).max(0.0);
                let jobb = (vetitett_kozep.0 + oldal / 2.0).min(cel_szel);
                let also = (vetitett_kozep.1 + oldal / 2.0).min(cel_mag);
                if jobb <= bal || also <= felso {
                    return VagasKeret {
                        bal: 0.0,
                        felso: 0.0,
                        jobb: 0.0,
                        also: 0.0,
                    };
                }
                VagasKeret {
                    bal: bal / cel_szel,
                    felso: felso / cel_mag,
                    jobb: jobb / cel_szel,
                    also: also / cel_mag,
                }
            })
            .collect()
    }
}

fn pont_vetitese(pont: (f64, f64), matrix: [f64; 6]) -> (f64, f64) {
    let [a, b, c, d, e, f] = matrix;
    (a * pont.0 + b * pont.1 + c, d * pont.0 + e * pont.1 + f)
}

fn matrix_inverze([a, b, c, d, e, f]: [f64; 6]) -> Option<[f64; 6]> {
    let det = a * e - b * d;
    if det == 0.0 {
        return None;
    }
    let (ia, ib, id, ie) = (e / det, -b / det, -d / det, a / det);
    Some([ia, ib, -(ia * c + ib * f), id, ie, -(id * c + ie * f)])
}

/// Normált téglalap leképezése két képméret között (PicasaPy
/// `_map_redeye_rectangle`): négy sarok, tengelyigazított burkoló, vágás a
/// célkép szélére. Üres eredmény nulla téglalap.
fn teglalap_vetitese(
    rect: VagasKeret,
    matrix: [f64; 6],
    forras: (u32, u32),
    cel: (u32, u32),
) -> VagasKeret {
    let ures = VagasKeret {
        bal: 0.0,
        felso: 0.0,
        jobb: 0.0,
        also: 0.0,
    };
    let (forras_szel, forras_mag) = (f64::from(forras.0), f64::from(forras.1));
    let (cel_szel, cel_mag) = (f64::from(cel.0), f64::from(cel.1));
    if forras_szel <= 0.0 || forras_mag <= 0.0 || cel_szel <= 0.0 || cel_mag <= 0.0 {
        return ures;
    }
    let sarkok = [
        (rect.bal * forras_szel, rect.felso * forras_mag),
        (rect.jobb * forras_szel, rect.felso * forras_mag),
        (rect.jobb * forras_szel, rect.also * forras_mag),
        (rect.bal * forras_szel, rect.also * forras_mag),
    ];
    let vetitett: Vec<(f64, f64)> = sarkok
        .iter()
        .map(|pont| pont_vetitese(*pont, matrix))
        .collect();
    let bal = vetitett
        .iter()
        .map(|p| p.0)
        .fold(f64::MAX, f64::min)
        .max(0.0);
    let felso = vetitett
        .iter()
        .map(|p| p.1)
        .fold(f64::MAX, f64::min)
        .max(0.0);
    let jobb = vetitett
        .iter()
        .map(|p| p.0)
        .fold(f64::MIN, f64::max)
        .min(cel_szel);
    let also = vetitett
        .iter()
        .map(|p| p.1)
        .fold(f64::MIN, f64::max)
        .min(cel_mag);
    if jobb <= bal || also <= felso {
        return ures;
    }
    VagasKeret {
        bal: bal / cel_szel,
        felso: felso / cel_mag,
        jobb: jobb / cel_szel,
        also: also / cel_mag,
    }
}

/// A lánc első `redeye` bejegyzésének kézi régiói; hibás kódolásnál üres,
/// ahogy a PicasaPy `redeye_regions` adja. A mentett szemköröket nem a
/// puffer veszi át: az automatika újrakeresi őket.
fn mentett_regiok(lanc: &str) -> Vec<VagasKeret> {
    for tag in lanc.split(';') {
        let Some((nev, mezok)) = tag.split_once('=') else {
            continue;
        };
        if nev != "redeye" {
            continue;
        }
        let mut regiok = Vec::new();
        for mezo in mezok.split(',').skip(1) {
            if mezo == "autofull64()" || mezo.starts_with("eye64(") {
                continue;
            }
            match rect64_dekodol(mezo) {
                Some(keret) if keret.jobb > keret.bal && keret.also > keret.felso => {
                    regiok.push(keret)
                }
                _ => return Vec::new(),
            }
        }
        return regiok;
    }
    Vec::new()
}

/// `eye64(xxxxxxxxxxxx)` kódolás a PicasaPy `encode_eye64` szerint:
/// koordinátánként `min(round(c * 65536), 65535)` négy hex jegyen.
fn eye64_kodol(kor: SzemkorNorm) -> Option<String> {
    let koordinatak = [kor.x, kor.y, kor.sugar];
    if !koordinatak
        .iter()
        .all(|c| c.is_finite() && (0.0..=1.0).contains(c))
    {
        return None;
    }
    let mut ertek = String::from("eye64(");
    for c in koordinatak {
        let egesz = (c * 65536.0).round_ties_even().clamp(0.0, 65535.0) as u16;
        ertek.push_str(&format!("{egesz:04x}"));
    }
    ertek.push(')');
    Some(ertek)
}

/// A puffer bejegyzése a lánc alakjában: kézi régiók, szemkörök, tartalék.
fn bejegyzes(puffer: &VorosszemPuffer) -> String {
    let mut ertek = String::from("redeye=1");
    for regio in &puffer.regiok {
        if let Some(hex) = rect64_kodol(*regio) {
            ertek.push(',');
            ertek.push_str(&hex);
        }
    }
    for kor in &puffer.korok {
        if let Some(eye64) = eye64_kodol(*kor) {
            ertek.push(',');
            ertek.push_str(&eye64);
        }
    }
    if puffer.teljes_kep {
        ertek.push_str(",autofull64()");
    }
    ertek.push(';');
    ertek
}

/// A puffer bejegyzését a meglévő `redeye` réteg helyére teszi, a
/// továbbiakat eldobja; réteg híján a lánc végére fűzi.
fn lanc_pufferrel(lanc: &str, puffer: &VorosszemPuffer) -> String {
    let uj = bejegyzes(puffer);
    let mut eredmeny = String::new();
    let mut cserelve = false;
    for tag in lanc.split_inclusive(';') {
        let tartalom = tag.strip_suffix(';').unwrap_or(tag);
        let nev = tartalom
            .split_once('=')
            .map_or(tartalom, |(nev, _)| nev)
            .trim();
        if nev == "redeye" {
            if !cserelve {
                eredmeny.push_str(&uj);
                cserelve = true;
            }
        } else {
            eredmeny.push_str(tag);
        }
    }
    if !cserelve {
        if !eredmeny.is_empty() && !eredmeny.ends_with(';') {
            eredmeny.push(';');
        }
        eredmeny.push_str(&uj);
    }
    eredmeny
}

impl Szerkeszto {
    pub(crate) fn vorosszem_puffer(&self) -> &VorosszemPuffer {
        &self.vorosszem
    }

    /// Van-e mentett kiegyenesítés a láncban: ilyenkor a PicasaPy előbb
    /// Info ablakkal figyelmeztet, és a panel csak az OK után nyílik.
    pub(crate) fn van_kiegyenesites(&self) -> bool {
        self.lanc.split(';').any(|tag| {
            tag.split_once('=')
                .is_some_and(|(nev, _)| nev.trim() == "tilt")
        })
    }

    pub(crate) fn vorosszem_figyelmeztetes(&mut self, nyitva: bool) {
        self.vorosszem.figyelmeztetes = nyitva;
    }

    /// Az eszköz megnyitása: mentett kézi régiók a pufferbe, az automatikus
    /// keresés elindul. A kép a keresés eredményéig változatlan: a hívó a
    /// mentett láncot rendereli előnézetként, ini nem íródik.
    pub(crate) fn vorosszem_nyitas(&mut self) -> VorosszemKeres {
        let sorszam = self.vorosszem.keres_sorszam;
        self.vorosszem = VorosszemPuffer {
            regiok: mentett_regiok(&self.lanc),
            keres_sorszam: sorszam,
            // az Előnézet állását csak a gombja írja, mint a PicasaPy redeyeHideOutlines értékét
            keretek_rejtve: self.vorosszem.keretek_rejtve,
            ..VorosszemPuffer::default()
        };
        self.verzio = self.verzio.wrapping_add(1);
        self.vorosszem_keres_inditasa()
    }

    /// Az Automatikus gomb: a keresés (újra)futtatása háttérszálon.
    pub(crate) fn vorosszem_auto(&mut self) -> VorosszemKeres {
        self.vorosszem_keres_inditasa()
    }

    fn vorosszem_keres_inditasa(&mut self) -> VorosszemKeres {
        self.vorosszem.keres_sorszam = self.vorosszem.keres_sorszam.wrapping_add(1);
        self.vorosszem.keres_lanc = Some(self.lanc.clone());
        self.vorosszem.keres_crop = Some(self.crop.clone());
        self.vorosszem.auto_ujra = false;
        VorosszemKeres {
            sorszam: self.vorosszem.keres_sorszam,
            lanc: self.lanc.clone(),
            crop: self.crop.clone(),
        }
    }

    /// A háttérkeresés eredményének átvétele. Elavult eredmény (lapozás,
    /// kilépés, lánc- vagy vágásváltozás közben érkezett) eldobódik, a
    /// puffer változatlan marad.
    pub(crate) fn vorosszem_auto_eredmeny(
        &mut self,
        sorszam: u64,
        eredmeny: VorosszemAutoEredmeny,
    ) -> Option<String> {
        if sorszam != self.vorosszem.keres_sorszam
            || self.aktiv_eszkoz != "redeye"
            || self.vorosszem.keres_lanc.as_deref() != Some(self.lanc.as_str())
            || self.vorosszem.keres_crop.as_ref() != Some(&self.crop)
        {
            return None;
        }
        self.vorosszem.talalt = eredmeny.talalt;
        self.vorosszem.teljes_kep = eredmeny.korok.is_none();
        self.vorosszem.korok = eredmeny.korok.unwrap_or_default();
        self.vorosszem.felismeresi_meret = Some(eredmeny.felismeresi_meret);
        self.vorosszem.megjelenesi_meret = Some(eredmeny.megjelenesi_meret);
        self.vorosszem.szem_megjelenes = eredmeny.szem_megjelenes;
        self.vorosszem.auto_ujra = false;
        self.vorosszem.alaphelyzet_uzenet = false;
        self.verzio = self.verzio.wrapping_add(1);
        Some(lanc_pufferrel(&self.lanc, &self.vorosszem))
    }

    /// Kézzel húzott téglalap a pufferbe. A húzás a megjelenített kép
    /// normált koordinátáiban érkezik, és a felismerési kép koordinátáira
    /// számolódik vissza (PicasaPy `_redeye_region_in_eye_coordinates`),
    /// így vágott és kiegyenesített képen is a helyére kerül. A nulla
    /// méretű kijelölés néma no-op; a fordított húzás normalizálódik.
    pub(crate) fn vorosszem_regio_hozzaadasa(
        &mut self,
        x: f64,
        y: f64,
        szel: f64,
        mag: f64,
    ) -> Option<String> {
        let bal = x.min(x + szel).clamp(0.0, 1.0);
        let felso = y.min(y + mag).clamp(0.0, 1.0);
        let jobb = x.max(x + szel).clamp(0.0, 1.0);
        let also = y.max(y + mag).clamp(0.0, 1.0);
        if !(jobb > bal && also > felso) {
            return None;
        }
        let inverz = matrix_inverze(self.vorosszem.szem_megjelenes)?;
        let (felismeresi, megjelenesi) = self.vorosszem.meretek();
        let regio = teglalap_vetitese(
            VagasKeret {
                bal,
                felso,
                jobb,
                also,
            },
            inverz,
            megjelenesi,
            felismeresi,
        );
        if !(regio.jobb > regio.bal && regio.also > regio.felso) {
            return None;
        }
        self.vorosszem.regiok.push(regio);
        self.verzio = self.verzio.wrapping_add(1);
        Some(lanc_pufferrel(&self.lanc, &self.vorosszem))
    }

    /// A ponton lévő keret törlése; átfedésnél a legfelül rajzolt nyer:
    /// előbb a legutóbbi kézi keret, utána az automatikus. Automatikus
    /// keret törlése után az Automatikus gomb újra él.
    pub(crate) fn vorosszem_regio_torlese(&mut self, x: f64, y: f64) -> Option<String> {
        let benne = |keret: &VagasKeret| {
            keret.jobb > keret.bal
                && keret.also > keret.felso
                && keret.bal <= x
                && x <= keret.jobb
                && keret.felso <= y
                && y <= keret.also
        };
        if let Some(index) = self.vorosszem.kezi_keretek().iter().rposition(benne) {
            self.vorosszem.regiok.remove(index);
        } else {
            let index = self.vorosszem.auto_keretek().iter().rposition(benne)?;
            self.vorosszem.korok.remove(index);
            self.vorosszem.auto_ujra = true;
        }
        self.verzio = self.verzio.wrapping_add(1);
        Some(lanc_pufferrel(&self.lanc, &self.vorosszem))
    }

    /// Alaphelyzet: minden automatikus és kézi javítás visszavétele a
    /// pufferben; az Automatikus gomb újra alkalmazhatja az automatikát.
    pub(crate) fn vorosszem_alaphelyzet(&mut self) -> Option<String> {
        if !self.vorosszem.alaphelyzet_elerheto() {
            return None;
        }
        self.vorosszem.regiok.clear();
        self.vorosszem.korok.clear();
        self.vorosszem.teljes_kep = false;
        self.vorosszem.felismeresi_meret = None;
        self.vorosszem.megjelenesi_meret = None;
        self.vorosszem.szem_megjelenes = AZONOSSAG;
        self.vorosszem.talalt = -1;
        self.vorosszem.auto_ujra = true;
        self.vorosszem.alaphelyzet_uzenet = true;
        self.verzio = self.verzio.wrapping_add(1);
        Some(lanc_pufferrel(&self.lanc, &self.vorosszem))
    }

    /// Az Előnézet gomb a kijelölőkeretek rajzát kapcsolja, a javítást nem.
    pub(crate) fn vorosszem_keretek_kapcsolasa(&mut self) {
        self.vorosszem.keretek_rejtve = !self.vorosszem.keretek_rejtve;
    }

    /// Alkalmaz: a puffer bejegyzése a láncba kerül, egy visszavonási
    /// lépéssel. Régió nélkül nincs mit alkalmazni, mint a PicasaPyban.
    /// A hívó ment és renderel, mint a többi műveletnél.
    pub(crate) fn vorosszem_alkalmazasa(&mut self) -> bool {
        if self.vorosszem.regio_darab() == 0 {
            return false;
        }
        let uj_lanc = lanc_pufferrel(&self.lanc, &self.vorosszem);
        self.vorosszem_puffer_torlese();
        self.rogzit(uj_lanc, "Vörösszem".to_owned());
        true
    }

    /// Mégse: a puffer eldobása, a mentett lánc érintetlen. A folyamatban
    /// lévő keresés eredménye ezután elavultként eldobódik.
    pub(crate) fn vorosszem_megse(&mut self) {
        self.vorosszem_puffer_torlese();
        self.verzio = self.verzio.wrapping_add(1);
    }

    /// Képváltás és bezárás a puffert is eldobja; a keresési sorszám nő,
    /// hogy a késve érkező eredmény ne találhasson újra egyező számot.
    pub(crate) fn vorosszem_puffer_torlese(&mut self) {
        let sorszam = self.vorosszem.keres_sorszam.wrapping_add(1);
        self.vorosszem = VorosszemPuffer {
            keres_sorszam: sorszam,
            keretek_rejtve: self.vorosszem.keretek_rejtve,
            ..VorosszemPuffer::default()
        };
    }

    /// Videón és olvashatatlan képen nincs mit szerkeszteni: a lapozáskor nyitva hagyott eszközt a
    /// Mégse és az Esc ilyenkor is bezárja.
    pub(crate) fn eszkoz_bezarasa_forras_nelkul(&mut self) {
        self.vorosszem_megse();
        self.aktiv_eszkoz.clear();
    }
}

#[cfg(test)]
#[path = "szerkeszto_vorosszem_tesztek.rs"]
mod tesztek;
