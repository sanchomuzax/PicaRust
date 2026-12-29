//! A néző nagyítás után a nagyobb eredeti képméretet is betölti (#676), a nyitott
//! szerkesztőeszközök állapotának megtartásával.
//!
//! Az elvárt kép mindenhol egy második, eleve nagy ablakban megnyitott nézőé. A felületi
//! platform szálanként egy lehet, ezért az a néző külön szálon fut.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgb, RgbImage};
use slint::{ComponentHandle, PhysicalSize};

use super::super::meret_figyelo::Nagyobb;
use super::{foto_iras, VagasProba};
use crate::kepernyokep::kepek_osszevetese;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::munkasok::Foto;
use crate::szerkeszto::Elonezet;
use crate::{EffektAllapot, HibasavAllapot, RetouchAllapot, VagasAllapot, VorosszemAllapot};

const KICSI: (u32, u32) = (1000, 680);
const NAGY: (u32, u32) = (1920, 1080);
/// Kis ablakban a dekódolás 1024x768-as dobozba illeszt, ennél szélesebb forrás már a nagy.
const KICSI_FORRAS_SZEL: u32 = 1024;
/// A próbakép (2400x1600) mérete a nagy ablak képterületére dekódolva.
const NAGY_FORRAS: (u32, u32) = (1551, 1034);
/// A felére vágott próbakép forrása a nagy ablakban: a fájl teljes mérete (#627).
const VAGOTT_FORRAS: (u32, u32) = (2400, 1600);
/// A tesztfordítás lassú képműveletei miatt bőkezű határidő.
const TURELEM: Duration = Duration::from_secs(60);
/// Ennyi ideig fut a felület ütemezője, amíg "semmi nem történhet".
const CSEND: Duration = Duration::from_millis(600);

impl VagasProba {
    fn atmeretez(&mut self, (szel, mag): (u32, u32)) {
        self.ablak.set_size(PhysicalSize::new(szel, mag));
        self.szel = szel;
        self.mag = mag;
    }

    fn utemez(&mut self) {
        slint::platform::update_timers_and_animations();
        self.kezelo.utem(&self.app);
    }

