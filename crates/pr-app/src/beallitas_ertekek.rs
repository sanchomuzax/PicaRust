//! A Beállítások Általános fülének értékei: tárolt, megjelenített és módosított értékek (#874).

use slint::ComponentHandle;

use crate::beallitas_nyelv::megjelenitett_nyelv;
use crate::beallitas_tar::{self, logikai_ertek, tarolt_beallitas_ful};
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot};
use crate::importalas_felulet_beallitas::{
    alapertelmezett_cel, KULCS_ALAP_CEL, KULCS_AUTO_KIZARAS,
};
use crate::level::LevelBeallitas;
use crate::mappalista_nezet::{RendszerMappak, TaroltErtek};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BeallitasErtekek {
    pub(crate) effektusok: bool,
    pub(crate) segedjelolesek: bool,
    pub(crate) egy_kattintas: bool,
    pub(crate) masodpeldany: bool,
    pub(crate) gyorsitotar: bool,
    pub(crate) torles_kerdes_nelkul: bool,
    pub(crate) album_kivetel_kerdes_nelkul: bool,
    pub(crate) frissites: bool,
    pub(crate) nyelv: String,
    pub(crate) import_cel: String,
    pub(crate) utolso_ful: i32,
    pub(crate) level: LevelBeallitas,
}

impl BeallitasErtekek {
    pub(crate) fn taroltbol(
        tarolt: &beallitas_tar::TaroltMappalistaAdat,
        rendszer_mappak: &RendszerMappak,
    ) -> Self {
        let opciok = &tarolt.opciok;
        Self {
            effektusok: logikai_ertek(opciok.ui_effektusok.as_deref(), true),
            segedjelolesek: logikai_ertek(opciok.segedjelolesek.as_deref(), true),
            egy_kattintas: logikai_ertek(tarolt.single_click_exit.as_deref(), false),
            masodpeldany: logikai_ertek(opciok.masodpeldany_kizaras.as_deref(), true),
            gyorsitotar: logikai_ertek(opciok.gyorsitotar_torles.as_deref(), false),
            // csak a Lomtár-kérdés kulcsa: a végleges törlés kérdéséhez az ablak nem nyúl
            torles_kerdes_nelkul: logikai_ertek(opciok.torles_megerosites_nelkul.as_deref(), false),
            album_kivetel_kerdes_nelkul: logikai_ertek(
                opciok.album_kivetel_megerosites_nelkul.as_deref(),
                false,
            ),
            frissites: logikai_ertek(opciok.frissites_ellenorzes.as_deref(), true),
            nyelv: megjelenitett_nyelv(opciok.nyelv_varakozo.as_deref(), opciok.nyelv.as_deref()),
            import_cel: alapertelmezett_cel(opciok.import_cel.as_deref(), rendszer_mappak),
            utolso_ful: tarolt_beallitas_ful(opciok.utolso_beallitas_ful.as_deref(), 0),
            level: LevelBeallitas::taroltbol(&opciok.level),
        }
    }

    /// Az elfogadott (a piszkozattól független) értékek a felület állapotából.
    pub(crate) fn allapotbol(app: &AppWindow) -> Self {
        let b = app.global::<BeallitasokAllapot>();
        Self {
            effektusok: b.get_effektusok(),
            segedjelolesek: b.get_segedjelolesek(),
            egy_kattintas: b.get_egy_kattintas(),
            masodpeldany: b.get_masodpeldany(),
            gyorsitotar: b.get_gyorsitotar(),
            torles_kerdes_nelkul: b.get_torles_kerdes_nelkul(),
            album_kivetel_kerdes_nelkul: b.get_album_kivetel_kerdes_nelkul(),
            frissites: b.get_frissites(),
            nyelv: b.get_nyelv().to_string(),
            import_cel: b.get_import_cel().to_string(),
            utolso_ful: b.get_utolso_ful().clamp(0, 8),
            level: LevelBeallitas::allapotbol(app),
        }
    }

    fn elfogadottkent(&self, app: &AppWindow) {
        self.level.elfogadottkent(app);
        let b = app.global::<BeallitasokAllapot>();
        b.set_effektusok(self.effektusok);
        b.set_segedjelolesek(self.segedjelolesek);
        b.set_egy_kattintas(self.egy_kattintas);
        b.set_masodpeldany(self.masodpeldany);
        b.set_gyorsitotar(self.gyorsitotar);
        b.set_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        b.set_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        b.set_frissites(self.frissites);
        b.set_nyelv(self.nyelv.clone().into());
        b.set_import_cel(self.import_cel.clone().into());
        b.set_utolso_ful(self.utolso_ful);
    }

    pub(crate) fn allapotra(&self, app: &AppWindow) {
        self.elfogadottkent(app);
        let b = app.global::<BeallitasokAllapot>();
        if b.get_nyitva() {
            // a nyitott ablak piszkozatát a megnyitás saját olvasása frissíti
            return;
        }

        self.level.piszkozatba(app);
        b.set_p_effektusok(self.effektusok);
        b.set_p_segedjelolesek(self.segedjelolesek);
        b.set_p_egy_kattintas(self.egy_kattintas);
        b.set_p_masodpeldany(self.masodpeldany);
        b.set_p_gyorsitotar(self.gyorsitotar);
        b.set_p_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        b.set_p_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        b.set_p_frissites(self.frissites);
        b.set_p_nyelv(self.nyelv.clone().into());
        b.set_p_import_cel(self.import_cel.clone().into());
    }

