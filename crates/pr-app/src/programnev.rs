//! A felhasználói feliratokban a termék saját nevét jeleníti meg.

/// A PicasaPy-ból kinyert felirat programnév-részeit PicaRust alakra cseréli.
pub(crate) fn felirat(felirat: &str) -> String {
    felirat
        .replace("PicasaPy-", "PicaRust")
        .replace("PicasaPy", "PicaRust")
}

#[cfg(test)]
mod tesztek {
    use super::felirat;
    use std::path::{Path, PathBuf};

    fn forras_felirat_sorai(forras: &str) -> Vec<(usize, String)> {
        let mut talalatok = Vec::new();
        let mut idezetben = false;
        let mut escape = false;
        let mut blokk_komment = 0usize;
        let mut nyers_idezet = None;
        for (sorszam, sor) in forras.lines().enumerate() {
            let bajtok = sor.as_bytes();
            let mut index = 0;
            let mut talalt_a_sorban = false;
            while index < bajtok.len() {
                if let Some(keritesek) = nyers_idezet {
                    if bajtok[index..].starts_with(b"PicasaPy") {
                        talalt_a_sorban = true;
                        index += b"PicasaPy".len();
                    } else if bajtok[index] == b'"'
                        && bajtok[index + 1..]
                            .iter()
                            .take(keritesek)
                            .all(|b| *b == b'#')
                        && bajtok[index + 1..].len() >= keritesek
                    {
                        nyers_idezet = None;
                        index += keritesek + 1;
                    } else {
                        index += 1;
                    }
                    continue;
                }
                if blokk_komment > 0 {
                    if bajtok[index..].starts_with(b"/*") {
                        blokk_komment += 1;
                        index += 2;
                    } else if bajtok[index..].starts_with(b"*/") {
                        blokk_komment -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                    continue;
                }
                if idezetben {
                    if bajtok[index..].starts_with(b"PicasaPy") {
                        talalt_a_sorban = true;
                        index += b"PicasaPy".len();
                    } else if escape {
                        escape = false;
                        index += 1;
                    } else if bajtok[index] == b'\\' {
                        escape = true;
                        index += 1;
                    } else if bajtok[index] == b'"' {
                        idezetben = false;
                        index += 1;
                    } else {
                        index += 1;
                    }
                } else if bajtok[index..].starts_with(b"//") {
                    break;
                } else if bajtok[index..].starts_with(b"/*") {
                    blokk_komment = 1;
                    index += 2;
                } else if bajtok[index] == b'r'
                    || (bajtok[index] == b'b' && bajtok[index..].starts_with(b"br"))
                {
                    let kezdet = if bajtok[index] == b'b' {
                        index + 2
                    } else {
                        index + 1
                    };
                    let mut idezet = kezdet;
                    while bajtok.get(idezet) == Some(&b'#') {
                        idezet += 1;
                    }
                    if bajtok.get(idezet) == Some(&b'"') {
                        nyers_idezet = Some(idezet - kezdet);
                        index = idezet + 1;
                    } else {
                        index += 1;
                    }
                } else if bajtok[index] == b'\'' {
                    // A karakterliterálban szereplő idézőjel nem nyit Rust-szöveget.
                    let mut veg = index + 1;
                    let mut escape = false;
                    while veg < bajtok.len().min(index + 14) {
                        if escape {
                            escape = false;
                        } else if bajtok[veg] == b'\\' {
                            escape = true;
                        } else if bajtok[veg] == b'\'' {
                            veg += 1;
                            break;
                        }
                        veg += 1;
                    }
                    if veg <= bajtok.len() && bajtok.get(veg - 1) == Some(&b'\'') {
                        index = veg;
                    } else {
                        index += 1;
                    }
                } else if bajtok[index] == b'"' {
                    idezetben = true;
                    index += 1;
                } else {
                    index += 1;
                }
            }
            if talalt_a_sorban {
                talalatok.push((sorszam + 1, sor.trim().to_owned()));
            }
            // A Rustban a sorvégi visszaperjel a karakterláncot a következő sorban folytatja.
            escape = false;
        }
        talalatok
    }

    fn kivetel_indoka(fajl: &str, sor: &str) -> Option<&'static str> {
        if sor.contains("programnev::felirat(") || sor.contains("crate::programnev::felirat(") {
            return Some("a `felirat` függvény megjelenítés előtt PicaRust névre cseréli a nevet");
        }
        match fajl {
            "src/programnev.rs" if sor.contains(".replace(\"PicasaPy") => {
                Some("a cserefüggvény belső keresőmintája, nem megjelenített szöveg")
            }
            "src/menusor_tabla.rs"
                if [
                    "menuFileAddFolder",
                    "menuFileAddFile",
                    "menuFolderRemoveFromPicasa",
                    "about-picasapy",
                ]
                .iter()
                .any(|azonosito| sor.contains(azonosito)) =>
            {
                Some("a rögzített menüfeliratot a menüsor a `programnev::felirat` hívással rajzolja")
            }
            "src/helyimenu_tabla.rs"
                if [
                    "contextMenuLocateInPicasa",
                    "folderMenuRemoveFromPicasa",
                    "hierMenuRemoveFromPicasa",
                ]
                .iter()
                .any(|azonosito| sor.contains(azonosito)) =>
            {
                Some("a rögzített helyi menüfeliratot a megjelenítés a `programnev::felirat` hívással cseréli")
            }
            "src/gyorsbill_elteresek.rs" if sor.contains("dontes:") => {
                Some("belső eltérésleltár-megjegyzés, nem felületi felirat")
            }
            "src/gyorsbill_tabla.rs" if sor.contains("forras:") => {
                Some("belső forrás- és mérési hivatkozás, nem felületi felirat")
            }
            "src/gyujtemeny_jelszo_szovegek.rs"
                if sor.contains("This only hides the folders inside PicasaPy")
                    || sor.contains("Ez csak a PicasaPy-n belül") =>
            {
                Some("a PicasaPy-ban tárolt rejtettmappa-adatok hatókörét nevezi meg")
            }
            "src/importalas_elonezet.rs" if sor.contains("duplicates already in PicasaPy") => {
                Some("a korábban PicasaPy-ba importált másodpéldányokat írja le")
            }
            "src/importalas_szovegek.rs"
                if [
                    "already imported into PicasaPy",
                    "duplicate in PicasaPy",
                    "duplicates in PicasaPy",
                    "másodpéldány a PicasaPy-ban",
                    "másodpéldányok a PicasaPy-ban",
                    "PicasaPy does not recognize",
                    "A PicasaPy 1 fájlt",
                    "A PicasaPy %d fájlt",
                ]
                .iter()
                .any(|minta| sor.contains(minta)) =>
            {
                Some("az importált PicasaPy-adatok másodpéldányait vagy ismeretlen fájljait jelzi")
            }
            "src/mappakezelo_megerosites_szovegek.rs"
                if [
                    "automatically added to PicasaPy",
                    "PicasaPy nem veszi fel",
                    "Remove from PicasaPy takes the folder",
                    "Eltávolítás a PicasaPy-ból",
                ]
                .iter()
                .any(|minta| sor.contains(minta)) =>
            {
                Some("a PicasaPy mappakezelésének tényleges működését magyarázza")
            }
            _ => None,
        }
    }

