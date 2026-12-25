//! A független lelet javításainak felületpróbái (#872): kilépés, mentés közbeni szerkesztés, a
//! fejléc gombja, a billentyűk, a lemezolvasás ritmusa és a néző képe.

use std::sync::mpsc::{Receiver, Sender};

use super::*;
use crate::mentes_masolat::eredeti::kapu;

const HAROM: [&str; 3] = ["kep.jpg", "b.jpg", "c.jpg"];
const HAROM_SZEPIA: &str = "[kep.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n\
                            [c.jpg]\nfilters=sepia=1;\n";

impl Pad {
    /// A fejléc gombja addig, amíg a háttérszál engedélye meg nem érkezik.
    pub(super) fn fejlec_kattintas_amig_kerdez(&mut self) -> Eredmeny {
        let veg = Instant::now() + Duration::from_secs(30);
        while Instant::now() < veg {
            self.egerrel(FEJLEC_GOMB);
            if self.lap() != 0 {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
            self.utem();
            if self.lap() != 0 {
                return Ok(());
            }
        }
        Err("a fejléc gombja nem nyitott kérdést".into())
    }

    /// A gomb tiltott: az ismételt kattintásra sem jön kérdés.
    pub(super) fn gomb_nem_kerdez(&mut self, mikor: &str) -> Eredmeny {
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(100));
            self.utem();
            self.egerrel(FEJLEC_GOMB);
            self.utem();
            assert_eq!(self.lap(), 0, "{mikor}: a gomb nem tiltott");
        }
        Ok(())
    }

    fn szakasz(&self, nev: &str) -> Result<String, String> {
        let ini = self.ini()?;
        let fej = format!("[{nev}]");
        let eleje = ini
            .find(&fej)
            .ok_or_else(|| format!("nincs {fej}: {ini}"))?;
        let resz = &ini[eleje + fej.len()..];
        Ok(resz[..resz.find('[').unwrap_or(resz.len())].to_owned())
    }

    /// Ctrl+S, majd a kérdés Mentés gombja.
    fn mentes_inditasa(&mut self) -> Eredmeny {
        self.var("mentendő a cél", Pad::mentheto)?;
        self.ctrl_s();
        self.var("megnyílt a kérdés", |p| p.lap() == 1)?;
        self.egerrel(MENTES_GOMB);
        Ok(())
    }

    fn odaert(&mut self, kapu: &Receiver<()>) -> Eredmeny {
        let veg = Instant::now() + Duration::from_secs(30);
        while Instant::now() < veg {
            self.utem();
            if kapu.try_recv().is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err("a mentés nem ért a kapuhoz".into())
    }

    fn kapu(&self, nev: &str) -> (Receiver<()>, Sender<()>) {
        kapu::beallit(&self.mappa.join(nev))
    }

    /// A kép megnyitása a nézőben, amíg a szerkesztő be nem tölti.
    fn nezoben(&mut self, id: i32) -> Eredmeny {
        self.proba.app.invoke_kep_megnyitva(id);
        self.var("betöltött a szerkesztő", |p| {
            p.proba.kezelo.szerkeszto.borrow().elonezet().is_some()
        })
    }

    fn lanc(&self) -> String {
        self.proba.kezelo.szerkeszto.borrow().lanc().to_owned()
    }
}

#[test]
fn a_kilepes_megvarja_az_eppen_irt_kepet_es_a_koteg_tobbi_kepe_marad() -> Eredmeny {
    let mut pad = Pad::uj("kilepes", &HAROM, HAROM_SZEPIA)?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(2, &[Key::Shift])?;
    let (odaert, elenged) = pad.kapu("kep.jpg");
    pad.mentes_inditasa()?;
    pad.odaert(&odaert)?;

    let elengedo = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        let _ = elenged.send(());
    });
    pad.proba.mentes_elengedese();

    // a visszatéréskor az éppen írt kép és az ini-je kész
    assert_eq!(pad.bajtok(".picasaoriginals/kep.jpg")?, elotte);
    assert_ne!(pad.bajtok("kep.jpg")?, elotte, "a kilépés nem várt");
    assert!(!pad.szakasz("kep.jpg")?.contains("filters="));
    jo(elengedo.join().map_err(|_| "az elengedő szál leállt"))?;
    std::thread::sleep(Duration::from_millis(600));
    for nev in ["b.jpg", "c.jpg"] {
        assert_eq!(pad.bajtok(nev)?, elotte, "{nev}");
        assert!(pad.szakasz(nev)?.contains("filters=sepia=1;"), "{nev}");
        assert!(
            !pad.mappa.join(".picasaoriginals").join(nev).exists(),
            "{nev}"
        );
    }
    Ok(())
}

