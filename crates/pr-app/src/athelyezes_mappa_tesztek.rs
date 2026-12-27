//! A mappa áthelyezésének próbái (#937). Az elvárt végállapot és a hibaszövegek a futtatott
//! PicasaPy mérése (`referencia/picasapy-mappa-athelyezes/meres.txt`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::vedett::Vedett;
use super::{figyelo_atirasa, mappat_athelyez, mappat_atnevez, MappaMuveletek};
use crate::kepernyokep::racs_tesztek::TesztMappa;

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

/// A próbaminta: ékezetes nevű mappa almappával, ini-vel, eredetivel és kísérőfájllal.
struct Minta {
    _alap: TesztMappa,
    forras: PathBuf,
    cel: PathBuf,
}

const INI: &[u8] = b"[a.jpg]\r\nstar=yes\r\ncaption=K\xc3\xa9p\r\n";

fn iras(ut: &Path, tartalom: &[u8]) -> io::Result<()> {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo)?;
    }
    fs::write(ut, tartalom)
}

fn minta() -> Result<Minta, Box<dyn std::error::Error>> {
    let alap = TesztMappa::uj("mappa-athelyezes")?;
    let forras = alap.0.join("Nyári képek");
    iras(&forras.join("a.jpg"), b"elso kep")?;
    iras(&forras.join(".picasa.ini"), INI)?;
    iras(&forras.join(".picasaoriginals").join("a.jpg"), b"eredeti")?;
    iras(&forras.join("b.thm"), b"kisero")?;
    iras(&forras.join("Almappa").join("c.jpg"), b"harmadik")?;
    let cel = alap.0.join("Cél mappa");
    fs::create_dir(&cel)?;
    Ok(Minta {
        _alap: alap,
        forras,
        cel,
    })
}

/// A mappa fájljai (relatív név, tartalom), rendezve.
fn fa(gyoker: &Path) -> io::Result<Vec<(PathBuf, Vec<u8>)>> {
    let mut kesz = Vec::new();
    let mut sor = vec![gyoker.to_path_buf()];
    while let Some(mappa) = sor.pop() {
        for elem in fs::read_dir(&mappa)? {
            let ut = elem?.path();
            if ut.is_dir() {
                sor.push(ut);
            } else {
                let tartalom = fs::read(&ut)?;
                let relativ = ut.strip_prefix(gyoker).map_err(io::Error::other)?;
                kesz.push((relativ.to_path_buf(), tartalom));
            }
        }
    }
    kesz.sort();
    Ok(kesz)
}

/// A mappa közvetlen elemeinek nevei, rendezve.
fn nevek(mappa: &Path) -> io::Result<Vec<String>> {
    let mut nevek = fs::read_dir(mappa)?
        .map(|elem| elem.map(|elem| elem.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    nevek.sort();
    Ok(nevek)
}

fn mtime(ut: &Path) -> io::Result<SystemTime> {
    fs::metadata(ut)?.modified()
}

fn nincs_vedett() -> Vedett {
    Vedett::uj(None, Vec::new())
}

/// Más fájlrendszert játszik: a forrásról a célba az átnevezés nem megy.
fn masik_meghajto(forras: &Path, cel: &Path) -> impl Fn(&Path, &Path) -> io::Result<()> {
    let (forras, cel) = (forras.to_path_buf(), cel.to_path_buf());
    move |honnan: &Path, hova: &Path| {
        if honnan == forras && hova.starts_with(&cel) {
            Err(io::Error::from(io::ErrorKind::CrossesDevices))
        } else {
            fs::rename(honnan, hova)
        }
    }
}

fn hiba_szovege<T: std::fmt::Debug>(eredmeny: Result<T, String>) -> Result<String, String> {
    match eredmeny {
        Ok(kesz) => Err(format!("hibát vártunk, ez jött: {kesz:?}")),
        Err(hiba) => Ok(hiba),
    }
}

#[test]
fn a_mappa_ini_vel_kiserokkel_es_almappaval_megy_at() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let ido = mtime(&minta.forras.join("a.jpg"))?;

    let kesz = mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &nincs_vedett(),
        &MappaMuveletek::valodi(),
    )?;

    assert_eq!(kesz.uj, minta.cel.join("Nyári képek"));
    assert_eq!(kesz.maradek, None);
    assert!(!minta.forras.exists(), "a forrás nem maradhat");
    assert_eq!(fa(&kesz.uj)?, elotte);
    assert_eq!(mtime(&kesz.uj.join("a.jpg"))?, ido);
    Ok(())
}

