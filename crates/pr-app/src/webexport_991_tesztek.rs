//! A #991 nyitott pontjainak és a 14 PicasaPy-próbának kiegészítő tesztjei.

use std::sync::atomic::AtomicBool;

use super::*;
use crate::webexport_ftp::FtpFiok;

#[derive(Default)]
struct HibasTorolTitok(Mutex<HashMap<(String, String), String>>);

impl TitokTar for HibasTorolTitok {
    fn jelszo_olvas(&self, szolg: &str, fiok: &str) -> Result<Option<String>, String> {
        let g = self.0.lock().map_err(|h| h.to_string())?;
        Ok(g.get(&(szolg.to_owned(), fiok.to_owned())).cloned())
    }

    fn jelszo_ment(&self, szolg: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
        let mut g = self.0.lock().map_err(|h| h.to_string())?;
        g.insert((szolg.to_owned(), fiok.to_owned()), jelszo.to_owned());
        Ok(())
    }

    fn jelszo_torol(&self, _szolg: &str, _fiok: &str) -> Result<(), String> {
        Err("a kulcstár törlése nem sikerült".to_owned())
    }
}

struct HibasIrBeallitas(Mutex<HashMap<String, String>>);

impl BeallitasForras for HibasIrBeallitas {
    fn olvas(&self, kulcs: &str) -> Option<String> {
        self.0.lock().ok().and_then(|g| g.get(kulcs).cloned())
    }

    fn ir(&self, _kulcs: &'static str, _ertek: Option<&str>) -> Result<(), String> {
        Err("szándékos írási hiba".to_owned())
    }
}

#[test]
fn xml_fajlmeret_paros_felezes_kerekites_991() -> Result<(), String> {
    let minta = |meret_bajtok| FotoExportAdat {
        nev: "kep.jpg".to_owned(),
        felirat: String::new(),
        eredeti_szel: 800,
        eredeti_mag: 600,
        meret_bajtok,
        belyeg_rel_ut: "thumbnail/kep.jpg".to_owned(),
        belyeg_szel: 144,
        belyeg_mag: 108,
        nagy_rel_ut: "image/kep.jpg".to_owned(),
        nagy_szel: 640,
        nagy_mag: 480,
        film_beagyazas: false,
    };
    let fotok = vec![
        minta(512),
        minta(1536),
        minta(2560),
        minta(513),
        minta(1535),
    ];
    let vart = ["0", "2", "2", "1", "1"];
    for (idx, elvart) in vart.iter().enumerate() {
        let vars = kep_hurok_valtozok(&fotok, idx);
        assert_eq!(
            vars.get("itemSize").map(String::as_str),
            Some(*elvart),
            "meret_bajtok={} esetén rossz kerekítés",
            fotok[idx].meret_bajtok
        );
    }

    let tmp = IdeiglenesMappa::uj("xml-kerekites")?;
    let sablonok = csomagolt_sablonok();
    let xml = sablonok
        .iter()
        .find(|s| s.id == "xml")
        .ok_or("hiányzó xml sablon")?;
    let album = AlbumExportAdat {
        nev: "Méret próba".to_owned(),
        fotok: vec![minta(512), minta(1536)],
        ..AlbumExportAdat::default()
    };
    webexport_futtatas(
        &xml.forras,
        tmp.path(),
        &album,
        &WebExportBeallitasok::default(),
        &AtomicBool::new(false),
    )
    .map_err(|h| h.to_string())?;
    let kimenet =
        std::fs::read_to_string(tmp.path().join("album.xml")).map_err(|h| h.to_string())?;
    assert!(kimenet.contains("sizeKb=\"0\""), "{kimenet}");
    assert!(kimenet.contains("sizeKb=\"2\""), "{kimenet}");
    Ok(())
}