    fn varj_sokaig(&mut self, mit: &str, feltetel: impl Fn(&Self) -> bool) -> Result<(), String> {
        let hatarido = Instant::now() + TURELEM;
        while Instant::now() < hatarido {
            self.utemez();
            if feltetel(self) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let szerkeszto = self.kezelo.szerkeszto.borrow();
        let utolso = self
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .and_then(|munkas| munkas.utolso_elonezet.utolso());
        Err(format!(
            "időtúllépés: {mit} (forrás: {:?}, néző: {:?}, verziók: {:?}, utolsó kérés: {:?}, hibasáv: {:?})",
            self.forras(),
            self.app.get_nezo_kep().size(),
            szerkeszto.verziok(),
            utolso.map(|kert| (kert.lanc, kert.crop, kert.kepernyomeretu)),
            self.app.global::<HibasavAllapot>().get_szoveg().to_string()
        ))
    }

    fn csendben(&mut self) {
        let veg = Instant::now() + CSEND;
        while Instant::now() < veg {
            self.utemez();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A szerkesztő forrásképének mérete: ennyi részletből rajzol a néző.
    fn forras(&self) -> Option<(u32, u32)> {
        self.kezelo
            .szerkeszto
            .borrow()
            .eredeti()
            .map(|kep| kep.dimensions())
    }

    fn sorszam(&self) -> u64 {
        self.kezelo.allapot.borrow().nagy_kep_sorszam()
    }

    fn render_kesz(&self) -> bool {
        self.kezelo.szerkeszto.borrow().render_kesz()
    }

    fn varj_forrasra(&mut self, foto: &Foto) -> Result<(), String> {
        self.varj_sokaig("a kép betöltése", |p| {
            let szerkeszto = p.kezelo.szerkeszto.borrow();
            szerkeszto.foto_ut() == Some(foto.ut.as_path()) && szerkeszto.eredeti().is_some()
        })
    }

    fn varj_renderre(&mut self) -> Result<(), String> {
        self.varj_sokaig("az előnézet renderelése", Self::render_kesz)
    }

    /// Megvárja, hogy a nagy forrásból rajzolt kép kerüljön a nézőbe.
    fn varj_nagy_nezore(&mut self, vart: &RgbImage) -> Result<(), String> {
        let meret = vart.dimensions();
        self.varj_sokaig("a nagy ablakhoz illő kép", |p| {
            let nezo = p.app.get_nezo_kep().size();
            p.forras() == Some(NAGY_FORRAS) && p.render_kesz() && (nezo.width, nezo.height) == meret
        })
    }

    fn nezo_kep(&self) -> Result<RgbImage, String> {
        let kep = self
            .app
            .get_nezo_kep()
            .to_rgb8()
            .ok_or("a néző képe nem olvasható")?;
        RgbImage::from_raw(kep.width(), kep.height(), kep.as_bytes().to_vec())
            .ok_or_else(|| "a néző képének mérete nem egyezik az adatával".to_owned())
    }

    fn szerkeszt(&self, muvelet: &str, ertek: f32) {
        self.app.invoke_szerkeszto_esemeny(muvelet.into(), ertek);
    }
}

/// Színátmenetes háttér, középen fekete négyzet (a retusfolt célja) és jobbra lent piros
/// folt (a vörösszem-régió alatt).
fn minta() -> RgbImage {
    RgbImage::from_fn(2400, 1600, |x, y| {
        if (1185..1215).contains(&x) && (785..815).contains(&y) {
            Rgb([0, 0, 0])
        } else if (1680..1780).contains(&x) && (1120..1220).contains(&y) {
            Rgb([220, 20, 20])
        } else {
            Rgb([(40 + x / 12) as u8, (60 + y / 10) as u8, 120])
        }
    })
}

struct Album {
    _alap: TesztMappa,
    mappa: PathBuf,
}

fn album(nev: &str) -> Result<Album, String> {
    let alap = TesztMappa::uj(nev)?;
    let mappa = alap.0.join("album");
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    Ok(Album { _alap: alap, mappa })
}

impl Album {
    fn foto(&self, nev: &str, kep: &RgbImage) -> Result<Foto, String> {
        foto_iras(&self.mappa.join(nev), kep, ImageFormat::Jpeg)
    }

    fn szemet(&self, nev: &str) -> Result<Foto, String> {
        let ut = self.mappa.join(nev);
        std::fs::write(&ut, b"ez nem kep").map_err(|hiba| hiba.to_string())?;
        Ok(Foto {
            ut,
            meret: 10,
            mtime_ns: 1,
        })
    }
}

/// Megnyitja a `id` képet a nézőben, és megvárja a betöltését.
fn nyit(mappa: &Path, fotok: &[Foto], meret: (u32, u32), id: usize) -> Result<VagasProba, String> {
    let mut p = VagasProba::uj_merettel(mappa, fotok, meret.0, meret.1)?;
    if !p.kezelo.nyiss_nezot(&p.app, id) {
        return Err("a próbakép nem nyílt meg".to_owned());
    }
    p.varj_forrasra(&fotok[id])?;
    p.utemez();
    Ok(p)
}

fn kulon_szalon<T: Send + 'static>(
    proba: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(proba)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A nézőkép területe az ablakrajzon: `(x, y, szélesség, magasság)`.
fn nezo_terulet(app: &crate::AppWindow) -> (u32, u32, u32, u32) {
    let fizikai = app.window().size();
    let szel = app.get_nezo_kepterulet_szel().round() as u32;
    let mag = app.get_nezo_kepterulet_mag().round() as u32;
    (
        fizikai.width - szel - 14,
        fizikai.height - mag - 135,
        szel,
        mag,
    )
}

#[test]
fn kis_ablakbol_nagyitva_olyan_mint_az_eleve_nagy_ablakban_megnyitott() -> Result<(), String> {
    let album = album("676-alap")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let (mappa, nagy_fotok) = (album.mappa.clone(), fotok.clone());
    let (nagy_kep, nagy_rajz) = kulon_szalon(move || {
        let mut p = nyit(&mappa, &nagy_fotok, NAGY, 0)?;
        Ok((p.nezo_kep()?, p.rajzol()))
    })?;
    assert_eq!(nagy_kep.dimensions(), NAGY_FORRAS);

    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        assert!(p.nezo_kep()?.width() <= KICSI_FORRAS_SZEL);
        p.atmeretez(NAGY);
        p.varj_nagy_nezore(&nagy_kep)?;
        assert!(p.nezo_kep()? == nagy_kep, "a nagyított néző képe eltér");

        let rajz = p.rajzol();
        let (x, y, szel, mag) = nezo_terulet(&p.app);
        let kapott = image::imageops::crop_imm(&rajz, x, y, szel, mag).to_image();
        let vart = image::imageops::crop_imm(&nagy_rajz, x, y, szel, mag).to_image();
        let elteres = kepek_osszevetese(&kapott, &vart, 64)?;
        let sor = format!(
            "FELULETHUSEG: nezo-atmeretezes terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::Write::write_all(&mut std::io::stdout(), format!("{sor}\n").as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(elteres.eltero_pixel, 0, "{sor}");
        Ok(())
    })
}

#[test]
fn nyitott_vagasnal_a_vagatlan_kep_marad_a_keret_alatt_es_a_vagas_a_helyere_kerul(
) -> Result<(), String> {
    let album = album("676-vagas")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let ini = album.mappa.join(".picasa.ini");
    std::fs::write(
        &ini,
        b"[kep.jpg]\r\nfilters=crop64=1,40004000c000c000;\r\ncrop=rect64(40004000c000c000)\r\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let (mappa, nagy_fotok) = (album.mappa.clone(), fotok.clone());
    let vagatlan = kulon_szalon(move || {
        let mut p = nyit(&mappa, &nagy_fotok, NAGY, 0)?;
        p.szerkeszt("crop-enter", 0.0);
        p.varj_renderre()?;
        p.nezo_kep()
    })?;
    assert_eq!(
        vagatlan.dimensions(),
        VAGOTT_FORRAS,
        "nyitott Vágásnál a teljes kép látszik"
    );

    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.szerkeszt("crop-enter", 0.0);
        p.varj_renderre()?;
        let vagas = p.app.global::<VagasAllapot>();
        vagas.set_sel_bal(0.1);
        vagas.set_sel_felso(0.2);
        vagas.set_sel_szel(0.5);
        vagas.set_sel_mag(0.6);
        vagas.set_sel_van(true);

        p.atmeretez(NAGY);
        p.varj_sokaig("a vágott kép nagy forrása", |p| {
            let nezo = p.app.get_nezo_kep().size();
            p.forras() == Some(VAGOTT_FORRAS)
                && p.render_kesz()
                && (nezo.width, nezo.height) == VAGOTT_FORRAS
        })?;
        assert!(
            p.nezo_kep()? == vagatlan,
            "a keret alatt nem a vágatlan kép van"
        );
        let vagas = p.app.global::<VagasAllapot>();
        assert_eq!(
            (
                vagas.get_sel_bal(),
                vagas.get_sel_felso(),
                vagas.get_sel_szel(),
                vagas.get_sel_mag()
            ),
            (0.1, 0.2, 0.5, 0.6),
            "a kijelölés elmozdult"
        );

        // a panel "Alkalmaz" gombja
        p.kattint(88.0, 413.0);
        p.varj_sokaig("a vágás mentése", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && std::fs::read_to_string(&ini)
                    .is_ok_and(|s| !s.contains("crop=rect64(40004000c000c000)"))
        })?;
        let szoveg = std::fs::read_to_string(&ini).map_err(|hiba| hiba.to_string())?;
        let hex = szoveg
            .split("crop=rect64(")
            .nth(1)
            .and_then(|maradek| maradek.split(')').next())
            .ok_or("az ini-ből hiányzik a crop kulcs")?;
        let keret = crate::szerkeszto_vagas::rect64_dekodol(hex)
            .ok_or("a mentett vágás nem dekódolható")?;
        for (kapott, vart) in [
            (keret.bal, 0.1),
            (keret.felso, 0.2),
            (keret.jobb, 0.6),
            (keret.also, 0.8),
        ] {
            assert!((kapott - vart).abs() < 0.001, "{kapott} != {vart}: {hex}");
        }
        Ok(())
    })
}

