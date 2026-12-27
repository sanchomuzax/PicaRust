use super::*;

pub(super) fn foto(nev: &str, video: bool) -> TalcaFoto {
    TalcaFoto::uj(format!("/album/{nev}"), video)
}

/// A spec 5. őrfeltételének üzenete, hibaparancsként.
pub(super) fn ures_talca_hiba() -> TalcaParancs {
    TalcaParancs::UresTalcaHiba {
        uzenet_angol: ORFELTETEL_UZENET_ANGOL,
        uzenet_magyar: ORFELTETEL_UZENET_MAGYAR,
    }
}

/// Egy tálcát módosító lépés, a hibaüzenetben használt nevével.
pub(super) type Lepes = (&'static str, fn(&mut KepTalca));

#[test]
fn a_talca_uj_peldanya_ures_es_memoriaban_el() {
    let talca = KepTalca::uj();
    assert!(talca.ures());
    assert_eq!(talca.darab(), 0);
    assert!(talca.talca_kijeloles().is_empty());
    assert_eq!(talca.talca_horgony(), None);
    assert!(!talca.urites_megerosites_fuggoben());
}

#[test]
fn a_negy_scratch_vezerlo_felirat_nelkuli_pontosan_egyezo_sugoju() {
    assert_eq!(SCRATCH_VEZERLOK.len(), 4);
    assert_eq!(
        SCRATCH_VEZERLOK[0],
        ScratchVezerlo {
            azonosito: "thumbui/scratchlabel",
            van_gombfelirat: false,
            felirat_angol: "Selection",
            felirat_magyar: "Kijelölés",
            sugo_angol: "",
            sugo_magyar: "",
        }
    );
    assert_eq!(
        SCRATCH_VEZERLOK[1],
        ScratchVezerlo {
            azonosito: "thumbui/scratchhold",
            van_gombfelirat: false,
            felirat_angol: "",
            felirat_magyar: "",
            sugo_angol: "Hold selected items",
            sugo_magyar: "Kijelölt elemek megőrzése",
        }
    );
    assert_eq!(
        SCRATCH_VEZERLOK[2],
        ScratchVezerlo {
            azonosito: "thumbui/scratchclear",
            van_gombfelirat: false,
            felirat_angol: "",
            felirat_magyar: "",
            sugo_angol: "Clear items from the selection",
            sugo_magyar: "Elemek eltávolítása a kijelölésből",
        }
    );
    assert_eq!(
        SCRATCH_VEZERLOK[3],
        ScratchVezerlo {
            azonosito: "thumbui/addtobuttcon",
            van_gombfelirat: false,
            felirat_angol: "",
            felirat_magyar: "",
            sugo_angol: "Add selected items to an Album",
            sugo_magyar: "Kijelölt elemek hozzáadása albumhoz",
        }
    );
}

#[test]
fn a_spec_4_es_5_megerosito_es_orfeltetel_szovegei_teljesek() {
    assert_eq!(
        TELJES_URITES_KERDES_ANGOL,
        "This will clear your entire tray. Are you sure you want to do this?"
    );
    assert_eq!(
        TELJES_URITES_KERDES_MAGYAR,
        "Ezzel a művelettel a teljes tálcát kiüríti. Biztosan ezt szeretné tenni?"
    );
    assert_eq!(TELJES_URITES_IGEN_ANGOL, "Clear Tray");
    assert_eq!(TELJES_URITES_IGEN_MAGYAR, "Törlés a tálcáról");
    assert_eq!(
        REGI_ELEMEK_URITES_KERDES_ANGOL,
        "Would you like to clear your old held items from the tray?"
    );
    assert_eq!(
        REGI_ELEMEK_URITES_KERDES_MAGYAR,
        "El szeretné távolítani a tálcán régóta tárolt elemeket?"
    );
    assert_eq!(REGI_ELEMEK_URITES_IGEN_ANGOL, "Clear Tray");
    assert_eq!(REGI_ELEMEK_URITES_IGEN_MAGYAR, "Törlés a tálcáról");
    assert_eq!(REGI_ELEMEK_URITES_NEM_ANGOL, "Don't Clear");
    assert_eq!(REGI_ELEMEK_URITES_NEM_MAGYAR, "Törlés mellőzése");
    assert_eq!(
        ORFELTETEL_UZENET_ANGOL,
        "You must have images in the Picture Tray to do this."
    );
    assert_eq!(
        ORFELTETEL_UZENET_MAGYAR,
        "A művelet elvégzéséhez a képtálcán elemeknek kell lenniük."
    );
}

#[test]
fn a_clear_megerositesi_kerdest_ad_es_csak_megerosites_utan_urit() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    let ctx = TalcaKontextus::konyvtar(vec![b.clone()]);
    talca.megtart(std::slice::from_ref(&a));
    talca.kijeloles_valtozik(std::slice::from_ref(&b));
    talca.felhasznalt_beallit(std::slice::from_ref(&b.ut), true);
    talca.talca_kattintas(0, false, false);
    talca.megjegyzett_darab_frissit();

    assert_eq!(talca.vegrehajt(TalcaMuvelet::UritesMegerosites, &ctx), None);
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::Urites, &ctx),
        Some(TalcaParancs::UritesMegerositesKeres {
            kerdes_angol: TELJES_URITES_KERDES_ANGOL,
            kerdes_magyar: TELJES_URITES_KERDES_MAGYAR,
            igen_angol: TELJES_URITES_IGEN_ANGOL,
            igen_magyar: TELJES_URITES_IGEN_MAGYAR,
        })
    );
    assert!(talca.urites_megerosites_fuggoben());
    assert_eq!(talca.darab(), 2);

    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::UritesMegszakitasa, &ctx),
        Some(TalcaParancs::UritesMegszakitva)
    );
    assert!(!talca.urites_megerosites_fuggoben());
    assert_eq!(talca.darab(), 2);

    assert!(matches!(
        talca.vegrehajt(TalcaMuvelet::Urites, &ctx),
        Some(TalcaParancs::UritesMegerositesKeres { .. })
    ));
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::UritesMegerosites, &ctx),
        Some(TalcaParancs::Kiuritve)
    );
    assert!(talca.ures());
    assert!(!talca.urites_megerosites_fuggoben());
    assert!(talca.megtartott_utak().is_empty());
    assert!(talca.felhasznalt_utak().is_empty());
    assert!(talca.talca_kijeloles().is_empty());
    // A horgony a PicasaPy `clearHeld`-hez hasonlóan megmarad (mérés: 31-33. sor).
    assert_eq!(talca.talca_horgony(), Some(0));

    // Az ürítés a küszöböt is nullázza, ezért az új elemnél (1 > 0) ismét kérdezni kell.
    talca.megtart(std::slice::from_ref(&a));
    assert!(talca.regi_elemek_uritesi_kerdes_kell());
}

