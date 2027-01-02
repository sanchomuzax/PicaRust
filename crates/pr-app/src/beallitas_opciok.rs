//! A Beállítások párbeszéd Általános fülének INI-kulcsai és értelmezése (#874).

#[path = "beallitas_gyujtemenyek.rs"]
pub(crate) mod gyujtemenyek;
use crate::beallitas_ertekek::beallitas_fajltipusok as fajltipusok;

/// A kezelőfelület átmeneti effektusainak kapcsolója (PicasaPy `view/uiTransitions`).
pub(crate) const KULCS_EFFEKTEK: &str = "view/uiTransitions";
/// A segédjelölések láthatóságának kapcsolója (PicasaPy `view/showTooltips`).
pub(crate) const KULCS_SEGEDJELOLESEK: &str = "view/showTooltips";
/// A gyorsítótár törlése kilépéskor / jóváhagyáskor (PicasaPy `view/disposePreviewsOnExit`).
pub(crate) const KULCS_GYORSITOTAR_TORLES: &str = "view/disposePreviewsOnExit";
/// A lemezről törlés megerősítésének mellőzése (`confirm/delete/remember`).
pub(crate) const KULCS_TORLES_MEGEROSITES: &str = "confirm/delete/remember";
/// Az albumból való eltávolítás megerősítésének mellőzése (PicasaPy `confirm/removeFromAlbum/remember`).
pub(crate) const KULCS_ALBUM_KIVETEL_KIHAGYASA: &str = "confirm/removeFromAlbum/remember";
/// Az automatikus frissítéskeresés kapcsolója (PicasaPy `updates/autoCheck`).
pub(crate) const KULCS_FRISSITES_ELLENORZES: &str = "updates/autoCheck";
/// A PicasaPy indításkor alkalmazandó nyelvkódja.
pub(crate) const KULCS_NYELV: &str = "general/language";
/// A választott, de a következő indításig várakozó nyelv (PicasaPy `general/language_pending`).
pub(crate) const KULCS_NYELV_VARAKOZO: &str = "general/language_pending";
/// A Beállítások ablak legutóbb használt fülének indexe (PicasaPy `options/lastUsedPage`).
pub(crate) const KULCS_UTOLSO_BEALLITAS_FUL: &str = "options/lastUsedPage";

/// A Beállítások ablak Általános fülének tárolt értékei (`Box` mögött az enum-méret miatt).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TaroltBeallitasOpciok {
    pub(crate) gyujtemenyek: gyujtemenyek::TaroltGyujtemenyek,
    pub(crate) fajltipusok: fajltipusok::TaroltFajltipusok,
    pub(crate) ui_effektusok: Option<String>,
    pub(crate) segedjelolesek: Option<String>,
    /// A Ctrl+Alt előnézet saját kapcsolója (#1015).
    pub(crate) elonezet: Option<String>,
    pub(crate) masodpeldany_kizaras: Option<String>,
    pub(crate) gyorsitotar_torles: Option<String>,
    pub(crate) torles_megerosites_nelkul: Option<String>,
    pub(crate) album_kivetel_megerosites_nelkul: Option<String>,
    pub(crate) frissites_ellenorzes: Option<String>,
    pub(crate) nyelv: Option<String>,
    pub(crate) nyelv_varakozo: Option<String>,
    pub(crate) import_cel: Option<String>,
    pub(crate) utolso_beallitas_ful: Option<String>,
    pub(crate) level: crate::level::beallitas::TaroltLevel,
}

/// Logikai beállítás értelmezése a tárolt szövegből (`true`/`false`/`1`/`0`), hibásnál alapértékkel.
pub(crate) fn logikai_ertek(ertek: Option<&str>, alap: bool) -> bool {
    match ertek.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("true" | "1") => true,
        Some("false" | "0") => false,
        _ => alap,
    }
}

/// A tárolt fülindex; a 9 eredeti fülön kívüli érték helyett az alap (PicasaPy `read_last_options_tab`).
pub(crate) fn tarolt_beallitas_ful(ertek: Option<&str>, alap: i32) -> i32 {
    ertek
        .and_then(|s| s.trim().parse::<i32>().ok())
        .filter(|idx| (0..=8).contains(idx))
        .unwrap_or(alap)
}

/// Feldolgozza a Beállítások ablakhoz tartozó INI-kulcsokat; igaz, ha a kulcsot felismerte.
pub(super) fn ertelmez_kulcs(opciok: &mut TaroltBeallitasOpciok, kulcs: &str, ertek: &str) -> bool {
    match kulcs {
        KULCS_EFFEKTEK => opciok.ui_effektusok = Some(ertek.to_owned()),
        KULCS_SEGEDJELOLESEK => opciok.segedjelolesek = Some(ertek.to_owned()),
        crate::racs_elonezet_felulet::KULCS_ELONEZET => opciok.elonezet = Some(ertek.to_owned()),
        crate::importalas_felulet_beallitas::KULCS_AUTO_KIZARAS => {
            opciok.masodpeldany_kizaras = Some(ertek.to_owned());
        }
        KULCS_GYORSITOTAR_TORLES => opciok.gyorsitotar_torles = Some(ertek.to_owned()),
        KULCS_TORLES_MEGEROSITES => opciok.torles_megerosites_nelkul = Some(ertek.to_owned()),
        KULCS_ALBUM_KIVETEL_KIHAGYASA => {
            opciok.album_kivetel_megerosites_nelkul = Some(ertek.to_owned());
        }
        KULCS_FRISSITES_ELLENORZES => opciok.frissites_ellenorzes = Some(ertek.to_owned()),
        KULCS_NYELV => opciok.nyelv = Some(ertek.to_owned()),
        KULCS_NYELV_VARAKOZO => opciok.nyelv_varakozo = Some(ertek.to_owned()),
        crate::importalas_felulet_beallitas::KULCS_ALAP_CEL => {
            opciok.import_cel = Some(ertek.to_owned());
        }
        KULCS_UTOLSO_BEALLITAS_FUL => opciok.utolso_beallitas_ful = Some(ertek.to_owned()),
        _ => {
            return opciok.level.ertelmez_kulcs(kulcs, ertek)
                || fajltipusok::ertelmez_kulcs(&mut opciok.fajltipusok, kulcs, ertek)
                || gyujtemenyek::ertelmez_kulcs(&mut opciok.gyujtemenyek, kulcs, ertek)
        }
    }
    true
}
