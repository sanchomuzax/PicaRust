//! A webexport motor, sablonnyelv, képméretezés és FTP-feltöltés tesztjei (#991).

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use image::{Rgb, RgbImage};

use crate::webexport_adat::{
    album_valtozok, beallitasok_sablonhoz, cel_oldal_valtozok, kep_hurok_valtozok,
    kepmeret_indexre, parancs_valtozok, AlbumExportAdat, FotoExportAdat, WebExportBeallitasok,
    ALAP_BELYEG_MERET, ALAP_MERET_INDEX, MERET_VALASZTASOK,
};
use crate::webexport_ftp::{
    BeallitasForras, FtpFeltolto, FtpFiokTar, TitokTar, KULCS_FTP_FIOKOK, KULCS_KIVALASZTOTT_FTP,
};
use crate::webexport_kepek::{kepek_elokeszitese, MediaBemenet, WebExportHiba};
use crate::webexport_motor::webexport_futtatas;
use crate::webexport_sablonok::{
    csomagolt_sablonok, html_sablon_sorrend, osszes_sablon, SablonForras,
};
use crate::webexport_tpl::{fejlec_ertelmez, parancsok_ertelmez, renderel_szoveg, vedett, Parancs};

/// Az FTP-szerver útja: a protokoll minden rendszeren perjellel választ el.
fn szerver_ut(reszek: &[String]) -> String {
    reszek.join("/")
}

struct IdeiglenesMappa(PathBuf);

impl IdeiglenesMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        static SORSZAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let sz = SORSZAM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ut = std::env::temp_dir().join(format!("picasapy-we-{nev}-{ido}-{sz}"));
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for IdeiglenesMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct MemoriaBeallitas(Mutex<HashMap<String, String>>);

impl BeallitasForras for MemoriaBeallitas {
    fn olvas(&self, kulcs: &str) -> Option<String> {
        self.0.lock().ok().and_then(|g| g.get(kulcs).cloned())
    }

