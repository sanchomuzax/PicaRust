//! A kijelölt fotók PDF-be rendezése (#982). A képolvasás, szerkesztett render
//! és PDF-kódolás a hívó háttérszálán fut.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::RgbImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static PDF_TEMP_SORSZAM: AtomicU64 = AtomicU64::new(0);

/// A PicasaPy méretválasztójának első szeletben megjelenő fotóméretei.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Meret {
    TizTizenot,
    TizenharomTizennyolc,
    TizenotHusz,
    HuszHuszonot,
    TeljesOldal,
}

impl Meret {
    pub(crate) fn index(index: i32) -> Self {
        match index {
            0 => Self::TizTizenot,
            1 => Self::TizenharomTizennyolc,
            2 => Self::TizenotHusz,
            3 => Self::HuszHuszonot,
            _ => Self::TeljesOldal,
        }
    }

    /// A PicasaPy QPrinter A4 MediaBoxa és a 24 pontos nyomtatható margó.
    fn lap(self, elemszam: usize) -> (f64, f64, f64, f64, usize, usize, bool) {
        const A4_RÖVID: f64 = 595.0;
        const A4_HOSSZ: f64 = 842.0;
        const MARGÓ: f64 = 24.0;
        if self == Self::TeljesOldal {
            return (
                A4_RÖVID,
                A4_HOSSZ,
                A4_RÖVID - 2.0 * MARGÓ,
                A4_HOSSZ - 2.0 * MARGÓ,
                1,
                1,
                true,
            );
        }
        let (w_cm, h_cm) = match self {
            Self::TizTizenot => (10.0, 15.0),
            Self::TizenharomTizennyolc => (13.0, 18.0),
            Self::TizenotHusz => (15.0, 20.0),
            Self::HuszHuszonot => (20.0, 25.0),
            Self::TeljesOldal => unreachable!(),
        };
        let cell_w = w_cm / 2.54 * 72.0;
        let cell_h = h_cm / 2.54 * 72.0;
        let printable_w = A4_RÖVID - 2.0 * MARGÓ;
        let printable_h = A4_HOSSZ - 2.0 * MARGÓ;
        let (normal_cols, normal_rows) = racs(printable_w, printable_h, cell_w, cell_h);
        let (swapped_cols, swapped_rows) = racs(printable_w, printable_h, cell_h, cell_w);
        let normal_capacity = normal_cols.saturating_mul(normal_rows);
        let swapped_capacity = swapped_cols.saturating_mul(swapped_rows);
        if normal_capacity == 0 && swapped_capacity == 0 {
            return (
                A4_RÖVID,
                A4_HOSSZ,
                printable_w,
                printable_h,
                1,
                1,
                true,
            );
        }
        let swap = normal_capacity == 0
            || (swapped_capacity > 0
                && elemszam.div_ceil(swapped_capacity) < elemszam.div_ceil(normal_capacity));
        if swap {
            (
                A4_RÖVID,
                A4_HOSSZ,
                cell_h,
                cell_w,
                swapped_cols,
                swapped_rows,
                false,
            )
        } else {
            (
                A4_RÖVID,
                A4_HOSSZ,
                cell_w,
                cell_h,
                normal_cols,
                normal_rows,
                false,
            )
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Illesztes {
    TeljesKep,
    Lapkitolto,
}

#[derive(Clone, Copy, Debug)]
struct Hely {
    kep: usize,
    x: f64,
    y: f64,
    szel: f64,
    mag: f64,
}

#[derive(Clone, Debug)]
struct Lap {
    szel: f64,
    mag: f64,
    helyek: Vec<Hely>,
}

/// Egy kijelölt fotó a PicasaPy mentett szűrőivel, vágásával és forgatásával.
pub(crate) fn foto_render(ut: &Path) -> Result<RgbImage, String> {
    let forras = crate::munkasok::teljes_forras(ut)?;
    let forgatas = crate::belyeg_szerkesztes::Szerkesztesek::uj()
        .olvas(ut)
        .forgatas();
    let (kep, _) = crate::munkasok::teljes_mentett_kep(&forras, ut, forgatas);
    RgbImage::from_raw(kep.szel, kep.mag, kep.rgb)
        .ok_or_else(|| "a renderelt kép mérete érvénytelen".to_owned())
}

/// Kisméretű előnézetet ad, hogy a felület szálközi üzenete ne tartson nagy képet.
pub(crate) fn elonezet(ut: &Path) -> Result<RgbImage, String> {
    let kep = foto_render(ut)?;
    let (szel, mag) = elonezeti_meret(kep.width(), kep.height(), 360, 240);
    Ok(imageops::resize(&kep, szel, mag, FilterType::Lanczos3))
}

fn elonezeti_meret(szel: u32, mag: u32, max_szel: u32, max_mag: u32) -> (u32, u32) {
    let arany = (max_szel as f64 / szel.max(1) as f64)
        .min(max_mag as f64 / mag.max(1) as f64);
    (
        (szel as f64 * arany).round().max(1.0) as u32,
        (mag as f64 * arany).round().max(1.0) as u32,
    )
}

/// A nyomtatható lapok száma: FullPage képenként egy lap, fotóméretnél a PicasaPy-rács szerint.
pub(crate) fn lapszam(fotok: usize, peldany: usize, meret: Meret) -> usize {
    if fotok == 0 || peldany == 0 {
        return 0;
    }
    let darab = fotok.saturating_mul(peldany);
    let (_, _, _, _, cols, rows, teljes_oldal) = meret.lap(darab);
    if teljes_oldal {
        darab
    } else {
        darab.div_ceil(cols.saturating_mul(rows))
    }
}

/// Előnézeti lapot rajzol a háttérszálon, a fizikai méret és a másolatszám szerint.
pub(crate) fn lap_elonezet(
    fotok: &[RgbImage],
    peldany: usize,
    meret: Meret,
    illesztes: Illesztes,
    sorszam: usize,
) -> Option<RgbImage> {
    let lapok = lapok(fotok.len(), peldany, meret);
    let lap = lapok.get(sorszam)?;
    let cel_w = (lap.szel / 2.0).round().max(1.0) as u32;
    let cel_h = (lap.mag / 2.0).round().max(1.0) as u32;
    let mut eredmeny = RgbImage::from_pixel(cel_w, cel_h, image::Rgb([255, 255, 255]));
    for hely in &lap.helyek {
        let forras = &fotok[hely.kep];
        let arany = forras.width() as f64 / forras.height().max(1) as f64;
        let cella_arany = hely.szel / hely.mag;
        let (rajz_w, rajz_h) = match illesztes {
            Illesztes::TeljesKep => {
                let meret =
                    (hely.szel / forras.width() as f64).min(hely.mag / forras.height() as f64);
                (
                    forras.width() as f64 * meret,
                    forras.height() as f64 * meret,
                )
            }
            Illesztes::Lapkitolto => {
                let meret =
                    (hely.szel / forras.width() as f64).max(hely.mag / forras.height() as f64);
                (
                    forras.width() as f64 * meret,
                    forras.height() as f64 * meret,
                )
            }
        };
        let scale_x = cel_w as f64 / lap.szel;
        let scale_y = cel_h as f64 / lap.mag;
        let x = ((hely.x + (hely.szel - rajz_w) / 2.0) * scale_x).round() as i64;
        let y = ((lap.mag - hely.y - (hely.mag + rajz_h) / 2.0) * scale_y).round() as i64;
        let w = (rajz_w * scale_x).round().max(1.0) as u32;
        let h = (rajz_h * scale_y).round().max(1.0) as u32;
        let atmeretezett = imageops::resize(forras, w, h, FilterType::Lanczos3);
        let cell_x = (hely.x * scale_x).round() as i64;
        let cell_y = ((lap.mag - hely.y - hely.mag) * scale_y).round() as i64;
        let cell_sz = (hely.szel * scale_x).round() as u32;
        let cell_ma = (hely.mag * scale_y).round() as u32;
        if illesztes == Illesztes::Lapkitolto && (arany - cella_arany).abs() > 0.0001 {
            let bal = x.max(cell_x).max(0) as u32;
            let fel = y.max(cell_y).max(0) as u32;
            let jobb = (x + i64::from(w))
                .min(cell_x + i64::from(cell_sz))
                .min(i64::from(cel_w));
            let also = (y + i64::from(h))
                .min(cell_y + i64::from(cell_ma))
                .min(i64::from(cel_h));
            if jobb > i64::from(bal) && also > i64::from(fel) {
                let resz = imageops::crop_imm(
                    &atmeretezett,
                    (i64::from(bal) - x) as u32,
                    (i64::from(fel) - y) as u32,
                    (jobb - i64::from(bal)) as u32,
                    (also - i64::from(fel)) as u32,
                )
                .to_image();
                imageops::replace(&mut eredmeny, &resz, i64::from(bal), i64::from(fel));
            }
        } else {
            imageops::replace(&mut eredmeny, &atmeretezett, x, y);
        }
    }
    Some(eredmeny)
}

/// A kész PDF-et az egyes fotókból írja ki; a hívó már háttérszálon fut.
pub(crate) fn pdf_iras(
    cel: &Path,
    fotok: &[PathBuf],
    peldany: usize,
    meret: Meret,
    illesztes: Illesztes,
) -> Result<(), String> {
    if fotok.is_empty() {
        return Err("Nincs nyomtatható kép.".to_owned());
    }
    let mut kepek = Vec::new();
    let mut kihagyott = Vec::new();
    for ut in fotok {
        match foto_render(ut) {
            Ok(kep) => kepek.push(kep),
            Err(hiba) => kihagyott.push(format!("{} ({hiba})", ut.display())),
        }
    }
    if kepek.is_empty() {
        return Err(format!(
            "Nincs nyomtatható kép. Kihagyva: {}",
            kihagyott.join(", ")
        ));
    }
    let lapok = lapok(kepek.len(), peldany, meret);
    let bajtok = pdf_bajtok(&kepek, &lapok, illesztes)?;
    let ideiglenes = ideiglenes_pdf(cel)?;
    let iras = (|| {
        std::fs::write(&ideiglenes, bajtok).map_err(|hiba| hiba.to_string())?;
        #[cfg(windows)]
        if cel.exists() {
            std::fs::remove_file(cel).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::rename(&ideiglenes, cel).map_err(|hiba| hiba.to_string())
    })();
    if iras.is_err() {
        let _ = std::fs::remove_file(&ideiglenes);
    }
    iras?;
    if kihagyott.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "A PDF elkészült. Kihagyott fájlok: {}",
            kihagyott.join(", ")
        ))
    }
}

fn ideiglenes_pdf(cel: &Path) -> Result<PathBuf, String> {
    let szulo = cel
        .parent()
        .filter(|ut| !ut.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let nev = cel
        .file_name()
        .ok_or_else(|| "A PDF célfájlneve érvénytelen.".to_owned())?
        .to_string_lossy();
    let sorszam = PDF_TEMP_SORSZAM.fetch_add(1, Ordering::Relaxed);
    Ok(szulo.join(format!(
        ".{nev}.{}.{}.tmp",
        std::process::id(),
        sorszam
    )))
}

fn racs(page_w: f64, page_h: f64, cell_w: f64, cell_h: f64) -> (usize, usize) {
    if cell_w <= 0.0 || cell_h <= 0.0 {
        return (0, 0);
    }
    let oszlop = (page_w / cell_w + 0.001).floor().max(0.0) as usize;
    let sor = (page_h / cell_h + 0.001).floor().max(0.0) as usize;
    (oszlop, sor)
}

fn lapok(foto_db: usize, peldany: usize, meret: Meret) -> Vec<Lap> {
    if foto_db == 0 || peldany == 0 {
        return Vec::new();
    }
    let items = (0..foto_db)
        .flat_map(|kep| std::iter::repeat_n(kep, peldany))
        .collect::<Vec<_>>();
    let (szel, mag, cella_szel, cella_mag, oszlop, sor, teljes_oldal) = meret.lap(items.len());
    let kapacitas = if teljes_oldal {
        1
    } else {
        oszlop.saturating_mul(sor)
    };
    items
        .chunks(kapacitas)
        .map(|csoport| {
            let helyek = if teljes_oldal {
                csoport
                    .iter()
                    .map(|kep| Hely {
                        kep: *kep,
                        x: 24.0,
                        y: 24.0,
                        szel: szel - 48.0,
                        mag: mag - 48.0,
                    })
                    .collect()
            } else {
                racs_helyek(csoport, szel, mag, cella_szel, cella_mag, oszlop)
            };
            Lap { szel, mag, helyek }
        })
        .collect()
}

fn racs_helyek(
    csoport: &[usize],
    lap_szel: f64,
    lap_mag: f64,
    cella_szel: f64,
    cella_mag: f64,
    oszlop: usize,
) -> Vec<Hely> {
    const MARGÓ: f64 = 24.0;
    const KÜSZÖB: f64 = 0.2;
    const KICSINYÍTÉS: f64 = 0.975;
    let nyomtathato_szel = lap_szel - 2.0 * MARGÓ;
    let nyomtathato_mag = lap_mag - 2.0 * MARGÓ;
    let sorok = csoport.len().div_ceil(oszlop);
    let oszlopok = oszlop.min(csoport.len());
    let (xek, hasznalt_szel) = egyenletes_helyek(
        oszlopok,
        nyomtathato_szel,
        cella_szel,
        KÜSZÖB,
        KICSINYÍTÉS,
    );
    let (yek, hasznalt_mag) = egyenletes_helyek(
        sorok,
        nyomtathato_mag,
        cella_mag,
        KÜSZÖB,
        KICSINYÍTÉS,
    );
    csoport
        .iter()
        .enumerate()
        .map(|(index, kep)| {
            let oszlop_index = index % oszlop;
            let sor_index = index / oszlop;
            Hely {
                kep: *kep,
                x: MARGÓ + xek[oszlop_index],
                y: lap_mag - MARGÓ - yek[sor_index] - hasznalt_mag,
                szel: hasznalt_szel,
                mag: hasznalt_mag,
            }
        })
        .collect()
}

fn egyenletes_helyek(
    darab: usize,
    terulet: f64,
    mut cellameret: f64,
    kuszob: f64,
    kicsinyites: f64,
) -> (Vec<f64>, f64) {
    let mut koz = (terulet - darab as f64 * cellameret) / (darab as f64 + 1.0);
    if koz < cellameret * kuszob {
        cellameret *= kicsinyites;
        koz = (terulet - darab as f64 * cellameret) / (darab as f64 + 1.0);
    }
    koz = koz.max(0.0);
    let helyek = (0..darab)
        .map(|index| koz * (index + 1) as f64 + cellameret * index as f64)
        .collect();
    (helyek, cellameret)
}

fn pdf_bajtok(kepek: &[RgbImage], lapok: &[Lap], illesztes: Illesztes) -> Result<Vec<u8>, String> {
    let mut objektumok: Vec<Vec<u8>> = vec![Vec::new(), Vec::new()];
    let mut lap_azonositok = Vec::new();
    for lap in lapok {
        let lap_id = objektumok.len() + 1;
        objektumok.push(Vec::new());
        lap_azonositok.push(lap_id);
        let mut eroforras = String::new();
        let mut tartalom = String::new();
        for (index, hely) in lap.helyek.iter().enumerate() {
            let kep = &kepek[hely.kep];
            let mut jpg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpg, 92)
                .encode_image(kep)
                .map_err(|hiba| hiba.to_string())?;
            let kep_id = objektumok.len() + 1;
            let mut kep_obj = format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
                kep.width(), kep.height(), jpg.len()
            )
            .into_bytes();
            kep_obj.extend_from_slice(&jpg);
            kep_obj.extend_from_slice(b"\nendstream");
            objektumok.push(kep_obj);
            eroforras.push_str(&format!("/I{index} {kep_id} 0 R "));
            let (w, h) = (kep.width() as f64, kep.height() as f64);
            let (mut draw_w, mut draw_h) = match illesztes {
                Illesztes::TeljesKep => {
                    let scale = (hely.szel / w).min(hely.mag / h);
                    (w * scale, h * scale)
                }
                Illesztes::Lapkitolto => {
                    let scale = (hely.szel / w).max(hely.mag / h);
                    (w * scale, h * scale)
                }
            };
            draw_w = draw_w.max(0.1);
            draw_h = draw_h.max(0.1);
            let x = hely.x + (hely.szel - draw_w) / 2.0;
            let y = hely.y + (hely.mag - draw_h) / 2.0;
            content_rect(&mut tartalom, hely);
            tartalom.push_str(&format!(
                "q {draw_w:.3} 0 0 {draw_h:.3} {x:.3} {y:.3} cm /I{index} Do Q\nQ\n"
            ));
        }
        let tartalom_id = objektumok.len() + 1;
        let mut content_obj = format!("<< /Length {} >>\nstream\n", tartalom.len()).into_bytes();
        content_obj.extend_from_slice(tartalom.as_bytes());
        content_obj.extend_from_slice(b"endstream");
        objektumok.push(content_obj);
        objektumok[lap_id - 1] = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.3} {:.3}] /Resources << /XObject << {} >> >> /Contents {tartalom_id} 0 R >>",
            lap.szel, lap.mag, eroforras
        )
        .into_bytes();
    }
    let kids = lap_azonositok
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    objektumok[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    objektumok[1] =
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", lapok.len()).into_bytes();
    let mut pdf = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut eltol = vec![0usize];
    for (index, objektum) in objektumok.iter().enumerate() {
        eltol.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        pdf.extend_from_slice(objektum);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objektumok.len() + 1).as_bytes(),
    );
    for offset in eltol.iter().skip(1) {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objektumok.len() + 1
        )
        .as_bytes(),
    );
    Ok(pdf)
}

fn content_rect(content: &mut String, hely: &Hely) {
    content.push_str(&format!(
        "q {:.3} {:.3} {:.3} {:.3} re W n\n",
        hely.x, hely.y, hely.szel, hely.mag
    ));
}

#[cfg(test)]
#[path = "nyomtatas_tesztek.rs"]
mod tesztek;
