//! A képaláírás és a kulcsszó átvitele a célmappa `.picasa.ini` fájljába (#738), a PicasaPy
//! `export/export_metadata.py` szerint. Az ini-t a `pr-ini` írja.

use std::path::Path;

use pr_ini::iras::dokumentum_frissit;

/// Egy kész célfájl `.picasa.ini`-be írandó sorai: (fájlnév, kulcs, érték).
pub(super) type Sor = (String, &'static str, String);

/// A forráskép felirata és kulcsszavai a célfájl neve alatt: a fájl saját (IPTC) adata, annak
/// híján a forrásmappa ini-je (a PicasaPy `COALESCE(caption_file, caption_ini)` sorrendje).
pub(super) fn sorok(forras: &Path, cel: &Path) -> Vec<Sor> {
    let Some(nev) = cel.file_name() else {
        return Vec::new();
    };
    let nev = nev.to_string_lossy().into_owned();
    let (ini_felirat, ini_kulcsszo) = super::szerkesztes(forras)
        .map(|sz| (sz.felirat, sz.kulcsszavak))
        .unwrap_or_default();
    let iptc = if super::film::video_e(forras) {
        Default::default()
    } else {
        pr_meta::iptc::olvas(&std::fs::read(forras).unwrap_or_default())
    };
    let kulcsszavak = Some(iptc.kulcsszavak.join(",")).filter(|k| !k.is_empty());
    let mezok = [
        ("caption", iptc.felirat.or(ini_felirat)),
        ("keywords", kulcsszavak.or(ini_kulcsszo)),
    ];
    mezok
        .into_iter()
        .filter_map(|(kulcs, ertek)| {
            // az ini soralapú: a sortörés szóközzé válik
            let ertek = ertek?.replace(['\r', '\n'], " ");
            (!ertek.is_empty()).then(|| (nev.clone(), kulcs, ertek))
        })
        .collect()
}

/// A köteg végén egyetlen írás. Adat nélkül nem keletkezik ini, és a hibája nem hiúsítja meg a
/// kész exportot: a képek a helyükön vannak, csak a felirat marad el.
pub(super) fn ir(cel: &Path, sorok: &[Sor]) {
    if sorok.is_empty() {
        return;
    }
    let eredmeny = dokumentum_frissit(&cel.join(".picasa.ini"), true, |eredeti| {
        sorok
            .iter()
            .try_fold(eredeti.clone(), |ini, (nev, kulcs, ertek)| {
                ini.ertek_beallitva(nev, kulcs, ertek)
            })
    });
    if let Err(hiba) = eredmeny {
        crate::naplo(&format!(
            "export: a képaláírás nem került az ini-be: {hiba}"
        ));
    }
}