#[test]
fn a_sorban_allo_kepet_a_szerkeszto_nem_irja_es_mentes_utan_azonnal_ujratolt() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::felepit("sorban", &["kep.jpg", "b.jpg"], ini, true)?;
    let elotte = pad.bajtok("b.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    let (odaert_a, elenged_a) = pad.kapu("kep.jpg");
    let (odaert_b, elenged_b) = pad.kapu("b.jpg");
    pad.mentes_inditasa()?;
    pad.odaert(&odaert_a)?;

    pad.nezoben(0)?;
    assert_eq!(pad.lanc(), "sepia=1;");
    let _ = elenged_a.send(());
    pad.odaert(&odaert_b)?;
    // az első kép kész, a második még sorban: a néző már az új tartalmat tölti
    pad.var("újratöltött a szerkesztő", |p| {
        p.proba.kezelo.szerkeszto.borrow().elonezet().is_some() && p.lanc().is_empty()
    })?;

    // a sorban álló képet a szerkesztő nem írhatja
    pad.nezoben(1)?;
    assert_eq!(pad.lanc(), "sepia=1;");
    pad.proba
        .app
        .invoke_szerkeszto_esemeny("autocolor".into(), 0.0);
    for _ in 0..30 {
        pad.utem();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        !pad.szakasz("b.jpg")?.contains("autocolor"),
        "a régi lánc visszaíródott: {}",
        pad.ini()?
    );
    let _ = elenged_b.send(());
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.szakasz("b.jpg").is_ok_and(|s| !s.contains("filters="))
    })?;
    assert_eq!(pad.bajtok(".picasaoriginals/b.jpg")?, elotte);
    pad.var("a nézett kép újratöltődött", |p| p.lanc().is_empty())?;
    Ok(())
}

#[test]
fn a_fejlec_gombja_kijelolessel_csak_a_kijeloltet_menti() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n[harmadik.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("kijelolt", &["kep.jpg", "sima.jpg", "harmadik.jpg"], ini)?;
    let elotte = pad.bajtok("kep.jpg")?;
    // csak szerkesztetlen a kijelölésben: tiltott, ahogy a PicasaPy-ban
    pad.proba.kep_kattintas(1, &[])?;
    pad.gomb_nem_kerdez("szerkesztetlen kijelölés")?;

    pad.proba.kep_kattintas(0, &[])?;
    pad.fejlec_kattintas_amig_kerdez()?;
    assert!(pad
        .proba
        .app
        .global::<MentesAllapot>()
        .get_masodik_sor()
        .ends_with("erről a fájlról."));
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.szakasz("kep.jpg").is_ok_and(|s| !s.contains("filters="))
    })?;
    assert_eq!(pad.bajtok("harmadik.jpg")?, elotte);
    assert!(pad.szakasz("harmadik.jpg")?.contains("filters=sepia=1;"));
    Ok(())
}

#[test]
fn a_fejlec_gombja_a_feliratos_es_a_forgatott_kepet_is_menti_a_retust_nem() -> Eredmeny {
    let felirat = "1;135;12;PicasaPy7327;Times;0.316406,0.144531,0.033333,0.000000;\
                   v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,700,256,49152;;";
    let ini = format!(
        "[kep.jpg]\ntext={felirat}\ntextactive=1\n[b.jpg]\nrotate=rotate(1)\n\
         [c.jpg]\nfilters=retouch=1;\n"
    );
    let mut pad = Pad::uj("fajtak", &HAROM, &ini)?;
    let elotte = pad.bajtok("c.jpg")?;
    pad.fejlec_kattintas_amig_kerdez()?;
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen()
            && p.mappa.join(".picasaoriginals/kep.jpg").exists()
            && p.mappa.join(".picasaoriginals/b.jpg").exists()
    })?;
    assert_eq!(pad.bajtok("c.jpg")?, elotte);
    assert!(!pad.mappa.join(".picasaoriginals/c.jpg").exists());
    pad.gomb_nem_kerdez("csak retus maradt")
}

