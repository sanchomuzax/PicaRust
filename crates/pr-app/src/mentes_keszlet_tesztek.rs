//! A mentés-készlet modelljének spec szerinti tesztjei és a lemezmentesség vizsgálata (#310).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::{
    alap_celmappa, alap_celmappa_neve, alap_keszletnev, megnyitas, modositas_hiba, Keszlet,
    KeszletUrlap, Lemezfajta, Megnyitas, MentesHiba, MentesSav, Mentestipus, Nyelv, TartalomMod,
    Valasz, VisszaallitoParbeszed,
};

fn minta(azonosito: i64, nev: &str, tipus: Mentestipus, cel: &str) -> Keszlet {
    Keszlet {
        azonosito,
        nev: nev.to_owned(),
        cel: cel.to_owned(),
        tartalom: TartalomMod::MindenFajl,
        tipus,
    }
}

#[test]
fn a_harom_tartalom_mod_type_erteke_a_spec_2_1_szerint() {
    let mert: Vec<(u8, &str, &str)> = TartalomMod::MIND
        .iter()
        .map(|mod_| (mod_.kod(), mod_.type_ertek(), mod_.szuro_kulcs()))
        .collect();
    assert_eq!(
        mert,
        [
            (0, "bkallfiles", "minden"),
            (1, "bkonlypics", "kepek"),
            (2, "bkonlyexif", "fenykepezogep"),
        ]
    );
    for mod_ in TartalomMod::MIND {
        assert_eq!(TartalomMod::type_ertekbol(mod_.type_ertek()), Some(mod_));
        assert_eq!(TartalomMod::szuro_kulcsbol(mod_.szuro_kulcs()), Some(mod_));
    }
    assert_eq!(TartalomMod::type_ertekbol("minden"), None);
    assert_eq!(TartalomMod::szuro_kulcsbol("bkallfiles"), None);
}

#[test]
fn a_filter_es_a_type_a_szurotol_a_diskroot_a_mentes_modjatol_fugg() -> Result<(), String> {
    let tipusok = [Mentestipus::CdDvd, Mentestipus::Lemez];
    let mut kapott = Vec::new();
    for tipus in tipusok {
        for mod_ in TartalomMod::MIND {
            let urlap = KeszletUrlap::uj(Nyelv::Magyar, "/k")
                .with_nev("n")
                .with_tipus(tipus)
                .with_cel("/mnt/kulso")
                .with_tartalom(mod_);
            let terv = urlap.mentes(&[]).map_err(|hiba| format!("{hiba:?}"))?;
            kapott.push((
                tipus.kulcs(),
                terv.filter(),
                terv.type_ertek(),
                terv.diskroot().map(str::to_owned),
                posix(&terv.cel),
            ));
        }
    }
    let iso = "/k/Picasa biztonsági másolat/ISO-k".to_owned();
    let lemez = "/mnt/kulso".to_owned();
    let vart: Vec<_> = [
        ("cddvd", "minden", "bkallfiles", None, &iso),
        ("cddvd", "kepek", "bkonlypics", None, &iso),
        ("cddvd", "fenykepezogep", "bkonlyexif", None, &iso),
        ("lemez", "minden", "bkallfiles", Some(&lemez), &lemez),
        ("lemez", "kepek", "bkonlypics", Some(&lemez), &lemez),
        ("lemez", "fenykepezogep", "bkonlyexif", Some(&lemez), &lemez),
    ]
    .into_iter()
    .map(|(t, f, e, d, c)| (t, f, e, d.cloned(), c.clone()))
    .collect();
    assert_eq!(kapott, vart);
    Ok(())
}

