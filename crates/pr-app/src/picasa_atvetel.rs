//! A régi Picasa telepítésének felajánlása és adatmappa-importja (#333).
//!
//! Források: a jegyben említett `docs/specs/picasa-importalas.md` az eredeti Picasa
//! kamera-/kártyaimportáló paneljét (`acquirepanel.tre`) írja le (ezt az `importalas`
//! modul fedi le), míg a `Windows.old` migrációs gyökeret a `docs/specs/picasa-elso-inditas.md`
//! rögzíti. A `PicasaImportDialog.qml` és a `PicasaDataImportDialog.qml` a PicasaPy-ban
//! utódprogram-funkcióként él, ezért a párbeszédek, a keresés (`scanner/discovery.py`) és a
//! vezérlők (`DiscoveryController`, `PicasaImportController`) mért viselkedése a mérce.
//!
//! Szándékos eltérések a PicasaPy futásától:
//! - A modell nem nyúl a lemezhez és nem tárol tartós beállítást: a könyvtárbejárást a
//!   [`KonyvtarForras`] trait, a beállításolvasást és az eredmények végrehajtását a hívó adja.
//! - A PicasaPy `PicasaImportController.importFinished` 8 `int` paramétert bocsát ki, míg a
//!   `PicasaDataImportDialog.qml` az első 7-et köti be (`wordhash_kihagyott` kimarad); az
//!   [`AdatImportAllapot`] a QML által megjelenített 7 számlálót tartja nyilván.

#[path = "picasa_atvetel_felderites.rs"]
mod felderites;

pub use felderites::{
    felderit_telepiteseket, javaslatok_osszeallitasa, watched_folders_javaslatok,
    KeresesiKornyezet, KonyvtarBejegyzes, KonyvtarForras, UtvonalLekepzes,
};

pub(crate) fn utvonal_kulcs(utvonal: &str, windows_e: bool) -> String {
    felderites::utvonal_kulcs(utvonal, windows_e)
}

/// Az adatátvétel útvonal-átírója, ha a hívó nem ad egyedit (#6656): Windowson ugyanazon a
/// gépen nincs mit átírni, máshol a Wine `Z:` meghajtója a gyökérkönyvtár.
pub(crate) fn alapertelmezett_atiro(windows_e: bool) -> pr_index::pmp_thumbindex::PathRemapper {
    if windows_e {
        pr_index::pmp_thumbindex::PathRemapper::azonos_lekepezes()
    } else {
        pr_index::pmp_thumbindex::PathRemapper::from_mappings([(
            "Z:\\".to_string(),
            "/".to_string(),
        )])
    }
}

/// Az induláskori ajánlat tartós beállításkulcsa a PicasaPy-ban.
pub const INDULASI_AJANLAT_KULCSA: &str = "discovery/startupOfferDone";

/// A Picasa2-adatmappa kézi kiválasztására szolgáló ablak címe.
pub const ADAT_TALLOZAS_CIM: &str = "Choose the Picasa2 data folder";

/// Hibakód, ha a kézi import forrása üres.
pub const HIBA_KOD_KEZI_FORRAS_KELL: &str = "picasapy-manual-source-required";

/// Hibakód, ha a kézi leképezés egyik előtagja hiányzik.
pub const HIBA_KOD_KEZI_LEKEPEZES_KELL: &str = "picasapy-manual-mapping-required";

/// A PicasaPy által talált telepítés adatmappái és címkéje.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PicasaTelepites {
    /// A felderítési forrás emberi címkéje.
    pub cimke: String,
    /// Nincs adatbázismappa, ha csak a Picasa2Albums könyvtárat találtuk.
    pub picasa2_mappa: Option<String>,
    /// A felismert Picasa2Albums mappa útvonala.
    pub picasa2_albums_mappa: Option<String>,
    /// A felismert WatchedFolders.txt fájl útvonala.
    pub watched_folders_fajl: Option<String>,
}

