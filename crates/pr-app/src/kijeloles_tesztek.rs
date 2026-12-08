use super::*;

pub const PICASAPY_MERES: &str = r###"ures_nezet||-1|-1
egy_elem_kattintas|0|0|0
ctrl_sorrend_es_kikapcsolas|3,1,2|2|2
shift_horgony_nelkul|0,1,2|0|2
shift_horgonnyal|2,3,4,5|5|2
shift_csoporthatar|1,2|2|1
ctrl_shift_horgonyos|3,4,5|3|5
lasszo_nincs_modosito|10,11|11|-1
lasszo_shift|11,14,10|11|-1
lasszo_ctrl|14,10|11|-1
lasszo_ctrl_shift|11,14,10|11|-1
lasszo_csoport_vege|10,11,12,13,14|14|-1
lasszo_effektiv_pitch|10,11|11|-1
lasszo_forditott_huzas|10,11|11|-1
lasszo_huzas|10,11|13|4
lasszo_visszahuzas|10|13|4
lasszo_felengedes|10|10|4
lasszo_masodik_huzas|11,10,12|10|-1
lasszo_frissites_kezdes_nelkul|11,12|11|-1
lasszo_felengedes_kezdes_nelkul|12|12|-1
shift_nyil_bal|1,2|1|2
shift_nyil_balabb|0,1,2|0|2
shift_iranyvaltas|0,1,2|1|2
shift_nyil_mindket_irany|0,1,2,3|3|2
shift_nyil_horgony_nelkul|1,2|1|2
shift_nyil_csoporthatar|2|2|2
shift_end_horgonyval|2,3,4,5|5|2
shift_home_horgonyval|0,1,2|0|2
shift_home_horgony_nelkul|0,1,2,3,4,5|0|-1
end_ugras|5|5|5
home_ugras|0|0|0
mindet_jelenlegi_csoport|3,4,5,6,7|3|4
mindet_csoport_nelkul|0,1,2,3,4|0|-1
mindet_ures_csoport||2|-1
mappavalt_torol||-1|2
mappavalt_utan_kattintas|4|4|4
"###;

fn tartomany(elso: usize, utolso: usize) -> CsoportTartomany {
    CsoportTartomany { elso, utolso }
}

fn geometria() -> LasszoGeometria {
    LasszoGeometria {
        flow_szelesseg: 24.0,
        nevleges_cellaszelesseg: 10.0,
        cellamagassag: 10.0,
    }
}

fn keret(x1: f64, y1: f64, x2: f64, y2: f64) -> LasszoTeglalap {
    LasszoTeglalap { x1, y1, x2, y2 }
}

fn index(index: Option<usize>) -> String {
    index.map_or_else(|| "-1".to_string(), |value| value.to_string())
}

fn rogzits(tabla: &mut String, nev: &str, kijeloles: &Kijeloles) {
    let kijelolt = kijeloles
        .kijelolt()
        .iter()
        .map(|value| value.to_string())
        .collect::<Vec<_>>()
        .join(",");
    tabla.push_str(&format!(
        "{nev}|{kijelolt}|{}|{}\n",
        index(kijeloles.kurzor()),
        index(kijeloles.horgony())
    ));
}