    /// A megnyitás után beolvasott értékek: a piszkozatnak csak az a mezője változik,
    /// amelyhez a felhasználó még nem nyúlt.
    pub(crate) fn frissit_nem_szerkesztettet(&self, app: &AppWindow, nyitaskori: &Self) {
        self.elfogadottkent(app);
        self.level.frissit_nem_szerkesztettet(app, nyitaskori.level);
        let b = app.global::<BeallitasokAllapot>();

        if b.get_p_effektusok() == nyitaskori.effektusok {
            b.set_p_effektusok(self.effektusok);
        }
        if b.get_p_segedjelolesek() == nyitaskori.segedjelolesek {
            b.set_p_segedjelolesek(self.segedjelolesek);
        }
        if b.get_p_egy_kattintas() == nyitaskori.egy_kattintas {
            b.set_p_egy_kattintas(self.egy_kattintas);
        }
        if b.get_p_masodpeldany() == nyitaskori.masodpeldany {
            b.set_p_masodpeldany(self.masodpeldany);
        }
        if b.get_p_gyorsitotar() == nyitaskori.gyorsitotar {
            b.set_p_gyorsitotar(self.gyorsitotar);
        }
        if b.get_p_torles_kerdes_nelkul() == nyitaskori.torles_kerdes_nelkul {
            b.set_p_torles_kerdes_nelkul(self.torles_kerdes_nelkul);
        }
        if b.get_p_album_kivetel_kerdes_nelkul() == nyitaskori.album_kivetel_kerdes_nelkul {
            b.set_p_album_kivetel_kerdes_nelkul(self.album_kivetel_kerdes_nelkul);
        }
        if b.get_p_frissites() == nyitaskori.frissites {
            b.set_p_frissites(self.frissites);
        }
        if b.get_p_nyelv().as_str() == nyitaskori.nyelv {
            b.set_p_nyelv(self.nyelv.clone().into());
        }
        if b.get_p_import_cel().as_str() == nyitaskori.import_cel {
            b.set_p_import_cel(self.import_cel.clone().into());
        }
        if b.get_ful() == nyitaskori.utolso_ful {
            b.set_ful(self.utolso_ful);
        }
    }

    /// Csak a megváltozott kulcsok; a `regi` a megnyitáskor látott, illetve beolvasott érték.
    pub(crate) fn valtozasok(&self, regi: &Self) -> Vec<(&'static str, TaroltErtek)> {
        let logikaiak = [
            (
                beallitas_tar::KULCS_EFFEKTEK,
                self.effektusok,
                regi.effektusok,
            ),
            (
                beallitas_tar::KULCS_SEGEDJELOLESEK,
                self.segedjelolesek,
                regi.segedjelolesek,
            ),
            (
                beallitas_tar::KULCS_EGY_KATTINTAS_KILEPES,
                self.egy_kattintas,
                regi.egy_kattintas,
            ),
            (KULCS_AUTO_KIZARAS, self.masodpeldany, regi.masodpeldany),
            (
                beallitas_tar::KULCS_TORLES_MEGEROSITES,
                self.torles_kerdes_nelkul,
                regi.torles_kerdes_nelkul,
            ),
            (
                beallitas_tar::KULCS_ALBUM_KIVETEL_KIHAGYASA,
                self.album_kivetel_kerdes_nelkul,
                regi.album_kivetel_kerdes_nelkul,
            ),
            (
                beallitas_tar::KULCS_FRISSITES_ELLENORZES,
                self.frissites,
                regi.frissites,
            ),
        ];
        let mut ki: Vec<_> = logikaiak
            .into_iter()
            .filter(|(_, uj, elozo)| uj != elozo)
            .map(|(kulcs, uj, _)| (kulcs, TaroltErtek::Logikai(uj)))
            .collect();
        // a gyorsítótár-jelölő egyszeri: az OK elhasználja, tárolva mindig kikapcsolt
        if self.gyorsitotar || regi.gyorsitotar {
            ki.push((
                beallitas_tar::KULCS_GYORSITOTAR_TORLES,
                TaroltErtek::Logikai(false),
            ));
        }
        if self.nyelv != regi.nyelv {
            ki.push((
                beallitas_tar::KULCS_NYELV_VARAKOZO,
                TaroltErtek::Szoveg(self.nyelv.clone()),
            ));
        }
        // sortörést tartalmazó út a soros beállításfájlt rontaná el
        if self.import_cel != regi.import_cel && !self.import_cel.contains(['\n', '\r']) {
            ki.push((KULCS_ALAP_CEL, TaroltErtek::Szoveg(self.import_cel.clone())));
        }
        if self.utolso_ful != regi.utolso_ful {
            ki.push(ful_kulcs(self.utolso_ful));
        }
        ki.extend(self.level.valtozasok(regi.level));
        ki
    }
}

/// A legutóbbi fül tárolandó kulcsa és értéke.
pub(crate) fn ful_kulcs(ful: i32) -> (&'static str, TaroltErtek) {
    (
        beallitas_tar::KULCS_UTOLSO_BEALLITAS_FUL,
        TaroltErtek::Szoveg(ful.to_string()),
    )
}