#[test]
fn nev_nelkul_nem_mentheto_es_a_mentes_nem_ad_tervet() {
    let urlap = KeszletUrlap::uj(Nyelv::Angol, "/k");
    assert_eq!(urlap.nev(), "");
    assert!(!urlap.mentheto(&[]));
    assert_eq!(urlap.mentes(&[]), Err(MentesHiba::GombTiltott));
    assert_eq!(MentesHiba::GombTiltott.szoveg(), None);
    // lemez-lemez típusnál a név mellé hely is kell
    let lemezes = urlap.with_nev("n").with_tipus(Mentestipus::Lemez);
    assert!(!lemezes.mentheto(&[]));
    assert!(lemezes.with_cel("/m").mentheto(&[]));
}

#[test]
fn cd_dvd_tipusnal_a_hely_nem_irhato_szerkeszteskor_a_tipus_nem_valthato() {
    let uj = KeszletUrlap::uj(Nyelv::Angol, "/k");
    assert_eq!(uj.with_cel("/mashol"), uj);
    let regi = minta(7, "r", Mentestipus::Lemez, "/m");
    let szerkesztett = KeszletUrlap::szerkeszt(&regi, Nyelv::Angol, "/k");
    assert_eq!(szerkesztett.with_tipus(Mentestipus::CdDvd), szerkesztett);
}

#[test]
fn az_alapertelmezett_celmappa_neve_forditott_a_spec_4_szerint() {
    assert_eq!(alap_celmappa_neve(Nyelv::Angol), "\\Picasa Backup\\");
    assert_eq!(
        alap_celmappa_neve(Nyelv::Magyar),
        "\\Picasa biztonsági másolat\\"
    );
    // a fordított mappanév a gyökér alá kerül, a futó rendszer elválasztójával
    assert_eq!(
        posix(&alap_celmappa("/mnt/usb", Nyelv::Angol)),
        "/mnt/usb/Picasa Backup"
    );
    assert_eq!(
        posix(&alap_celmappa("/mnt/usb/", Nyelv::Magyar)),
        "/mnt/usb/Picasa biztonsági másolat"
    );
}

#[test]
fn ures_listanal_a_spec_9_1_alapnevu_keszlet_jon_letre() -> Result<(), String> {
    assert_eq!(alap_keszletnev(Nyelv::Angol), "My Backup Set");
    assert_eq!(alap_keszletnev(Nyelv::Magyar), "Saját mentési készlet");
    let Megnyitas::AlapKeszlet(terv) = megnyitas(&[], "régi", Nyelv::Magyar, "/k") else {
        return Err("üres listánál alapkészlet kell".to_owned());
    };
    assert_eq!(terv.azonosito, None);
    assert_eq!(terv.nev, "Saját mentési készlet");
    assert_eq!(terv.tipus, Mentestipus::CdDvd);
    assert_eq!(terv.filter(), "minden");
    assert_eq!(terv.type_ertek(), "bkallfiles");
    assert_eq!(terv.diskroot(), None);
    Ok(())
}

#[test]
fn a_valasztas_nem_fugg_a_bemeno_lista_sorrendjetol() {
    let lista = [
        minta(1, "b", Mentestipus::Lemez, "/m"),
        minta(2, "A", Mentestipus::Lemez, "/m"),
    ];
    let valasztas = |jegyzet| megnyitas(&lista, jegyzet, Nyelv::Angol, "/k");
    assert_eq!(valasztas(""), Megnyitas::Meglevo(2));
    assert_eq!(valasztas("b"), Megnyitas::Meglevo(1));
}

#[test]
fn atnevezesi_hibanal_a_spec_10_2_szovege_all() {
    let atnevezes = modositas_hiba("régi", "új");
    assert_eq!(atnevezes.angol, "Unable to rename Backup Set");
    assert_eq!(atnevezes.magyar, "A mentési készletet nem lehet átnevezni");
    // változatlan névnél a spec hallgat: a PicasaPy általános szövege
    assert_eq!(
        modositas_hiba("régi", "régi").angol,
        "The backup set could not be changed."
    );
}