/// Kétféle elem a tálcán: `a` megtartva, `b` a rácskijelölés tükre.
pub(super) fn tartott_es_tukrozott_talca() -> KepTalca {
    let mut talca = KepTalca::uj();
    talca.megtart(&[foto("a.jpg", false)]);
    talca.kijeloles_valtozik(&[foto("b.jpg", false)]);
    talca
}

/// A `tartott_es_tukrozott_talca` tartalmát megváltoztató lépések.
pub(super) fn valtoztato_lepesek() -> [Lepes; 7] {
    [
        ("új rácskijelölés", |t| {
            t.kijeloles_valtozik(&[foto("c.jpg", false)]);
        }),
        ("megtartás", |t| t.megtart(&[foto("b.jpg", false)])),
        ("minden megtartása", KepTalca::megtart_mindet),
        ("felhasználtság", |t| {
            t.felhasznalt_beallit(&[foto("a.jpg", false).ut], true);
        }),
        ("eltávolítás", |t| {
            t.kijeloles_eltavolitasa(&[foto("b.jpg", false)]);
        }),
        ("minden eltávolítása", |t| {
            t.kijeloles_eltavolitasa(&[foto("a.jpg", false), foto("b.jpg", false)]);
        }),
        ("törlés a képtárból", |t| {
            assert!(t.kep_torlese(&foto("a.jpg", false).ut));
        }),
    ]
}

#[test]
fn a_fuggo_urites_megerosites_a_talca_tartalmanak_valtozasakor_ervenyet_veszti() {
    let ctx = TalcaKontextus::default();
    for (nev, lepes) in valtoztato_lepesek() {
        let mut talca = tartott_es_tukrozott_talca();
        assert!(talca.vegrehajt(TalcaMuvelet::Urites, &ctx).is_some());
        assert!(talca.urites_megerosites_fuggoben(), "{nev}");

        lepes(&mut talca);
        assert!(!talca.urites_megerosites_fuggoben(), "{nev}");
        let valtozas_utan = talca.clone();
        assert_eq!(
            talca.vegrehajt(TalcaMuvelet::UritesMegerosites, &ctx),
            None,
            "{nev}"
        );
        assert_eq!(talca, valtozas_utan, "{nev}");
    }
}

