//! A gyűjtemény-jelszó modelljének spec szerinti és biztonsági tesztjei (#329).
//!
//! A mérce a `docs/specs/picasa-mappakezelo.md` #5700 táblája; a PicasaPy-n mért viselkedést a
//! `gyujtemeny_jelszo_meres_tesztek.rs` játssza vissza.

use std::sync::OnceLock;

use super::*;

const SO: So = [7; SO_HOSSZ];
const MASIK_SO: So = [9; SO_HOSSZ];
const JELSZO: &str = "Titkos-Jelszo-329";
/// A közeli tévesztések, amelyek egyike sem nyithat.
const ROSSZAK: [&str; 6] = [
    "titkos-jelszo-329",
    "Titkos-Jelszo-329 ",
    " Titkos-Jelszo-329",
    "Titkos-Jelszo-32",
    "Titkos-Jelszo-3299",
    "x",
];

fn gyujtemeny() -> Cel {
    Cel::Gyujtemeny("Család".to_string())
}

fn picasa() -> Lenyomat {
    Lenyomat::picasa(&Jelszo::uj(JELSZO))
}

/// Az erősebb lenyomat lassú, ezért a tesztek egyszer számolják ki.
fn erosebb() -> Lenyomat {
    static LENYOMAT: OnceLock<Lenyomat> = OnceLock::new();
    LENYOMAT
        .get_or_init(|| Lenyomat::erosebb(&Jelszo::uj(JELSZO), &SO))
        .clone()
}

fn allapot(cel: Cel, lenyomat: Lenyomat, feloldva: bool) -> GyujtemenyAllapot {
    GyujtemenyAllapot {
        cel,
        lenyomat,
        feloldva,
    }
}

fn megnyitva(cel: Cel, lenyomat: Lenyomat, feloldva: bool) -> JelszoParbeszed {
    JelszoParbeszed::megnyit(allapot(cel, lenyomat, feloldva))
}

fn nyitva(valasz: Valasz) -> Result<JelszoParbeszed, String> {
    match valasz {
        Valasz::Nyitva(parbeszed) => Ok(parbeszed),
        Valasz::Lezarva(lezaras) => Err(format!("a párbeszéd bezárult: {lezaras:?}")),
    }
}

fn lezarva(valasz: Valasz) -> Result<Lezaras, String> {
    match valasz {
        Valasz::Lezarva(lezaras) => Ok(lezaras),
        Valasz::Nyitva(parbeszed) => Err(format!("a párbeszéd nyitva maradt: {parbeszed:?}")),
    }
}

/// Új jelszó beírva mindkét mezőbe.
fn uj_jelszoval(parbeszed: &JelszoParbeszed, jelszo: &str) -> JelszoParbeszed {
    parbeszed
        .with_mezo(Mezo::Uj, jelszo)
        .with_mezo(Mezo::Ellenorzes, jelszo)
}

/// Zárolt jelszavas gyűjtemény cseremódja a helyes jelenlegi jelszó után.
fn csere(cel: Cel, lenyomat: Lenyomat) -> JelszoParbeszed {
    megnyitva(cel, lenyomat, false)
        .with_mezo(Mezo::Jelenlegi, JELSZO)
        .csere_kerese()
}

#[test]
fn megnyitaskor_a_tarolt_allapot_dont_a_modrol() {
    let ures = megnyitva(gyujtemeny(), Lenyomat::default(), false);
    assert_eq!(ures.uzemmod(), Mod::Beallitas);
    assert_eq!(ures.cim(), CIM);
    assert_eq!(ures.kerdes(), KERDES_HASZNALAT);
    assert_eq!(ures.bekuldes_gomb(), GOMB_MEGADAS);
    assert!(!ures.kezelo_gombok_lathatok());
    for feloldva in [false, true] {
        let van = megnyitva(gyujtemeny(), picasa(), feloldva);
        assert_eq!(van.uzemmod(), Mod::Kezeles);
        assert_eq!(van.kerdes(), KERDES_MEGNYITAS);
        assert_eq!(van.bekuldes_gomb(), GOMB_MEGNYITAS);
        assert!(van.kezelo_gombok_lathatok());
    }
}