#[test]
fn ftp_feltoltes_ipv6_epsv_szerverre_991() -> Result<(), String> {
    let listener = TcpListener::bind("[::1]:0").map_err(|h| h.to_string())?;
    let port = listener.local_addr().map_err(|h| h.to_string())?.port();
    let kapott = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
    let kapott_klon = Arc::clone(&kapott);

    let szal = std::thread::spawn(move || {
        let Ok((mut ctrl, _)) = listener.accept() else {
            return;
        };
        let _ = ctrl.write_all(b"220 IPv6 Teszt FTP\r\n");
        let Ok(olvaso_ctrl) = ctrl.try_clone() else {
            return;
        };
        let mut olvaso = BufReader::new(olvaso_ctrl);
        let mut epsv_listener: Option<TcpListener> = None;

        loop {
            let mut sor = String::new();
            if olvaso.read_line(&mut sor).unwrap_or(0) == 0 {
                break;
            }
            let par = sor.trim_end_matches(&['\r', '\n'][..]);
            if par.starts_with("USER ") {
                let _ = ctrl.write_all(b"331 PW\r\n");
            } else if par.starts_with("PASS ") {
                let _ = ctrl.write_all(b"230 OK\r\n");
            } else if par == "TYPE I" {
                let _ = ctrl.write_all(b"200 OK\r\n");
            } else if par.starts_with("CWD ") {
                let _ = ctrl.write_all(b"250 OK\r\n");
            } else if par == "EPSV" {
                if let Ok(dl) = TcpListener::bind("[::1]:0") {
                    if let Ok(addr) = dl.local_addr() {
                        let p = addr.port();
                        epsv_listener = Some(dl);
                        let _ = ctrl.write_all(
                            format!("229 Entering Extended Passive Mode (|||{p}|)\r\n").as_bytes(),
                        );
                    }
                }
            } else if par == "PASV" {
                let _ = ctrl.write_all(b"502 PASV nem tamogatott IPv6-on\r\n");
            } else if let Some(nev) = par.strip_prefix("STOR ") {
                let _ = ctrl.write_all(b"150 GO\r\n");
                if let Some(dl) = epsv_listener.take() {
                    if let Ok((mut adat, _)) = dl.accept() {
                        let mut tartalom = Vec::new();
                        let _ = adat.read_to_end(&mut tartalom);
                        if let Ok(mut g) = kapott_klon.lock() {
                            g.push((nev.to_owned(), tartalom));
                        }
                    }
                }
                let _ = ctrl.write_all(b"226 OK\r\n");
            } else if par == "QUIT" {
                let _ = ctrl.write_all(b"221 BYE\r\n");
                break;
            }
        }
    });

    let export_dir = IdeiglenesMappa::uj("ftp-ipv6")?;
    std::fs::write(export_dir.path().join("index.html"), b"<html>v6</html>")
        .map_err(|h| h.to_string())?;
    let fiok = FtpFiok {
        account_id: "v6".to_owned(),
        name: "IPv6".to_owned(),
        domain: "[::1]".to_owned(),
        user: "teszt".to_owned(),
        root: "/".to_owned(),
    };
    let feltolto = FtpFeltolto::porttal(port, Duration::from_secs(5))?;
    let db = feltolto.feltolt(export_dir.path(), &fiok, "titok")?;
    let _ = szal.join();

    assert_eq!(db, 1);
    let lista = kapott.lock().map_err(|h| h.to_string())?.clone();
    assert_eq!(
        lista,
        vec![("index.html".to_owned(), b"<html>v6</html>".to_vec())]
    );
    Ok(())
}