fn meresi_tabla() -> String {
    let mut tabla = String::new();
    let mut kijeloles = Kijeloles::uj();
    rogzits(&mut tabla, "ures_nezet", &kijeloles);

    kijeloles.kattintas(0, false, false, None);
    rogzits(&mut tabla, "egy_elem_kattintas", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(3, false, false, None);
    kijeloles.kattintas(1, true, false, None);
    kijeloles.kattintas(2, true, false, None);
    rogzits(&mut tabla, "ctrl_sorrend_es_kikapcsolas", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![2];
    kijeloles.kurzor = Some(2);
    kijeloles.kattintas(0, false, true, None);
    rogzits(&mut tabla, "shift_horgony_nelkul", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.kattintas(5, false, true, None);
    rogzits(&mut tabla, "shift_horgonnyal", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, None);
    kijeloles.kattintas(4, false, true, Some(tartomany(0, 2)));
    rogzits(&mut tabla, "shift_csoporthatar", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(4, false, false, None);
    kijeloles.kattintas(5, true, false, None);
    kijeloles.kattintas(1, true, true, Some(tartomany(3, 5)));
    rogzits(&mut tabla, "ctrl_shift_horgonyos", &kijeloles);

    let felso_sor =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(1.0, 1.0, 23.0, 9.0));
    let teljes_csoport =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(0.0, 0.0, 23.0, 99.0));
    let effektiv_pitch =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(11.0, 1.0, 13.0, 9.0));
    let forditott_huzas =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(23.0, 9.0, 1.0, 1.0));
    let mut alap = Kijeloles::uj();
    alap.kijelolt = vec![11, 14];
    alap.lasszo_kezd();
    for (nev, shift, ctrl) in [
        ("lasszo_nincs_modosito", false, false),
        ("lasszo_shift", true, false),
        ("lasszo_ctrl", false, true),
        ("lasszo_ctrl_shift", true, true),
    ] {
        let mut eredmeny = alap.clone();
        eredmeny.lasszo_frissit(&felso_sor, shift, ctrl);
        eredmeny.lasszo_felengedes(&felso_sor, shift, ctrl);
        rogzits(&mut tabla, nev, &eredmeny);
    }
    let mut kijeloles = alap.clone();
    kijeloles.lasszo_frissit(&teljes_csoport, false, false);
    kijeloles.lasszo_felengedes(&teljes_csoport, false, false);
    rogzits(&mut tabla, "lasszo_csoport_vege", &kijeloles);
    kijeloles = alap.clone();
    kijeloles.lasszo_frissit(&effektiv_pitch, false, false);
    kijeloles.lasszo_felengedes(&effektiv_pitch, false, false);
    rogzits(&mut tabla, "lasszo_effektiv_pitch", &kijeloles);
    kijeloles = alap.clone();
    kijeloles.lasszo_frissit(&forditott_huzas, false, false);
    kijeloles.lasszo_felengedes(&forditott_huzas, false, false);
    rogzits(&mut tabla, "lasszo_forditott_huzas", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![13];
    kijeloles.kurzor = Some(13);
    kijeloles.horgony = Some(4);
    kijeloles.lasszo_kezd();
    kijeloles.lasszo_frissit(&felso_sor, false, false);
    rogzits(&mut tabla, "lasszo_huzas", &kijeloles);
    let visszahuzas =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(0.0, 0.0, 0.0, 0.0));
    kijeloles.lasszo_frissit(&visszahuzas, false, false);
    rogzits(&mut tabla, "lasszo_visszahuzas", &kijeloles);
    kijeloles.lasszo_felengedes(&visszahuzas, false, false);
    rogzits(&mut tabla, "lasszo_felengedes", &kijeloles);

    let elso_sor =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(1.0, 1.0, 11.0, 9.0));
    let masodik_sor =
        Kijeloles::lasszo_indexek(tartomany(10, 14), geometria(), keret(1.0, 11.0, 11.0, 19.0));
    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11];
    kijeloles.lasszo_kezd();
    kijeloles.lasszo_frissit(&elso_sor, true, false);
    kijeloles.lasszo_felengedes(&elso_sor, true, false);
    kijeloles.lasszo_frissit(&masodik_sor, true, false);
    rogzits(&mut tabla, "lasszo_masodik_huzas", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11];
    kijeloles.kurzor = Some(11);
    kijeloles.lasszo_frissit(&masodik_sor, true, false);
    rogzits(&mut tabla, "lasszo_frissites_kezdes_nelkul", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11];
    kijeloles.kurzor = Some(11);
    kijeloles.lasszo_felengedes(&masodik_sor, false, false);
    rogzits(&mut tabla, "lasszo_felengedes_kezdes_nelkul", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    let csoport = Some(tartomany(0, 7));
    kijeloles.billentyu_mozgas(Some(1), true, csoport);
    rogzits(&mut tabla, "shift_nyil_bal", &kijeloles);
    kijeloles.billentyu_mozgas(Some(0), true, csoport);
    rogzits(&mut tabla, "shift_nyil_balabb", &kijeloles);
    kijeloles.billentyu_mozgas(Some(1), true, csoport);
    rogzits(&mut tabla, "shift_iranyvaltas", &kijeloles);
    kijeloles.billentyu_mozgas(Some(2), true, csoport);
    kijeloles.billentyu_mozgas(Some(3), true, csoport);
    rogzits(&mut tabla, "shift_nyil_mindket_irany", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![2];
    kijeloles.kurzor = Some(2);
    kijeloles.billentyu_mozgas(Some(1), true, Some(tartomany(0, 3)));
    rogzits(&mut tabla, "shift_nyil_horgony_nelkul", &kijeloles);
    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.billentyu_mozgas(Some(3), true, Some(tartomany(0, 2)));
    rogzits(&mut tabla, "shift_nyil_csoporthatar", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, Some(tartomany(0, 5)));
    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), true, true);
    rogzits(&mut tabla, "shift_end_horgonyval", &kijeloles);
    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, Some(tartomany(0, 5)));
    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), false, true);
    rogzits(&mut tabla, "shift_home_horgonyval", &kijeloles);
    kijeloles = Kijeloles::uj();
    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), false, true);
    rogzits(&mut tabla, "shift_home_horgony_nelkul", &kijeloles);
    kijeloles = Kijeloles::uj();
    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), true, false);
    rogzits(&mut tabla, "end_ugras", &kijeloles);
    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), false, false);
    rogzits(&mut tabla, "home_ugras", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(4, false, false, None);
    kijeloles.minden_kijeloles(8, Some(tartomany(3, 7)));
    rogzits(&mut tabla, "mindet_jelenlegi_csoport", &kijeloles);
    kijeloles = Kijeloles::uj();
    kijeloles.minden_kijeloles(5, None);
    rogzits(&mut tabla, "mindet_csoport_nelkul", &kijeloles);
    kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![2];
    kijeloles.kurzor = Some(2);
    kijeloles.minden_kijeloles(5, Some(CsoportTartomany::ures()));
    rogzits(&mut tabla, "mindet_ures_csoport", &kijeloles);

    kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.mappa_valtas();
    rogzits(&mut tabla, "mappavalt_torol", &kijeloles);
    kijeloles.kattintas(4, false, false, None);
    rogzits(&mut tabla, "mappavalt_utan_kattintas", &kijeloles);
    tabla
}

