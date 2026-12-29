//! A finomhangolás előnézetének sorrendjei a néző nagyítása körül (#951). Azt, hogy melyik
//! háttérválasz mikor ér a felülethez, kapu és visszatartott eredmény kényszeríti ki.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};
use slint::ComponentHandle;

use super::{album, kulon_szalon, minta, nyit, Album, Nagyobb, VagasProba};
use super::{KICSI, KICSI_FORRAS_SZEL, NAGY, NAGY_FORRAS, TURELEM};
use crate::munkasok::{Eredmeny, Foto};
use crate::szerkeszto::Elonezet;
use crate::szerkeszto_munkas::SzerkesztoMunkas;
use crate::{EffektAllapot, FigyelmeztetoAllapot};

/// A kis és a nagy ablak közötti méret, és a hozzá dekódolt forrás.
const KOZEPES: (u32, u32) = (1600, 900);
const KOZEPES_FORRAS: (u32, u32) = (1281, 854);

/// A következőként induló előnézet-számolást megállító kapu.
struct Kapu {
    feloldas: Sender<()>,
    elert: Receiver<()>,
}

impl Kapu {
    fn allit(p: &VagasProba) -> Result<Self, String> {
        let (feloldas, feloldas_be) = mpsc::channel();
        let (elert_ki, elert) = mpsc::channel();
        p.munkas()?
            .teszt_render_kaput_beallit(feloldas_be, elert_ki);
        Ok(Self { feloldas, elert })
    }

    fn varj_elerest(&self) -> Result<(), String> {
        self.elert
            .recv_timeout(TURELEM)
            .map_err(|hiba| format!("az előnézet nem ért a kapuhoz: {hiba}"))
    }

    fn felold(&self) -> Result<(), String> {
        self.feloldas.send(()).map_err(|hiba| hiba.to_string())
    }
}

impl VagasProba {
    fn munkas(&self) -> Result<&SzerkesztoMunkas, String> {
        self.kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or_else(|| "nincs munkás".to_owned())
    }

    /// Húzás a Finomhangolás fül Kiemelések csúszkáján; a kért előnézet sorszámát adja.
    fn finom_huzas(&mut self, ertek: f32) -> u64 {
        self.app.global::<EffektAllapot>().set_ful(1);
        self.szerkeszt("finom-highlights", ertek);
        self.kezelo.szerkeszto.borrow().verzio()
    }

    fn elkeszult(&self, verzio: u64) -> bool {
        self.munkas().is_ok_and(|munkas| {
            munkas
                .render_elkeszult()
                .iter()
                .any(|kesz| kesz.verzio == verzio)
        })
    }

