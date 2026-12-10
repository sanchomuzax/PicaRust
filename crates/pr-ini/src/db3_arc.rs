//! A db3 arcainak átvétele a `.picasa.ini`-be a PicasaPy `arcatvetel.py` szerint: csak a még
//! hiányzó téglalap-régiók kerülnek be, a meglévő `faces=` szöveg változatlan marad.

use crate::db3_atvetel::{atveendo_arcok, Db3Foto, FRVERSION};
use crate::db3_formatum::meglevo_rectek;
use crate::{IniDocument, IniError};

const KONTAKT_SZAKASZ: &str = "Contacts2";

/// A `[Contacts2]` bejegyzés azonosítója az adott nevű személyre ebben a dokumentumban.
fn kontakt_azonosito(dokumentum: &IniDocument, nev: &str) -> Option<String> {
    let szakasz = dokumentum.section(KONTAKT_SZAKASZ)?;
    szakasz
        .items()
        .find(|(_, ertek)| {
            let mezok: Vec<&str> = ertek.split(';').collect();
            mezok.len() == 3 && mezok[0] == nev
        })
        .map(|(azonosito, _)| azonosito.to_owned())
}

fn kontakt_biztositva(
    dokumentum: IniDocument,
    azonosito: &str,
    nev: &str,
) -> Result<IniDocument, IniError> {
    let letezik = dokumentum.section(KONTAKT_SZAKASZ).is_some_and(|szakasz| {
        szakasz
            .items()
            .any(|(van, _)| crate::python_casefold_eq(van, azonosito))
    });
    if letezik {
        return Ok(dokumentum);
    }
    dokumentum.ertek_beallitva(KONTAKT_SZAKASZ, azonosito, &format!("{nev};;"))
}

/// Az arcok átvétele egy fotóra; `None`, ha nincs mit írni.
pub(crate) fn arcok_atvetele(
    dokumentum: &IniDocument,
    foto: &Db3Foto,
    uj_azonosito: &mut dyn FnMut() -> String,
) -> Result<Option<IniDocument>, IniError> {
    let mut atveendo = atveendo_arcok(&foto.arcok).peekable();
    if atveendo.peek().is_none() {
        return Ok(None);
    }
    let nyers = dokumentum
        .section(&foto.nev)
        .and_then(|szakasz| szakasz.get("faces"))
        .map(str::to_owned);
    let mut foglalt = nyers.as_deref().map(meglevo_rectek).unwrap_or_default();
    let mut eredmeny = dokumentum.clone();
    let mut uj_arcok: Vec<String> = Vec::new();
    for arc in atveendo {
        if foglalt.contains(&arc.rect) {
            continue;
        }
        let azonosito = match kontakt_azonosito(&eredmeny, &arc.nev) {
            Some(azonosito) => azonosito,
            None => {
                let azonosito = uj_azonosito();
                eredmeny = kontakt_biztositva(eredmeny, &azonosito, &arc.nev)?;
                azonosito
            }
        };
        uj_arcok.push(format!("rect64({}),{azonosito}", arc.rect));
        foglalt.push(arc.rect.clone());
    }
    if uj_arcok.is_empty() {
        return Ok(None);
    }
    let uj_resz = uj_arcok.join(";");
    let ertek = match nyers.as_deref() {
        Some(nyers) if !nyers.is_empty() => {
            let elvalaszto = if nyers.ends_with(';') { "" } else { ";" };
            format!("{nyers}{elvalaszto}{uj_resz}")
        }
        _ => uj_resz,
    };
    let eredmeny = eredmeny.ertek_beallitva(&foto.nev, "faces", &ertek)?;
    eredmeny
        .ertek_beallitva("Picasa", "frversion", FRVERSION)
        .map(Some)
}