#[test]
fn mas_meghajtora_ellenorzott_masolat_utan_tunik_el_a_forras() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let ido = mtime(&minta.forras.join("a.jpg"))?;
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    let valodi = MappaMuveletek::valodi();
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..valodi
    };

    let kesz = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    assert_eq!(fa(&kesz.uj)?, elotte);
    assert_eq!(mtime(&kesz.uj.join("a.jpg"))?, ido);
    assert!(!minta.forras.exists());
    // sem a célban, sem a forrás mellett nem maradt ideiglenes mappa
    assert_eq!(nevek(&minta.cel)?, ["Nyári képek"]);
    let szulo = minta.forras.parent().ok_or("nincs szülő")?;
    assert_eq!(nevek(szulo)?, ["Cél mappa"]);
    Ok(())
}

/// A forrás ép, a célban nincs semmi, és a hiba a PicasaPy szövege.
fn masolas_bukik(masol: &dyn Fn(&Path, &Path) -> io::Result<()>) -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        masol,
        ..MappaMuveletek::valodi()
    };

    let hiba = hiba_szovege(mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &nincs_vedett(),
        &muveletek,
    ))?;

    assert!(
        hiba.starts_with("A mappa áthelyezése egy hiba miatt nem sikerült: ")
            && hiba.ends_with(". A mappa a régi helyén maradt, a célban nem keletkezett semmi."),
        "{hiba}"
    );
    assert_eq!(fa(&minta.forras)?, elotte, "a forrás sértetlen");
    assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn felbeszakadt_masolas_nem_hagy_semmit_a_celban_es_a_forras_ep() -> Eredmeny {
    let elso_utan = std::cell::Cell::new(0);
    masolas_bukik(&|forras, cel| {
        elso_utan.set(elso_utan.get() + 1);
        if elso_utan.get() > 2 {
            return Err(io::Error::from(io::ErrorKind::StorageFull));
        }
        fs::copy(forras, cel).map(|_| ())
    })
}

#[test]
fn serult_masolat_utan_a_forras_nem_torlodik() -> Eredmeny {
    // a másoló sikert jelent, de egy fájl tartalma más lett
    masolas_bukik(&|forras, cel| {
        let mut tartalom = fs::read(forras)?;
        if forras.ends_with("c.jpg") {
            tartalom.reverse();
        }
        fs::write(cel, tartalom)
    })
}

#[test]
fn a_masolas_kozben_megjeleno_uj_fajl_is_megallitja_a_torlest() -> Eredmeny {
    let minta = minta()?;
    let forras = minta.forras.clone();
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    // a másolás közben a forrásba új kép érkezik, amely a másolatból hiányzik
    let masol = |honnan: &Path, hova: &Path| -> io::Result<()> {
        if honnan.ends_with("c.jpg") {
            fs::write(forras.join("uj.jpg"), b"kozben erkezett")?;
        }
        fs::copy(honnan, hova).map(|_| ())
    };
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        masol: &masol,
        ..MappaMuveletek::valodi()
    };

    let eredmeny = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek);

    assert!(eredmeny.is_err(), "{eredmeny:?}");
    assert_eq!(fs::read(minta.forras.join("uj.jpg"))?, b"kozben erkezett");
    assert_eq!(fs::read(minta.forras.join("a.jpg"))?, b"elso kep");
    assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_kepek_a_masolas_minden_pillanataban_lathato_neven_is_megvannak() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let uj = minta.cel.join("Nyári képek");
    let masik = masik_meghajto(&minta.forras, &minta.cel);
    let felreteve = std::cell::Cell::new(false);
    // a forrás csak akkor kerülhet félre, amikor a célban már a végleges nevén áll a teljes mappa
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        if honnan == minta.forras && !hova.starts_with(&minta.cel) {
            felreteve.set(true);
            if fa(&uj)? != elotte {
                return Err(io::Error::other("a célban még nincs meg"));
            }
        }
        masik(honnan, hova)
    };
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    let kesz = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    assert!(felreteve.get());
    assert_eq!(fa(&kesz.uj)?, elotte);
    Ok(())
}