#[test]
fn rossz_jelszo_sehol_nem_fogadhato_el() -> Result<(), String> {
    // az erősebb alaknál az ellenőrzés lassú: ott elég a két legközelebbi tévesztés
    for (tarolt, rosszak) in [(picasa(), &ROSSZAK[..]), (erosebb(), &ROSSZAK[..2])] {
        for rossz in rosszak {
            let kezeles = megnyitva(Cel::RejtettMappak, tarolt.clone(), false)
                .with_mezo(Mezo::Jelenlegi, rossz);
            let megnyitas = nyitva(kezeles.bekuldes(&SO))?;
            assert_eq!(megnyitas.uzemmod(), Mod::Kezeles, "{rossz}");
            assert!(megnyitas.allapot().jelszo_kell());
            assert_eq!(kezeles.csere_kerese().uzemmod(), Mod::Kezeles, "{rossz}");
            assert_eq!(nyitva(kezeles.eltavolitas())?.uzemmod(), Mod::Kezeles);
        }
    }
    Ok(())
}

#[test]
fn a_cseremodban_atirt_rossz_jelenlegi_jelszo_nem_cserel_es_nem_torol() -> Result<(), String> {
    for uj in ["masik", ""] {
        let parbeszed =
            uj_jelszoval(&csere(gyujtemeny(), picasa()), uj).with_mezo(Mezo::Jelenlegi, "hibas");
        let utana = nyitva(parbeszed.bekuldes(&SO))?;
        assert_eq!(utana.uzemmod(), Mod::Csere, "{uj:?}");
        assert_eq!(utana.mezo(Mezo::Jelenlegi), "");
        assert_eq!(utana.mezo(Mezo::Uj), uj);
        assert_eq!(utana.allapot().lenyomat, picasa());
    }
    Ok(())
}

#[test]
fn a_helyes_jelszo_felold_es_a_rejtetteket_be_is_kapcsolja() -> Result<(), String> {
    for (cel, tarolt, kapcsolo) in [
        (gyujtemeny(), picasa(), None),
        (Cel::RejtettMappak, picasa(), Some(true)),
        (Cel::RejtettMappak, erosebb(), Some(true)),
    ] {
        let parbeszed = megnyitva(cel, tarolt, false).with_mezo(Mezo::Jelenlegi, JELSZO);
        let lezaras = lezarva(parbeszed.bekuldes(&SO))?;
        assert_eq!(
            lezaras,
            Lezaras {
                tarolas: Tarolas::Valtozatlan,
                feloldva: true,
                rejtett_kapcsolo: kapcsolo,
                uzenet: None,
            }
        );
    }
    Ok(())
}

#[test]
fn uj_jelszo_utan_a_gyujtemeny_zarva_csere_utan_feloldva_marad() -> Result<(), String> {
    let beallitas = megnyitva(gyujtemeny(), Lenyomat::default(), false);
    let uj = lezarva(uj_jelszoval(&beallitas, JELSZO).bekuldes(&SO))?;
    assert_eq!(uj.tarolas, Tarolas::Beir(picasa()));
    assert!(!uj.feloldva);
    assert!(beallitas.allapot().alkalmaz(&uj).jelszo_kell());

    let cserelt = lezarva(uj_jelszoval(&csere(gyujtemeny(), picasa()), "masik").bekuldes(&SO))?;
    assert_eq!(
        cserelt.tarolas,
        Tarolas::Beir(Lenyomat::picasa(&Jelszo::uj("masik")))
    );
    assert!(cserelt.feloldva);

    let rejtett = lezarva(uj_jelszoval(&csere(Cel::RejtettMappak, picasa()), "m").bekuldes(&SO))?;
    assert!(!rejtett.feloldva);
    assert_eq!(rejtett.rejtett_kapcsolo, Some(false));
    Ok(())
}

