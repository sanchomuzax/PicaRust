//! A `tests/keptalca_meres.py` futtatott PicasaPy-kimenete és annak Rust párja.
//!
//! A táblát a mérő írja ki (`PICASAPY_ROOT` mellett), és minden sorát, minden
//! mezőjét összevetjük a modell azonos lépéssorával.

use super::tesztek::foto;
use super::*;

pub const PICASAPY_MERES: &str = r###"1_kezdo_ures||0|0||false|false|false|false|false|false|false|true|false|false|false|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
2_egy_kep_kijelolve|a.jpg:S|1|1||true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
3_egy_video_kijelolve|v.mp4:S|1|1||true|true|true|true|true|false|false|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
4_kep_es_video_kijelolve|a.jpg:S,v.mp4:S|2|2||true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
5_hold_utani_uj_kijeloles|a.jpg:H,b.jpg:S|2|2||true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
6_hold_ures_racskijelolessel|a.jpg:H|1|1||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
7_talca_sajat_kijeloles|a.jpg:H|1|1|0|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
8_talca_sajat_shift_ctrl|a.jpg:H,b.jpg:H,v.mp4:S|3|3|0,2|true|true|true|true|true|false|false|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
9_remove_selection_talcarol|b.jpg:H|1|1||true|true|true|true|true|false|false|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
10_remove_selection_racsbol||0|0||false|false|false|false|false|false|false|true|false|false|false|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
11_kep_torlese_utan|b.jpg:H|2|2||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
12_clear_utan||0|0||false|false|false|false|false|false|false|true|false|false|false|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
13_nezo_kep_zoom||0|0||false|false|false|false|true|true|true|false|true|true|false|true|true|false|false|false|false|false|false|true|true|true|true|true|true|true|true
14_nezo_tartott_elemmel|b.jpg:H|1|1||false|true|true|false|true|true|true|false|true|true|true|true|true|false|false|false|false|false|false|true|true|true|true|true|true|true|true
15_nezo_video||0|0||false|false|false|false|true|false|false|true|false|false|false|true|true|false|false|false|false|false|false|true|true|true|true|true|true|true|true
16_nezo_kep_vagas_aktiv||0|0||false|false|false|false|true|true|true|true|false|false|false|true|true|false|false|false|false|false|false|true|true|true|true|true|true|true|true
17_nezo_helyi_menu_megtart|v.mp4:H|1|1||false|true|true|false|true|true|true|false|true|true|true|true|true|false|false|false|false|false|false|true|true|true|true|true|true|true|true
18_talca_kijeloles_elotte_kijelolt_tartott|v.mp4:S,b.jpg:H|2|2|1|true|true|true|true|true|false|false|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
19_talca_kijeloles_racsvaltozas_zsugorodva|b.jpg:H|1|1||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
20_talca_kijeloles_racsvaltozas_visszanove|b.jpg:H,v.mp4:S|2|2|1|true|true|true|true|true|false|false|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
21_egyetlen_megtartott_kep_torlese||1|1||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
22_torles_elott_a_kozepso_kijelolt_es_horgony|a.jpg:H,b.jpg:H,v.mp4:H|3|3|1|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
23_a_kijelolt_es_horgony_kep_torlese|a.jpg:H,v.mp4:H|3|3|1|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
24_torles_utan_shift_a_megmaradt_horgonytol|a.jpg:H,v.mp4:H|3|3|0,1|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
25_torles_utan_az_eltavolitas_a_szomszedot_viszi|a.jpg:H|2|2||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
26_csak_a_horgony_kep_torlese|a.jpg:H,v.mp4:H|3|3|0|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
27_torolt_horgony_utan_shift|a.jpg:H,v.mp4:H|3|3|0,1|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
28_az_utolso_kijelolt_kep_torlese|a.jpg:H|2|2||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
29_tartomanyon_kivuli_kijelolesnel_az_eltavolitas_nem_hat|a.jpg:H|2|2||true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
30_uj_elemen_ujra_latszik_a_regi_index|a.jpg:H,v.mp4:H|3|3|1|true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
31_clear_utan_a_kijeloles_nem_latszik||0|0||false|false|false|false|false|false|false|true|false|false|false|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
32_clear_utani_uj_elemeken_a_regi_kijeloles|a.jpg:H,v.mp4:H|2|2|1|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
33_clear_utan_a_horgony_is_megmaradt|a.jpg:H,v.mp4:H|2|2|0,1|false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
34_clear_utan_tartomanyon_kivul_az_eltavolitas_nem_hat|a.jpg:S|1|1||true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
35_tukrozott_kep_torlese||1|1||true|true|true|true|true|true|true|true|false|false|true|true|true|true|false|false|false|true|true|true|true|true|true|true|true|true|true
36_kijelolesvaltas_elsopri_a_nem_tartott_szellemet||0|0||false|false|false|false|false|false|false|true|false|false|false|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
37_a_felhasznalt_szellem_megmarad||1|0||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
38_visszakerulo_utvonal_uj_elem|b.jpg:H|2|2||false|true|true|false|false|false|false|true|false|false|true|false|false|false|false|false|false|false|false|true|true|true|true|true|true|true|true
"###;

