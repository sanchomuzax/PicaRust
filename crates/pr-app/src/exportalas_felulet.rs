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
pub(super) struct ExportInditas {
    pub(super) utak: Vec<PathBuf>,
    pub(super) cel: PathBuf,
    /// A választott hely; csak az elindult export tárolja.
    pub(super) hely: String,
    /// Üres mappanévnél a cél maga a választott hely: az Igen sem törli a tartalmát.
    pub(super) urithet: bool,
    pub(super) beallitasok: Beallitasok,
    pub(super) gyorstar: Option<PathBuf>,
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

    fn export_indit(&mut self, app: &AppWindow, inditas: ExportInditas, urites: bool) {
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
            let jelentes = crate::exportalas::exportal_indexbol_haladassal(
                utak,
                gyorstar.as_deref(),
                &cel,
                &b,
                urites,
                &mut haladas,
                crate::naplo,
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