    fn ir(&self, kulcs: &'static str, ertek: Option<&str>) -> Result<(), String> {
        let mut g = self.0.lock().map_err(|h| h.to_string())?;
        match ertek {
            Some(s) => {
                g.insert(kulcs.to_owned(), s.to_owned());
            }
            None => {
                g.remove(kulcs);
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct MemoriaTitok(Mutex<HashMap<(String, String), String>>);

impl TitokTar for MemoriaTitok {
    fn jelszo_olvas(&self, szolg: &str, fiok: &str) -> Result<Option<String>, String> {
        let g = self.0.lock().map_err(|h| h.to_string())?;
        Ok(g.get(&(szolg.to_owned(), fiok.to_owned())).cloned())
    }

    fn jelszo_ment(&self, szolg: &str, fiok: &str, jelszo: &str) -> Result<(), String> {
        let mut g = self.0.lock().map_err(|h| h.to_string())?;
        g.insert((szolg.to_owned(), fiok.to_owned()), jelszo.to_owned());
        Ok(())
    }

    fn jelszo_torol(&self, szolg: &str, fiok: &str) -> Result<(), String> {
        let mut g = self.0.lock().map_err(|h| h.to_string())?;
        g.remove(&(szolg.to_owned(), fiok.to_owned()));
        Ok(())
    }
}

fn teszt_kep(ut: &Path, szel: u32, mag: u32, szin: [u8; 3]) -> Result<(), String> {
    if let Some(szulo) = ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
    }
    let img = RgbImage::from_pixel(szel, mag, Rgb(szin));
    img.save(ut).map_err(|h| h.to_string())
}

#[test]
fn tpl_nyelv_parancsok_feltetelek_es_vedes() -> Result<(), String> {
    let fejlec = fejlec_ertelmez(
        "#templatefile -v \"1.0\" -n \"Teszt\" -d \"Leiras szoveg\"\ninclude a.html\n",
    );
    assert_eq!(fejlec.verzio, "1.0");
    assert_eq!(fejlec.nev, "Teszt");
    assert_eq!(fejlec.leiras, "Leiras szoveg");

    let parancsok = parancsok_ertelmez(
        "# komment\ndefine bgColor #112233\ninclude header.html\nloop item.html 3\n\
         targetloop target.tpl itemtarget.html\ncopy assets\\\n",
    )?;
    assert_eq!(
        parancsok,
        vec![
            Parancs::Define {
                nev: "bgColor".to_owned(),
                ertek: "#112233".to_owned(),
            },
            Parancs::Include("header.html".to_owned()),
            Parancs::Loop {
                fajl: "item.html".to_owned(),
                extra: vec!["3".to_owned()],
            },
            Parancs::TargetLoop {
                cel_tpl: "target.tpl".to_owned(),
                cel_include: "itemtarget.html".to_owned(),
            },
            Parancs::Copy {
                forras: "assets\\".to_owned(),
                cel: None,
            },
        ]
    );

    assert!(parancsok_ertelmez("ismeretlen x y").is_err());

    let mut v = HashMap::new();
    v.insert("van".to_owned(), "true".to_owned());
    v.insert("hamis".to_owned(), "0".to_owned());
    v.insert("veszely".to_owned(), "<\"a&b'>".to_owned());
    let ki = renderel_szoveg(
        "<%if van%>A<%if !hamis%>[<%veszely%>]<%endif%><%endif%><%if hamis%>B<%endif%>",
        &v,
    );
    assert_eq!(ki, "A[&lt;&quot;a&amp;b&#x27;&gt;]");
    assert_eq!(vedett("a&b"), "a&amp;b");
    Ok(())
}

#[test]
fn a_sablon_a_celmappan_kivulre_nem_irhat_991() -> Result<(), String> {
    let tmp = IdeiglenesMappa::uj("kilepo-sablon")?;
    let sablon = tmp.path().join("sablon");
    let cel = tmp.path().join("cel");
    std::fs::create_dir_all(&sablon).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&cel).map_err(|h| h.to_string())?;
    std::fs::write(sablon.join("a.txt"), "x").map_err(|h| h.to_string())?;
    for tpl in [
        "define exportFileName ../kint.html\n",
        "copy a.txt ../kint.html\n",
        "copy a.txt ..\\kint.html\n",
    ] {
        std::fs::write(sablon.join("index.tpl"), tpl).map_err(|h| h.to_string())?;
        let eredmeny = webexport_futtatas(
            &SablonForras::Mappa(sablon.clone()),
            &cel,
            &AlbumExportAdat::default(),
            &WebExportBeallitasok::default(),
            &AtomicBool::new(false),
        );
        assert!(eredmeny.is_err(), "átengedte: {tpl}");
        assert!(!tmp.path().join("kint.html").exists(), "kiírta: {tpl}");
    }
    Ok(())
}

#[test]
fn valtozotablak_es_meretvalaszto_4610() -> Result<(), String> {
    assert_eq!(MERET_VALASZTASOK, [0, 1024, 800, 640, 320]);
    assert_eq!(ALAP_MERET_INDEX, 3);
    assert_eq!(kepmeret_indexre(ALAP_MERET_INDEX), 640);
    assert_eq!(kepmeret_indexre(99), 0);

    let sablonok = csomagolt_sablonok();
    let szurke = sablonok
        .iter()
        .find(|s| s.id == "szurke")
        .ok_or("szurke hianyzik")?;
    let beall = beallitasok_sablonhoz(&szurke.forras, 800, &WebExportBeallitasok::default());
    assert_eq!(beall.kep_max, Some(800));
    assert_eq!(beall.belyeg_max, Some(ALAP_BELYEG_MERET));

    let egyeni_mappa = IdeiglenesMappa::uj("meret-feluliras")?;
    std::fs::write(
        egyeni_mappa.path().join("index.tpl"),
        "define thumbnailWidth 200\ndefine thumbnailHeight 160\ndefine imageWidth 1024\n",
    )
    .map_err(|h| h.to_string())?;
    let egyeni = beallitasok_sablonhoz(
        &SablonForras::Mappa(egyeni_mappa.path().to_path_buf()),
        640,
        &WebExportBeallitasok::default(),
    );
    assert_eq!(egyeni.belyeg_max, Some(160));
    assert_eq!(egyeni.kep_max, Some(640));

    let fotok = vec![
        FotoExportAdat {
            nev: "elso.jpg".to_owned(),
            felirat: "Kep 1".to_owned(),
            eredeti_szel: 1200,
            eredeti_mag: 800,
            meret_bajtok: 2048,
            belyeg_rel_ut: "thumbnail/elso.jpg".to_owned(),
            belyeg_szel: 144,
            belyeg_mag: 96,
            nagy_rel_ut: "image/elso.jpg".to_owned(),
            nagy_szel: 640,
            nagy_mag: 427,
            film_beagyazas: true,
        },
        FotoExportAdat {
            nev: "masodik".to_owned(),
            felirat: String::new(),
            eredeti_szel: 800,
            eredeti_mag: 600,
            meret_bajtok: 512,
            belyeg_rel_ut: "thumbnail/masodik.jpg".to_owned(),
            belyeg_szel: 144,
            belyeg_mag: 108,
            nagy_rel_ut: "image/masodik.jpg".to_owned(),
            nagy_szel: 640,
            nagy_mag: 480,
            film_beagyazas: false,
        },
    ];
    let p_vars = parancs_valtozok(&beall);
    assert_eq!(
        p_vars.get("exportFileName").map(String::as_str),
        Some("index.html")
    );
    let album = AlbumExportAdat {
        nev: "Nyar".to_owned(),
        sorszam: 2,
        fotok: fotok.clone(),
        ..AlbumExportAdat::default()
    };
    let a_vars = album_valtozok(&album);
    assert_eq!(a_vars.get("albumItemCount").map(String::as_str), Some("2"));

    let k0 = kep_hurok_valtozok(&fotok, 0);
    assert_eq!(k0.get("itemNameOnly").map(String::as_str), Some("elso"));
    assert_eq!(k0.get("isSimpleEmbed").map(String::as_str), Some("true"));
    assert_eq!(k0.get("isImage").map(String::as_str), Some(""));
    assert_eq!(
        k0.get("nextImage").map(String::as_str),
        Some("image/masodik.jpg")
    );

    let c_nevek = vec!["index0.html".to_owned(), "index1.html".to_owned()];
    let c0 = cel_oldal_valtozok(&c_nevek, 0, "index.html");
    assert_eq!(c0.get("isFirstTarget").map(String::as_str), Some("true"));
    assert_eq!(
        c0.get("nextTarget").map(String::as_str),
        Some("index1.html")
    );
    Ok(())
}

#[test]
fn katalogus_het_sablon_es_egyeni_sablonok_nem_arnyekolnak() -> Result<(), String> {
    let csomagolt = csomagolt_sablonok();
    assert_eq!(csomagolt.len(), 7);
    let sorrend = html_sablon_sorrend(&csomagolt);
    let rendezett_idk: Vec<&str> = sorrend.iter().map(|i| csomagolt[*i].id.as_str()).collect();
    assert_eq!(
        rendezett_idk,
        [
            "szurke",
            "fekete",
            "feher",
            "szurke-keret",
            "fekete-keret",
            "feher-keret",
            "xml",
        ]
    );

    let egyeni_gyoker = IdeiglenesMappa::uj("user-tpl")?;
    let hamis_szurke = egyeni_gyoker.path().join("szurke");
    std::fs::create_dir_all(&hamis_szurke).map_err(|h| h.to_string())?;
    std::fs::write(
        hamis_szurke.join("index.tpl"),
        "#templatefile -n \"Arnyek\" -d \"Nem latszhat\"\n",
    )
    .map_err(|h| h.to_string())?;
    let sajat = egyeni_gyoker.path().join("sajat-sablon");
    std::fs::create_dir_all(&sajat).map_err(|h| h.to_string())?;
    std::fs::write(
        sajat.join("index.tpl"),
        "#templatefile -n \"Sajat\" -d \"Egyeni leiras\"\n",
    )
    .map_err(|h| h.to_string())?;

    let mind = osszes_sablon(Some(egyeni_gyoker.path()));
    assert_eq!(mind.len(), 8);
    assert_eq!(mind.last().map(|s| s.id.as_str()), Some("sajat-sablon"));
    let sz = mind.iter().find(|s| s.id == "szurke").ok_or("szurke")?;
    assert_ne!(sz.nev, "Arnyek");
    Ok(())
}

#[test]
fn kepek_motor_keretes_es_ekezetes_utvonal_futasa() -> Result<(), String> {
    let munka = IdeiglenesMappa::uj("teljes-futas")?;
    let forras_mappa = munka.path().join("Képtár Árvíz");
    let kep1 = forras_mappa.join("főzőtábor első.jpg");
    let kep2 = forras_mappa.join("második.png");
    let hibas = forras_mappa.join("serult.jpg");
    teszt_kep(&kep1, 1000, 500, [200, 80, 40])?;
    teszt_kep(&kep2, 800, 400, [40, 120, 220])?;
    std::fs::write(&hibas, b"nem kepfajl").map_err(|h| h.to_string())?;
    std::fs::write(
        forras_mappa.join(".picasa.ini"),
        "[főzőtábor első.jpg]\ncaption=Nyári kép <2024>\n",
    )
    .map_err(|h| h.to_string())?;

    let cel = munka.path().join("Kimenet Ősz");
    let sablonok = csomagolt_sablonok();
    for id in ["szurke", "szurke-keret", "xml"] {
        let sablon = sablonok
            .iter()
            .find(|s| s.id == id)
            .ok_or("hianyzo sablon")?;
        let alkonyvtar = cel.join(id);
        let beall = beallitasok_sablonhoz(&sablon.forras, 640, &WebExportBeallitasok::default());
        let bemenetek = vec![
            MediaBemenet {
                forras: kep1.clone(),
                felirat: String::new(),
                meret_bajtok: 4096,
                eredeti_szel: None,
                eredeti_mag: None,
            },
            MediaBemenet {
                forras: hibas.clone(),
                felirat: String::new(),
                meret_bajtok: 11,
                eredeti_szel: None,
                eredeti_mag: None,
            },
            MediaBemenet {
                forras: kep2.clone(),
                felirat: "Masodik".to_owned(),
                meret_bajtok: 2048,
                eredeti_szel: None,
                eredeti_mag: None,
            },
        ];
        let mut halad_utolso = (0usize, 0usize);
        let megall = AtomicBool::new(false);
        let kep_j = kepek_elokeszitese(
            &bemenetek,
            None,
            &alkonyvtar,
            &beall,
            &megall,
            &mut |d, o| {
                halad_utolso = (d, o);
            },
        )
        .map_err(|h| h.to_string())?;
        assert_eq!(halad_utolso, (3, 3));
        assert_eq!(kep_j.fotok.len(), 2);
        assert_eq!(kep_j.kihagyott.len(), 1);
        assert_eq!(kep_j.fotok[0].nagy_szel, 640);
        assert_eq!(kep_j.fotok[0].belyeg_szel, 144);

        let album = AlbumExportAdat {
            nev: "Árvíztűrő <galéria>".to_owned(),
            fotok: kep_j.fotok,
            ..AlbumExportAdat::default()
        };
        let jel = webexport_futtatas(&sablon.forras, &alkonyvtar, &album, &beall, &megall)
            .map_err(|h| h.to_string())?;
        if id == "xml" {
            assert!(alkonyvtar.join("album.xml").is_file());
            let xml =
                std::fs::read_to_string(alkonyvtar.join("album.xml")).map_err(|h| h.to_string())?;
            assert!(xml.contains("&lt;galéria&gt;"));
            assert!(xml.contains("Nyári kép &lt;2024&gt;"));
        } else {
            assert!(alkonyvtar.join("index.html").is_file());
            assert!(alkonyvtar.join("style.css").is_file());
            assert!(alkonyvtar.join("index0.html").is_file());
            assert!(alkonyvtar.join("index1.html").is_file());
            assert!(alkonyvtar.join("assets").join("extra.css").is_file());
        }
        if id == "szurke-keret" {
            assert!(!jel.kimeneti_fajlok.is_empty());
            assert!(alkonyvtar.join("thumbnail-index0.html").is_file());
            assert!(alkonyvtar.join("thumbnail-index1.html").is_file());
        }
    }

    let azonnali_megszakitas = AtomicBool::new(true);
    let jel = kepek_elokeszitese(
        &[MediaBemenet {
            forras: kep1,
            felirat: String::new(),
            meret_bajtok: 10,
            eredeti_szel: None,
            eredeti_mag: None,
        }],
        None,
        &cel.join("cancel"),
        &WebExportBeallitasok::default(),
        &azonnali_megszakitas,
        &mut |_, _| {},
    );
    assert_eq!(jel.err(), Some(WebExportHiba::Megszakitva));
    Ok(())
}

#[test]
fn ftp_fiok_tar_es_ftp_feltoltes_helyi_szerverre() -> Result<(), String> {
    let beall = MemoriaBeallitas::default();
    let titok = MemoriaTitok::default();
    let tar = FtpFiokTar::uj(&beall, &titok);

    assert!(tar.ment("", ("", "host", "user", "/"), "pw").is_err());
    assert!(tar.ment("", ("N", "h", "u", "/a\nb"), "pw").is_err());
    assert!(tar.ment("", ("N", "h", "u", "/"), "").is_err());

    let f1 = tar.ment("", ("Sajat", "127.0.0.1", "teszt", "/web/gal"), "titok123")?;
    assert_eq!(tar.listaz().len(), 1);
    assert_eq!(tar.jelszo(&f1.account_id)?.as_deref(), Some("titok123"));
    let nyers_beall = beall.olvas(KULCS_FTP_FIOKOK).unwrap_or_default();
    assert!(!nyers_beall.contains("titok123"));

    tar.kivalaszt(&f1.account_id)?;
    assert_eq!(
        tar.kivalasztott_fiok().map(|f| f.account_id),
        Some(f1.account_id.clone())
    );

    let f1_uj = tar.ment(
        &f1.account_id,
        ("Sajat 2", "127.0.0.1", "teszt", "/web/gal"),
        "",
    )?;
    assert_eq!(f1_uj.name, "Sajat 2");
    assert_eq!(tar.jelszo(&f1.account_id)?.as_deref(), Some("titok123"));

    // Helyi egykapcsolatos PASV FTP-szerver a feltöltés tesztjéhez
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|h| h.to_string())?;
    let port = listener.local_addr().map_err(|h| h.to_string())?.port();
    let kapott = Arc::new(Mutex::new(Vec::<(String, Vec<u8>)>::new()));
    let kapott_klon = Arc::clone(&kapott);

    let szal = std::thread::spawn(move || {
        let Ok((mut ctrl, _)) = listener.accept() else {
            return;
        };
        let _ = ctrl.write_all(b"220 Teszt FTP\r\n");
        let olvaso_ctrl = match ctrl.try_clone() {
            Ok(s) => s,
            Err(_) => return,
        };
        let mut olvaso = BufReader::new(olvaso_ctrl);
        let mut aktualis_mappa = Vec::<String>::new();
        let mut letezo_mappak = std::collections::HashSet::<String>::new();
        let mut pasv_listener: Option<TcpListener> = None;

        loop {
            let mut sor = String::new();
            if olvaso.read_line(&mut sor).unwrap_or(0) == 0 {
                break;
            }
            let par = sor.trim_end_matches(&['\r', '\n'][..]);
            if par.starts_with("USER ") {
                let _ = ctrl.write_all(b"331 Jelszo kell\r\n");
            } else if par.starts_with("PASS ") {
                let _ = ctrl.write_all(b"230 Belepett\r\n");
            } else if par == "TYPE I" {
                let _ = ctrl.write_all(b"200 Binary ok\r\n");
            } else if let Some(cel) = par.strip_prefix("CWD ") {
                if cel == "/" {
                    aktualis_mappa.clear();
                    let _ = ctrl.write_all(b"250 Ok\r\n");
                } else {
                    let mut jelolt = aktualis_mappa.clone();
                    jelolt.push(cel.to_owned());
                    let kulcs = szerver_ut(&jelolt);
                    if letezo_mappak.contains(&kulcs) {
                        aktualis_mappa = jelolt;
                        let _ = ctrl.write_all(b"250 Ok\r\n");
                    } else {
                        let _ = ctrl.write_all(b"550 Nincs mappa\r\n");
                    }
                }
            } else if let Some(cel) = par.strip_prefix("MKD ") {
                let mut jelolt = aktualis_mappa.clone();
                jelolt.push(cel.to_owned());
                letezo_mappak.insert(szerver_ut(&jelolt));
                let _ = ctrl.write_all(b"257 Kesz\r\n");
            } else if par == "PASV" {
                if let Ok(dl) = TcpListener::bind("127.0.0.1:0") {
                    if let Ok(addr) = dl.local_addr() {
                        let p = addr.port();
                        pasv_listener = Some(dl);
                        let msg = format!("227 Passive (127,0,0,1,{},{})\r\n", p >> 8, p & 0xff);
                        let _ = ctrl.write_all(msg.as_bytes());
                    }
                }
            } else if let Some(nev) = par.strip_prefix("STOR ") {
                let _ = ctrl.write_all(b"150 Nyitva\r\n");
                if let Some(dl) = pasv_listener.take() {
                    if let Ok((mut adat_stream, _)) = dl.accept() {
                        let mut tartalom = Vec::new();
                        let _ = adat_stream.read_to_end(&mut tartalom);
                        let mut ut = szerver_ut(&aktualis_mappa);
                        if !ut.is_empty() {
                            ut.push('/');
                        }
                        ut.push_str(nev);
                        if let Ok(mut g) = kapott_klon.lock() {
                            g.push((ut, tartalom));
                        }
                    }
                }
                let _ = ctrl.write_all(b"226 Kesz\r\n");
            } else if par == "QUIT" {
                let _ = ctrl.write_all(b"221 Viszlat\r\n");
                break;
            }
        }
    });

    let export_dir = IdeiglenesMappa::uj("ftp-forras")?;
    std::fs::create_dir_all(export_dir.path().join("assets")).map_err(|h| h.to_string())?;
    std::fs::write(export_dir.path().join("index.html"), b"<html/>").map_err(|h| h.to_string())?;
    std::fs::write(
        export_dir.path().join("assets").join("extra.css"),
        b"body{}",
    )
    .map_err(|h| h.to_string())?;

    let feltolto = FtpFeltolto::porttal(port, Duration::from_secs(5))?;
    let db = feltolto.feltolt(export_dir.path(), &f1_uj, "titok123")?;
    assert_eq!(db, 2);
    let _ = szal.join();

    let lista = kapott.lock().map_err(|h| h.to_string())?.clone();
    assert!(lista.contains(&("web/gal/index.html".to_owned(), b"<html/>".to_vec())));
    assert!(lista.contains(&("web/gal/assets/extra.css".to_owned(), b"body{}".to_vec())));

    tar.torol(&f1.account_id)?;
    assert!(tar.listaz().is_empty());
    assert_eq!(beall.olvas(KULCS_KIVALASZTOTT_FTP), None);
    assert_eq!(tar.jelszo(&f1.account_id)?, None);
    Ok(())
}

#[path = "webexport_991_tesztek.rs"]
mod tovabbi_991;
