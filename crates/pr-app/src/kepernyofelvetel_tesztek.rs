use super::*;
use crate::nezo_kijelzo::tesztek::kirajzol;
use crate::ures_allapot::tesztek::{probaablak, ProbaOra};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, Model};

#[cfg(windows)]
#[path = "kepernyofelvetel_windows_tesztek.rs"]
mod windows_tesztek;

fn jo<T>(e: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    e.map_err(|h| h.to_string())
}
fn nev(ut: &Path) -> &str {
    ut.file_name().and_then(|n| n.to_str()).unwrap_or_default()
}
fn probamappa(nev: &str) -> Result<PathBuf, String> {
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(".tmp");
    let mappa = gyoker.join(format!("picarust-1017-{nev}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&mappa));
    jo(std::fs::create_dir_all(&mappa))?;
    Ok(mappa)
}
#[cfg(unix)]
fn varakozik(ido: Duration, mut kesz: impl FnMut() -> bool) -> bool {
    let hatarido = Instant::now() + ido;
    while Instant::now() < hatarido {
        if kesz() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    kesz()
}

#[test]
fn a_figyelo_mindket_billentyut_es_az_altot_elore_veszi_1017() {
    // Print Screen és Print is indít; az Alt ága a Ctrl ága előtt áll
    assert!(FIGYELO.contains("Lent(0x2C) -or [Kepernyo]::Lent(0x2A)"));
    let alt = FIGYELO.find("if ($alt)").unwrap_or(usize::MAX);
    let ctrl = FIGYELO.find("elseif ($ctrl)").unwrap_or(0);
    assert!(alt < ctrl, "az Alt nem előzi meg a Ctrl-t");
    assert!(ROGZITO.contains("Format24bppRgb") && ROGZITO.contains("struct Point"));
    let script = figyelo_script();
    assert!(
        script
            .find("[Kepernyo]::DpiTudatos()")
            .unwrap_or(usize::MAX)
            < script.find("GetSystemMetrics(76)").unwrap_or(0),
        "a DPI-tudatosság nem előzi meg a képernyőméret mérését"
    );
    // Alt/Ctrl mellett nincs asztalra visszaesés, ha a szülő megszűnt, a figyelő kilép
    assert!(ROGZITO.contains("out Point") && FIGYELO.contains("$alt -or $ctrl"));
    assert!(FIGYELO.contains("Get-Process -Id $szulo"));
    assert!(ROGZITO.contains("INDITASI_HIBA"));
    // a `[Console]::In` olvasása sorig blokkolna, és a figyelő el sem indulna
    assert!(!script.contains("[Console]::In."));
    assert!(FIGYELO.contains(".Wait(2000)"));
    assert!(FIGYELO.contains("if ($null -eq $valasz.Result) { exit }"));
}

#[test]
fn modosito_nelkul_a_desktop_ablak_virtualis_kepernyore_vagott_terulete_rogzul_1017() {
    assert!(ROGZITO.contains("GetDesktopWindow"));
    assert!(
        FIGYELO.contains("$desktop=[Kepernyo]::GetDesktopWindow()")
            && FIGYELO.contains("GetWindowRect($desktop,[ref]$r)"),
        "módosító nélkül nem az asztalablak téglalapját méri"
    );
    assert!(FIGYELO.contains("[Math]::Max($r.Bal,$vx)"));
    assert!(FIGYELO.contains("[Math]::Min($r.Jobb,$vjobb)"));
}

#[test]
fn a_beallitas_alapbol_be_es_kikapcsolhato_1017() {
    assert!(engedelyezve(None) && engedelyezve(Some("1")));
    assert!(!engedelyezve(Some("0")) && !engedelyezve(Some(" False ")));
    assert_eq!(felirat(Some("en")), "Screenshot saved");
    assert_eq!(felirat(Some("hu")), "A képernyőfelvétel mentése sikerült");
    assert_eq!(felirat(None), felirat(Some("hu")));
    let nev = |cim: &str, nyelv| cim_vagy_tartalek(cim.into(), nyelv);
    assert_eq!(nev("", Some("hu")), "Teljes képernyő rögzítése");
    assert_eq!(nev(" ", None), "Teljes képernyő rögzítése");
    assert_eq!(nev("", Some("en")), "Fullscreen capture");
    assert_eq!(nev("Jegyzet", Some("en")), "Jegyzet");
}

#[test]
fn kikapcsolt_beallitasnal_a_felugyelo_folyamatinditasa_kimarad_1017() -> Result<(), String> {
    let mappa = probamappa("kikapcsolt-figyelo")?;
    jo(std::fs::write(
        mappa.join(crate::beallitas_tar::BEALLITAS_FAJL),
        format!("{KULCS}=false\n"),
    ))?;
    let mut indult = false;
    assert!(
        figyelo_inditas_beallitasbol(&mappa, || indult = true).is_none(),
        "kikapcsolt beállításnál elindult a képernyőfigyelő"
    );
    assert!(
        !indult,
        "a folyamatindító ág lefutott kikapcsolt beállítással"
    );
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

#[test]
fn minden_nem_magyar_felirat_angol_a_masodik_sorral_egyutt_1017() {
    assert_eq!(felirat(Some("de-DE")), "Screenshot saved");
    assert_eq!(utasitas(Some("fr")), "click to view");
    assert_eq!(utasitas(Some("hu_HU")), "a megtekintéshez kattintson ide");
    assert_eq!(felirat(None), "A képernyőfelvétel mentése sikerült");
}

#[test]
fn a_kepernyofelvetel_gyokere_egyszeri_bejaras_es_nem_figyeles_1017() -> Result<(), String> {
    let adatok = probamappa("gyoker")?;
    let gyorstar = adatok.join("gyorstar");
    jo(std::fs::create_dir_all(&gyorstar))?;
    let figyelt = adatok.join("figyelt");
    jo(std::fs::create_dir_all(&figyelt))?;
    jo(std::fs::write(
        gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&[], &[], &[]),
    ))?;
    jo(std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[figyelt.to_string_lossy().into_owned()]),
    ))?;
    let cel = adatok
        .join("Rendszerkepek")
        .join("Picasa")
        .join("Screen Captures");

    gyoker_felvetele(&gyorstar, &cel)?;

    let lista = crate::beallitas_tar::scanlista_beolvas(&gyorstar);
    assert!(lista.scanned.contains(&cel.to_string_lossy().into_owned()));
    assert!(lista.included.is_empty());
    assert_eq!(
        crate::beallitas_tar::figyelt_gyokerek_beolvas(&gyorstar, &figyelt),
        [figyelt.to_string_lossy().into_owned()]
    );
    drop(std::fs::remove_dir_all(adatok));
    Ok(())
}

#[test]
fn kizarasnal_a_mentes_nem_modositja_a_scanlistat_1017() -> Result<(), String> {
    let adatok = probamappa("kizaras")?;
    let gyorstar = adatok.join("gyorstar");
    jo(std::fs::create_dir_all(&gyorstar))?;
    let mappa = adatok
        .join("Pictures")
        .join("Picasa")
        .join("Screen Captures");
    jo(std::fs::create_dir_all(&mappa))?;
    let kizart = mappa.to_string_lossy().into_owned();
    let scanlista = pr_scan::scanlist::write_scan_list(&[], std::slice::from_ref(&kizart), &[]);
    let scanlista_ut = gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL);
    jo(std::fs::write(&scanlista_ut, &scanlista))?;
    jo(std::fs::write(mappa.join("ideiglenes.tmp"), b"BMP-adat"))?;

    let mentett = jo(veglegesit(&mappa, "ideiglenes.tmp", "Kép", "2026"))?;
    gyoker_felvetele(&gyorstar, &mappa)?;

    assert!(mentett.is_file(), "a kizárt célba mentett kép eltűnt");
    assert_eq!(jo(std::fs::read(&scanlista_ut))?, scanlista);
    let allapot = crate::beallitas_tar::scanlista_beolvas(&gyorstar);
    assert!(allapot.excluded.contains(&kizart));
    assert!(allapot.scanned.is_empty());
    drop(std::fs::remove_dir_all(adatok));
    Ok(())
}