#[test]
fn meresi_tabla_egyezik_a_futtatott_picasapy_kimenettel() {
    assert_eq!(meresi_tabla(), PICASAPY_MERES);
}

#[test]
fn shift_kattintas_megelozi_a_ctrlt_es_a_csoporthatarra_vag() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(4, false, false, Some(tartomany(3, 5)));
    kijeloles.kattintas(5, true, false, Some(tartomany(3, 5)));
    kijeloles.kattintas(1, true, true, Some(tartomany(3, 5)));
    assert_eq!(kijeloles.kijelolt(), [3, 4, 5]);
    assert_eq!(kijeloles.kurzor(), Some(3));
}

#[test]
fn shift_egerkattintas_nem_mozditja_a_horgonyt() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);
    kijeloles.kattintas(5, false, true, Some(tartomany(0, 7)));
    assert_eq!(kijeloles.horgony(), Some(2));
}

#[test]
fn shift_kattintas_a_horgony_csoportjan_belul_marad() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, Some(tartomany(0, 2)));
    kijeloles.kattintas(4, false, true, Some(tartomany(0, 2)));
    assert_eq!(kijeloles.kijelolt(), [1, 2]);
    assert_eq!(kijeloles.kurzor(), Some(2));
}

#[test]
fn lasszo_ctrl_a_pillanatkephez_kepest_fordit() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11, 14];
    kijeloles.lasszo_kezd();
    kijeloles.lasszo_frissit(&[10, 11], false, true);
    assert_eq!(kijeloles.kijelolt(), [14, 10]);
}

#[test]
fn lasszo_felengedes_a_legutobbi_talalatra_teszi_a_kurzort() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![13];
    kijeloles.kurzor = Some(13);
    kijeloles.horgony = Some(4);
    kijeloles.lasszo_kezd();
    kijeloles.lasszo_felengedes(&[10, 11], false, false);
    assert_eq!(kijeloles.kurzor(), Some(11));
    assert_eq!(kijeloles.horgony(), Some(4));
}

#[test]
fn ctrl_a_ures_csoportnal_ures_kijelolest_ad_es_megtartja_a_kurzort() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, None);

    kijeloles.minden_kijeloles(8, Some(CsoportTartomany::ures()));

    assert!(kijeloles.kijelolt().is_empty());
    assert_eq!(kijeloles.kurzor(), Some(2));
}

