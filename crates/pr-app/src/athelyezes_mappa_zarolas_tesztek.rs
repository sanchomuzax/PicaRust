//! A mappa átnevezésének és áthelyezésének zárolási próbái (#937), valódi várakozás nélkül.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::vedett::Vedett;
use super::{mappat_athelyez, mappat_atnevez, MappaMuveletek};
use crate::kepernyokep::racs_tesztek::TesztMappa;

type Eredmeny = Result<(), Box<dyn std::error::Error>>;

struct Minta {
    _alap: TesztMappa,
    forras: PathBuf,
    cel: PathBuf,
}

fn minta() -> Result<Minta, Box<dyn std::error::Error>> {
    let alap = TesztMappa::uj("mappa-zarolas")?;
    let forras = alap.0.join("Nyári képek");
    fs::create_dir_all(&forras)?;
    fs::write(forras.join("a.jpg"), b"elso kep")?;
    fs::write(forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    fs::write(forras.join("c.jpg"), b"harmadik")?;
    let cel = alap.0.join("Cél mappa");
    fs::create_dir(&cel)?;
    Ok(Minta {
        _alap: alap,
        forras,
        cel,
    })
}

fn nevek(mappa: &Path) -> io::Result<Vec<String>> {
    let mut nevek = fs::read_dir(mappa)?
        .map(|elem| elem.map(|elem| elem.file_name().to_string_lossy().into_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    nevek.sort();
    Ok(nevek)
}

fn hiba_szovege<T: std::fmt::Debug>(eredmeny: Result<T, String>) -> Result<String, String> {
    match eredmeny {
        Ok(k) => Err(format!("hibát vártunk: {k:?}")),
        Err(h) => Ok(h),
    }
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

fn muveletek<'a>(
    atnevez: &'a dyn Fn(&Path, &Path) -> io::Result<()>,
    varakozas: &'a dyn Fn(Duration),
    windows_ag: bool,
) -> MappaMuveletek<'a> {
    MappaMuveletek {
        atnevez,
        varakozas,
        windows_ag,
        ..MappaMuveletek::valodi()
    }
}

#[test]
fn windowson_az_5_32_33_kod_utan_ujraprobal_fel_masodperc_mulva() -> Eredmeny {
    for kod in [5, 32, 33] {
        let minta = minta()?;
        let cel = minta.forras.with_file_name("Új név");
        let hivasok = Cell::new(0);
        let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
            hivasok.set(hivasok.get() + 1);
            if hivasok.get() == 1 {
                return Err(io::Error::from_raw_os_error(kod));
            }
            fs::rename(honnan, hova)
        };
        let varasok = RefCell::new(Vec::new());
        let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
        let muveletek = muveletek(&atnevez, &varakozas, true);
        mappat_atnevez(&minta.forras, &cel, &muveletek)?;
        assert_eq!(hivasok.get(), 2, "{kod}-ös kód");
        assert_eq!(*varasok.borrow(), [Duration::from_millis(500)]);
        assert_eq!(fs::read(cel.join("a.jpg"))?, b"elso kep");
        assert!(!minta.forras.exists());
    }
    Ok(())
}

#[test]
fn windowson_ot_masodperc_utan_megall_a_kiserletezes() -> Eredmeny {
    let minta = minta()?;
    let cel = minta.forras.with_file_name("Új név");
    let hivasok = Cell::new(0);
    let atnevez = |_: &Path, _: &Path| -> io::Result<()> {
        hivasok.set(hivasok.get() + 1);
        Err(io::Error::from_raw_os_error(5))
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, true);
    let hiba = hiba_szovege(mappat_atnevez(&minta.forras, &cel, &muveletek))?;
    // az első kísérlet és tíz újrapróba, fél másodperces várakozásokkal
    assert_eq!(hivasok.get(), 11);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(500); 10]);
    assert!(hiba.contains("A mappa átnevezése nem sikerült"), "{hiba}");
    assert_eq!(fs::read(minta.forras.join("a.jpg"))?, b"elso kep");
    assert!(!cel.exists());
    Ok(())
}