/// A `tartott_es_tukrozott_talca` tartalmát nem érintő lépések.
pub(super) fn semleges_lepesek() -> [Lepes; 7] {
    [
        ("azonos rácskijelölés", |t| {
            t.kijeloles_valtozik(&[foto("b.jpg", false)]);
        }),
        ("már megtartott elem", |t| {
            t.megtart(&[foto("a.jpg", false)])
        }),
        ("tálcán kívüli felhasználtság", |t| {
            t.felhasznalt_beallit(&[foto("c.jpg", false).ut], true);
        }),
        ("tálcán kívüli eltávolítás", |t| {
            t.kijeloles_eltavolitasa(&[foto("c.jpg", false)]);
        }),
        ("tálcán kívüli törlés", |t| {
            assert!(!t.kep_torlese(&foto("c.jpg", false).ut));
        }),
        ("kattintás a tálcán", |t| {
            t.talca_kattintas(0, false, false)
        }),
        ("küszöb frissítése", KepTalca::megjegyzett_darab_frissit),
    ]
}

#[test]
fn a_fuggo_urites_megerosites_megmarad_ha_a_talca_tartalma_nem_valtozik() {
    let ctx = TalcaKontextus::default();
    for (nev, lepes) in semleges_lepesek() {
        let mut talca = tartott_es_tukrozott_talca();
        assert!(talca.vegrehajt(TalcaMuvelet::Urites, &ctx).is_some());

        lepes(&mut talca);
        assert!(talca.urites_megerosites_fuggoben(), "{nev}");
        assert_eq!(
            talca.vegrehajt(TalcaMuvelet::UritesMegerosites, &ctx),
            Some(TalcaParancs::Kiuritve),
            "{nev}"
        );
        assert!(talca.ures(), "{nev}");
    }
}

#[test]
fn egyetlen_megtartott_kep_torlese_utan_a_szellemelem_szamit_es_a_gombok_elnek() {
    let a = foto("a.jpg", false);
    let mut talca = KepTalca::uj();
    let ctx = TalcaKontextus::default();
    talca.megtart(std::slice::from_ref(&a));
    talca.talca_kattintas(0, false, false);

    assert!(talca.kep_torlese(&a.ut));
    assert!(!talca.kep_torlese(&a.ut));
    assert!(talca.elemek().is_empty());
    assert!(talca.utak().is_empty());
    assert!(!talca.tartalmazza(&a.ut));
    assert!(!talca.megtartott_e(&a.ut));
    assert_eq!(talca.darab(), 1);
    assert!(!talca.ures());
    assert!(talca.talca_kijeloles().is_empty());
    assert_eq!(talca.talca_horgony(), Some(0));
    let eng = talca.engedelyezes(&ctx);
    assert!(eng.urites_gomb);
    assert!(eng.albumhoz_gomb);
    assert!(eng.feltoltes_gomb);
    assert!(matches!(
        talca.vegrehajt(TalcaMuvelet::Urites, &ctx),
        Some(TalcaParancs::UritesMegerositesKeres { .. })
    ));
    // A PicasaPy `addHeldToAlbum` rekord nélkül nem tesz semmit, a feltöltés
    // `empty_tray`, az export `noimages` hibát ad (a mérő ezt futtatva ellenőrzi):
    // a modell üres célú parancs helyett a spec 5. őrfeltételének üzenetét adja.
    assert_eq!(
        talca.vegrehajt(
            TalcaMuvelet::AlbumhozAdas {
                album_kulcs: "a1".to_string(),
            },
            &ctx,
        ),
        None
    );
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::FeltoltesGoogleFotokba, &ctx),
        Some(ures_talca_hiba())
    );
    let kijelolessel = TalcaKontextus::konyvtar(vec![foto("c.jpg", false)]);
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::Exportalas, &kijelolessel),
        Some(ures_talca_hiba())
    );
}

#[test]
fn a_minden_megtartasa_a_szellemelemet_is_megtartja() {
    let a = foto("a.jpg", false);
    let mut talca = KepTalca::uj();
    talca.kijeloles_valtozik(std::slice::from_ref(&a));
    assert!(talca.kep_torlese(&a.ut));
    talca.megtart_mindet();
    talca.kijeloles_valtozik(&[]);
    assert_eq!(talca.darab(), 1);
}

