//! A WebExport es FTP-kozzetetel hatterszalas muveletei (#991).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::{mpsc, Arc};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use slint::{ComponentHandle, Model, SharedString};

use crate::beallitas_tar;
use crate::importalas_felulet_munkas::{szabad_bajt, van_eleg_hely};
use crate::mappalista_nezet::TaroltErtek;
use crate::webexport_adat::{
    beallitasok_sablonhoz, kepmeret_indexre, AlbumExportAdat, WebExportBeallitasok,
    ALAP_MERET_INDEX, MERET_VALASZTASOK,
};
use crate::webexport_ftp::{
    FtpFeltolto, FtpFiokTar, IniBeallitasTar, KULCS_FTP_FIOKOK,
};
use crate::webexport_kepek::{kepek_elokeszitese, MediaBemenet, WebExportHiba};
use crate::webexport_motor::webexport_futtatas;
use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::webexport_sablonok::{osszes_sablon, SablonInfo};
use crate::{AppWindow, WebExportAllapot};

use super::{
    ForrasPillanatkep, HatterUzenet, Kozos, TitokForras, KULCS_CELMAPPA, KULCS_FILM_TELJES,
    KULCS_MERET, KULCS_SABLON_ID,
};

pub(super) fn pillanatkep_forras(app: &AppWindow, k: &Kozos, forras: &str) -> ForrasPillanatkep {
    let allapot = k.allapot.borrow();
    if let Some(ut_szoveg) = forras.strip_prefix("folder:") {
        let mappa_ut = Path::new(ut_szoveg);
        let mappa_nev = mappa_ut
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        if let Some(mappa_idx) = allapot.mappa_index_ut(ut_szoveg) {
            let m = &allapot.mappak[mappa_idx];
            let latszanak = app.global::<RejtettJelszoAllapot>().get_rejtettek_latszanak();
            let fotok = &allapot.fotok[m.tartomany.elso..m.tartomany.elso + m.tartomany.db];
            let bemenetek = fotok
                .iter()
                .filter(|foto| {
                    latszanak
                        || !k
                            .oldalsav
                            .as_ref()
                            .and_then(|o| o.try_borrow().ok())
                            .is_some_and(|ok| ok.albumok.albumlista.rejtett_idorendben(&foto.ut, latszanak))
                })
                .map(|foto| MediaBemenet {
                    forras: foto.ut.clone(),
                    felirat: allapot.felirat_utja(&foto.ut),
                    meret_bajtok: foto.meret,
                    eredeti_szel: None,
                    eredeti_mag: None,
                })
                .collect();
            return ForrasPillanatkep {
                cim: mappa_nev.clone(),
                mappa_nev,
                bemenetek,
            };
        }
        if let Some(oldalsav) = &k.oldalsav {
            if let Ok(ok) = oldalsav.try_borrow() {
                if let Some(felretett) = ok.albumok.felretett() {
                    let latszanak = app.global::<RejtettJelszoAllapot>().get_rejtettek_latszanak();
                    let bemenetek = felretett
                        .mappa_fotok(mappa_ut)
                        .into_iter()
                        .filter(|foto| !ok.albumok.albumlista.rejtett_idorendben(&foto.ut, latszanak))
                        .map(|foto| MediaBemenet {
                            forras: foto.ut.clone(),
                            felirat: allapot.felirat_utja(&foto.ut),
                            meret_bajtok: foto.meret,
                            eredeti_szel: None,
                            eredeti_mag: None,
                        })
                        .collect();
                    return ForrasPillanatkep {
                        cim: mappa_nev.clone(),
                        mappa_nev,
                        bemenetek,
                    };
                }
            }
        }
        return ForrasPillanatkep {
            cim: mappa_nev.clone(),
            mappa_nev,
            bemenetek: Vec::new(),
        };
    }

    if let Some(token) = forras.strip_prefix("album:") {
        let album_nev = app
            .get_albumok()
            .iter()
            .find(|a| a.token == token)
            .map(|a| a.nev.to_string())
            .unwrap_or_else(|| token.to_owned());
        if let Some(oldalsav) = &k.oldalsav {
            if let Ok(ok) = oldalsav.try_borrow() {
                let latszanak = app.global::<RejtettJelszoAllapot>().get_rejtettek_latszanak();
                let bemenetek = ok
                    .albumok
                    .albumlista
                    .tagok(token, latszanak)
                    .into_iter()
                    .filter(|ut| !ok.albumok.albumlista.rejtett_idorendben(ut, latszanak))
                    .map(|ut| MediaBemenet {
                        forras: ut,
                        felirat: String::new(),
                        meret_bajtok: 0,
                        eredeti_szel: None,
                        eredeti_mag: None,
                    })
                    .collect();
                return ForrasPillanatkep {
                    cim: album_nev.clone(),
                    mappa_nev: album_nev,
                    bemenetek,
                };
            }
        }
    }

    let aktiv_album = app.get_aktiv_album();
    if !aktiv_album.is_empty() {
        let cim = app
            .get_albumok()
            .iter()
            .find(|a| a.token == aktiv_album)
            .map(|a| a.nev.to_string())
            .unwrap_or_default();
        let bemenetek = allapot
            .fotok
            .iter()
            .map(|foto| MediaBemenet {
                forras: foto.ut.clone(),
                felirat: allapot.felirat_utja(&foto.ut),
                meret_bajtok: foto.meret,
                eredeti_szel: None,
                eredeti_mag: None,
            })
            .collect();
        return ForrasPillanatkep {
            cim: cim.clone(),
            mappa_nev: cim,
            bemenetek,
        };
    }

    let aktiv_idx = usize::try_from(app.get_aktiv_mappa()).unwrap_or(0);
    if let Some(m) = allapot.mappak.get(aktiv_idx).or_else(|| allapot.mappak.first()) {
        let nev = m.nev.clone();
        let szelet = &allapot.fotok[m.tartomany.elso..m.tartomany.elso + m.tartomany.db];
        let bemenetek = szelet
            .iter()
            .map(|foto| MediaBemenet {
                forras: foto.ut.clone(),
                felirat: allapot.felirat_utja(&foto.ut),
                meret_bajtok: foto.meret,
                eredeti_szel: None,
                eredeti_mag: None,
            })
            .collect();
        return ForrasPillanatkep {
            cim: nev.clone(),
            mappa_nev: nev,
            bemenetek,
        };
    }

    ForrasPillanatkep {
        cim: String::new(),
        mappa_nev: String::new(),
        bemenetek: Vec::new(),
    }
}