/// A PicasaPy `test_rename_folder_ujraprobalas_7153.py` esete: az első zárolás után más hibánál is
/// tart a kísérletezés, és az utolsó hiba látszik.
#[test]
fn windowson_zarolas_utan_mas_hibanal_is_probalkozik_es_az_utolso_hibat_adja() -> Eredmeny {
    let minta = minta()?;
    let cel = minta.forras.with_file_name("Új név");
    let hivasok = Cell::new(0);
    let atnevez = |_: &Path, _: &Path| -> io::Result<()> {
        hivasok.set(hivasok.get() + 1);
        let kod = if hivasok.get() == 1 { 5 } else { 9999 };
        Err(io::Error::from_raw_os_error(kod))
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, true);
    let hiba = hiba_szovege(mappat_atnevez(&minta.forras, &cel, &muveletek))?;
    assert_eq!(hivasok.get(), 11);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(500); 10]);
    assert!(hiba.contains("9999"), "az utolsó hiba látszik: {hiba}");
    assert!(minta.forras.is_dir());
    Ok(())
}

#[test]
fn windowson_mas_elso_hibanal_egyetlen_kiserlet_van() -> Eredmeny {
    let minta = minta()?;
    let cel = minta.forras.with_file_name("Új név");
    let hivasok = Cell::new(0);
    let atnevez = |_: &Path, _: &Path| -> io::Result<()> {
        hivasok.set(hivasok.get() + 1);
        Err(io::Error::from_raw_os_error(9999))
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, true);
    let hiba = hiba_szovege(mappat_atnevez(&minta.forras, &cel, &muveletek))?;
    assert_eq!(hivasok.get(), 1);
    assert!(varasok.borrow().is_empty());
    assert!(hiba.contains("9999"), "{hiba}");
    Ok(())
}

#[test]
fn linuxon_irasvedett_mappanal_nincs_ujraproba() -> Eredmeny {
    let minta = minta()?;
    let hivasok = Cell::new(0);
    let atnevez = |_: &Path, _: &Path| -> io::Result<()> {
        hivasok.set(hivasok.get() + 1);
        Err(io::Error::from_raw_os_error(13))
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, false);
    let hiba = hiba_szovege(mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &Vedett::uj(None, Vec::new()),
        &muveletek,
    ))?;
    assert_eq!(hivasok.get(), 1, "az első hiba azonnal megjelenik");
    assert!(varasok.borrow().is_empty());
    assert!(hiba.contains("13"), "{hiba}");
    // a 13-as kód szövege csak Linuxon ez, a Windows más táblázatból írja ki
    if cfg!(unix) {
        assert!(hiba.contains("Engedély megtagadva"), "{hiba}");
    }
    assert_eq!(fs::read(minta.forras.join("a.jpg"))?, b"elso kep");
    assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn linuxon_a_rovid_foglaltsagot_kivarja() -> Eredmeny {
    let minta = minta()?;
    let cel = minta.forras.with_file_name("Új név");
    let hivasok = Cell::new(0);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        hivasok.set(hivasok.get() + 1);
        if hivasok.get() == 1 {
            return Err(io::Error::from_raw_os_error(16));
        }
        fs::rename(honnan, hova)
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, false);
    mappat_atnevez(&minta.forras, &cel, &muveletek)?;
    assert_eq!(hivasok.get(), 2);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(100)]);
    assert!(cel.is_dir());
    Ok(())
}

#[test]
fn masik_meghajton_a_kesz_masolat_vegleges_neve_zarolas_utan_is_meglesz() -> Eredmeny {
    let minta = minta()?;
    let masik = masik_meghajto(&minta.forras, &minta.cel);
    let vegleges = Cell::new(0);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        // a kész másolat a célmappán belül kapja meg a végleges nevét
        if honnan.starts_with(&minta.cel) && hova.starts_with(&minta.cel) {
            vegleges.set(vegleges.get() + 1);
            if vegleges.get() < 3 {
                return Err(io::Error::from_raw_os_error(32));
            }
        }
        masik(honnan, hova)
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, true);
    let kesz = mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &Vedett::uj(None, Vec::new()),
        &muveletek,
    )?;
    assert_eq!(vegleges.get(), 3);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(500); 2]);
    assert_eq!(fs::read(kesz.uj.join("a.jpg"))?, b"elso kep");
    assert!(!minta.forras.exists());
    assert_eq!(nevek(&minta.cel)?, ["Nyári képek"]);
    Ok(())
}