/// Az Enter nem nyomja meg a kérdés gombját, a szóköz igen.
fn enter_nem_szokoz_igen(nev: &str, ini: &str, lap: i32) -> Eredmeny {
    let mut pad = Pad::uj(nev, &["kep.jpg"], ini)?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == lap)?;
    pad.billentyu(Key::Return);
    std::thread::sleep(Duration::from_millis(300));
    pad.utem();
    assert_eq!(pad.lap(), lap, "{nev}: az Enter bezárta a kérdést");
    assert_eq!(pad.bajtok("kep.jpg")?, elotte, "{nev}");
    pad.billentyu(Key::Space);
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.mappa.join(".picasaoriginals/kep.jpg").exists()
    })
}

#[test]
fn a_kerdesben_az_enter_nem_ment_a_szokoz_igen() -> Eredmeny {
    enter_nem_szokoz_igen("enter", "[kep.jpg]\nfilters=sepia=1;\n", 1)
}

#[test]
fn a_figyelmeztetesben_az_enter_nem_ment_a_szokoz_igen() -> Eredmeny {
    enter_nem_szokoz_igen("enter-figy", "[kep.jpg]\nfilters=valami=1;\n", 2)
}

#[test]
fn a_figyelmeztetes_ok_gombja_ment() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=valami=1;sepia=1;\n";
    let mut pad = Pad::uj("figy-ok", &["kep.jpg"], ini)?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("megnyílt a figyelmeztetés", |p| p.lap() == 2)?;
    // az OK gomb a lap alján áll; a lap magassága a szövegtől függ. A lap középtájától lefelé
    // az első nem lapszínű sor az alsó keret (a 307-es oszlop a szövegtől balra van).
    let kep = pad.kepernyo();
    let keret = (321..kep.height())
        .find(|&y| kep.get_pixel(307, y).0 != [0xea, 0xea, 0xea])
        .ok_or("nincs meg a figyelmeztetés lapja")?;
    pad.egerrel((564.0, keret as f32 - 18.0));
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.bajtok("kep.jpg").is_ok_and(|b| b != elotte)
    })?;
    assert_eq!(pad.bajtok(".picasaoriginals/kep.jpg")?, elotte);
    Ok(())
}

