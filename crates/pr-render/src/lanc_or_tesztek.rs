//! A láncőr próbái: a PicasaPy `filter_guard.py` három hibamódja és az „előzőleg is ott volt"
//! kivétel.

use super::visszautasitas;

fn elutasitva(uj: &str) -> String {
    visszautasitas("", uj, "a.jpg").unwrap_or_default()
}

#[test]
fn az_ep_lanc_atmegy() {
    for lanc in [
        "",
        "sepia=1;bw=1;",
        "SEPIA=1;",
        "desat=1,0,0,0;",
        "enhance=1;fill=1,0.250000;",
        // a záró üres mező nem paraméter (PicasaPy `effective_param_count`)
        "grain=1,;",
    ] {
        assert_eq!(visszautasitas("", lanc, "a.jpg"), None, "{lanc}");
    }
}

#[test]
fn a_hianyzo_egyenlosegjel_megallitja_az_irast() {
    assert!(elutasitva("sepia;bw=1;").contains("1. lépés ('sepia'): hiányzó `=`"));
    assert!(elutasitva("=1;").contains("hiányzó `=`"));
}

#[test]
fn az_ismeretlen_nev_megallitja_az_irast_es_megmondja_mi_nem_futna() {
    let uzenet = elutasitva("nincsilyen=1;bw=1;");
    assert!(
        uzenet.contains("1. lépés ('nincsilyen=1'): ismeretlen szűrőnév"),
        "{uzenet}"
    );
    assert!(
        uzenet.contains("emiatt a Picasában NEM fut le utána: 'bw=1'"),
        "{uzenet}"
    );
}

#[test]
fn a_tul_sok_parameter_megallitja_az_irast() {
    let uzenet = elutasitva("bw=1;grain2=1,0.5,0.5,0.5,0.5,0.5,0.5,0.5,0.5,0.5,0.5;");
    assert!(
        uzenet.contains("2. lépés") && uzenet.contains("túl sok paraméter"),
        "{uzenet}"
    );
}

#[test]
fn az_uzenet_a_picasapy_szovege_nagykotojel_nelkul() {
    let uzenet = elutasitva("nincsilyen=1;");
    let sorok: Vec<&str> = uzenet.lines().collect();
    assert_eq!(sorok.len(), 4, "{uzenet}");
    assert!(sorok[0].starts_with("A szerkesztés nem menthető ([a.jpg]): olyan lépés került"));
    assert!(sorok[1].starts_with("Ezért a mentést visszautasítottuk"));
    assert!(sorok[2].starts_with("  • 1. lépés"));
    assert_eq!(sorok[3], "(Technikai részlet: filters='nincsilyen=1;')");
    assert!(!uzenet.contains(['\u{2013}', '\u{2014}']), "{uzenet}");
}

#[test]
fn az_elozoleg_is_ott_levo_hibas_tag_megmaradhat() {
    assert_eq!(
        visszautasitas("nincsilyen=1;", "nincsilyen=1;bw=1;", "a.jpg"),
        None
    );
    // egy másik hibás tag viszont már a mi hibánk
    assert!(visszautasitas("nincsilyen=1;", "nincsilyen=1;sepia;", "a.jpg").is_some());
}