pub(super) fn indulo_betoltes_indit(
    k: &Rc<Kozos>,
    generacio: u64,
    mappa_nev: String,
) {
    let (ki, be) = mpsc::channel();
    k.munkamenet.borrow_mut().csatorna = Some(be);
    let gyorstar = k.kornyezet.gyorstar.clone();
    let egyeni_mappa = k.kornyezet.egyeni_sablon_mappa.clone();
    let titok_forras = Arc::clone(&k.kornyezet.titok_forras);

    std::thread::spawn(move || {
        let sablonok = osszes_sablon(egyeni_mappa.as_deref());
        let mut egyeni_elonezetek = HashMap::new();
        for s in &sablonok {
            if let Some(ut) = &s.elonezet_ut {
                if ut
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("png") || e.eq_ignore_ascii_case("jpg"))
                {
                    if let Ok(img) = image::open(ut) {
                        let rgb = img.into_rgb8();
                        let (sz, m) = rgb.dimensions();
                        egyeni_elonezetek.insert(s.id.clone(), (sz, m, rgb.into_raw()));
                    }
                }
            }
        }
        let alap_cel = alap_celmappa(&mappa_nev);
        let (meret_index, film_teljes, mentett_cel, mentett_sablon, ftp_fiokok, kivalasztott_ftp) =
            if let Some(gy) = gyorstar.as_deref() {
                let meret = beallitas_tar::ertek(gy, KULCS_MERET)
                    .and_then(|s| s.trim().parse::<usize>().ok())
                    .filter(|&i| i < MERET_VALASZTASOK.len())
                    .unwrap_or(ALAP_MERET_INDEX);
                let film = beallitas_tar::ertek(gy, KULCS_FILM_TELJES).is_some_and(|s| {
                    !matches!(s.trim().to_ascii_lowercase().as_str(), "" | "0" | "false")
                });
                let cel = beallitas_tar::ertek(gy, KULCS_CELMAPPA).unwrap_or_default();
                let sablon = beallitas_tar::ertek(gy, KULCS_SABLON_ID).unwrap_or_default();
                let _ = KULCS_FTP_FIOKOK;
                let ini = IniBeallitasTar::uj(gy.to_path_buf());
                let titok = titok_forras();
                let tar = FtpFiokTar::uj(&ini, titok.as_ref());
                (
                    meret,
                    film,
                    cel,
                    sablon,
                    tar.listaz(),
                    tar.kivalasztott_azonosito(),
                )
            } else {
                (
                    ALAP_MERET_INDEX,
                    false,
                    String::new(),
                    String::new(),
                    Vec::new(),
                    String::new(),
                )
            };
        let _ = ki.send(HatterUzenet::Inicializalva {
            generacio,
            sablonok,
            meret_index,
            film_teljes,
            mentett_cel,
            alap_cel,
            mentett_sablon,
            ftp_fiokok,
            kivalasztott_ftp,
            egyeni_elonezetek,
        });
    });
}