#[test]
fn a_felretevo_atnevezes_zarolasat_is_kivarja() -> Eredmeny {
    let minta = minta()?;
    let masik = masik_meghajto(&minta.forras, &minta.cel);
    let felretevo = Cell::new(0);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        let felretett = hova
            .file_name()
            .is_some_and(|nev| nev.to_string_lossy().contains("athelyezes-torles"));
        if honnan == minta.forras && felretett {
            felretevo.set(felretevo.get() + 1);
            if felretevo.get() < 3 {
                return Err(io::Error::from_raw_os_error(33));
            }
        }
        masik(honnan, hova)
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, true);
    let kesz = mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &Vedett::uj(None, Vec::new()),
        &muveletek,
    )?;
    assert_eq!(felretevo.get(), 3);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(500); 2]);
    assert_eq!(kesz.maradek, None);
    assert_eq!(fs::read(kesz.uj.join("a.jpg"))?, b"elso kep");
    assert!(!minta.forras.exists());
    Ok(())
}

#[test]
fn a_sikertelen_athelyezes_visszagorgetese_zarolas_utan_is_meglesz() -> Eredmeny {
    let minta = minta()?;
    let masik = masik_meghajto(&minta.forras, &minta.cel);
    let visszagorgeto = Cell::new(0);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        let felretett = honnan
            .file_name()
            .is_some_and(|nev| nev.to_string_lossy().contains("athelyezes-torles"));
        if felretett && hova == minta.forras {
            visszagorgeto.set(visszagorgeto.get() + 1);
            if visszagorgeto.get() < 3 {
                return Err(io::Error::from_raw_os_error(32));
            }
        }
        // az egyeztetés után új kép érkezik a forrásba, ezért az áthelyezés visszagördül
        if !felretett && honnan != minta.forras {
            fs::write(minta.forras.join("uj.jpg"), b"kozben erkezett")?;
        }
        masik(honnan, hova)
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let muveletek = muveletek(&atnevez, &varakozas, true);
    let hiba = hiba_szovege(mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &Vedett::uj(None, Vec::new()),
        &muveletek,
    ))?;
    assert!(hiba.contains("a másolás közben megváltozott"), "{hiba}");
    assert_eq!(visszagorgeto.get(), 3);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(500); 2]);
    assert_eq!(fs::read(minta.forras.join("a.jpg"))?, b"elso kep");
    assert_eq!(fs::read(minta.forras.join("uj.jpg"))?, b"kozben erkezett");
    assert_eq!(nevek(&minta.cel)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_lemezmuvelet_kozben_megnyitott_nezo_zarolasat_kivarja() -> Eredmeny {
    let minta = minta()?;
    let masik = masik_meghajto(&minta.forras, &minta.cel);
    // a néző a másolás közben nyitja meg a képet, és a végleges név adása közben zárja be
    let nezo: RefCell<Option<fs::File>> = RefCell::new(None);
    let megnyilt = Cell::new(false);
    let masol = |honnan: &Path, hova: &Path| -> io::Result<()> {
        if honnan.ends_with("a.jpg") && nezo.borrow().is_none() {
            *nezo.borrow_mut() = Some(fs::File::open(honnan)?);
            megnyilt.set(true);
        }
        fs::copy(honnan, hova).map(|_| ())
    };
    let vegleges = Cell::new(0);
    let atnevez = |honnan: &Path, hova: &Path| -> io::Result<()> {
        if honnan.starts_with(&minta.cel) && hova.starts_with(&minta.cel) {
            vegleges.set(vegleges.get() + 1);
            if nezo.borrow().is_some() {
                if vegleges.get() == 2 {
                    nezo.borrow_mut().take();
                }
                return Err(io::Error::from_raw_os_error(32));
            }
        }
        masik(honnan, hova)
    };
    let varasok = RefCell::new(Vec::new());
    let varakozas = |ido: Duration| varasok.borrow_mut().push(ido);
    let mut muveletek = muveletek(&atnevez, &varakozas, true);
    muveletek.masol = &masol;
    let kesz = mappat_athelyez(
        &minta.forras,
        &minta.cel,
        &Vedett::uj(None, Vec::new()),
        &muveletek,
    )?;
    assert!(megnyilt.get(), "a néző a másolás közben nyílt meg");
    assert_eq!(vegleges.get(), 3);
    assert_eq!(*varasok.borrow(), [Duration::from_millis(500); 2]);
    assert_eq!(fs::read(kesz.uj.join("a.jpg"))?, b"elso kep");
    assert_eq!(nevek(&minta.cel)?, ["Nyári képek"]);
    Ok(())
}

/// A képek és a `.picasa.ini` tartalma, bájtra összevetve.
#[cfg(all(test, windows))]
fn tartalom(mappa: &Path) -> io::Result<Vec<Vec<u8>>> {
    ["a.jpg", "c.jpg", ".picasa.ini"]
        .iter()
        .map(|nev| fs::read(mappa.join(nev)))
        .collect()
}

/// Egy kép nyitva tartva a megadott megosztás mellett, és a közvetlen átnevezés hibakódja. A kódot az
/// állítás kiírja, így a próba hibájánál látszik, melyik hibát kell újrapróbálni.
#[cfg(all(test, windows))]
fn nyitott_kep(
    minta: &Minta,
    megosztas: u32,
) -> Result<(fs::File, Option<i32>), Box<dyn std::error::Error>> {
    use std::os::windows::fs::OpenOptionsExt;
    let nyitott = fs::OpenOptions::new()
        .read(true)
        .share_mode(megosztas)
        .open(minta.forras.join("a.jpg"))?;
    let kod = match fs::rename(&minta.forras, minta.cel.join("Nyári képek")) {
        Ok(()) => None,
        Err(hiba) => hiba.raw_os_error(),
    };
    assert!(
        matches!(kod, Some(5 | 32 | 33)),
        "megosztás={megosztas} raw_os_error={kod:?}"
    );
    Ok((nyitott, kod))
}

/// A valódi Windows-zárolás (#937): a nyitva tartott kép bezárása után az áthelyezés sikerül,
/// előbb megosztás nélkül, majd csak olvasási megosztás mellett nyitva a képet.
#[cfg(all(test, windows))]
#[test]
fn windowson_nyitott_kep_mellett_az_athelyezes_kivarja_a_bezarast() -> Eredmeny {
    for megosztas in [0, 1] {
        let minta = minta()?;
        let elotte = tartalom(&minta.forras)?;
        let (nyitott, kod) = nyitott_kep(&minta, megosztas)?;
        let (indul, indult) = std::sync::mpsc::channel();
        let zaro = std::thread::spawn(move || {
            // a zárolás az áthelyezés első kísérletétől még egy másodpercig él
            let _ = indult.recv();
            std::thread::sleep(Duration::from_secs(1));
            drop(nyitott);
        });
        let kezdet = std::time::Instant::now();
        indul.send(()).map_err(|h| h.to_string())?;
        let kesz = mappat_athelyez(
            &minta.forras,
            &minta.cel,
            &Vedett::uj(None, Vec::new()),
            &MappaMuveletek::valodi(),
        );
        zaro.join().map_err(|_| "a záró szál elbukott")?;
        let kesz = kesz?;
        assert!(
            kezdet.elapsed() >= Duration::from_secs(1),
            "az áthelyezés nem várta ki a bezárást"
        );
        assert_eq!(kesz.uj, minta.cel.join("Nyári képek"));
        assert_eq!(
            tartalom(&kesz.uj)?,
            elotte,
            "megosztás={megosztas} raw_os_error={kod:?}"
        );
        assert!(
            !minta.forras.exists(),
            "megosztás={megosztas} raw_os_error={kod:?}"
        );
        assert_eq!(nevek(&minta.cel)?, ["Nyári képek"]);
    }
    Ok(())
}

/// A valódi Windows-zárolás (#937): ha a kép végig nyitva marad, az áthelyezés hibát ad, a
/// forrás érintetlen, és félkész célmappa nem marad, megosztás nélkül és csak olvasási
/// megosztás mellett is.
#[cfg(all(test, windows))]
#[test]
fn windowson_vegig_nyitott_kep_mellett_a_forras_erintetlen_marad() -> Eredmeny {
    for megosztas in [0, 1] {
        let minta = minta()?;
        let elotte = tartalom(&minta.forras)?;
        let (nyitott, kod) = nyitott_kep(&minta, megosztas)?;
        let hiba = hiba_szovege(mappat_athelyez(
            &minta.forras,
            &minta.cel,
            &Vedett::uj(None, Vec::new()),
            &MappaMuveletek::valodi(),
        ))?;
        assert!(
            kod.is_some_and(|kod| hiba.contains(&format!("[WinError {kod}]"))),
            "megosztás={megosztas} raw_os_error={kod:?} hiba={hiba}"
        );
        // a megosztás nélkül nyitott képet a próba sem olvashatná
        drop(nyitott);
        assert_eq!(
            tartalom(&minta.forras)?,
            elotte,
            "megosztás={megosztas} raw_os_error={kod:?}"
        );
        assert_eq!(
            nevek(&minta.cel)?,
            Vec::<String>::new(),
            "megosztás={megosztas} raw_os_error={kod:?}"
        );
    }
    Ok(())
}