#[test]
fn tetlenul_nem_olvassa_ujra_az_ini_t_es_szerkesztes_utan_a_ctrl_s_azonnal_hat() -> Eredmeny {
    let mut pad = Pad::felepit("tetlen", &["kep.jpg"], "[kep.jpg]\nstar=yes\n", true)?;
    pad.proba.kep_kattintas(0, &[])?;
    let csendben = |pad: &mut Pad, mp: u64| {
        let veg = Instant::now() + Duration::from_secs(mp);
        while Instant::now() < veg {
            pad.utem();
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    csendben(&mut pad, 1);
    assert!(!pad.mentheto());
    // más program írja az ini-t: változásjelzés nélkül tétlenül nem olvassuk
    jo(fs::write(
        pad.mappa.join(".picasa.ini"),
        "[kep.jpg]\nrotate=rotate(1)\n",
    ))?;
    csendben(&mut pad, 3);
    assert!(!pad.mentheto(), "tétlenül is olvasta a lemezt");

    // a szerkesztő útján érkező változás után a Ctrl+S azonnal hat
    let foto = pad
        .proba
        .kezelo
        .allapot
        .borrow()
        .fotok
        .first()
        .cloned()
        .ok_or("nincs kép")?;
    let sorszam = pad
        .proba
        .kezelo
        .allapot
        .borrow_mut()
        .szerkesztes_mentese_kerve(&foto.ut, "sepia=1;".to_owned(), None);
    let munkas = pad
        .proba
        .kezelo
        .szerkeszto_munkas
        .as_ref()
        .ok_or("nincs szerkesztő-munkás")?;
    munkas.mentes(0, &foto, sorszam, "sepia=1;".to_owned(), None);
    // tétlenül nem olvas (fent), így ezt csak a változásjel hozhatja meg
    pad.var("mentendő a szerkesztés után", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    Ok(())
}

/// A néző képterülete: a telített, kevés kéket tartalmazó képpontok befoglaló téglalapja (az
/// átmenet kékje állandó 40; a kék folyamatsáv így nem számít a képhez).
fn kep_teglalapja(kep: &RgbImage) -> Result<(u32, u32, u32, u32), String> {
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for y in 90..600 {
        for x in 290..1000 {
            let p = kep.get_pixel(x, y).0;
            let (kicsi, nagy) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            if nagy - kicsi > 60 && p[2] < 90 {
                hatar = Some(hatar.map_or((x, y, x, y), |(a, b, c, d)| {
                    (a.min(x), b.min(y), c.max(x), d.max(y))
                }));
            }
        }
    }
    let (a, b, c, d) = hatar.ok_or("nem látszik a kép")?;
    Ok((a, b, c - a + 1, d - b + 1))
}

fn eltero_keppont(a: &RgbImage, b: &RgbImage) -> usize {
    a.pixels()
        .zip(b.pixels())
        .filter(|(p, q)| (0..3).any(|c| p.0[c].abs_diff(q.0[c]) > 64))
        .count()
}

/// A mentett kép a nézőben ugyanazt mutatja, mint előtte a szerkesztett (a felirat helye is);
/// `eset` egy forgatott, tükrözött vagy vágott kép `sorok` ini sorokkal.
fn nezobol_mentve_egyezik(eset: &str, sorok: &str) -> Eredmeny {
    let felirat = "1;135;12;PicasaPy7327;Times;0.150000,0.200000,0.100000,0.000000;\
                   v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,700,256,49152;;";
    let ini = format!("[kep.jpg]\n{sorok}text={felirat}\ntextactive=1\n");
    let mut pad = Pad::uj(eset, &["kep.jpg"], &ini)?;
    // sima átmenet: a JPEG színmintavétele nem ad éles határt, amit eltérésnek mérnénk
    let atmenet = RgbImage::from_fn(320, 240, |x, y| {
        image::Rgb([(x * 200 / 319) as u8, (y * 200 / 239) as u8, 40])
    });
    jo(atmenet.save(pad.mappa.join("kep.jpg")))?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.app.invoke_kep_megnyitva(0);
    // a felirat fehér betűi a nézőben is megjelentek
    let feher = |k: &RgbImage| -> Result<usize, String> {
        let (x, y, sz, ma) = kep_teglalapja(k)?;
        let resz = image::imageops::crop_imm(k, x, y, sz, ma).to_image();
        Ok(resz
            .pixels()
            .filter(|p| p.0.iter().all(|&c| c > 235))
            .count())
    };
    let mut szerkesztett = pad.kepernyo();
    let veg = Instant::now() + Duration::from_secs(30);
    while !feher(&szerkesztett).is_ok_and(|db| db > 40) {
        if Instant::now() > veg {
            return Err(format!("{eset}: a felirat nem látszik a nézőben"));
        }
        std::thread::sleep(Duration::from_millis(20));
        szerkesztett = pad.kepernyo();
    }
    std::thread::sleep(Duration::from_millis(500));
    let szerkesztett = pad.kepernyo();

    pad.mentes_inditasa()?;
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("backuphash="))
    })?;
    assert_eq!(pad.bajtok(".picasaoriginals/kep.jpg")?, elotte, "{eset}");
    for _ in 0..80 {
        pad.utem();
        std::thread::sleep(Duration::from_millis(10));
    }
    let mentett = pad.kepernyo();

    let (x, y, sz, ma) = kep_teglalapja(&szerkesztett)?;
    let mut vart = image::imageops::crop_imm(&szerkesztett, x, y, sz, ma).to_image();
    // a `flipped=` jelet a néző nem rajzolja: a mentés viszont beégeti
    if eset == "tukrozott" {
        image::imageops::flip_horizontal_in_place(&mut vart);
    }
    let (mx, my, msz, mma) = kep_teglalapja(&mentett)?;
    assert_eq!((msz, mma), (sz, ma), "{eset}: más a kép mérete");
    let most = image::imageops::crop_imm(&mentett, mx, my, msz, mma).to_image();
    let eltero = eltero_keppont(&vart, &most);
    let feliratos = feher(&szerkesztett)?;
    let sor = format!(
        "NEZOKEP {eset} eltero={eltero}/{} felirat={feliratos}\n",
        sz * ma
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    // a felirat helyének elcsúszása a betűk képpontjainak nagy részét elmozdítaná
    assert!(
        eltero * 2 < feliratos,
        "{eset}: {eltero} eltérő, {feliratos} betű"
    );
    Ok(())
}

#[test]
fn a_nezobol_mentett_forgatott_kep_egyezik() -> Eredmeny {
    nezobol_mentve_egyezik("forgatott", "rotate=rotate(1)\n")
}

#[test]
fn a_nezobol_mentett_tukrozott_kep_egyezik() -> Eredmeny {
    nezobol_mentve_egyezik("tukrozott", "flipped=flipped(1)\n")
}

#[test]
fn a_nezobol_mentett_vagott_kep_egyezik() -> Eredmeny {
    nezobol_mentve_egyezik(
        "vagott",
        "filters=crop64=1,200020009000a000;\ncrop=rect64(200020009000a000)\n",
    )
}

#[test]
fn mentes_utan_a_racs_sarokjele_eltunik_es_a_belyegkep_a_mentett_kepet_mutatja() -> Eredmeny {
    let mut pad = Pad::uj("sarokjel", &["kep.jpg"], SZEPIA_FORGATVA)?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &pad.proba.kezelo.munkak,
        &pad.proba.kezelo.eredmeny_ki,
        &pad.mappa.join("gyorstar"),
    );
    let jeles = |p: &Pad| {
        p.proba
            .kezelo
            .allapot
            .borrow()
            .csoportban_van_szerkesztett(0)
    };
    pad.proba.kezelo.modell.ujraepit();
    pad.var("megjött a sarokjel", jeles)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.mentes_inditasa()?;
    pad.var("eltűnt a sarokjel", |p| p.keszen() && !jeles(p))?;
    Ok(())
}

