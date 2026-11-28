use crate::effektek;
use std::collections::HashMap;

const MERETEK: [(u32, u32); 4] = [(0, 0), (0, 5), (5, 0), (1, 1)];

#[derive(Default)]
struct ParameterKeszletek {
    alap: Option<Vec<String>>,
    nem_alap: Option<Vec<String>>,
}

fn rogzitett_parameterek() -> Result<HashMap<String, ParameterKeszletek>, String> {
    let adatok =
        serde_json::from_str::<serde_json::Value>(include_str!("../../../elvarasok/JEGYZEK.json"))
            .map_err(|hiba| format!("Hibás az effektelvárások JSON-ja: {hiba}"))?;
    let esetek = adatok
        .get("effekt_esetek")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "Hiányzik az effekt_esetek lista".to_owned())?;

    let mut parameterek: HashMap<String, ParameterKeszletek> = HashMap::new();
    for (index, eset) in esetek.iter().enumerate() {
        let azon = eset
            .get("azonosito")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("ismeretlen eset");
        let effekt = eset
            .get("effekt")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("Hiányzik az effekt mező: {azon} (#{index})"))?;
        let keszlet = eset
            .get("paramkeszlet")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("Hiányzik a paramkeszlet mező: {azon} (#{index})"))?;
        let ertekek = eset
            .get("parameterek")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("Hiányzik a parameterek mező: {azon} (#{index})"))?;
        let ertekek: Vec<String> = ertekek
            .iter()
            .map(|ertek| ertek.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or_else(|| format!("Nem szöveges paraméter van benne: {azon} (#{index})"))?;
        let keszletek = parameterek.entry(effekt.to_owned()).or_default();
        let cel = if keszlet == "alap" {
            &mut keszletek.alap
        } else {
            &mut keszletek.nem_alap
        };
        if cel.is_none() {
            *cel = Some(ertekek);
        }
    }
    Ok(parameterek)
}

#[test]
fn minden_effekt_ures_kepekre_is_ures_kimenetet_ad() {
    let mut hibak = Vec::new();
    let rogzitett = match rogzitett_parameterek() {
        Ok(rogzitett) => rogzitett,
        Err(hiba) => {
            hibak.push(hiba);
            HashMap::new()
        }
    };

    for (nev, _, alkalmaz) in effektek::JEGYZEK {
        let parameterkeszletek = [
            (
                "alap",
                rogzitett
                    .get(*nev)
                    .and_then(|keszletek| keszletek.alap.clone())
                    .unwrap_or_default(),
            ),
            (
                "rögzített",
                rogzitett
                    .get(*nev)
                    .and_then(|keszletek| keszletek.nem_alap.clone())
                    .or_else(|| {
                        rogzitett
                            .get(*nev)
                            .and_then(|keszletek| keszletek.alap.clone())
                    })
                    .unwrap_or_default(),
            ),
        ];
        for (keszlet_nev, parameterek) in &parameterkeszletek {
            for (szelesseg, magassag) in MERETEK {
                let kep =
                    image::RgbImage::from_pixel(szelesseg, magassag, image::Rgb([81, 139, 204]));
                let eredmeny = std::panic::catch_unwind(|| alkalmaz(&kep, parameterek));
                let nevjegy = format!(
                    "effekt={nev}, paraméterkészlet={keszlet_nev}, méret={szelesseg}x{magassag}"
                );

                match eredmeny {
                    Err(_) => hibak.push(format!("{nevjegy}: pánik")),
                    Ok(Err(hiba)) if szelesseg == 0 || magassag == 0 => {
                        hibak.push(format!("{nevjegy}: hiba: {hiba}"));
                    }
                    Ok(Ok(kimenet)) if szelesseg == 0 || magassag == 0 => {
                        if kimenet.dimensions() != (szelesseg, magassag) {
                            hibak.push(format!(
                                "{nevjegy}: a kimenet mérete {:?}",
                                kimenet.dimensions()
                            ));
                        }
                    }
                    Ok(_) => {}
                }
            }
        }
    }

    assert!(
        hibak.is_empty(),
        "Üres képes effektpróba hibái:\n{}",
        hibak.join("\n")
    );
}
