//! A Picasa `.tpl` parancsnyelve: parszolás és `<%var%>` / `<%if%>` motor (#991).
//!
//! A `.tpl` fájlok soronkénti, `#`-tel megjegyzéssel ellátható parancsnyelvet
//! használnak (`define`, `include`, `loop`, `targetloop`, `copy`), míg a
//! beillesztett HTML/XML állományokban `<%valtozoNev%>` behelyettesítés és
//! `<%if [!]valtozoNev%>...<%endif%>` feltétel működik.

use std::collections::HashMap;

/// A `.tpl` fájl egy végrehajtható parancsa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Parancs {
    /// `define valtozo ertek` - az utolsó definíció nyer ugyanarra a névre.
    Define { nev: String, ertek: String },
    /// `include fajlnev` - HTML/XML fájl beillesztése az aktuális változókkal.
    Include(String),
    /// `loop fajlnev [extra...]` - képenkénti ismétlés az eredménypufferbe.
    Loop { fajl: String, extra: Vec<String> },
    /// `targetloop cel_tpl cel_include [...]` - külön céloldalak képenként.
    TargetLoop {
        cel_tpl: String,
        cel_include: String,
    },
    /// `copy forras [cel]` - fájl vagy mappa rekurzív másolása.
    Copy { forras: String, cel: Option<String> },
}

/// `#templatefile -v "..." -n "..." -d "..."` fejléc metaadatai.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SablonFejlec {
    pub(crate) verzio: String,
    pub(crate) nev: String,
    pub(crate) leiras: String,
}