#[test]
fn az_egyeztetes_utan_modosult_kep_is_megallitja_a_torlest() -> Eredmeny {
    let minta = minta()?;
    let masik = masik_meghajto(&minta.forras, &minta.cel);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        if honnan == minta.forras && !hova.starts_with(&minta.cel) {
            fs::write(minta.forras.join("a.jpg"), b"kozben szerkesztve")?;
        }
        masik(honnan, hova)
    };
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    let eredmeny = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek);

    let hiba = hiba_szovege(eredmeny)?;
    assert!(hiba.contains("a másolás közben megváltozott"), "{hiba}");
    let kep = fs::read(minta.forras.join("a.jpg"))?;
    assert_eq!(kep, b"kozben szerkesztve");
    assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
    Ok(())
}

#[cfg(unix)]
#[test]
fn irasvedett_almappa_masik_meghajton_sem_hagy_maradekot() -> Eredmeny {
    use std::os::unix::fs::PermissionsExt;
    let zart = |mappa: &Path| fs::set_permissions(mappa, fs::Permissions::from_mode(0o555));
    for bukik in [true, false] {
        let minta = minta()?;
        let elotte = fa(&minta.forras)?;
        let almappa = minta.forras.join("Almappa");
        let ido = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_500_000_000);
        fs::File::open(&almappa)?.set_times(fs::FileTimes::new().set_modified(ido))?;
        zart(&almappa)?;
        let atnevez = masik_meghajto(&minta.forras, &minta.cel);
        // a hibás másolat csak az egyeztetéskor derül ki, amikor már minden mappa kész
        let masol = |honnan: &Path, hova: &Path| -> io::Result<()> {
            if bukik && honnan.ends_with("a.jpg") {
                return fs::write(hova, b"serult");
            }
            super::kizarolagos_masolat(honnan, hova)
        };
        let muveletek = MappaMuveletek {
            atnevez: &atnevez,
            masol: &masol,
            ..MappaMuveletek::valodi()
        };

        let eredmeny = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek);

        let marado = if bukik {
            hiba_szovege(eredmeny)?;
            assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
            minta.forras.clone()
        } else {
            let kesz = eredmeny?;
            assert_eq!(kesz.maradek, None);
            let szulo = minta.forras.parent().ok_or("nincs szülő")?;
            assert_eq!(nevek(szulo)?, ["Cél mappa"]);
            kesz.uj
        };
        assert_eq!(fa(&marado)?, elotte);
        let almappa = marado.join("Almappa");
        assert_eq!(fs::metadata(&almappa)?.permissions().mode() & 0o777, 0o555);
        assert_eq!(mtime(&almappa)?, ido);
        fs::set_permissions(&almappa, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linken_at_elert_ismert_mappa_is_vedett() -> Eredmeny {
    let minta = minta()?;
    let link = minta.cel.join("Képek");
    std::os::unix::fs::symlink(&minta.forras, &link)?;
    let vedett = Vedett::uj(None, vec![link.clone()]).feloldottal();

    assert!(vedett.vedett(&link));
    assert!(vedett.vedett(&fs::canonicalize(&minta.forras)?));
    let hiba = hiba_szovege(mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &vedett,
        &MappaMuveletek::valodi(),
    ))?;
    assert_eq!(hiba, "Rendszermappa nem helyezhető át.");
    Ok(())
}