#[test]
fn tartomanyon_kivuli_talca_kijelolesnel_az_eltavolitas_nem_nyul_a_racshoz() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    talca.megtart(&[a.clone(), b.clone()]);
    talca.talca_kattintas(1, false, false);
    talca.urites();
    talca.megtart(std::slice::from_ref(&a));
    assert!(talca.talca_kijeloles().is_empty());

    assert!(talca
        .kijeloles_eltavolitasa(std::slice::from_ref(&a))
        .is_empty());
    assert!(talca.tartalmazza(&a.ut));

    // Az új elemen a régi index újra látszik, és az eltávolítás arra hat.
    talca.megtart(std::slice::from_ref(&b));
    assert_eq!(talca.talca_kijeloles(), &[1]);
    assert_eq!(
        talca.kijeloles_eltavolitasa(std::slice::from_ref(&a)),
        vec![b.ut]
    );
    assert_eq!(talca.talca_horgony(), None);

    // A tálca kijelölése ekkor törlődött, ezért már a rács ága fut.
    assert_eq!(
        talca.kijeloles_eltavolitasa(std::slice::from_ref(&a)),
        vec![a.ut]
    );
}

#[test]
fn a_kijeloles_valtas_elsopri_a_nem_megtartott_elemeket_de_megorzi_a_hold_es_used_elemeket() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let c = foto("c.jpg", false);
    let mut talca = KepTalca::uj();
    talca.kijeloles_valtozik(&[a.clone(), b.clone()]);
    talca.megtart(std::slice::from_ref(&a));
    talca.felhasznalt_beallit(std::slice::from_ref(&b.ut), true);
    talca.kijeloles_valtozik(std::slice::from_ref(&c));

    assert_eq!(talca.utak(), vec![a.ut, b.ut, c.ut]);
    assert!(talca.megtartott_e(&talca.elemek()[0].ut));
    assert!(talca.elemek()[1].felhasznalt);
    assert!(!talca.elemek()[2].megtartott);
}

#[test]
fn a_dupla_hold_megorzi_a_beszurasi_sorrendet() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    talca.megtart(&[a.clone(), b.clone()]);
    talca.megtart(&[b.clone(), a.clone()]);
    assert_eq!(talca.utak(), vec![a.ut.clone(), b.ut.clone()]);

    talca.kijeloles_valtozik(&[b.clone(), a.clone()]);
    assert_eq!(talca.utak(), vec![a.ut, b.ut]);
}

#[test]
fn a_torolt_kijelolt_es_horgony_elemnel_az_index_marad() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let c = foto("c.jpg", false);
    let mut talca = KepTalca::uj();
    talca.megtart(&[a.clone(), b.clone()]);
    talca.kijeloles_valtozik(std::slice::from_ref(&c));
    talca.talca_kattintas(0, false, false);
    talca.talca_kattintas(2, true, false);
    assert_eq!(talca.talca_horgony(), Some(2));

    assert!(talca.kep_torlese(&a.ut));
    assert_eq!(talca.utak(), vec![b.ut, c.ut]);
    assert_eq!(talca.darab(), 3);
    // A 0. index a helyére csúszott szomszédot jelöli, a 2. a látszó soron kívül van.
    assert_eq!(talca.talca_kijeloles(), &[0]);
    assert_eq!(talca.talca_horgony(), Some(2));
}

#[test]
fn a_regi_elemek_uritese_csendes_frissitessel_koveti_a_spec_13_at() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let c = foto("c.jpg", false);
    let mut talca = KepTalca::uj();
    assert!(!talca.regi_elemek_uritese_ellenorzes());

    talca.megtart(&[a.clone(), b.clone()]);
    assert!(talca.regi_elemek_uritese_ellenorzes());
    assert!(!talca.regi_elemek_uritese_ellenorzes());

    // A képtárból törölt kép szellemelemként tovább számít.
    assert!(talca.kep_torlese(&b.ut));
    assert_eq!(talca.fel_nem_hasznalt_db(), 2);
    assert_eq!(talca.fel_nem_hasznalt_utak(), vec![a.ut.clone()]);
    assert!(!talca.regi_elemek_uritese_ellenorzes());

    // Csökkenéskor nem kérdez, és a küszöb csendben lejjebb frissül (2 -> 1).
    talca.kijeloles_eltavolitasa(std::slice::from_ref(&a));
    assert!(!talca.regi_elemek_uritese_ellenorzes());

    // Az új, alacsonyabb küszöbtől (1 -> 2) növekedéskor ismét kérdez.
    talca.kijeloles_valtozik(std::slice::from_ref(&c));
    assert!(talca.regi_elemek_uritese_ellenorzes());
}