/// A Picasa korábbi WatchedFolders.txt fájljából javasolt mappa.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JavasoltMappa {
    /// Az átvételre felkínált útvonal.
    pub utvonal: String,
    /// A párbeszéd a megjelenítéskor minden javaslatot kijelöl.
    pub kijelolve: bool,
}

/// A felderítésből megjelenő állapotszöveg.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FelderitesiStatusz {
    /// A felderítés még nem indult el.
    Ures,
    /// A háttérszálas felderítés fut.
    Kereses,
    /// Legalább egy figyelt mappára vonatkozó javaslat érkezett.
    JavasoltMappak,
    /// Nincs javaslat, ezért a felhasználó kézzel tallózhat.
    KeziTallozastJavasol,
    /// A felderítés hibája.
    Hiba(String),
}

/// A Picasa-mappák átvételi párbeszédének nyitási módja.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NyitasiMod {
    /// Induláskori automatikus felajánlás.
    Indulasi,
    /// Kézi nyitás a Mappakezelőből vagy az első indítás migrációs ágából.
    KeziVagyMigracios,
}

/// A felderítő futtatásának módja.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeresesiMod {
    /// Induláskori néma felderítés (`operation == "startup"`).
    Indulasi,
    /// Felhasználó által kért felderítés (`operation == "interactive"`).
    Interaktiv,
}

/// Az induláskori keresés indítási döntése.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IndulasiKeresesDontes {
    /// Elindul-e a háttérszálas keresés.
    pub keres_indul: bool,
    /// Milyen értékre kell állítani a `discovery/startupOfferDone` kulcsot indításkor.
    pub tarolando_jelzo: Option<bool>,
}

/// A Picasa-mappák átvételi párbeszédének gombállapota.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GombAllapot {
    /// A kézi tallózás gombja.
    pub kezi_tallozas_engedelyezett: bool,
    /// A halasztó gomb.
    pub halasztas_engedelyezett: bool,
    /// Az átvétel gombja.
    pub adopt_engedelyezett: bool,
}

/// A `PicasaDataImportDialog` gombállapotai.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdatImportGombAllapot {
    /// A kézi tallózás (`Browse...`) gombja.
    pub tallozas_engedelyezett: bool,
    /// Az `Import` gombja.
    pub import_engedelyezett: bool,
    /// Az `OK` / `Close` bezáró gombja.
    pub bezaras_engedelyezett: bool,
    /// A bezáró gomb felirata (`"Close"` futás közben, különben `"OK"`).
    pub bezaras_felirat: &'static str,
}

/// A `PicasaDataImportDialog` címsorának állapota.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdatImportStatusz {
    /// Alapállapot indítás előtt.
    Kezdo,
    /// Az átvétel háttérszálon fut.
    Futasban,
    /// Az átvétel sikeresen befejeződött.
    Kesz,
    /// Nem talált db3-könyvtárat.
    NincsTalalat,
    /// Hibaüzenettel állt le.
    Hiba(String),
}

impl AdatImportStatusz {
    /// A `picasaImportHeadline` felirata a PicasaPy hivatalos magyar fordítása szerint.
    #[must_use]
    pub fn cimsor_szovege(&self) -> String {
        match self {
            Self::Hiba(uzenet) => format!("Az átvétel nem fejeződött be: {uzenet}"),
            Self::NincsTalalat => "Nem találtunk Picasa-adatokat ezen a gépen.".to_string(),
            Self::Kesz => "Kész.".to_string(),
            Self::Futasban => "Nevek, kulcsszavak és helyek átvétele a Picasából…".to_string(),
            Self::Kezdo => "Válasszon ki kézzel egy Picasa2-mappát, vagy hagyja üresen a mezőt az automatikusan felismert telepítések használatához.".to_string(),
        }
    }
}

/// A kézi adatimport validált bemenete.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeziImportBemenet {
    /// A trimmelt `Picasa2` mappaútvonal.
    pub db3_mappa: String,
    /// Az egyedi meghajtó-leképezés `(meghajto_elotag, helyi_elotag)`, ha megadva.
    pub egyedi_lekepezes: Option<(String, String)>,
}