#[test]
fn a_hibakod_egyszer_szerepel_az_uzenetben() {
    let kod = if cfg!(windows) { 33 } else { 30 };
    let hiba = super::sikertelen(&io::Error::from_raw_os_error(kod), Path::new("x"));
    assert!(!hiba.contains("os error"), "{hiba}");
    assert_eq!(hiba.matches(&kod.to_string()).count(), 1, "{hiba}");
    #[cfg(windows)]
    {
        // a másik meghajtó hibája (ERROR_NOT_SAME_DEVICE) indítja a másolást
        let masik = io::Error::from_raw_os_error(17);
        assert_eq!(masik.kind(), io::ErrorKind::CrossesDevices);
    }
}

#[test]
fn sikertelen_forrastorles_utan_a_masolat_a_celban_marad() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        torol_fa: &|_| Err(io::Error::from(io::ErrorKind::PermissionDenied)),
        ..MappaMuveletek::valodi()
    };

    let kesz = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    // a PicasaPy itt a másolatot is törli, és minden kép elvész: mi megtartjuk
    assert_eq!(fa(&kesz.uj)?, elotte);
    assert!(!minta.forras.exists());
    let maradek = kesz.maradek.ok_or("a megmaradt mappát meg kell nevezni")?;
    assert_eq!(fa(&maradek)?, elotte);
    Ok(())
}

#[test]
fn mas_hiba_utan_nincs_masolas() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let muveletek = MappaMuveletek {
        atnevez: &|_, _| Err(io::Error::from(io::ErrorKind::PermissionDenied)),
        masol: &|_, _| Err(io::Error::other("nem hívható")),
        ..MappaMuveletek::valodi()
    };

    let hiba = hiba_szovege(mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &nincs_vedett(),
        &muveletek,
    ))?;

    assert!(hiba.contains("Engedély megtagadva"), "{hiba}");
    assert_eq!(fa(&minta.forras)?, elotte);
    assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
    Ok(())
}

/// Windowson a mappa egyik fájljának olvasása közben az átnevezés hozzáférési hibával tér vissza.
#[test]
fn a_rovid_zarolast_az_athelyezes_megvarja() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let hivasok = std::cell::Cell::new(0);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        hivasok.set(hivasok.get() + 1);
        if hivasok.get() < 4 {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        fs::rename(honnan, hova)
    };
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    let kesz = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    assert_eq!(hivasok.get(), 4);
    assert_eq!(fa(&kesz.uj)?, elotte);
    assert!(!minta.forras.exists());
    Ok(())
}

/// A valódi Windows-zárolás: egy nyitva tartott képfájl mellett az áthelyezés megvárja a bezárást.
#[test]
fn a_nyitott_kep_bezarasa_utan_a_mappa_atkerul() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let nyitott = fs::File::open(minta.forras.join("a.jpg"))?;
    let zaro = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        drop(nyitott);
    });

    let kesz = mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &nincs_vedett(),
        &MappaMuveletek::valodi(),
    );
    zaro.join().map_err(|_| "a záró szál elbukott")?;

    assert_eq!(fa(&kesz?.uj)?, elotte);
    Ok(())
}

#[test]
fn a_korabbi_ideiglenes_mappa_nem_torlodik() -> Eredmeny {
    let minta = minta()?;
    // egy korábbi, félbeszakadt kör maradéka lehet az egyetlen példány
    let regi = minta.cel.join(".Nyári képek.athelyezes").join("x.jpg");
    iras(&regi, b"regi maradek")?;
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    assert_eq!(fs::read(regi)?, b"regi maradek");
    Ok(())
}

