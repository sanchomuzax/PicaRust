//! A fájl-vágólap menükéréseinek felületkezelőbe irányítása.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::racsmodell::Allapot;
use crate::{AppWindow, AthelyezesAllapot};

use super::{super::Kezelo, FeluletiEsemeny};

impl Kezelo {
    /// A kép helyi menüje innen tudja a kijelölés első képét és darabszámát.
    pub(crate) fn kijeloles_kozzetetele(&self, app: &AppWindow) {
        let kijelolt = self.kijeloles.kijelolt();
        kijelolt_utak_beallit(app, &self.allapot.borrow(), kijelolt, &self.felulet_ki);
        let kijelolt_db = i32::try_from(kijelolt.len()).unwrap_or(i32::MAX);
        app.set_kijelolt_db(kijelolt_db);
        let elso = kijelolt.iter().min().and_then(|&id| i32::try_from(id).ok());
        let helyi = app.global::<crate::HelyiMenuAllapot>();
        helyi.set_kijelolt_db(kijelolt_db);
        helyi.set_elso_kijelolt(elso.unwrap_or(-1));
        app.set_fokuszalt_kep(
            self.kijeloles
                .kurzor()
                .and_then(|id| i32::try_from(id).ok())
                .unwrap_or(-1),
        );
        app.set_van_foto_kijeloles(crate::mentes_masolat::van_foto_kijeloles(
            &self.allapot.borrow(),
        ));
        self.allapotsor(app);
    }
}

pub(super) fn kijelolt_utak_beallit(
    app: &AppWindow,
    allapot: &Allapot,
    kijelolt: &[usize],
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    let foto_utak: Vec<SharedString> = allapot
        .fotok
        .iter()
        .map(|foto| foto.ut.to_string_lossy().into_owned().into())
        .collect();
    let mut idk = kijelolt.to_vec();
    idk.sort_unstable();
    let kijelolt_utak: Vec<SharedString> = idk
        .iter()
        .filter_map(|&id| allapot.fotok.get(id))
        .filter(|foto| foto.fajta() != Some(pr_scan::fajltipusok::Fajta::Video))
        .map(|foto| foto.ut.to_string_lossy().into_owned().into())
        .collect();
    let felulet = app.global::<AthelyezesAllapot>();
    felulet.set_foto_utak(ModelRc::new(VecModel::from(foto_utak)));
    felulet.set_kijelolt_utak(ModelRc::new(VecModel::from(kijelolt_utak)));
    let szoveg_ut = felulet
        .get_kijelolt_utak()
        .row_data(0)
        .map(|ut| PathBuf::from(ut.as_str()));
    felulet.set_kijelolt_szoveg_van(false);
    if let Some(ut) = szoveg_ut {
        szovegreteg_elerheto(&ut, felulet_ki.clone());
    }
}

pub(super) fn fajlmuvelet_keres(kezelo: &mut Kezelo, app: &AppWindow, kod: i32) {
    match kod {
        0 => kezelo.athelyezes.vagolap_beillesztes(app),
        1 => szovegreteg_masolasa(kezelo, app),
        2 => szovegreteg_beillesztese(kezelo, app),
        3 => {
            let szoveg = app
                .global::<AthelyezesAllapot>()
                .get_utvonal_vagolap_szoveg()
                .to_string();
            std::thread::spawn(move || {
                if let Err(hiba) = rendszer_vagolap_ir(&szoveg) {
                    crate::naplo(&format!(
                        "a teljes útvonal vágólapra másolása nem sikerült: {hiba}"
                    ));
                }
            });
        }
        4 => {
            let pixelek = app.get_nezo_kep().to_rgb8();
            std::thread::spawn(move || {
                let eredmeny = pixelek
                    .ok_or_else(|| "a megjelenített kép képpontjai nem olvashatók".to_owned())
                    .and_then(kep_png)
                    .and_then(|png| rendszer_vagolap_ir_kep(&png).map_err(|hiba| hiba.to_string()));
                if let Err(hiba) = eredmeny {
                    crate::naplo(&format!(
                        "a megjelenített kép vágólapra másolása nem sikerült: {hiba}"
                    ));
                }
            });
        }
        _ => {}
    }
}

pub(super) fn szoveg_vagolap_olvasva(
    app: &AppWindow,
    ut: &Path,
    szoveg: Option<String>,
    masolas: bool,
) {
    let felulet = app.global::<AthelyezesAllapot>();
    if !celutak(app).first().is_some_and(|aktualis| aktualis == ut) {
        return;
    }
    felulet.set_kijelolt_szoveg_van(szoveg.is_some());
    if masolas {
        if let Some(szoveg) = szoveg {
            felulet.set_szoveg_vagolap(szoveg.into());
            felulet.set_szoveg_vagolap_van(true);
        }
    }
}

