//! A Beállítások Általános fülének értékei: tárolt, megjelenített és módosított értékek (#874).

use slint::ComponentHandle;

use crate::beallitas_nyelv::megjelenitett_nyelv;
use crate::beallitas_tar::{self, logikai_ertek, tarolt_beallitas_ful};

pub(crate) mod beallitas_fajltipusok {
    //! A Beállítások fájltípus-csoportjainak tárolt kapcsolói (#1003), a PicasaPy
    //! `library/fileTypes/<csoport>` kulcsaival. Hiányzó vagy hibás értéknél minden csoport
    //! bekapcsolt: csak az elmentett kikapcsolás szűr, a JPEG nem kapcsolható ki.

    use pr_scan::fajltipusok::{Csoport, CSOPORTOK};

    /// Egy csoport beállításkulcsa a PicasaPy szerint.
    pub(crate) const fn kulcs(csoport: Csoport) -> &'static str {
        match csoport {
            Csoport::Bmp => "library/fileTypes/bmp",
            Csoport::Gif => "library/fileTypes/gif",
            Csoport::Png => "library/fileTypes/png",
            Csoport::Tga => "library/fileTypes/tga",
            Csoport::Tiff => "library/fileTypes/tiff",
            Csoport::Webp => "library/fileTypes/webp",
            Csoport::Psd => "library/fileTypes/psd",
            Csoport::Raw => "library/fileTypes/raw",
            Csoport::Filmek => "library/fileTypes/movies",
            Csoport::Quicktime => "library/fileTypes/quicktime",
        }
    }

    /// A tíz kapcsoló kulcsa a csoportok sorrendjében.
    pub(crate) const KULCSOK: [&str; 10] = [
        kulcs(Csoport::Bmp),
        kulcs(Csoport::Gif),
        kulcs(Csoport::Png),
        kulcs(Csoport::Tga),
        kulcs(Csoport::Tiff),
        kulcs(Csoport::Webp),
        kulcs(Csoport::Psd),
        kulcs(Csoport::Raw),
        kulcs(Csoport::Filmek),
        kulcs(Csoport::Quicktime),
    ];

    /// A fájltípus-kapcsolók tárolt értékei, a csoportok sorrendjében.
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub(crate) struct TaroltFajltipusok {
        pub(crate) ertekek: [Option<String>; 10],
    }

    /// Igaz, ha a kulcs a fájltípus kapcsolók egyike volt.
    pub(crate) fn ertelmez_kulcs(adat: &mut TaroltFajltipusok, kulcs: &str, ertek: &str) -> bool {
        let Some(sorszam) = KULCSOK.iter().position(|ismert| *ismert == kulcs) else {
            return false;
        };
        adat.ertekek[sorszam] = Some(ertek.to_owned());
        true
    }

    /// A tárolt szöveg engedélyezést jelent-e: hiányzó vagy hibás értéknél bekapcsolt marad.
    fn engedelyezett_ertek(ertek: Option<&str>) -> bool {
        let ertek = ertek.map(|szoveg| szoveg.trim().to_ascii_lowercase());
        !matches!(ertek.as_deref(), Some("0" | "false" | "no" | "off"))
    }

    /// Egy csoport kapcsolója be van-e kapcsolva a tárolt értékek szerint.
    pub(crate) fn csoport_engedelyezett(adat: &TaroltFajltipusok, csoport: Csoport) -> bool {
        let sorszam = CSOPORTOK
            .iter()
            .position(|ismert| *ismert == csoport)
            .unwrap_or_default();
        engedelyezett_ertek(adat.ertekek[sorszam].as_deref())
    }

    /// A tíz kapcsoló állása a csoportok sorrendjében, a felület jelölői számára.
    pub(crate) fn engedelyezettek(adat: &TaroltFajltipusok) -> [bool; 10] {
        let mut ki = [true; 10];
        for (hely, csoport) in CSOPORTOK.iter().enumerate() {
            ki[hely] = csoport_engedelyezett(adat, *csoport);
        }
        ki
    }

    /// A RAW ablak kiterjesztései a beolvasás listájából, ponttal (#1003).
    pub(crate) fn raw_lista() -> String {
        pr_scan::fajltipusok::kikapcsolt_kiterjesztesek(&[Csoport::Raw]).join(", ")
    }

    /// A kikapcsolt csoportok a jelölők állása szerint, a látható képek szűréséhez (#1003).
    pub(crate) fn kikapcsoltak(engedelyezett: [bool; 10]) -> Vec<Csoport> {
        CSOPORTOK
            .iter()
            .copied()
            .zip(engedelyezett)
            .filter(|(_, engedelyezett)| !engedelyezett)
            .map(|(csoport, _)| csoport)
            .collect()
    }

    #[cfg(test)]
    mod tesztek {
        use std::path::{Path, PathBuf};

        use super::*;
        use crate::beallitas_tar;
        use crate::mappalista_nezet::TaroltErtek;

        fn teszt_mappa(nev: &str) -> Result<PathBuf, String> {
            let ut =
                std::env::temp_dir().join(format!("picarust-1003-{nev}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&ut);
            std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            Ok(ut)
        }

        fn fajl(mappa: &Path, nev: &str, tartalom: &[u8]) -> Result<(), String> {
            std::fs::write(mappa.join(nev), tartalom).map_err(|hiba| hiba.to_string())
        }

        fn kepek_nevei(mappak: &[pr_scan::Mappa]) -> Vec<String> {
            mappak
                .iter()
                .flat_map(|mappa| mappa.fotok.iter())
                .filter_map(|foto| foto.ut.file_name())
                .map(|nev| nev.to_string_lossy().into_owned())
                .collect()
        }

        #[test]
        fn hianyzo_ertek_mellett_minden_csoport_bekapcsolt_1003() {
            assert_eq!(
                KULCSOK,
                [
                    "library/fileTypes/bmp",
                    "library/fileTypes/gif",
                    "library/fileTypes/png",
                    "library/fileTypes/tga",
                    "library/fileTypes/tiff",
                    "library/fileTypes/webp",
                    "library/fileTypes/psd",
                    "library/fileTypes/raw",
                    "library/fileTypes/movies",
                    "library/fileTypes/quicktime"
                ]
            );
            let adat = TaroltFajltipusok::default();
            assert!(CSOPORTOK
                .iter()
                .all(|csoport| csoport_engedelyezett(&adat, *csoport)));
            assert!(kikapcsoltak(engedelyezettek(&adat)).is_empty());
            for csoport in CSOPORTOK {
                let mut adat = TaroltFajltipusok::default();
                assert!(ertelmez_kulcs(&mut adat, kulcs(csoport), "false"));
                assert_eq!(kikapcsoltak(engedelyezettek(&adat)), [csoport]);
                assert!(ertelmez_kulcs(&mut adat, kulcs(csoport), "hibás"));
                assert!(kikapcsoltak(engedelyezettek(&adat)).is_empty());
            }
            let mut adat = TaroltFajltipusok::default();
            assert!(!ertelmez_kulcs(
                &mut adat,
                "library/fileTypes/jpeg",
                "false"
            ));
        }

        #[test]
        fn mentett_kikapcsolas_mellett_az_index_sora_megmarad_1003() -> Result<(), String> {
            // Valós út: teljes bejárás, indexfrissítés, kikapcsolás mentése, újra
            // teljes bejárás és frissítés. A kikapcsolt típus sora és a fájl is
            // megmarad, a lemezről törölt kép sora eltűnik (#1003, PicasaPy #7414).
            let gyorstar = teszt_mappa("tar")?;
            // a figyelt gyökerek bejárása a feloldott utat adja, ami Windowson eltér (rövid nevek)
            let keptar =
                crate::munkasok::figyelt_gyokerek::feloldott_gyoker(&teszt_mappa("keptar")?);
            let mappa = keptar.join("nyaralas");
            std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
            for nev in ["kep.jpg", "kep.png", "kep.cr2", "film.mp4", "film.mov"] {
                fajl(&mappa, nev, b"x")?;
            }
            let ini = "[kep.png]\ncaption=megmarad\n";
            fajl(&mappa, ".picasa.ini", ini.as_bytes())?;
            let mut index = pr_index::Index::megnyit(&gyorstar.join("index.db"))
                .map_err(|hiba| hiba.to_string())?;
            index
                .frissit(&pr_scan::fa_beolvas(&keptar))
                .map_err(|hiba| hiba.to_string())?;
            assert_eq!(index.kepek(&mappa).map_err(|h| h.to_string())?.len(), 5);

            beallitas_tar::kiir(
                &gyorstar,
                &[
                    (kulcs(Csoport::Png), TaroltErtek::Logikai(false)),
                    (kulcs(Csoport::Filmek), TaroltErtek::Logikai(false)),
                    (kulcs(Csoport::Quicktime), TaroltErtek::Logikai(false)),
                ],
            )?;
            let tarolt = beallitas_tar::beolvas(&gyorstar).opciok.fajltipusok;
            assert_eq!(
                kikapcsoltak(engedelyezettek(&tarolt)),
                [Csoport::Png, Csoport::Filmek, Csoport::Quicktime]
            );
            // a bejárás teljes marad: a szűrés a nézetben történik, nem itt;
            // az új szűrő a kikapcsolt kép a darabszámot is csökkenti
            // a háttérfrissítés valódi bejárása, fájltípus-szűrő nélkül (#1003)
            let mappak = crate::munkasok::figyelt_gyokerek::fa_beolvas_figyelt_gyokerekkel(
                &keptar,
                &[],
                &[],
            );
            let kikapcsolt = kikapcsoltak(engedelyezettek(&tarolt));
            let sorok = crate::felulet::oldalsav_felulet::darabszamok(
                crate::oldalsav::rendezesi_sorok_mappakbol(&mappak),
                &crate::felulet::oldalsav_felulet::tipus_darabok(&mappak),
                &kikapcsolt,
                &Default::default(),
                false,
            );
            assert_eq!(sorok.len(), 1);
            assert_eq!(sorok[0].kep_db, 2, "csak a JPEG és a RAW marad");
            assert_eq!(kepek_nevei(&mappak).len(), 5);
            index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
            assert_eq!(index.kepek(&mappa).map_err(|h| h.to_string())?.len(), 5);
            assert!(mappa.join("kep.png").is_file());
            assert_eq!(
                std::fs::read_to_string(mappa.join(".picasa.ini"))
                    .map_err(|hiba| hiba.to_string())?,
                ini
            );

            std::fs::remove_file(mappa.join("kep.png")).map_err(|hiba| hiba.to_string())?;
            index
                .frissit(&pr_scan::fa_beolvas(&keptar))
                .map_err(|hiba| hiba.to_string())?;
            let sorok = index.kepek(&mappa).map_err(|h| h.to_string())?;
            assert_eq!(sorok.len(), 4);
            assert!(sorok.iter().all(|sor| !sor.ut.ends_with("kep.png")));
            let _ = std::fs::remove_dir_all(&gyorstar);
            let _ = std::fs::remove_dir_all(&keptar);
            Ok(())
        }

        #[test]
        fn csak_kikapcsolt_media_mappaja_a_lathato_listabol_kimarad_1003() {
            // A látható rács: a csak kikapcsolt típust tartalmazó mappa fejléce
            // kimarad, a vegyes mappa darabszáma csökken, az adat megmarad,
            // visszakapcsoláskor minden újra látszik (#1003).
            use std::sync::Arc;

            use crate::elrendezes::SorTipus;
            use crate::feladat::Sorban;
            use crate::racsmodell::Allapot;
            use crate::tipusok::{Foto, Mappa};

            let mappa = |nev: &str, fotok: &[&str]| Mappa {
                ut: nev.into(),
                nev: nev.to_string(),
                fotok: fotok
                    .iter()
                    .map(|foto| Foto {
                        ut: PathBuf::from(nev).join(foto),
                        meret: 1,
                        mtime_ns: 1,
                    })
                    .collect(),
            };
            let mut allapot = Allapot::uj(2, Arc::new(Sorban::uj()));
            for m in [
                mappa("vegyes", &["kep.jpg", "kep.png", "masik.jpg"]),
                mappa("csak-raw", &["kep.cr2"]),
            ] {
                let db = m.fotok.len();
                allapot.hozzaad(m, db);
            }
            allapot.nezett = Some(1);
            allapot.nezo_helyet_jegyez();
            // a nézett PNG kimarad, a horgonykép lép a helyére (#1003)
            assert_eq!(
                allapot.fajltipusok_beallit(vec![Csoport::Png, Csoport::Raw]),
                Some(Some(2))
            );
            assert_eq!(allapot.nezett, Some(2));
            assert_eq!(allapot.lathato_db(), 2);
            assert_eq!(allapot.fejlec_db(0), 2);
            let fejlecek: Vec<usize> = allapot
                .sorok
                .iter()
                .filter_map(|sor| match sor {
                    SorTipus::Fejlec { mappa } => Some(*mappa),
                    SorTipus::Kepek { .. } => None,
                })
                .collect();
            assert_eq!(fejlecek, [0]);
            assert_eq!(allapot.fotok.len(), 4);
            // a darabszám a mindenkori képlista alapján számolva, egy helyen (#1003)
            let mappak = [
                mappa("vegyes", &["kep.jpg", "kep.png", "masik.jpg"]),
                mappa("csak-raw", &["kep.cr2"]),
            ];
            let lathato = crate::felulet::oldalsav_felulet::darabszamok(
                crate::oldalsav::rendezesi_sorok_mappakbol(&mappak),
                &crate::felulet::oldalsav_felulet::tipus_darabok(&mappak),
                &[Csoport::Png, Csoport::Raw],
                &Default::default(),
                false,
            );
            assert_eq!(lathato.len(), 1);
            assert_eq!(lathato[0].kep_db, 2);
            assert!(allapot.fajltipusok_beallit(Vec::new()).is_some());
            assert_eq!(allapot.lathato_db(), 4);
            // a lista utolsó képe nézett, kikapcsoláskor az utolsó látszó lép a helyére
            allapot.nezett = Some(3);
            allapot.nezo_helyet_jegyez();
            assert_eq!(
                allapot.fajltipusok_beallit(vec![Csoport::Raw]),
                Some(Some(2))
            );
            assert_eq!(allapot.nezett, Some(2));
        }
    }
}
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
    /// A Fájltípusok fül tíz kapcsolója a csoportok sorrendjében (#1003).
    pub(crate) fajltipusok: [bool; 10],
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
            fajltipusok: beallitas_fajltipusok::engedelyezettek(&opciok.fajltipusok),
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
            fajltipusok: [
                b.get_ft_bmp(),
                b.get_ft_gif(),
                b.get_ft_png(),
                b.get_ft_tga(),
                b.get_ft_tiff(),
                b.get_ft_webp(),
                b.get_ft_psd(),
                b.get_ft_raw(),
                b.get_ft_filmek(),
                b.get_ft_quicktime(),
            ],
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
        b.set_ft_bmp(self.fajltipusok[0]);
        b.set_ft_gif(self.fajltipusok[1]);
        b.set_ft_png(self.fajltipusok[2]);
        b.set_ft_tga(self.fajltipusok[3]);
        b.set_ft_tiff(self.fajltipusok[4]);
        b.set_ft_webp(self.fajltipusok[5]);
        b.set_ft_psd(self.fajltipusok[6]);
        b.set_ft_raw(self.fajltipusok[7]);
        b.set_raw_lista(beallitas_fajltipusok::raw_lista().into());
        b.set_ft_filmek(self.fajltipusok[8]);
        b.set_ft_quicktime(self.fajltipusok[9]);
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
        b.set_p_ft_bmp(self.fajltipusok[0]);
        b.set_p_ft_gif(self.fajltipusok[1]);
        b.set_p_ft_png(self.fajltipusok[2]);
        b.set_p_ft_tga(self.fajltipusok[3]);
        b.set_p_ft_tiff(self.fajltipusok[4]);
        b.set_p_ft_webp(self.fajltipusok[5]);
        b.set_p_ft_psd(self.fajltipusok[6]);
        b.set_p_ft_raw(self.fajltipusok[7]);
        b.set_p_ft_filmek(self.fajltipusok[8]);
        b.set_p_ft_quicktime(self.fajltipusok[9]);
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
        if b.get_p_ft_bmp() == nyitaskori.fajltipusok[0] {
            b.set_p_ft_bmp(self.fajltipusok[0]);
        }
        if b.get_p_ft_gif() == nyitaskori.fajltipusok[1] {
            b.set_p_ft_gif(self.fajltipusok[1]);
        }
        if b.get_p_ft_png() == nyitaskori.fajltipusok[2] {
            b.set_p_ft_png(self.fajltipusok[2]);
        }
        if b.get_p_ft_tga() == nyitaskori.fajltipusok[3] {
            b.set_p_ft_tga(self.fajltipusok[3]);
        }
        if b.get_p_ft_tiff() == nyitaskori.fajltipusok[4] {
            b.set_p_ft_tiff(self.fajltipusok[4]);
        }
        if b.get_p_ft_webp() == nyitaskori.fajltipusok[5] {
            b.set_p_ft_webp(self.fajltipusok[5]);
        }
        if b.get_p_ft_psd() == nyitaskori.fajltipusok[6] {
            b.set_p_ft_psd(self.fajltipusok[6]);
        }
        if b.get_p_ft_raw() == nyitaskori.fajltipusok[7] {
            b.set_p_ft_raw(self.fajltipusok[7]);
        }
        if b.get_p_ft_filmek() == nyitaskori.fajltipusok[8] {
            b.set_p_ft_filmek(self.fajltipusok[8]);
        }
        if b.get_p_ft_quicktime() == nyitaskori.fajltipusok[9] {
            b.set_p_ft_quicktime(self.fajltipusok[9]);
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
        for (hely, csoport) in pr_scan::fajltipusok::CSOPORTOK.iter().enumerate() {
            if self.fajltipusok[hely] != regi.fajltipusok[hely] {
                ki.push((
                    beallitas_fajltipusok::kulcs(*csoport),
                    TaroltErtek::Logikai(self.fajltipusok[hely]),
                ));
            }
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
