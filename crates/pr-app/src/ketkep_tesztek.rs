//! A kétképes néző (#955) próbái valódi egéreseményekkel. A lépéssor a mérőszkripté
//! (`tests/ketkep_kep_picasapy.py`), a referenciaképek a futtatott PicasaPy-ról valók.

use std::path::PathBuf;

use super::super::super::ketkep_felulet::jelolok_betoltve;
use super::*;
use crate::beallitas_tar::BeallitasIro;
use crate::felulet_generalt::KetkepAllapot;

type Pont = (f32, f32);
type Terulet = (u32, u32, u32, u32);

const EGY: Pont = (812.0, 52.0);
const AB: Pont = (850.0, 52.0);
const AA: Pont = (888.0, 52.0);
const FOKUSZ_GOMB: Pont = (934.0, 52.0);
const ELRENDEZES_GOMB: Pont = (973.0, 52.0);
const KOVETKEZO: Pont = (767.0, 52.0);
const SZALAG_KOVETKEZO: Pont = (671.0, 52.0);
const BAL_KEP: Pont = (465.0, 317.0);
const JOBB_KEP: Pont = (815.0, 317.0);
const KEPTERULET: Terulet = (294, 89, 692, 456);

/// A mért mintaképek egy eldobható mappában, a beállítások mappájával együtt. A próbaszálon
/// kívül él: az újraindítás új szálat kap, mert a Slint platform szálanként egyszer indítható.
struct Keptar {
    _alap: crate::kepernyokep::racs_tesztek::TesztMappa,
    album: PathBuf,
    gyorstar: PathBuf,
}

impl Keptar {
    fn uj(nev: &str) -> Result<Self, String> {
        let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
        let keptar = alap.0.join("keptar");
        let gyorstar = alap.0.join("gyorstar");
        crate::kepernyokep::racs_tesztek::keptar_ir(&keptar, &gyorstar)?;
        Ok(Self {
            album: keptar.join("2024-nyar"),
            gyorstar,
            _alap: alap,
        })
    }

    /// Külön, nagy vermű szálon megnyitja a nézőt, és lefuttatja a próbát.
    fn futtat(
        &self,
        proba: impl FnOnce(Pad) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        let (album, gyorstar) = (self.album.clone(), self.gyorstar.clone());
        nagy_vermu_proba(move || {
            proba(Pad {
                proba: nezot_nyit(&album, &gyorstar)?,
                album,
            })
        })
    }
}

struct Pad {
    proba: Proba,
    album: PathBuf,
}

/// Az ini egy szakaszának `crop=` és `filters=` sorai.
fn mentett(album: &Path, nev: &str) -> Vec<String> {
    let ini = std::fs::read_to_string(album.join(".picasa.ini")).unwrap_or_default();
    let fejlec = format!("[{nev}]");
    ini.lines()
        .skip_while(|sor| sor.trim() != fejlec)
        .skip(1)
        .take_while(|sor| !sor.starts_with('['))
        .filter(|sor| sor.starts_with("crop=") || sor.starts_with("filters="))
        .map(str::to_owned)
        .collect()
}