#[test]
fn az_ures_uj_jelszo_zarolt_gyujtemenynel_a_jelenlegi_utan_torol() -> Result<(), String> {
    for (cel, feloldva_utana, kapcsolo) in [
        (gyujtemeny(), true, None),
        (Cel::RejtettMappak, false, Some(false)),
    ] {
        let parbeszed = csere(cel, picasa());
        assert!(parbeszed.bekuldheto());
        let lezaras = lezarva(parbeszed.bekuldes(&SO))?;
        assert_eq!(
            lezaras,
            Lezaras {
                tarolas: Tarolas::Torol,
                feloldva: feloldva_utana,
                rejtett_kapcsolo: kapcsolo,
                uzenet: Some(NINCS_JELSZO),
            }
        );
        assert!(!parbeszed.allapot().alkalmaz(&lezaras).van_jelszo());
    }
    Ok(())
}

#[test]
fn az_ures_uj_jelszo_jelszo_nelkul_csak_az_uzenetet_adja() -> Result<(), String> {
    let parbeszed = megnyitva(Cel::RejtettMappak, Lenyomat::default(), false);
    let lezaras = lezarva(parbeszed.bekuldes(&SO))?;
    assert_eq!(lezaras.tarolas, Tarolas::Valtozatlan);
    assert_eq!(lezaras.rejtett_kapcsolo, None);
    assert_eq!(lezaras.uzenet, Some(NINCS_JELSZO));
    assert_eq!(NINCS_JELSZO.angol, "There is no password now.");
    assert_eq!(NINCS_JELSZO.magyar, "Jelenleg nincs jelszó.");
    Ok(())
}

#[test]
fn csak_az_egyik_ures_uj_mezo_nem_torol() -> Result<(), String> {
    for mezo in [Mezo::Uj, Mezo::Ellenorzes] {
        let parbeszed = csere(gyujtemeny(), picasa()).with_mezo(mezo, "fel");
        assert!(!parbeszed.bekuldheto(), "{mezo:?}");
        assert_eq!(parbeszed.eltero_jelzes(), None);
        assert_eq!(nyitva(parbeszed.bekuldes(&SO))?, parbeszed);
    }
    Ok(())
}

#[test]
fn az_elteres_jelzese_es_a_tiltott_bekuldes() -> Result<(), String> {
    let beallitas = megnyitva(gyujtemeny(), Lenyomat::default(), false);
    let elter = beallitas
        .with_mezo(Mezo::Uj, "egy")
        .with_mezo(Mezo::Ellenorzes, "ketto");
    assert_eq!(elter.eltero_jelzes(), Some(NEM_EGYEZNEK));
    assert!(!elter.bekuldheto());
    assert_eq!(nyitva(elter.bekuldes(&SO))?, elter);
    assert_eq!(uj_jelszoval(&beallitas, "egy").eltero_jelzes(), None);
    Ok(())
}

#[test]
fn feloldott_gyujtemenynel_a_csere_es_a_torles_nem_keri_a_jelszot() -> Result<(), String> {
    let kezeles = megnyitva(gyujtemeny(), picasa(), true);
    let csere = kezeles.csere_kerese();
    assert_eq!(csere.uzemmod(), Mod::Csere);
    assert!(!csere.mezo_lathato(Mezo::Jelenlegi));
    assert_eq!(
        lezarva(csere.bekuldes(&SO))?.tarolas,
        Tarolas::Torol,
        "üres új jelszó"
    );
    assert_eq!(
        lezarva(uj_jelszoval(&csere, "masik").bekuldes(&SO))?.tarolas,
        Tarolas::Beir(Lenyomat::picasa(&Jelszo::uj("masik")))
    );
    let torles = lezarva(kezeles.eltavolitas())?;
    assert_eq!(torles.tarolas, Tarolas::Torol);
    assert_eq!(torles.uzenet, None);
    Ok(())
}

#[test]
fn a_jelenlegi_jelszo_mezoje_zarolt_cserenel_latszik() {
    let parbeszed = csere(gyujtemeny(), picasa());
    assert_eq!(parbeszed.uzemmod(), Mod::Csere);
    assert!(parbeszed.mezo_lathato(Mezo::Jelenlegi));
    assert_eq!(parbeszed.mezo(Mezo::Jelenlegi), JELSZO);
}