/// A Picasa-adatimport befejező összesített eredménye.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AdatImportEredmeny {
    /// Érintett mappák száma.
    pub mappak: usize,
    /// Átvett kulcsszavak száma.
    pub kulcsszo: usize,
    /// Átvett helyadatok száma.
    pub hely: usize,
    /// Átvett arcok száma.
    pub arc: usize,
    /// Kihagyott fotók száma.
    pub kihagyott: usize,
    /// Átvett videódátumok száma.
    pub videodatum: usize,
    /// Sikertelen videódátum-átvételek száma.
    pub videodatum_hiba: usize,
}

/// A `PicasaDataImportDialog` teljes felület nélküli állapota.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AdatImportAllapot {
    /// Igaz, amíg a háttérmunka fut.
    pub futasban: bool,
    /// Igaz, ha a futás sikeresen befejeződött (`finished`).
    pub befejezodott: bool,
    /// Igaz, ha nem talált átvehető telepítést (`nothingFound`).
    pub nincs_talalat: bool,
    /// Az utolsó hibaüzenet (`lastError`).
    pub utolso_hiba: String,
    /// A forrásmappa szövegmezőjének tartalma.
    pub forras_mezo: String,
    /// Érintett mappák száma.
    pub mappak: usize,
    /// Átvett kulcsszavak száma.
    pub kulcsszo: usize,
    /// Átvett helyadatok száma.
    pub hely: usize,
    /// Átvett arcok száma.
    pub arc: usize,
    /// Kihagyott fotók száma.
    pub kihagyott: usize,
    /// Átvett videódátumok száma.
    pub videodatum: usize,
    /// Sikertelen videódátum-átvételek száma.
    pub videodatum_hiba: usize,
}

impl AdatImportAllapot {
    /// Alapértelmezett, még meg nem nyitott állapot.
    #[must_use]
    pub fn uj() -> Self {
        Self::default()
    }

    /// A párbeszéd megnyitása (`open()`): törli a korábbi futási eredményt és üres mezőnél előtölt.
    pub fn megnyitas(&mut self, felderitett: Option<&str>) {
        self.befejezodott = false;
        self.nincs_talalat = false;
        self.utolso_hiba.clear();
        self.mappak = 0;
        self.kulcsszo = 0;
        self.hely = 0;
        self.arc = 0;
        self.kihagyott = 0;
        self.videodatum = 0;
        self.videodatum_hiba = 0;
        self.forras_mezo = PicasaAtvetel::adatmappa_mezo(&self.forras_mezo, felderitett);
    }

    /// A `Browse...` gomb megnyitja a `Choose the Picasa2 data folder` választót.
    #[must_use]
    pub fn tallozas_megnyitasa(&self) -> Valasz {
        PicasaAtvetel::adat_tallozas()
    }

    /// A tallózott mappa URL-jének beírása bezárás nélkül.
    pub fn tallozott_mappa_beallitva(&mut self, url: &str, windows_e: bool) -> Valasz {
        let (mezo, valasz) = PicasaAtvetel::adat_mappa_kivalasztva(url, windows_e);
        self.forras_mezo = mezo;
        valasz
    }

    /// Az `Import` gomb megnyomásának előkészítése és kimenő művelete.
    pub fn import_inditas_elokeszites(&mut self) -> Valasz {
        if self.futasban {
            return Valasz {
                muvelet: Muvelet::Nincs,
                dialogus_lezarul: false,
            };
        }
        self.befejezodott = false;
        self.nincs_talalat = false;
        self.utolso_hiba.clear();
        let valasz = PicasaAtvetel::import_inditasa(false, &self.forras_mezo);
        if valasz.muvelet != Muvelet::Nincs {
            self.futasban = true;
        }
        valasz
    }

    /// A futásállapot frissítése.
    pub fn futas_beallit(&mut self, fut: bool) {
        self.futasban = fut;
    }

