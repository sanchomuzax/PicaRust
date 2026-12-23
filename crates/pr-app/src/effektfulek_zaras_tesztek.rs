//! Az effektfülek zárásának próbái (#547): a vágás és a keret egy forrásból, a nem
//! szerkeszthető kép, a néző bezárása és a buboréksúgó gazdája.

use std::cell::Cell;
use std::rc::Rc;

use slint::Model;

use super::*;

/// A várakozás határa ott, ahol a hibás viselkedés sosem ér célba.
const HATAR: Duration = Duration::from_secs(40);

const PIROS: Rgb<u8> = Rgb([200, 40, 40]);
const ZOLD: Rgb<u8> = Rgb([40, 170, 70]);

/// A Szegély 20 és 6 képpontos kerettel, illetve ugyanez az 1440 -> 1024 arányban.
const KERET: &str = "Border=1,20.000000,6.000000,0.000000,00000000,00ffffff,0.000000;";
const KERET_ARANYOSAN: &str = "Border=1,14.000000,4.000000,0.000000,00000000,00ffffff,0.000000;";

fn var_eddig(
    p: &mut Proba,
    hiba: &str,
    feltetel: impl Fn(&mut Proba) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + HATAR;
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        if feltetel(p) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("időtúllépés: {hiba}"))
}

/// A szépia csempe bélyegképének mérete.
fn szepia_meret(p: &Proba) -> Option<(u32, u32)> {
    let meret = csempek(p).get(1)?.kep.size();
    Some((meret.width, meret.height))
}

/// A nagy kép képpontjai, ahogy a felület megkapta.
fn nagy_kepe(p: &Proba) -> Option<RgbImage> {
    let puffer = p.app.get_nezo_kep().to_rgb8()?;
    RgbImage::from_raw(puffer.width(), puffer.height(), puffer.as_bytes().to_vec())
}

#[test]
fn effekt_a_csempe_es_a_nagy_kep_vagasa_mentes_elott_is_ugyanaz() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("547-vagas-forras")?;
    let album = alap.0.join("album");
    let kep = RgbImage::from_fn(320, 200, |x, _| if x < 160 { PIROS } else { ZOLD });
    let foto = foto_iras(&album.join("kep.png"), &kep, ImageFormat::Png)?;
    // két vágás egymás után: a jobb fél, majd a bal negyed; a kulcs a másodiké
    let (jobb_fel, bal_negyed) = ("80000000ffffffff", "000000003fffffff");
    let ini = album.join(".picasa.ini");
    std::fs::write(
        &ini,
        format!(
            "[kep.png]\nfilters=crop64=1,{jobb_fel};crop64=1,{bal_negyed};\ncrop=rect64({bal_negyed})\n"
        ),
    )
    .map_err(|h| h.to_string())?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        assert_eq!(
            szepia_meret(&p),
            Some((32, 80)),
            "a csempe a vágott részt mutatja"
        );

        // a mentés áll: a lemezen még a második vágás van, a szerkesztőben már az első
        let (feloldas, kapu) = mpsc::channel();
        let (elert, _elert_be) = mpsc::channel();
        p.kezelo
            .szerkeszto_munkas
            .as_ref()
            .ok_or("nincs szerkesztő munkás")?
            .teszt_mentes_kaput_beallit(kapu, elert);
        p.kattint(73.0, super::undo_sor_kozep(&p));
        assert_eq!(lanc(&p), format!("crop64=1,{jobb_fel};"));
        var_eddig(&mut p, "a nagy kép a jobb fél", |p| {
            nagy_kepe(p).is_some_and(|k| k.dimensions() == (160, 200))
        })?;
        var_eddig(&mut p, "a csempe is a jobb fél", |p| {
            szepia_meret(p) == Some((64, 80))
        })?;
        let lemezen = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        assert!(lemezen.contains(bal_negyed), "a mentés még áll");
        drop(feloldas);
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// Egy 1440x1080-as egyszínű fotó Szegéllyel; a nagy kép ebből 1024x768-as.
fn keretes_album(
    nev: &str,
) -> Result<(crate::kepernyokep::racs_tesztek::TesztMappa, Foto), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let kep = RgbImage::from_pixel(1440, 1080, ZOLD);
    let foto = foto_iras(&album.join("kep.png"), &kep, ImageFormat::Png)?;
    std::fs::write(
        album.join(".picasa.ini"),
        format!("[kep.png]\nfilters={KERET}\n"),
    )
    .map_err(|h| h.to_string())?;
    Ok((alap, foto))
}