/// A képterület mérete a nézőben, és ebben a kép illesztett mérete.
fn kitoltott(p: &VagasProba, kep: (u32, u32)) -> (u32, u32) {
    let terulet = crate::nezo_kijelzo::fizikai_doboz(
        p.app.get_nezo_kepterulet_szel(),
        p.app.get_nezo_kepterulet_mag(),
        1.0,
    );
    crate::nezo_kijelzo::illesztett(kep, terulet)
}

#[test]
fn vagott_kep_nyitaskor_kitolti_a_kepteruletet() -> Result<(), String> {
    let album = album("627-vagott")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    std::fs::write(
        album.mappa.join(".picasa.ini"),
        b"[kep.jpg]\r\nfilters=crop64=1,40004000c000c000;\r\ncrop=rect64(40004000c000c000)\r\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let p = nyit(&mappa, &fotok, KICSI, 0)?;
        let kep = p.nezo_kep()?.dimensions();
        let kell = kitoltott(&p, kep);
        assert!(
            kep.0 >= kell.0 && kep.1 >= kell.1,
            "a vágott képet nagyítani kellene: {kep:?} < {kell:?}"
        );

        // a húzás közbeni, képernyőméretű előnézet is a vágás arányában nagyobb képből készül
        let (lanc, crop, verzio, eredeti) = {
            let szerkeszto = p.kezelo.szerkeszto.borrow();
            (
                szerkeszto.lanc().to_owned(),
                szerkeszto.crop().map(str::to_owned),
                szerkeszto.verzio(),
                szerkeszto.elonezet().ok_or("nincs forráskép")?,
            )
        };
        let munkas = p.kezelo.szerkeszto_munkas.as_ref().ok_or("nincs munkás")?;
        munkas.render_kepernyomerettel(0, verzio, eredeti, lanc, crop, (692, 456));
        assert_eq!(munkas.render_meretek().last(), Some(&(1368, 912)));
        Ok(())
    })
}

