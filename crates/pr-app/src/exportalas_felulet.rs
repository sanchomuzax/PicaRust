//! Az Exportálás Tallózás gombja, a meglévő célmappa kérdése, a valódi haladás és a
//! hibalista (#738), a PicasaPy szerint; minden lemezművelet háttérszálon fut.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use slint::ComponentHandle;

use super::{bezar, AthelyezesKezelo, ExportBeallitasok, Szakasz};
use crate::exportalas::{Beallitasok, Jelentes};
use crate::lemezen_megkeres::{futtat, Celpont, Platform};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot};

/// Az elfogadott export: amit a célmappa vizsgálata és a kérdés után indítunk.
pub(crate) struct ExportInditas {
    pub(crate) utak: Vec<PathBuf>,
    pub(crate) cel: PathBuf,
    /// A választott hely; csak az elindult export tárolja.
    pub(crate) hely: String,
    /// Üres mappanévnél a cél maga a választott hely: az Igen sem törli a tartalmát.
    pub(crate) urithet: bool,
    pub(crate) beallitasok: Beallitasok,
    pub(crate) gyorstar: Option<PathBuf>,
}

pub(super) enum ExportUzenet {
    /// Az előzetes ellenőrzés rendben: a célmappa az „Exportált képek” közé kerülhet.
    Elfogadva(PathBuf),
    Halad(usize, usize),
    /// Az eredmény és a célmappa, amelyet siker esetén meg kell nyitni.
    Kesz(Jelentes, PathBuf),
}

fn cel_tartalma(cel: &Path) -> Result<bool, String> {
    if !cel.exists() {
        return Ok(false);
    }
    // az olvashatatlan célmappa hibája nem tűnik el, export nem indul
    let mut bejegyzesek =
        std::fs::read_dir(cel).map_err(|h| format!("a célmappa nem olvasható: {h}"))?;
    Ok(bejegyzesek.next().is_some())
}

/// Ennyi hibás fájl neve és oka fér a hibaüzenetbe (PicasaPy `_EXPORT_FAILED_DETAILS_LIMIT`).
const HIBAS_RESZLET_KORLAT: usize = 5;

/// A hibafajta fejléce (PicasaPy `_export_error_text`); ismeretlen fajtánál nincs fejléc.
fn hibafajta_fejlece(fajta: &str) -> Option<&'static str> {
    Some(match fajta {
        "destdir" => "A célkönyvtár nem hozható létre.",
        "delete" => "Belső hiba történt az előző album törlése közben.",
        "remove" => "Belső hiba történt egy könyvtár eltávolítása közben.",
        "scan" => "Belső hiba történt a könyvtárakban való keresés közben.",
        "write" => {
            "Lemezhiba miatt nem lehetséges az összes fájl írása. \
                    Lehet, hogy a lemez megtelt vagy írásvédett."
        }
        "scanfile" => "Belső hiba történt a fájlok közötti keresés közben.",
        "noimages" => "Nem állt rendelkezésre kép a küldéshez.",
        "hely" => crate::importalas_felulet_munkas::NINCS_ELEG_HELY,
        _ => return None,
    })
}

fn eredmeny_szoveg(jelentes: &Jelentes) -> String {
    let mut szoveg = format!("{} kép exportálva", jelentes.kesz.len());
    if jelentes.hibas.is_empty() {
        szoveg.push('.');
    } else {
        szoveg.push_str(&format!(", {} sikertelen.", jelentes.hibas.len()));
    }
    if let Some(fejlec) = hibafajta_fejlece(jelentes.hiba_fajta) {
        szoveg.push('\n');
        szoveg.push_str(fejlec);
    }
    // a hibás fájlok neve és oka soronként, legfeljebb öt, ahogy a PicasaPy kiírja
    let reszletek = jelentes.hibas.iter().zip(&jelentes.okok);
    for (ut, ok) in reszletek.take(HIBAS_RESZLET_KORLAT) {
        let nev = ut.file_name().unwrap_or(ut.as_os_str()).to_string_lossy();
        szoveg.push_str(&format!("\n{nev}: {ok}"));
    }
    szoveg
}