#[test]
fn ftp_feltoltes_nem_olvas_egyben_memoriaba_991() -> Result<(), String> {
    struct MaxDarabOlvaso {
        maradek: usize,
        max_puffer: usize,
        hivasok: usize,
    }

    impl Read for MaxDarabOlvaso {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.max_puffer = self.max_puffer.max(buf.len());
            self.hivasok += 1;
            if self.maradek == 0 || buf.is_empty() {
                return Ok(0);
            }
            let n = buf.len().min(self.maradek);
            for (i, b) in buf[..n].iter_mut().enumerate() {
                *b = ((self.maradek - i) % 251) as u8;
            }
            self.maradek -= n;
            Ok(n)
        }
    }

    let mut forras = MaxDarabOlvaso {
        maradek: 512 * 1024,
        max_puffer: 0,
        hivasok: 0,
    };
    let mut nyelo = std::io::sink();
    let atvitt =
        crate::webexport_ftp::stream_masolas(&mut forras, &mut nyelo).map_err(|h| h.to_string())?;
    assert_eq!(atvitt, 512 * 1024);
    assert!(
        forras.max_puffer <= 64 * 1024,
        "puffer={}",
        forras.max_puffer
    );
    assert!(forras.hivasok >= 8, "hivasok={}", forras.hivasok);

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|h| h.to_string())?;
    let port = listener.local_addr().map_err(|h| h.to_string())?.port();
    let kapott = Arc::new(Mutex::new(Vec::<u8>::new()));
    let kapott_klon = Arc::clone(&kapott);

    let szal = std::thread::spawn(move || {
        let Ok((mut ctrl, _)) = listener.accept() else {
            return;
        };
        let _ = ctrl.write_all(b"220 Teszt FTP\r\n");
        let Ok(olvaso_ctrl) = ctrl.try_clone() else {
            return;
        };
        let mut olvaso = BufReader::new(olvaso_ctrl);
        let mut pasv_listener: Option<TcpListener> = None;

        loop {
            let mut sor = String::new();
            if olvaso.read_line(&mut sor).unwrap_or(0) == 0 {
                break;
            }
            let par = sor.trim_end_matches(&['\r', '\n'][..]);
            if par.starts_with("USER ") {
                let _ = ctrl.write_all(b"331 PW\r\n");
            } else if par.starts_with("PASS ") {
                let _ = ctrl.write_all(b"230 OK\r\n");
            } else if par == "TYPE I" {
                let _ = ctrl.write_all(b"200 OK\r\n");
            } else if par.starts_with("CWD ") {
                let _ = ctrl.write_all(b"250 OK\r\n");
            } else if par == "PASV" {
                if let Ok(dl) = TcpListener::bind("127.0.0.1:0") {
                    if let Ok(addr) = dl.local_addr() {
                        let p = addr.port();
                        pasv_listener = Some(dl);
                        let _ = ctrl.write_all(
                            format!("227 P (127,0,0,1,{},{})\r\n", p >> 8, p & 0xff).as_bytes(),
                        );
                    }
                }
            } else if par.starts_with("STOR ") {
                let _ = ctrl.write_all(b"150 GO\r\n");
                if let Some(dl) = pasv_listener.take() {
                    if let Ok((mut adat, _)) = dl.accept() {
                        let mut tartalom = Vec::new();
                        let _ = adat.read_to_end(&mut tartalom);
                        if let Ok(mut g) = kapott_klon.lock() {
                            *g = tartalom;
                        }
                    }
                }
                let _ = ctrl.write_all(b"226 OK\r\n");
            } else if par == "QUIT" {
                let _ = ctrl.write_all(b"221 BYE\r\n");
                break;
            }
        }
    });

    let export_dir = IdeiglenesMappa::uj("ftp-stream")?;
    let nagy_adat: Vec<u8> = (0..262_144usize).map(|i| (i % 251) as u8).collect();
    std::fs::write(export_dir.path().join("film.mp4"), &nagy_adat).map_err(|h| h.to_string())?;
    let fiok = FtpFiok {
        account_id: "s".to_owned(),
        name: "Stream".to_owned(),
        domain: "127.0.0.1".to_owned(),
        user: "teszt".to_owned(),
        root: "/".to_owned(),
    };
    let db = FtpFeltolto::porttal(port, Duration::from_secs(5))?.feltolt(
        export_dir.path(),
        &fiok,
        "titok",
    )?;
    let _ = szal.join();

    assert_eq!(db, 1);
    let beolvasott = kapott.lock().map_err(|h| h.to_string())?.clone();
    assert_eq!(beolvasott.len(), nagy_adat.len());
    assert_eq!(beolvasott, nagy_adat);
    Ok(())
}

