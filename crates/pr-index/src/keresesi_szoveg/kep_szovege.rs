//! Egyetlen kép kereshető szövegének frissítése (#1024): felirat mentése után a kép a teljes
//! képtár újraindexelése nélkül, azonnal az új szövegével kereshető.

use std::path::Path;

use rusqlite::{params, OptionalExtension, TransactionBehavior};

use crate::{kepek, lekerdezesi_hiba, ut_bajtok, Hiba, Index};

impl Index {
    /// Újraolvassa a kép feliratát és címkéit az ini-ből és a képfájlból, és átírja a kereshető
    /// szövegét. A fájl méretéhez és idejéhez nem nyúl, így a következő bejárás a többi adatát is
    /// frissíti. Hamis, ha a kép nincs az indexben.
    pub fn kep_szoveget_frissit(&mut self, foto: &Path) -> Result<bool, Hiba> {
        let kulcs = ut_bajtok(foto);
        let kind = self
            .kapcsolat
            .query_row(
                "SELECT kind FROM kepek WHERE ut = ?1",
                params![kulcs],
                |sor| sor.get::<_, String>(0),
            )
            .optional()
            .map_err(lekerdezesi_hiba)?;
        let Some(kind) = kind else {
            return Ok(false);
        };
        // a fájlokat a tranzakción kívül olvassa
        let szoveg = kepek::kep_szovege(foto, &kind)
            .map_err(|hiba| Hiba::Lekerdezes(format!("{}: {hiba}", foto.display())))?;
        let tx = self
            .kapcsolat
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(lekerdezesi_hiba)?;
        let mezok = "caption_ini = ?2, keywords_ini = ?3, caption_iptc = ?4, \
                     keywords_iptc = ?5, artist_file = ?6, copyright_file = ?7";
        let ertekek = params![
            kulcs,
            szoveg.caption_ini,
            szoveg.keywords_ini,
            szoveg.caption_iptc,
            szoveg.keywords_iptc,
            szoveg.artist_file,
            szoveg.copyright_file,
        ];
        // a szöveges tábla előbb: a sorát a képek táblája azonosítja
        tx.execute(
            &format!(
                "UPDATE kepek_keresesi_fts SET {mezok} \
                 WHERE rowid = (SELECT id FROM kepek WHERE ut = ?1)"
            ),
            ertekek,
        )
        .map_err(lekerdezesi_hiba)?;
        // a méret nélküli sor (régi index WebP képe) a dátum pótlására vár, ez a hívás csak a
        // szöveget olvassa
        let modosult = tx
            .execute(
                &format!(
                    "UPDATE kepek SET {mezok}, exif_words_pending = \
                     CASE WHEN width IS NULL THEN exif_words_pending ELSE 0 END WHERE ut = ?1"
                ),
                ertekek,
            )
            .map_err(lekerdezesi_hiba)?;
        tx.commit().map_err(lekerdezesi_hiba)?;
        Ok(modosult > 0)
    }
}

#[cfg(test)]
mod tesztek {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::{iptc, Index};

    type Eredmeny = Result<(), Box<dyn std::error::Error>>;

    static SORSZAM: AtomicU64 = AtomicU64::new(0);

    /// Ép fejlécű, 3x2 képpontos JPEG: SOI, egy alkalmazás-szegmens, méret (SOF0), képadat, EOI.
    const JPEG: &[u8] = &[
        0xff, 0xd8, 0xff, 0xe0, 0, 4, b'A', b'B', 0xff, 0xc0, 0, 11, 8, 0, 2, 0, 3, 1, 1, 0x11, 0,
        0xff, 0xda, 0, 2, b'k', b'e', b'p', 0xff, 0xd9,
    ];

    struct Proba {
        mappa: PathBuf,
        index: Index,
    }