    /// A sikeres befejezés adatainak rögzítése (`onImportFinished`).
    pub fn sikeres_befejezes(&mut self, eredmeny: AdatImportEredmeny) {
        self.mappak = eredmeny.mappak;
        self.kulcsszo = eredmeny.kulcsszo;
        self.hely = eredmeny.hely;
        self.arc = eredmeny.arc;
        self.kihagyott = eredmeny.kihagyott;
        self.videodatum = eredmeny.videodatum;
        self.videodatum_hiba = eredmeny.videodatum_hiba;
        self.futasban = false;
        self.befejezodott = true;
    }

    /// Nincs telepítés jelzés feldolgozása (`onNoInstallationFound`).
    pub fn nincs_telepites(&mut self) {
        self.futasban = false;
        self.nincs_talalat = true;
    }

    /// Hibaüzenet feldolgozása (`onImportFailed`).
    pub fn hibaval_leallt(&mut self, uzenet: &str) {
        self.futasban = false;
        self.utolso_hiba = PicasaAtvetel::adat_hiba_uzenet(uzenet);
    }

    /// Az `OK` / `Close` gomb választása.
    #[must_use]
    pub fn bezaras_valasz(&self) -> Valasz {
        PicasaAtvetel::adat_bezaras(self.futasban)
    }

    /// A párbeszéd gombjainak jelenlegi állapota.
    #[must_use]
    pub fn gombok(&self) -> AdatImportGombAllapot {
        PicasaAtvetel::adat_gombok(self.futasban)
    }

    /// A címsor állapota a QML prioritási sorrendje szerint.
    #[must_use]
    pub fn statusz(&self) -> AdatImportStatusz {
        if !self.utolso_hiba.is_empty() {
            AdatImportStatusz::Hiba(self.utolso_hiba.clone())
        } else if self.nincs_talalat {
            AdatImportStatusz::NincsTalalat
        } else if self.befejezodott {
            AdatImportStatusz::Kesz
        } else if self.futasban {
            AdatImportStatusz::Futasban
        } else {
            AdatImportStatusz::Kezdo
        }
    }

    /// Látható-e a statisztikai eredménysor (`picasaImportResult`).
    #[must_use]
    pub fn eredmeny_latszik(&self) -> bool {
        self.befejezodott && self.utolso_hiba.is_empty()
    }

    /// Látható-e a videódátum-sor (`finished && lastError === "" && videodatum > 0`).
    #[must_use]
    pub fn videodatum_latszik(&self) -> bool {
        self.eredmeny_latszik() && self.videodatum > 0
    }

    /// Látható-e a videódátum-hiba sor (`finished && lastError === "" && videodatumHiba > 0`).
    #[must_use]
    pub fn videodatum_hiba_latszik(&self) -> bool {
        self.eredmeny_latszik() && self.videodatum_hiba > 0
    }

    /// Látható-e a kihagyott fotók sora (`finished && kihagyott > 0`).
    #[must_use]
    pub fn kihagyott_latszik(&self) -> bool {
        self.befejezodott && self.kihagyott > 0
    }

    /// A statisztikai eredménysor hivatalos magyar szövege.
    #[must_use]
    pub fn eredmeny_szoveg(&self) -> String {
        format!(
            "{} mappa frissült: {} kulcsszó, {} hely, {} név.",
            self.mappak, self.kulcsszo, self.hely, self.arc
        )
    }
}

/// A választás után a hívó által végrehajtandó művelet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Muvelet {
    /// Nem indult művelet.
    Nincs,
    /// A kézi mappaválasztót kell megnyitni.
    KeziMappavalasztas,
    /// A kijelölt mappákat a figyelt mappák közé kell adni.
    FigyeltMappakatAtvesz(Vec<String>),
    /// A kézzel kiválasztott figyelt mappát kell hozzáadni.
    FigyeltMappaHozzaadas(String),
    /// A telepítések felderítésével kell elindítani az adatimportot.
    AutomatikusAdatAtvetel,
    /// A megadott Picasa2 adatmappát kell az adatimportnak átadni.
    KeziAdatAtvetel(String),
}

/// A párbeszéd választásának eredménye.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Valasz {
    /// A hívó által végrehajtandó parancs.
    pub muvelet: Muvelet,
    /// A választás bezárja-e a párbeszédet.
    pub dialogus_lezarul: bool,
}