impl AthelyezesKezelo {
    pub(super) fn export_tallozas(&mut self, app: &AppWindow) {
        if self.export_tallozas_fut.is_some() {
            return;
        }
        let kiindulo = app
            .global::<AthelyezesAllapot>()
            .get_export_hely()
            .to_string();
        let valaszto = self
            .export_mappa_valaszto
            .get_or_insert_with(|| Arc::new(crate::picasa_atvetel_felulet::konyvtarvalaszto))
            .clone();
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(valaszto(&kiindulo, "Kép exportálása mappába…"));
        });
        self.export_tallozas_fut = Some(be);
    }

    pub(super) fn export_tallozas_utem(&mut self, app: &AppWindow) {
        let Some(be) = &self.export_tallozas_fut else {
            return;
        };
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => eredmeny,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("a választó megszakadt".to_owned()),
        };
        self.export_tallozas_fut = None;
        // a bezárt párbeszédbe késve érkező választás nem ír sehova
        if !matches!(self.szakasz, Szakasz::Exportalas(_)) {
            return;
        }
        match eredmeny {
            Ok(Some(ut)) => {
                let hely = ut.to_string_lossy().into_owned();
                app.global::<AthelyezesAllapot>()
                    .set_export_hely(hely.into())
            }
            Ok(None) => {}
            Err(hiba) => app
                .global::<HibasavAllapot>()
                .set_szoveg(format!("A mappa tallózása nem sikerült: {hiba}").into()),
        }
    }

    pub(super) fn export_ellenorzes(&mut self, inditas: ExportInditas) {
        let cel = inditas.cel.clone();
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(cel_tartalma(&cel));
        });
        self.szakasz = Szakasz::ExportalasEllenorzes(Box::new(inditas), be);
    }

    pub(super) fn export_ellenorzes_utem(
        &mut self,
        app: &AppWindow,
        inditas: Box<ExportInditas>,
        be: Receiver<Result<bool, String>>,
    ) {
        match be.try_recv() {
            Ok(Ok(true)) => {
                let f = app.global::<AthelyezesAllapot>();
                f.set_cim("Szeretné felülírni?".into());
                f.set_szoveg("A cél már létezik. Felülírja az új albummal?".into());
                f.set_gomb("Igen".into());
                f.set_export_kerdes(true);
                f.set_torles_jelolo(false);
                f.set_lap(AthelyezesLap::Megerosites);
                self.szakasz = Szakasz::ExportalasKerdes(inditas);
            }
            Ok(Ok(false)) => self.export_indit(app, *inditas, false),
            Ok(Err(hiba)) => self.hiba(app, hiba),
            Err(TryRecvError::Empty) => self.szakasz = Szakasz::ExportalasEllenorzes(inditas, be),
            Err(TryRecvError::Disconnected) => self.export_indit(app, *inditas, false),
        }
    }

    pub(super) fn export_kerdes_valasz(
        &mut self,
        app: &AppWindow,
        inditas: ExportInditas,
        kod: i32,
    ) {
        app.global::<AthelyezesAllapot>().set_export_kerdes(false);
        // az Enter is Igen, az Escape és a Nem bezár
        if matches!(kod, 1 | 3) {
            let urites = inditas.urithet;
            self.export_indit(app, inditas, urites)
        } else {
            bezar(app)
        }
    }

    pub(crate) fn export_indit(&mut self, app: &AppWindow, inditas: ExportInditas, urites: bool) {
        let ExportInditas {
            utak,
            cel,
            beallitasok: b,
            gyorstar,
            hely,
            urithet: _,
        } = inditas;
        // a helyet csak az elindult export tárolja (PicasaPy `rememberExportLocation`)
        ExportBeallitasok::ment_hely(
            &hely,
            self.export_iro.as_ref(),
            self.export_gyorstar.as_deref(),
        );
        let szabad_hely = self
            .export_szabad_hely
            .unwrap_or(crate::importalas_felulet_munkas::szabad_bajt);
        let f = app.global::<AthelyezesAllapot>();
        f.set_cim("Exportálás mappába".into());
        f.set_cel_szoveg(format!("Exportálás ide: {}", cel.display()).into());
        f.set_szamlalo(format!("0 / {} kép exportálása", utak.len()).into());
        f.set_arany(0.0);
        f.set_torles_jelolo(false);
        // a jelző a haladási lap első pillanatától él, a szál indulása előtt is
        let jelzo = crate::exportalas::uj_leallitas_jelzo();
        f.set_lap(AthelyezesLap::Halad);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            if let Err(jelentes) = crate::exportalas::elozetes_ellenorzes(&utak, &cel, szabad_hely)
            {
                let _ = ki.send(ExportUzenet::Kesz(jelentes, cel));
                return;
            }
            let _ = ki.send(ExportUzenet::Elfogadva(cel.clone()));
            let mut haladas = |k, o| {
                let _ = ki.clone().send(ExportUzenet::Halad(k, o));
            };
            let jelentes = crate::exportalas::exportal_jelzo(
                utak,
                gyorstar.as_deref(),
                &cel,
                &b,
                urites,
                &mut haladas,
                jelzo,
            );
            let _ = ki.send(ExportUzenet::Kesz(jelentes, cel));
        });
        self.szakasz = Szakasz::ExportalasVegrehajtas(be);
    }

    pub(super) fn export_haladas_utem(&mut self, app: &AppWindow, be: Receiver<ExportUzenet>) {
        let f = app.global::<AthelyezesAllapot>();
        loop {
            match be.try_recv() {
                // a célmappa az export előtt kerül a listába, ahogy a PicasaPy veszi fel
                Ok(ExportUzenet::Elfogadva(cel)) => self.exportalt.megjegyez(
                    &cel,
                    self.export_iro.as_ref(),
                    self.export_gyorstar.as_deref(),
                ),
                Ok(ExportUzenet::Halad(kesz, osszes)) => {
                    f.set_szamlalo(format!("{kesz} / {osszes} kép exportálása").into());
                    f.set_arany(kesz as f32 / osszes.max(1) as f32);
                }
                Ok(ExportUzenet::Kesz(jelentes, cel)) => {
                    // a célmappa csak most biztosan létezik
                    self.exportalt.frissit();
                    let hibas = !jelentes.hibas.is_empty() || !jelentes.hiba_fajta.is_empty();
                    if !hibas && !jelentes.kesz.is_empty() {
                        self.export_cel_megnyitas(cel);
                    }
                    f.set_export_eredmeny(true);
                    f.set_cim(if hibas { "Hiba" } else { "Exportálás" }.into());
                    f.set_szoveg(eredmeny_szoveg(&jelentes).into());
                    f.set_torles_jelolo(false);
                    let lap = if hibas {
                        AthelyezesLap::Hiba
                    } else {
                        AthelyezesLap::Osszegzes
                    };
                    f.set_lap(lap);
                    self.szakasz = Szakasz::Lezaras;
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "az exportálás váratlanul megszakadt".to_owned());
                    return;
                }
            }
        }
        self.szakasz = Szakasz::ExportalasVegrehajtas(be);
    }

    /// A kész célmappa megnyitása a fájlkezelőben (a leírás 13.2 pontja), háttérszálon.
    fn export_cel_megnyitas(&mut self, cel: PathBuf) {
        let Some(indito) = self.export_mappa_nyito.clone() else {
            return;
        };
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let jelent = |uzenet| {
                let _ = ki.send(uzenet);
            };
            futtat(
                Platform::futo(),
                &[Celpont::Mappa(cel)],
                false,
                indito.as_ref(),
                &jelent,
            );
        });
        self.export_nyitas_hiba = Some(be);
    }

    /// A megnyitás hibája a hibasávba kerül.
    pub(super) fn export_nyitas_utem(&mut self, app: &AppWindow) {
        let Some(be) = &self.export_nyitas_hiba else {
            return;
        };
        match be.try_recv() {
            Ok(uzenet) => app.global::<HibasavAllapot>().set_szoveg(uzenet.into()),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.export_nyitas_hiba = None,
        }
    }
}

