//! A szerkesztő háttérszálainak próbái: render szálak, képernyőméret-gyorstár (#550), valamint
//! a megszakítás, az összeomlás túlélése és a kimaradó lépés üzenete (#658).

use super::render_szalak::KepernyoMeretCache;
use super::*;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::szerkeszto_tar::{OSSZEOMLOTT, TESZT_OSSZEOMLAS};
use image::Rgb;
use pr_render::reszeredmeny::Reszeredmenyek;
use std::sync::mpsc::Receiver;

const VARAKOZAS: Duration = Duration::from_secs(30);

fn kep(szin: [u8; 3]) -> Elonezet {
    Elonezet::from(Arc::new(RgbImage::from_fn(24, 16, |x, y| {
        Rgb([
            szin[0].wrapping_add((x * 5) as u8),
            szin[1].wrapping_add((y * 7) as u8),
            szin[2],
        ])
    })))
}

/// Munkás saját tárakkal, hogy a lefutott lépések száma a párhuzamos próbáktól független legyen.
fn sajat_munkas() -> (SzerkesztoMunkas, Receiver<Eredmeny>, Arc<Reszeredmenyek>) {
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let tar = Arc::new(Reszeredmenyek::uj(1 << 26));
    let munkas = SzerkesztoMunkas::indit_tarakkal(
        eredmeny_ki,
        Arc::clone(&tar),
        Arc::new(Reszeredmenyek::uj(1 << 26)),
    );
    (munkas, eredmeny_be, tar)
}

/// A következő renderüzenet: a verzió és a kép vagy a hibaszöveg.
fn kovetkezo_kep(be: &Receiver<Eredmeny>) -> Result<(u64, Result<RgbImage, String>), String> {
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::SzerkesztoKep { verzio, kep, .. }) => Ok((
            verzio,
            kep.and_then(|kep| {
                RgbImage::from_raw(kep.szel, kep.mag, kep.rgb)
                    .ok_or_else(|| "hibás képpuffer".to_owned())
            }),
        )),
        Ok(_) => Err("nem a szerkesztő renderének eredménye érkezett".to_owned()),
        Err(hiba) => Err(format!("nem érkezett renderüzenet: {hiba}")),
    }
}

fn varj_tetlenre(munkas: &SzerkesztoMunkas) -> Result<(), String> {
    let hatarido = Instant::now() + VARAKOZAS;
    while Instant::now() < hatarido {
        if munkas.render.0.tetlen() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err("a render szálak nem álltak le".to_owned())
}

#[test]
fn a_legutobbi_keres_akkor_is_szalat_kap_ha_ket_regi_szamolas_all_658() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let mut feloldasok = Vec::new();
    for verzio in 1..=2 {
        let (feloldas_ki, feloldas_be) = mpsc::channel();
        let (elert_ki, elert_be) = mpsc::channel();
        munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
        munkas.render(0, verzio, kep([20, 40, 60]), "Invert=1;".to_owned(), None);
        elert_be
            .recv_timeout(VARAKOZAS)
            .map_err(|hiba| format!("a(z) {verzio}. render nem ért a kapuhoz: {hiba}"))?;
        feloldasok.push(feloldas_ki);
    }
    // mindkét alapszál áll egy régi számoláson: a harmadik kérés mégis azonnal sorra kerül
    munkas.render(0, 3, kep([60, 40, 20]), "bw=1;".to_owned(), None);
    let legfrissebb = be.recv_timeout(Duration::from_secs(10));
    for feloldas in feloldasok {
        let _ = feloldas.send(());
    }
    match legfrissebb {
        Ok(Eredmeny::SzerkesztoKep { verzio: 3, kep, .. }) => {
            assert!(kep.is_ok());
            Ok(())
        }
        Ok(_) => Err("nem a legutóbbi kérés képe érkezett elsőként".to_owned()),
        Err(hiba) => Err(format!("a legutóbbi kérés nem jutott szálhoz: {hiba}")),
    }
}

