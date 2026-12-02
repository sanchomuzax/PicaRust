use pr_index::mappa_rendezes::{rendezett_mappa_sorok, MappaRendezesiSor};

mod picasapy_minta {
    include!("orak/picasapy_mappa_rendezes_minta.rs");
}

fn ellenoriz_sorrend(sorok: &[MappaRendezesiSor], elvartak: &[(&str, bool, &str)]) {
    for (mod_nev, forditva, elvart) in elvartak {
        let kapott = rendezett_mappa_sorok(sorok, mod_nev, *forditva)
            .into_iter()
            .map(|sor| sor.ut)
            .collect::<Vec<_>>();
        let elvart = if elvart.is_empty() {
            Vec::new()
        } else {
            elvart.split('|').map(str::to_owned).collect()
        };
        assert_eq!(kapott, elvart, "mód: {mod_nev}, fordítva: {forditva}");
    }
}

#[test]
fn a_meresi_tabla_minden_rendezest_es_ismeretlen_modot_ved() {
    ellenoriz_sorrend(
        &picasapy_minta::lathato_sorok(),
        picasapy_minta::LATHATO_KIMENETEK,
    );
    ellenoriz_sorrend(
        &picasapy_minta::minden_sorok(),
        picasapy_minta::MINDEN_KIMENETEK,
    );
}

#[test]
fn egyetlen_mappa_es_ures_lista_is_megfelel_a_picasa_kimenetenek() {
    ellenoriz_sorrend(
        &picasapy_minta::egyetlen_sor(),
        picasapy_minta::EGYETLEN_KIMENETEK,
    );
    ellenoriz_sorrend(
        &picasapy_minta::ures_sorok(),
        picasapy_minta::URES_KIMENETEK,
    );
}