#[test]
fn a_rejtett_mezo_nem_irhato() {
    let beallitas = megnyitva(gyujtemeny(), Lenyomat::default(), false);
    assert_eq!(beallitas.with_mezo(Mezo::Jelenlegi, "x"), beallitas);
    let kezeles = megnyitva(gyujtemeny(), picasa(), false);
    assert_eq!(kezeles.with_mezo(Mezo::Uj, "x"), kezeles);
    assert_eq!(kezeles.with_mezo(Mezo::Ellenorzes, "x"), kezeles);
}

#[test]
fn a_kezelogombok_mas_modban_nem_hatnak() -> Result<(), String> {
    let beallitas = megnyitva(gyujtemeny(), Lenyomat::default(), false);
    assert_eq!(beallitas.csere_kerese(), beallitas);
    assert_eq!(nyitva(beallitas.eltavolitas())?, beallitas);
    let csere = csere(gyujtemeny(), picasa());
    assert_eq!(csere.csere_kerese(), csere);
    assert_eq!(nyitva(csere.eltavolitas())?, csere);
    Ok(())
}

#[test]
fn az_erosebb_vedelem_a_rejtett_mappaknal_sozott_lenyomatot_ad() -> Result<(), String> {
    for parbeszed in [
        megnyitva(Cel::RejtettMappak, Lenyomat::default(), false),
        csere(Cel::RejtettMappak, picasa()),
    ] {
        assert!(parbeszed.erosebb_lathato());
        assert!(!parbeszed.erosebb(), "alapból Picasa-kompatibilis");
        let kert = uj_jelszoval(&parbeszed, "uj").with_erosebb(true);
        assert!(kert.erosebb());
        let Tarolas::Beir(lenyomat) = lezarva(kert.bekuldes(&SO))?.tarolas else {
            return Err("nincs tárolandó lenyomat".to_string());
        };
        assert!(lenyomat.erosebb_alaku(), "{}", lenyomat.szoveg());
        assert!(!lenyomat.picasa_alaku());
        assert!(lenyomat.szoveg().starts_with(MODERN_ELOTAG));
        assert!(lenyomat.szoveg().contains(&format!("${MODERN_KOROK}$")));
        assert_eq!(lenyomat, Lenyomat::erosebb(&Jelszo::uj("uj"), &SO));
        assert!(lenyomat.egyezik(&Jelszo::uj("uj")));
        assert!(!lenyomat.egyezik(&Jelszo::uj("Uj")));
    }
    Ok(())
}

#[test]
fn az_erosebb_vedelem_kapcsoloja_nelkul_a_picasa_alak_keszul() -> Result<(), String> {
    let parbeszed = megnyitva(Cel::RejtettMappak, Lenyomat::default(), false);
    let ki = uj_jelszoval(&parbeszed, JELSZO)
        .with_erosebb(true)
        .with_erosebb(false);
    assert_eq!(lezarva(ki.bekuldes(&SO))?.tarolas, Tarolas::Beir(picasa()));
    assert_eq!(
        KAPCSOLO_EROSEBB.angol,
        "Stronger protection (Picasa cannot open it)"
    );
    Ok(())
}

#[test]
fn felhasznaloi_gyujtemenyen_nincs_erosebb_vedelem() -> Result<(), String> {
    let parbeszed = megnyitva(gyujtemeny(), Lenyomat::default(), false);
    assert!(!parbeszed.erosebb_lathato());
    let kert = uj_jelszoval(&parbeszed, JELSZO).with_erosebb(true);
    assert!(!kert.erosebb());
    assert_eq!(
        lezarva(kert.bekuldes(&SO))?.tarolas,
        Tarolas::Beir(picasa())
    );
    assert!(!megnyitva(Cel::RejtettMappak, picasa(), false).erosebb_lathato());
    Ok(())
}

#[test]
fn a_so_a_lenyomatba_kerul() {
    let jelszo = Jelszo::uj(JELSZO);
    let masik = Lenyomat::erosebb(&jelszo, &MASIK_SO);
    assert_ne!(erosebb(), masik);
    assert!(masik.egyezik(&jelszo));
}