/// Whitespace-alapú tokenizálás idézőjeles láncok támogatásával.
/// A backslash itt literál karakter (pl. `copy assets\`).
fn tokenizal(sor: &str) -> Vec<String> {
    let mut tokenek = Vec::new();
    let mut i = 0;
    let bajtok = sor.as_bytes();
    while i < bajtok.len() {
        while i < bajtok.len() && bajtok[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bajtok.len() {
            break;
        }
        if bajtok[i] == b'"' {
            i += 1;
            let start = i;
            while i < bajtok.len() && bajtok[i] != b'"' {
                i += 1;
            }
            tokenek.push(sor[start..i].to_owned());
            if i < bajtok.len() && bajtok[i] == b'"' {
                i += 1;
            }
        } else {
            let start = i;
            while i < bajtok.len() && !bajtok[i].is_ascii_whitespace() {
                i += 1;
            }
            tokenek.push(sor[start..i].to_owned());
        }
    }
    tokenek
}

/// A `#templatefile -v ... -n ... -d ...` fejléc kiolvasása.
pub(crate) fn fejlec_ertelmez(szoveg: &str) -> SablonFejlec {
    for sor in szoveg.lines() {
        let vagott = sor.trim();
        if let Some(maradek) = vagott.strip_prefix("#templatefile") {
            let tokenek = tokenizal(maradek);
            let mut fejlec = SablonFejlec::default();
            let mut it = tokenek.into_iter();
            while let Some(kapcsolo) = it.next() {
                match kapcsolo.as_str() {
                    "-v" => fejlec.verzio = it.next().unwrap_or_default(),
                    "-n" => fejlec.nev = it.next().unwrap_or_default(),
                    "-d" => fejlec.leiras = it.next().unwrap_or_default(),
                    _ => {}
                }
            }
            return fejlec;
        }
    }
    SablonFejlec::default()
}

/// Egy `.tpl` fájl sorainak parancslista alakba fordítása.
pub(crate) fn parancsok_ertelmez(szoveg: &str) -> Result<Vec<Parancs>, String> {
    let mut parancsok = Vec::new();
    for nyers_sor in szoveg.lines() {
        let sor = nyers_sor.trim();
        if sor.is_empty() || sor.starts_with('#') {
            continue;
        }
        let tokenek = tokenizal(sor);
        let Some((kulcsszo, argok)) = tokenek.split_first() else {
            continue;
        };
        parancsok.push(egy_parancs(kulcsszo, argok, nyers_sor)?);
    }
    Ok(parancsok)
}

fn egy_parancs(kulcsszo: &str, argok: &[String], nyers_sor: &str) -> Result<Parancs, String> {
    match kulcsszo {
        "define" => {
            if argok.len() < 2 {
                return Err(format!("a define legalabb 2 parametert var: {nyers_sor}"));
            }
            Ok(Parancs::Define {
                nev: argok[0].clone(),
                ertek: argok[1..].join(" "),
            })
        }
        "include" => {
            if argok.len() != 1 {
                return Err(format!("az include pontosan 1 fájlnevet vár: {nyers_sor}"));
            }
            Ok(Parancs::Include(argok[0].clone()))
        }
        "loop" => {
            let Some((elso, tobbi)) = argok.split_first() else {
                return Err(format!("a loop legalabb 1 parametert var: {nyers_sor}"));
            };
            Ok(Parancs::Loop {
                fajl: elso.clone(),
                extra: tobbi.to_vec(),
            })
        }
        "targetloop" => {
            if argok.len() < 2 {
                return Err(format!(
                    "a targetloop legalabb 2 parametert var: {nyers_sor}"
                ));
            }
            Ok(Parancs::TargetLoop {
                cel_tpl: argok[0].clone(),
                cel_include: argok[1].clone(),
            })
        }
        "copy" => {
            let Some((forras, tobbi)) = argok.split_first() else {
                return Err(format!("a copy legalabb 1 parametert var: {nyers_sor}"));
            };
            Ok(Parancs::Copy {
                forras: forras.clone(),
                cel: tobbi.first().cloned(),
            })
        }
        _ => Err(format!(
            "ismeretlen .tpl parancs: '{kulcsszo}' ({nyers_sor})"
        )),
    }
}

fn igaz_e(ertek: Option<&String>) -> bool {
    let Some(s) = ertek else {
        return false;
    };
    !matches!(s.trim().to_ascii_lowercase().as_str(), "" | "0" | "false")
}

fn szo_karakter(bajt: u8) -> bool {
    bajt.is_ascii_alphanumeric() || bajt == b'_'
}

/// Megkeresi a `<%if [!]nev%>` nyitót a `szoveg[kezdet..]` szeletben.
/// Visszaadja: `(nyito_eleje, nyito_vege, tagadas, valtozo_nev)`.
fn kovetkezo_if(szoveg: &str, mut kezdet: usize) -> Option<(usize, usize, bool, String)> {
    while let Some(rel) = szoveg[kezdet..].find("<%if") {
        let nyito = kezdet + rel;
        let mut i = nyito + 4;
        let bajtok = szoveg.as_bytes();
        let van_szokoz = i < bajtok.len() && bajtok[i].is_ascii_whitespace();
        if !van_szokoz {
            kezdet = nyito + 4;
            continue;
        }
        while i < bajtok.len() && bajtok[i].is_ascii_whitespace() {
            i += 1;
        }
        let tagadas = i < bajtok.len() && bajtok[i] == b'!';
        if tagadas {
            i += 1;
        }
        let nev_eleje = i;
        while i < bajtok.len() && szo_karakter(bajtok[i]) {
            i += 1;
        }
        if i > nev_eleje && szoveg[i..].starts_with("%>") {
            return Some((nyito, i + 2, tagadas, szoveg[nev_eleje..i].to_owned()));
        }
        kezdet = nyito + 4;
    }
    None
}

const ENDIF_JELOLO: &str = "<%endif%>";

/// Megkeresi a páros `<%endif%>` kezdete pozíciót, beágyazott `<%if%>` párokkal.
fn paros_endif(szoveg: &str, mut kurzor: usize) -> Option<usize> {
    let mut melyseg = 1usize;
    while kurzor < szoveg.len() {
        let kov_if = kovetkezo_if(szoveg, kurzor);
        let kov_end = szoveg[kurzor..].find(ENDIF_JELOLO).map(|r| kurzor + r);
        match (kov_if, kov_end) {
            (_, None) => return None,
            (Some((if_pos, if_end, _, _)), Some(end_pos)) if if_pos < end_pos => {
                melyseg += 1;
                kurzor = if_end;
            }
            (_, Some(end_pos)) => {
                melyseg -= 1;
                if melyseg == 0 {
                    return Some(end_pos);
                }
                kurzor = end_pos + ENDIF_JELOLO.len();
            }
        }
    }
    None
}

/// `<%if [!]nev%>...<%endif%>` feltételek rekurzív kiértékelése.
pub(crate) fn feltetelek_kiertekel(szoveg: &str, valtozok: &HashMap<String, String>) -> String {
    let mut ki = String::with_capacity(szoveg.len());
    let mut poz = 0;
    while let Some((nyito, belso_eleje, tagadas, nev)) = kovetkezo_if(szoveg, poz) {
        ki.push_str(&szoveg[poz..nyito]);
        let Some(vege) = paros_endif(szoveg, belso_eleje) else {
            ki.push_str(&szoveg[nyito..]);
            return ki;
        };
        let belso = &szoveg[belso_eleje..vege];
        if igaz_e(valtozok.get(&nev)) != tagadas {
            ki.push_str(&feltetelek_kiertekel(belso, valtozok));
        }
        poz = vege + ENDIF_JELOLO.len();
    }
    ki.push_str(&szoveg[poz..]);
    ki
}

/// HTML/XML entitás-védelem a felhasználói szövegekre (Python `html.escape(..., quote=True)`).
pub(crate) fn vedett(ertek: &str) -> String {
    let mut ki = String::with_capacity(ertek.len());
    for kar in ertek.chars() {
        match kar {
            '&' => ki.push_str("&amp;"),
            '<' => ki.push_str("&lt;"),
            '>' => ki.push_str("&gt;"),
            '"' => ki.push_str("&quot;"),
            '\'' => ki.push_str("&#x27;"),
            c => ki.push(c),
        }
    }
    ki
}

/// `<%nev%>` változók behelyettesítése `vedett` alakban.
pub(crate) fn valtozok_behelyettesit(szoveg: &str, valtozok: &HashMap<String, String>) -> String {
    let mut ki = String::with_capacity(szoveg.len());
    let mut poz = 0;
    while let Some(rel) = szoveg[poz..].find("<%") {
        let nyito = poz + rel;
        ki.push_str(&szoveg[poz..nyito]);
        let mut i = nyito + 2;
        let bajtok = szoveg.as_bytes();
        let nev_eleje = i;
        while i < bajtok.len() && szo_karakter(bajtok[i]) {
            i += 1;
        }
        if i > nev_eleje && szoveg[i..].starts_with("%>") {
            let nev = &szoveg[nev_eleje..i];
            if nev == "endif" {
                ki.push_str(ENDIF_JELOLO);
            } else if let Some(ertek) = valtozok.get(nev) {
                ki.push_str(&vedett(ertek));
            }
            poz = i + 2;
        } else {
            ki.push_str("<%");
            poz = nyito + 2;
        }
    }
    ki.push_str(&szoveg[poz..]);
    ki
}

/// A feltételek kiértékelése, majd a változók behelyettesítése.
pub(crate) fn renderel_szoveg(szoveg: &str, valtozok: &HashMap<String, String>) -> String {
    let felteteles = feltetelek_kiertekel(szoveg, valtozok);
    valtozok_behelyettesit(&felteteles, valtozok)
}