fn nezot_nyit(album: &Path, gyorstar: &Path) -> Result<Proba, String> {
    let fotok = (0..5)
        .map(|sorszam| {
            let ut = album.join(format!("kep-{sorszam}.jpg"));
            let meret = std::fs::metadata(&ut)
                .map_err(|hiba| hiba.to_string())?
                .len();
            Ok(Foto {
                ut,
                meret,
                mtime_ns: 0,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let iro = BeallitasIro::indit(gyorstar.to_path_buf());
    let mut proba = Proba::uj_iroval(album, &fotok, Some(iro))?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &proba.kezelo.munkak,
        proba.kezelo.eredmeny_kuldo(),
        gyorstar,
    );
    let _ = proba.rajzol();
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(1000.0 - 278.0, 144.0);
    proba.dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    proba.varj("a néző és az első kép", |proba| {
        proba.app.get_nezo_nyitva()
            && proba.kezelo.allapot.borrow().nezett == Some(0)
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    Ok(proba)
}

impl Pad {
    fn ketkep(&self) -> KetkepAllapot<'_> {
        self.proba.app.global::<KetkepAllapot>()
    }

    fn nezett(&self) -> Option<usize> {
        self.proba.kezelo.allapot.borrow().nezett
    }

    fn kattint(&mut self, (x, y): Pont) {
        self.proba.kattint(x, y);
    }

    fn billentyu(&mut self, billentyu: Key) {
        self.proba.billentyu(billentyu);
    }

    /// Megvárja, hogy a kijelölt kép be legyen töltve, és a másik fél képe elkészüljön.
    fn varj_allasra(&mut self, nezet: i32, jobb: bool, nezett: usize) -> Result<(), String> {
        let hiba = format!("nezet={nezet} jobb={jobb} nezett={nezett}");
        self.proba.varj(&hiba, |proba| {
            let ketkep = proba.app.global::<KetkepAllapot>();
            ketkep.get_nezet() == nezet
                && ketkep.get_jobb_fokusz() == jobb
                && proba.kezelo.allapot.borrow().nezett == Some(nezett)
                && proba.app.get_szerkeszto_allapot().szerkesztheto
                && (nezet == 0 || ketkep.get_masik_kep().size().width > 0)
        })
    }

    /// A filmszalag közepén álló (keretes) és a másik fél kékkel jelölt képe.
    fn szalag(&self) -> (Vec<i32>, Vec<i32>) {
        let cellak = self.proba.app.get_nezo_filmszalag();
        let jelolt = |szuro: fn(&crate::NezoFilmszalagCella) -> bool| {
            (0..cellak.row_count())
                .filter_map(|sor| cellak.row_data(sor))
                .filter(szuro)
                .map(|cella| cella.id)
                .collect::<Vec<_>>()
        };
        (jelolt(|cella| cella.aktualis), jelolt(|cella| cella.masik))
    }

    /// Vágás eszköz, és valódi húzással új kijelölés a megadott pontok között.
    fn vagast_huz(&mut self, (x0, y0): Pont, (x1, y1): Pont) -> Result<(), String> {
        self.proba
            .app
            .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        let _ = self.proba.rajzol();
        // vágott képen a mentett kijelölés már látszik: a húzásnak ezt kell megváltoztatnia
        let elotte = self.kijeloles();
        self.proba.huz(x0, y0, x1, y1);
        self.proba.varj("a vágás új kijelölése", move |proba| {
            let vagas = proba.app.global::<VagasAllapot>();
            vagas.get_sel_van() && Some(vagas.get_sel_bal()) != elotte
        })
    }

    fn kijeloles(&self) -> Option<f32> {
        let vagas = self.proba.app.global::<VagasAllapot>();
        vagas.get_sel_van().then(|| vagas.get_sel_bal())
    }

    fn vag(&mut self, bal: f32, jobb: f32) -> Result<(), String> {
        let _ = self.proba.rajzol();
        self.proba
            .app
            .global::<VagasAllapot>()
            .invoke_elfogad(bal, 0.1, jobb, 0.8, false);
        self.proba.varj("a vágás átvétele", |proba| {
            proba.app.get_szerkeszto_allapot().szerkesztheto
        })
    }

    fn mentett(&self, nev: &str) -> Vec<String> {
        mentett(&self.album, nev)
    }

    fn varj_mentesre(
        &mut self,
        nev: &str,
        jo: impl Fn(&[String]) -> bool,
    ) -> Result<Vec<String>, String> {
        let hatarido = Instant::now() + VARAKOZAS;
        loop {
            let sorok = self.mentett(nev);
            if jo(&sorok) {
                return Ok(sorok);
            }
            if Instant::now() > hatarido {
                return Err(format!("{nev} mentése nem érkezett meg: {sorok:?}"));
            }
            self.proba.varj("egy ütem", |_| true)?;
        }
    }

    fn hasonlit(&mut self, nev: &str, terulet: Terulet) -> Result<(), String> {
        self.hasonlit_mint(nev, nev, terulet)
    }

    /// A terület összevetése a PicasaPy képével (küszöb 64, legfeljebb 5% eltérés).
    fn hasonlit_mint(
        &mut self,
        nev: &str,
        minta: &str,
        (x, y, szel, mag): Terulet,
    ) -> Result<(), String> {
        let ut = picasapy_referencia_fajl(&format!("picasapy-ketkep/picasapy-ketkep-{minta}.png"))?;
        let py = image::open(ut)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
        let py = image::imageops::crop_imm(&py, x, y, szel, mag).to_image();
        let hatarido = Instant::now() + VARAKOZAS;
        loop {
            self.proba.varj("egy ütem", |_| true)?;
            let kep = self.proba.rajzol();
            let resz = image::imageops::crop_imm(&kep, x, y, szel, mag).to_image();
            let elteres = kepek_osszevetese(&resz, &py, 64)?;
            let jo = elteres.eltero_arany() <= 0.05;
            if jo || Instant::now() > hatarido {
                let sor = format!(
                    "FELULETHUSEG: ketkep-{nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
                    elteres.eltero_pixel, elteres.osszes_pixel
                );
                std::io::stdout()
                    .write_all(sor.as_bytes())
                    .map_err(|hiba| hiba.to_string())?;
                return jo
                    .then_some(())
                    .ok_or_else(|| format!("{nev}: 5% fölötti eltérés"));
            }
        }
    }

    /// A háttér egy képpontja a PicasaPy képével azonos színű: a halvány rámutatás a 64-es
    /// küszöb alatt maradna, ezért a szín külön is mér.
    fn hatter_egyezik(&mut self, minta: &str, (x, y): (u32, u32)) -> Result<(), String> {
        let ut = picasapy_referencia_fajl(&format!("picasapy-ketkep/picasapy-ketkep-{minta}.png"))?;
        let py = image::open(ut)
            .map_err(|hiba| hiba.to_string())?
            .into_rgb8();
        let (mienk, vart) = (*self.proba.rajzol().get_pixel(x, y), *py.get_pixel(x, y));
        mienk
            .0
            .iter()
            .zip(vart.0)
            .all(|(egy, masik)| egy.abs_diff(masik) <= 2)
            .then_some(())
            .ok_or_else(|| format!("{minta}: a háttér {mienk:?}, a PicasaPy-ban {vart:?}"))
    }

    /// A nyitott szerkesztőeszköz neve, üres, ha nincs.
    fn eszkoz(&self) -> String {
        self.proba
            .app
            .get_szerkeszto_allapot()
            .aktiv_eszkoz
            .to_string()
    }

    /// A/A-ban mindkét fél más vágást kap, a fókusz a jobb félen marad: az ini a jobb
    /// felet tartja, a bal csak a memóriában van. A visszaadott pár a bal és a jobb ini-sora.
    fn aa_utkozes(&mut self) -> Result<(Vec<String>, Vec<String>), String> {
        self.kattint(AA);
        self.varj_allasra(2, false, 0)?;
        let elotte = self.mentett("kep-0.jpg");
        self.vag(0.1, 0.6)?;
        let bal = self.varj_mentesre("kep-0.jpg", |sorok| sorok != elotte.as_slice())?;
        self.kattint(JOBB_KEP);
        self.varj_allasra(2, true, 0)?;
        self.varj_mentesre("kep-0.jpg", |sorok| sorok != bal.as_slice())?;
        self.vag(0.3, 0.9)?;
        let jobb = self.varj_mentesre("kep-0.jpg", |sorok| {
            sorok != bal.as_slice() && sorok.iter().any(|sor| sor.starts_with("crop="))
        })?;
        Ok((bal, jobb))
    }

    /// A "Kijelölve" jelvény sötétszürke alapja a megadott bal felső sarok belsejében.
    fn jelveny_itt(&mut self, x: u32, y: u32) -> bool {
        let kep = self.proba.rajzol();
        [(x + 3, y + 5), (x + 82, y + 20)]
            .iter()
            .all(|&(x, y)| *kep.get_pixel(x, y) == Rgb([102, 102, 102]))
    }
}

#[test]
fn a_ket_kepes_nezet_gombjai_lapozasa_es_kepe_a_picasapye_955() -> Result<(), String> {
    Keptar::uj("955-ket-kep")?.futtat(|mut pad| {
        // a két gomb sosem letiltott: rámutatva a PicasaPy szürke hátterét kapja
        for (minta, (x, y), balra) in [("ramutatas-ab", AB, 831), ("ramutatas-aa", AA, 869)] {
            egeret_mozgat(&pad.proba, x, y);
            pad.hasonlit_mint(minta, minta, (balra, 41, 38, 22))?;
            pad.hatter_egyezik(minta, (balra + 3, 44))?;
        }
        egeret_mozgat(&pad.proba, 10.0, 600.0);
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        assert_eq!(pad.szalag(), (vec![0], vec![1]), "a jobb kép a következő");
        pad.hasonlit("ab", KEPTERULET)?;
        pad.hasonlit_mint("felsosav", "ab", (793, 41, 197, 22))?;
        assert!(pad.jelveny_itt(489, 136), "a jelvény a bal kép fölött");

        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        assert_eq!(
            pad.szalag(),
            (vec![0], vec![1]),
            "a sáv a bal kép körül marad"
        );
        pad.hasonlit("ab-jobb", KEPTERULET)?;
        assert!(pad.jelveny_itt(705, 136), "a jelvény a jobb kép fölött");

        // a lapozás a kijelölt felet lépteti
        pad.kattint(KOVETKEZO);
        pad.varj_allasra(1, true, 2)?;
        assert_eq!(pad.szalag(), (vec![0], vec![2]));
        pad.kattint(FOKUSZ_GOMB);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(KOVETKEZO);
        pad.varj_allasra(1, false, 1)?;
        assert_eq!(pad.szalag(), (vec![1], vec![2]), "a jobb kép helyben marad");
        pad.kattint(SZALAG_KOVETKEZO);
        pad.varj_allasra(1, false, 2)?;

        pad.kattint(ELRENDEZES_GOMB);
        assert!(pad.ketkep().get_fuggoleges());
        pad.hasonlit("ab-fuggoleges", KEPTERULET)?;
        pad.kattint(ELRENDEZES_GOMB);

        pad.kattint(EGY);
        pad.varj_allasra(0, false, 2)?;
        pad.kattint(AA);
        pad.varj_allasra(2, false, 2)?;
        pad.hasonlit("aa", KEPTERULET)?;
        // módosítás nélkül a visszalépés nem kérdez
        pad.kattint(EGY);
        pad.varj_allasra(0, false, 2)?;
        assert_eq!(pad.ketkep().get_kerdes(), 0);

        // egy képes nézetben a lapozás nem kérdez, nyitott vágásnál sem
        pad.vagast_huz((500.0, 200.0), (760.0, 400.0))?;
        pad.kattint(KOVETKEZO);
        pad.varj_allasra(0, false, 3)?;
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        Ok(())
    })
}

#[test]
fn a_felbehagyott_vagas_kerdese_mindharom_gombbal_955() -> Result<(), String> {
    Keptar::uj("955-kerdes")?.futtat(|mut pad| {
        pad.vagast_huz((500.0, 200.0), (760.0, 400.0))?;
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 1, "belépéskor kérdez");
        assert_eq!(pad.ketkep().get_nezet(), 0, "a váltás a válaszra vár");
        pad.hasonlit("kerdes-belepes", (326, 270, 349, 140))?;

        // Esc és Enter nem zár, a Tab a jelölőn és a két gombon jár körbe
        pad.billentyu(Key::Escape);
        pad.billentyu(Key::Return);
        assert_eq!(pad.ketkep().get_kerdes(), 1);
        for vart in [0, 1, 2, 0] {
            pad.billentyu(Key::Tab);
            assert_eq!(pad.ketkep().get_fokusz(), vart);
        }
        assert!(pad.mentett("kep-0.jpg").is_empty());

        // Módosítások alkalmazása
        pad.kattint((437.0, 389.0));
        pad.varj_allasra(1, false, 0)?;
        let bal = pad.varj_mentesre("kep-0.jpg", |sorok| !sorok.is_empty())?;
        assert!(
            pad.mentett("kep-1.jpg").is_empty(),
            "a másik kép érintetlen"
        );

        // fókuszváltáskor Mégse is van: nem vált, az eszköz nyitva marad
        pad.vagast_huz((330.0, 200.0), (420.0, 260.0))?;
        pad.kattint(JOBB_KEP);
        assert_eq!(pad.ketkep().get_kerdes(), 2);
        pad.hasonlit("kerdes-megse", (306, 270, 389, 140))?;
        for vart in [0, 1, 2, 3, 0] {
            pad.billentyu(Key::Tab);
            assert_eq!(pad.ketkep().get_fokusz(), vart);
        }
        pad.kattint((660.0, 389.0));
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        assert!(!pad.ketkep().get_jobb_fokusz());
        assert_eq!(pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");

        // Módosítások elvetése: a váltás megtörténik, mentés nincs
        pad.kattint(JOBB_KEP);
        pad.kattint((553.0, 389.0));
        pad.varj_allasra(1, true, 1)?;
        assert_eq!(pad.mentett("kep-0.jpg"), bal);
        assert!(pad.mentett("kep-1.jpg").is_empty());

        // a jobb fél mentése csak a jobb kép szakaszát írja
        pad.vag(0.2, 0.9)?;
        pad.varj_mentesre("kep-1.jpg", |sorok| !sorok.is_empty())?;
        assert_eq!(pad.mentett("kep-0.jpg"), bal);
        Ok(())
    })
}

#[test]
fn a_ne_kerdezzen_jelolo_ujrainditas_utan_is_ervenyes_955() -> Result<(), String> {
    let keptar = Keptar::uj("955-jelolo")?;
    keptar.futtat(|mut pad| {
        pad.vagast_huz((500.0, 200.0), (760.0, 400.0))?;
        pad.kattint(AB);
        pad.kattint((339.0, 348.0));
        assert!(
            pad.ketkep().get_ne_kerdezzen(),
            "a jelölő kattintásra bekapcsol"
        );
        pad.kattint((437.0, 389.0));
        pad.varj_allasra(1, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| !sorok.is_empty())?;
        Ok(())
    })?;
    let elso = mentett(&keptar.album, "kep-0.jpg");
    let beallitas = std::fs::read_to_string(keptar.gyorstar.join("beallitasok.ini"))
        .map_err(|hiba| hiba.to_string())?;
    assert!(beallitas.contains("confirm/DoNotAskOnEndEditModality/remember=true"));

    keptar.futtat(|mut pad| {
        pad.proba.varj("a tárolt jelölők", |_| jelolok_betoltve())?;
        let elso = pad.mentett("kep-0.jpg");
        pad.vagast_huz((360.0, 110.0), (480.0, 190.0))?;
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 0, "nem kérdez újra");
        pad.varj_allasra(1, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok != elso.as_slice())?;
        Ok(())
    })?;
    assert_ne!(mentett(&keptar.album, "kep-0.jpg"), elso);
    Ok(())
}

#[test]
fn az_aa_felei_kulon_szerkeszthetok_es_utkozeskor_kerdez_955() -> Result<(), String> {
    Keptar::uj("955-utkozes")?.futtat(|mut pad| {
        let masodik_szakasz = pad.mentett("kep-1.jpg");
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.1, 0.6)?;
        let bal = pad.varj_mentesre("kep-0.jpg", |sorok| !sorok.is_empty())?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        // a jobb fél még a belépéskori, szerkesztetlen lánccal áll
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok != bal.as_slice())?;
        pad.vag(0.3, 0.9)?;
        let jobb = pad.varj_mentesre("kep-0.jpg", |sorok| {
            sorok.iter().any(|sor| sor.starts_with("crop="))
        })?;
        assert_ne!(bal, jobb);

        // lapozás és visszalépés is kérdez; Mégse és Esc marad
        pad.kattint(KOVETKEZO);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.hasonlit("kerdes-aa", (324, 262, 352, 157))?;
        pad.kattint((641.0, 398.0));
        assert_eq!((pad.ketkep().get_kerdes(), pad.nezett()), (0, Some(0)));
        pad.kattint(EGY);
        for vart in [0, 1, 2, 3, 0] {
            pad.billentyu(Key::Tab);
            assert_eq!(pad.ketkep().get_fokusz(), vart);
        }
        pad.billentyu(Key::Escape);
        assert_eq!(
            (pad.ketkep().get_kerdes(), pad.ketkep().get_nezet()),
            (0, 2)
        );

        // a "Bal" gomb a memóriában álló bal felet írja ki
        pad.kattint(EGY);
        pad.kattint((532.0, 398.0));
        pad.varj_allasra(0, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;

        // Enter a kijelölt (itt a bal) oldalt választja
        pad.kattint(AA);
        pad.varj_allasra(2, true, 0)?;
        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.2, 0.7)?;
        let uj_bal = pad.varj_mentesre("kep-0.jpg", |sorok| sorok != bal.as_slice())?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.vag(0.35, 0.95)?;
        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.billentyu(Key::Return);
        pad.varj_allasra(0, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == uj_bal.as_slice())?;

        // a Vágás "Alkalmaz és tovább" gombja is kérdez: a memóriában álló fél nem veszhet el
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.1, 0.5)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        let _ = pad.proba.rajzol();
        pad.proba
            .app
            .global::<VagasAllapot>()
            .invoke_elfogad(0.4, 0.1, 0.8, 0.8, true);
        assert_eq!((pad.ketkep().get_kerdes(), pad.nezett()), (3, Some(0)));
        pad.billentyu(Key::Return);
        pad.varj_allasra(2, true, 1)?;
        assert_eq!(pad.mentett("kep-1.jpg"), masodik_szakasz);
        Ok(())
    })
}

#[path = "ketkep_folytatas_tesztek.rs"]
mod folytatas;
#[path = "ketkep_lelet_tesztek.rs"]
mod lelet;
#[path = "ketkep_maradek_tesztek.rs"]
mod maradek;
#[path = "ketkep_nagyitas_1037_tesztek.rs"]
mod nagyitas_1037;
#[path = "ketkep_nagyitas_965_tesztek.rs"]
mod nagyitas_965;
#[path = "ketkep_pont8_tesztek.rs"]
mod pont8;