    /// Megvárja, hogy a `verzio` eredménye elinduljon a felület felé, de nem dolgozza fel.
    fn varj_kuldesre(&self, verzio: u64) -> Result<(), String> {
        let hatarido = Instant::now() + TURELEM;
        while !self.elkeszult(verzio) || self.munkas()?.render_fut() {
            if Instant::now() >= hatarido {
                return Err(format!("a(z) {verzio}. előnézet nem készült el"));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// Átméretez, és megvárja a nagyobb forrás kérését. A választ csak egy későbbi ütem veheti
    /// át: a figyelő az ütemben előbb olvassa a válaszokat, és csak utána indít dekódolást.
    fn atmeretez_dekodolasig(&mut self, meret: (u32, u32)) -> Result<(), String> {
        let megnyitas = self.sorszam();
        self.atmeretez(meret);
        self.varj_sokaig("a nagyobb forrás kérése", |p| p.sorszam() != megnyitas)
    }

    fn varj_atvetelre(&mut self, forras: (u32, u32)) -> Result<(), String> {
        self.varj_sokaig("a nagyobb forrás átvétele", |p| {
            p.forras() == Some(forras)
        })
    }

    fn varj_hibaablakra(&mut self) -> Result<(), String> {
        self.varj_sokaig("a hibás előnézet ablaka", |p| {
            p.app.global::<FigyelmeztetoAllapot>().get_ablak() == 2
        })
    }

    /// A háttér eredményeit a nyitási képig dolgozza fel, azt magát visszaadja.
    fn visszatartott_nyitasi_kep(&mut self) -> Result<Eredmeny, String> {
        loop {
            let eredmeny = self
                .kezelo
                .be
                .recv_timeout(TURELEM)
                .map_err(|hiba| format!("nem érkezett meg a nyitási kép: {hiba}"))?;
            if matches!(eredmeny, Eredmeny::Nagy { .. }) {
                return Ok(eredmeny);
            }
            self.kezelo.egy_eredmeny(&self.app, eredmeny);
        }
    }
}

/// A próbaalbum, és a finomhangolás előnézete eleve a megadott ablakban megnyitott képen.
fn elokeszit(
    nev: &str,
    meretek: &[(u32, u32)],
) -> Result<(Album, [Foto; 1], Vec<RgbImage>), String> {
    let album = album(nev)?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let mut elvart = Vec::new();
    for &meret in meretek {
        let (mappa, fotok) = (album.mappa.clone(), fotok.clone());
        elvart.push(kulon_szalon(move || {
            let mut p = nyit(&mappa, &fotok, meret, 0)?;
            p.finom_huzas(0.4);
            p.varj_renderre()?;
            p.nezo_kep()
        })?);
    }
    Ok((album, fotok, elvart))
}

#[test]
fn a_kis_elonezet_a_nagy_forras_atvetele_elott_erkezik() -> Result<(), String> {
    let (album, fotok, vart) = elokeszit("951-elotte", &[KICSI, NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        let kapu = Kapu::allit(&p)?;
        let verzio = p.finom_huzas(0.4);
        kapu.varj_elerest()?;
        p.atmeretez_dekodolasig(NAGY)?;
        kapu.felold()?;
        // az eredmény már úton van: a következő ütem előbb ezt dolgozza fel, utána az átvételt
        p.varj_kuldesre(verzio)?;
        p.utemez();
        assert!(
            p.nezo_kep()? == vart[0],
            "az átvétel előtt érkezett előnézet nem látszik"
        );
        p.varj_nagy_nezore(&vart[1])?;
        assert!(p.nezo_kep()? == vart[1], "az átvétel után elveszett");
        Ok(())
    })
}

#[test]
fn a_kis_elonezet_a_nagy_forras_atvetele_kozben_erkezik() -> Result<(), String> {
    // az átvétel megtörtént, de a nagy forrásból kért előnézet még nem készült el
    let (album, fotok, vart) = elokeszit("951-kozben", &[NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        let kis_kapu = Kapu::allit(&p)?;
        let verzio = p.finom_huzas(0.4);
        kis_kapu.varj_elerest()?;
        let nagy_kapu = Kapu::allit(&p)?;
        p.atmeretez(NAGY);
        p.varj_atvetelre(NAGY_FORRAS)?;
        nagy_kapu.varj_elerest()?;
        kis_kapu.felold()?;
        p.varj_sokaig("a kis előnézet elkészülése", |p| p.elkeszult(verzio))?;
        p.csendben();
        nagy_kapu.felold()?;
        p.varj_nagy_nezore(&vart[0])?;
        assert!(p.nezo_kep()? == vart[0], "nem a nagy előnézet látszik");
        Ok(())
    })
}

#[test]
fn a_kis_elonezet_a_nagy_forras_atvetele_utan_erkezik() -> Result<(), String> {
    let (album, fotok, vart) = elokeszit("951-utana", &[NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        let kapu = Kapu::allit(&p)?;
        let verzio = p.finom_huzas(0.4);
        kapu.varj_elerest()?;
        p.atmeretez(NAGY);
        p.varj_atvetelre(NAGY_FORRAS)?;
        p.varj_nagy_nezore(&vart[0])?;
        kapu.felold()?;
        p.varj_kuldesre(verzio)?;
        p.utemez();
        assert!(
            p.nezo_kep()? == vart[0],
            "a késve érkező kis előnézet felülírta a nagyot"
        );
        assert!(p.render_kesz());
        Ok(())
    })
}

#[test]
fn keson_erkezo_nyitasi_kep_utan_is_a_nagy_elonezet_latszik() -> Result<(), String> {
    let (album, fotok, vart) = elokeszit("951-keso-nyitas", &[NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = VagasProba::uj_merettel(&mappa, &fotok, KICSI.0, KICSI.1)?;
        assert!(p.kezelo.nyiss_nezot(&p.app, 0));
        let megnyitas = p.sorszam();
        let nyitasi = p.visszatartott_nyitasi_kep()?;
        p.atmeretez(NAGY);
        p.csendben();
        // forrás nélkül nem indulhat új dekódolás, különben a késő nyitási kép elveszne
        assert_eq!((p.sorszam(), p.forras()), (megnyitas, None));
        p.kezelo.egy_eredmeny(&p.app, nyitasi);
        assert!(p
            .forras()
            .is_some_and(|(szel, _)| szel <= KICSI_FORRAS_SZEL));
        // a húzás a késve érkezett kis forrásra szól, a nagy forrás csak utána jön
        let kapu = Kapu::allit(&p)?;
        let verzio = p.finom_huzas(0.4);
        kapu.varj_elerest()?;
        p.varj_atvetelre(NAGY_FORRAS)?;
        p.varj_nagy_nezore(&vart[0])?;
        kapu.felold()?;
        p.varj_kuldesre(verzio)?;
        p.utemez();
        assert!(p.nezo_kep()? == vart[0], "nem a nagy előnézet látszik");
        Ok(())
    })
}

#[test]
fn ket_egymas_utani_ujradekodolas_utan_is_a_legnagyobb_elonezet_latszik() -> Result<(), String> {
    let (album, fotok, vart) = elokeszit("951-ket-dekodolas", &[NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.finom_huzas(0.4);
        p.varj_renderre()?;
        // az első nagyobb forrás előnézete a kapuban áll, amikor a második dekódolás indul
        let kapu = Kapu::allit(&p)?;
        p.atmeretez(KOZEPES);
        p.varj_atvetelre(KOZEPES_FORRAS)?;
        kapu.varj_elerest()?;
        let elso = p.kezelo.szerkeszto.borrow().verzio();
        let elso_dekodolas = p.sorszam();
        p.atmeretez_dekodolasig(NAGY)?;
        p.varj_nagy_nezore(&vart[0])?;
        // az első dekódolás megkésett válasza és előnézete sem írhatja felül
        let keso = RgbImage::from_pixel(KOZEPES_FORRAS.0, KOZEPES_FORRAS.1, Rgb([250, 0, 0]));
        p.kezelo.meretfigyelo.bead(Nagyobb {
            id: 0,
            megnyitas_sorszam: elso_dekodolas,
            foto: fotok[0].clone(),
            eredeti: Ok(Elonezet::uj(keso, &fotok[0].ut)),
        })?;
        kapu.felold()?;
        p.varj_kuldesre(elso)?;
        p.csendben();
        assert_eq!(p.forras(), Some(NAGY_FORRAS));
        assert!(p.nezo_kep()? == vart[0], "a régebbi előnézet visszakerült");
        Ok(())
    })
}

#[test]
fn hibazo_render_a_nagy_forrasbol_utan_egy_atmeretezes_ujra_probalja() -> Result<(), String> {
    let (album, fotok, vart) = elokeszit("951-hibas-render", &[KICSI, NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.finom_huzas(0.4);
        p.varj_renderre()?;
        p.munkas()?.teszt_render_osszeomlast_ker();
        p.atmeretez(NAGY);
        p.varj_atvetelre(NAGY_FORRAS)?;
        p.varj_hibaablakra()?;
        p.csendben();
        assert!(p.nezo_kep()? == vart[0], "a kis előnézet eltűnt");
        let renderek = p.munkas()?.render_meretek().len();
        // egyetlen átméretezés, új dekódolás nélkül: ennek magának kell újra kérnie
        p.atmeretez(KOZEPES);
        p.varj_nagy_nezore(&vart[1])?;
        assert!(p.munkas()?.render_meretek().len() > renderek);
        assert!(p.nezo_kep()? == vart[1], "újrapróbálás után nincs előnézet");
        Ok(())
    })
}

#[test]
fn hibazo_ujabb_render_utan_a_regebbi_sikeres_elonezet_is_megjelenik() -> Result<(), String> {
    let (album, fotok, vart) = elokeszit("951-regebbi-siker", &[NAGY])?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.finom_huzas(0.4);
        p.varj_renderre()?;
        // a nagy forrásból kért előnézet a kapuban áll, az újabb húzásé másik szálon leáll
        let kapu = Kapu::allit(&p)?;
        p.atmeretez(NAGY);
        p.varj_atvetelre(NAGY_FORRAS)?;
        kapu.varj_elerest()?;
        p.munkas()?.teszt_render_osszeomlast_ker();
        p.finom_huzas(0.45);
        p.varj_hibaablakra()?;
        kapu.felold()?;
        p.varj_sokaig("a régebbi, sikeres nagy előnézet", |p| {
            p.nezo_kep().is_ok_and(|kep| kep == vart[0])
        })
    })
}

#[test]
fn masik_szal_meretallitasa_nem_erinti_a_nyitast() -> Result<(), String> {
    // a próbák párhuzamos felületi szálakon futnak: közös célméretnél egy másik ablak mérete a
    // kis ablak nyitásába is bejut, az átméretezés nem dekódol újra, és a várakozás lejár (#951)
    let album = album("951-masik-szal")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let vege = Arc::new(AtomicBool::new(false));
        let jel = Arc::clone(&vege);
        let masik = std::thread::spawn(move || {
            while !jel.load(Ordering::SeqCst) {
                crate::munkasok::kepterulet::beallit((3280, 2068));
            }
        });
        let forras = nyit(&mappa, &fotok, KICSI, 0).map(|p| p.forras());
        vege.store(true, Ordering::SeqCst);
        masik
            .join()
            .map_err(|_| "a másik szál pánikolt".to_owned())?;
        let forras = forras?;
        assert!(
            forras.is_some_and(|(szel, _)| szel <= KICSI_FORRAS_SZEL),
            "a kis ablak a másik szál méretére dekódolt: {forras:?}"
        );
        Ok(())
    })
}