/// A felület nélküli döntések gyűjtője.
pub struct PicasaAtvetel;

impl PicasaAtvetel {
    /// A `discovery/startupOfferDone` tartós jelző értelmezése a PicasaPy szerint.
    ///
    /// A `DiscoveryController._startup_offer_done` a `str(ertek).strip().lower() in ("true", "1")`
    /// szabállyal dönt; hiányzó beállításnál `false`.
    #[must_use]
    pub fn indulasi_ajanlat_megvolt_ertek(ertek: Option<&str>) -> bool {
        ertek.is_some_and(|s| matches!(s.trim().to_lowercase().as_str(), "true" | "1"))
    }

    /// Eldönti, elindulhat-e az induláskori néma felderítés és mire állítsa a jelzőt.
    ///
    /// A PicasaPy a `discovery/startupOfferDone` kulcsot már a keresés indításakor `true`-ra
    /// állítja, ezért találat nélkül vagy hiba esetén sem kérdez újra induláskor.
    #[must_use]
    pub fn indulasi_kereses_inditasa(ajanlat_mar_megvolt: bool) -> IndulasiKeresesDontes {
        if ajanlat_mar_megvolt {
            IndulasiKeresesDontes {
                keres_indul: false,
                tarolando_jelzo: None,
            }
        } else {
            IndulasiKeresesDontes {
                keres_indul: true,
                tarolando_jelzo: Some(true),
            }
        }
    }

    /// Egy helyen dönti el, hogy a Picasa adatátvételi párbeszéd megnyitható-e.
    ///
    /// Induláskor csak az első keresés találatánál jelenik meg az ajánlat; a menüből
    /// vagy migrációból a párbeszéd mindig megnyitható.
    #[must_use]
    pub fn parbeszed_nyithato(
        mod_: NyitasiMod,
        ajanlat_mar_megvolt: bool,
        telepitesek: usize,
    ) -> bool {
        match mod_ {
            NyitasiMod::Indulasi => !ajanlat_mar_megvolt && telepitesek > 0,
            NyitasiMod::KeziVagyMigracios => true,
        }
    }

    /// A keresési hiba szövege műveletmód szerint (`"startup"` elnyelődik).
    #[must_use]
    pub fn keresesi_hiba_szovege(
        mod_: KeresesiMod,
        kivetel_tipus: &str,
        uzenet: &str,
    ) -> Option<String> {
        match mod_ {
            KeresesiMod::Indulasi => None,
            KeresesiMod::Interaktiv => {
                Some(format!("The search failed: {kivetel_tipus}: {uzenet}"))
            }
        }
    }

    /// A `PicasaImportDialog` állapotszövegét adja (az üres hibaszöveg nem blokkolja az ágakat).
    #[must_use]
    pub fn statusz(
        keres_fut: bool,
        kereses_befejezodott: bool,
        hiba: Option<&str>,
        javaslatok: usize,
    ) -> FelderitesiStatusz {
        if let Some(uzenet) = hiba.filter(|s| !s.is_empty()) {
            return FelderitesiStatusz::Hiba(uzenet.to_string());
        }
        if keres_fut {
            return FelderitesiStatusz::Kereses;
        }
        if !kereses_befejezodott {
            return FelderitesiStatusz::Ures;
        }
        if javaslatok > 0 {
            FelderitesiStatusz::JavasoltMappak
        } else {
            FelderitesiStatusz::KeziTallozastJavasol
        }
    }

    /// A `PicasaImportDialog` állapota a keresési mód figyelembevételével.
    #[must_use]
    pub fn statusz_muvelettel(
        mod_: KeresesiMod,
        keres_fut: bool,
        kereses_befejezodott: bool,
        hiba: Option<(&str, &str)>,
        javaslatok: usize,
    ) -> FelderitesiStatusz {
        let hibaszoveg =
            hiba.and_then(|(tipus, uzenet)| Self::keresesi_hiba_szovege(mod_, tipus, uzenet));
        Self::statusz(
            keres_fut,
            kereses_befejezodott,
            hibaszoveg.as_deref(),
            javaslatok,
        )
    }