#[test]
fn elfogadott_vagas_utan_nagyobb_forras_toltodik_be() -> Result<(), String> {
    let album = album("627-elfogadott")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, NAGY, 0)?;
        p.varj_sokaig("a vágatlan kép forrása", |p| {
            p.forras() == Some(NAGY_FORRAS)
        })?;
        p.szerkeszt("crop-enter", 0.0);
        p.varj_renderre()?;
        let vagas = p.app.global::<VagasAllapot>();
        vagas.set_sel_bal(0.25);
        vagas.set_sel_felso(0.25);
        vagas.set_sel_szel(0.5);
        vagas.set_sel_mag(0.5);
        vagas.set_sel_van(true);
        // a panel "Alkalmaz" gombja
        p.kattint(88.0, 413.0);
        p.varj_sokaig("a vágás nagyobb forrása", |p| {
            let nezo = p.app.get_nezo_kep().size();
            p.forras() == Some(VAGOTT_FORRAS)
                && p.render_kesz()
                && nezo.width.abs_diff(1200) <= 1
                && nezo.height.abs_diff(800) <= 1
        })
    })
}

type Elonezetet = fn(&mut VagasProba) -> Result<(), String>;

fn retusfolt(p: &mut VagasProba) -> Result<(), String> {
    p.szerkeszt("retouch", 0.0);
    let retus = p.app.global::<RetouchAllapot>();
    retus.invoke_kattintas(0.5, 0.5);
    retus.invoke_kattintas(0.25, 0.5);
    p.varj_renderre()
}

