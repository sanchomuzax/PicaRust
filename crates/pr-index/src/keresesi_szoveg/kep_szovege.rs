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
        let mezok = "caption_ini = ?2, keywords_ini = ?3, caption_iptc = ?4, keywords_iptc = ?5";
        let ertekek = params![
            kulcs,
            szoveg.caption_ini,
            szoveg.keywords_ini,
            szoveg.caption_iptc,
            szoveg.keywords_iptc,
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
        let modosult = tx
            .execute(&format!("UPDATE kepek SET {mezok} WHERE ut = ?1"), ertekek)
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
}