#[test]
fn az_elavult_szamolas_a_megkezdett_lepes_utan_leall_658() -> Result<(), String> {
    let (munkas, be, tar) = sajat_munkas();
    let forras = kep([20, 40, 60]);
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
    let hosszu = "Invert=1;bw=1;sepia=1;warm=1;";
    munkas.render(0, 1, forras.clone(), hosszu.to_owned(), None);
    elert_be
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("az első render nem ért a kapuhoz: {hiba}"))?;
    munkas.render(0, 2, forras.clone(), "gamma=1,1.5;".to_owned(), None);
    let (verzio, uj_kep) = kovetkezo_kep(&be)?;
    assert_eq!(verzio, 2, "az új kérés képe nem vár a régire");
    assert!(uj_kep.is_ok());
    // a régi számolás csak most indul: egy lépés után észreveszi, hogy elavult
    let _ = feloldas_ki.send(());
    varj_tetlenre(&munkas)?;
    assert_eq!(
        tar.szamolt_lepesek(),
        2,
        "az új kérés egy lépése és a régi megkezdett lépése futhat csak le"
    );
    let verziok: Vec<u64> = munkas.render_elkeszult().iter().map(|k| k.verzio).collect();
    assert_eq!(verziok, [2], "az elavult számolás nem ad képet");
    // amit a régi kiszámolt, megmaradt: ugyanaz a lánc most három lépés
    munkas.render(0, 3, forras.clone(), hosszu.to_owned(), None);
    let (verzio, regi_kep) = kovetkezo_kep(&be)?;
    assert_eq!(verzio, 3);
    assert_eq!(
        regi_kep?,
        crate::szerkeszto::render_vagassal(&forras.kep, hosszu, None, 1.0)?
    );
    assert_eq!(tar.szamolt_lepesek(), 5);
    Ok(())
}

#[test]
fn az_osszeomlo_szamolas_hibauzenetet_ad_es_a_render_szal_tovabb_el_658() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let forras = kep([20, 40, 60]);
    for verzio in [1, 3] {
        let lanc = format!("Invert=1;{TESZT_OSSZEOMLAS}");
        munkas.render(0, verzio, forras.clone(), lanc, None);
        let (kapott, hiba) = kovetkezo_kep(&be)?;
        assert_eq!(kapott, verzio);
        assert_eq!(hiba.err().as_deref(), Some(OSSZEOMLOTT));
        munkas.render(0, verzio + 1, forras.clone(), "Invert=1;".to_owned(), None);
        let (kapott, jo_kep) = kovetkezo_kep(&be)?;
        assert_eq!(kapott, verzio + 1);
        assert_eq!(
            jo_kep?,
            crate::szerkeszto::render_vagassal(&forras.kep, "Invert=1;", None, 1.0)?
        );
    }
    varj_tetlenre(&munkas)?;
    assert!(munkas.render.0.szalak() >= 1, "a render szál nem halt meg");
    Ok(())
}

#[test]
fn a_kimarado_lepes_es_az_elvagott_lanc_uzenetet_kap_a_kep_megis_elkeszul_658() -> Result<(), String>
{
    let (munkas, be, _tar) = sajat_munkas();
    let forras = kep([20, 40, 60]);
    let vart = crate::szerkeszto::render_vagassal(&forras.kep, "Invert=1;", None, 1.0)?;

    munkas.render(
        0,
        1,
        forras.clone(),
        "Boost=1,hibas;Invert=1;".to_owned(),
        None,
    );
    let (verzio, uzenet) = kovetkezo_kep(&be)?;
    let uzenet = uzenet.err().ok_or("előbb az üzenetnek kell jönnie")?;
    assert_eq!(verzio, 1);
    let nev = crate::szerkeszto::muvelet_neve("boost");
    assert!(
        uzenet.starts_with(&format!("nem került a képre: {nev} (")),
        "{uzenet}"
    );
    let (verzio, kapott) = kovetkezo_kep(&be)?;
    assert_eq!(verzio, 1);
    assert_eq!(kapott?, vart, "a többi lépés rákerül a képre");

    let elvagott = "Invert=1;NincsIlyen=1;bw=1;";
    munkas.render(0, 2, forras.clone(), elvagott.to_owned(), None);
    let (_, uzenet) = kovetkezo_kep(&be)?;
    let uzenet = uzenet.err().ok_or("az elvágott lánc is üzenetet kap")?;
    assert!(
        uzenet.starts_with("a lánc vége nem került a képre, 2. tag (`NincsIlyen=1`)"),
        "{uzenet}"
    );
    assert_eq!(kovetkezo_kep(&be)?.1?, vart);

    // ép láncnál nincs üzenet, csak kép
    munkas.render(0, 3, forras.clone(), "Invert=1;save=1;".to_owned(), None);
    assert_eq!(kovetkezo_kep(&be)?.1?, vart);
    Ok(())
}

