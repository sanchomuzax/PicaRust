use std::collections::BTreeMap;

use super::{
    egyetlen_engedelyezett, felold, kotes_engedelyezett, Allapot, Felulet, Hatokor, Kotes,
    Nezettipus, ParancsAzonosito, TiltoFeltetel, KOTESEK,
};

/// Könyvtári rács lemezmappában, egy kijelölt, mentetlen szerkesztésű képpel és beilleszthető
/// vágólappal.
pub(super) fn racs() -> Allapot {
    Allapot {
        felulet: Felulet::Racs,
        nezettipus: Nezettipus::Mappa,
        szovegmezo_fokuszban: false,
        keresomezo_fokuszban: false,
        kereses_aktiv: false,
        diavetites_fut: false,
        aktiv_konyvtari_mappa: true,
        van_nyitott_projektlap: false,
        aktualis_mappa_utvonala_nem_ures: true,
        kijelolt_sorok: 1,
        aktualis_nezet_ures: false,
        nezoben_aktualis_kep: false,
        megnyitott_sajat_album_ures: false,
        mentetlen_szerkesztes_a_celban: true,
        beillesztes_engedelyezett: true,
        talcaban_van_kijeloles: false,
    }
}

/// Néző lemezmappából, aktuális képpel és szándékosan rácsbeli kijelölés nélkül.
pub(super) fn nezo() -> Allapot {
    Allapot {
        felulet: Felulet::Nezo,
        kijelolt_sorok: 0,
        nezoben_aktualis_kep: true,
        ..racs()
    }
}

/// Aktív, nem könyvtári projektlap, lemezmappából nyitott könyvtár mellett.
pub(super) fn projektlap() -> Allapot {
    Allapot {
        felulet: Felulet::ProjektlapSav,
        aktiv_konyvtari_mappa: false,
        van_nyitott_projektlap: true,
        ..racs()
    }
}

pub(super) fn parancs(billentyu: &str, allapot: Allapot) -> Option<ParancsAzonosito> {
    felold(billentyu, allapot).map(|kotes| kotes.parancsazonosito)
}

fn ellenorizd(billentyu: &str, parancsazonosito: ParancsAzonosito) {
    assert_eq!(
        parancs(billentyu, racs()),
        Some(parancsazonosito),
        "hibás vagy hiányzó parancs: {billentyu}"
    );
}

/// A modell 12 logikai állapotának minden kombinációja (a kijelölés 0, 1 és 3 sorral).
pub(super) fn minden_allapot() -> Vec<Allapot> {
    let mut allapotok = Vec::new();
    for felulet in [
        Felulet::Racs,
        Felulet::Nezo,
        Felulet::Egyeb,
        Felulet::Talka,
        Felulet::ProjektlapSav,
    ] {
        for nezettipus in [
            Nezettipus::Mappa,
            Nezettipus::Album,
            Nezettipus::EmberekAlbum,
            Nezettipus::Gyujtemeny,
        ] {
            for kijelolt_sorok in [0, 1, 3] {
                allapotok.extend((0_u16..4096).map(|bitek| Allapot {
                    felulet,
                    nezettipus,
                    szovegmezo_fokuszban: bitek & 1 != 0,
                    keresomezo_fokuszban: bitek & 2 != 0,
                    kereses_aktiv: bitek & 4 != 0,
                    diavetites_fut: bitek & 8 != 0,
                    aktiv_konyvtari_mappa: bitek & 16 != 0,
                    van_nyitott_projektlap: bitek & 2048 != 0,
                    aktualis_mappa_utvonala_nem_ures: bitek & 32 != 0,
                    kijelolt_sorok,
                    aktualis_nezet_ures: bitek & 512 != 0,
                    nezoben_aktualis_kep: bitek & 64 != 0,
                    megnyitott_sajat_album_ures: false,
                    mentetlen_szerkesztes_a_celban: bitek & 128 != 0,
                    beillesztes_engedelyezett: bitek & 256 != 0,
                    talcaban_van_kijeloles: bitek & 1024 != 0,
                }));
            }
        }
    }
    allapotok
}

