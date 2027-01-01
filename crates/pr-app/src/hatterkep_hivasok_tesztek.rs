//! A Windows- és a Linux-ág hívásai a cserélhető rétegen (#930): sikertelen hívás, 15
//! másodperces korlát, és az előző `swaybg` leállása.

use super::*;
use std::cell::RefCell;

/// Egy rögzített hívás: a parancs, a korlát és az átadott környezeti érték.
struct Hivas {
    parancs: Vec<String>,
    korlat: Duration,
    kornyezet: Option<(String, PathBuf)>,
}

/// Naplózó helyettesítő: minden eszköz megvan, a siker a kapott jelző.
struct Naplozo {
    siker: bool,
    hivasok: RefCell<Vec<Hivas>>,
    inditasok: RefCell<Vec<Vec<String>>>,
    keresesek: RefCell<Vec<String>>,
}

impl Naplozo {
    fn uj(siker: bool) -> Self {
        Self {
            siker,
            hivasok: RefCell::default(),
            inditasok: RefCell::default(),
            keresesek: RefCell::default(),
        }
    }
}

impl Hivo for Naplozo {
    fn letezik(&self, nev: &str) -> bool {
        self.keresesek.borrow_mut().push(nev.to_owned());
        true
    }
    fn futtat(
        &self,
        parancs: &[String],
        korlat: Duration,
        kornyezet: Option<(&str, &Path)>,
    ) -> bool {
        self.hivasok.borrow_mut().push(Hivas {
            parancs: parancs.to_vec(),
            korlat,
            kornyezet: kornyezet.map(|(nev, ertek)| (nev.to_owned(), ertek.to_path_buf())),
        });
        self.siker
    }
    fn futva_marad(&self, parancs: &[String]) -> bool {
        self.inditasok.borrow_mut().push(parancs.to_vec());
        self.siker
    }
}

#[test]
fn a_windows_hivas_15_masodperces_es_a_kudarca_nem_siker() {
    let bmp = Path::new("kepek").join("picasabackground.bmp");
    for (siker, vart) in [(true, Some("windows")), (false, None)] {
        let naplo = Naplozo::uj(siker);
        assert_eq!(beallitas_hivoval(&bmp, true, "GNOME", &naplo), vart);
        let hivasok = naplo.hivasok.borrow();
        assert_eq!(hivasok.len(), 1, "a Windows-ág egyetlen hívás");
        let hivas = &hivasok[0];
        assert_eq!(
            hivas.parancs[..3],
            ["powershell.exe", "-NoProfile", "-Command"]
        );
        assert_eq!(hivas.parancs[3], windows_szoveg());
        assert_eq!(hivas.korlat, Duration::from_secs(15));
        assert_eq!(
            hivas.kornyezet,
            Some(("PICARUST_HATTERKEP_UT".to_owned(), bmp.clone()))
        );
        assert!(
            naplo.keresesek.borrow().is_empty(),
            "Windowson nem keresünk Linux-eszközt"
        );
    }
}

#[test]
fn a_linux_hivasok_15_masodpercesek_es_a_kudarc_nem_siker() {
    let bmp = Path::new("kepek").join("picasabackground.bmp");
    let kudarc = Naplozo::uj(false);
    assert_eq!(beallitas_hivoval(&bmp, false, "GNOME", &kudarc), None);
    let hivasok = kudarc.hivasok.borrow();
    let programok: Vec<&str> = hivasok.iter().map(|h| h.parancs[0].as_str()).collect();
    assert_eq!(programok, ["gsettings", "xfconf-query", "feh"]);
    assert!(hivasok
        .iter()
        .all(|h| h.korlat == Duration::from_secs(15) && h.kornyezet.is_none()));

    let siker = Naplozo::uj(true);
    assert_eq!(
        beallitas_hivoval(&bmp, false, "GNOME", &siker),
        Some("gsettings")
    );
    assert_eq!(siker.hivasok.borrow().len(), 3, "a gsettings három hívása");
}