#[cfg(test)]
mod leallitas_tesztek {
    use crate::exportalas::{
        cel_uritese, exportal_indexbol_haladassal, exportal_jelzo as ej, hatarido_rendezes,
        leallitas_kerese, regi_tartalom_rendezese, uj_leallitas_jelzo as uj, Beallitasok,
    };
    use std::fs;
    use std::path::Path;
    type Eredmeny = Result<(), String>;
    fn fut(
        utak: Vec<std::path::PathBuf>,
        cel: &Path,
        h: &mut dyn FnMut(usize, usize),
    ) -> crate::exportalas::Jelentes {
        ej(utak, None, cel, &Beallitasok::default(), true, h, uj())
    }
    /// Egy másik ablak (szál) kilépése nem állítja le ennek az ablaknak az exportját (#1007).
    #[test]
    fn a_masik_szal_leallitasa_nem_erinti_az_exportot() -> Eredmeny {
        let jelzo = uj();
        std::thread::spawn(|| {
            leallitas_kerese();
            assert!(!crate::exportalas::export_fut(), "idegen exportot lát");
        })
        .join()
        .map_err(|_| "a másik szál elszállt".to_owned())?;
        assert!(crate::exportalas::export_fut(), "a saját export eltűnt");
        assert!(!jelzo.0.load(std::sync::atomic::Ordering::Relaxed));
        // ellenpróba: a saját szál kérése eléri
        leallitas_kerese();
        assert!(jelzo.0.load(std::sync::atomic::Ordering::Relaxed));
        Ok(())
    }
    /// Megszakadt export, régi ini, határidő és ini-elsőbbség (#1007).
    #[test]
    fn a_leallitott_export_a_celmappat_epen_hagyja() -> Eredmeny {
        let gyoker = std::env::temp_dir().join(format!("pr-1007-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        let (forras, cel) = (gyoker.join("forras"), gyoker.join("cel"));
        for mappa in [&forras, &cel] {
            fs::create_dir_all(mappa).map_err(|e| e.to_string())?;
        }
        let olvas = |ut: &Path| fs::read_to_string(ut).map_err(|e| e.to_string());
        let ir = |ut: &Path, sz: &str| fs::write(ut, sz).map_err(|e| e.to_string());
        for nev in ["a.jpg", "b.jpg"] {
            image::RgbImage::from_pixel(32, 24, image::Rgb([200, 30, 30]))
                .save(forras.join(nev))
                .map_err(|e| e.to_string())?;
            ir(&cel.join(nev), "régi tartalom")?;
        }
        ir(&forras.join(".picasa.ini"), "[a.jpg]\ncaption=Első\n")?;
        ir(&cel.join(".picasa.ini"), "[b.jpg]\ncaption=Régi felirat\n")?;
        let utak = || vec![forras.join("a.jpg"), forras.join("b.jpg")];
        let b = Beallitasok::default();
        let mut allit = |kesz: usize, _: usize| {
            if kesz == 1 {
                leallitas_kerese()
            }
        };
        let j = fut(utak(), &cel, &mut allit);
        let kep = image::open(cel.join("a.jpg")).map_err(|e| e.to_string())?;
        let ini = olvas(&cel.join(".picasa.ini"))?;
        assert!(
            j.kesz.len() == 1 && (kep.width(), kep.height()) == (32, 24),
            "nem ép"
        );
        assert!(
            olvas(&cel.join("b.jpg"))? == "régi tartalom",
            "régi fájl elveszett"
        );
        assert!(
            ini.contains("caption=Első") && ini.contains("caption=Régi felirat"),
            "{ini}"
        );
        let jelzo = uj();
        leallitas_kerese();
        let j = ej(utak(), None, &cel, &b, true, &mut |_, _| {}, jelzo);
        assert!(j.kesz.is_empty() && olvas(&cel.join("b.jpg"))? == "régi tartalom");
        assert!(olvas(&cel.join(".picasa.ini"))?.contains("Régi felirat"));
        let _jelzo = uj();
        leallitas_kerese();
        let j = exportal_indexbol_haladassal(utak(), None, &cel, &b, false, &mut |_, _| {}, |_| {});
        assert_eq!(j.kesz.len(), 2, "az e-mail futása leállt");
        ir(&cel.join("a.txt"), "a")?;
        ir(&cel.join(".pr-export-regi-0"), "régi félretett")?;
        let mut hiv = 0;
        let eredmeny = cel_uritese(&cel, &[], &mut |a, b| {
            hiv += 1;
            if hiv == 2 {
                Err(std::io::Error::other("második átnevezés hibája"))
            } else {
                fs::rename(a, b)
            }
        });
        assert!(
            eredmeny.is_err() && olvas(&cel.join("a.txt"))? == "a",
            "nem állt vissza"
        );
        assert!(olvas(&cel.join(".pr-export-regi-0"))? == "régi félretett");
        assert!(
            !cel.join(".pr-export-regi-1").exists(),
            "félretett fájl maradt"
        );
        ir(&forras.join(".picasa.ini"), "[a.jpg]\ncaption=ő ű\n")?;
        let regi = b"[a.jpg]\ncaption=R\xe9gi\nkeywords=regi\nstar=yes\nfaces=face(1)\nfilters=bw=1;\ncrop=rect64(1)\nrotate=rotate(1)\nflipped=flipped(1)\ntext=x\ntextactive=1\n[b.jpg]\nfilters=bw=1;\ncaption=M\xe1sik\n";
        fs::write(cel.join(".picasa.ini"), regi).map_err(|e| e.to_string())?;
        ir(&cel.join("Picasa.ini"), "[c.jpg]\ncaption=Régi Picasa\n")?;
        let j = fut(utak(), &cel, &mut allit);
        let ini = olvas(&cel.join(".picasa.ini"))?;
        assert!(
            j.kesz.len() == 1 && ini.contains("ő ű") && ini.contains("Másik"),
            "{ini}"
        );
        assert!(
            ini.contains("Régi Picasa") && ini.matches("filters=").count() == 1,
            "{ini}"
        );
        assert!(
            !ini.contains("textactive") && !ini.contains("rotate"),
            "{ini}"
        );
        assert!(
            !ini.contains("star=") && !ini.contains("keywords=") && !ini.contains("faces="),
            "{ini}"
        );
        ir(&cel.join("regi.txt"), "régi")?;
        ir(&forras.join("rossz.jpg"), "nem kép")?;
        let j = fut(
            vec![forras.join("a.jpg"), forras.join("rossz.jpg")],
            &cel,
            &mut |_, _| {},
        );
        assert!((j.kesz.len(), j.hibas.len()) == (1, 1) && !cel.join("regi.txt").exists());
        ir(&cel.join(".picasa.ini"), "[b.jpg]\ncaption=félretett\n")?;
        let cel_klon = cel.clone();
        let mut haladas = move |kesz: usize, _: usize| {
            if kesz == 1 {
                // a kész kép felirata már lemezen van, a helyére mappa kerül
                let _ = fs::remove_file(cel_klon.join(".picasa.ini"));
                let _ = fs::create_dir(cel_klon.join(".picasa.ini"));
                leallitas_kerese();
            }
        };
        let j = fut(utak(), &cel, &mut haladas);
        assert!(
            j.okok.iter().any(|ok| ok.contains("megmaradt")),
            "{:?}",
            j.okok
        );
        assert!(
            j.hibas.len() == j.okok.len() && j.hibas.iter().any(|u| u.ends_with(".picasa.ini"))
        );
        let megmaradt = fs::read_dir(&cel)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .any(|e| olvas(&e.path()).is_ok_and(|sz| sz.contains("félretett")));
        assert!(megmaradt, "a félretett régi ini eltűnt");
        let _ = fs::remove_file(forras.join(".picasa.ini"));
        let _ = fs::remove_dir_all(cel.join(".picasa.ini"));
        ir(
            &cel.join(".picasa.ini"),
            "[a.jpg]\nfilters=bw=1;\n[b.jpg]\ncaption=Másik\n",
        )?;
        let j = fut(utak(), &cel, &mut allit);
        let ini = olvas(&cel.join(".picasa.ini"))?;
        assert!(
            j.kesz.len() == 1 && !ini.contains("[a.jpg]") && ini.contains("[b.jpg]"),
            "{ini}"
        );
        for sorrend in [0, 1] {
            let cel2 = gyoker.join(format!("ini{sorrend}"));
            fs::create_dir_all(&cel2).map_err(|e| e.to_string())?;
            ir(&cel2.join(".picasa.ini"), "[x.jpg]\ncaption=új sor\n")?;
            let (pontos, nagy) = (cel2.join("pontos"), cel2.join("nagy"));
            ir(
                &pontos,
                "[x.jpg]\ncaption=régi pontos\n[y.jpg]\ncaption=régi pontos\n",
            )?;
            ir(
                &nagy,
                "[x.jpg]\ncaption=régi nagy\n[y.jpg]\ncaption=régi nagy\n",
            )?;
            let parok = vec![
                (cel2.join(".picasa.ini"), pontos),
                (cel2.join("Picasa.ini"), nagy),
            ];
            let parok = if sorrend == 0 {
                parok
            } else {
                parok.into_iter().rev().collect()
            };
            assert!(regi_tartalom_rendezese(parok, true, &[]).is_empty());
            let ini = olvas(&cel2.join(".picasa.ini"))?;
            assert!(
                ini.contains("caption=új sor") && ini.contains("caption=régi pontos"),
                "{ini}"
            );
            assert!(!ini.contains("régi nagy"), "{ini}");
        }
        ir(&forras.join(".picasa.ini"), "[a.jpg]\ncaption=Első\n")?;
        let _ = fs::remove_dir_all(cel.join(".picasa.ini"));
        ir(&cel.join(".picasa.ini"), "[b.jpg]\ncaption=Régi felirat\n")?;
        ir(&cel.join("b.jpg"), "régi tartalom")?;
        let (indult_ki, indult_be) = std::sync::mpsc::channel();
        let (enged_ki, enged_be) = std::sync::mpsc::channel();
        let jelzo = uj();
        let szal = {
            let (cel, utak) = (cel.clone(), utak());
            std::thread::spawn(move || {
                let mut haladas = |kesz: usize, _: usize| {
                    if kesz == 1 {
                        let _ = indult_ki.send(());
                        let _ = enged_be.recv();
                    }
                };
                ej(utak, None, &cel, &b, true, &mut haladas, jelzo)
            })
        };
        indult_be
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| e.to_string())?;
        ir(&cel.join(".pr-export-9.tmp"), "félkész")?;
        hatarido_rendezes();
        let ini = olvas(&cel.join(".picasa.ini"))?;
        assert!(
            ini.contains("caption=Első") && ini.contains("caption=Régi felirat"),
            "{ini}"
        );
        assert!(
            olvas(&cel.join("b.jpg"))? == "régi tartalom" && !cel.join(".pr-export-9.tmp").exists()
        );
        leallitas_kerese();
        enged_ki.send(()).map_err(|e| e.to_string())?;
        let j = szal
            .join()
            .map_err(|_| "az export szála elszállt".to_owned())?;
        assert_eq!(j.kesz.len(), 1, "nem kép határán állt meg");
        // kész export után sem .bak, sem félretett régi fájl nem marad (#1007)
        let j = fut(utak(), &cel, &mut |_, _| {});
        assert_eq!(j.kesz.len(), 2);
        let nevek: Vec<String> = fs::read_dir(&cel)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            !nevek
                .iter()
                .any(|n| n.ends_with(".bak") || n.starts_with(".pr-export-regi")),
            "{nevek:?}"
        );
        // a visszaállítás hibája a félretett fájl nevével az üzenetbe kerül, fajtája marad (#1007)
        let cel3 = gyoker.join("visszaallitas");
        fs::create_dir_all(&cel3).map_err(|e| e.to_string())?;
        ir(&cel3.join("a.txt"), "a")?;
        ir(&cel3.join("b.txt"), "b")?;
        let mut elso: Option<std::path::PathBuf> = None;
        let eredmeny = cel_uritese(&cel3, &[], &mut |a, b| {
            if let Some(elso) = &elso {
                let _ = fs::create_dir(elso);
                Err(std::io::Error::other("átnevezés hibája"))
            } else {
                elso = Some(a.to_path_buf());
                fs::rename(a, b)
            }
        });
        let (fajta, ok) = eredmeny.err().ok_or("nem hibázott")?;
        assert_eq!(fajta, "delete");
        assert!(
            ok.contains(".pr-export-regi-") && ok.contains("visszaállítása"),
            "{ok}"
        );
        // a foglalt helyű régi fájl egyetlen példánya a félretett néven megmarad (#1007)
        let maradt = ["a", "b"]
            .iter()
            .any(|t| fs::read_to_string(cel3.join(".pr-export-regi-1")).is_ok_and(|s| s == *t));
        assert!(maradt, "a félretett régi fájl elveszett");
        let _ = fs::remove_dir_all(&gyoker);
        Ok(())
    }
}
#[cfg(test)]
#[path = "exportalas_felulet_tesztek.rs"]
mod felulet_tesztek;