#[test]
fn a_ctrl_a_az_osszes_kijelolese_parancsra_oldodik_fel() {
    ellenorizd("Ctrl+A", ParancsAzonosito::OsszesKijelolese);
}

#[test]
fn a_ctrl_d_a_kijeloles_torlese_parancsra_oldodik_fel() {
    ellenorizd("Ctrl+D", ParancsAzonosito::KijelolesTorlese);
}

#[test]
fn a_ctrl_i_a_kijeloles_megforditasa_parancsra_oldodik_fel() {
    ellenorizd("Ctrl+I", ParancsAzonosito::KijelolesMegforditasa);
}

#[test]
fn a_ctrl_k_a_cimkek_panel_parancsra_oldodik_fel() {
    ellenorizd("Ctrl+K", ParancsAzonosito::CimkekPanel);
}

#[test]
fn a_ctrl_8_a_csillag_valtasara_oldodik_fel() {
    ellenorizd("Ctrl+8", ParancsAzonosito::CsillagAllapotValtas);
}

#[test]
fn az_f4_a_csillagvezerlo_parancsra_oldodik_fel() {
    ellenorizd("F4", ParancsAzonosito::CsillagAllapotValtas);
}

#[test]
fn az_f3_a_keresogomb_parancsra_oldodik_fel() {
    ellenorizd("F3", ParancsAzonosito::Keresogomb);
}

#[test]
fn a_ctrl_f_a_keresogomb_parancsra_oldodik_fel() {
    ellenorizd("Ctrl+F", ParancsAzonosito::Keresogomb);
}

#[test]
fn az_f5_a_mappafrissitesi_keresre_oldodik_fel() {
    ellenorizd("F5", ParancsAzonosito::MappaFrissites);
}

#[test]
fn a_ctrl_f6_a_masodpeldany_keresesre_oldodik_fel() {
    ellenorizd("Ctrl+F6", ParancsAzonosito::MasodpeldanyKereses);
}

#[test]
fn a_ctrl_shift_g_a_geocimkezes_parancsra_oldodik_fel() {
    ellenorizd("Ctrl+Shift+G", ParancsAzonosito::Geocimkezes);
}

#[test]
fn a_ctrl_delete_a_racsban_lemezrol_torlesre_oldodik_fel() {
    ellenorizd("Ctrl+Delete", ParancsAzonosito::LemezrolTorles);
}

#[test]
fn a_leltar_tizenkent_kert_billentyuje_mind_a_kotestablaban_van() {
    let kert = [
        "Ctrl+A",
        "Ctrl+D",
        "Ctrl+I",
        "Ctrl+K",
        "Ctrl+8",
        "F4",
        "F3",
        "Ctrl+F",
        "F5",
        "Ctrl+F6",
        "Ctrl+Shift+G",
        "Ctrl+Delete",
    ];
    for billentyu in kert {
        let sorok = KOTESEK
            .iter()
            .filter(|kotes| kotes.billentyu == billentyu)
            .count();
        // A törlés nézettípusonként külön parancs: mappa, album, Emberek-album.
        let vart = if billentyu == "Ctrl+Delete" { 3 } else { 1 };
        assert_eq!(sorok, vart, "hibás sorszám: {billentyu}");
    }
}

#[test]
fn semmilyen_allapotban_nem_illeszkedik_ket_kotes_ugyanarra_a_billentyure() {
    for allapot in minden_allapot() {
        let mut elok: BTreeMap<&str, Vec<ParancsAzonosito>> = BTreeMap::new();
        for kotes in KOTESEK
            .iter()
            .filter(|kotes| kotes_engedelyezett(kotes, allapot))
        {
            elok.entry(kotes.billentyu)
                .or_default()
                .push(kotes.parancsazonosito);
        }
        for (billentyu, parancsok) in elok {
            // Spec 3.3: a `Ctrl+3` két menürekordja a rácsban egyszerre él; más pár nem.
            let ctrl3_menupar = billentyu == "Ctrl+3"
                && allapot.felulet == Felulet::Racs
                && parancsok.len() == 2
                && parancsok.contains(&ParancsAzonosito::SzerkesztesiNezet)
                && parancsok.contains(&ParancsAzonosito::KepNezeteSzerkesztese);
            assert!(
                parancsok.len() == 1 || ctrl3_menupar,
                "ütközés: {billentyu} {parancsok:?} {allapot:?}"
            );
        }
    }
}