/// A kicsinyített kép és ugyanaz az arányos kerettel.
fn keret_nelkul_es_kerettel() -> Result<(RgbImage, RgbImage), String> {
    let kicsi = RgbImage::from_pixel(1024, 768, ZOLD);
    let keretes = pr_render::alkalmaz(KERET_ARANYOSAN, &kicsi).map_err(|h| h.to_string())?;
    Ok((kicsi, keretes))
}

#[test]
fn effekt_a_keret_a_nagy_kepen_megnyitaskor_a_kicsinyites_aranyaban() -> Result<(), String> {
    let (alap, foto) = keretes_album("547-keret-nyitas")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        let (_, keretes) = keret_nelkul_es_kerettel()?;
        let kapott = nagy_kepe(&p).ok_or("nincs nagy kép")?;
        assert_eq!(kapott.dimensions(), keretes.dimensions());
        assert!(kapott == keretes, "a keret képpontjai eltérnek");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_a_keret_a_nagy_kepen_szerkesztes_utan_is_aranyos() -> Result<(), String> {
    let (alap, foto) = keretes_album("547-keret-ujra")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        let (keret_nelkul, keretes) = keret_nelkul_es_kerettel()?;
        // Visszavonás és Újra: mindkét képet a szerkesztő háttérszála számolja
        p.kattint(73.0, 385.0);
        var_eddig(&mut p, "keret nélkül", |p| {
            nagy_kepe(p).as_ref() == Some(&keret_nelkul)
        })?;
        p.kattint(210.0, 385.0);
        var_eddig(&mut p, "újra az arányos kerettel", |p| {
            nagy_kepe(p).as_ref() == Some(&keretes)
        })
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// Az első csempe feliratsávjának legsötétebb képpontja.
fn felirat_sotetje(kep: &RgbImage) -> u8 {
    let (x0, y0) = csempe_sarok(0);
    (y0 + 57..y0 + 80)
        .flat_map(|y| (x0..x0 + 86).map(move |x| (x, y)))
        .map(|(x, y)| kep.get_pixel(x, y).0[0])
        .min()
        .unwrap_or(u8::MAX)
}

/// A kép előtt érkező más háttéreredmény (például a kameraadat) után is megvan a várt kép (#611).
#[test]
fn a_varakozas_a_kep_elott_erkezo_eredmeny_utan_is_megkapja_a_kepet_611() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("611-sorrend")?;
    let album = alap.0.join("album");
    let jo = foto_iras(&album.join("jo.png"), &minta(), ImageFormat::Png)?;
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, std::slice::from_ref(&jo))?;
        p.kezelo
            .eredmeny_kuldo()
            .send(crate::munkasok::Eredmeny::KameraAdat {
                megnyitas_sorszam: 0,
                foto: jo,
                bal: String::new(),
                jobb: String::new(),
            })
            .map_err(|hiba| hiba.to_string())?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        // a dekódolt kép is a sorban van, mire a várakozás indul
        std::thread::sleep(Duration::from_secs(2));
        p.kezelo.varj_nagy_kepre(&p.app, Duration::from_secs(10))?;
        assert!(p.app.get_szerkeszto_allapot().szerkesztheto);
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_nem_szerkesztheto_kepnel_a_csempek_halvanyak_es_nem_kattinthatok() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("547-hibas")?;
    let album = alap.0.join("album");
    let jo = foto_iras(&album.join("jo.png"), &minta(), ImageFormat::Png)?;
    let rossz_ut = album.join("rossz.png");
    std::fs::write(&rossz_ut, b"ez nem kep").map_err(|h| h.to_string())?;
    let rossz = Foto {
        ut: rossz_ut,
        meret: 10,
        mtime_ns: 1,
    };
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[rossz, jo])?;
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.kezelo.varj_nagy_kepre(&p.app, HATAR)?;
        assert!(!p.app.get_szerkeszto_allapot().szerkesztheto);
        let kattintasok = Rc::new(Cell::new(0));
        let szamlalo = Rc::clone(&kattintasok);
        p.app
            .global::<EffektAllapot>()
            .on_valasztva(move |_, _| szamlalo.set(szamlalo.get() + 1));
        let (x, y) = ful_kozep(2);
        p.kattint(x, y);
        assert_eq!(csempek(&p).len(), 12);
        let halvany = felirat_sotetje(&p.rajzol());
        assert!(halvany > 120, "a felirat nem halvány: {halvany}");
        kattint_csempe(&mut p, 1);
        assert_eq!(kattintasok.get(), 0, "a letiltott csempe nem kattintható");

        // jó képre lapozva a csempék újra teljesek és kattinthatók
        p.jobb_nyil();
        p.varj("a jó kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        let teli = felirat_sotetje(&p.rajzol());
        assert!(teli < 100, "a felirat halvány maradt: {teli}");
        kattint_csempe(&mut p, 1);
        assert_eq!(kattintasok.get(), 1);
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A panel állapota: fül, Shift és a csempék száma.
fn panel(p: &Proba) -> (i32, bool, usize) {
    let effekt = p.app.global::<EffektAllapot>();
    (
        effekt.get_ful(),
        effekt.get_shift(),
        effekt.get_csempek().row_count(),
    )
}

#[test]
fn effekt_uj_nyitas_az_elso_fulon_lapozaskor_a_ful_marad() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("547-bezaras")?;
    let album = alap.0.join("album");
    let kepek = vec![
        foto_iras(&album.join("kep-0.png"), &minta(), ImageFormat::Png)?,
        foto_iras(&album.join("kep-1.png"), &minta(), ImageFormat::Png)?,
    ];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        fulre(&mut p, 3)?;
        shift(&mut p, true);

        // lapozáskor a fül marad (a PicasaPy `activeTab` sem változik)
        p.jobb_nyil();
        p.varj("lapozott kép betöltve", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(panel(&p), (3, true, 12));

        // Vissza a könyvtárhoz
        p.kattint(67.0, 52.0);
        assert!(!p.app.get_nezo_nyitva());
        assert_eq!(panel(&p), (0, false, 0));
        megnyit(&mut p)?;
        assert_eq!(panel(&p), (0, false, 0));
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_a_sugo_a_szomszed_csempere_atlepve_az_uj_csempee() -> Result<(), String> {
    let (alap, foto) = minta_album("547-sugo-szomszed")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        let (x, y) = csempe_kozep(1);
        egeret_ravisz(&mut p, x, y);
        sugo_helyen(&mut p, (45, 96, 188), "Szépia")?;

        // egyetlen mozdulat a bal szomszédra, a csempéken kívülre lépés nélkül
        let (x, y) = csempe_kozep(0);
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        for _ in 0..18 {
            slint::platform::update_timers_and_animations();
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
            std::thread::sleep(Duration::from_millis(50));
        }
        sugo_helyen(&mut p, (0, 96, 147), "Élesítés")
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_az_elhagyott_csempe_csak_a_sajat_sugojat_torli() -> Result<(), String> {
    std::thread::spawn(|| -> Result<(), String> {
        let (_ablak, app) = probaablak()?;
        let effekt = app.global::<EffektAllapot>();
        effekt.invoke_sugo("a második csempe súgója".into(), 4);
        // az elhagyott szomszéd üres súgója későn érkezik
        effekt.invoke_sugo("".into(), 3);
        assert_eq!(effekt.get_sugo_szoveg(), "a második csempe súgója");
        effekt.invoke_sugo("".into(), 4);
        assert_eq!(effekt.get_sugo_szoveg(), "");
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

#[test]
fn effekt_a_letiltott_csempek_a_picasapy_halvany_szurkeit_mutatjak() -> Result<(), String> {
    let (alap, foto) = minta_album("547-letiltva")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        p.ablak.set_size(PhysicalSize::new(1000, 900));
        fulre(&mut p, 2)?;
        // ugyanaz az állapot, mint a referencián: kész csempeképek, letiltott panel
        let mut allapot = p.app.get_szerkeszto_allapot();
        allapot.szerkesztheto = false;
        p.app.set_szerkeszto_allapot(allapot);
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(600.0, 500.0),
        });
        let sajat = rajzol_magas(&mut p);
        let ut = picasapy_referencia_fajl(
            "picasapy-effektfulek/picasapy-effektful-3-letiltva-magas.png",
        )?;
        let picasapy = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
        let vag = |k: &RgbImage| image::imageops::crop_imm(k, 8, 120, 262, 366).to_image();
        let elteres = kepek_osszevetese(&vag(&sajat), &vag(&picasapy), 64)?;
        let sor = format!(
            "FELULETHUSEG: effektful-3-letiltva terulet=8,120,262x366 kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|h| h.to_string())?;
        assert!(
            elteres.eltero_pixel as usize * 20 <= elteres.osszes_pixel,
            "5% fölött: {sor}"
        );
        // a halvány képen a 64-es küszöb keveset lát, ezért a felirat színe külön is egyezzen
        let (kapott, vart) = (felirat_sotetje(&sajat), felirat_sotetje(&picasapy));
        assert!(
            kapott.abs_diff(vart) <= 12,
            "a felirat sötétje {kapott}, a PicasaPyban {vart}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}