#[test]
fn a_torles_megerositese_a_spec_10_2_cimevel_es_szovegevel() -> Result<(), String> {
    let lista = [
        minta(1, "a", Mentestipus::Lemez, "/m"),
        minta(2, "Nyár", Mentestipus::CdDvd, "/m"),
    ];
    let sav = |kivalasztott| MentesSav {
        keszletek: &lista,
        kivalasztott,
        mentetlen_mappak: 0,
        pipalt_mappak: 0,
        fut: false,
        lemezfajta: Lemezfajta::Cd,
    };
    let megerosites = sav(Some(2)).torles_megerosites().ok_or("nincs kérdés")?;
    assert_eq!(megerosites.cim().magyar, "Mentési készlet");
    assert_eq!(
        megerosites.uzenet(Nyelv::Magyar),
        "Biztosan törli a(z) »Nyár« mentési készletet?"
    );
    // az angol alakot a spec nem adja: a PicasaPy egyenes idézőjeles szövege marad
    assert_eq!(
        megerosites.uzenet(Nyelv::Angol),
        "Are you sure you want to delete the backup set \"Nyár\"?"
    );
    assert_eq!(
        megerosites.gombok().map(|g| g.magyar),
        ["Igen", "Nem", "Mégse"]
    );
    assert_eq!(megerosites.valaszol(Valasz::Igen), Some(2));
    assert_eq!(megerosites.valaszol(Valasz::Nem), None);
    assert_eq!(megerosites.valaszol(Valasz::Megse), None);
    // ismeretlen azonosító olyan, mintha nem volna választás
    assert_eq!(sav(Some(9)).torles_megerosites(), None);
    assert!(!sav(Some(9)).szerkesztes_engedelyezett());
    Ok(())
}

/// A spec 10.2 táblájának mentés-ági szövegei betűre, a `%s` helyén egy készletnévvel. A webes
/// ág sorai (feltöltés, online eltávolítás) hatókörön kívül vannak, a modellben nincsenek.
#[test]
fn a_spec_10_2_mentes_agi_szovegei_betu_szerint() -> Result<(), String> {
    let lista = [
        minta(1, "a", Mentestipus::Lemez, "/m"),
        minta(2, "100% %s %1", Mentestipus::Lemez, "/m"),
    ];
    let sav = MentesSav {
        keszletek: &lista,
        kivalasztott: Some(2),
        mentetlen_mappak: 0,
        pipalt_mappak: 0,
        fut: false,
        lemezfajta: Lemezfajta::Cd,
    };
    let torles = sav.torles_megerosites().ok_or("nincs kérdés")?;
    let kerdes = "Biztosan törli a(z) »%s« mentési készletet?";
    assert_eq!(
        torles.uzenet(Nyelv::Magyar),
        kerdes.replace("%s", "100% %s %1")
    );
    let [_, masodik] = &lista;
    let urlap = KeszletUrlap::szerkeszt(masodik, Nyelv::Magyar, "/k");
    let kapott = [
        torles.cim().magyar,
        urlap.cim().magyar,
        urlap.gomb_felirat().magyar,
        modositas_hiba("régi", "új").magyar,
    ];
    assert_eq!(
        kapott,
        [
            "Mentési készlet",
            "Mentési készlet szerkesztése",
            "Módosítás",
            "A mentési készletet nem lehet átnevezni",
        ]
    );
    Ok(())
}

#[test]
fn a_feliratok_es_a_hibaszovegek_a_sajat_ertekukhoz_tartoznak() {
    let szurok = TartalomMod::MIND.map(|m| m.felirat().angol);
    assert_eq!(
        szurok,
        [
            "All file types",
            "All pictures (no movies)",
            "Only JPEGs with camera data"
        ]
    );
    for tipus in [Mentestipus::CdDvd, Mentestipus::Lemez] {
        assert_eq!(Mentestipus::kulcsbol(tipus.kulcs()), Some(tipus));
    }
    assert_eq!(Mentestipus::CdDvd.felirat().angol, "CD or DVD backup");
    assert!(Mentestipus::Lemez
        .felirat()
        .angol
        .starts_with("Disk-to-disk"));
    let hibak = [
        MentesHiba::NincsNev,
        MentesHiba::NincsCel,
        MentesHiba::NevFoglalt,
    ]
    .map(|h| h.szoveg().map(|s| s.angol));
    assert_eq!(
        hibak,
        [
            Some("Give the backup set a name."),
            Some("Choose where to save the backup."),
            Some("A backup set with this name already exists."),
        ]
    );
}