#[test]
fn a_hibaesetek_a_picasapy_sorrendjeben_es_szovegevel_allnak_meg() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let szulo = minta.forras.parent().ok_or("nincs szülő")?.to_path_buf();
    let foglalt = minta.cel.join("Nyári képek");
    let nincs = minta.cel.join("nincs");
    let muveletek = MappaMuveletek::valodi();
    let hiba = |forras: &Path, cel: &Path, vedett: &Vedett| {
        hiba_szovege(mappat_athelyez(forras, cel, vedett, &muveletek))
    };
    let szabad = nincs_vedett();

    assert_eq!(
        hiba(&nincs, &minta.cel, &szabad)?,
        format!("A mappa nem található: {}", nincs.display())
    );
    assert_eq!(
        hiba(
            &minta.forras,
            &nincs,
            &Vedett::uj(None, vec![minta.forras.clone()])
        )?,
        "Rendszermappa nem helyezhető át."
    );
    assert_eq!(
        hiba(&minta.forras, &nincs, &szabad)?,
        format!("A célmappa nem található: {}", nincs.display())
    );
    assert_eq!(
        hiba(&minta.forras, &szulo, &szabad)?,
        "A mappa már ebben a célmappában van."
    );
    for cel in [minta.forras.clone(), minta.forras.join("Almappa")] {
        assert_eq!(
            hiba(&minta.forras, &cel, &szabad)?,
            "A mappa nem helyezhető át önmagába."
        );
    }
    fs::write(&foglalt, b"foglalt")?;
    assert_eq!(
        hiba(&minta.forras, &minta.cel, &szabad)?,
        "Ilyen nevű mappa már létezik a célmappában."
    );
    assert_eq!(fs::read(&foglalt)?, b"foglalt");
    assert_eq!(fa(&minta.forras)?, elotte);
    Ok(())
}

