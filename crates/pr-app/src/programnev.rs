//! A felhasználói feliratokban a termék saját nevét jeleníti meg.

/// A PicasaPy-ból kinyert felirat programnév-részeit PicaRust alakra cseréli.
pub(crate) fn felirat(felirat: &str) -> String {
    felirat
        .replace("PicasaPy-n belül", "PicaRustban")
        .replace("PicasaPy-", "PicaRust")
        .replace("PicasaPy", "PicaRust")
}

#[cfg(test)]
mod tesztek {
    use super::felirat;
    use std::path::{Path, PathBuf};

    fn programnev_felirat_argumentum(kod_elozmeny: &[u8], hivasok: &[bool]) -> bool {
        if hivasok.iter().any(|aktiv| *aktiv) {
            return true;
        }
        let mut veg = kod_elozmeny.len();
        while veg > 0 && kod_elozmeny[veg - 1].is_ascii_whitespace() {
            veg -= 1;
        }
        kod_elozmeny[..veg].ends_with(b"programnev::felirat(")
    }

    fn forras_felirat_sorai(forras: &str) -> Vec<(usize, String)> {
        let mut talalatok = Vec::new();
        let mut idezetben = false;
        let mut escape = false;
        let mut blokk_komment = 0usize;
        let mut nyers_idezet = None;
        let mut hivasok = Vec::new();
        let mut kod_elozmeny: Vec<u8> = Vec::new();
        for (sorszam, sor) in forras.lines().enumerate() {
            let bajtok = sor.as_bytes();
            let mut index = 0;
            let mut talalt_a_sorban = false;
            while index < bajtok.len() {
                if let Some(keritesek) = nyers_idezet {
                    if bajtok[index..].starts_with(b"PicasaPy") {
                        let kivetel = programnev_felirat_argumentum(&kod_elozmeny, &hivasok);
                        if !kivetel {
                            talalt_a_sorban = true;
                        }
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
                        let kivetel = programnev_felirat_argumentum(&kod_elozmeny, &hivasok);
                        if !kivetel {
                            talalt_a_sorban = true;
                        }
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
                        kod_elozmeny.push(bajtok[index]);
                        if kod_elozmeny.len() > 64 {
                            kod_elozmeny.remove(0);
                        }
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
                    let bajt = bajtok[index];
                    if bajt == b'(' {
                        let mut veg = kod_elozmeny.len();
                        while veg > 0 && kod_elozmeny[veg - 1].is_ascii_whitespace() {
                            veg -= 1;
                        }
                        let programnev_hivas =
                            kod_elozmeny[..veg].ends_with(b"programnev::felirat");
                        let aktiv = programnev_hivas || hivasok.last().copied().unwrap_or(false);
                        hivasok.push(aktiv);
                    } else if bajt == b')' {
                        hivasok.pop();
                    }
                    kod_elozmeny.push(bajt);
                    if kod_elozmeny.len() > 64 {
                        kod_elozmeny.remove(0);
                    }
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
        match fajl {
            "src/programnev.rs" if sor.contains(".replace(\"PicasaPy") => {
                Some("a cserefüggvény belső keresőmintája, nem megjelenített szöveg")
            }
            "src/kepernyokep.rs" if sor.contains("PicasaPy-referencia") => {
                Some("hiányzó képmérési referencia belső hibaüzenete, nem felületi felirat")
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

    fn moduldeklaracio(sor: &str) -> bool {
        let sor = sor.trim_start();
        let sor = ["pub(crate) ", "pub(super) ", "pub "]
            .iter()
            .find_map(|elotag| sor.strip_prefix(elotag))
            .unwrap_or(sor);
        sor.starts_with("mod ")
    }

    fn idezet_vege(bajtok: &[u8], kezdet: usize, zarojel: u8) -> usize {
        let mut escape = false;
        let mut index = kezdet + 1;
        while index < bajtok.len() {
            if escape {
                escape = false;
            } else if bajtok[index] == b'\\' {
                escape = true;
            } else if bajtok[index] == zarojel {
                return index + 1;
            }
            index += 1;
        }
        bajtok.len()
    }

    fn nyers_idezet_vege(bajtok: &[u8], kezdet: usize) -> Option<usize> {
        let fejlec = if bajtok.get(kezdet) == Some(&b'r') {
            kezdet + 1
        } else if bajtok.get(kezdet..kezdet + 2) == Some(b"br") {
            kezdet + 2
        } else {
            return None;
        };
        let mut idezojel = fejlec;
        while bajtok.get(idezojel) == Some(&b'#') {
            idezojel += 1;
        }
        if bajtok.get(idezojel) != Some(&b'"') {
            return None;
        }
        let keritesek = idezojel - fejlec;
        let mut index = idezojel + 1;
        while index < bajtok.len() {
            if bajtok[index] == b'"'
                && bajtok
                    .get(index + 1..index + 1 + keritesek)
                    .is_some_and(|resz| resz.iter().all(|b| *b == b'#'))
            {
                return Some(index + keritesek + 1);
            }
            index += 1;
        }
        Some(bajtok.len())
    }

    fn blokk_vege(forras: &str, nyito: usize) -> Option<usize> {
        let bajtok = forras.as_bytes();
        let mut szint = 1usize;
        let mut blokk_komment = 0usize;
        let mut index = nyito + 1;
        while index < bajtok.len() {
            if blokk_komment > 0 {
                if bajtok.get(index..index + 2) == Some(b"/*") {
                    blokk_komment += 1;
                    index += 2;
                } else if bajtok.get(index..index + 2) == Some(b"*/") {
                    blokk_komment -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
                continue;
            }
            if bajtok.get(index..index + 2) == Some(b"//") {
                index = bajtok[index..]
                    .iter()
                    .position(|b| *b == b'\n')
                    .map_or(bajtok.len(), |elteres| index + elteres + 1);
            } else if bajtok.get(index..index + 2) == Some(b"/*") {
                blokk_komment = 1;
                index += 2;
            } else if let Some(vege) = nyers_idezet_vege(bajtok, index) {
                index = vege;
            } else if bajtok[index] == b'"' {
                index = idezet_vege(bajtok, index, b'"');
            } else if bajtok[index] == b'\'' {
                let mut veg = index + 1;
                let mut escape = false;
                let mut zaras = None;
                while veg < bajtok.len().min(index + 32) && bajtok[veg] != b'\n' {
                    if escape {
                        escape = false;
                    } else if bajtok[veg] == b'\\' {
                        escape = true;
                    } else if bajtok[veg] == b'\'' {
                        zaras = Some(veg + 1);
                        break;
                    }
                    veg += 1;
                }
                index = zaras.unwrap_or(index + 1);
            } else if bajtok[index] == b'{' {
                szint += 1;
                index += 1;
            } else if bajtok[index] == b'}' {
                szint -= 1;
                index += 1;
                if szint == 0 {
                    return Some(index);
                }
            } else {
                index += 1;
            }
        }
        None
    }

    fn tesztmodulok_nelkul(forras: &str) -> String {
        let sorok: Vec<_> = forras.split_inclusive('\n').collect();
        let mut sor_kezdetei = Vec::with_capacity(sorok.len());
        let mut hely = 0;
        for sor in &sorok {
            sor_kezdetei.push(hely);
            hely += sor.len();
        }
        let mut kimenet = String::new();
        let mut megtartott = 0;
        let mut sorindex = 0;
        while sorindex < sorok.len() {
            if sorok[sorindex].trim() == "#[cfg(test)]" {
                let mut modul_sor = sorindex + 1;
                while modul_sor < sorok.len()
                    && (sorok[modul_sor].trim().is_empty()
                        || sorok[modul_sor].trim_start().starts_with("#["))
                {
                    modul_sor += 1;
                }
                if modul_sor < sorok.len() && moduldeklaracio(sorok[modul_sor]) {
                    let modul_kezdet = sor_kezdetei[modul_sor];
                    let modul_sor_vege = modul_kezdet + sorok[modul_sor].len();
                    let modul_sor_bajtok = &forras.as_bytes()[modul_kezdet..modul_sor_vege];
                    let item_vege = modul_sor_bajtok
                        .iter()
                        .position(|b| *b == b';')
                        .map(|elteres| modul_kezdet + elteres + 1)
                        .or_else(|| {
                            let nyito = forras[modul_kezdet..].find('{')? + modul_kezdet;
                            blokk_vege(forras, nyito)
                        });
                    if let Some(item_vege) = item_vege {
                        let atributum_kezdet = sor_kezdetei[sorindex];
                        kimenet.push_str(&forras[megtartott..atributum_kezdet]);
                        megtartott = item_vege;
                        while sorindex < sorok.len() && sor_kezdetei[sorindex] < item_vege {
                            sorindex += 1;
                        }
                        continue;
                    }
                }
            }
            sorindex += 1;
        }
        kimenet.push_str(&forras[megtartott..]);
        kimenet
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
                    // A csak tesztből felvett importok és segédek maradnak; tesztmodult hagyunk ki.
                    forras = tesztmodulok_nelkul(&forras);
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
            felirat("Ez csak a PicasaPy-n belül rejti el"),
            "Ez csak a PicaRustban rejti el"
        );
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

    #[test]
    fn a_futo_program_sajat_feliratai_picarust_nevet_hasznalnak() -> Result<(), String> {
        let szovegek = [
            crate::mappakezelo_megerosites::KERDES_FIGYELT_ELTAVOLITAS.angol,
            crate::mappakezelo_megerosites::KERDES_FIGYELT_ELTAVOLITAS.magyar,
            crate::mappakezelo_megerosites::SUGO_SZOVEG.angol,
            crate::mappakezelo_megerosites::SUGO_SZOVEG.magyar,
            crate::gyujtemeny_jelszo::HATOKOR_FIGYELMEZTETES.angol,
            crate::gyujtemeny_jelszo::HATOKOR_FIGYELMEZTETES.magyar,
        ];
        for szoveg in szovegek {
            assert!(
                !szoveg.contains("PicasaPy"),
                "saját programra utaló felirat: {szoveg}"
            );
        }

        for (_, szoveg) in crate::importalas::PANEL_FELIRATOK {
            assert!(
                !szoveg.contains("PicasaPy"),
                "importpanel-felirat: {szoveg}"
            );
        }
        for (_, szoveg) in crate::importalas::KARTYA_DARABOK {
            assert!(
                !szoveg.contains("PicasaPy"),
                "kártyafigyelmeztetés: {szoveg}"
            );
        }
        let elonezet = crate::importalas::Elonezet::uj(
            &[crate::importalas::Jelolt::uj("kep.jpg", true)],
            false,
        );
        assert!(
            !elonezet
                .masodpeldany_szoveg()
                .ok_or_else(|| "a másodpéldány szövege nem készült el".to_owned())?
                .contains("PicasaPy"),
            "importálási másodpéldány-szöveg"
        );
        Ok(())
    }

    #[test]
    fn a_cfg_test_import_utani_eletlen_kodot_is_bejarja() -> Result<(), String> {
        let forrasok = felirati_forrasok()?;
        let forras = forrasok
            .iter()
            .find(|(fajl, _)| fajl == "src/kepernyokep.rs")
            .map(|(_, forras)| forras)
            .ok_or("a kepernyokep.rs forrás hiányzik a bejárásból")?;
        assert!(
            forras.contains("pub(crate) fn picasapy_referencia_mappa("),
            "a fájleleji #[cfg(test)] import után az éles kódnak is vizsgálva kell maradnia"
        );
        assert!(
            !forras.contains("mod oldalsav_olvasatlan_tesztek;"),
            "a fájlvégi #[cfg(test)] modul nem része a felületi forrásnak"
        );
        Ok(())
    }

    #[test]
    fn a_programnev_hivas_soraban_levo_masik_felirat_nem_kivetel() -> Result<(), String> {
        let forras = include_str!("elso_inditas_felulet.rs");
        let sor = forras
            .lines()
            .find(|sor| sor.contains("programnev::felirat("))
            .ok_or_else(|| {
                "az első indítás forrásában nincs `programnev::felirat` hívás".to_owned()
            })?;
        let hibas_sor = format!("{sor} let masik = \"PicasaPy\";");
        let hibak = forrasban_indokolatlan_felirat("src/elso_inditas_felulet.rs", &hibas_sor);
        assert_eq!(
            hibak.len(),
            1,
            "csak a `programnev::felirat` hívás argumentuma mentesülhet: {hibak:?}"
        );
        Ok(())
    }
}