#[test]
fn a_program_jelszot_csak_zarolt_jelszavas_gyujtemenynel_ker() {
    for (lenyomat, feloldva, kell) in [
        (Lenyomat::default(), false, false),
        (Lenyomat::default(), true, false),
        (picasa(), false, true),
        (picasa(), true, false),
        (Lenyomat::tarolt("serult"), false, true),
    ] {
        let allapot = allapot(gyujtemeny(), lenyomat, feloldva);
        assert_eq!(allapot.jelszo_kell(), kell);
        let kapu = JelszoParbeszed::kapu(allapot);
        assert_eq!(kapu.map(|p| p.uzemmod()), kell.then_some(Mod::Kezeles));
    }
}

#[test]
fn a_megse_semmit_nem_valtoztat() {
    for feloldva in [false, true] {
        let parbeszed = csere(Cel::RejtettMappak, picasa()).with_erosebb(true);
        let parbeszed = if feloldva {
            megnyitva(Cel::RejtettMappak, picasa(), true).csere_kerese()
        } else {
            parbeszed
        };
        let lezaras = uj_jelszoval(&parbeszed, "uj").megse();
        assert_eq!(
            lezaras,
            Lezaras {
                tarolas: Tarolas::Valtozatlan,
                feloldva,
                rejtett_kapcsolo: None,
                uzenet: None,
            }
        );
        assert_eq!(&parbeszed.allapot().alkalmaz(&lezaras), parbeszed.allapot());
    }
}

#[test]
fn a_rejtett_mappaknal_minden_modban_latszik_hogy_a_fajlok_a_lemezen_maradnak() {
    for parbeszed in [
        megnyitva(Cel::RejtettMappak, Lenyomat::default(), false),
        megnyitva(Cel::RejtettMappak, picasa(), false),
        csere(Cel::RejtettMappak, picasa()),
    ] {
        assert_eq!(parbeszed.figyelmeztetes(), Some(HATOKOR_FIGYELMEZTETES));
    }
    assert_eq!(
        megnyitva(gyujtemeny(), picasa(), false).figyelmeztetes(),
        None
    );
}

#[test]
fn a_jelszo_az_elso_nul_jelig_tart() {
    assert_eq!(Jelszo::uj("ab\0cd"), Jelszo::uj("ab"));
    assert!(Jelszo::uj("\0cd").ures());
    assert!(picasa().egyezik(&Jelszo::uj(&format!("{JELSZO}\0szemet"))));
}

#[test]
fn az_ures_es_az_ismeretlen_tarolt_ertek_semmit_nem_fogad_el() {
    for tarolt in ["", "serult", MODERN_ELOTAG] {
        for jelszo in ["", "serult", JELSZO] {
            assert!(!Lenyomat::tarolt(tarolt).egyezik(&Jelszo::uj(jelszo)));
        }
    }
}

#[test]
fn a_tarolando_ertek_soha_nem_a_nyilt_jelszo() {
    for lenyomat in [picasa(), erosebb()] {
        assert!(!lenyomat.szoveg().contains(JELSZO));
        assert!(!lenyomat.ures());
    }
}

#[test]
fn a_jelszo_es_a_lenyomat_nem_szivarog_a_hibakeresesi_kiiratasba() -> Result<(), String> {
    let csere = uj_jelszoval(&csere(Cel::RejtettMappak, erosebb()), "Masik-Titok");
    let lezaras = lezarva(uj_jelszoval(&csere, "Masik-Titok").bekuldes(&SO))?;
    let beirt = Lenyomat::picasa(&Jelszo::uj("Masik-Titok"));
    let kiiras = format!(
        "{:?} {:#?} {:?} {:?} {:?} {:?}",
        csere,
        Valasz::Nyitva(csere.clone()),
        lezaras,
        Jelszo::uj(JELSZO),
        erosebb(),
        Tarolas::Beir(beirt.clone()),
    );
    for titok in [
        JELSZO,
        "Masik-Titok",
        erosebb().szoveg(),
        beirt.szoveg(),
        "AAEC",
    ] {
        assert!(!kiiras.contains(titok), "kiszivárgott: {titok}");
    }
    assert!(kiiras.contains("***"));
    Ok(())
}

