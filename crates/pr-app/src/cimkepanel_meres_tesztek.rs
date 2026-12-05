//! A PicasaPy Címkék paneljének mért táblája és összevetése a Rust modellel (#311).

use super::*;

#[path = "cimkepanel_meres_tablazat.rs"]
mod meres_tablazat;
pub(super) use meres_tablazat::PICASAPY_MERES;

fn kodol(szoveg: &str) -> String {
    let mut ki = String::with_capacity(szoveg.len());
    for jel in szoveg.chars() {
        if jel == ' '
            || (!jel.is_control() && !jel.is_whitespace() && !matches!(jel, '|' | '{' | '}' | '"'))
        {
            ki.push(jel);
        } else {
            ki.push_str(&format!("{{u{:04x}}}", jel as u32));
        }
    }
    ki
}

fn dekodol(mezo: &str) -> String {
    let mut ki = String::with_capacity(mezo.len());
    let mut maradek = mezo;
    while let Some(kezdet) = maradek.find("{u") {
        ki.push_str(&maradek[..kezdet]);
        let utan = &maradek[kezdet + 2..];
        if utan.len() >= 5 && utan.as_bytes()[4] == b'}' {
            if let Ok(kod) = u32::from_str_radix(&utan[..4], 16) {
                if let Some(jel) = char::from_u32(kod) {
                    ki.push(jel);
                    maradek = &utan[5..];
                    continue;
                }
            }
        }
        ki.push_str("{u");
        maradek = utan;
    }
    ki.push_str(maradek);
    ki
}

fn meres_segito(szoveg: Option<&str>) -> String {
    szoveg.map_or_else(|| "<none>".to_owned(), kodol)
}

fn bool_szoveg(ertek: bool) -> &'static str {
    if ertek {
        "true"
    } else {
        "false"
    }
}

fn kep(sor: usize, mappa: &str, nev: &str, cimkek: Option<&str>, irhato: bool) -> KepCimkeAdat {
    KepCimkeAdat::uj(sor, nev, mappa, cimkek, irhato)
}

fn kijeloltek(kepek: &[KepCimkeAdat], sorok: &[isize]) -> Vec<KepCimkeAdat> {
    sorok
        .iter()
        .filter_map(|&idx| {
            usize::try_from(idx)
                .ok()
                .and_then(|i| kepek.get(i).cloned())
        })
        .collect()
}

fn lathato_sor(kepek: &[KepCimkeAdat], sorok: &[isize]) -> String {
    let valasztottak = kijeloltek(kepek, sorok);
    lathato_cimkek(&valasztottak)
        .into_iter()
        .map(|c| kodol(&c.szoveg))
        .collect::<Vec<_>>()
        .join(",")
}