#[cfg(unix)]
#[test]
fn irasvedett_forras_szulo_eseten_egy_kep_sem_vesz_el() -> Eredmeny {
    use std::os::unix::fs::PermissionsExt;
    let minta = minta()?;
    let zart = minta.forras.parent().ok_or("nincs szülő")?.join("zárt");
    let forras = zart.join("Képek");
    iras(&forras.join("a.jpg"), b"elso kep")?;
    fs::set_permissions(&zart, fs::Permissions::from_mode(0o555))?;

    let eredmeny = mappat_athelyez(
        &forras,
        &minta.cel,
        &nincs_vedett(),
        &MappaMuveletek::valodi(),
    );
    fs::set_permissions(&zart, fs::Permissions::from_mode(0o755))?;

    // rendszergazdaként a jogosultság nem akadály: ott a művelet sikerül
    match eredmeny {
        Ok(kesz) => assert_eq!(fs::read(kesz.uj.join("a.jpg"))?, b"elso kep"),
        Err(hiba) => {
            // a futtatott PicasaPy szerint a hiba a forrás útját nevezi meg
            let ut = format!("Engedély megtagadva: '{}'", forras.display());
            assert!(hiba.contains(&ut), "{hiba}");
            assert_eq!(fs::read(forras.join("a.jpg"))?, b"elso kep");
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_jelkepes_link_is_atmegy_mas_meghajtora_a_celpontja_marad() -> Eredmeny {
    let minta = minta()?;
    let kulso = minta.cel.parent().ok_or("nincs szülő")?.join("külső.jpg");
    fs::write(&kulso, b"kulso tartalom")?;
    std::os::unix::fs::symlink(&kulso, minta.forras.join("link.jpg"))?;
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    let kesz = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    assert_eq!(fs::read_link(kesz.uj.join("link.jpg"))?, kulso);
    assert_eq!(fs::read(&kulso)?, b"kulso tartalom");
    Ok(())
}

#[test]
fn a_vedett_mappak_a_picasapy_meresevel_egyeznek() {
    let home = PathBuf::from("/h/u");
    let kepek = home.join("Pictures");
    let vedett = Vedett::uj(
        Some(home.clone()),
        vec![kepek.clone(), PathBuf::from("/usr/share")],
    );
    for ut in ["/", "/usr", "/var", "/tmp", "/home", "/usr/share", "/USR"] {
        assert!(vedett.vedett(Path::new(ut)), "{ut} védett");
    }
    assert!(vedett.vedett(&home));
    assert!(vedett.vedett(&kepek));
    assert!(vedett.vedett(&kepek.join(".")));
    for ut in [
        PathBuf::from("/media"),
        kepek.join("nyár"),
        home.join(".config"),
        home.join("Downloads"),
    ] {
        assert!(!vedett.vedett(&ut), "{} mozgatható", ut.display());
    }
}

#[test]
fn az_xdg_mappak_a_beallitasfajlbol_vagy_az_alapnevekbol_jonnek() {
    let home = Path::new("/h/u");
    // csak a teljes útvonal érvényes, és Windowson ahhoz meghajtó is kell
    let asztal = if cfg!(windows) {
        "D:/adat/Asztal"
    } else {
        "/adat/Asztal"
    };
    let fajl =
        format!("# komment\nXDG_PICTURES_DIR=\"$HOME/Képek\"\nXDG_DESKTOP_DIR=\"{asztal}\"\n");
    let mappak = super::vedett::xdg_mappak(home, &fajl);
    assert!(mappak.contains(&home.join("Képek")));
    assert!(mappak.contains(&PathBuf::from(asztal)));
    for nev in ["Documents", "Music", "Videos"] {
        assert!(mappak.contains(&home.join(nev)), "{nev}");
    }
    assert!(!mappak.contains(&home.join("Pictures")));
}

#[test]
fn a_figyelo_atirt_emleke_utan_az_athelyezes_nem_valtozas() -> Eredmeny {
    let minta = minta()?;
    let alap = minta.cel.parent().ok_or("nincs szülő")?.to_path_buf();
    // a céloldalon is kell kép, hogy a célmappa a listában legyen
    iras(&minta.cel.join("z.jpg"), b"cel kepe")?;
    let mut elozo = pr_scan::fa_beolvas_kizarasokkal(&alap, &[]);
    let mut gyoker = minta.forras.clone();
    let mut ismert = std::collections::HashSet::from([minta.forras.join("Almappa")]);

    let kesz = mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &nincs_vedett(),
        &MappaMuveletek::valodi(),
    )?;
    let mut sor = vec![(minta.forras.clone(), kesz.uj.clone())];
    figyelo_atirasa(&mut sor, &mut gyoker, &mut elozo, &mut ismert);

    let most = pr_scan::fa_beolvas_kizarasokkal(&alap, &[]);
    let valtozas = pr_scan::kulonbseg(&elozo, &most);
    assert!(valtozas.ures(), "{valtozas:?}");
    assert_eq!(gyoker, kesz.uj);
    assert!(ismert.contains(&kesz.uj.join("Almappa")));
    assert!(sor.is_empty());
    Ok(())
}

#[test]
fn irhatatlan_cel_eseten_az_uzenet_a_masolat_utjat_nevezi_meg() -> Eredmeny {
    let minta = minta()?;
    let elotte = fa(&minta.forras)?;
    let cel = minta.cel.clone();
    // az átnevezés elbukik, és a célba már írni sem lehet; rendszergazdaként a jogosultság nem
    // akadály, ezért a célmappa tűnik el
    let atnevez = |_: &Path, _: &Path| -> io::Result<()> {
        fs::remove_dir(&cel)?;
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    };
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    let hiba = hiba_szovege(mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &nincs_vedett(),
        &muveletek,
    ))?;

    // a PicasaPy mérése: az írásvédett célnál a másolat útja áll a szövegben
    let masolat = minta.cel.join(".Nyári képek.athelyezes");
    assert!(hiba.contains(&format!("'{}'", masolat.display())), "{hiba}");
    assert_eq!(fa(&minta.forras)?, elotte, "a forrás sértetlen");
    Ok(())
}

#[test]
fn a_rendszerhibak_oka_magyarul_jelenik_meg() {
    let uzenet = |hiba: io::Error| super::sikertelen(&hiba, Path::new("x"));
    // a glibc magyar fordítása, ahogy a PicasaPy `OSError` szövege mutatja
    #[cfg(target_os = "linux")]
    for (kod, ok) in [
        (5, "Kimeneti/bemeneti hiba"),
        (16, "Az eszköz vagy erőforrás foglalt"),
        (28, "Nincs több hely a lemezen"),
        (30, "Írásvédett fájlrendszer"),
        (36, "Túl hosszú fájlnév"),
        (40, "Túl sok szimbolikus link"),
        (122, "Lemezkvóta túllépve"),
    ] {
        let szoveg = uzenet(io::Error::from_raw_os_error(kod));
        let vart = format!("[Errno {kod}] {ok}: 'x'");
        assert!(szoveg.contains(&vart), "{szoveg}");
    }
    for (fajta, ok) in [
        (io::ErrorKind::NotFound, "Nincs ilyen fájl vagy könyvtár"),
        (io::ErrorKind::PermissionDenied, "Engedély megtagadva"),
        (io::ErrorKind::ReadOnlyFilesystem, "Írásvédett fájlrendszer"),
        (io::ErrorKind::StorageFull, "Nincs több hely a lemezen"),
        (
            io::ErrorKind::ResourceBusy,
            "Az eszköz vagy erőforrás foglalt",
        ),
        (io::ErrorKind::TimedOut, "Időtúllépés"),
    ] {
        let szoveg = uzenet(io::Error::from(fajta));
        assert!(szoveg.contains(ok), "{szoveg}");
    }
    let ismeretlen = uzenet(io::Error::from_raw_os_error(9999));
    assert!(
        ismeretlen.contains("ismeretlen rendszerhiba"),
        "{ismeretlen}"
    );
    // a program saját, magyar oka változatlan
    let sajat = uzenet(io::Error::other("a másolat nem egyezik a forrással"));
    assert!(
        sajat.contains("a másolat nem egyezik a forrással"),
        "{sajat}"
    );
}

#[test]
fn mas_meghajtora_a_mappak_ideje_is_atmegy() -> Eredmeny {
    let minta = minta()?;
    let almappa = mtime(&minta.forras.join("Almappa"))?;
    let gyoker = mtime(&minta.forras)?;
    // a másolat mappái ennél később készülnek: eltérne, ha az idő nem menne át
    std::thread::sleep(std::time::Duration::from_millis(50));
    let atnevez = masik_meghajto(&minta.forras, &minta.cel);
    let muveletek = MappaMuveletek {
        atnevez: &atnevez,
        ..MappaMuveletek::valodi()
    };

    let kesz = mappat_athelyez(&minta.forras, &minta.cel, &nincs_vedett(), &muveletek)?;

    assert_eq!(mtime(&kesz.uj.join("Almappa"))?, almappa);
    assert_eq!(mtime(&kesz.uj)?, gyoker);
    Ok(())
}

#[test]
fn az_atnevezett_mappa_minden_tartalommal_az_uj_neven_all() -> Eredmeny {
    let m = minta()?;
    let elotte = fa(&m.forras)?;
    let cel = m.forras.with_file_name("Téli képek");

    mappat_atnevez(&m.forras, &cel, &MappaMuveletek::valodi())?;

    assert!(!m.forras.exists());
    assert_eq!(fa(&cel)?, elotte);
    Ok(())
}

#[test]
fn a_csak_kis_es_nagybetuben_elteres_is_atnevez_es_nem_hagy_koztes_mappat() -> Eredmeny {
    let m = minta()?;
    let szulo = m.forras.parent().ok_or("nincs szülő")?.to_path_buf();
    let cel = szulo.join("NYÁRI KÉPEK");

    mappat_atnevez(&m.forras, &cel, &MappaMuveletek::valodi())?;

    assert_eq!(nevek(&szulo)?, ["Cél mappa", "NYÁRI KÉPEK"]);
    Ok(())
}

#[test]
fn a_sikertelen_atnevezes_hibaja_a_picasapy_szovege_es_a_forras_ep() -> Eredmeny {
    let m = minta()?;
    let elotte = fa(&m.forras)?;
    let tilt = |_: &Path, _: &Path| Err(io::Error::from(io::ErrorKind::PermissionDenied));
    let muveletek = MappaMuveletek {
        atnevez: &tilt,
        ..MappaMuveletek::valodi()
    };
    let cel = m.forras.with_file_name("Téli képek");

    let hiba = mappat_atnevez(&m.forras, &cel, &muveletek);

    assert!(
        hiba.as_ref()
            .is_err_and(|h| h.starts_with("A mappa átnevezése nem sikerült: ")),
        "{hiba:?}"
    );
    assert_eq!(fa(&m.forras)?, elotte);
    Ok(())
}