#[test]
fn shift_home_end_a_csoport_szelenek_tartomanyat_jeloli() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(2, false, false, Some(tartomany(0, 5)));

    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), true, true);
    assert_eq!(kijeloles.kijelolt(), [2, 3, 4, 5]);
    assert_eq!(kijeloles.kurzor(), Some(5));
    assert_eq!(kijeloles.horgony(), Some(2));

    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), false, true);
    assert_eq!(kijeloles.kijelolt(), [0, 1, 2]);
    assert_eq!(kijeloles.kurzor(), Some(0));
    assert_eq!(kijeloles.horgony(), Some(2));

    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), true, false);
    assert_eq!(kijeloles.kijelolt(), [5]);
    assert_eq!(kijeloles.kurzor(), Some(5));
    assert_eq!(kijeloles.horgony(), Some(5));

    kijeloles.billentyu_csoport_szelre(Some(tartomany(0, 5)), false, false);
    assert_eq!(kijeloles.kijelolt(), [0]);
    assert_eq!(kijeloles.kurzor(), Some(0));
    assert_eq!(kijeloles.horgony(), Some(0));
}

#[test]
fn shift_home_horgony_nelkul_a_teljes_csoportot_jeloli() {
    let mut kijeloles = Kijeloles::uj();

    kijeloles.billentyu_csoport_szelre(Some(tartomany(3, 6)), false, true);

    assert_eq!(kijeloles.kijelolt(), [3, 4, 5, 6]);
    assert_eq!(kijeloles.kurzor(), Some(3));
    assert_eq!(kijeloles.horgony(), None);
}

#[test]
fn lasszo_frissites_kezd_esemeny_nelkul_a_meglevo_kijelolesbol_indul() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11];

    kijeloles.lasszo_frissit(&[12], true, false);

    assert_eq!(kijeloles.kijelolt(), [11, 12]);
}

#[test]
fn lasszo_felengedes_kezd_esemeny_nelkul_a_talalatot_alkalmazza() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11];
    kijeloles.kurzor = Some(11);

    kijeloles.lasszo_felengedes(&[12], false, false);

    assert_eq!(kijeloles.kijelolt(), [12]);
    assert_eq!(kijeloles.kurzor(), Some(12));
}

#[test]
fn masodik_lasszo_a_felengedes_utan_az_uj_kijelolesbol_indul() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kijelolt = vec![11];
    kijeloles.lasszo_kezd();
    kijeloles.lasszo_felengedes(&[10], true, false);

    kijeloles.lasszo_frissit(&[12], true, false);

    assert_eq!(kijeloles.kijelolt(), [11, 10, 12]);
}

#[test]
fn a_szukites_az_elrejtett_sort_es_horgonyt_elengedi_a_kurzor_atall() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, None);
    kijeloles.kattintas(3, true, false, None);

    kijeloles.szukit(|sor| sor != 3);

    assert_eq!(kijeloles.kijelolt(), [1]);
    assert_eq!(kijeloles.kurzor(), Some(1));
    assert_eq!(kijeloles.horgony(), None);

    kijeloles.szukit(|_| false);
    assert!(kijeloles.kijelolt().is_empty());
    assert_eq!(kijeloles.kurzor(), None);
}

#[test]
fn mappavaltas_modellje_alkalmazza_a_1183_as_kivetelt() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(6, false, false, Some(tartomany(5, 7)));

    assert!(!kijeloles.mappa_valtas_szukseges(Some(tartomany(5, 7))));
    assert!(kijeloles.mappa_valtas_szukseges(Some(tartomany(0, 4))));
    assert!(kijeloles.mappa_valtas_szukseges(Some(CsoportTartomany::ures())));
    assert!(kijeloles.mappa_valtas_szukseges(None));
}

#[test]
fn kijeloles_megforditasa_az_aktiv_csoport_kiegeszitojet_valasztja() {
    let mut kijeloles = Kijeloles::uj();
    kijeloles.kattintas(1, false, false, Some(tartomany(0, 5)));
    kijeloles.kattintas(3, true, false, Some(tartomany(0, 5)));

    kijeloles.megfordit_kijelolest(8, Some(tartomany(0, 5)));

    assert_eq!(kijeloles.kijelolt(), [0, 2, 4, 5]);
}