#[test]
fn nev_nelkuli_valasztott_keszletnel_a_sav_a_spec_15_3_szerint_ir() {
    let lista = [minta(1, "", Mentestipus::CdDvd, "/m")];
    let sav = MentesSav {
        keszletek: &lista,
        kivalasztott: Some(1),
        mentetlen_mappak: 0,
        pipalt_mappak: 0,
        fut: false,
        lemezfajta: Lemezfajta::Cd,
    };
    assert_eq!(sav.mehet_felirat().magyar, "Írás");
    assert_eq!(
        sav.fejlec().magyar,
        "Biztonsági másolat létrehozása CD-re/DVD-re"
    );
}

#[test]
fn futo_vagy_zart_visszaallito_nem_indit_ujra() {
    let kitoltott = VisszaallitoParbeszed::nyit()
        .with_forras("/f")
        .with_cel("/c");
    let (futo, elso) = kitoltott.inditas(Nyelv::Angol);
    assert!(elso.is_some() && !futo.gomb_engedelyezett());
    assert_eq!(futo.inditas(Nyelv::Angol), (futo.clone(), None));
    let zart = kitoltott.megse();
    assert!(!zart.nyitva() && !zart.gomb_engedelyezett() && !zart.megse_engedelyezett());
    assert_eq!(zart.inditas(Nyelv::Angol), (zart.clone(), None));
    // zárt párbeszédnek a vezérlő hibája nem szól
    assert_eq!(zart.hiba("x"), zart);
}

const MODELL_FORRASOK: [(&str, &str); 4] = [
    ("mentes_keszlet.rs", include_str!("mentes_keszlet.rs")),
    (
        "mentes_keszlet_sav.rs",
        include_str!("mentes_keszlet_sav.rs"),
    ),
    (
        "mentes_keszlet_szovegek.rs",
        include_str!("mentes_keszlet_szovegek.rs"),
    ),
    (
        "mentes_keszlet_vissza.rs",
        include_str!("mentes_keszlet_vissza.rs"),
    ),
];

/// A modell a szabványkönyvtárból csak az útvonal-műveleteket éri el.
const ENGEDETT_STD: [&str; 1] = ["path::"];

/// Az `std::path` lemezhez nyúló metódusai.
const LEMEZES_UTVONAL: [&str; 9] = [
    ".exists(",
    ".try_exists(",
    ".is_dir(",
    ".is_file(",
    ".is_symlink(",
    "metadata(",
    ".read_dir(",
    ".read_link(",
    ".canonicalize(",
];

#[test]
fn a_modell_nem_er_el_fajlkezelest() {
    for (nev, forras) in MODELL_FORRASOK {
        for (hely, _) in forras.match_indices("std::") {
            let folytatas = &forras[hely + "std::".len()..];
            assert!(
                ENGEDETT_STD
                    .iter()
                    .any(|modul| folytatas.starts_with(modul)),
                "{nev}: tiltott szabványkönyvtári elérés: {:?}",
                folytatas.lines().next()
            );
        }
        for tiltott in
            LEMEZES_UTVONAL
                .into_iter()
                .chain(["pr_", "crate::", "extern crate", "include!"])
        {
            assert!(!forras.contains(tiltott), "{nev}: {tiltott}");
        }
    }
}

#[test]
fn a_lemezmentesseg_vizsgalata_minden_almodult_lefed() {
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
            "{almodul} kimaradt a lemezmentesség vizsgálatából"
        );
    }
}

/// Próbamappa a munkafa `.tmp/` alatt; eldobáskor törlődik.
struct Probamappa(PathBuf);