#[test]
fn a_wlroots_ag_a_swaybgot_hatterben_inditja_es_a_kudarca_nem_siker() {
    let bmp = Path::new("kepek").join("picasabackground.bmp");
    for (siker, vart) in [(true, Some("swaybg")), (false, None)] {
        let naplo = Naplozo::uj(siker);
        assert_eq!(
            beallitas_hivoval(&bmp, false, "labwc:wlroots", &naplo),
            vart
        );
        assert_eq!(naplo.inditasok.borrow().len(), 1);
        assert!(
            naplo.hivasok.borrow().is_empty(),
            "a swaybg nem időkorlátos parancs"
        );
    }
}

/// A folyamat a leállítás és a begyűjtés után eltűnik a `/proc` alól.
#[cfg(target_os = "linux")]
#[test]
fn az_uj_swaybg_leallitja_az_elozot_a_sikertelen_nem() -> Result<(), String> {
    let tar: Mutex<Option<Child>> = Mutex::new(None);
    let marado = ["sleep".to_owned(), "30".to_owned()];
    let azonosito = |tar: &Mutex<Option<Child>>| {
        tar.lock()
            .map_err(|hiba| hiba.to_string())?
            .as_ref()
            .map(Child::id)
            .ok_or_else(|| "nincs eltett folyamat".to_owned())
    };
    let el = |id: u32| Path::new("/proc").join(id.to_string()).exists();

    assert!(swaybg_inditasa_tarba(&marado, &tar));
    let elso = azonosito(&tar)?;
    assert!(el(elso), "az első példány nem fut");
    assert!(!swaybg_inditasa_tarba(&["false".to_owned()], &tar));
    assert!(el(elso), "a sikertelen indítás leállította a régit");
    assert_eq!(azonosito(&tar)?, elso);
    assert!(swaybg_inditasa_tarba(&marado, &tar));
    assert!(!el(elso), "az előző swaybg tovább fut");

    let utolso = tar.lock().map_err(|hiba| hiba.to_string())?.take();
    if let Some(mut folyamat) = utolso {
        folyamat.kill().map_err(|hiba| hiba.to_string())?;
        folyamat.wait().map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

/// Valódi PowerShell folyamat a windowsos CI-n: a típus betöltése és a
/// környezeti út átadása siker, a hibás szöveg kudarc, a beakadt hívást a
/// 15 másodperces korlát állítja le. A háttérképet egyik sem írja át, mert
/// a beállítási rész nem fut, csak a típus betöltése.
#[cfg(windows)]
#[test]
fn a_powershell_hivas_valodi_folyamattal_es_korlattal() {
    let bmp = Path::new("kepek").join("picasabackground.bmp");
    let kornyezet = Some(("PICARUST_HATTERKEP_UT", bmp.as_path()));
    let jo = windows_parancs(format!(
        "$ErrorActionPreference = 'Stop'; {} \
         if ($env:PICARUST_HATTERKEP_UT -ne '{}') {{ exit 2 }}",
        windows_tipus(),
        bmp.display()
    ));
    assert!(
        parancs_futtatasa_kornyezettel(&jo, HIVAS_KORLAT, kornyezet),
        "a típus betöltése vagy a környezeti út átadása nem sikerült"
    );
    let hibas = windows_parancs("throw 'hiba'".to_owned());
    assert!(
        !parancs_futtatasa_kornyezettel(&hibas, HIVAS_KORLAT, kornyezet),
        "a sikertelen hívás sikernek látszik"
    );
    let lassu = windows_parancs("Start-Sleep -Seconds 60".to_owned());
    let kezdet = std::time::Instant::now();
    assert!(
        !parancs_futtatasa_kornyezettel(&lassu, HIVAS_KORLAT, kornyezet),
        "a beakadt hívás nem állt le"
    );
    let eltelt = kezdet.elapsed();
    assert!(
        eltelt >= Duration::from_secs(15),
        "a korlát 15 másodpercnél hamarabb állított le: {eltelt:?}"
    );
    assert!(
        eltelt < Duration::from_secs(30),
        "a korlát nem állította le időben: {eltelt:?}"
    );
}