#[test]
fn utkozo_tablabol_egyik_kotes_sem_oldodik_fel() {
    let elso = Kotes {
        billentyu: "F9",
        parancsazonosito: ParancsAzonosito::Sugo,
        hatokor: Hatokor::Mindenhol,
        nezettipusok: &[Nezettipus::Mappa],
        tiltasi_feltetel: TiltoFeltetel::MindenholSzovegNelkul,
        menutetelek: &[],
        forras: "teszt",
    };
    let masodik = Kotes {
        parancsazonosito: ParancsAzonosito::Email,
        ..elso
    };
    assert_eq!(egyetlen_engedelyezett(&[elso], "F9", racs()), Some(&elso));
    assert_eq!(egyetlen_engedelyezett(&[elso, masodik], "F9", racs()), None);
}

/// Spec 10.3 `Ctrl+3` (`0x005e624f`: `thumbui/fullview`) és 2.5 #21 („Edit View”): a billentyű a
/// Nézet menü parancsát adja. Ez a két rekord táblabeli sorrendjétől nem függhet.
#[test]
fn a_ctrl_3_a_tabla_sorrendjetol_fuggetlenul_a_szerkesztesi_nezet() {
    let forditott: Vec<Kotes> = KOTESEK.iter().rev().copied().collect();
    for tabla in [KOTESEK, forditott.as_slice()] {
        assert_eq!(
            egyetlen_engedelyezett(tabla, "Ctrl+3", racs()).map(|kotes| kotes.parancsazonosito),
            Some(ParancsAzonosito::SzerkesztesiNezet),
            "spec 10.3: Ctrl+3"
        );
    }
}

/// Spec 5: kijelölés nélkül a `Delete` tiltott. A PicasaPy üresalbumos ágának jelzője
/// (`canDeleteOpenEmptyAlbum`, #7208) ezért semmilyen állapotban egyetlen kötést sem kapcsol be
/// vagy ki; a [`minden_allapot`] invariánsai így az igaz értékére is állnak.
#[test]
fn az_ures_sajat_album_jelzoje_egyetlen_kotest_sem_valtoztat() {
    for allapot in minden_allapot() {
        let ures_albummal = Allapot {
            megnyitott_sajat_album_ures: true,
            ..allapot
        };
        for kotes in KOTESEK {
            assert_eq!(
                kotes_engedelyezett(kotes, ures_albummal),
                kotes_engedelyezett(kotes, allapot),
                "spec 5: {} {ures_albummal:?}",
                kotes.billentyu
            );
        }
    }
}

/// Spec 5 (`Delete` kontextusfüggő) és „A néző ága”: albumból és Emberek-albumból egyik törlő
/// billentyű sem nyúlhat a fájlhoz, sem a Lomtárba, sem véglegesen.
#[test]
fn lemezrol_torles_csak_lemezmappaban_oldodhat_fel() {
    let mut lomtaras = 0_usize;
    for allapot in minden_allapot() {
        for billentyu in ["Delete", "Ctrl+Delete"] {
            let kapott = parancs(billentyu, allapot);
            let lemezes = kapott == Some(ParancsAzonosito::LemezrolTorles);
            assert!(
                !lemezes || allapot.nezettipus == Nezettipus::Mappa,
                "{billentyu} {allapot:?}"
            );
            lomtaras += usize::from(kapott == Some(ParancsAzonosito::LemezrolTorles));
        }
    }
    assert!(lomtaras > 0);
}