    fn forrasban_indokolatlan_felirat(fajl: &str, forras: &str) -> Vec<String> {
        forras_felirat_sorai(forras)
            .into_iter()
            .filter(|(_, sor)| kivetel_indoka(fajl, sor).is_none())
            .map(|(sorszam, sor)| format!("{fajl}:{sorszam}: {sor}"))
            .collect()
    }

    fn tesztforras(fajl: &Path) -> bool {
        fajl.file_name()
            .and_then(|nev| nev.to_str())
            .is_some_and(|nev| nev.contains("_teszt") || nev.contains("_meres"))
    }

    fn forrasok_gyujtese(
        mappa: &Path,
        gyoker: &Path,
        ki: &mut Vec<(String, String)>,
    ) -> Result<(), String> {
        let mut bejegyzesek: Vec<_> = std::fs::read_dir(mappa)
            .map_err(|hiba| format!("a felirati forrásmappa olvasása sikertelen: {hiba}"))?
            .map(|bejegyzes| {
                bejegyzes
                    .map(|bejegyzes| bejegyzes.path())
                    .map_err(|hiba| format!("a forrásbejegyzés olvasása sikertelen: {hiba}"))
            })
            .collect::<Result<_, _>>()?;
        bejegyzesek.sort();
        for ut in bejegyzesek {
            if ut.is_dir() {
                forrasok_gyujtese(&ut, gyoker, ki)?;
            } else if matches!(
                ut.extension().and_then(|k| k.to_str()),
                Some("rs" | "slint")
            ) && !tesztforras(&ut)
            {
                let mut forras = std::fs::read_to_string(&ut)
                    .map_err(|hiba| format!("a felirati forrás olvasása sikertelen: {hiba}"))?;
                if ut.extension().is_some_and(|k| k == "rs") {
                    // A Rust-modulok fájlvégi tesztrésze nem része a felhasználói felületnek.
                    forras = forras
                        .split("#[cfg(test)]")
                        .next()
                        .unwrap_or_default()
                        .to_owned();
                }
                let relativ = ut
                    .strip_prefix(gyoker)
                    .map_err(|hiba| format!("a forrás útvonala hibás: {hiba}"))?
                    .to_string_lossy()
                    .replace('\\', "/");
                ki.push((relativ, forras));
            }
        }
        Ok(())
    }