fn szovegreteg_elerheto(ut: &Path, kuldo: Sender<FeluletiEsemeny>) {
    let ut = ut.to_path_buf();
    std::thread::spawn(move || {
        let szoveg = fajlnev(&ut).and_then(|nev| {
            pr_ini::iras::szovegreteg_olvas(&ut.with_file_name(".picasa.ini"), nev)
                .ok()
                .flatten()
        });
        let _ = kuldo.send(FeluletiEsemeny::SzovegVagolapOlvasva(ut, szoveg, false));
    });
}

fn celutak(app: &AppWindow) -> Vec<PathBuf> {
    let felulet = app.global::<AthelyezesAllapot>();
    if app.get_nezo_nyitva() {
        let filmszalag = app.get_nezo_filmszalag();
        return (0..filmszalag.row_count())
            .filter_map(|index| filmszalag.row_data(index))
            .find(|cella| cella.aktualis)
            .and_then(|cella| {
                felulet
                    .get_foto_utak()
                    .row_data(usize::try_from(cella.id).ok()?)
            })
            .map(|ut| vec![PathBuf::from(ut.as_str())])
            .unwrap_or_default();
    }
    let utak = felulet.get_kijelolt_utak();
    (0..utak.row_count())
        .filter_map(|index| utak.row_data(index))
        .map(|ut| PathBuf::from(ut.as_str()))
        .collect()
}

fn szovegreteg_masolasa(kezelo: &Kezelo, app: &AppWindow) {
    let Some(ut) = celutak(app).into_iter().next() else {
        return;
    };
    szovegreteg_olvasasa(ut, kezelo.felulet_ki.clone());
}

fn szovegreteg_olvasasa(ut: PathBuf, kuldo: Sender<FeluletiEsemeny>) {
    std::thread::spawn(move || {
        let szoveg = fajlnev(&ut).and_then(|nev| {
            pr_ini::iras::szovegreteg_olvas(&ut.with_file_name(".picasa.ini"), nev)
                .ok()
                .flatten()
        });
        let _ = kuldo.send(FeluletiEsemeny::SzovegVagolapOlvasva(ut, szoveg, true));
    });
}

fn szovegreteg_beillesztese(kezelo: &Kezelo, app: &AppWindow) {
    let felulet = app.global::<AthelyezesAllapot>();
    let mut utak = celutak(app);
    utak.retain(|ut| {
        pr_scan::fajltipusok::media_fajta(ut) != Some(pr_scan::fajltipusok::Fajta::Video)
    });
    if utak.is_empty() {
        return;
    }
    let puffer = felulet.get_szoveg_vagolap().to_string();
    let van_puffer = felulet.get_szoveg_vagolap_van();
    let kuldo = kezelo.felulet_ki.clone();
    std::thread::spawn(move || {
        let eredmeny = (|| {
            let szoveg = if van_puffer {
                let elso = utak
                    .first()
                    .ok_or_else(|| "nincs kijelölt kép".to_owned())?;
                pr_ini::iras::szovegreteg_olvas(
                    &elso.with_file_name(".picasa.ini"),
                    fajlnev(elso).ok_or_else(|| "hibás képfájlnév".to_owned())?,
                )
                .map_err(|hiba| hiba.to_string())?
                .ok_or_else(|| "a kijelölt képen nincs szövegréteg".to_owned())?
            } else {
                puffer
            };
            let backuphash =
                crate::szerkeszto::aktualis_backuphash().map_err(|hiba| hiba.to_string())?;
            let mut kesz = 0;
            for ut in utak {
                let Some(nev) = fajlnev(&ut) else { continue };
                pr_ini::iras::szovegreteg_ir(
                    &ut.with_file_name(".picasa.ini"),
                    nev,
                    &szoveg,
                    &backuphash,
                )
                .map_err(|hiba| format!("{}: {hiba}", ut.display()))?;
                kesz += 1;
            }
            Ok(kesz)
        })();
        let _ = kuldo.send(FeluletiEsemeny::SzovegVagolapIrva(eredmeny));
    });
}

fn fajlnev(ut: &Path) -> Option<&str> {
    ut.file_name()?.to_str()
}

fn rendszer_vagolap_ir(szoveg: &str) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let parancsok = [(
        "powershell",
        vec![
            "-NoProfile",
            "-STA",
            "-Command",
            "$text = [Console]::In.ReadToEnd(); Set-Clipboard -Value $text",
        ],
    )];
    #[cfg(target_os = "macos")]
    let parancsok = [("pbcopy", Vec::new())];
    #[cfg(target_os = "linux")]
    let parancsok = [
        ("wl-copy", Vec::new()),
        ("xclip", vec!["-selection", "clipboard"]),
        ("xsel", vec!["--clipboard", "--input"]),
    ];
    for (program, argumentumok) in parancsok {
        let inditas = Command::new(program)
            .args(argumentumok)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut gyerek) = inditas else { continue };
        if let Some(mut bemenet) = gyerek.stdin.take() {
            use std::io::Write;
            bemenet.write_all(szoveg.as_bytes())?;
        }
        return Ok(());
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "nem található rendszer-vágólap segédprogram",
    ))
}