/// A fájlok kivonatát a duplikátumkereső kéri, de a lemezt ő olvassa: a modell darabokban
/// kapja a bájtokat, és a darabolás nem változtat az eredményen. A minták a FIPS 180-4 üres és
/// `abc` üzenete, a hosszú a Python `hashlib.sha256` értéke.
#[test]
fn a_sha256_folyam_a_darabolastol_fuggetlen() {
    assert_eq!(
        Sha256Folyam::uj().hexa(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        Sha256Folyam::uj().bovitve(b"abc").hexa(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let adat: Vec<u8> = (0..20_000_u32)
        .map(|i| u8::try_from(i % 251).unwrap_or_default())
        .collect();
    let egyben = Sha256Folyam::uj().bovitve(&adat).hexa();
    assert_eq!(
        egyben,
        "93a6015a3874a774dd59fdd5db19414b301525381eb5ddcc265cdcc68bb9d350"
    );
    for darab in [1, 7, 63, 64, 65, 8192] {
        let folyam = adat
            .chunks(darab)
            .fold(Sha256Folyam::uj(), Sha256Folyam::bovitve);
        assert_eq!(folyam.hexa(), egyben, "{darab} bájtos darabokkal");
    }
}

/// A modell forrásfájljai; új almodul ide is felkerül (a teszt ellenőrzi).
const MODELL_FORRASOK: [(&str, &str); 6] = [
    ("gyujtemeny_jelszo.rs", include_str!("gyujtemeny_jelszo.rs")),
    (
        "gyujtemeny_jelszo_ajanlat.rs",
        include_str!("gyujtemeny_jelszo_ajanlat.rs"),
    ),
    (
        "gyujtemeny_jelszo_hash.rs",
        include_str!("gyujtemeny_jelszo_hash.rs"),
    ),
    (
        "gyujtemeny_jelszo_lenyomat.rs",
        include_str!("gyujtemeny_jelszo_lenyomat.rs"),
    ),
    (
        "gyujtemeny_jelszo_parbeszed.rs",
        include_str!("gyujtemeny_jelszo_parbeszed.rs"),
    ),
    (
        "gyujtemeny_jelszo_szovegek.rs",
        include_str!("gyujtemeny_jelszo_szovegek.rs"),
    ),
];

#[test]
fn a_modell_nem_ir_lemezre_es_nem_naploz() {
    for (nev, forras) in MODELL_FORRASOK {
        // a szabványkönyvtárból csak a formázás-jellemző kell: fájl, folyamat, hálózat nem
        for (hely, _) in forras.match_indices("std::") {
            let folytatas = &forras[hely + "std::".len()..];
            assert!(
                folytatas.starts_with("fmt"),
                "{nev}: tiltott szabványkönyvtári elérés: {:?}",
                folytatas.lines().next()
            );
        }
        // sem kiíratás, sem a program naplója, sem más csomag mellékútja
        for tiltott in [
            "print!",
            "println!",
            "dbg!",
            "write!",
            "writeln!",
            "naplo",
            "log::",
            "tracing",
            "pr_",
            "crate::",
            "extern crate",
            "include!",
            "slint",
        ] {
            assert!(!forras.contains(tiltott), "{nev}: {tiltott}");
        }
    }
}

#[test]
fn a_vizsgalat_minden_almodult_lefed() {
    let almodulok: Vec<&str> = MODELL_FORRASOK
        .iter()
        .flat_map(|(_, forras)| forras.split("#[path = \"").skip(1))
        .filter_map(|resz| resz.split('"').next())
        .filter(|nev| !nev.ends_with("tesztek.rs"))
        .collect();
    assert_eq!(almodulok.len(), MODELL_FORRASOK.len() - 1);
    for almodul in almodulok {
        assert!(
            MODELL_FORRASOK.iter().any(|(nev, _)| *nev == almodul),
            "{almodul} kimaradt a vizsgálatból"
        );
    }
}