#[test]
fn figyelo_kimeneti_ciklusa_mentve_es_hiba_sorokat_feldolgoz_1017() -> Result<(), String> {
    let adatok = probamappa("kimeneti-ciklus")?;
    let gyorstar = adatok.join("gyorstar");
    let forras = adatok.join("atmeneti");
    let cel = adatok
        .join("Pictures")
        .join("Picasa")
        .join("Screen Captures");
    jo(std::fs::create_dir_all(&gyorstar))?;
    jo(std::fs::create_dir_all(&forras))?;
    jo(std::fs::write(
        gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL),
        pr_scan::scanlist::write_scan_list(&[], &[], &[]),
    ))?;
    jo(std::fs::write(forras.join("ideiglenes.tmp"), b"BMP-adat"))?;
    let (feluleti_ki, feluleti_be) = mpsc::channel();
    let (ertesito_ki, ertesito_be) = mpsc::channel();
    let kod = |szoveg: &str| {
        szoveg
            .encode_utf16()
            .map(|betu| betu.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let mentve = format!("MENTVE\t{}\t{}\tideiglenes.tmp", kod(""), kod("2026"));

    assert!(figyelo_sor_feldolgozasa(
        &mentve,
        &gyorstar,
        &forras,
        || (cel.clone(), Some("hu".to_owned())),
        &feluleti_ki,
        &ertesito_ki,
    ));

    let mentes = cel.join("Teljes képernyő rögzítése 2026.bmp");
    assert!(mentes.is_file());
    let (ertesitett_ut, felirat, utasitas) =
        ertesito_be.try_recv().map_err(|hiba| hiba.to_string())?;
    assert_eq!(ertesitett_ut, mentes);
    assert_eq!(felirat, "A képernyőfelvétel mentése sikerült");
    assert_eq!(utasitas, "a megtekintéshez kattintson ide");
    assert!(matches!(
        feluleti_be.try_recv(),
        Ok(FeluletiEsemeny::MappaUjraolvasas(ut, Ujraolvasas::Kepernyofelvetel)) if ut == cel
    ));

    let hiba = format!("HIBA\t{}", kod("próbahiba"));
    assert!(figyelo_sor_feldolgozasa(
        &hiba,
        &gyorstar,
        &forras,
        || (cel.clone(), Some("hu".to_owned())),
        &feluleti_ki,
        &ertesito_ki,
    ));
    assert!(ertesito_be.try_recv().is_err());
    assert!(feluleti_be.try_recv().is_err());

    let mut cel_feloldodott = false;
    assert!(!figyelo_sor_feldolgozasa(
        "INDITASI_HIBA",
        &gyorstar,
        &forras,
        || {
            cel_feloldodott = true;
            (cel.clone(), Some("hu".to_owned()))
        },
        &feluleti_ki,
        &ertesito_ki,
    ));
    assert!(
        !cel_feloldodott,
        "a figyelő indulási hibája után folytatta a munkát"
    );
    assert!(ertesito_be.try_recv().is_err());
    assert!(feluleti_be.try_recv().is_err());
    drop(std::fs::remove_dir_all(adatok));
    Ok(())
}

#[test]
fn mentes_utan_csak_a_cel_mappa_ujraolvasasat_keri_1017() -> Result<(), String> {
    let cel = PathBuf::from("kepek")
        .join("Picasa")
        .join("Screen Captures");
    let (ki, be) = mpsc::channel();
    assert!(mappa_ujraolvasast_ker(&ki, &cel));
    assert!(matches!(
        be.try_recv(),
        Ok(FeluletiEsemeny::MappaUjraolvasas(ut, Ujraolvasas::Kepernyofelvetel)) if ut == cel
    ));
    assert!(be.try_recv().is_err());
    Ok(())
}

/// Az őrző eldobásakor a gyerek a befejező jel után szabályosan kilép.
#[cfg(unix)]
#[test]
fn az_orzo_megvarja_a_mentes_befejezeset_1017() -> Result<(), String> {
    let mappa = probamappa("leallas")?;
    let leallas = mappa.join("leallas-jel");
    let forras = mappa.join("felvetel");
    jo(std::fs::create_dir_all(&forras))?;
    let kesz = mappa.join("mentes-kesz");
    let gyerek = jo(std::process::Command::new("sh")
        .arg("-c")
        .arg("while [ ! -e \"$1\" ]; do sleep 0.01; done; sleep 0.1; touch \"$2\"")
        .arg("sh")
        .arg(&leallas)
        .arg(&kesz)
        .spawn())?;
    let maradek = forras.join(format!(".picarust-kepernyo-{}-1.tmp", gyerek.id()));
    jo(std::fs::write(&maradek, b"felbemaradt kep"))?;
    let (orzo, kesz_ki) = Orzo::uj(leallas.clone());
    orzo.forras_mappat_beallit(forras);
    orzo.rogzit(gyerek);
    let kesz_jel = kesz.clone();
    let kesz_jelzes = std::thread::spawn(move || {
        let hatarido = Instant::now() + Duration::from_secs(2);
        while !kesz_jel.is_file() && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = kesz_ki.send(());
    });
    let kezdet = Instant::now();
    assert!(orzo.leallit_es_var(Duration::from_secs(2)));
    assert!(
        kezdet.elapsed() >= Duration::from_millis(80),
        "a próba nem mérte a bevárást"
    );
    assert!(
        kezdet.elapsed() < Duration::from_secs(2),
        "a bevárás túllépte a két másodpercet"
    );
    assert!(
        kesz_jelzes.join().is_ok(),
        "a mentés-visszajelző próbaszál leállt"
    );
    assert!(
        kesz.is_file() && !leallas.exists() && !maradek.exists(),
        "a bevárt mentés, a leállásjel vagy az átmeneti BMP nem takarítódott el"
    );
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

#[cfg(unix)]
#[test]
fn az_orzo_az_indulasi_racson_is_leallitja_a_gyereket_1017() -> Result<(), String> {
    let mappa = probamappa("azonnali-kilepes")?;
    let leallas = mappa.join("leallas-jel");
    let kesz = mappa.join("mentes-kesz");
    let (orzo, _kesz_ki) = Orzo::uj(leallas.clone());
    orzo.leallit();
    let gyerek = jo(std::process::Command::new("sh")
        .arg("-c")
        .arg("while [ ! -e \"$1\" ]; do sleep 0.01; done; sleep 0.1; touch \"$2\"")
        .arg("sh")
        .arg(&leallas)
        .arg(&kesz)
        .spawn())?;
    let kezdet = Instant::now();
    orzo.rogzit(gyerek);
    assert!(
        kezdet.elapsed() < Duration::from_millis(250),
        "a későn induló gyerek blokkolta a hívót"
    );
    drop(orzo);
    assert!(
        varakozik(Duration::from_secs(2), || kesz.is_file()
            && !leallas.exists()),
        "a már bezárás alatt elinduló gyerek nem állt le"
    );
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_figyelo_leallitasa_ket_masodperc_utan_ol_1017() -> Result<(), String> {
    let mappa = probamappa("hatarido")?;
    let leallas = mappa.join("leallas-jel");
    let gyerek = jo(std::process::Command::new("sh")
        .arg("-c")
        .arg("exec sleep 30")
        .spawn())?;
    let pid = gyerek.id().to_string();
    let kezdet = Instant::now();
    figyelo_folyamat_leallitasa(
        gyerek,
        &leallas,
        None,
        Instant::now() + Duration::from_millis(80),
    );
    assert!(
        kezdet.elapsed() < Duration::from_secs(1),
        "a leállítás nem tartotta a határidőt"
    );
    assert!(!leallas.exists());
    let jelen_van = jo(std::process::Command::new("sh")
        .arg("-c")
        .arg("kill -0 \"$1\"")
        .arg("sh")
        .arg(pid)
        .status())?
    .success();
    assert!(
        !jelen_van,
        "a lejárt határidejű figyelőfolyamat futva maradt"
    );
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

#[test]
fn a_meglevo_honos_mappa_nyer_1017() -> Result<(), String> {
    let kepek = probamappa("mappa")?;
    let vart = kepek.join("Picasa").join("Képernyőfelvételek");
    jo(std::fs::create_dir_all(&vart))?;
    assert_eq!(celmappa(&kepek, Some("en")), vart);
    assert_eq!(celmappa(&kepek, Some("hu")), vart);
    let angol = kepek.join("Picasa").join("Screen Captures");
    jo(std::fs::create_dir_all(&angol))?;
    assert_eq!(celmappa(&kepek, Some("en")), angol);
    assert_eq!(celmappa(&kepek, Some("hu")), vart);
    drop(std::fs::remove_dir_all(&kepek));
    Ok(())
}

#[test]
fn a_mentes_neve_utkozese_es_besorolasa_1017() -> Result<(), String> {
    let mappa = probamappa("mentes")?
        .join("Picasa")
        .join("Képernyőfelvételek");
    jo(std::fs::create_dir_all(&mappa))?;
    let datum = "2026. 10. 23. 9:08";
    for nev in ["elso.tmp", "masodik.tmp", "harmadik.tmp", "negyedik.tmp"] {
        jo(std::fs::write(mappa.join(nev), b"BM-kep"))?;
    }
    let elso = jo(veglegesit(&mappa, "elso.tmp", "", datum))?;
    let masodik = jo(veglegesit(&mappa, "masodik.tmp", "", datum))?;
    let harmadik = jo(veglegesit(&mappa, "harmadik.tmp", "", datum))?;
    let negyedik = jo(veglegesit(&mappa, "negyedik.tmp", "Editor: Photo", datum))?;
    assert_eq!(nev(&elso), "Fullscreen capture 2026. 10. 23. 9_08.bmp");
    let vart = "Fullscreen capture 2026. 10. 23. 9_08-001.bmp";
    assert_eq!(nev(&masodik), vart);
    assert_eq!(
        nev(&harmadik),
        "Fullscreen capture 2026. 10. 23. 9_08-002.bmp"
    );
    assert_eq!(nev(&negyedik), "Editor_ Photo 2026. 10. 23. 9_08.bmp");
    let ini = jo(std::fs::read_to_string(mappa.join(".picasa.ini")))?;
    assert!(ini.contains("P2category=Projects (internal)"), "{ini}");
    drop(std::fs::remove_dir_all(mappa.parent().unwrap_or(&mappa)));
    Ok(())
}

#[test]
fn mar_projekt_mappanal_nem_irja_ujra_az_iniet_1017() -> Result<(), String> {
    let mappa = probamappa("projekt-ini")?;
    let ini = b"[Picasa]\nP2category=Projects (internal)\n\n[ismeretlen]\nkeep=yes\n";
    jo(std::fs::write(mappa.join(".picasa.ini"), ini))?;
    jo(std::fs::write(mappa.join("kep.tmp"), b"BMP-adat"))?;

    jo(veglegesit(&mappa, "kep.tmp", "Kép", "2026"))?;

    assert_eq!(jo(std::fs::read(mappa.join(".picasa.ini")))?, ini);
    assert!(!mappa.join(".picasa.ini.bak").exists());
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

/// Átnevezés hibájánál a lefoglalt üres cél és az ideiglenes fájl sem marad.
#[test]
fn az_atnevezes_hibaja_nem_hagy_fajlt_1017() -> Result<(), String> {
    let mappa = probamappa("hiba")?;
    assert!(veglegesit(&mappa, "hianyzo.tmp", "", "2026. 10. 23. 9:08").is_err());
    let bejegyzesek = jo(std::fs::read_dir(&mappa))?;
    let maradek: Vec<_> = bejegyzesek
        .filter_map(Result::ok)
        .map(|b| b.file_name())
        .collect();
    assert_eq!(maradek.len(), 1, "{maradek:?}");
    assert_eq!(maradek[0].to_string_lossy(), ".picasa.ini");
    drop(std::fs::remove_dir_all(&mappa));
    Ok(())
}

/// A meglévő üres kép is foglalt név: idegen fájlhoz a program nem nyúl (PicasaPy).
#[test]
fn a_meglevo_ures_kep_megmarad_es_a_felvetel_sorszamot_kap_1017() -> Result<(), String> {
    let mappa = probamappa("ures-bmp")?;
    let meglevo = mappa.join("Fullscreen capture 2026.bmp");
    jo(std::fs::write(&meglevo, []))?;
    jo(std::fs::write(mappa.join("uj.tmp"), b"teljes kepadat"))?;

    let mentett = jo(veglegesit(&mappa, "uj.tmp", "", "2026"))?;

    assert_eq!(nev(&mentett), "Fullscreen capture 2026-001.bmp");
    assert_eq!(jo(std::fs::read(&mentett))?, b"teljes kepadat");
    assert_eq!(jo(std::fs::read(&meglevo))?, b"");
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

#[test]
fn a_figyelo_hibakimenete_legfeljebb_ketezer_karakterrel_naplozhato_1017() {
    let hibakimenet = "ő".repeat(2_100);
    let uzenet = figyelo_hibakimenet(&hibakimenet);
    assert_eq!(uzenet.chars().count(), 2_000);
    assert_eq!(uzenet, "ő".repeat(2_000));
}

/// Sikertelen besorolás után az ideiglenes képet is eltávolítja.
#[test]
fn a_besorolas_hibaja_nem_hagyja_az_ideiglenes_kepet_1017() -> Result<(), String> {
    let mappa = probamappa("besorolas-hiba")?;
    jo(std::fs::create_dir(mappa.join(".picasa.ini")))?;
    jo(std::fs::write(
        mappa.join("rovid-ideiglenes.tmp"),
        b"BMP-adat",
    ))?;
    assert!(veglegesit(&mappa, "rovid-ideiglenes.tmp", "Kép", "2026").is_err());
    assert!(!mappa.join("rovid-ideiglenes.tmp").exists());
    drop(std::fs::remove_dir_all(mappa));
    Ok(())
}

/// A mentés értesítő cellája valódi kattintásra a mappát kéri megnyitni.
#[test]
fn az_ertesito_cella_kattintasra_mappat_ker_1017() -> Result<(), String> {
    let (ablak_kep, app) = probaablak()?;
    let cellak = std::rc::Rc::new(VecModel::<MentesiCella>::default());
    let modell = slint::ModelRc::from(std::rc::Rc::clone(&cellak));
    app.global::<HibasavAllapot>().set_mentesi_cellak(modell);
    let (ki, be) = mpsc::channel();
    let _idozito = cellakat_kot(&app, be);
    let ora = ProbaOra::megallit();
    let mappa = PathBuf::from("kepek")
        .join("Picasa")
        .join("Képernyőfelvételek");
    let vart_mappa = mappa.to_string_lossy().into_owned();
    let ut = mappa.join("kep.bmp");
    jo(ki.send((ut, felirat(Some("en")), utasitas(Some("en")))))?;
    ora.tovabb(Duration::from_millis(250));
    let ablak = app.global::<HibasavAllapot>();
    let cellak = ablak.get_mentesi_cellak();
    assert_eq!(cellak.row_count(), 1);
    let cella = cellak.row_data(0).ok_or("nincs értesítőcella")?;
    assert_eq!(cella.szoveg.as_str(), "Screenshot saved");
    assert_eq!(cella.utasitas.as_str(), "click to view");
    assert_eq!(cella.mappa.as_str(), vart_mappa);
    // a cella a jobb szélen, az alsó 144 képpontban áll (1000x680-as ablak)
    // a cella az első rajzoláskor jön létre, és onnan csúszik be (600 ms)
    kirajzol(&ablak_kep);
    ora.tovabb(Duration::from_millis(700));
    kirajzol(&ablak_kep);
    let hely = LogicalPosition::new(850.0, 558.0);
    let gomb = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: hely });
    let lenyomas = WindowEvent::PointerPressed {
        position: hely,
        button: gomb,
    };
    app.window().dispatch_event(lenyomas);
    let felengedes = WindowEvent::PointerReleased {
        position: hely,
        button: gomb,
    };
    app.window().dispatch_event(felengedes);
    let megnyitando = app.global::<HibasavAllapot>().get_megnyitando_mappa();
    assert_eq!(megnyitando.as_str(), vart_mappa);
    Ok(())
}

/// A képernyőfelvétel mappájának projekt-besorolása a meglévő besorolást is
/// felülírja, ahogy a PicasaPy `screen_capture.py` `_mark_project_folder`
/// függvénye, a meglévő ini többi része megmarad: a latin-1 felirat, a CRLF
/// és a kisbetűs szakasz, BOM-os fájl nem kap második szakaszt.
#[test]
fn a_projekt_besorolas_a_meglevo_ini_t_megorzi_971() -> Result<(), String> {
    let kesz = probamappa("besorolas-kesz")?;
    let kesz_ini = b"[Picasa]\r\nP2category=Folders on Disk\r\n";
    jo(std::fs::write(kesz.join(".picasa.ini"), kesz_ini))?;
    jo(projektekre_besorol(&kesz))?;
    assert_eq!(
        jo(std::fs::read(kesz.join(".picasa.ini")))?,
        b"[Picasa]\r\nP2category=Projects (internal)\r\n"
    );
    drop(std::fs::remove_dir_all(&kesz));

    let regi = probamappa("besorolas-regi")?;
    let mut tartalom =
        b"[picasa]\r\nname=Nyaralas\r\ncategory=Folders on Disk\r\n\r\n[kep.jpg]\r\ncaption=Ny"
            .to_vec();
    tartalom.extend_from_slice(&[0xe1]);
    tartalom.extend_from_slice(b"ri ");
    tartalom.extend_from_slice(&[0xfc]);
    tartalom.extend_from_slice(b"dv");
    tartalom.extend_from_slice(&[0xf6]);
    tartalom.extend_from_slice(b"zlet\r\noriginhash=033f1132\r\ngeotag=47.497912,19.040235\r\n");
    jo(std::fs::write(regi.join(".picasa.ini"), &tartalom))?;
    jo(projektekre_besorol(&regi))?;
    let mentett = jo(std::fs::read(regi.join(".picasa.ini")))?;
    assert!(!mentett
        .windows(3)
        .any(|ablak| ablak == [0xef, 0xbf, 0xbd].as_slice()));
    let mut felirat = b"caption=Ny".to_vec();
    felirat.extend_from_slice(&[0xe1]);
    felirat.extend_from_slice(b"ri ");
    felirat.extend_from_slice(&[0xfc]);
    felirat.extend_from_slice(b"dv");
    felirat.extend_from_slice(&[0xf6]);
    felirat.extend_from_slice(b"zlet\r\n");
    assert!(mentett
        .windows(felirat.len())
        .any(|ablak| ablak == felirat.as_slice()));
    for sor in [
        b"name=Nyaralas\r\n".as_slice(),
        b"category=Folders on Disk\r\n".as_slice(),
        b"originhash=033f1132\r\n".as_slice(),
        b"geotag=47.497912,19.040235\r\n".as_slice(),
        b"P2category=Projects (internal)\r\n".as_slice(),
    ] {
        assert!(
            mentett.windows(sor.len()).any(|ablak| ablak == sor),
            "{sor:?}: {mentett:?}"
        );
    }
    assert!(!mentett
        .windows(b"[Picasa]".len())
        .any(|ablak| ablak == b"[Picasa]".as_slice()));
    assert!(mentett
        .windows(2)
        .all(|par| par[1] != b'\n' || par[0] == b'\r'));
    drop(std::fs::remove_dir_all(&regi));

    let bom = probamappa("besorolas-bom")?;
    jo(std::fs::write(
        bom.join(".picasa.ini"),
        b"\xef\xbb\xbf[Picasa]\r\nname=Nyaralas\r\n",
    ))?;
    jo(projektekre_besorol(&bom))?;
    let mentett = jo(std::fs::read(bom.join(".picasa.ini")))?;
    let szakaszok = mentett
        .windows(b"[Picasa]".len())
        .filter(|ablak| *ablak == b"[Picasa]".as_slice())
        .count();
    assert_eq!(szakaszok, 1, "{mentett:?}");
    assert!(mentett.starts_with(&[0xef, 0xbb, 0xbf]));
    assert!(mentett
        .windows(b"P2category=Projects (internal)\r\n".len())
        .any(|ablak| ablak == b"P2category=Projects (internal)\r\n".as_slice()));
    drop(std::fs::remove_dir_all(&bom));
    Ok(())
}