fn alap_celmappa(mappa_nev: &str) -> String {
    let mappak = beallitas_tar::rendszermappak_feloldasa();
    let alap_gyoker = if cfg!(windows) {
        mappak
            .mydocs
            .map(|u| PathBuf::from(u).join("Picasa HTML Exports"))
    } else {
        mappak
            .mypics
            .or_else(|| {
                beallitas_tar::sajat_mappa()
                    .map(|h| h.join("Pictures").to_string_lossy().into_owned())
            })
            .map(|u| PathBuf::from(u).join("Picasa HTML exportok"))
    };
    let Some(gyoker) = alap_gyoker else {
        return String::new();
    };
    let tiszta = mappa_nev.trim_matches(['/', '\\']);
    if tiszta.is_empty() {
        gyoker.to_string_lossy().into_owned()
    } else {
        gyoker.join(tiszta).to_string_lossy().into_owned()
    }
}

pub(super) fn tallozas_indit(app: &AppWindow, k: &Rc<Kozos>) {
    let f = app.global::<WebExportAllapot>();
    if f.get_futasban() {
        return;
    }
    let kiindulo = f.get_celmappa().to_string();
    let valaszto = Arc::clone(&k.kornyezet.mappa_valaszto);
    let (ki, be) = mpsc::channel();
    k.munkamenet.borrow_mut().csatorna = Some(be);
    std::thread::spawn(move || {
        let eredmeny = valaszto(&kiindulo, "Válassza ki a célmappát…");
        let _ = ki.send(HatterUzenet::Tallozva(eredmeny));
    });
}