/// A mérés futó állapota: a modell, a felület kontextusa és a rögzített sorok.
struct Meres {
    talca: KepTalca,
    ctx: TalcaKontextus,
    sorok: Vec<String>,
    a: TalcaFoto,
    b: TalcaFoto,
    v: TalcaFoto,
}

impl Meres {
    fn uj() -> Self {
        Self {
            talca: KepTalca::uj(),
            ctx: TalcaKontextus::default(),
            sorok: Vec::new(),
            a: foto("a.jpg", false),
            b: foto("b.jpg", false),
            v: foto("v.mp4", true),
        }
    }

    /// A rács kijelölése megváltozik, a tálca pedig tükrözi.
    fn racs(&mut self, kijelolt: Vec<TalcaFoto>) {
        self.ctx = TalcaKontextus::konyvtar(kijelolt);
        self.talca.kijeloles_valtozik(&self.ctx.racs_kijeloles);
    }

    /// A mérő `uj_konyvtar` lépése: üres rácskijelölés és üres tálca.
    fn uj_konyvtar(&mut self) {
        self.racs(Vec::new());
        self.talca.urites();
    }

    fn torol(&mut self, kep: &TalcaFoto) {
        assert!(self.talca.kep_torlese(&kep.ut));
    }

    /// A helyi menü „Kijelölés eltávolítása” tétele.
    fn menu_eltavolitas(&mut self) -> Option<TalcaParancs> {
        self.talca
            .vegrehajt(TalcaMuvelet::KijelolesEltavolitasa, &self.ctx)
    }

    fn rogzit(&mut self, cimke: &str) {
        self.sorok.push(rogzit_sor(cimke, &self.talca, &self.ctx));
    }
}

fn rogzit_sor(cimke: &str, talca: &KepTalca, kontextus: &TalcaKontextus) -> String {
    let elemek = talca
        .elemek()
        .iter()
        .map(|elem| {
            let nev = elem
                .ut
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            let jel = if elem.megtartott { 'H' } else { 'S' };
            format!("{nev}:{jel}")
        })
        .collect::<Vec<_>>()
        .join(",");
    let darab = talca.darab();
    let fel_nem_hasznalt = talca.fel_nem_hasznalt_db();
    let kijeloles = talca
        .talca_kijeloles()
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let jelzok = jelzo_oszlopok(talca.engedelyezes(kontextus))
        .into_iter()
        .map(|ertek| if ertek { "true" } else { "false" })
        .collect::<Vec<_>>()
        .join("|");
    format!("{cimke}|{elemek}|{darab}|{fel_nem_hasznalt}|{kijeloles}|{jelzok}")
}

/// Az engedélyezés mezői a mérő oszlopsorrendjében.
fn jelzo_oszlopok(eng: TalcaEngedelyezes) -> [bool; 27] {
    [
        eng.megtartas_gomb,
        eng.urites_gomb,
        eng.albumhoz_gomb,
        eng.megtartas_gyorsbillentyu,
        eng.csillag_gomb,
        eng.forgat_balra_gomb,
        eng.forgat_jobbra_gomb,
        eng.nagyito_lathato,
        eng.illesztes_lathato,
        eng.tenyleges_meret_lathato,
        eng.feltoltes_gomb,
        eng.nyomtatas_gomb,
        eng.email_gomb,
        eng.export_gomb,
        eng.rendeles_gomb,
        eng.megosztas_gomb,
        eng.blog_gomb,
        eng.kollazs_gomb,
        eng.mozgofilm_gomb,
        eng.tobbi_gomb,
        eng.menu_megjelenites_es_szerkesztes,
        eng.menu_kijeloles_megtartasa,
        eng.menu_kijeloles_eltavolitasa,
        eng.menu_forgatas_jobbra,
        eng.menu_forgatas_balra,
        eng.menu_kereses_a_lemezen,
        eng.menu_tulajdonsagok,
    ]
}