    fn felirati_forrasok() -> Result<Vec<(String, String)>, String> {
        let gyoker = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut ki = Vec::new();
        for konyvtar in [gyoker.join("ui"), gyoker.join("src")] {
            forrasok_gyujtese(&konyvtar, &gyoker, &mut ki)?;
        }
        Ok(ki)
    }

    #[test]
    fn a_menutablag_feliratai_picarust_nevet_hasznalnak() {
        for hely in crate::menusor::bejar() {
            let felirat = felirat(hely.tetel.magyar);
            assert!(
                !felirat.contains("PicasaPy"),
                "{}: {felirat}",
                hely.tetel.azonosito
            );
        }
        for hely in crate::helyimenu::bejar() {
            let felirat = felirat(hely.tetel.magyar);
            assert!(
                !felirat.contains("PicasaPy"),
                "{}: {felirat}",
                hely.tetel.azonosito
            );
        }
    }

    #[test]
    fn a_nev_ragozasa_es_nevjegyfelirata_helyes() {
        assert_eq!(felirat("A PicasaPy névjegye"), "A PicaRust névjegye");
        assert_eq!(
            felirat("Mappa hozzáadása a PicasaPy-hoz…"),
            "Mappa hozzáadása a PicaRusthoz…"
        );
        assert_eq!(
            felirat("Fájl felvétele a PicasaPy-ba…"),
            "Fájl felvétele a PicaRustba…"
        );
        assert_eq!(felirat("Keresés a PicasaPy-ban"), "Keresés a PicaRustban");
        assert_eq!(
            felirat("Eltávolítás a PicasaPy-ból..."),
            "Eltávolítás a PicaRustból..."
        );
    }

    #[test]
    fn a_felirati_or_bejarja_az_osszes_slint_es_rust_forrast() -> Result<(), String> {
        let hibak: Vec<_> = felirati_forrasok()?
            .into_iter()
            .flat_map(|(fajl, forras)| forrasban_indokolatlan_felirat(&fajl, &forras))
            .collect();
        assert!(
            hibak.is_empty(),
            "indokolatlan PicasaPy-feliratok: {hibak:#?}"
        );
        Ok(())
    }

    #[test]
    fn az_uj_indokolatlan_felirat_azonnal_pirosat_ad() {
        let hibak = forrasban_indokolatlan_felirat(
            "ui/proba.slint",
            "Text { text: \"A PicasaPy készen áll\"; }",
        );
        assert_eq!(
            hibak.len(),
            1,
            "az új UI-szöveget fel kell venni a hibák közé"
        );
    }

    #[test]
    fn a_programnev_feliraton_atmeno_szoveg_kivetel() {
        let hibak = forrasban_indokolatlan_felirat(
            "src/proba.rs",
            "ui.set_cim(programnev::felirat(\"PicasaPy\"));",
        );
        assert!(
            hibak.is_empty(),
            "a PicaRustra cserélt feliratot át kell engedni: {hibak:?}"
        );
    }
}