fn kiegyenesites(p: &mut VagasProba) -> Result<(), String> {
    p.szerkeszt("tilt-enter", 0.0);
    p.szerkeszt("tilt-preview", 0.5);
    p.varj_renderre()
}

fn deritofeny(p: &mut VagasProba) -> Result<(), String> {
    p.szerkeszt("fill-preview", 0.7);
    p.varj_renderre()
}

fn finomhangolas(p: &mut VagasProba) -> Result<(), String> {
    p.szerkeszt("finom-highlights", 0.4);
    p.varj_renderre()
}

fn vorosszem(p: &mut VagasProba) -> Result<(), String> {
    p.szerkeszt("redeye-enter", 0.0);
    p.varj_sokaig("a vörösszem-keresés", |p| {
        p.app.global::<VorosszemAllapot>().get_talalt() >= 0 && p.render_kesz()
    })?;
    p.app
        .global::<VorosszemAllapot>()
        .invoke_huzas_vege(0.69, 0.69, 0.07, 0.09);
    p.varj_renderre()
}

#[test]
fn az_el_nem_fogadott_elonezet_atmeretezes_utan_is_a_kepen_marad() -> Result<(), String> {
    let album = album("676-elonezet")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let elonezetek: [(&str, Elonezetet); 5] = [
        ("retusfolt", retusfolt),
        ("kiegyenesítés", kiegyenesites),
        ("derítőfény", deritofeny),
        ("finomhangolás", finomhangolas),
        ("vörösszem", vorosszem),
    ];
    for (nev, muvelet) in elonezetek {
        let (mappa, nagy_fotok) = (album.mappa.clone(), fotok.clone());
        let (sima, vart) = kulon_szalon(move || {
            let mut p = nyit(&mappa, &nagy_fotok, NAGY, 0)?;
            let sima = p.nezo_kep()?;
            muvelet(&mut p)?;
            Ok((sima, p.nezo_kep()?))
        })
        .map_err(|hiba| format!("{nev}, nagy ablak: {hiba}"))?;
        assert!(sima != vart, "{nev}: az előnézet nem látszik a képen");

        let (mappa, kis_fotok) = (album.mappa.clone(), fotok.clone());
        kulon_szalon(move || {
            let mut p = nyit(&mappa, &kis_fotok, KICSI, 0)?;
            muvelet(&mut p)?;
            p.atmeretez(NAGY);
            p.varj_nagy_nezore(&vart)?;
            assert!(p.nezo_kep()? == vart, "átméretezés után eltűnt az előnézet");
            Ok(())
        })
        .map_err(|hiba| format!("{nev}, átméretezés: {hiba}"))?;
    }
    Ok(())
}

