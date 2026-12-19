//! A Vágás panel képarány-listája (#552): a beépített tételek aránya és az egyéni arányok, a
//! PicasaPy `EditorPanelCropState.qml` és `custom_aspect_ratios.py` szerint.

use self::json::{ertelmez, szoveg_kiirasa, Json};

/// A beépített tételek száma a listában (Kézi, Jelenlegi méretarány és 11 rögzített arány).
pub(crate) const BEEPITETT_DARAB: usize = 13;
/// A beállításfájl kulcsa; a PicasaPy `crop/customAspectRatios` kulcsával azonos.
pub(crate) const KULCS_EGYENI_ARANYOK: &str = "crop/customAspectRatios";
/// A PicasaPy `crop/lastRatioKey` kulcsa.
pub(crate) const KULCS_UTOLSO_ARANY: &str = "crop/lastRatioKey";

/// A PicasaPy képarány-listájának tartós kulcsai, sorrendben.
pub(crate) const BEEPITETT_KULCSOK: [&str; BEEPITETT_DARAB] = [
    "Manual",
    "CurrentRatio",
    "5x8m",
    "9x13m",
    "10x15m",
    "Crop13x18m",
    "::Crop20x25m",
    "::A4",
    "Square",
    "Desktop4x3",
    "Widescreen",
    "HDTV16x9",
    "WideFrame",
];

/// A beépített tételek arányai a lista sorrendjében. A 0 a Kézi (nincs rögzített arány), a -1 a
/// Jelenlegi méretarány (a kép saját aránya); a többi arány szélesség/magasság.
const BEEPITETT_ARANYOK: [f64; BEEPITETT_DARAB] = [
    0.0,
    -1.0,
    8.0 / 5.0,
    13.0 / 9.0,
    15.0 / 10.0,
    18.0 / 13.0,
    25.0 / 20.0,
    297.0 / 210.0,
    1.0,
    4.0 / 3.0,
    16.0 / 10.0,
    16.0 / 9.0,
    5.0 / 3.0,
];

/// A törlés megerősítésének "Ne kérdezze meg újra" jelölője; a PicasaPy `confirm/<kulcs>/remember`
/// kulcsával azonos.
pub(crate) const KULCS_TORLES_KIHAGYASA: &str = "confirm/deleteCustomAspectRatio/remember";

/// Legkisebb elfogadott méret az egyéni arány párbeszédében (PicasaPy `minDimension`).
pub(crate) const LEGKISEBB_MERET: f64 = 0.01;

/// Egy felhasználói egyéni képarány: név és méretek (mértékegység nélkül, csak az arányuk számít).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EgyeniArany {
    pub(crate) nev: String,
    pub(crate) szelesseg: f64,
    pub(crate) magassag: f64,
}

impl EgyeniArany {
    /// A listában látható felirat: `<szélesség> x <magasság>   <név>`.
    pub(crate) fn felirat(&self) -> String {
        format!("{} x {}   {}", self.szelesseg, self.magassag, self.nev)
    }

    /// A PicasaPy `custom:<név>:<szélesség>x<magasság>` tartós kulcsa.
    pub(crate) fn kulcs(&self) -> String {
        format!("custom:{}:{}x{}", self.nev, self.szelesseg, self.magassag)
    }
}

/// A kiválasztott tétel aránya a PicasaPy `currentAspect` képlete szerint: 0 a Kézi, a 0 és 1
/// közötti arányt megfordítja (a jelenlegi méretarányt is), a Forgatás újra megfordítja.
pub(crate) fn kivalasztott_arany(
    index: usize,
    forgatva: bool,
    forras: (u32, u32),
    egyeni: &[EgyeniArany],
) -> f64 {
    let utolso = BEEPITETT_DARAB + egyeni.len() - 1;
    let index = index.min(utolso);
    let alap = if index < BEEPITETT_DARAB {
        BEEPITETT_ARANYOK[index]
    } else {
        let arany = &egyeni[index - BEEPITETT_DARAB];
        arany.szelesseg / arany.magassag
    };
    if alap == 0.0 {
        return 0.0;
    }
    let nyers = if alap < 0.0 {
        f64::from(forras.0.max(1)) / f64::from(forras.1.max(1))
    } else {
        alap
    };
    let fekvo = if nyers < 1.0 { 1.0 / nyers } else { nyers };
    if forgatva {
        1.0 / fekvo
    } else {
        fekvo
    }
}

