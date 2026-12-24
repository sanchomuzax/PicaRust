//! Az Exportálás Tallózás gombja, a meglévő célmappa kérdése, a valódi haladás és a
//! hibalista (#738), a PicasaPy szerint; minden lemezművelet háttérszálon fut.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;

use slint::ComponentHandle;

use super::exportalas_beallitas::ExportBeallitasok;
use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::exportalas::{Beallitasok, Jelentes};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap};

/// Utak, cél, beállítások, gyorstár, üres név, mentendő beállítások.
pub(super) struct ExportInditas(
    pub(super) Vec<PathBuf>,
    pub(super) PathBuf,
    pub(super) Beallitasok,
    pub(super) Option<PathBuf>,
    pub(super) bool,
    pub(super) ExportBeallitasok,
);

pub(super) enum ExportUzenet {
    Halad(usize, usize),
    Kesz(Jelentes),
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

fn eredmeny_szoveg(jelentes: &Jelentes) -> String {
    let mut szoveg = format!("{} kép exportálva", jelentes.kesz.len());
    if jelentes.hibas.is_empty() {
        return format!("{szoveg}.");
    }
    szoveg.push_str(&format!(", {} sikertelen.", jelentes.hibas.len()));
    // a hibás képek neve és oka soronként, ahogy a PicasaPy kiírja
    for (ut, ok) in jelentes.hibas.iter().zip(&jelentes.okok) {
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
            Err(_) => {}
        }
    }

    pub(super) fn export_ellenorzes(&mut self, inditas: ExportInditas) {
        let cel = inditas.1.clone();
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
            self.export_indit(app, inditas, true)
        } else {
            bezar(app)
        }
    }

    fn export_indit(&mut self, app: &AppWindow, inditas: ExportInditas, urites: bool) {
        let ExportInditas(utak, cel, b, gyorstar, nev_ures, tarolt) = inditas;
        // a hely csak az export indításakor mentődik, a Nem válasz után nem
        tarolt.ment(self.export_iro.as_ref(), gyorstar.as_deref());
        self.export_beallitas = Some(tarolt);
        let f = app.global::<AthelyezesAllapot>();
        f.set_cim("Exportálás mappába".into());
        f.set_cel_szoveg(format!("Exportálás ide: {}", cel.display()).into());
        f.set_szamlalo(format!("0 / {} kép exportálása", utak.len()).into());
        f.set_arany(0.0);
        f.set_torles_jelolo(false);
        f.set_lap(AthelyezesLap::Halad);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let mut haladas = |k, o| {
                let _ = ki.clone().send(ExportUzenet::Halad(k, o));
            };
            let jelentes = crate::exportalas::exportal_indexbol_haladassal(
                utak,
                gyorstar.as_deref(),
                &cel,
                &b,
                (urites, nev_ures),
                &mut haladas,
                crate::naplo,
            );
            let _ = ki.send(ExportUzenet::Kesz(jelentes));
        });
        self.szakasz = Szakasz::ExportalasVegrehajtas(be);
    }

    pub(super) fn export_haladas_utem(&mut self, app: &AppWindow, be: Receiver<ExportUzenet>) {
        let f = app.global::<AthelyezesAllapot>();
        loop {
            match be.try_recv() {
                Ok(ExportUzenet::Halad(kesz, osszes)) => {
                    f.set_szamlalo(format!("{kesz} / {osszes} kép exportálása").into());
                    f.set_arany(kesz as f32 / osszes.max(1) as f32);
                }
                Ok(ExportUzenet::Kesz(jelentes)) => {
                    let hibas = !jelentes.hibas.is_empty();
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
}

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
    fn a_cel_tartalma_hibaja_nem_tunik_el() {
        let hianyzo = std::env::temp_dir().join("pr-export-738-hianyzo-cel");
        assert_eq!(cel_tartalma(&hianyzo), Ok(false));
        let fajl = std::env::temp_dir().join(format!("pr-export-738-fajl-{}", std::process::id()));
        assert!(std::fs::write(&fajl, "x").is_ok());
        assert!(cel_tartalma(&fajl).is_err());
        let _ = std::fs::remove_file(&fajl);
    }
}