    /// A javaslatokból induló alapértelmezett kijelölés.
    #[must_use]
    pub fn javaslat(utvonal: impl Into<String>) -> JavasoltMappa {
        JavasoltMappa {
            utvonal: utvonal.into(),
            kijelolve: true,
        }
    }

    /// A javaslatlista alapján engedélyezett gombok.
    #[must_use]
    pub fn gombok(javaslatok: &[JavasoltMappa]) -> GombAllapot {
        GombAllapot {
            kezi_tallozas_engedelyezett: true,
            halasztas_engedelyezett: true,
            adopt_engedelyezett: !javaslatok.is_empty(),
        }
    }

    /// Az Adopt választása után bezáró művelet (az üres útvonalakat átugorja).
    #[must_use]
    pub fn adopt(javaslatok: &[JavasoltMappa]) -> Valasz {
        let kijeloltek = javaslatok
            .iter()
            .filter(|mappa| mappa.kijelolve && !mappa.utvonal.is_empty())
            .map(|mappa| mappa.utvonal.clone())
            .collect::<Vec<_>>();
        let muvelet = if kijeloltek.is_empty() {
            Muvelet::Nincs
        } else {
            Muvelet::FigyeltMappakatAtvesz(kijeloltek)
        };
        Valasz {
            muvelet,
            dialogus_lezarul: true,
        }
    }