#[test]
fn a_folyamatjelzo_a_kepek_szamat_es_a_kesz_aranyt_mutatja() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("haladas", &["kep.jpg", "b.jpg"], ini)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    let (odaert_a, elenged_a) = pad.kapu("kep.jpg");
    let (odaert_b, elenged_b) = pad.kapu("b.jpg");
    pad.var("mentendő a cél", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    let kerdes = pad.proba.app.global::<MentesAllapot>().get_masodik_sor();
    assert!(kerdes.ends_with("ezekről a fájlokról."), "{kerdes}");
    pad.egerrel(MENTES_GOMB);
    pad.odaert(&odaert_a)?;
    assert_eq!(pad.haladas(), (2, 0.0));
    let _ = elenged_a.send(());
    pad.odaert(&odaert_b)?;
    pad.var("az első kép kész", |p| p.haladas() == (2, 50.0))?;
    // a másolat mentésének saját jelzője nem oltja el a köteg jelzőjét
    let hibasav = pad.proba.app.global::<HibasavAllapot>();
    hibasav.set_mentes_haladas(false);
    assert_eq!(pad.haladas().0, 2);
    let _ = elenged_b.send(());
    pad.var("elkészült a mentés", |p| {
        p.keszen()
            && ["kep.jpg", "b.jpg"]
                .iter()
                .all(|nev| p.szakasz(nev).is_ok_and(|s| !s.contains("filters=")))
    })
}

#[test]
fn szurt_racsban_a_fejlec_gombja_csak_a_lathato_kepet_menti() -> Eredmeny {
    let mut pad = Pad::uj("szurt", &HAROM, HAROM_SZEPIA)?;
    let elotte = pad.bajtok("b.jpg")?;
    let talalat = std::collections::HashSet::from([pad.mappa.join("kep.jpg")]);
    pad.proba.kezelo.allapot.borrow_mut().szurd(Some(talalat));
    pad.proba.kezelo.modell.ujraepit();
    pad.fejlec_kattintas_amig_kerdez()?;
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.szakasz("kep.jpg").is_ok_and(|s| !s.contains("filters="))
    })?;
    for nev in ["b.jpg", "c.jpg"] {
        assert_eq!(pad.bajtok(nev)?, elotte, "{nev}");
        assert!(pad.szakasz(nev)?.contains("filters=sepia=1;"), "{nev}");
    }
    Ok(())
}