pub(super) fn export_indit(app: &AppWindow, k: &Rc<Kozos>) {
    let f = app.global::<WebExportAllapot>();
    if f.get_futasban() {
        return;
    }
    let ftp_mod = f.get_ftp_mod();
    let cel_szoveg = f.get_celmappa().to_string();
    let sablon_id = f.get_sablon_id().to_string();
    let album_cim = f.get_album_cim().to_string();
    let meret_index = usize::try_from(f.get_meret_index()).unwrap_or(ALAP_MERET_INDEX);
    let film_teljes = f.get_film_index() == 1;
    let ftp_fiok_id = f.get_kivalasztott_ftp_id().to_string();

    f.set_hiba_uzenet(SharedString::default());
    f.set_kesz_mappa(SharedString::default());
    f.set_kesz_fiok(SharedString::default());
    f.set_kesz_oldalak(0);
    f.set_kihagyott_figyelmeztetes(SharedString::default());

    if !ftp_mod && cel_szoveg.is_empty() {
        f.set_hiba_uzenet("Előbb válasszon célmappát.".into());
        return;
    }
    if ftp_mod && ftp_fiok_id.is_empty() {
        f.set_hiba_uzenet("Előbb válasszon FTP-fiókot.".into());
        return;
    }

    let (sablon, bemenetek) = {
        let m = k.munkamenet.borrow();
        let sablon = m.sablonok.iter().find(|s| s.id == sablon_id).cloned();
        (sablon, m.bemenetek.clone())
    };
    let Some(sablon) = sablon else {
        f.set_hiba_uzenet(format!("Ismeretlen webexport-sablon: {sablon_id}").into());
        return;
    };
    if bemenetek.is_empty() {
        f.set_hiba_uzenet("Nincs exportálható kép.".into());
        return;
    }

    let megszakitas = Arc::new(AtomicBool::new(false));
    let (ki, be) = mpsc::channel();
    {
        let mut m = k.munkamenet.borrow_mut();
        m.megszakitas = Some(Arc::clone(&megszakitas));
        m.csatorna = Some(be);
    }
    f.set_futasban(true);
    f.set_haladas_kesz(0);
    f.set_haladas_osszes(i32::try_from(bemenetek.len()).unwrap_or(0));

    let gyorstar = k.kornyezet.gyorstar.clone();
    let titok_forras = Arc::clone(&k.kornyezet.titok_forras);
    let ftp_port = k.kornyezet.ftp_port;
    let ftp_idotullepes = k.kornyezet.ftp_idotullepes;

    std::thread::spawn(move || {
        let alap_beall = WebExportBeallitasok {
            film_teljes,
            ..WebExportBeallitasok::default()
        };
        let beall = beallitasok_sablonhoz(
            &sablon.forras,
            kepmeret_indexre(meret_index),
            &alap_beall,
        );

        let forras_utak = bemenetek.iter().map(|b| b.forras.as_path());
        let hely_cel = if ftp_mod {
            std::env::temp_dir()
        } else {
            PathBuf::from(&cel_szoveg)
        };
        if !van_eleg_hely(forras_utak, &hely_cel, szabad_bajt) {
            let _ = ki.send(HatterUzenet::Hiba(
                crate::importalas_felulet_munkas::NINCS_ELEG_HELY.to_owned(),
            ));
            return;
        }

        if ftp_mod {
            ftp_hatter_futtatas(
                (&gyorstar, &titok_forras, &ftp_fiok_id),
                (ftp_port, ftp_idotullepes),
                (&sablon, &bemenetek, &album_cim),
                (meret_index, film_teljes, &beall),
                &megszakitas,
                &ki,
            );
            return;
        }

        if let Some(gy) = gyorstar.as_deref() {
            let _ = beallitas_tar::kiir(
                gy,
                &[
                    (KULCS_MERET, TaroltErtek::Szoveg(meret_index.to_string())),
                    (KULCS_FILM_TELJES, TaroltErtek::Logikai(film_teljes)),
                    (KULCS_CELMAPPA, TaroltErtek::Szoveg(cel_szoveg.clone())),
                    (KULCS_SABLON_ID, TaroltErtek::Szoveg(sablon.id.clone())),
                ],
            );
        }

        let cel_mappa = PathBuf::from(&cel_szoveg);
        let kep_j = match kepek_elokeszitese(
            &bemenetek,
            gyorstar.as_deref(),
            &cel_mappa,
            &beall,
            &megszakitas,
            &mut |kesz, osszes| {
                let _ = ki.send(HatterUzenet::Halad(kesz, osszes));
            },
        ) {
            Ok(j) => j,
            Err(WebExportHiba::Megszakitva) => {
                let _ = ki.send(HatterUzenet::Megszakitva);
                return;
            }
            Err(WebExportHiba::Hiba(h)) => {
                let _ = ki.send(HatterUzenet::Hiba(h));
                return;
            }
        };
        if kep_j.fotok.is_empty() {
            let _ = ki.send(HatterUzenet::Hiba(
                "A kijelölt képek egyikét sem sikerült exportálni.".to_owned(),
            ));
            return;
        }
        let album = AlbumExportAdat {
            nev: album_cim,
            fotok: kep_j.fotok,
            ..AlbumExportAdat::default()
        };
        match webexport_futtatas(&sablon.forras, &cel_mappa, &album, &beall, &megszakitas) {
            Ok(jelentes) => {
                let _ = ki.send(HatterUzenet::KeszHtml {
                    mappa: cel_szoveg,
                    oldalak: jelentes.kimeneti_fajlok.len(),
                    kihagyott: kep_j.kihagyott,
                });
            }
            Err(WebExportHiba::Megszakitva) => {
                let _ = ki.send(HatterUzenet::Megszakitva);
            }
            Err(WebExportHiba::Hiba(h)) => {
                let _ = ki.send(HatterUzenet::Hiba(h));
            }
        }
    });
}