#[test]
fn ftp_fiok_torles_kulcstar_hiba_eseten_is_torli_a_fiokot_es_hibazik_991() -> Result<(), String> {
    let beall = MemoriaBeallitas::default();
    let titok = HibasTorolTitok::default();
    let tar = FtpFiokTar::uj(&beall, &titok);
    let fiok = tar.ment("", ("Teszt", "127.0.0.1", "user", "/"), "jelszo")?;
    tar.kivalaszt(&fiok.account_id)?;
    assert_eq!(tar.listaz().len(), 1);
    let eredmeny = tar.torol(&fiok.account_id);
    assert!(eredmeny.is_err(), "a jelszótörlés hibája eltűnt");
    assert!(
        tar.listaz().is_empty(),
        "a PicasaPy sorrendje szerint a fióklistából törlődik a fiók akkor is, ha a kulcstár hibázik"
    );
    assert_eq!(tar.kivalasztott_azonosito(), "");
    Ok(())
}

#[test]
fn sablonkeszlet_mind_a_het_sablon_es_keretes_kimenete_991() -> Result<(), String> {
    let munka = IdeiglenesMappa::uj("het-sablon")?;
    let kep = munka.path().join("minta.jpg");
    teszt_kep(&kep, 800, 600, [100, 140, 180])?;
    let sablonok = csomagolt_sablonok();
    assert_eq!(sablonok.len(), 7);

    for s in &sablonok {
        assert!(
            s.forras.bajtok_olvas("preview.svg").is_ok(),
            "{}: hiányzik a preview.svg",
            s.id
        );
        let cel = munka.path().join("ki").join(&s.id);
        let beall = beallitasok_sablonhoz(&s.forras, 640, &WebExportBeallitasok::default());
        let megall = AtomicBool::new(false);
        let kep_j = kepek_elokeszitese(
            &[MediaBemenet {
                forras: kep.clone(),
                felirat: "Minta".to_owned(),
                meret_bajtok: 512,
                eredeti_szel: None,
                eredeti_mag: None,
            }],
            None,
            &cel,
            &beall,
            &megall,
            &mut |_, _| {},
        )
        .map_err(|h| h.to_string())?;
        let album = AlbumExportAdat {
            nev: "Teszt".to_owned(),
            fotok: kep_j.fotok,
            ..AlbumExportAdat::default()
        };
        webexport_futtatas(&s.forras, &cel, &album, &beall, &megall).map_err(|h| h.to_string())?;
        if s.id == "xml" {
            assert!(cel.join("album.xml").is_file());
        } else {
            assert!(cel.join("index.html").is_file(), "{}", s.id);
            assert!(cel.join("index0.html").is_file(), "{}", s.id);
            assert!(cel.join("style.css").is_file(), "{}", s.id);
            assert!(cel.join("assets").join("extra.css").is_file(), "{}", s.id);
            if s.id.ends_with("-keret") {
                assert!(cel.join("thumbnail-index0.html").is_file(), "{}", s.id);
            }
        }
    }
    Ok(())
}