#[test]
fn a_torles_jelentese_a_nezettipustol_fugg_a_racsban_es_a_nezoben() {
    let vart = [
        (Nezettipus::Mappa, Some(ParancsAzonosito::LemezrolTorles)),
        (
            Nezettipus::Album,
            Some(ParancsAzonosito::EltavolitasAlbumbol),
        ),
        (
            Nezettipus::EmberekAlbum,
            Some(ParancsAzonosito::EltavolitasEmberekAlbumbol),
        ),
        (Nezettipus::Gyujtemeny, None),
    ];
    for (nezettipus, vart_parancs) in vart {
        let racsban = Allapot {
            nezettipus,
            ..racs()
        };
        let nezoben = Allapot {
            nezettipus,
            ..nezo()
        };
        for billentyu in ["Delete", "Ctrl+Delete"] {
            assert_eq!(
                parancs(billentyu, racsban),
                vart_parancs,
                "{billentyu} {racsban:?}"
            );
        }
        assert_eq!(parancs("Ctrl+Delete", nezoben), vart_parancs, "{nezoben:?}");
        // A menüsáv Delete sora a nézőben is él (spec 3.3 és 6.).
        assert_eq!(parancs("Delete", nezoben), vart_parancs, "{nezoben:?}");
    }
}

#[test]
fn a_nezoben_a_torles_nem_a_kijelolt_racssorokhoz_kotott() {
    assert_eq!(
        parancs("Ctrl+Delete", nezo()),
        Some(ParancsAzonosito::LemezrolTorles),
        "a nézőben kijelölés nélkül nem él"
    );
}

#[test]
fn a_nezoben_aktualis_kep_nelkul_a_racsbeli_kijeloles_nem_eleg() {
    let allapot = Allapot {
        kijelolt_sorok: 1,
        nezoben_aktualis_kep: false,
        ..nezo()
    };
    for billentyu in ["Delete", "Ctrl+Delete", "Ctrl+Enter"] {
        assert_eq!(parancs(billentyu, allapot), None, "{billentyu}");
    }
}

#[test]
fn a_racsban_a_torles_csak_kijelolt_sor_eseten_el() {
    let allapot = Allapot {
        kijelolt_sorok: 0,
        nezoben_aktualis_kep: true,
        ..racs()
    };
    for billentyu in ["Delete", "Ctrl+Delete"] {
        assert_eq!(parancs(billentyu, allapot), None, "{billentyu}");
    }
}

#[test]
fn mas_feluleten_a_kephez_kotott_billentyuk_nem_oldodnek_fel() {
    let allapot = Allapot {
        felulet: Felulet::Egyeb,
        nezoben_aktualis_kep: true,
        ..racs()
    };
    for billentyu in ["Delete", "Ctrl+Delete", "Ctrl+Enter", "Alt+Enter", "Ctrl+3"] {
        assert_eq!(parancs(billentyu, allapot), None, "{billentyu}");
    }
    assert_eq!(parancs("F1", allapot), Some(ParancsAzonosito::Sugo));
}

#[test]
fn a_racsban_a_ctrl_4_es_a_ctrl_enter_egyertelmu() {
    assert_eq!(
        parancs("Ctrl+4", racs()),
        Some(ParancsAzonosito::Diavetites)
    );
    assert_eq!(
        parancs("Ctrl+Enter", racs()),
        Some(ParancsAzonosito::FajlLemezenKeresese)
    );
}

/// PicasaPy `shortcutLocateOnDisk` (#4631) és az eredeti `0x005c8320` (`0x005c8493`): kijelölt
/// képnél a fájl keresése fut, kijelölés nélkül a mappáé.
#[test]
fn a_ctrl_enter_celja_a_kijelolestol_es_a_nezettipustol_fugg() {
    let kijeloles_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    assert_eq!(
        parancs("Ctrl+Enter", kijeloles_nelkul),
        Some(ParancsAzonosito::MappaLemezenKeresese)
    );
    let ures_utvonal = Allapot {
        aktualis_mappa_utvonala_nem_ures: false,
        ..kijeloles_nelkul
    };
    assert_eq!(parancs("Ctrl+Enter", ures_utvonal), None);

    for nezettipus in [Nezettipus::Album, Nezettipus::EmberekAlbum] {
        let kijelolt = Allapot {
            nezettipus,
            ..racs()
        };
        assert_eq!(
            parancs("Ctrl+Enter", kijelolt),
            Some(ParancsAzonosito::FajlLemezenKeresese)
        );
        let ures = Allapot {
            nezettipus,
            ..kijeloles_nelkul
        };
        assert_eq!(parancs("Ctrl+Enter", ures), None, "{nezettipus:?}");
    }

    for alap in [racs(), kijeloles_nelkul] {
        let gyujtemeny = Allapot {
            nezettipus: Nezettipus::Gyujtemeny,
            ..alap
        };
        assert_eq!(
            parancs("Ctrl+Enter", gyujtemeny),
            Some(ParancsAzonosito::MappaLemezenKeresese)
        );
    }

    assert_eq!(
        parancs("Ctrl+Enter", nezo()),
        Some(ParancsAzonosito::FajlLemezenKeresese)
    );
}