#[test]
fn a_munkas_a_szamolas_alatt_jelzi_hogy_dolgozik_es_utana_nem_658() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    assert!(!munkas.render_fut(), "kérés nélkül nincs számolás");
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
    munkas.render(0, 1, kep([20, 40, 60]), "Invert=1;".to_owned(), None);
    assert!(
        munkas.render_fut(),
        "a várakozó kérés már számolásnak számít"
    );
    elert_be
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("a render nem ért a kapuhoz: {hiba}"))?;
    assert!(munkas.render_fut(), "a futó számolás látszik");
    let _ = feloldas_ki.send(());
    let (verzio, kesz) = kovetkezo_kep(&be)?;
    assert_eq!(verzio, 1);
    assert!(kesz.is_ok());
    varj_tetlenre(&munkas)?;
    assert!(!munkas.render_fut(), "a kész kép után nincs számolás");

    // az összeomló számolás után sem marad bent a jelzés
    munkas.render(0, 2, kep([1, 2, 3]), TESZT_OSSZEOMLAS.to_owned(), None);
    let (_, osszeomlott) = kovetkezo_kep(&be)?;
    assert_eq!(osszeomlott, Err(OSSZEOMLOTT.to_owned()));
    varj_tetlenre(&munkas)?;
    assert!(!munkas.render_fut());
    Ok(())
}

#[test]
fn az_osszeomlo_mintavetel_es_mentes_utan_a_szal_tovabb_dolgozik_658() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let forras = kep([20, 40, 60]);
    let mappa = TesztMappa::uj("658-osszeomlas")?;
    let foto = Foto {
        ut: mappa.0.join("kep.png"),
        meret: 1,
        mtime_ns: 1,
    };
    let minta = |alap: &str, generacio: u64| {
        munkas.minta(MintaKeres {
            id: 0,
            foto: foto.ut.clone(),
            alap: alap.to_owned(),
            generacio,
            eredeti: forras.clone(),
            crop: None,
            nx: 0.5,
            ny: 0.5,
            param_index: None,
        });
        match be.recv_timeout(VARAKOZAS) {
            Ok(Eredmeny::SzerkesztoMinta { minta, .. }) => Ok(minta),
            Ok(_) => Err("nem mintaválasz érkezett".to_owned()),
            Err(hiba) => Err(format!("nem érkezett mintaválasz: {hiba}")),
        }
    };
    assert_eq!(minta(TESZT_OSSZEOMLAS, 1)?, None);
    assert!(minta("Invert=1;", 2)?.is_some(), "a mintaszál tovább él");

    let mentes = |lanc: &str, sorszam: u64| {
        munkas.mentes(0, &foto, sorszam, lanc.to_owned(), None);
        match be.recv_timeout(VARAKOZAS) {
            Ok(Eredmeny::SzerkesztoMentes { eredmeny, .. }) => Ok(eredmeny),
            Ok(_) => Err("nem mentési válasz érkezett".to_owned()),
            Err(hiba) => Err(format!("nem érkezett mentési válasz: {hiba}")),
        }
    };
    assert_eq!(
        mentes(TESZT_OSSZEOMLAS, 1)?,
        Err(OSSZEOMLOTT.to_owned()),
        "az összeomló mentés hibaként jelenik meg"
    );
    assert_eq!(mentes("Invert=1;", 2)?, Ok(()), "a mentés szála tovább él");
    let ini = std::fs::read_to_string(mappa.0.join(".picasa.ini")).map_err(|h| h.to_string())?;
    assert!(ini.contains("filters=Invert=1;"), "{ini}");
    assert_eq!(
        munkas.varj_kilepeskor(Duration::from_secs(1)),
        None,
        "az összeomlott mentés sem marad függőben"
    );
    Ok(())
}