fn terv_eredmeny(kepek: &[KepCimkeAdat], terv: &MuveletTerv) -> String {
    kepek
        .iter()
        .map(|k| {
            let vegso = terv
                .valtozasok
                .iter()
                .find(|v| v.sor == k.sor)
                .map_or_else(|| k.cimkek.clone(), |v| v.ini_ertek.clone());
            format!("{}={}", k.nev, meres_segito(vegso.as_deref()))
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn beallitas_sor(nev: &str, ertek: &str) -> String {
    format!("{nev}={ertek}")
}

fn qml_lenyomat(
    nev: &str,
    kepek: &[KepCimkeAdat],
    beirt: &str,
    notext: bool,
    nyit_qcfg: bool,
    adds: &[String],
) -> String {
    let allapot = panel_allapota(kepek, beirt, false);
    format!(
        "qml|{nev}|input_en={}|plus_en={}|notext={}|qcfg={}|adds={}",
        bool_szoveg(allapot.beviteli_mezo_engedett),
        bool_szoveg(allapot.plusz_gomb_engedett),
        bool_szoveg(notext),
        bool_szoveg(nyit_qcfg),
        adds.iter().map(|s| kodol(s)).collect::<Vec<_>>().join(","),
    )
}

#[test]
fn a_mert_picasapy_tabla_a_spec_fejlec_kivetelevel_egyezik_a_rust_modellel() -> Result<(), String> {
    let mut sorok: Vec<String> = Vec::new();

    for (nev, nyers) in [
        ("none", None),
        ("ures", Some("")),
        ("csak_szokoz_es_vesszo", Some("  ,  , \t ")),
        ("egyszeru", Some("alpha, beta")),
        ("ekezetes_es_szokozok", Some("  Árvíz ,  tűrő  , , kék ")),
        (
            "ismetlodo_kis_nagy",
            Some("Nature, nature, ALPHA, Árvíz, árvíz"),
        ),
        (
            "vezerlo_szokoz",
            Some("\u{001c} alma \u{001f}, \u{00a0}körte "),
        ),
        ("belso_tobbszoros_szokoz", Some("a  b")),
        ("belso_nem_toro_szokoz", Some("a\u{00a0}b")),
    ] {
        let ki = cimkek_szetvalasztasa(nyers)
            .into_iter()
            .map(|s| kodol(&s))
            .collect::<Vec<_>>()
            .join(",");
        sorok.push(format!("split|{nev}|{}|{ki}", meres_segito(nyers)));
    }

    for (nev, nyers) in [
        ("ures", ""),
        ("csak_szokoz", "   \t  "),
        ("csak_vesszo", " , , "),
        ("vesszo_szokozze", "  első,   második  "),
        ("ekezetes_tobb_szokoz", "  Árvíz   tűrő\t\nTükör  "),
        ("vezerlo_szokoz", "\u{001c}  kék  \u{001f}"),
    ] {
        sorok.push(format!(
            "clean|{nev}|{}|{}",
            kodol(nyers),
            kodol(&cimke_tisztitas(nyers))
        ));
    }

    for (nev, nyers) in [
        ("ascii_vegyes", "Alpha BETA gamma"),
        ("ekezetes_nagybetu_marad", "Árvíz Éva Őr Űr ÄÖÜ ABC"),
        ("szam_es_jel", "2026-Tavasz_01!"),
    ] {
        sorok.push(format!(
            "ascii_fold|{nev}|{}|{}",
            kodol(nyers),
            kodol(&cimke_ascii_kisbetu(nyers))
        ));
    }

    type LathatoEset<'a> = (&'a str, &'a [Option<&'a str>], &'a [isize]);
    let lathato_esetek: &[LathatoEset<'_>] = &[
        ("ures_kijeloles", &[Some("alpha")], &[]),
        ("cimke_nelkuli_kepek", &[None, Some("")], &[0, 1]),
        (
            "egykepes_duplikacio_ascii",
            &[Some("Nature, nature, Alpha")],
            &[0],
        ),
        (
            "ekezetes_es_nagybetus_sorrend",
            &[Some("Árvíz, árvíz, zebra, Alpha")],
            &[0],
        ),
        (
            "ekezetes_vs_ekezet_nelkuli",
            &[Some("árvíz, arviz, Árvíz, béta")],
            &[0],
        ),
        (
            "tobb_kep_eltero_cimkekkel",
            &[
                Some("Nature, Alpha, Árvíz"),
                Some("nature, Beta, alpha"),
                Some("Nature, Gamma"),
            ],
            &[0, 1, 2],
        ),
        (
            "reszleges_kijeloles_elso_irasmod_marad",
            &[Some("alma, körte"), Some("ALMA, banán"), Some("KÖRTE")],
            &[1, 2],
        ),
        (
            "ervenytelen_sorindex_kimarad",
            &[Some("elso"), Some("masodik")],
            &[-1, 1, 99],
        ),
    ];
    for &(nev, nyers_kepek, kij) in lathato_esetek {
        let kepek: Vec<KepCimkeAdat> = nyers_kepek
            .iter()
            .enumerate()
            .map(|(i, kw)| kep(i, "/irhato", &format!("p{i}.png"), *kw, true))
            .collect();
        sorok.push(format!("visible|{nev}|{}", lathato_sor(&kepek, kij)));
    }

    let ro_kepek = [
        kep(0, "/irhato", "a.png", Some("egy"), true),
        kep(1, "/vedett", "b.png", Some("ketto"), false),
        kep(2, "/vedett", "c.png", Some("harom"), false),
        kep(3, "/irhato", "d.png", Some("negy"), true),
    ];
    for (nev, kij) in [
        ("ures", &[0isize; 0][..]),
        ("csak_irhato", &[0, 3][..]),
        ("egyetlen_irasvedett", &[1][..]),
        ("vegyes_irhato_es_vedett", &[0, 1][..]),
        ("ketto_ugyanabban_a_vedett_mappaban", &[1, 2][..]),
    ] {
        let valasztottak = kijeloltek(&ro_kepek, kij);
        sorok.push(format!(
            "readonly|{nev}|{}",
            bool_szoveg(kijeloles_csak_olvashato(&valasztottak))
        ));
    }

    let mut add_tisztitas = [
        kep(0, "/m", "a.png", Some("alpha"), true),
        kep(1, "/m", "b.png", None, true),
    ];
    let terv = hozzaadas_terve(&add_tisztitas, "  új   címke ,  ");
    sorok.push(format!(
        "plan|add_tisztitas_es_tobb_kep|{}",
        terv_eredmeny(&add_tisztitas, &terv)
    ));
    let _ = &mut add_tisztitas;

    let add_ascii = [
        kep(0, "/m", "a.png", Some("alpha, beta"), true),
        kep(1, "/m", "b.png", Some("beta"), true),
    ];
    sorok.push(format!(
        "plan|add_ismetlodes_ascii_kis_nagy|{}",
        terv_eredmeny(&add_ascii, &hozzaadas_terve(&add_ascii, "ALPHA"))
    ));

    let add_ekezetes = [
        kep(0, "/m", "a.png", Some("árvíz"), true),
        kep(1, "/m", "b.png", Some("arviz"), true),
    ];
    sorok.push(format!(
        "plan|add_ismetlodes_ekezetes_nagybetu|{}",
        terv_eredmeny(&add_ekezetes, &hozzaadas_terve(&add_ekezetes, "ÁRVÍZ"))
    ));

    let add_ures = [kep(0, "/m", "a.png", Some("alpha"), true)];
    sorok.push(format!(
        "plan|add_ures_nem_modosit|{}",
        terv_eredmeny(&add_ures, &hozzaadas_terve(&add_ures, "  ,  "))
    ));

    let add_mentett_belso_szokozok = [kep(0, "/m", "a.png", Some("a  b, c\u{00a0}d, keep"), true)];
    sorok.push(format!(
        "plan|add_mentett_belso_szokozok_megmaradnak|{}",
        terv_eredmeny(
            &add_mentett_belso_szokozok,
            &hozzaadas_terve(&add_mentett_belso_szokozok, "új")
        )
    ));

    let rem_mentett_belso_szokozok = [kep(
        0,
        "/m",
        "a.png",
        Some("a  b, c\u{00a0}d, törlendő"),
        true,
    )];
    sorok.push(format!(
        "plan|remove_mentett_belso_szokozok_megmaradnak|{}",
        terv_eredmeny(
            &rem_mentett_belso_szokozok,
            &eltavolitas_terve(&rem_mentett_belso_szokozok, "törlendő")
        )
    ));

    let rem_vegyes = [
        kep(0, "/m", "a.png", Some("árvíz, Árvíz, kék"), true),
        kep(1, "/m", "b.png", Some("arviz, kék"), true),
        kep(2, "/m", "c.png", None, true),
    ];
    sorok.push(format!(
        "plan|remove_vegyes_es_ekezetes_kis_nagy|{}",
        terv_eredmeny(&rem_vegyes, &eltavolitas_terve(&rem_vegyes, "ÁRVÍZ"))
    ));

    let rem_utolso = [kep(0, "/m", "a.png", Some("kék"), true)];
    sorok.push(format!(
        "plan|remove_utolso_cimke_torli_a_kulcsot|{}",
        terv_eredmeny(&rem_utolso, &eltavolitas_terve(&rem_utolso, "Kék"))
    ));

    let add_eszett = [
        kep(0, "/m", "a.png", Some("Straße, kék"), true),
        kep(1, "/m", "b.png", Some("STRAẞE, kék"), true),
    ];
    sorok.push(format!(
        "plan|add_casefold_eszett|{}",
        terv_eredmeny(&add_eszett, &hozzaadas_terve(&add_eszett, "straße"))
    ));

    let add_dz = [
        kep(0, "/m", "a.png", Some("ǅakovo"), true),
        kep(1, "/m", "b.png", Some("ǄAKOVO"), true),
    ];
    sorok.push(format!(
        "plan|add_casefold_dz|{}",
        terv_eredmeny(&add_dz, &hozzaadas_terve(&add_dz, "ǆakovo"))
    ));

    let rem_szigma = [
        kep(0, "/m", "a.png", Some("σοφίας, kék"), true),
        kep(1, "/m", "b.png", Some("Σοφίασ, kék"), true),
    ];
    sorok.push(format!(
        "plan|remove_casefold_szigma|{}",
        terv_eredmeny(&rem_szigma, &eltavolitas_terve(&rem_szigma, "ΣΟΦΊΑς"))
    ));

    let rem_ipont = [
        kep(0, "/m", "a.png", Some("İstanbul, kék"), true),
        kep(1, "/m", "b.png", Some("i\u{0307}stanbul, kék"), true),
    ];
    sorok.push(format!(
        "plan|remove_casefold_i_pont|{}",
        terv_eredmeny(&rem_ipont, &eltavolitas_terve(&rem_ipont, "İSTANBUL"))
    ));

    let jpeg_es_png = [
        kep(0, "/m", "a.jpg", None, true),
        kep(1, "/m", "b.png", None, true),
    ];
    let jp_terv = hozzaadas_terve(&jpeg_es_png, "Árvíz");
    let jp_index = jpeg_es_png
        .iter()
        .map(|k| {
            let vegso = jp_terv
                .valtozasok
                .iter()
                .find(|v| v.sor == k.sor)
                .map(|v| v.utana.join(","));
            format!("{}={}", k.nev, meres_segito(vegso.as_deref()))
        })
        .collect::<Vec<_>>()
        .join(";");
    let ini_ertek_sorhoz = |sor_idx: usize| -> Option<&str> {
        jp_terv
            .valtozasok
            .iter()
            .find(|v| v.sor == sor_idx)
            .and_then(|v| v.ini_modositas(true))
            .flatten()
    };
    sorok.push(format!(
        "plan_storage|jpeg_iptc_nem_ir_init|index={jp_index}|ini_jpg={}|ini_png={}",
        meres_segito(ini_ertek_sorhoz(0)),
        meres_segito(ini_ertek_sorhoz(1)),
    ));

    let mut gy = Gyorscimkek::uj();
    sorok.push(format!(
        "quick|alap_allapot|{}|{}",
        beallitas_sor("reserve", bool_szoveg(gy.legutobbiak_fenntartva())),
        beallitas_sor(
            "buttons",
            &gy.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));
    gy.beallit_szlot(0, "  Kézi0 , ");
    gy.beallit_szlot(2, "Utazás");
    gy.beallit_szlot(9, "Tél");
    gy.legutobbi_rogzites("Alpha");
    gy.legutobbi_rogzites("Beta");
    sorok.push(format!(
        "quick|ketto_recent_utan|{}|{}",
        beallitas_sor(
            "buttons",
            &gy.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        ),
        beallitas_sor(
            "config",
            &gy.kezi_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));
    gy.legutobbi_rogzites("Alpha");
    sorok.push(format!(
        "quick|azonos_recent_nem_rendez_at|{}",
        beallitas_sor(
            "buttons",
            &gy.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));
    gy.legutobbi_rogzites("alpha");
    sorok.push(format!(
        "quick|kisbetus_recent_ujnak_szamit|{}",
        beallitas_sor(
            "buttons",
            &gy.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));
    gy.beallit_legutobbiak_fenntartva(false);
    sorok.push(format!(
        "quick|reserve_kikapcsolva|{}",
        beallitas_sor(
            "buttons",
            &gy.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));
    gy.beallit_legutobbiak_fenntartva(true);
    gy.legutobbi_rogzites("  , ");
    sorok.push(format!(
        "quick|ures_add_nem_ir_recentbe|{}",
        beallitas_sor(
            "buttons",
            &gy.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));

    let mut gy2 = Gyorscimkek::uj();
    gy2.beallit_szlot(1, "Tartalék1");
    gy2.legutobbi_rogzites("CsakEgy");
    sorok.push(format!(
        "quick|egyetlen_recent_visszaesik_a_kezi_szlotra|{}",
        beallitas_sor(
            "buttons",
            &gy2.gomb_cimkek()
                .iter()
                .map(|s| kodol(s))
                .collect::<Vec<_>>()
                .join(",")
        )
    ));

    let af_kepek: Vec<KepCimkeAdat> = (1..=101)
        .map(|idx| {
            let kw = if idx == 1 {
                "Alpha".to_owned()
            } else {
                format!("t{idx:03}")
            };
            kep(idx - 1, "/af", &format!("f{idx:03}.png"), Some(&kw), true)
        })
        .collect();
    let mut af_gy = Gyorscimkek::uj();
    af_gy.legutobbi_rogzites("Alpha");
    af_gy.beallit_szlot(3, "  Kézi3 ");
    let mut mar_betoltott = Vec::new();
    let elso_af = af_gy.autofill_alkalmaz(&af_kepek, &mut mar_betoltott);
    af_gy.beallit_szlot(2, "");
    let masodik_af = af_gy.autofill_alkalmaz(&af_kepek, &mut mar_betoltott);
    sorok.push(format!(
        "quick|autofill_sorrend_es_mar_betoltott|elso={}|masodik={}",
        elso_af
            .iter()
            .map(|s| kodol(s))
            .collect::<Vec<_>>()
            .join(","),
        masodik_af
            .iter()
            .map(|s| kodol(s))
            .collect::<Vec<_>>()
            .join(","),
    ));
    let ures_af = Gyorscimkek::uj();
    sorok.push(format!(
        "quick|autofill_ures_konyvtar|elerheto={}",
        bool_szoveg(ures_af.autofill_elerheto(&[]))
    ));

    let irhato_kep = [kep(0, "/m", "a.png", None, true)];
    let vedett_kep = [kep(0, "/v", "a.png", None, false)];
    let submit_lenyomat = |nev: &str, kepek: &[KepCimkeAdat], beirt: &str, adds: &[String]| {
        let notext = matches!(
            beviteli_muvelet(kepek, beirt),
            BeviteliMuvelet::SzovegNelkuliParbeszed
        );
        let mezo_utana = if matches!(
            beviteli_muvelet(kepek, beirt),
            BeviteliMuvelet::Hozzaadas { .. }
        ) {
            ""
        } else {
            beirt
        };
        qml_lenyomat(nev, kepek, mezo_utana, notext, false, adds)
    };
    sorok.push(submit_lenyomat("nincs_kijeloles_ures_submit", &[], "", &[]));
    sorok.push(submit_lenyomat(
        "irasvedett_ures_submit",
        &vedett_kep,
        "",
        &[],
    ));
    let readonly_remove = [kep(0, "/vedett", "a.png", Some("régi"), false)];
    let remove_request = eltavolitas_terve(&readonly_remove, "régi");
    sorok.push(format!(
        "qml_readonly_remove|cimke_eltavolitas|readOnly=true|requested={}",
        remove_request
            .cimkek
            .first()
            .map_or_else(String::new, |c| kodol(c))
    ));
    sorok.push(submit_lenyomat("ures_szoveg_submit", &irhato_kep, "", &[]));
    sorok.push(submit_lenyomat(
        "csak_szokoz_submit",
        &irhato_kep,
        "   \t  ",
        &[],
    ));
    // A mért adds érték a QML tokenjeinek PicasaPy-vezérlő általi tisztítása.
    // A modell azonos bemenetből állítja elő a hozzáadandó címkéket.
    let vesszos = "  tag1 , , Árvíz  tűrő , tag1  ";
    let qml_tokenek = beirt_cimkek_bontasa(vesszos);
    let vesszos_allapot = panel_allapota(&irhato_kep, vesszos, false);
    sorok.push(submit_lenyomat(
        "vesszos_submit",
        &irhato_kep,
        vesszos,
        &qml_tokenek,
    ));
    let mezo_utana = match beviteli_muvelet(&irhato_kep, vesszos) {
        BeviteliMuvelet::Hozzaadas { .. } => String::new(),
        _ => vesszos.to_owned(),
    };
    sorok.push(format!(
        "qml_extra|vesszos_plus_es_mezo|plus_elotte={}|mezo_utana={}",
        bool_szoveg(vesszos_allapot.plusz_gomb_engedett),
        kodol(&mezo_utana)
    ));

    for (nev, jel) in [
        ("u001c", "\u{001c}"),
        ("u001d", "\u{001d}"),
        ("u001e", "\u{001e}"),
        ("u001f", "\u{001f}"),
        ("ufeff", "\u{feff}"),
    ] {
        let allapot = panel_allapota(&irhato_kep, jel, false);
        let notext = matches!(
            beviteli_muvelet(&irhato_kep, jel),
            BeviteliMuvelet::SzovegNelkuliParbeszed
        );
        sorok.push(format!(
            "qml_trim|{nev}|plus_elotte={}|notext={}",
            bool_szoveg(allapot.plusz_gomb_engedett),
            bool_szoveg(notext),
        ));
    }

    let mut qml_gy = Gyorscimkek::uj();
    qml_gy.beallit_szlot(2, "Kirándulás");
    let gombok_kattintas_elott = qml_gy.gombok(true);
    let q0 = qml_gy.kattintas_terve(0, &irhato_kep);
    sorok.push(qml_lenyomat(
        "ures_gyorscimke_kattintas",
        &irhato_kep,
        "",
        false,
        matches!(q0, GyorscimkeKattintasTerv::KonfiguracioMegnyitasa),
        &[],
    ));
    let q2 = qml_gy.kattintas_terve(2, &irhato_kep);
    let q2_adds = match q2 {
        GyorscimkeKattintasTerv::Hozzaadas { terv, .. } => terv.cimkek,
        _ => Vec::new(),
    };
    sorok.push(qml_lenyomat(
        "nem_ures_gyorscimke_kattintas",
        &irhato_kep,
        "",
        false,
        false,
        &q2_adds,
    ));

    let elrendezes = gyorscimke_elrendezes();
    let row_counts = elrendezes
        .sorok
        .iter()
        .map(|s| s.len().to_string())
        .collect::<Vec<_>>()
        .join(",");
    let btn_h = elrendezes.sorok[0].first().map_or(0, |g| g.magassag);
    sorok.push(format!(
        "qml_layout|gyorscimke_sorok|counts={row_counts}|divider={}|btn_h={btn_h}|q0_text={}|q0_tip={}|notext_msg={}",
        bool_szoveg(elrendezes.elvalaszto_elso_sor_utan.magassag == 3),
        kodol(&gombok_kattintas_elott[0].felirat),
        kodol(&gombok_kattintas_elott[0].sugo),
        kodol(SZOVEG_NELKULI_UZENET_ANGOL),
    ));

    let egy_fejlec_kep = [kep(0, "/m", "egy.jpg", None, true)];
    let ket_fejlec_kep = [
        kep(0, "/m", "a.jpg", None, true),
        kep(1, "/m", "b.jpg", None, true),
    ];
    sorok.push(format!(
        "qml_heading|egyelem_es_teljes_album|ures={}|egy={}|egy_teljes={}|tobb={}",
        kodol(&panel_allapota(&[], "", false).fejlec.angol_szoveg()),
        kodol(
            &panel_allapota(&egy_fejlec_kep, "", false)
                .fejlec
                .angol_szoveg()
        ),
        kodol(
            &panel_allapota(&egy_fejlec_kep, "", true)
                .fejlec
                .angol_szoveg()
        ),
        kodol(
            &panel_allapota(&ket_fejlec_kep, "", false)
                .fejlec
                .angol_szoveg()
        ),
    ));

    let mut recent_gy = Gyorscimkek::uj();
    recent_gy.beallit_szlot(2, "Kirándulás");
    let _ = recent_gy.beirt_hozzaadasa(&irhato_kep, "  Alpha , Beta  ", &[]);
    let recent_gepelt = recent_gy
        .gomb_cimkek()
        .iter()
        .map(|s| kodol(s))
        .collect::<Vec<_>>()
        .join(",");
    let _ = recent_gy.kattintas_terve(2, &irhato_kep);
    let recent_gyors = recent_gy
        .gomb_cimkek()
        .iter()
        .map(|s| kodol(s))
        .collect::<Vec<_>>()
        .join(",");
    recent_gy.beallit_legutobbiak_fenntartva(false);
    let _ = recent_gy.beirt_hozzaadasa(&irhato_kep, "Gamma", &[]);
    let recent_ki = recent_gy
        .gomb_cimkek()
        .iter()
        .map(|s| kodol(s))
        .collect::<Vec<_>>()
        .join(",");
    recent_gy.beallit_legutobbiak_fenntartva(true);
    let recent_ujra = recent_gy
        .gomb_cimkek()
        .iter()
        .map(|s| kodol(s))
        .collect::<Vec<_>>()
        .join(",");
    sorok.push(format!(
        "qml_recent|gepelt_es_gyorscimke|gepelt={recent_gepelt}|gyors={recent_gyors}|reserve_ki={recent_ki}|reserve_ujra={recent_ujra}"
    ));

    // A `0x0063ae00` fejléc eltérését a külön spec teszt ellenőrzi.
    let kapott = sorok
        .iter()
        .filter(|sor| !sor.starts_with("qml_heading|egyelem_es_teljes_album|"))
        .cloned()
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    if PICASAPY_MERES.is_empty() {
        return Err("A PICASAPY_MERES tábla üres".to_owned());
    }
    let dekodolt_ures_ellenorzes = dekodol("a{u000a}b");
    if dekodolt_ures_ellenorzes != "a\nb" {
        return Err("Dekódolási hiba".to_owned());
    }
    let egyezo_meres = PICASAPY_MERES
        .lines()
        .filter(|sor| {
            !sor.starts_with("spec_diff|")
                && !sor.starts_with("qml_heading|egyelem_es_teljes_album|")
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    assert_eq!(kapott, egyezo_meres);
    Ok(())
}

#[test]
fn a_spec_elteres_autofill_szokoz_mert_mintaja_igazolja_a_kulonbseget() {
    let mert_sor = PICASAPY_MERES
        .lines()
        .find(|sor| sor.starts_with("spec_diff|autofill_szokoz_picasapy|"));
    assert_eq!(
        mert_sor,
        Some("spec_diff|autofill_szokoz_picasapy|candidates=Alpha,Beta")
    );

    // A PicasaPy `_split_keywords`-szel levágja a szóközöket (`Alpha`, `Beta`), míg a spec
    // (`0x00437380`, `0x009881d0`) megőrzi a szóközöket és a nem üres szóköz-tokent is.
    let gy = Gyorscimkek::uj();
    let konyvtar = [kep(
        0,
        "/af",
        "s1.png",
        Some("  Alpha , Beta  , ,   "),
        true,
    )];
    assert_eq!(
        gy.autofill_jeloltek(&konyvtar),
        vec!["  Alpha ", " Beta  ", " ", "   "]
    );
}