#[test]
fn ftp_fiok_tar_visszagorget_beallitasi_hibanal_991() -> Result<(), String> {
    let beall = HibasIrBeallitas(Mutex::new(HashMap::new()));
    let titok = MemoriaTitok::default();
    let tar = FtpFiokTar::uj(&beall, &titok);
    let eredmeny = tar.ment("", ("Uj", "127.0.0.1", "user", "/"), "titkos");
    assert!(eredmeny.is_err());
    assert!(
        titok.0.lock().map_err(|h| h.to_string())?.is_empty(),
        "beállítási hiba után a jelszó a kulcstárban maradt"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn ftp_feltoltes_elutasitja_a_szimbolikus_linket_991() -> Result<(), String> {
    let dir = IdeiglenesMappa::uj("ftp-symlink")?;
    let valodi = dir.path().join("valodi.txt");
    std::fs::write(&valodi, b"x").map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(&valodi, dir.path().join("link.html")).map_err(|h| h.to_string())?;
    let fiok = FtpFiok {
        account_id: "a".to_owned(),
        name: "n".to_owned(),
        domain: "127.0.0.1".to_owned(),
        user: "u".to_owned(),
        root: "/".to_owned(),
    };
    let hiba = FtpFeltolto::default()
        .feltolt(dir.path(), &fiok, "pw")
        .err()
        .ok_or("a szimbolikus hivatkozás nem adott hibát")?;
    assert!(hiba.contains("szimbolikus"), "{hiba}");
    Ok(())
}

#[test]
fn ftp_fiok_mentes_elutasitja_a_sortorest_es_vezerlokaraktert_991() -> Result<(), String> {
    let beall = MemoriaBeallitas::default();
    let titok = MemoriaTitok::default();
    let tar = FtpFiokTar::uj(&beall, &titok);

    let esetek = [
        (
            "sortörés a jelszóban",
            ("N", "host", "user", "/"),
            "pw\nadd",
        ),
        (
            "kocsivissza a jelszóban",
            ("N", "host", "user", "/"),
            "pw\radd",
        ),
        ("tabulátor a jelszóban", ("N", "host", "user", "/"), "pw\t1"),
        ("esc a jelszóban", ("N", "host", "user", "/"), "pw\x1b[31m"),
        ("null bájt a jelszóban", ("N", "host", "user", "/"), "pw\0x"),
        (
            "del vezérlő a jelszóban",
            ("N", "host", "user", "/"),
            "pw\x7fx",
        ),
        (
            "sortörés a fióknév végén",
            ("Nev\n", "host", "user", "/"),
            "pw",
        ),
        (
            "tabulátor a fióknévben",
            ("Nev\t1", "host", "user", "/"),
            "pw",
        ),
        (
            "sortörés a kiszolgáló elején",
            ("N", "\nhost", "user", "/"),
            "pw",
        ),
        (
            "vezérlőkarakter a kiszolgálóban",
            ("N", "ho\x07st", "user", "/"),
            "pw",
        ),
        (
            "vezérlőkarakter a felhasználóban",
            ("N", "host", "us\x1ber", "/"),
            "pw",
        ),
        (
            "vezérlőkarakter a gyökérben",
            ("N", "host", "user", "/\tweb"),
            "pw",
        ),
    ];

    for (nev, mezok, jelszo) in esetek {
        let eredmeny = tar.ment("", mezok, jelszo);
        let hiba = eredmeny
            .err()
            .ok_or_else(|| format!("{nev}: nem adott hibát"))?;
        assert!(
            hiba.contains("sortörést") || hiba.contains("vezérlőkaraktert"),
            "{nev}: váratlan hibaüzenet: {hiba}"
        );
    }
    assert!(tar.listaz().is_empty());
    assert!(titok.0.lock().map_err(|h| h.to_string())?.is_empty());
    Ok(())
}

#[test]
fn macos_kulcstar_idezojel_elutasitja_a_sortorest_es_vezerlokaraktert_991() -> Result<(), String> {
    assert_eq!(
        crate::webexport_ftp::macos_idezojelbe("titok\"a\\b")?,
        "\"titok\\\"a\\\\b\""
    );
    for hibas in ["a\nb", "a\rb", "a\tb", "a\x1bb", "a\0b"] {
        assert!(
            crate::webexport_ftp::macos_idezojelbe(hibas).is_err(),
            "{hibas:?} átment a macOS-idézőjelezésen"
        );
    }
    Ok(())
}