#[test]
fn tdd550_az_uj_renderkeres_nem_var_a_mar_futo_renderre() -> Result<(), String> {
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let munkas = SzerkesztoMunkas::indit(eredmeny_ki);
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_render_kaput_beallit(feloldas_be, elert_ki);
    munkas.render(
        0,
        1,
        Elonezet::from(Arc::new(image::RgbImage::from_pixel(
            8,
            8,
            image::Rgb([20, 40, 60]),
        ))),
        String::new(),
        None,
    );
    elert_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("az első render nem ért a tesztkapuhoz: {hiba}"))?;
    munkas.render(
        0,
        2,
        Elonezet::from(Arc::new(image::RgbImage::from_pixel(
            8,
            8,
            image::Rgb([60, 40, 20]),
        ))),
        String::new(),
        None,
    );
    let legfrissebb = eredmeny_be.recv_timeout(Duration::from_millis(750));
    let _ = feloldas_ki.send(());
    match legfrissebb {
        Ok(Eredmeny::SzerkesztoKep { verzio: 2, .. }) => Ok(()),
        Ok(Eredmeny::SzerkesztoKep { verzio, .. }) => Err(format!(
            "a futó render megelőzte a frissebb {verzio} verziót"
        )),
        Ok(_) => Err("nem a szerkesztő renderének eredménye érkezett".to_owned()),
        Err(hiba) => Err(format!(
            "a friss render megvárta a futó render végét: {hiba}"
        )),
    }
}

#[test]
fn tdd550_a_kepernyomeret_cache_azonos_kepre_es_meretre_egyszer_kicsinyit() {
    let cache = KepernyoMeretCache::default();
    let elso = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([1, 2, 3]),
    )));
    let masodik = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([4, 5, 6]),
    )));

    let kicsi = cache.kicsinyitett(&elso, (16, 12));
    let ujra = cache.kicsinyitett(&elso, (16, 12));
    assert!(Arc::ptr_eq(&kicsi.kep, &ujra.kep));
    assert_eq!(cache.kicsinyitesek(), 1);

    let mas_meret = cache.kicsinyitett(&elso, (12, 9));
    assert_eq!(mas_meret.kep.dimensions(), (12, 9));
    assert_eq!(cache.kicsinyitesek(), 2);

    let mas_kep = cache.kicsinyitett(&masodik, (12, 9));
    assert_eq!(mas_kep.kep.dimensions(), (12, 9));
    assert_eq!(cache.kicsinyitesek(), 3);
}

#[test]
fn tdd550_a_fuggo_kicsinyites_nem_tartja_fogva_a_cache_zarat() -> Result<(), String> {
    let cache = Arc::new(KepernyoMeretCache::default());
    let elso = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([1, 2, 3]),
    )));
    let masodik = Elonezet::from(Arc::new(RgbImage::from_pixel(
        32,
        24,
        image::Rgb([4, 5, 6]),
    )));
    let (indult_ki, indult_be) = mpsc::channel();
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let elso_cache = Arc::clone(&cache);
    let elso_szal = std::thread::spawn(move || {
        elso_cache.kicsinyitett_muvelettel(&elso, (16, 12), || {
            let _ = indult_ki.send(());
            let _ = feloldas_be.recv();
            elso.kepernyo_mereture(16, 12)
        })
    });
    indult_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("az első kicsinyítés nem indult el: {hiba}"))?;

    let masik_cache = Arc::clone(&cache);
    let (kesz_ki, kesz_be) = mpsc::channel();
    let masik_szal = std::thread::spawn(move || {
        let kep = masik_cache
            .kicsinyitett_muvelettel(&masodik, (12, 9), || masodik.kepernyo_mereture(12, 9));
        let _ = kesz_ki.send(kep.kep.dimensions());
    });
    let eredmeny = kesz_be.recv_timeout(Duration::from_millis(500));
    let _ = feloldas_ki.send(());
    elso_szal
        .join()
        .map_err(|_| "az első kicsinyítés szála pánikolt".to_owned())?;
    masik_szal
        .join()
        .map_err(|_| "a frissebb kicsinyítés szála pánikolt".to_owned())?;
    assert_eq!(
        eredmeny
            .map_err(|hiba| format!("a frissebb képkérés a régi kicsinyítésre várt: {hiba}"))?,
        (12, 9)
    );
    Ok(())
}