#[test]
fn finomhangolas_elonezete_ujradekodolas_nelkuli_nagyitas_utan_is_megjelenik() -> Result<(), String>
{
    // kis kép: ablak nagyításkor nem kell újradekódolás, az előnézet mégis
    // újra készül, nem ragad be a régi rajz (#951)
    let album = album("951-finom")?;
    let kicsi = RgbImage::from_fn(800, 600, |x, y| {
        Rgb([(40 + x / 6) as u8, (60 + y / 5) as u8, 120])
    });
    let fotok = [album.foto("kep.jpg", &kicsi)?];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.app.global::<EffektAllapot>().set_ful(1);
        let sima = p.nezo_kep()?;
        finomhangolas(&mut p)?;
        let elonezet = p.nezo_kep()?;
        assert!(sima != elonezet, "az előnézet nem látszik a képen");
        let renderek = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs munkás")?
            .render_meretek()
            .len();
        p.atmeretez(NAGY);
        p.varj_sokaig("az előnézet újrarajzolása nagyítás után", |p| {
            p.kezelo
                .szerkeszto_munkas
                .as_ref()
                .is_some_and(|munkas| munkas.render_meretek().len() > renderek)
                && p.render_kesz()
        })?;
        assert!(
            p.nezo_kep()? == elonezet,
            "nagyítás után eltűnt az előnézet"
        );
        // két egymás utáni átméretezés: a piszkozat mindkét esetben megmarad
        p.atmeretez(KICSI);
        p.csendben();
        let renderek = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs munkás")?
            .render_meretek()
            .len();
        p.atmeretez(NAGY);
        p.varj_sokaig("az előnézet második újrarajzolása", |p| {
            p.kezelo
                .szerkeszto_munkas
                .as_ref()
                .is_some_and(|munkas| munkas.render_meretek().len() > renderek)
                && p.render_kesz()
        })?;
        assert!(p.nezo_kep()? == elonezet, "második nagyítás után eltűnt");
        // mentett láncnál nincs fölösleges újra renderelés átméretezéskor
        p.szerkeszt("finom-veglegesit", 0.0);
        p.varj_renderre()?;
        p.csendben();
        let renderek = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs munkás")?
            .render_meretek()
            .len();
        p.atmeretez(KICSI);
        p.csendben();
        assert_eq!(
            p.kezelo
                .szerkeszto_munkas
                .as_ref()
                .ok_or("nincs munkás")?
                .render_meretek()
                .len(),
            renderek,
            "mentett láncot is újra renderelt átméretezéskor"
        );
        Ok(())
    })
}

fn nagy_finom_kep(album: &Album, fotok: &[Foto]) -> Result<RgbImage, String> {
    let (mappa, fotok) = (album.mappa.clone(), fotok.to_vec());
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, NAGY, 0)?;
        p.app.global::<EffektAllapot>().set_ful(1);
        finomhangolas(&mut p)?;
        p.nezo_kep()
    })
}

#[test]
fn finomhangolas_piszkozata_a_nagy_forras_erkezese_kozben_sem_ragad_be() -> Result<(), String> {
    // kapuzott sorrend: a kis előnézet renderje még fut, amikor az
    // ablak nagyítás nagyobb forrás dekódolását indítja (#951)
    let album = album("951-kapu")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let (mappa, nagy_fotok) = (album.mappa.clone(), fotok.clone());
    let vart = kulon_szalon(move || {
        let mut p = nyit(&mappa, &nagy_fotok, NAGY, 0)?;
        p.app.global::<EffektAllapot>().set_ful(1);
        finomhangolas(&mut p)?;
        p.nezo_kep()
    })?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.app.global::<EffektAllapot>().set_ful(1);
        let (feloldas_ki, feloldas_be) = std::sync::mpsc::channel();
        let (elert_ki, elert_be) = std::sync::mpsc::channel();
        p.kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs munkás")?
            .teszt_render_kaput_beallit(feloldas_be, elert_ki);
        p.szerkeszt("finom-highlights", 0.4);
        elert_be
            .recv_timeout(TURELEM)
            .map_err(|hiba| format!("a kis előnézet nem ért a kapuhoz: {hiba}"))?;
        let megnyitas = p.sorszam();
        p.atmeretez(NAGY);
        p.varj_sokaig("a nagyobb forrás dekódolása elindul", |p| {
            p.sorszam() != megnyitas
        })?;
        // a kis előnézet eredménye a nagy forrás kérése után érkezik meg
        let _ = feloldas_ki.send(());
        p.varj_nagy_nezore(&vart)?;
        assert!(
            p.nezo_kep()? == vart,
            "a nagy forrás után nem a finomhangolás előnézete látszik"
        );
        Ok(())
    })
}