/// 1-12. sor: a rácskijelölés tükrözése, megtartás, eltávolítás, törlés, ürítés.
fn konyvtar_sorok(m: &mut Meres) {
    let (a, b, v) = (m.a.clone(), m.b.clone(), m.v.clone());
    m.rogzit("1_kezdo_ures");
    m.racs(vec![a.clone()]);
    m.rogzit("2_egy_kep_kijelolve");
    m.racs(vec![v.clone()]);
    m.rogzit("3_egy_video_kijelolve");
    m.racs(vec![a.clone(), v.clone()]);
    m.rogzit("4_kep_es_video_kijelolve");
    m.talca.megtart(std::slice::from_ref(&a));
    m.racs(vec![b.clone()]);
    m.rogzit("5_hold_utani_uj_kijeloles");
    m.racs(Vec::new());
    m.rogzit("6_hold_ures_racskijelolessel");
    m.talca.talca_kattintas(0, false, false);
    m.rogzit("7_talca_sajat_kijeloles");

    m.talca.megtart(&[a.clone(), b.clone()]);
    m.racs(vec![v.clone()]);
    m.talca.talca_kattintas(0, false, false);
    m.talca.talca_kattintas(2, false, true);
    m.talca.talca_kattintas(1, true, false);
    m.rogzit("8_talca_sajat_shift_ctrl");
    m.talca.kijeloles_eltavolitasa(&m.ctx.racs_kijeloles);
    m.rogzit("9_remove_selection_talcarol");
    m.talca.kijeloles_eltavolitasa(std::slice::from_ref(&b));
    m.racs(Vec::new());
    m.rogzit("10_remove_selection_racsbol");

    m.talca.megtart(&[a.clone(), b]);
    m.racs(vec![v]);
    m.torol(&a);
    m.racs(Vec::new());
    m.rogzit("11_kep_torlese_utan");
    m.talca.urites();
    m.rogzit("12_clear_utan");
}

/// 13-17. sor: a képnéző.
fn nezo_sorok(m: &mut Meres) {
    let (b, v) = (m.b.clone(), m.v.clone());
    m.ctx = TalcaKontextus::nezo(b.clone(), false);
    m.rogzit("13_nezo_kep_zoom");
    m.talca.megtart(std::slice::from_ref(&b));
    m.rogzit("14_nezo_tartott_elemmel");
    m.talca.urites();
    m.ctx = TalcaKontextus::nezo(v.clone(), false);
    m.rogzit("15_nezo_video");
    m.ctx = TalcaKontextus::nezo(b.clone(), true);
    m.rogzit("16_nezo_kep_vagas_aktiv");
    m.ctx = TalcaKontextus::nezo(b, false);
    m.ctx.racs_kijeloles = vec![v];
    assert!(matches!(
        m.talca
            .vegrehajt(TalcaMuvelet::MenuKijelolesMegtartasa, &m.ctx),
        Some(TalcaParancs::Megtartva { .. })
    ));
    m.rogzit("17_nezo_helyi_menu_megtart");
}

/// 18-21. sor: a tálca kijelölése rácsváltozáskor és az egyetlen kép törlése.
fn racsvaltozas_sorok(m: &mut Meres) {
    let (b, v) = (m.b.clone(), m.v.clone());
    m.talca.urites();
    m.racs(vec![v.clone()]);
    m.talca.megtart(std::slice::from_ref(&b));
    m.talca.talca_kattintas(1, false, false);
    m.rogzit("18_talca_kijeloles_elotte_kijelolt_tartott");
    m.racs(Vec::new());
    m.rogzit("19_talca_kijeloles_racsvaltozas_zsugorodva");
    m.racs(vec![v]);
    m.rogzit("20_talca_kijeloles_racsvaltozas_visszanove");

    m.talca.urites();
    m.racs(Vec::new());
    m.talca.megtart(std::slice::from_ref(&b));
    m.torol(&b);
    m.rogzit("21_egyetlen_megtartott_kep_torlese");
}