    /// A „Not now” választása.
    #[must_use]
    pub fn halasztas() -> Valasz {
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: true,
        }
    }

    /// A „Browse manually...” gomb választása.
    #[must_use]
    pub fn kezi_tallozas() -> Valasz {
        Valasz {
            muvelet: Muvelet::KeziMappavalasztas,
            dialogus_lezarul: false,
        }
    }

    /// A kézi tallózásban kiválasztott útvonal.
    #[must_use]
    pub fn kezi_mappa_kivalasztva(utvonal: &str) -> Valasz {
        Valasz {
            muvelet: Muvelet::FigyeltMappaHozzaadas(utvonal.to_string()),
            dialogus_lezarul: true,
        }
    }

    /// Az első Picasa2 adatmappát adja a felderítés sorrendjében.
    #[must_use]
    pub fn elso_picasa2_adatmappa(telepitesek: &[PicasaTelepites]) -> Option<String> {
        telepitesek
            .iter()
            .find_map(|telepites| telepites.picasa2_mappa.clone())
    }

    /// A dialógus indulásakor kitöltendő mezőértéket adja.
    #[must_use]
    pub fn adatmappa_mezo(jelenlegi: &str, felderitett: Option<&str>) -> String {
        if jelenlegi.trim().is_empty() {
            felderitett.unwrap_or_default().to_string()
        } else {
            jelenlegi.to_string()
        }
    }

    /// A `QUrl.toLocalFile()` megfeleltetése a tallózott mappához.
    #[must_use]
    pub fn tallozott_url_helyi_utja(url: &str, windows_e: bool) -> String {
        let tiszta = url.trim();
        let Some(elotag) = tiszta.get(..5) else {
            return String::new();
        };
        if !elotag.eq_ignore_ascii_case("file:") {
            return String::new();
        }
        let helyi = crate::fajlmuveletek::url_helyi_utja(&tiszta[5..]);
        let bajtok = helyi.as_bytes();
        let windows_meghajto = windows_e
            && bajtok.first() == Some(&b'/')
            && bajtok.get(1).is_some_and(u8::is_ascii_alphabetic)
            && bajtok.get(2) == Some(&b':');
        if windows_meghajto {
            helyi[1..].to_string()
        } else {
            helyi
        }
    }

    /// Az adatimport hibakódjainak feloldása megjelenítendő szöveggé.
    #[must_use]
    pub fn adat_hiba_uzenet(nyers: &str) -> String {
        match nyers {
            HIBA_KOD_KEZI_FORRAS_KELL => "Először válassza ki a Picasa2-adatmappát.".to_string(),
            HIBA_KOD_KEZI_LEKEPEZES_KELL => {
                "Adja meg a meghajtó-leképezés mindkét útvonalát.".to_string()
            }
            egyeb => egyeb.to_string(),
        }
    }

    /// A `PicasaImportController.startManualImport` bemeneti ellenőrzése.
    pub fn kezi_import_ellenorzes(
        db3_mappa: &str,
        meghajto_elotag: &str,
        helyi_elotag: &str,
    ) -> Result<KeziImportBemenet, &'static str> {
        let konyvtar = db3_mappa.trim();
        if konyvtar.is_empty() {
            return Err(HIBA_KOD_KEZI_FORRAS_KELL);
        }
        let forras = meghajto_elotag.trim();
        let cel = helyi_elotag.trim();
        if forras.is_empty() != cel.is_empty() {
            return Err(HIBA_KOD_KEZI_LEKEPEZES_KELL);
        }
        let egyedi_lekepezes = if forras.is_empty() {
            None
        } else {
            Some((forras.to_string(), cel.to_string()))
        };
        Ok(KeziImportBemenet {
            db3_mappa: konyvtar.to_string(),
            egyedi_lekepezes,
        })
    }

    /// A `PicasaDataImportDialog` gombállapotai.
    #[must_use]
    pub const fn adat_gombok(futasban: bool) -> AdatImportGombAllapot {
        AdatImportGombAllapot {
            tallozas_engedelyezett: true,
            import_engedelyezett: !futasban,
            bezaras_engedelyezett: !futasban,
            bezaras_felirat: if futasban { "Close" } else { "OK" },
        }
    }

    /// A `PicasaDataImportDialog` bezáró gombjának (`OK`/`Close`) művelete.
    #[must_use]
    pub const fn adat_bezaras(futasban: bool) -> Valasz {
        Valasz {
            muvelet: Muvelet::Nincs,
            dialogus_lezarul: !futasban,
        }
    }

    /// A `PicasaDataImportDialog` `Browse...` gombjának művelete.
    #[must_use]
    pub const fn adat_tallozas() -> Valasz {
        Valasz {
            muvelet: Muvelet::KeziMappavalasztas,
            dialogus_lezarul: false,
        }
    }

    /// A `PicasaDataImportDialog` tallózott mappa kiválasztása utáni mező és válasz.
    #[must_use]
    pub fn adat_mappa_kivalasztva(url: &str, windows_e: bool) -> (String, Valasz) {
        (
            Self::tallozott_url_helyi_utja(url, windows_e),
            Valasz {
                muvelet: Muvelet::Nincs,
                dialogus_lezarul: false,
            },
        )
    }

    /// Az Import gomb engedélyezése.
    #[must_use]
    pub const fn import_engedelyezett(futasban: bool) -> bool {
        !futasban
    }

    /// Az Import gomb választása után átadandó művelet.
    #[must_use]
    pub fn import_inditasa(futasban: bool, forras: &str) -> Valasz {
        let muvelet = if futasban {
            Muvelet::Nincs
        } else if forras.trim().is_empty() {
            Muvelet::AutomatikusAdatAtvetel
        } else {
            match Self::kezi_import_ellenorzes(forras, "", "") {
                Ok(bemenet) => Muvelet::KeziAdatAtvetel(bemenet.db3_mappa),
                Err(_) => Muvelet::Nincs,
            }
        };
        Valasz {
            muvelet,
            dialogus_lezarul: false,
        }
    }
}

#[cfg(test)]
#[path = "../tests/data/picasa_atvetel_meres_tesztek.rs"]
pub(crate) mod meres;

#[cfg(test)]
#[path = "picasa_atvetel_felderites_tesztek.rs"]
mod felderites_tesztek;

#[cfg(test)]
#[path = "picasa_atvetel_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "picasa_atvetel_lemez_tesztek.rs"]
mod lemez_tesztek;

#[cfg(test)]
#[path = "picasa_atvetel_felulet_tesztek.rs"]
mod feluleti_tesztek;