    impl Drop for Proba {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.mappa);
        }
    }

    impl Proba {
        /// Két mappa: `a` egy JPEG-gel és egy ini-feliratú, albumban lévő PNG-vel, `b` egy képpel.
        fn uj() -> Result<Self, Box<dyn std::error::Error>> {
            let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
                .ancestors()
                .nth(2)
                .ok_or("nem található a munkafa gyökere")?;
            let mappa = gyoker.join(".tmp").join(format!(
                "pr-index-1024-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&mappa);
            fs::create_dir_all(mappa.join("k/a"))?;
            fs::create_dir_all(mappa.join("k/b"))?;
            let feliratos = iptc::felirat_beirva(JPEG, "Naplemente").ok_or("nem ép JPEG")?;
            fs::write(mappa.join("k/a/elso.jpg"), feliratos)?;
            fs::write(mappa.join("k/a/masodik.png"), b"png")?;
            fs::write(mappa.join("k/b/harmadik.png"), b"png")?;
            let index = Index::megnyit(&mappa.join("index.sqlite"))?;
            let mut proba = Self { mappa, index };
            proba.ini("a", "Kirándulás", "Csónakázás")?;
            proba.index.frissit(&pr_scan::fa_beolvas(&proba.keptar()))?;
            Ok(proba)
        }

        fn keptar(&self) -> PathBuf {
            self.mappa.join("k")
        }

        /// A kép útja elemenként fűzve: Windowson csak így egyezik az index útjával.
        fn kep(&self, nev: &str) -> PathBuf {
            nev.split('/').fold(self.keptar(), |ut, resz| ut.join(resz))
        }

        fn ini(&self, mappa: &str, album: &str, felirat: &str) -> std::io::Result<()> {
            fs::write(
                self.keptar().join(mappa).join(".picasa.ini"),
                format!(
                    "[Picasa]\r\n[.album:alb1024]\r\nname={album}\r\ntoken=alb1024\r\n\
                     [masodik.png]\r\ncaption={felirat}\r\nkeywords=balaton\r\nalbums=alb1024\r\n"
                ),
            )
        }

        fn talalat(&self, kereses: &str) -> Result<Vec<String>, crate::Hiba> {
            let keptar = self.keptar();
            let sorok = self.index.keres(kereses)?;
            Ok(sorok
                .iter()
                .filter_map(|sor| sor.ut.strip_prefix(&keptar).ok())
                .map(|ut| ut.to_string_lossy().replace('\\', "/"))
                .collect())
        }
    }

    #[test]
    fn a_teljes_frissites_a_kepfajl_es_az_ini_szoveget_is_kereshetove_teszi() -> Eredmeny {
        let p = Proba::uj()?;
        let (elso, masodik) = ("a/elso.jpg", "a/masodik.png");
        assert_eq!(p.talalat("naplemente")?, [elso]);
        for kereses in ["csónakázás", "balaton", "tag:balaton", "kirándulás"] {
            assert_eq!(p.talalat(kereses)?, [masodik], "{kereses}");
        }
        assert!(p.talalat("tag:kirándulás")?.is_empty());
        Ok(())
    }

    #[test]
    fn egy_kep_uj_felirata_a_tobbi_kep_ujraolvasasa_nelkul_keresheto() -> Eredmeny {
        let mut p = Proba::uj()?;
        let (elso, masodik) = ("a/elso.jpg", "a/masodik.png");
        let uj = iptc::felirat_beirva(JPEG, "Holdfény").ok_or("nem ép JPEG")?;
        fs::write(p.kep(elso), uj)?;
        p.ini("a", "Kirándulás", "Vitorlás")?;
        // egy másik mappa közben változott szövege nem ennek a hívásnak a dolga
        p.ini("b", "Kirándulás", "Vitorlás")?;

        assert!(p.index.kep_szoveget_frissit(&p.kep(elso))?);
        assert_eq!(p.talalat("holdfény")?, [elso]);
        assert!(p.talalat("naplemente")?.is_empty());
        assert!(p.talalat("vitorlás")?.is_empty(), "a másik kép még a régi");

        assert!(p.index.kep_szoveget_frissit(&p.kep(masodik))?);
        assert_eq!(p.talalat("vitorlás")?, [masodik]);
        assert!(p.talalat("csónakázás")?.is_empty());

        // a következő bejárás ugyanezt az állapotot adja
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        assert_eq!(p.talalat("holdfény")?, [elso]);
        assert!(p.talalat("naplemente")?.is_empty());
        Ok(())
    }

    #[test]
    fn az_indexben_nem_levo_kep_nem_kerul_be_es_az_olvashatatlan_szovege_megmarad() -> Eredmeny {
        let mut p = Proba::uj()?;
        let uj = p.kep("a/uj.png");
        fs::write(&uj, b"png")?;
        assert!(!p.index.kep_szoveget_frissit(&uj)?);
        assert!(p.talalat("uj")?.is_empty());

        let elso = p.kep("a/elso.jpg");
        fs::remove_file(&elso)?;
        assert!(p.index.kep_szoveget_frissit(&elso).is_err());
        assert_eq!(p.talalat("naplemente")?, ["a/elso.jpg"]);
        Ok(())
    }

    #[test]
    fn az_album_uj_neve_es_az_athelyezett_kep_albuma_is_keresheto() -> Eredmeny {
        let mut p = Proba::uj()?;
        p.ini("a", "Nyaralás", "Csónakázás")?;
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        assert!(p.talalat("kirándulás")?.is_empty());
        assert_eq!(p.talalat("nyaralás")?, ["a/masodik.png"]);

        let (regi, uj) = (p.keptar().join("a"), p.keptar().join("c"));
        fs::rename(&regi, &uj)?;
        p.index.mappat_athelyez(&regi, &uj)?;
        assert_eq!(p.talalat("nyaralás")?, ["c/masodik.png"]);
        Ok(())
    }

    /// EXIF gyártó, modell, szerző, szerzői jog és felvételi dátum az IFD0-ban,
    /// előtte a megadott SHORT mezők.
    fn tiff(szamok: &[(u16, u16)], szerzo: &str, jog: &str, datum: &str) -> Vec<u8> {
        // a PicasaPy olvasója (Pillow) a szöveges EXIF mezőt Latin-1 bájtoknak veszi
        let szoveg = |ertek: &str| ertek.chars().chain(['\0']).map(|jel| jel as u8).collect();
        let mezok: [(u16, Vec<u8>); 5] = [
            (271, szoveg("Canon")),
            (272, szoveg("EOS R5")),
            (306, szoveg(datum)),
            (315, szoveg(szerzo)),
            (33_432, szoveg(jog)),
        ];
        let db = szamok.len() + mezok.len();
        let mut tiff = b"II*\0\x08\0\0\0".to_vec();
        tiff.extend_from_slice(&(db as u16).to_le_bytes());
        for (cimke, ertek) in szamok {
            tiff.extend_from_slice(&cimke.to_le_bytes());
            tiff.extend_from_slice(&[3, 0, 1, 0, 0, 0]);
            tiff.extend_from_slice(&u32::from(*ertek).to_le_bytes());
        }
        let mut eltolas = 8 + 2 + db * 12 + 4;
        for (cimke, adat) in &mezok {
            tiff.extend_from_slice(&cimke.to_le_bytes());
            tiff.extend_from_slice(&2_u16.to_le_bytes());
            tiff.extend_from_slice(&(adat.len() as u32).to_le_bytes());
            tiff.extend_from_slice(&(eltolas as u32).to_le_bytes());
            eltolas += adat.len();
        }
        tiff.extend_from_slice(&0_u32.to_le_bytes());
        for (_, adat) in &mezok {
            tiff.extend_from_slice(adat);
        }
        tiff
    }

    fn szerzos_tiff(szerzo: &str, jog: &str, datum: &str) -> Vec<u8> {
        tiff(&[], szerzo, jog, datum)
    }

    /// Önálló, 8x8 képpontos szürke TIFF kép mezői (méret, bitmélység, tömörítés, képsáv).
    const TIFF_KEP: [(u16, u16); 8] = [
        (256, 8),
        (257, 8),
        (258, 8),
        (259, 1),
        (262, 1),
        (273, 8),
        (278, 8),
        (279, 64),
    ];

    fn szerzos_jpeg(szerzo: &str, jog: &str, datum: &str) -> Vec<u8> {
        let tiff = szerzos_tiff(szerzo, jog, datum);
        let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
        jpeg.extend_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
        jpeg.extend_from_slice(b"Exif\0\0");
        jpeg.extend_from_slice(&tiff);
        jpeg.extend_from_slice(&JPEG[2..]);
        jpeg
    }

    /// 8x8 képpontos PNG; a képadat utáni daraboknak nem kell ép ellenőrzőösszeg.
    fn szerzos_png(tiff: &[u8]) -> Vec<u8> {
        let fejlec: &[u8] = &[0, 0, 0, 8, 0, 0, 0, 8, 8, 2, 0, 0, 0];
        let kepadat: &[u8] = &[0x78, 0x9c, 0x63, 0, 0, 0, 0, 1];
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (tipus, adat, osszeg) in [
            (b"IHDR", fejlec, [0x4b, 0x6d, 0x29, 0xdc]),
            (b"IDAT", kepadat, [0; 4]),
            (b"eXIf", tiff, [0; 4]),
            (b"IEND", &[], [0; 4]),
        ] {
            png.extend((adat.len() as u32).to_be_bytes());
            png.extend_from_slice(tipus);
            png.extend_from_slice(adat);
            png.extend(osszeg);
        }
        png
    }

    /// 8x8 képpontos WebP, a fájl végén álló EXIF darabbal; a kitöltés a fájlt nagyítja.
    fn szerzos_webp(tiff: &[u8], kitoltes: usize) -> Vec<u8> {
        let vp8x: &[u8] = &[0x08, 0, 0, 0, 7, 0, 0, 7, 0, 0];
        let mut vp8 = vec![0x10, 0, 0, 0x9d, 0x01, 0x2a, 8, 0, 8, 0];
        vp8.resize(10 + kitoltes, 0);
        let mut webp = b"RIFF\0\0\0\0WEBP".to_vec();
        for (tipus, adat) in [(b"VP8X", vp8x), (b"VP8 ", &vp8), (b"EXIF", tiff)] {
            webp.extend_from_slice(tipus);
            webp.extend((adat.len() as u32).to_le_bytes());
            webp.extend_from_slice(adat);
            webp.resize(webp.len().next_multiple_of(2), 0);
        }
        let meret = (webp.len() - 8) as u32;
        webp[4..8].copy_from_slice(&meret.to_le_bytes());
        webp
    }

    #[test]
    fn a_szerzo_tiff_png_es_webp_fajlbol_is_keresheto_nagy_webp_bol_is() -> Eredmeny {
        let mut p = Proba::uj()?;
        let mezok = ("Fuß Anna", "CC-BY-SA 4.0", "2019:03:01 09:15:00");
        let tiff_kep = tiff(&TIFF_KEP, mezok.0, mezok.1, mezok.2);
        let tiff = szerzos_tiff(mezok.0, mezok.1, mezok.2);
        let kepek = [
            ("a/k1.tif", tiff_kep),
            ("a/k2.png", szerzos_png(&tiff)),
            ("a/k3.webp", szerzos_webp(&tiff, 0)),
            ("a/k4.webp", szerzos_webp(&tiff, 17 * 1024 * 1024)),
        ];
        for (nev, bajtok) in &kepek {
            fs::write(p.kep(nev), bajtok)?;
        }
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        let vart: Vec<&str> = kepek.iter().map(|(nev, _)| *nev).collect();
        // az index a PicasaPy `casefold` alakját tárolja
        for kereses in ["anna", "fuss", "sa"] {
            assert_eq!(p.talalat(kereses)?, vart, "{kereses}");
        }
        assert_eq!(p.talalat("2019:03:01")?, vart);

        // a korábban nem olvasott WebP a pótláskor a dátumát is megkapja
        p.index.kapcsolat.execute(
            "UPDATE kepek SET exif_words_pending = 1, taken_at = NULL, width = NULL, \
             height = NULL, artist_file = NULL WHERE nev_keres = 'k3.webp'",
            [],
        )?;
        assert_eq!(p.talalat("2019:03:01")?.len(), 3);
        // a pótlás előtt mentett felirat nem veszi el a pótlást
        let k3 = p.kep("a/k3.webp");
        assert!(p.index.kep_szoveget_frissit(&k3)?);
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        assert_eq!(p.talalat("2019:03:01")?, vart);
        Ok(())
    }

    #[test]
    fn a_szerzo_a_jog_es_a_teljes_datum_keresheto_a_cimke_elotag_nem_szukit() -> Eredmeny {
        let mut p = Proba::uj()?;
        let kep = p.kep("a/szerzo.jpg");
        fs::write(
            &kep,
            szerzos_jpeg("Diego Delso", "CC-BY-SA 4.0", "2019:03:01 09:15:00"),
        )?;
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        for kereses in [
            "delso",
            "diego delso",
            "cc",
            "sa",
            "2019:03:01",
            "2019:03:0",
            "címke:delso",
            "címke:naplemente",
        ] {
            let vart = if kereses == "címke:naplemente" {
                "a/elso.jpg"
            } else {
                "a/szerzo.jpg"
            };
            assert_eq!(p.talalat(kereses)?, [vart], "{kereses}");
        }
        // a tag: előtag továbbra is csak a címkéket nézi, az egy jegyű szám nem keresőszó,
        // a gyártó és a modell sem kereshető, ahogy a PicasaPyban
        assert!(p.talalat("tag:delso")?.is_empty());
        for kereses in ["4", "canon", "eos"] {
            assert!(p.talalat(kereses)?.is_empty(), "{kereses}");
        }

        // egyetlen kép frissítése az új szerzőt is azonnal kereshető teszi
        fs::write(
            &kep,
            szerzos_jpeg(
                "Kovacs Anna",
                "Minden jog fenntartva",
                "2020:01:02 03:04:05",
            ),
        )?;
        assert!(p.index.kep_szoveget_frissit(&kep)?);
        assert_eq!(p.talalat("kovacs")?, ["a/szerzo.jpg"]);
        assert!(p.talalat("delso")?.is_empty());

        // a csupa nagybetűs szerző neve előtaggal is talál
        fs::write(
            &kep,
            szerzos_jpeg("SLUSARCZYK Jan", "CC-BY-SA 4.0", "2019:03:01 09:15:00"),
        )?;
        assert!(p.index.kep_szoveget_frissit(&kep)?);
        assert_eq!(p.talalat("slusar")?, ["a/szerzo.jpg"]);
        assert!(p.talalat("kovacs")?.is_empty());
        Ok(())
    }

    #[test]
    fn a_tizenegyes_index_potlasa_es_a_meglevo_oszlop_mellett_is_atall() -> Eredmeny {
        let mut p = Proba::uj()?;
        fs::write(
            p.kep("a/szerzo.jpg"),
            szerzos_jpeg("Diego Delso", "CC-BY-SA 4.0", "2019:03:01 09:15:00"),
        )?;
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        // a meglévő 11-es index: nincs szerző oszlop, szűk a kereső tábla
        p.index.kapcsolat.execute_batch(
            "DROP TABLE kepek_keresesi_fts;
             CREATE VIRTUAL TABLE kepek_keresesi_fts USING fts5(
                 nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc);
             INSERT INTO kepek_keresesi_fts
                 (rowid, nev, caption_ini, keywords_ini, caption_iptc, keywords_iptc)
                 SELECT id, nev_keres, caption_ini, keywords_ini, caption_iptc, keywords_iptc
                 FROM kepek;
             ALTER TABLE kepek DROP COLUMN artist_file;
             ALTER TABLE kepek DROP COLUMN copyright_file;
             ALTER TABLE kepek DROP COLUMN exif_words_pending;
             PRAGMA user_version = 11;",
        )?;
        p.index = Index::megnyit(&p.mappa.join("index.sqlite"))?;
        assert!(p.talalat("delso")?.is_empty(), "pótlás előtt nincs találat");
        // a régi adat a pótlás előtt is kereshető marad
        assert_eq!(p.talalat("naplemente")?, ["a/elso.jpg"]);
        assert_eq!(p.talalat("szerzo")?, ["a/szerzo.jpg"]);
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        assert_eq!(p.talalat("delso")?, ["a/szerzo.jpg"]);
        assert_eq!(p.talalat("sa")?, ["a/szerzo.jpg"]);
        let potlando: i64 = p.index.kapcsolat.query_row(
            "SELECT COUNT(*) FROM kepek WHERE exif_words_pending != 0",
            [],
            |sor| sor.get(0),
        )?;
        assert_eq!(potlando, 0);
        // a régi verzióra visszaállított friss index oszlopai már megvannak, de üresek:
        // a találat csak a pótlás után jöhet vissza, a megmaradt oszlop nem adja
        p.index.kapcsolat.execute_batch(
            "UPDATE kepek SET artist_file = NULL, copyright_file = NULL;
             PRAGMA user_version = 11;",
        )?;
        p.index = Index::megnyit(&p.mappa.join("index.sqlite"))?;
        assert!(p.talalat("delso")?.is_empty(), "pótlás előtt nincs találat");
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        assert_eq!(p.talalat("delso")?, ["a/szerzo.jpg"]);
        Ok(())
    }

    #[test]
    fn olvashatatlan_kepfajlnal_a_potlas_megorzi_a_feliratot_es_a_cimket() -> Eredmeny {
        let mut p = Proba::uj()?;
        p.index.kapcsolat.execute(
            "UPDATE kepek SET exif_words_pending = 1, keywords_iptc = ?1 \
             WHERE nev_keres = 'elso.jpg'",
            rusqlite::params![r#"["part"]"#],
        )?;
        let elso = p.kep("a/elso.jpg");
        // a bejárás után eltűnő fájlt az index már nem tudja megnyitni, rootként sem
        let bejaras = pr_scan::fa_beolvas(&p.keptar());
        fs::remove_file(&elso)?;
        p.index.frissit(&bejaras)?;
        // a meglévő felirat és címke nem törlődik, a sor pótlásra vár
        assert_eq!(p.talalat("naplemente")?, ["a/elso.jpg"]);
        assert_eq!(p.talalat("tag:part")?, ["a/elso.jpg"]);
        let potlando: i64 = p.index.kapcsolat.query_row(
            "SELECT exif_words_pending FROM kepek WHERE nev_keres = 'elso.jpg'",
            [],
            |sor| sor.get(0),
        )?;
        assert_eq!(potlando, 1);
        Ok(())
    }

    #[test]
    fn cimkemodositas_utan_a_friss_talalat_az_uj_cimket_adja() -> Eredmeny {
        let mut p = Proba::uj()?;
        assert_eq!(p.talalat("tag:balaton")?, ["a/masodik.png"]);
        fs::write(
            p.keptar().join("a/.picasa.ini"),
            "[masodik.png]\r\ncaption=Csónakázás\r\nkeywords=tengerpart\r\n",
        )?;
        assert!(p.index.kep_szoveget_frissit(&p.kep("a/masodik.png"))?);
        assert_eq!(p.talalat("tag:tengerpart")?, ["a/masodik.png"]);
        assert!(p.talalat("tag:balaton")?.is_empty());
        Ok(())
    }

    #[test]
    fn a_photo_kizaro_evvel_ugyanazt_adja_mint_a_picasapy_probaja() -> Eredmeny {
        let mut p = Proba::uj()?;
        let datumok = "2019:03:01 2019:03:02 2019:03:03 2019:03:04 2019:03:05 2019:03:06 \
                       2019:03:07 2014:11:01 2014:11:02 2014:11:03 2009:05:08 2021:01:03 \
                       2021:12:20";
        for (szam, datum) in datumok.split_whitespace().enumerate() {
            fs::write(
                p.kep(&format!("a/photo_{:02}.jpg", szam + 1)),
                szerzos_jpeg("Diego Delso", "CC-BY-SA 4.0", &format!("{datum} 09:15:00")),
            )?;
        }
        p.index.frissit(&pr_scan::fa_beolvas(&p.keptar()))?;
        // a mérce próbájának darabszámai (`test_search_taken_at_7241.py`)
        for (kereses, db) in [
            ("photo", 13),
            ("2019:03", 7),
            ("2019", 7),
            ("2019:03:0", 7),
            ("2019:03 photo", 7),
            ("2014:11", 3),
            ("2009:05", 1),
            ("2021", 2),
        ] {
            assert_eq!(p.talalat(kereses)?.len(), db, "{kereses}");
        }
        // pontosan a hét 2019-es kép esik ki
        let maradt: Vec<String> = (8..=13).map(|n| format!("a/photo_{n:02}.jpg")).collect();
        assert_eq!(p.talalat("photo -2019")?, maradt);
        assert_eq!(p.talalat("2019:03:01")?, ["a/photo_01.jpg"]);
        Ok(())
    }
}