/// 22-30. sor: a törölt elem a tálca kijelöltje, illetve horgonya.
fn torolt_kijelolt_es_horgony_sorok(m: &mut Meres) {
    let (a, b, v) = (m.a.clone(), m.b.clone(), m.v.clone());
    let harom = [a.clone(), b.clone(), v.clone()];

    m.uj_konyvtar();
    m.talca.megtart(&harom);
    m.talca.talca_kattintas(1, false, false);
    m.rogzit("22_torles_elott_a_kozepso_kijelolt_es_horgony");
    m.torol(&b);
    m.rogzit("23_a_kijelolt_es_horgony_kep_torlese");
    m.talca.talca_kattintas(0, false, true);
    m.rogzit("24_torles_utan_shift_a_megmaradt_horgonytol");

    m.uj_konyvtar();
    m.talca.megtart(&harom);
    m.talca.talca_kattintas(1, false, false);
    m.torol(&b);
    let a_szomszed = TalcaParancs::Eltavolitva {
        utak: vec![v.ut.clone()],
    };
    assert_eq!(m.menu_eltavolitas(), Some(a_szomszed));
    m.rogzit("25_torles_utan_az_eltavolitas_a_szomszedot_viszi");

    m.uj_konyvtar();
    m.talca.megtart(&harom);
    m.talca.talca_kattintas(0, false, false);
    m.talca.talca_kattintas(1, true, false);
    m.talca.talca_kattintas(1, true, false);
    m.torol(&b);
    m.rogzit("26_csak_a_horgony_kep_torlese");
    m.talca.talca_kattintas(0, false, true);
    m.rogzit("27_torolt_horgony_utan_shift");

    m.uj_konyvtar();
    m.talca.megtart(&[a.clone(), b.clone()]);
    m.talca.talca_kattintas(1, false, false);
    m.torol(&b);
    m.rogzit("28_az_utolso_kijelolt_kep_torlese");
    m.racs(vec![a]);
    assert_eq!(m.menu_eltavolitas(), None, "cél nélkül nem megy ki parancs");
    m.rogzit("29_tartomanyon_kivuli_kijelolesnel_az_eltavolitas_nem_hat");
    m.talca.megtart(std::slice::from_ref(&v));
    m.rogzit("30_uj_elemen_ujra_latszik_a_regi_index");
}

/// 31-34. sor: a Clear nem nyúl a tálca kijelöléséhez és horgonyához.
fn urites_es_talcakijeloles_sorok(m: &mut Meres) {
    let (a, v) = (m.a.clone(), m.v.clone());
    m.racs(Vec::new());
    m.talca.urites();
    m.rogzit("31_clear_utan_a_kijeloles_nem_latszik");
    m.talca.megtart(&[a.clone(), v]);
    m.rogzit("32_clear_utani_uj_elemeken_a_regi_kijeloles");
    m.talca.talca_kattintas(0, false, true);
    m.rogzit("33_clear_utan_a_horgony_is_megmaradt");

    m.talca.talca_kattintas(1, false, false);
    m.talca.urites();
    m.racs(vec![a]);
    assert_eq!(m.menu_eltavolitas(), None, "cél nélkül nem megy ki parancs");
    m.rogzit("34_clear_utan_tartomanyon_kivul_az_eltavolitas_nem_hat");
}

/// 35-38. sor: a nem tartott, a felhasznált és a visszakerülő szellemelem.
fn szellemelem_sorok(m: &mut Meres) {
    let (a, b) = (m.a.clone(), m.b.clone());
    m.uj_konyvtar();
    m.racs(vec![a.clone()]);
    m.torol(&a);
    // A törlés után a rács azonos sorában már a következő kép áll, és a
    // kijelölés még nem tükröződött újra a tálcára.
    m.ctx = TalcaKontextus::konyvtar(vec![b.clone()]);
    m.rogzit("35_tukrozott_kep_torlese");
    m.racs(Vec::new());
    m.rogzit("36_kijelolesvaltas_elsopri_a_nem_tartott_szellemet");

    m.uj_konyvtar();
    m.racs(vec![a.clone()]);
    m.talca
        .felhasznalt_beallit(std::slice::from_ref(&a.ut), true);
    m.torol(&a);
    m.racs(Vec::new());
    m.rogzit("37_a_felhasznalt_szellem_megmarad");

    m.uj_konyvtar();
    m.talca.megtart(std::slice::from_ref(&b));
    m.torol(&b);
    m.talca.megtart(std::slice::from_ref(&b));
    m.rogzit("38_visszakerulo_utvonal_uj_elem");
}

#[test]
fn meresi_tabla_egyezik_a_futtatott_picasapy_kimenettel() {
    let mut m = Meres::uj();
    konyvtar_sorok(&mut m);
    nezo_sorok(&mut m);
    racsvaltozas_sorok(&mut m);
    torolt_kijelolt_es_horgony_sorok(&mut m);
    urites_es_talcakijeloles_sorok(&mut m);
    szellemelem_sorok(&mut m);

    let mert: Vec<&str> = PICASAPY_MERES.lines().collect();
    let elteresek: Vec<String> = m
        .sorok
        .iter()
        .zip(mert.iter())
        .filter(|(rust_sor, mert_sor)| rust_sor.as_str() != **mert_sor)
        .map(|(rust_sor, mert_sor)| format!("PicasaPy: {mert_sor}\nRust:     {rust_sor}"))
        .collect();
    assert!(
        elteresek.is_empty(),
        "eltérő sorok:\n{}",
        elteresek.join("\n")
    );
    assert_eq!(m.sorok.len(), mert.len());
}
