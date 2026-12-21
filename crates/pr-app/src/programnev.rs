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
    fn a_ket_erintett_feluleten_nincs_indokolatlan_picasapy_felirat() {
        let forrasok = [
            (
                "ui/vorosszem_panel.slint",
                include_str!("../ui/vorosszem_panel.slint"),
            ),
            (
                "src/elso_inditas_felulet.rs",
                include_str!("elso_inditas_felulet.rs"),
            ),
        ];
        for (fajl, forras) in forrasok {
            let hibas_sorok: Vec<_> = forras
                .lines()
                .enumerate()
                .filter_map(|(index, sor)| {
                    (!sor.trim_start().starts_with("//") && sor.contains("PicasaPy"))
                        .then_some((index + 1, sor.trim()))
                })
                .collect();
            assert!(hibas_sorok.is_empty(), "{fajl}: {hibas_sorok:?}");
        }
    }
}