fn kep_png(pixelek: slint::SharedPixelBuffer<slint::Rgb8Pixel>) -> Result<Vec<u8>, String> {
    let kep = image::RgbImage::from_raw(
        pixelek.width(),
        pixelek.height(),
        pixelek.as_bytes().to_vec(),
    )
    .ok_or_else(|| "a megjelenített kép képpontjai hibásak".to_owned())?;
    let mut puffer = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(kep)
        .write_to(&mut puffer, image::ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    Ok(puffer.into_inner())
}

fn rendszer_vagolap_ir_kep(png: &[u8]) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    let parancsok = [(
        "powershell",
        vec![
            "-NoProfile",
            "-STA",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; $m = New-Object IO.MemoryStream; [Console]::OpenStandardInput().CopyTo($m); $m.Position = 0; $i = [Drawing.Image]::FromStream($m); [Windows.Forms.Clipboard]::SetImage($i)",
        ],
    )];
    #[cfg(target_os = "macos")]
    let parancsok = [(
        "osascript",
        vec![
            "-e",
            "set the clipboard to (read (POSIX file \"/dev/stdin\") as «class PNGf»)",
        ],
    )];
    #[cfg(target_os = "linux")]
    let parancsok = [
        ("wl-copy", vec!["--type", "image/png"]),
        (
            "xclip",
            vec!["-selection", "clipboard", "-t", "image/png", "-i"],
        ),
    ];
    let mut utolso_hiba = None;
    for (program, argumentumok) in parancsok {
        let inditas = Command::new(program)
            .args(argumentumok)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut gyerek) = inditas else {
            continue;
        };
        let iras = match gyerek.stdin.take() {
            Some(mut bemenet) => bemenet.write_all(png),
            None => Err(std::io::Error::other("nem nyílt meg a vágólap bemenete")),
        };
        if let Err(hiba) = iras {
            let _ = gyerek.kill();
            let _ = gyerek.wait();
            utolso_hiba = Some(hiba);
            continue;
        }
        if let Some(statusz) = gyerek.try_wait()? {
            if statusz.success() {
                return Ok(());
            }
            utolso_hiba = Some(std::io::Error::other(format!(
                "a vágólap program hibakóddal állt le: {statusz}"
            )));
            continue;
        }
        return Ok(());
    }
    Err(utolso_hiba.unwrap_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "nem található képet fogadó rendszer-vágólap",
        )
    }))
}

#[cfg(test)]
mod tesztek {
    use slint::{ComponentHandle, ModelRc, VecModel};

    use super::*;

    #[test]
    fn a_nezo_kep_png_kimenete_megorzia_a_pontszineket() -> Result<(), String> {
        let pixelek = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
            &[255, 0, 0, 0, 0, 255],
            2,
            1,
        );
        let png = kep_png(pixelek)?;
        let dekodolt = image::load_from_memory(&png)
            .map_err(|hiba| hiba.to_string())?
            .to_rgb8();
        assert_eq!(dekodolt.dimensions(), (2, 1));
        assert_eq!(dekodolt.get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(dekodolt.get_pixel(1, 0).0, [0, 0, 255]);
        Ok(())
    }

    #[test]
    fn a_kijelolt_reteg_ellenorzese_nem_irja_felul_a_szoveg_vagolapot() -> Result<(), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let ut = PathBuf::from("kijelolt.jpg");
        let felulet = app.global::<AthelyezesAllapot>();
        felulet.set_kijelolt_utak(ModelRc::new(VecModel::from(vec![ut
            .to_string_lossy()
            .into_owned()
            .into()])));
        felulet.set_szoveg_vagolap("előzőleg másolt szöveg".into());

        szoveg_vagolap_olvasva(&app, &ut, Some("a képen levő szöveg".to_owned()), false);

        assert_eq!(
            felulet.get_szoveg_vagolap().as_str(),
            "előzőleg másolt szöveg",
            "a kijelölés ellenőrzése csak az elérhetőséget frissítheti"
        );
        assert!(felulet.get_kijelolt_szoveg_van());
        szoveg_vagolap_olvasva(&app, &ut, Some("újonnan másolt réteg".to_owned()), true);
        assert_eq!(
            felulet.get_szoveg_vagolap().as_str(),
            "újonnan másolt réteg"
        );
        assert!(felulet.get_szoveg_vagolap_van());
        Ok(())
    }
}