#[test]
fn lapozas_az_ujradekodolas_kozben_az_uj_kepet_hagyja_a_nezoben() -> Result<(), String> {
    let album = album("676-lapozas")?;
    let negyzetes = RgbImage::from_pixel(2000, 2000, Rgb([40, 150, 60]));
    let fotok = [
        album.foto("a.jpg", &minta())?,
        album.foto("b.jpg", &negyzetes)?,
    ];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        let megnyitas = p.sorszam();
        p.atmeretez(NAGY);
        p.varj_sokaig("az újradekódolás elindul", |p| p.sorszam() != megnyitas)?;
        let ujradekodolas = p.sorszam();
        p.app.invoke_nezo_lapozas(1);
        p.varj_forrasra(&fotok[1])?;
        // a második kép először a kis ablakhoz előkészített méretben is megérkezhet
        p.varj_sokaig("a második kép nagy forrása", |p| {
            p.forras() == Some((1034, 1034)) && p.render_kesz()
        })?;
        let masodik = p.nezo_kep()?;
        assert_eq!(masodik.dimensions(), (1034, 1034));

        // az előző kép késve érkező eredménye sem írhatja felül
        let keso = Elonezet::uj(
            RgbImage::from_pixel(1551, 1034, Rgb([250, 0, 0])),
            &fotok[0].ut,
        );
        p.kezelo.meretfigyelo.bead(Nagyobb {
            id: 0,
            megnyitas_sorszam: ujradekodolas,
            foto: fotok[0].clone(),
            eredeti: Ok(keso),
        })?;
        p.csendben();
        assert!(p.nezo_kep()? == masodik, "az előző kép visszakerült");
        assert_eq!(
            p.kezelo.szerkeszto.borrow().foto_ut(),
            Some(fotok[1].ut.as_path())
        );
        assert_eq!(p.forras(), Some((1034, 1034)));
        Ok(())
    })
}

#[test]
fn betoltes_kozbeni_atmeretezes_utan_is_a_nagy_kep_latszik() -> Result<(), String> {
    // késői nyitási kép: a kis előnézet a nagy forrás átvétele után is megmarad (#951)
    let album = album("676-betoltes")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let vart = nagy_finom_kep(&album, &fotok)?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = VagasProba::uj_merettel(&mappa, &fotok, KICSI.0, KICSI.1)?;
        assert!(p.kezelo.nyiss_nezot(&p.app, 0));
        // még mielőtt a felület egyetlen ütemet is futtatna
        p.atmeretez(NAGY);
        p.varj_forrasra(&fotok[0])?;
        p.app.global::<EffektAllapot>().set_ful(1);
        let (feloldas_ki, feloldas_be) = std::sync::mpsc::channel();
        let (elert_ki, elert_be) = std::sync::mpsc::channel();
        let munkas = p.kezelo.szerkeszto_munkas.as_ref().ok_or("nincs munkás")?;
        munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
        p.szerkeszt("finom-highlights", 0.4);
        elert_be
            .recv_timeout(TURELEM)
            .map_err(|hiba| format!("a kis előnézet nem ért a kapuhoz: {hiba}"))?;
        let megnyitas = p.sorszam();
        p.varj_sokaig("a nagyobb forrás dekódolása", |p| {
            p.sorszam() != megnyitas || p.forras() == Some(NAGY_FORRAS)
        })?;
        let _ = feloldas_ki.send(());
        p.varj_nagy_nezore(&vart)?;
        assert!(
            p.nezo_kep()? == vart,
            "késői nyitás után eltűnt az előnézet"
        );
        p.szerkeszt("finom-highlights", 0.5);
        p.varj_renderre()?;
        assert!(p.nezo_kep()?.dimensions() == NAGY_FORRAS && p.nezo_kep()? != vart);
        Ok(())
    })
}

#[test]
fn sikertelen_ujradekodolas_utan_a_kovetkezo_atmeretezes_ujra_probalja() -> Result<(), String> {
    let album = album("676-hiba")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        let felretett = fotok[0].ut.with_extension("felre");
        std::fs::rename(&fotok[0].ut, &felretett).map_err(|hiba| hiba.to_string())?;
        let megnyitas = p.sorszam();
        p.atmeretez(NAGY);
        p.varj_sokaig("az újradekódolás elindul", |p| p.sorszam() != megnyitas)?;
        p.csendben();
        assert!(p
            .forras()
            .is_some_and(|(szel, _)| szel <= KICSI_FORRAS_SZEL));

        std::fs::rename(&felretett, &fotok[0].ut).map_err(|hiba| hiba.to_string())?;
        // a sikertelen kérésnél kisebb ablak: csak a visszaállított kért méret miatt próbálja újra
        p.atmeretez((NAGY.0 - 10, NAGY.1 - 10));
        p.varj_sokaig("az újrapróbálás", |p| {
            p.forras().is_some_and(|(szel, _)| szel > KICSI_FORRAS_SZEL)
        })
    })
}