#[test]
fn az_alt_enter_a_racsban_es_a_nezoben_is_a_tulajdonsagokra_oldodik_fel() {
    ellenorizd("Alt+Enter", ParancsAzonosito::Tulajdonsagok);
    assert_eq!(
        parancs("Alt+Enter", nezo()),
        Some(ParancsAzonosito::Tulajdonsagok)
    );
}

#[test]
fn a_ctrl_3_racsbeli_menuparja_egy_billentyus_muveletet_ad() {
    ellenorizd("Ctrl+3", ParancsAzonosito::SzerkesztesiNezet);
    let kep_nelkul = Allapot {
        kijelolt_sorok: 0,
        ..racs()
    };
    assert_eq!(parancs("Ctrl+3", kep_nelkul), None);
    assert_eq!(
        parancs("Ctrl+3", nezo()),
        None,
        "spec 3.3: mindkét Ctrl+3 menürekord a könyvtári rácshoz tartozik"
    );
}

#[test]
fn a_konyvtari_kotesek_nem_oldodnek_fel_a_nezoben() {
    for billentyu in [
        "Ctrl+A",
        "Ctrl+D",
        "Ctrl+I",
        "Ctrl+K",
        "Ctrl+8",
        "F3",
        "Ctrl+F",
        "F5",
        "Ctrl+F6",
        "Ctrl+Shift+G",
        "Ctrl+5",
    ] {
        assert_eq!(parancs(billentyu, nezo()), None, "nézőben él: {billentyu}");
    }
    assert_eq!(
        parancs("Ctrl+Delete", nezo()),
        Some(ParancsAzonosito::LemezrolTorles)
    );
    assert_eq!(
        parancs("F4", nezo()),
        Some(ParancsAzonosito::CsillagAllapotValtas)
    );
}

#[test]
fn a_ctrl_f_kivetelehez_keresofokusz_es_aktiv_kereses_is_kell() {
    let allapot = Allapot {
        szovegmezo_fokuszban: true,
        keresomezo_fokuszban: true,
        kereses_aktiv: false,
        ..racs()
    };
    assert_eq!(parancs("Ctrl+F", allapot), None);

    let allapot = Allapot {
        szovegmezo_fokuszban: true,
        keresomezo_fokuszban: false,
        kereses_aktiv: true,
        ..racs()
    };
    assert_eq!(parancs("Ctrl+F", allapot), None);

    let allapot = Allapot {
        szovegmezo_fokuszban: true,
        keresomezo_fokuszban: true,
        kereses_aktiv: true,
        ..nezo()
    };
    assert_eq!(parancs("Ctrl+F", allapot), None);
}

#[test]
fn a_diavetites_alatt_is_elo_kotesek_feloldodnak() {
    let allapot = Allapot {
        diavetites_fut: true,
        ..racs()
    };
    for billentyu in [
        "Ctrl+A",
        "Ctrl+D",
        "Ctrl+I",
        "Ctrl+K",
        "Ctrl+4",
        "Delete",
        "Ctrl+Delete",
        "F5",
    ] {
        assert!(
            parancs(billentyu, allapot).is_some(),
            "diavetítés alatt nem oldódik fel: {billentyu}"
        );
    }
}

#[test]
fn az_f5_csak_aktiv_es_nem_ures_konyvtari_mappaban_el() {
    let nem_aktiv = Allapot {
        aktiv_konyvtari_mappa: false,
        ..racs()
    };
    assert_eq!(parancs("F5", nem_aktiv), None);

    let ures_utvonal = Allapot {
        aktualis_mappa_utvonala_nem_ures: false,
        ..racs()
    };
    assert_eq!(parancs("F5", ures_utvonal), None);
}