#[test]
fn nezo_modban_a_helyi_menu_megtart_a_gomb_es_a_ctrl_h_tiltott() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    let mut ctx = TalcaKontextus::nezo(a, false);
    ctx.racs_kijeloles = vec![b.clone()];
    let eng = talca.engedelyezes(&ctx);

    assert!(!eng.megtartas_gomb);
    assert!(!eng.megtartas_gyorsbillentyu);
    assert!(eng.menu_kijeloles_megtartasa);

    assert_eq!(talca.vegrehajt(TalcaMuvelet::Megtartas, &ctx), None);
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::MegtartasGyorsbillentyu, &ctx),
        None
    );
    assert!(!talca.megtartott_e(&b.ut));

    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::MenuKijelolesMegtartasa, &ctx),
        Some(TalcaParancs::Megtartva {
            utak: vec![b.ut.clone()],
        })
    );
    assert!(talca.megtartott_e(&b.ut));
}

#[test]
fn szovegmezo_fokusz_es_feltoltes_alatt_tiltott_a_megfelelo_vezerlo() {
    let a = foto("a.jpg", false);
    let mut talca = KepTalca::uj();
    let mut ctx = TalcaKontextus::konyvtar(vec![a.clone()]);
    talca.kijeloles_valtozik(&ctx.racs_kijeloles);
    ctx.szovegmezo_fokusz = true;
    ctx.feltoltes_folyamatban = true;

    let eng = talca.engedelyezes(&ctx);
    assert!(eng.megtartas_gomb);
    assert!(!eng.megtartas_gyorsbillentyu);
    assert!(eng.menu_kijeloles_megtartasa);
    assert!(!eng.feltoltes_gomb);

    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::MegtartasGyorsbillentyu, &ctx),
        None
    );
    assert_eq!(
        talca.vegrehajt(TalcaMuvelet::FeltoltesGoogleFotokba, &ctx),
        None
    );
    assert_eq!(
        talca.vegrehajt(
            TalcaMuvelet::AlbumhozAdas {
                album_kulcs: "   ".to_string(),
            },
            &ctx,
        ),
        None
    );
    assert_eq!(
        talca.vegrehajt(
            TalcaMuvelet::AlbumhozAdas {
                album_kulcs: "album-1".to_string(),
            },
            &ctx,
        ),
        Some(TalcaParancs::AlbumhozAdas {
            album_kulcs: "album-1".to_string(),
            utak: vec![a.ut],
        })
    );
}

#[test]
fn a_talca_kijeloles_racsvaltozaskor_index_alapu_marad_shift_hosszal_egyutt() {
    let a = foto("a.jpg", false);
    let b = foto("b.jpg", false);
    let mut talca = KepTalca::uj();
    talca.kijeloles_valtozik(std::slice::from_ref(&a));
    talca.megtart(std::slice::from_ref(&b));
    // [a:S, b:H] -> b kijelölése az 1. indexen
    talca.talca_kattintas(1, false, false);
    assert_eq!(talca.talca_kijeloles(), &[1]);
    assert_eq!(talca.talca_horgony(), Some(1));

    // A rács üresre vált -> [b:H], a nyers index és a horgony marad (1), a látszó nézet []
    talca.kijeloles_valtozik(&[]);
    assert_eq!(talca.utak(), vec![b.ut.clone()]);
    assert!(talca.talca_kijeloles().is_empty());
    assert_eq!(talca.talca_horgony(), Some(1));

    // A rács visszabővül -> [b:H, a:S], az 1. index újra látszik, a Shift+0 tartománya [0, 1]
    talca.kijeloles_valtozik(std::slice::from_ref(&a));
    assert_eq!(talca.talca_kijeloles(), &[1]);
    talca.talca_kattintas(0, false, true);
    assert_eq!(talca.talca_kijeloles(), &[0, 1]);
}

#[test]
fn az_elmozgatott_kep_az_uj_utvonalan_marad_a_talcan() {
    let mut talca = KepTalca::uj();
    let (a, b) = (foto("a.jpg", false), foto("b.jpg", false));
    talca.megtart(&[a.clone(), b.clone()]);
    talca.talca_kattintas(1, false, false);
    talca.utakat_atir(&[(b.ut.clone(), "uj/b.jpg".into())]);
    assert_eq!(talca.utak(), [a.ut, PathBuf::from("uj/b.jpg")]);
    assert_eq!(talca.talca_kijeloles(), [1]);
    assert!(talca.megtartott_e(Path::new("uj/b.jpg")));
}