/// Az egyéni arány párbeszédének egy méretmezője a PicasaPy `parseDimension` szerint: a vessző
/// pontnak számít, a méret véges és legalább `LEGKISEBB_MERET`. Hibás vagy üres szövegre `None`.
pub(crate) fn meret_ertelmezese(szoveg: &str) -> Option<f64> {
    let ertek: f64 = szoveg.replace(',', ".").parse().ok()?;
    (ertek.is_finite() && ertek >= LEGKISEBB_MERET).then_some(ertek)
}

/// A méretmező szűrője: csak számjegy és egy tizedesjel (pont vagy vessző) marad, mint a PicasaPy
/// `^[0-9]*[.,]?[0-9]*$` ellenőrzőjénél, ahol a tiltott billentyű el sem jut a mezőbe.
pub(crate) fn meret_szurese(szoveg: &str) -> String {
    let mut van_tizedesjel = false;
    szoveg
        .chars()
        .filter(|karakter| match karakter {
            '0'..='9' => true,
            '.' | ',' if !van_tizedesjel => {
                van_tizedesjel = true;
                true
            }
            _ => false,
        })
        .collect()
}

/// A beállításfájlból olvasott JSON feldolgozása. Hiányzó vagy sérült bemenetre üres lista: egy
/// hibás beállítás nem ejtheti el a programot, legfeljebb az egyéni arányok tűnnek el.
pub(crate) fn egyeni_aranyok_olvasasa(nyers: Option<&str>) -> Vec<EgyeniArany> {
    let Some(Json::Tomb(elemek)) = nyers.and_then(ertelmez) else {
        return Vec::new();
    };
    elemek
        .iter()
        .filter_map(|elem| {
            let nev = elem.mezo("name")?.szoveg()?;
            let szelesseg = elem.mezo("width")?.szam()?;
            let magassag = elem.mezo("height")?.szam()?;
            let ervenyes = !nev.trim().is_empty() && szelesseg > 0.0 && magassag > 0.0;
            ervenyes.then(|| EgyeniArany {
                nev: nev.to_owned(),
                szelesseg,
                magassag,
            })
        })
        .collect()
}

/// A lista JSON szövege a beállításfájlba, a PicasaPy `serialize_custom_aspect_ratios` alakjában.
pub(crate) fn egyeni_aranyok_szovege(lista: &[EgyeniArany]) -> String {
    let elemek: Vec<String> = lista
        .iter()
        .map(|arany| {
            format!(
                "{{\"name\": {}, \"width\": {:?}, \"height\": {:?}}}",
                szoveg_kiirasa(&arany.nev),
                arany.szelesseg,
                arany.magassag
            )
        })
        .collect();
    format!("[{}]", elemek.join(", "))
}

/// Új egyéni arány a lista végére. Érvénytelen méretet vagy üres nevet csendben elutasít, a pontos
/// duplikátumot (név és méretek) nem veszi fel kétszer.
pub(crate) fn egyeni_arany_felvetele(
    lista: &[EgyeniArany],
    szelesseg: f64,
    magassag: f64,
    nev: &str,
) -> Vec<EgyeniArany> {
    let nev = nev.trim();
    let ervenyes = !nev.is_empty()
        && szelesseg.is_finite()
        && magassag.is_finite()
        && szelesseg > 0.0
        && magassag > 0.0;
    let mut uj = lista.to_vec();
    let van_mar = lista
        .iter()
        .any(|a| a.nev == nev && a.szelesseg == szelesseg && a.magassag == magassag);
    if ervenyes && !van_mar {
        uj.push(EgyeniArany {
            nev: nev.to_owned(),
            szelesseg,
            magassag,
        });
    }
    uj
}

/// Az egyéni arány törlése: a név és a két méret együtt azonosítja.
pub(crate) fn egyeni_arany_torlese(
    lista: &[EgyeniArany],
    nev: &str,
    szelesseg: f64,
    magassag: f64,
) -> Vec<EgyeniArany> {
    lista
        .iter()
        .filter(|a| !(a.nev == nev && a.szelesseg == szelesseg && a.magassag == magassag))
        .cloned()
        .collect()
}

#[path = "vagas_arany_json.rs"]
mod json;

#[cfg(test)]
#[path = "vagas_arany_tesztek.rs"]
mod tesztek;
