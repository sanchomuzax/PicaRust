use std::path::Path;

use super::*;

fn sh(parancs: String) -> Program {
    Program::uj("sh", &["-c", &parancs])
}

/// Fájlba író és fájlból olvasó hamis vágólap: ugyanazt a programsort használja, mint a
/// valódi, a rendszer vágólapja nélkül.
pub(crate) fn hamis_vagolap(fajl: &Path) -> RendszerVagolap {
    let fajl = fajl.display();
    RendszerVagolap {
        szoveg: vec![sh(format!("cat > '{fajl}'"))],
        kep: vec![sh(format!("cat > '{fajl}'"))],
        fajl_iras: vec![sh(format!("cat > '{fajl}'"))],
        fajl_olvasas: vec![Olvaso {
            tipusok: Some(sh(format!(
                "test -s '{fajl}' && echo {FAJL_TIPUS} || {{ printf 'Nothing is copied\\n' >&2; exit 1; }}"
            ))),
            tartalom: sh(format!("cat '{fajl}'")),
        }],
        urites: vec![sh(format!(": > '{fajl}'"))],
        url_lista: true,
    }
}

fn probamappa(nev: &str) -> Result<PathBuf, String> {
    let mappa = std::env::temp_dir().join(format!("picarust-{nev}-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    Ok(mappa)
}

#[test]
fn a_hibakodos_program_utan_a_kovetkezo_jon() -> Result<(), String> {
    let mappa = probamappa("vagolap-hibakod")?;
    let cel = mappa.join("kapott");
    let programok = [
        Program::uj("picarust-nincs-ilyen-program", &[]),
        sh("cat > /dev/null; exit 3".to_owned()),
        sh(format!("cat > '{}'", cel.display())),
    ];
    sorban(&programok, "Őszi kép".as_bytes()).map_err(|hiba| hiba.to_string())?;
    let kapott = std::fs::read_to_string(&cel).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(kapott, "Őszi kép");
    Ok(())
}

#[test]
fn ha_minden_program_hibazik_a_hivo_megtudja() {
    let programok = [sh("exit 1".to_owned())];
    let hiba = sorban(&programok, b"x").map_err(|hiba| hiba.to_string());
    assert!(
        hiba.as_ref().is_err_and(|hiba| hiba.contains("hibakóddal")),
        "{hiba:?}"
    );
}

#[test]
fn az_ures_vagolap_hibakodos_olvasasa_ures_listat_ad() {
    for hibaszoveg in [
        "Nothing is copied",
        "No selection",
        "Error: target TARGETS not available",
    ] {
        let vagolap = RendszerVagolap {
            fajl_olvasas: vec![Olvaso {
                tipusok: Some(sh(format!("printf '%s\\n' '{hibaszoveg}' >&2; exit 1"))),
                tartalom: sh("exit 9".to_owned()),
            }],
            ..RendszerVagolap::default()
        };

        assert_eq!(vagolap.fajlok_olvas(), Some((Vec::new(), false)));
    }
}

/// Hibás olvasás után a másolt lista nem veszhet el: a hiba nem üres vágólap.
#[test]
fn a_hibas_olvasas_nem_ures_vagolap_es_a_kovetkezo_olvaso_jon() {
    let hibas = || Olvaso {
        tipusok: Some(sh("echo 'nincs kijelző' >&2; exit 1".to_owned())),
        tartalom: sh("exit 9".to_owned()),
    };
    let jo = Olvaso {
        tipusok: None,
        tartalom: sh("printf 'copy\nfile:///a.jpg'".to_owned()),
    };
    let olvasott = |fajl_olvasas| {
        RendszerVagolap {
            fajl_olvasas,
            ..RendszerVagolap::default()
        }
        .fajlok_olvas()
    };
    assert_eq!(olvasott(vec![hibas()]), None);
    assert_eq!(
        olvasott(vec![hibas(), jo]),
        Some((vec![PathBuf::from("/a.jpg")], false))
    );
}

#[test]
fn az_olvaso_segedprogram_c_teruleti_beallitast_kap() -> Result<(), String> {
    let program = sh("printf '%s' \"$LC_ALL\"".to_owned());
    let kapott = kimenet(&program, "").map_err(|hiba| hiba.to_string())?;

    assert_eq!(String::from_utf8_lossy(&kapott), "C");
    Ok(())
}

#[test]
fn a_fajllista_ekezetes_uttal_is_oda_vissza_ugyanaz() -> Result<(), String> {
    let mappa = probamappa("vagolap-lista")?;
    let kep = mappa.join("Nyári kép #1.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let vagolap = hamis_vagolap(&mappa.join("vagolap"));
    vagolap
        .fajlok_ir(&[kep.clone(), mappa.join("nincs.jpg")], true)
        .map_err(|hiba| hiba.to_string())?;
    let nyers = std::fs::read_to_string(mappa.join("vagolap")).map_err(|hiba| hiba.to_string())?;
    let olvasott = vagolap.fajlok_olvas();
    vagolap.urit().map_err(|hiba| hiba.to_string())?;
    let urites_utan = vagolap.fajlok_olvas();
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert!(nyers.starts_with("cut\nfile://"), "{nyers}");
    // a PicasaPy `QUrl.toString()` alakja: a `#` kódolt, a szóköz és az ékezet marad
    assert!(nyers.ends_with("/Nyári kép %231.jpg"), "{nyers}");
    assert_eq!(olvasott, Some((vec![kep], true)));
    assert_eq!(urites_utan, Some((Vec::new(), false)));
    Ok(())
}

/// Az el nem érhető fájl másolása után a beillesztés nem nyúlhat a korábban kivágott fájlokhoz.
#[test]
fn az_elerhetetlen_fajl_masolasa_a_regi_kivagast_nem_hagyja_fent() -> Result<(), String> {
    let mappa = probamappa("vagolap-elerhetetlen")?;
    let regi = mappa.join("regi.jpg");
    std::fs::write(&regi, b"kep").map_err(|hiba| hiba.to_string())?;
    let vagolap = hamis_vagolap(&mappa.join("vagolap"));
    vagolap
        .fajlok_ir(&[regi], true)
        .map_err(|hiba| hiba.to_string())?;
    let irt = vagolap.fajlok_ir(&[mappa.join("nincs.jpg")], false);
    let olvasott = vagolap.fajlok_olvas();
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(irt.map_err(|hiba| hiba.kind()), Err(ErrorKind::NotFound));
    assert_eq!(olvasott, Some((Vec::new(), false)));
    Ok(())
}

#[test]
fn az_url_lista_jelzes_nelkul_masolas() {
    let (utak, vagas) = fajllista("# megjegyzés\r\nfile:///k%C3%A9p.jpg\r\nhttp://x/y\r\n");
    assert_eq!(utak, [PathBuf::from("/kép.jpg")]);
    assert!(!vagas);
}

#[cfg(target_os = "linux")]
#[test]
fn linuxon_a_fajlvagolap_segedek_egy_tipust_kinalnak() {
    let rendszer = linux_programjai(false);
    assert_eq!(rendszer.fajl_iras.len(), 2);
    assert!(rendszer.fajl_iras.iter().all(|program| {
        program
            .argumentumok
            .iter()
            .any(|argumentum| argumentum == "x-special/gnome-copied-files")
    }));
}

/// A macOS-út is ezt a kódolt listát adja és olvassa: a név szélén álló szóköz, a sortörés és a
/// százalékjel sem veszhet el.
#[test]
fn a_szokozos_es_sortoreses_nevek_oda_vissza_ugyanazok() -> Result<(), String> {
    let mappa = probamappa("vagolap-nevek")?;
    let kepek = [" elol.jpg", "hatul ", "sor\ntores.jpg", "100%25?.jpg"].map(|nev| mappa.join(nev));
    for kep in &kepek {
        std::fs::write(kep, b"kep").map_err(|hiba| hiba.to_string())?;
    }
    let vagolap = hamis_vagolap(&mappa.join("vagolap"));
    let irt = vagolap.fajlok_ir(&kepek, true);
    let olvasott = vagolap.fajlok_olvas();
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    irt.map_err(|hiba| hiba.to_string())?;
    assert_eq!(olvasott, Some((kepek.to_vec(), true)));
    Ok(())
}

/// A két program közös jele: a Qt macOS-en ezen a néven teszi fel az `x-special/gnome-copied-files`
/// típust (`QMacMimeAny::utiForMime`). A szkript futását ez a próba nem méri.
#[test]
fn macos_en_a_kivagas_jele_a_qt_neven_megy_es_jon() {
    let qt_nev = format!("com.trolltech.anymime.{}", FAJL_TIPUS.replace('/', "--"));
    for szkript in [MACOS_FAJL_IRAS, MACOS_FAJL_OLVASAS] {
        assert!(szkript.contains(&format!("'{qt_nev}'")), "{szkript}");
        assert!(szkript.contains("'org.picasapy.file-op'"), "{szkript}");
    }
}

/// A menü gyors újranyitása: a futó lekérdezés alatt kért újabb nem veszhet el, különben a
/// Beillesztés a régi mappa szerint maradna szürke vagy élő.
#[test]
fn a_futo_menulekerdezes_alatt_kert_ujabb_is_lefut() {
    let mut allapot = RendszerAllapot::default();
    let (elso, masodik) = (PathBuf::from("/egy/a.jpg"), PathBuf::from("/ketto/b.jpg"));
    allapot.menu_olvasast_indit(Some(PathBuf::from("/egy")), vec![elso.clone()]);
    allapot.menu_olvasast_indit(Some(PathBuf::from("/ketto")), vec![masodik.clone()]);
    let hatarido = Instant::now() + Duration::from_secs(10);
    let mut kapott = Vec::new();
    while kapott.len() < 2 && Instant::now() < hatarido {
        match allapot.menu_olvasast_felvesz() {
            Some(eredmeny) => kapott.push((eredmeny.cel_ut, eredmeny.vizsgalt_utak)),
            None => std::thread::sleep(Duration::from_millis(5)),
        }
    }
    assert_eq!(
        kapott,
        [
            (Some(PathBuf::from("/egy")), vec![elso]),
            (Some(PathBuf::from("/ketto")), vec![masodik]),
        ]
    );
}

/// Ha a vágólap mindkét típust kínálja, a kivágást is vivő típus olvasása jön előbb,
/// mert a sima URL-listában nincs kivágás jelzés.
#[test]
fn mindket_tipusnal_a_kivagast_vivo_tipus_olvasodik() {
    let vagolap = RendszerVagolap {
        fajl_olvasas: vec![Olvaso {
            tipusok: Some(sh(format!(
                "printf '%s\\n%s\\n' '{URL_TIPUS}' '{FAJL_TIPUS}'"
            ))),
            tartalom: Program::uj(
                "sh",
                &[
                    "-c",
                    "if [ \"$0\" = 'x-special/gnome-copied-files' ]; then printf 'cut\\nfile:///a.jpg'; else printf 'copy\\nfile:///a.jpg'; fi",
                    TIPUS_JEL,
                ],
            ),
        }],
        ..RendszerVagolap::default()
    };
    assert_eq!(
        vagolap.fajlok_olvas(),
        Some((vec![PathBuf::from("/a.jpg")], true))
    );
}

/// Ha a sikeres beillesztés utáni ürítés hibázik, a rendszer vágólapján még a kivágott
/// lista áll, de a következő beillesztés nem használhatja újra.
#[test]
fn hibazo_urites_utan_a_regi_kivagas_nem_illesztodik_be_ujra() -> Result<(), String> {
    let mappa = probamappa("vagolap-hibazo-urites")?;
    let kep = mappa.join("kivagott.jpg");
    std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
    let mut vagolap = hamis_vagolap(&mappa.join("vagolap"));
    // program nélkül az ürítés hibát ad, a lista fent marad
    vagolap.urites = Vec::new();
    let mut allapot = RendszerAllapot {
        program: Some(Arc::new(vagolap)),
        ..RendszerAllapot::default()
    };

    allapot.fajlok_vagolapra(vec![kep.clone()], true);
    let olvasott = allapot
        .olvas()
        .ok_or_else(|| "nincs olvasó".to_owned())?
        .recv()
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(olvasott, Some((vec![kep.clone()], true)));

    allapot.urites_ha_sajat(std::slice::from_ref(&kep));
    // előbb a menü kérdez, utána a Ctrl+V kétszer: a régi kivágás egyiknél sem érvényes
    allapot.menu_olvasast_indit(None, Vec::new());
    let menu = loop {
        if let Some(eredmeny) = allapot.menu_olvasast_felvesz() {
            break eredmeny.olvasott;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert_eq!(menu, Some((Vec::new(), false)), "a menü lekérdezése");
    let mut olvas = || {
        allapot
            .olvas()
            .ok_or_else(|| "nincs olvasó".to_owned())?
            .recv()
            .map_err(|hiba| hiba.to_string())
    };
    for sorszam in 1..=2 {
        assert_eq!(
            olvas()?,
            Some((Vec::new(), false)),
            "a hibázó ürítés után a régi kivágás él, {sorszam}. olvasás"
        );
    }
    // más program új listája már érvényes
    let masik = mappa.join("masik.jpg");
    std::fs::write(&masik, b"kep").map_err(|hiba| hiba.to_string())?;
    hamis_vagolap(&mappa.join("vagolap"))
        .fajlok_ir(std::slice::from_ref(&masik), false)
        .map_err(|hiba| hiba.to_string())?;
    let kulso = olvas()?;
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    assert_eq!(kulso, Some((vec![masik], false)), "a külső lista elveszett");
    Ok(())
}

/// Ha a hiba pillanatában a vágólap sem olvasható, a később előkerülő régi lista akkor sem
/// érvényes; az azután feltett más lista igen.
#[test]
fn olvashatatlan_vagolap_utan_a_regi_lista_nem_ervenyes() {
    let lista = |nev: &str, vagas| Some((vec![PathBuf::from(nev)], vagas));
    let hiba = Mutex::new(Some(IrasHiba { maradt: None }));
    let ures = Some((Vec::new(), false));
    assert_eq!(ervenyes_lista(None, None, &hiba), ures);
    assert_eq!(ervenyes_lista(lista("/regi.jpg", true), None, &hiba), ures);
    assert_eq!(ervenyes_lista(lista("/regi.jpg", true), None, &hiba), ures);
    let uj = lista("/uj.jpg", false);
    assert_eq!(ervenyes_lista(uj.clone(), None, &hiba), uj);
}

#[cfg(target_os = "linux")]
fn hexa(bajtok: &[u8]) -> String {
    bajtok.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(target_os = "linux")]
fn fajl_iras_lista_kornyezettel(
    display: Option<&str>,
    wayland: Option<&str>,
) -> Result<Vec<(String, String)>, String> {
    let mappa = probamappa("vagolap-lista-env")?;
    let cel = mappa.join("lista.txt");
    let mut cmd = Command::new(std::env::current_exe().map_err(|h| h.to_string())?);
    cmd.arg("x11_es_wayland_programlista_sorrendje")
        .env("PICARUST_VAGOLAP_LISTA_FAJL", &cel);
    if let Some(v) = display {
        cmd.env("DISPLAY", v);
    } else {
        cmd.env_remove("DISPLAY");
    }
    if let Some(v) = wayland {
        cmd.env("WAYLAND_DISPLAY", v);
    } else {
        cmd.env_remove("WAYLAND_DISPLAY");
    }
    let kimenet = cmd.output().map_err(|h| h.to_string())?;
    let tartalom = std::fs::read_to_string(&cel).map_err(|h| h.to_string());
    let _ = std::fs::remove_dir_all(&mappa);
    if !kimenet.status.success() {
        return Err(String::from_utf8_lossy(&kimenet.stderr).into_owned());
    }
    Ok(tartalom?
        .lines()
        .filter_map(|s| {
            s.split_once('\t')
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
        })
        .collect())
}

#[cfg(target_os = "linux")]
#[test]
fn x11_es_wayland_programlista_sorrendje() -> Result<(), String> {
    if let Some(cel) = std::env::var_os("PICARUST_VAGOLAP_LISTA_FAJL") {
        let sorok: Vec<String> = rendszer_programjai()
            .fajl_iras
            .iter()
            .map(|p| {
                format!(
                    "{}\t{}",
                    p.nev,
                    p.argumentumok.first().map_or("", String::as_str)
                )
            })
            .collect();
        return std::fs::write(cel, sorok.join("\n")).map_err(|h| h.to_string());
    }
    fn parok(l: &[(String, String)]) -> Vec<(&str, &str)> {
        l.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect()
    }
    let x11 = [
        ("python3", "-c"),
        ("wl-copy", "--type"),
        ("xclip", "-selection"),
    ];
    let wayland = [("wl-copy", "--type"), ("xclip", "-selection")];
    assert_eq!(
        parok(&fajl_iras_lista_kornyezettel(Some(":99"), None)?),
        x11
    );
    assert_eq!(
        parok(&fajl_iras_lista_kornyezettel(Some(":99"), Some(""))?),
        x11
    );
    assert_eq!(
        parok(&fajl_iras_lista_kornyezettel(
            Some(":99"),
            Some("wayland-0")
        )?),
        wayland
    );
    assert_eq!(parok(&fajl_iras_lista_kornyezettel(None, None)?), wayland);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn tartalek_lanc_hianyzo_es_hibazo_elso_programnal() -> Result<(), String> {
    assert_eq!(
        linux_programjai(true).fajl_iras.first().map(|p| p.nev),
        Some("python3")
    );
    let mappa = probamappa("vagolap-tartalek")?;
    let kep = mappa.join("kep.jpg");
    std::fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    let cel = mappa.join("vagolap");
    for elso in [
        Program::uj("picarust-nincs-ilyen-python3", &[]),
        Program::uj("python3", &["-c", "import sys; sys.exit(1)"]),
    ] {
        let _ = std::fs::remove_file(&cel);
        let mut vagolap = hamis_vagolap(&cel);
        let tartalek = std::mem::replace(&mut vagolap.fajl_iras, vec![elso]);
        vagolap.fajl_iras.extend(tartalek);
        let mut allapot = RendszerAllapot {
            program: Some(Arc::new(vagolap)),
            ..RendszerAllapot::default()
        };
        allapot.fajlok_vagolapra(vec![kep.clone()], true);
        let olvasott = allapot
            .olvas()
            .ok_or_else(|| "nincs olvasó".to_owned())?
            .recv()
            .map_err(|h| h.to_string())?;
        assert_eq!(olvasott, Some((vec![kep.clone()], true)));
        let hiba = allapot.iras_hiba.lock();
        assert!(hiba.unwrap_or_else(PoisonError::into_inner).is_none());
    }
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn ket_tipus_tartalma_copy_es_cut_eseten_nem_ascii_fajlnevvel() -> Result<(), String> {
    let mappa = probamappa("vagolap-gtk4-mock")?;
    let repo = mappa.join("gi").join("repository");
    std::fs::create_dir_all(&repo).map_err(|h| h.to_string())?;
    std::fs::write(
        mappa.join("gi").join("__init__.py"),
        "require_version = lambda *a: None\n",
    )
    .map_err(|h| h.to_string())?;
    std::fs::write(
        repo.join("__init__.py"),
        r#"import os, time
class GLib:
    _idles = []
    class Bytes:
        def __init__(self, d): self.d = bytes(d)
        new = staticmethod(lambda d: GLib.Bytes(d))
    idle_add = staticmethod(lambda fn: GLib._idles.append(fn))
    class MainLoop:
        def __init__(self): self._f = True
        def quit(self): self._f = False
        def run(self):
            for fn in list(GLib._idles): fn()
            while self._f:
                if os.path.exists(os.environ['PICARUST_MOCK_ELVESZ']):
                    _C._l = False
                    for cb in list(_C._c): cb()
                time.sleep(0.01)
            open(os.environ['PICARUST_MOCK_KILEPETT'], 'wb').close()
class _C:
    _l, _c = True, []
    def set_content(self, p):
        open(os.environ['PICARUST_MOCK_LOG'], 'w').writelines(f'{m}:{d.hex()}\n' for m, d in p)
        return True
    is_local = lambda self: _C._l
    connect = lambda self, _, cb: _C._c.append(cb)
class X11Display:
    get_clipboard = lambda self: _C()
    connect = sync = lambda *a: None
class Gdk:
    class Display: get_default = staticmethod(X11Display)
    class ContentProvider:
        new_for_bytes = staticmethod(lambda m, b: (m, b.d))
        new_union = staticmethod(list)
class Gtk: init_check = staticmethod(lambda: True)
"#,
    )
    .map_err(|h| h.to_string())?;
    let url = file_url_szoveg(&mappa.join("Nyári kép ő #1.jpg"), UtSzabaly::Posix);
    for vagas in [false, true] {
        let muv = if vagas { "cut" } else { "copy" };
        let (log, elvesz, kilepett) = (
            mappa.join(format!("log-{muv}")),
            mappa.join(format!("elvesz-{muv}")),
            mappa.join(format!("kilepett-{muv}")),
        );
        let prog = Program::uj(
            "env",
            &[
                &format!("PYTHONPATH={}", mappa.display()),
                &format!("PICARUST_MOCK_LOG={}", log.display()),
                &format!("PICARUST_MOCK_ELVESZ={}", elvesz.display()),
                &format!("PICARUST_MOCK_KILEPETT={}", kilepett.display()),
                "python3",
                "-c",
                LINUX_X11_FAJL_IRAS,
            ],
        );
        let bemenet = format!("{muv}\n{url}");
        futtat(&prog, bemenet.as_bytes()).map_err(|h| h.to_string())?;
        let sorok = std::fs::read_to_string(&log).map_err(|h| h.to_string())?;
        assert_eq!(
            sorok.lines().collect::<Vec<_>>(),
            [
                format!("{FAJL_TIPUS}:{}", hexa(bemenet.as_bytes())),
                format!("{URL_TIPUS}:{}", hexa(format!("{url}\r\n").as_bytes())),
            ]
        );
        assert!(!kilepett.exists(), "a háttérfolyamatnak még élnie kell");
        std::fs::write(&elvesz, b"1").map_err(|h| h.to_string())?;
        let hatarido = Instant::now() + Duration::from_secs(3);
        while !kilepett.exists() && Instant::now() < hatarido {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(kilepett.exists(), "tulajdonvesztés után nem lépett ki");
    }
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
    Ok(())
}

/// Az elakadó háttérfolyamat nem tarthatja fel a tartalék láncot: a szülő magától kilép.
#[cfg(target_os = "linux")]
#[test]
fn az_elakado_vagolap_segedet_a_szulo_nem_varja_vegtelenul() -> Result<(), String> {
    let mappa = probamappa("vagolap-elakad")?;
    std::fs::create_dir_all(mappa.join("gi")).map_err(|h| h.to_string())?;
    std::fs::write(
        mappa.join("gi").join("__init__.py"),
        "import time\ntime.sleep(60)\n",
    )
    .map_err(|h| h.to_string())?;
    let kezdet = Instant::now();
    let mut gyerek = Command::new("python3")
        .args(["-c", LINUX_X11_FAJL_IRAS])
        .env("PYTHONPATH", &mappa)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|h| h.to_string())?;
    let mut be = gyerek.stdin.take().ok_or("nincs bemenet")?;
    std::io::Write::write_all(&mut be, b"copy\nfile:///a.jpg").map_err(|h| h.to_string())?;
    drop(be);
    let vege = gyerek.wait().map_err(|h| h.to_string())?;
    assert!(!vege.success(), "az elakadt segéd sikert jelzett");
    let eltelt = kezdet.elapsed();
    assert!(eltelt < Duration::from_secs(30), "{eltelt:?}");
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())
}

#[cfg(target_os = "linux")]
fn gtk3_vagolap_olvas() -> Result<(String, String, String), String> {
    let szkript = "import gi\ngi.require_version('Gtk','3.0'); gi.require_version('Gdk','3.0')\nfrom gi.repository import Gtk, Gdk\nGtk.init([])\nc = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)\nok, t = c.wait_for_targets()\nprint('TARGETS=' + (','.join(a.name() for a in (t or [])) if ok else ''))\nfor k, n in (('GNOME', 'x-special/gnome-copied-files'), ('URI', 'text/uri-list')):\n d = c.wait_for_contents(Gdk.Atom.intern(n, False))\n print(f'{k}=' + (d.get_data().hex() if d is not None else ''))\n";
    let kimenet = Command::new("python3")
        .args(["-c", szkript])
        .output()
        .map_err(|h| h.to_string())?;
    if !kimenet.status.success() {
        return Err(String::from_utf8_lossy(&kimenet.stderr).into_owned());
    }
    let ki = String::from_utf8_lossy(&kimenet.stdout);
    let mezo = |elo: &str| {
        ki.lines()
            .find_map(|s| s.strip_prefix(elo))
            .unwrap_or_default()
            .to_owned()
    };
    Ok((mezo("TARGETS="), mezo("GNOME="), mezo("URI=")))
}

#[cfg(target_os = "linux")]
#[test]
fn valodi_x11_vagolap_ket_formatuma_copy_es_cut_eseten() -> Result<(), String> {
    if std::env::var_os("PICARUST_XVFB_BELSO").is_none() {
        let van_xvfb = Command::new("sh")
            .args([
                "-c",
                "command -v xvfb-run >/dev/null && command -v Xvfb >/dev/null",
            ])
            .output()
            .is_ok_and(|k| k.status.success());
        // egy folyamat a GTK-ból csak egy kiadást kérhet, ezért a kettő külön futásban
        let van_gtk = ["4.0", "3.0"].iter().all(|verzio| {
            Command::new("python3")
                .args(["-c", &format!("import gi; gi.require_version('Gtk', '{verzio}'); from gi.repository import Gtk")])
                .output()
                .is_ok_and(|k| k.status.success())
        });
        if !van_xvfb || !van_gtk {
            println!("valódi X11 vágólap-próba kihagyva: van_xvfb={van_xvfb}, van_gtk4_es_gtk3={van_gtk}");
            return Ok(());
        }
        let kimenet = Command::new("xvfb-run")
            .args(["-a", "--"])
            .arg(std::env::current_exe().map_err(|h| h.to_string())?)
            .args([
                "valodi_x11_vagolap_ket_formatuma_copy_es_cut_eseten",
                "--nocapture",
            ])
            .env("PICARUST_XVFB_BELSO", "1")
            .env("GDK_BACKEND", "x11")
            .env("GSK_RENDERER", "cairo")
            .env("GDK_DISABLE", "gl,vulkan,egl,glx")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .map_err(|h| h.to_string())?;
        assert!(
            kimenet.status.success(),
            "xvfb-run próba elbukott:\n{}\n{}",
            String::from_utf8_lossy(&kimenet.stdout),
            String::from_utf8_lossy(&kimenet.stderr)
        );
        return Ok(());
    }
    let mappa = probamappa("vagolap-valodi-x11")?;
    let kep = mappa.join("Nyári kép ő #1.jpg");
    std::fs::write(&kep, b"kep").map_err(|h| h.to_string())?;
    let url = file_url_szoveg(&kep, UtSzabaly::Posix);
    let vagolap = rendszer_programjai();
    assert_eq!(vagolap.fajl_iras.first().map(|p| p.nev), Some("python3"));
    for vagas in [false, true] {
        let muv = if vagas { "cut" } else { "copy" };
        vagolap
            .fajlok_ir(std::slice::from_ref(&kep), vagas)
            .map_err(|h| h.to_string())?;
        let (celpontok, gnome, uri) = gtk3_vagolap_olvas()?;
        assert!(celpontok.split(',').any(|t| t == FAJL_TIPUS), "{celpontok}");
        assert!(celpontok.split(',').any(|t| t == URL_TIPUS), "{celpontok}");
        assert_eq!(gnome, hexa(format!("{muv}\n{url}").as_bytes()));
        assert_eq!(uri, hexa(format!("{url}\r\n").as_bytes()));
    }
    let _ = Command::new("python3").args(["-c", "import gi; gi.require_version('Gtk', '3.0'); gi.require_version('Gdk', '3.0'); from gi.repository import Gtk, Gdk; Gtk.init([]); c = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD); c.set_text('', -1); c.store()"]).output();
    std::fs::remove_dir_all(&mappa).map_err(|h| h.to_string())?;
    Ok(())
}