fn ftp_hatter_futtatas(
    (gyorstar, titok_forras, ftp_fiok_id): (&Option<PathBuf>, &TitokForras, &str),
    (ftp_port, ftp_idotullepes): (u16, Duration),
    (sablon, bemenetek, album_cim): (&SablonInfo, &[MediaBemenet], &str),
    (meret_index, film_teljes, beall): (usize, bool, &WebExportBeallitasok),
    megszakitas: &AtomicBool,
    ki: &mpsc::Sender<HatterUzenet>,
) {
    let Some(gy) = gyorstar.as_deref() else {
        let _ = ki.send(HatterUzenet::Hiba("Előbb válasszon FTP-fiókot.".to_owned()));
        return;
    };
    let ini = IniBeallitasTar::uj(gy.to_path_buf());
    let titok = titok_forras();
    let tar = FtpFiokTar::uj(&ini, titok.as_ref());
    let Some(fiok) = tar.listaz().into_iter().find(|f| f.account_id == ftp_fiok_id) else {
        let _ = ki.send(HatterUzenet::Hiba("Előbb válasszon FTP-fiókot.".to_owned()));
        return;
    };
    let jelszo = match tar.jelszo(&fiok.account_id) {
        Ok(Some(j)) if !j.is_empty() => j,
        Ok(_) => {
            let _ = ki.send(HatterUzenet::Hiba(
                "A mentett FTP-jelszó nem érhető el.".to_owned(),
            ));
            return;
        }
        Err(h) => {
            let _ = ki.send(HatterUzenet::Hiba(h));
            return;
        }
    };
    let _ = tar.kivalaszt(&fiok.account_id);
    let _ = beallitas_tar::kiir(
        gy,
        &[
            (KULCS_MERET, TaroltErtek::Szoveg(meret_index.to_string())),
            (KULCS_FILM_TELJES, TaroltErtek::Logikai(film_teljes)),
            (KULCS_SABLON_ID, TaroltErtek::Szoveg(sablon.id.clone())),
        ],
    );

    let ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let ideiglenes = std::env::temp_dir().join(format!("picarust-ftp-{ns}"));
    struct Takarito(PathBuf);
    impl Drop for Takarito {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _takarito = Takarito(ideiglenes.clone());

    let kep_j = match kepek_elokeszitese(
        bemenetek,
        Some(gy),
        &ideiglenes,
        beall,
        megszakitas,
        &mut |kesz, osszes| {
            let _ = ki.send(HatterUzenet::Halad(kesz, osszes));
        },
    ) {
        Ok(j) => j,
        Err(WebExportHiba::Megszakitva) => {
            let _ = ki.send(HatterUzenet::Megszakitva);
            return;
        }
        Err(WebExportHiba::Hiba(h)) => {
            let _ = ki.send(HatterUzenet::Hiba(h));
            return;
        }
    };
    if kep_j.fotok.is_empty() {
        let _ = ki.send(HatterUzenet::Hiba(
            "A kijelölt képek egyikét sem sikerült exportálni.".to_owned(),
        ));
        return;
    }
    let album = AlbumExportAdat {
        nev: album_cim.to_owned(),
        fotok: kep_j.fotok,
        ..AlbumExportAdat::default()
    };
    if let Err(hiba) = webexport_futtatas(&sablon.forras, &ideiglenes, &album, beall, megszakitas) {
        let _ = ki.send(match hiba {
            WebExportHiba::Megszakitva => HatterUzenet::Megszakitva,
            WebExportHiba::Hiba(h) => HatterUzenet::Hiba(h),
        });
        return;
    }
    let feltolto = match FtpFeltolto::porttal(ftp_port, ftp_idotullepes) {
        Ok(f) => f,
        Err(h) => {
            let _ = ki.send(HatterUzenet::Hiba(format!(
                "Az FTP-közzététel nem sikerült: {h}"
            )));
            return;
        }
    };
    match feltolto.feltolt(&ideiglenes, &fiok, &jelszo) {
        Ok(db) => {
            let _ = ki.send(HatterUzenet::KeszFtp {
                fiok_nev: fiok.name,
                fajlok: db,
                kihagyott: kep_j.kihagyott,
            });
        }
        Err(h) => {
            let _ = ki.send(HatterUzenet::Hiba(format!(
                "Az FTP-közzététel nem sikerült: {h}"
            )));
        }
    }
}

pub(super) fn ftp_kivalaszt_hatterben(k: &Kozos, azonosito: String) {
    let Some(gyorstar) = k.kornyezet.gyorstar.clone() else {
        return;
    };
    let titok_forras = Arc::clone(&k.kornyezet.titok_forras);
    std::thread::spawn(move || {
        let ini = IniBeallitasTar::uj(gyorstar);
        let titok = titok_forras();
        let tar = FtpFiokTar::uj(&ini, titok.as_ref());
        let _ = tar.kivalaszt(&azonosito);
    });
}

pub(super) fn ftp_mentes_indit(app: &AppWindow, k: &Rc<Kozos>) {
    let Some(gyorstar) = k.kornyezet.gyorstar.clone() else {
        return;
    };
    let f = app.global::<WebExportAllapot>();
    let fiok_id = f.get_ftp_szerkesztett_id().to_string();
    let nev = f.get_ftp_fiok_nev().to_string();
    let kiszolgalo = f.get_ftp_fiok_kiszolgalo().to_string();
    let felhasznalo = f.get_ftp_fiok_felhasznalo().to_string();
    let gyoker = f.get_ftp_fiok_gyoker().to_string();
    let jelszo = f.get_ftp_fiok_jelszo().to_string();
    let titok_forras = Arc::clone(&k.kornyezet.titok_forras);
    let (ki, be) = mpsc::channel();
    k.munkamenet.borrow_mut().csatorna = Some(be);
    std::thread::spawn(move || {
        let ini = IniBeallitasTar::uj(gyorstar);
        let titok = titok_forras();
        let tar = FtpFiokTar::uj(&ini, titok.as_ref());
        match tar.ment(
            &fiok_id,
            (&nev, &kiszolgalo, &felhasznalo, &gyoker),
            &jelszo,
        ) {
            Ok(fiok) => {
                let _ = tar.kivalaszt(&fiok.account_id);
                let _ = ki.send(HatterUzenet::FtpListaFrissult {
                    fiokok: tar.listaz(),
                    kivalasztott: fiok.account_id,
                    bezar_szerkeszto: true,
                    uj_mod: false,
                    hiba: None,
                });
            }
            Err(hiba) => {
                let _ = ki.send(HatterUzenet::FtpListaFrissult {
                    fiokok: tar.listaz(),
                    kivalasztott: tar.kivalasztott_azonosito(),
                    bezar_szerkeszto: false,
                    uj_mod: false,
                    hiba: Some(hiba),
                });
            }
        }
    });
}

pub(super) fn ftp_torles_indit(app: &AppWindow, k: &Rc<Kozos>) {
    let Some(gyorstar) = k.kornyezet.gyorstar.clone() else {
        return;
    };
    let fiok_id = app
        .global::<WebExportAllapot>()
        .get_ftp_szerkesztett_id()
        .to_string();
    if fiok_id.is_empty() {
        return;
    }
    let titok_forras = Arc::clone(&k.kornyezet.titok_forras);
    let (ki, be) = mpsc::channel();
    k.munkamenet.borrow_mut().csatorna = Some(be);
    std::thread::spawn(move || {
        let ini = IniBeallitasTar::uj(gyorstar);
        let titok = titok_forras();
        let tar = FtpFiokTar::uj(&ini, titok.as_ref());
        let hiba = tar.torol(&fiok_id).err();
        let _ = ki.send(HatterUzenet::FtpListaFrissult {
            fiokok: tar.listaz(),
            kivalasztott: tar.kivalasztott_azonosito(),
            bezar_szerkeszto: false,
            uj_mod: hiba.is_none(),
            hiba,
        });
    });
}