#[cfg(test)]
mod tesztek {
    use super::*;
    #[test]
    fn az_eredmeny_a_hibas_kepek_nevet_es_okat_is_kiirja() {
        let j = Jelentes {
            kesz: vec![PathBuf::from("a.jpg")],
            hibas: vec![PathBuf::from("/x/0.jpg")],
            okok: vec!["üres névnél nem törölhető".into()],
            hiba_fajta: "ures-nev",
        };
        let szoveg = eredmeny_szoveg(&j);
        assert!(
            szoveg.starts_with("1 kép exportálva, 1 sikertelen."),
            "{szoveg}"
        );
        assert!(szoveg.contains("0.jpg: üres névnél"), "{szoveg}");
        assert!(!szoveg.contains("forrásképet tartalmaz"), "{szoveg}");
    }
    #[test]
    fn a_hibauzenet_a_fejlec_es_legfeljebb_ot_fajl_az_okkal() {
        let j = Jelentes {
            kesz: Vec::new(),
            hibas: (0..7)
                .map(|i| PathBuf::from(format!("/x/{i}.jpg")))
                .collect(),
            okok: (0..7).map(|i| format!("ok-{i}")).collect(),
            hiba_fajta: "write",
        };
        let sorok: Vec<String> = eredmeny_szoveg(&j).lines().map(str::to_owned).collect();
        assert_eq!(sorok.len(), 7, "{sorok:?}");
        assert_eq!(sorok[0], "0 kép exportálva, 7 sikertelen.");
        assert!(sorok[1].starts_with("Lemezhiba miatt"), "{sorok:?}");
        assert_eq!(sorok[2], "0.jpg: ok-0");
        assert_eq!(sorok[6], "4.jpg: ok-4");
    }
    #[test]
    fn minden_hibafajtanak_a_picasapy_fejlece_van() {
        for (fajta, eleje) in [
            ("destdir", "A célkönyvtár"),
            ("delete", "Belső hiba történt az előző album"),
            ("remove", "Belső hiba történt egy könyvtár"),
            ("scan", "Belső hiba történt a könyvtárakban"),
            ("write", "Lemezhiba"),
        ] {
            let fejlec = hibafajta_fejlece(fajta);
            assert!(fejlec.is_some_and(|f| f.starts_with(eleje)), "{fajta}");
        }
        assert_eq!(hibafajta_fejlece("forras"), None);
    }
    #[test]
    fn a_cel_tartalma_hibaja_nem_tunik_el() {
        let hianyzo = std::env::temp_dir().join("pr-export-738-hianyzo-cel");
        assert_eq!(cel_tartalma(&hianyzo), Ok(false));
        let fajl = std::env::temp_dir().join(format!("pr-export-738-fajl-{}", std::process::id()));
        assert!(std::fs::write(&fajl, "x").is_ok());
        assert!(cel_tartalma(&fajl).is_err());
        let _ = std::fs::remove_file(&fajl);
    }
}
