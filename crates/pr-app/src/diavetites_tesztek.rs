//! A diavetítés modelljének egységtesztjei (#403).

use super::*;

fn minta_diak(db: usize) -> Vec<DiaElem> {
    (0..db)
        .map(|i| DiaElem {
            grid_id: Some(i),
            ut: PathBuf::from(format!("keptar/kep_{i}.jpg")),
            felirat: format!("Felirat {i}"),
            forgatas: 0,
        })
        .collect()
}

#[test]
fn ures_listaval_nem_indul() {
    let mut m = DiavetitesModell::uj();
    assert!(!m.indit(Vec::new(), 0, false, false, String::new()));
    assert!(!m.nyitva());
}

#[test]
fn normal_inditas_es_kezi_leptetes() {
    let mut m = DiavetitesModell::uj();
    assert!(m.indit(minta_diak(3), 1, false, false, String::new()));
    assert!(m.nyitva());
    assert!(m.lejatszik());
    assert_eq!(m.aktualis_index(), Some(1));
    assert!(!m.lista_vegen());

    assert_eq!(m.leptet_kezileg(1), Some(2));
    assert!(m.lista_vegen());
    // kezi elore a vegen visszafordul az elso kepre
    assert_eq!(m.leptet_kezileg(1), Some(0));
    // kezi hatra az elso kepen megall
    assert_eq!(m.leptet_kezileg(-1), None);
    assert_eq!(m.aktualis_index(), Some(0));
}

#[test]
fn automatikus_leptetes_ismetles_nelkul_megall_a_vegen() {
    let mut m = DiavetitesModell::uj();
    assert!(m.indit(minta_diak(2), 0, false, false, String::new()));
    assert_eq!(m.leptet_automatikusan(), LepesEredmeny::Valtott(1));
    assert!(m.lista_vegen());
    assert_eq!(m.leptet_automatikusan(), LepesEredmeny::ListaVege);
    assert!(m.nyitva());
    assert_eq!(m.aktualis_index(), Some(1));

    m.set_loop_mod(true);
    assert!(!m.lista_vegen());
    assert_eq!(m.leptet_automatikusan(), LepesEredmeny::Valtott(0));
}

#[test]
fn szunet_es_folytatas_normal_es_idorend_modban() {
    let mut m = DiavetitesModell::uj();
    assert!(m.indit(minta_diak(3), 0, false, false, String::new()));
    assert_eq!(m.lejatszas_kapcsol(), KapcsolasEredmeny::AllapotValtozott);
    assert!(!m.lejatszik());
    assert!(m.vezerlok_latszanak());
    assert!(m.space_szunet_vezerlok());
    // normal vetitesben folytataskor azonnal lep (#6929)
    assert_eq!(
        m.lejatszas_kapcsol(),
        KapcsolasEredmeny::Folytatva(LepesEredmeny::Valtott(1))
    );
    assert!(m.lejatszik());
    assert!(!m.vezerlok_latszanak());

    // idorendbol szunetelve indulva az elso folytatas cimkartyat usztat fel
    let mut idorend = DiavetitesModell::uj();
    assert!(idorend.indit(minta_diak(3), 0, true, true, "nyar".into()));
    assert!(!idorend.lejatszik());
    assert!(idorend.vezerlok_latszanak());
    assert!(idorend.cimkartya_fuggo());
    assert_eq!(
        idorend.lejatszas_kapcsol(),
        KapcsolasEredmeny::CimkartyaFeluszas
    );
    assert!(idorend.lejatszik());
    assert!(!idorend.cimkartya_fuggo());
    assert!(idorend.cimkartya_feluszas());
    assert_eq!(idorend.aktualis_index(), Some(0));
}

#[test]
fn diaido_atmenet_es_feliratmod() {
    let mut m = DiavetitesModell::uj();
    assert!(m.indit(minta_diak(2), 0, false, false, String::new()));
    assert_eq!(m.masodperc(), 3);
    assert!(!m.ido_beallit(0));
    assert!(!m.ido_beallit(21));
    assert!(m.ido_beallit(20));
    assert_eq!(m.masodperc(), 20);
    assert!(m.ido_beallit(1));
    assert_eq!(m.masodperc(), 1);

    assert_eq!(m.atmenet_kulcs(), "dissolve");
    assert!(m.atmenet_valaszt(0));
    assert_eq!(m.atmenet_kulcs(), "cut");
    assert!(!m.atmenet_valaszt(99));

    assert_eq!(m.aktualis_felirat(), "Felirat 0");
    m.felirat_mod_leptet();
    assert_eq!(m.aktualis_felirat(), "kep_0.jpg");
    m.felirat_mod_leptet();
    assert_eq!(m.aktualis_felirat(), "");
    m.felirat_mod_leptet();
    assert_eq!(m.aktualis_felirat(), "Felirat 0");
}

#[test]
fn dissolve_gorbe_es_cimkartya_szurkites() {
    assert_eq!(dissolve_alpha256(0.0, 3.0), 0);
    assert_eq!(dissolve_alpha256(2.0, 3.0), 256);
    let kozep = dissolve_alpha256(0.5, 3.0);
    assert!(kozep > 0 && kozep < 256);

    let kep = Pixelek {
        szel: 1,
        mag: 1,
        rgb: vec![255, 255, 255],
    };
    let szurke = cimkartya_szurkitve(&kep);
    assert_eq!(szurke.rgb, [95, 95, 95]);
}