#[test]
fn mappavaltozas_utani_eltolt_sorszammal_is_atveszi_a_nagyobb_forrast() -> Result<(), String> {
    let album = album("676-eltolas")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        let nagyobb = Elonezet::uj(
            RgbImage::from_pixel(NAGY_FORRAS.0, NAGY_FORRAS.1, Rgb([10, 20, 30])),
            &fotok[0].ut,
        );
        // a néző a 0. helyen áll, az eredmény még a régi, 1. sorszámmal érkezik
        p.kezelo.meretfigyelo.bead(Nagyobb {
            id: 1,
            megnyitas_sorszam: p.sorszam(),
            foto: fotok[0].clone(),
            eredeti: Ok(nagyobb),
        })?;
        p.varj_sokaig("a nagyobb forrás átvétele", |p| {
            p.forras() == Some(NAGY_FORRAS)
                && p.render_kesz()
                && p.app.get_nezo_kep().size().width == NAGY_FORRAS.0
        })
    })
}

#[test]
fn videonal_es_olvashatatlan_fajlnal_az_atmeretezes_nem_indit_uj_betoltest() -> Result<(), String> {
    let album = album("676-olvashatatlan")?;
    let fotok = [album.szemet("rossz.jpg")?, album.szemet("film.mp4")?];
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = VagasProba::uj_merettel(&mappa, &fotok, KICSI.0, KICSI.1)?;
        for (id, foto) in fotok.iter().enumerate() {
            p.atmeretez(KICSI);
            assert!(p.kezelo.nyiss_nezot(&p.app, id));
            p.kezelo.varj_nagy_kepre(&p.app, TURELEM)?;
            p.utemez();
            let megnyitas = p.sorszam();
            p.atmeretez(NAGY);
            p.csendben();
            assert_eq!(p.sorszam(), megnyitas, "{}", foto.ut.display());
        }
        Ok(())
    })
}

#[test]
fn nagy_forrasbol_hibazo_render_utan_az_atmeretezes_ujra_probalja() -> Result<(), String> {
    // hibás render a nagy forrásból: a kis előnézet marad, az átméretezés újra próbálja (#951)
    let album = album("951-hibas-render")?;
    let fotok = [album.foto("kep.jpg", &minta())?];
    let vart = nagy_finom_kep(&album, &fotok)?;
    let mappa = album.mappa.clone();
    kulon_szalon(move || {
        let mut p = nyit(&mappa, &fotok, KICSI, 0)?;
        p.app.global::<EffektAllapot>().set_ful(1);
        finomhangolas(&mut p)?;
        let kis_elonezet = p.nezo_kep()?;
        let munkas = p.kezelo.szerkeszto_munkas.as_ref().ok_or("nincs munkás")?;
        munkas.teszt_render_osszeomlast_ker();
        p.atmeretez(NAGY);
        p.varj_sokaig("a hibás render ablaka", |p| {
            p.forras() == Some(NAGY_FORRAS)
                && p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak() == 2
        })?;
        assert_eq!(p.nezo_kep()?, kis_elonezet, "a kis előnézet eltűnt");
        assert!(p.render_kesz(), "a hibás render függőben maradt");
        p.atmeretez(KICSI);
        p.csendben();
        p.atmeretez(NAGY);
        p.varj_nagy_nezore(&vart)?;
        assert!(p.nezo_kep()? == vart, "újrapróbálás után nincs előnézet");
        Ok(())
    })
}