impl Probamappa {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-mentes-{}", std::process::id()));
        let io = |hiba: std::io::Error| hiba.to_string();
        fs::create_dir_all(gyoker.join("kepek")).map_err(io)?;
        fs::create_dir_all(gyoker.join("mentes")).map_err(io)?;
        fs::write(gyoker.join("kepek/a.jpg"), b"kep").map_err(io)?;
        fs::write(gyoker.join("mentes/files.txt"), b"leltar").map_err(io)?;
        Ok(Self(gyoker))
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type Bejegyzes = (PathBuf, Option<Vec<u8>>, SystemTime);

/// A fa minden eleme útvonal szerint rendezve: tartalom (mappánál `None`) és módosítási idő.
fn pillanatkep(ut: &Path) -> Result<Vec<Bejegyzes>, String> {
    let io = |hiba: std::io::Error| hiba.to_string();
    let adatok = fs::metadata(ut).map_err(io)?;
    let ido = adatok.modified().map_err(io)?;
    if !adatok.is_dir() {
        return Ok(vec![(ut.to_owned(), Some(fs::read(ut).map_err(io)?), ido)]);
    }
    let mut gyerekek = fs::read_dir(ut)
        .map_err(io)?
        .map(|bejegyzes| bejegyzes.map(|b| b.path()).map_err(io))
        .collect::<Result<Vec<_>, _>>()?;
    gyerekek.sort();
    let mut ki = vec![(ut.to_owned(), None, ido)];
    for gyerek in gyerekek {
        ki.extend(pillanatkep(&gyerek)?);
    }
    Ok(ki)
}

#[test]
fn a_teljes_menet_utan_a_lemez_valtozatlan() -> Result<(), String> {
    let proba = Probamappa::uj()?;
    let szoveg = |ut: PathBuf| ut.to_string_lossy().into_owned();
    let kepek = szoveg(proba.0.join("kepek"));
    let mentes = szoveg(proba.0.join("mentes"));
    let visszaallitas = szoveg(proba.0.join("vissza"));
    let elotte = pillanatkep(&proba.0)?;

    // alapkészlet, új lemezes készlet, törlés és visszaállítás: mindegyik csak leírást ad
    let Megnyitas::AlapKeszlet(alap) = megnyitas(&[], "", Nyelv::Magyar, &kepek) else {
        return Err("üres listánál alapkészlet kell".to_owned());
    };
    let terv = KeszletUrlap::uj(Nyelv::Magyar, &kepek)
        .with_nev("lemezes")
        .with_tipus(Mentestipus::Lemez)
        .with_cel(&alap_celmappa(&mentes, Nyelv::Magyar))
        .mentes(&[])
        .map_err(|hiba| format!("{hiba:?}"))?;
    let lista = [
        minta(1, &alap.nev, alap.tipus, &alap.cel),
        minta(2, &terv.nev, terv.tipus, &terv.cel),
    ];
    let sav = MentesSav {
        keszletek: &lista,
        kivalasztott: Some(2),
        mentetlen_mappak: 1,
        pipalt_mappak: 1,
        fut: false,
        lemezfajta: Lemezfajta::Cd,
    };
    assert!(sav.futtatas().is_some());
    let torles = sav.torles_megerosites().ok_or("nincs kérdés")?;
    assert_eq!(torles.valaszol(Valasz::Igen), Some(2));
    let (_, keres) = VisszaallitoParbeszed::nyit()
        .with_forras(&mentes)
        .with_cel(&visszaallitas)
        .inditas(Nyelv::Magyar);
    assert!(keres.is_some());

    assert_eq!(pillanatkep(&proba.0)?, elotte);
    assert!(!Path::new(&alap.cel).exists());
    assert!(!Path::new(&terv.cel).exists());
    assert!(!Path::new(&visszaallitas).exists());
    Ok(())
}

/// A Linuxon mért utak `/` elválasztóval állnak; Windowson a modell a platform `\\` elválasztójával fűz.
fn posix(ut: &str) -> String {
    ut.replace('\\', "/")
}
