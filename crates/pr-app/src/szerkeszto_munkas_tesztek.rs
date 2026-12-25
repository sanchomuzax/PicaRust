//! A szerkesztő háttérszálainak próbái: render szálak, képernyőméret-gyorstár (#550), valamint
//! a megszakítás, az összeomlás túlélése és a kimaradó lépés üzenete (#658).

use super::render_szalak::KepernyoMeretCache;
use super::*;
use crate::hisztogram::meresi_gorbe;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::szerkeszto_tar::{OSSZEOMLOTT, TESZT_OSSZEOMLAS};
use image::Rgb;
use pr_render::reszeredmeny::Reszeredmenyek;
use pr_thumbs::belyegkep::Pixelek;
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

type RenderUzenet = (u64, Result<RgbImage, String>, Option<String>);

/// A következő renderüzenet: a verzió, a kép vagy a hibaszöveg, és a képhez tartozó üzenet.
fn kovetkezo_uzenet(be: &Receiver<Eredmeny>) -> Result<RenderUzenet, String> {
    // a görbe külön eredményben érkezik a kép után (#716): itt a képet várjuk
    loop {
        match be.recv_timeout(VARAKOZAS) {
            Ok(Eredmeny::SzerkesztettGorbe { .. }) => continue,
            Ok(Eredmeny::SzerkesztoKep {
                verzio,
                kep,
                figyelmeztetes,
                ..
            }) => {
                return Ok((
                    verzio,
                    kep.and_then(|kep| {
                        RgbImage::from_raw(kep.szel, kep.mag, kep.rgb)
                            .ok_or_else(|| "hibás képpuffer".to_owned())
                    }),
                    figyelmeztetes,
                ));
            }
            Ok(_) => return Err("nem a szerkesztő renderének eredménye érkezett".to_owned()),
            Err(hiba) => return Err(format!("nem érkezett renderüzenet: {hiba}")),
        }
    }
}

/// A következő renderüzenet verziója és képe, az üzenet nélkül.
fn kovetkezo_kep(be: &Receiver<Eredmeny>) -> Result<(u64, Result<RgbImage, String>), String> {
    kovetkezo_uzenet(be).map(|(verzio, kep, _)| (verzio, kep))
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
    // a kép és az üzenete egyetlen eredményben jön: a kép elkészül, az üzenet megnevezi a lépést
    let (verzio, kapott, uzenet) = kovetkezo_uzenet(&be)?;
    let uzenet = uzenet.ok_or("a kimaradt lépés üzenete a képpel együtt jön")?;
    assert_eq!(verzio, 1);
    let nev = crate::szerkeszto::muvelet_neve("boost");
    assert!(
        uzenet.starts_with(&format!("nem került a képre: {nev} (")),
        "{uzenet}"
    );
    assert_eq!(kapott?, vart, "a többi lépés rákerül a képre");

    let elvagott = "Invert=1;NincsIlyen=1;bw=1;";
    munkas.render(0, 2, forras.clone(), elvagott.to_owned(), None);
    let (_, kapott, uzenet) = kovetkezo_uzenet(&be)?;
    let uzenet = uzenet.ok_or("az elvágott lánc is üzenetet kap")?;
    assert!(
        uzenet.starts_with("a lánc vége nem került a képre, 2. tag (`NincsIlyen=1`)"),
        "{uzenet}"
    );
    assert_eq!(kapott?, vart);

    // az üres vágás sem néma: a kép vágatlanul készül el, az üzenet a Vágást nevezi meg
    let ures = "rect64(8000000080008000)";
    let vagassal = "Invert=1;crop64=1,8000000080008000;";
    munkas.render(
        0,
        3,
        forras.clone(),
        vagassal.to_owned(),
        Some(ures.to_owned()),
    );
    let (_, kapott, uzenet) = kovetkezo_uzenet(&be)?;
    assert_eq!(
        uzenet.as_deref(),
        Some("nem került a képre: Vágás (üres vágási téglalap)")
    );
    assert_eq!(kapott?, vart);

    // ép láncnál nincs üzenet, csak kép
    munkas.render(0, 4, forras.clone(), "Invert=1;save=1;".to_owned(), None);
    let (_, kapott, uzenet) = kovetkezo_uzenet(&be)?;
    assert_eq!(uzenet, None);
    assert_eq!(kapott?, vart);
    Ok(())
}

/// A vörösszem-keresés és a vágási javaslatok szála az összeomló számolás után is válaszol, és
/// a következő kérést épen kiszolgálja. A keresés alatt az állapotsor nem jelez: a PicasaPy a
/// `picasapy-redeye-auto` és a javaslatok szálát `busy=False` kapcsolóval indítja, vagyis nem
/// jelenti be a munkanyilvántartásba (mérve: `referencia/picasapy-szerkesztesi-elonezet/meres.txt`).
#[test]
fn a_vorosszem_es_a_javaslat_szala_az_osszeomlas_utan_tovabb_dolgozik_658() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let forras = Elonezet::from(Arc::new(RgbImage::from_fn(96, 64, |x, y| {
        Rgb([(x * 2) as u8, (y * 3) as u8, ((x + y) % 251) as u8])
    })));
    let mappa = TesztMappa::uj("658-szalvedelem")?;
    let foto = mappa.0.join("kep.png");

    let vorosszem = |lanc: &str, sorszam: u64| {
        let keres = VorosszemKeres {
            sorszam,
            lanc: lanc.to_owned(),
            crop: None,
        };
        munkas.vorosszem(0, foto.clone(), keres, forras.clone());
        match be.recv_timeout(VARAKOZAS) {
            Ok(Eredmeny::VorosszemAuto {
                sorszam: kapott,
                eredmeny,
                ..
            }) if kapott == sorszam => Ok(eredmeny),
            Ok(_) => Err("nem a kért vörösszem-válasz érkezett".to_owned()),
            Err(hiba) => Err(format!("nem érkezett vörösszem-válasz: {hiba}")),
        }
    };
    let osszeomlott = vorosszem(TESZT_OSSZEOMLAS, 1)?;
    assert_eq!(osszeomlott.talalt, 0);
    assert_eq!(
        osszeomlott.korok,
        Some(Vec::new()),
        "az összeomlott keresés találat nélküli, a kép változatlan"
    );
    assert_eq!(osszeomlott.felismeresi_meret, (96, 64));
    assert_eq!(osszeomlott.megjelenesi_meret, (96, 64));
    // az ép keresés valóban lefut: a felismerési kép a lánc képe, a keret megnöveli
    let ep = vorosszem("Polaroid=1,10.000000,00ffffff;", 2)?;
    assert_ne!(
        ep.felismeresi_meret,
        (96, 64),
        "a vörösszem szála tovább él"
    );

    // a futó keresés alatt az állapotsor jelzője néma, mint a PicasaPy-ban
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.teszt_vorosszem_kaput_beallit(feloldas_be, elert_ki);
    let keres = VorosszemKeres {
        sorszam: 3,
        lanc: String::new(),
        crop: None,
    };
    munkas.vorosszem(0, foto.clone(), keres, forras.clone());
    elert_be
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("a vörösszem-keresés nem ért a kapuhoz: {hiba}"))?;
    assert!(
        !munkas.render_fut(),
        "a vörösszem-keresés nem előnézet-számolás"
    );
    let _ = feloldas_ki.send(());
    assert!(matches!(
        be.recv_timeout(VARAKOZAS),
        Ok(Eredmeny::VorosszemAuto { sorszam: 3, .. })
    ));

    let javaslat = |nev: &str, sorszam: u64| {
        munkas.javaslatok(JavaslatKeres {
            id: 0,
            foto: mappa.0.join(nev),
            sorszam,
            kep: Arc::clone(&forras.kep),
            arany: 0.0,
        });
        match be.recv_timeout(VARAKOZAS) {
            Ok(Eredmeny::VagasJavaslatok {
                sorszam: kapott,
                javaslatok,
                ..
            }) if kapott == sorszam => Ok(javaslatok),
            Ok(_) => Err("nem a kért javaslatválasz érkezett".to_owned()),
            Err(hiba) => Err(format!("nem érkezett javaslatválasz: {hiba}")),
        }
    };
    assert!(
        javaslat(TESZT_OSSZEOMLO_FOTO, 1)?.is_empty(),
        "az összeomlott számolás üres javaslatlistát ad"
    );
    assert_eq!(
        javaslat("kep.png", 2)?.len(),
        3,
        "a javaslatok szála tovább él"
    );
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
    // a szál a válasz elküldése után csökkenti a számlálót: `Some(true)` is lezárt mentés
    assert_ne!(
        munkas.varj_kilepeskor(VARAKOZAS),
        Some(false),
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

/// A következő görbeszámolás elé tett kapu: a küldő feloldja, a fogadó jelzi, hogy odaért.
fn gorbe_kapu(munkas: &SzerkesztoMunkas) -> (mpsc::Sender<()>, Receiver<()>) {
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas
        .render
        .0
        .teszt_gorbe_kaput_beallit(feloldas_be, elert_ki);
    (feloldas_ki, elert_be)
}

/// A következő eredmény a kért verzió elkészült képe, görbe nélkül.
fn kep_gorbe_nelkul(be: &Receiver<Eredmeny>, vart: u64) -> Result<(), String> {
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::SzerkesztoKep {
            verzio,
            kep: Ok(_),
            hisztogram: None,
            ..
        }) if verzio == vart => Ok(()),
        Ok(_) => Err(format!("nem a(z) {vart}. kép érkezett görbe nélkül")),
        Err(hiba) => Err(format!("nem érkezett kép: {hiba}")),
    }
}

/// A következő eredmény a kért verzió görbéje.
fn kovetkezo_gorbe(be: &Receiver<Eredmeny>, vart: u64) -> Result<Pixelek, String> {
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::SzerkesztettGorbe { verzio, gorbe, .. }) if verzio == vart => Ok(gorbe),
        Ok(_) => Err(format!("nem a(z) {vart}. görbe érkezett")),
        Err(hiba) => Err(format!("nem érkezett görbe: {hiba}")),
    }
}

/// A görbe a fotó legfeljebb 2560 képpontos forrásáé, két ablakméretnél is a PicasaPy ugyanezen a
/// képen mért görbéje (`referencia/picasapy-hisztogram-nagy`), és a két előnézeti tárban a görbe
/// számolása nem futtat lépést (#716).
#[test]
fn a_gorbe_a_2560_as_forrasbol_keszul_es_a_tarat_nem_uriti_716() -> Result<(), String> {
    let (eredmeny_ki, be) = mpsc::channel();
    let teljes = Arc::new(Reszeredmenyek::uj(1 << 26));
    let kepernyo = Arc::new(Reszeredmenyek::uj(1 << 26));
    let munkas =
        SzerkesztoMunkas::indit_tarakkal(eredmeny_ki, Arc::clone(&teljes), Arc::clone(&kepernyo));
    // 5120x2880-as fotó: a görbe forrása ennek a 2560-as dekódolása
    let ut = picasapy_referencia_fajl("picasapy-hisztogram-nagy/minta.png")?;
    let vart = meresi_gorbe("picasapy-hisztogram-nagy/gorbe-invert.tsv")?;

    // két ablakméret: az eredeti a képterülethez kicsinyített kép, a kérés képernyőméretű
    for (verzio, terulet) in [(1_u64, (692_u32, 456_u32)), (2, (1640, 1034))] {
        let eredeti = crate::munkasok::dekodolt_forras(&ut, terulet)?;
        let (feloldas, elert) = gorbe_kapu(&munkas);
        munkas.render_kepernyomerettel(0, verzio, eredeti, "Invert=1;".to_owned(), None, terulet);
        kep_gorbe_nelkul(&be, verzio)?;
        elert
            .recv_timeout(VARAKOZAS)
            .map_err(|hiba| format!("a görbe nem ért a kapuhoz: {hiba}"))?;
        // a kép már elkészült, a tárak innentől csak a görbe miatt változhatnának
        let lepesek = (teljes.szamolt_lepesek(), kepernyo.szamolt_lepesek());
        let _ = feloldas.send(());
        assert_eq!(
            kovetkezo_gorbe(&be, verzio)?.rgb,
            vart.rgb,
            "a görbe nem a PicasaPy 2560-as forrású görbéje ({terulet:?})"
        );
        assert_eq!(
            (teljes.szamolt_lepesek(), kepernyo.szamolt_lepesek()),
            lepesek,
            "a görbe számolása az előnézeti tárban is lépést futtatott"
        );
    }
    Ok(())
}

/// `fullres` jelzésű láncnál a görbe a teljes felbontású forrásé, ahogy a PicasaPy-ban (#716).
#[test]
fn a_fullres_lanc_gorbeje_a_teljes_felbontasu_forrasbol_keszul_716() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    // 4000 képpont széles, egy képpontos csíkok: minden kicsinyítés köztes értéket ad
    let ut = picasapy_referencia_fajl("picasapy-hisztogram-nagy/fullres-minta.png")?;
    let vart = meresi_gorbe("picasapy-hisztogram-nagy/gorbe-fullres.tsv")?;
    let terulet = (692, 456);
    let eredeti = crate::munkasok::dekodolt_forras(&ut, terulet)?;
    let lanc = "unsharp2=1,0.000000;".to_owned();
    munkas.render_kepernyomerettel(0, 1, eredeti, lanc, None, terulet);
    kep_gorbe_nelkul(&be, 1)?;
    assert_eq!(
        kovetkezo_gorbe(&be, 1)?.rgb,
        vart.rgb,
        "a görbe nem a teljes felbontású forrásé"
    );
    Ok(())
}

/// A PicasaPy-fotó JPEG-dekódolása és nem egész arányú kicsinyítése után is egyezik a nyitási,
/// szerkesztett 2560-as és `fullres` görbe; a két felbontás PicasaPy-mérése eltér (#716).
#[test]
fn a_valodi_jpeg_nyitasi_es_szerkesztett_gorbeje_picasapyeval_egyezik_716() -> Result<(), String> {
    let ut = picasapy_referencia_fajl("picasapy-hisztogram-jpeg-716/minta-jpeg.jpg")?;
    assert_eq!(image::image_dimensions(&ut).map_err(|hiba| hiba.to_string())?, (3201, 2137));
    let nyitasi = meresi_gorbe("picasapy-hisztogram-jpeg-716/gorbe-jpeg.tsv")?;
    let invert = meresi_gorbe("picasapy-hisztogram-jpeg-716/gorbe-jpeg-invert.tsv")?;
    let fullres = meresi_gorbe("picasapy-hisztogram-jpeg-716/gorbe-jpeg-fullres.tsv")?;
    assert_ne!(nyitasi.rgb, fullres.rgb, "a fotó nem különbözteti meg a 2560-as és teljes forrást");

    let meret = std::fs::metadata(&ut).map_err(|hiba| hiba.to_string())?.len();
    let (nyitasi_ki, nyitasi_be) = mpsc::channel();
    let mut elso_nyitasi: Option<Vec<u8>> = None;
    for (megnyitas_sorszam, terulet) in [(1, (692, 456)), (2, (1640, 1034))] {
        crate::munkasok::kepterulet::beallit(terulet);
        crate::munkasok::nagy_kep(
            0,
            megnyitas_sorszam,
            Foto {
                ut: ut.clone(),
                meret,
                mtime_ns: 1,
            },
            None,
            nyitasi_ki.clone(),
        );
        let hatarido = Instant::now() + VARAKOZAS;
        let nyitasi_gorbe = loop {
            if Instant::now() >= hatarido {
                return Err(format!("a(z) {terulet:?} képterület nyitási görbéje nem érkezett meg"));
            }
            match nyitasi_be.recv_timeout(Duration::from_millis(100)) {
                Ok(Eredmeny::NagyHisztogram {
                    megnyitas_sorszam: kapott,
                    kep,
                    ..
                }) if kapott == megnyitas_sorszam => break kep,
                Ok(_) => continue,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(hiba) => return Err(format!("nem érkezett nyitási görbe: {hiba}")),
            }
        };
        if let Some(elso) = &elso_nyitasi {
            assert_eq!(
                nyitasi_gorbe.rgb.as_slice(),
                elso.as_slice(),
                "a nyitási görbe az ablakmérettel változik {terulet:?} képterületnél"
            );
        } else {
            elso_nyitasi = Some(nyitasi_gorbe.rgb.clone());
        }
        let kapott = RgbImage::from_raw(
            nyitasi_gorbe.szel,
            nyitasi_gorbe.mag,
            nyitasi_gorbe.rgb,
        )
        .ok_or("hibás PicaRust nyitási görbe képpuffer")?;
        let vart = RgbImage::from_raw(nyitasi.szel, nyitasi.mag, nyitasi.rgb.clone())
            .ok_or("hibás PicasaPy nyitási görbe képpuffer")?;
        let elteres = crate::kepernyokep::kepek_osszevetese(&kapott, &vart, 64)?;
        assert!(
            elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
            "a nyitási görbe eltér a PicasaPy méréstől {terulet:?} képterületnél: {}/{} képpont, 64-es küszöb, legnagyobb eltérés {}",
            elteres.eltero_pixel,
            elteres.osszes_pixel,
            elteres.max_csatorna_kulonbseg
        );
    }
    crate::munkasok::kepterulet::beallit((1024, 768));

    let (munkas, be, _tar) = sajat_munkas();
    for (verzio, terulet) in [(1_u64, (692, 456)), (2, (1640, 1034))] {
        let eredeti = crate::munkasok::dekodolt_forras(&ut, terulet)?;
        munkas.render_kepernyomerettel(
            0,
            verzio,
            eredeti,
            "Invert=1;".to_owned(),
            None,
            terulet,
        );
        kep_gorbe_nelkul(&be, verzio)?;
        let kapott_gorbe = kovetkezo_gorbe(&be, verzio)?;
        let kapott = RgbImage::from_raw(
            kapott_gorbe.szel,
            kapott_gorbe.mag,
            kapott_gorbe.rgb,
        )
        .ok_or("hibás PicaRust szerkesztett görbe képpuffer")?;
        let vart = RgbImage::from_raw(invert.szel, invert.mag, invert.rgb.clone())
            .ok_or("hibás PicasaPy szerkesztett görbe képpuffer")?;
        let elteres = crate::kepernyokep::kepek_osszevetese(&kapott, &vart, 64)?;
        assert!(
            elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
            "a szerkesztett JPEG-görbe eltér a PicasaPy méréstől {terulet:?} képterületnél: {}/{} képpont",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
    }
    let eredeti = crate::munkasok::dekodolt_forras(&ut, (692, 456))?;
    munkas.render_kepernyomerettel(
        0,
        3,
        eredeti,
        "unsharp2=1,0.000000;".to_owned(),
        None,
        (692, 456),
    );
    kep_gorbe_nelkul(&be, 3)?;
    let kapott_gorbe = kovetkezo_gorbe(&be, 3)?;
    assert_ne!(
        elso_nyitasi.as_ref(),
        Some(&kapott_gorbe.rgb),
        "a PicaRust nem különbözteti meg a 2560-as és teljes felbontású görbét"
    );
    let kapott = RgbImage::from_raw(
        kapott_gorbe.szel,
        kapott_gorbe.mag,
        kapott_gorbe.rgb,
    )
    .ok_or("hibás PicaRust fullres görbe képpuffer")?;
    let vart = RgbImage::from_raw(fullres.szel, fullres.mag, fullres.rgb)
        .ok_or("hibás PicasaPy fullres görbe képpuffer")?;
    let elteres = crate::kepernyokep::kepek_osszevetese(&kapott, &vart, 64)?;
    assert!(
        elteres.eltero_pixel * 20 <= elteres.osszes_pixel,
        "a fullres JPEG-görbe eltér a PicasaPy méréstől: {}/{} képpont",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

/// Olvashatatlan forrásnál (eltűnt vagy sérült fájl) a görbe üres, mint a PicasaPy-ban, nem az
/// ablakméret-függő eredetié (#716).
#[test]
fn olvashatatlan_forrasnal_a_gorbe_ures_716() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let mappa = TesztMappa::uj("716-olvashatatlan")?;
    let ut = mappa.0.join("kep.png");
    RgbImage::from_pixel(64, 48, Rgb([200, 100, 50]))
        .save(&ut)
        .map_err(|hiba| hiba.to_string())?;
    let eredeti = crate::munkasok::dekodolt_forras(&ut, (692, 456))?;
    let ures = crate::hisztogram::Hisztogram::szamol(&Pixelek {
        szel: 0,
        mag: 0,
        rgb: Vec::new(),
    })
    .kep();
    // metaadat-hiba: a fájl eltűnt
    std::fs::remove_file(&ut).map_err(|hiba| hiba.to_string())?;
    munkas.render(0, 1, eredeti.clone(), "Invert=1;".to_owned(), None);
    kep_gorbe_nelkul(&be, 1)?;
    assert_eq!(kovetkezo_gorbe(&be, 1)?.rgb, ures.rgb, "eltűnt fájl");
    // dekódolási hiba: a fájl sérült
    std::fs::write(&ut, b"nem kep").map_err(|hiba| hiba.to_string())?;
    munkas.render(0, 2, eredeti, "Invert=1;".to_owned(), None);
    kep_gorbe_nelkul(&be, 2)?;
    assert_eq!(kovetkezo_gorbe(&be, 2)?.rgb, ures.rgb, "sérült fájl");
    Ok(())
}

/// A görbeág pánikja után üres görbe érkezik (a régi nem marad kint), a render szál él, és a
/// következő kép és görbéje elkészül (#716).
#[test]
fn a_gorbe_panikja_utan_a_render_szal_el_es_a_kovetkezo_kep_elkeszul_716() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    munkas.render.0.teszt_gorbe_osszeomlast_ker();
    munkas.render(0, 1, kep([20, 40, 60]), "Invert=1;".to_owned(), None);
    kep_gorbe_nelkul(&be, 1)?;
    let ures = crate::hisztogram::Hisztogram::szamol(&Pixelek {
        szel: 0,
        mag: 0,
        rgb: Vec::new(),
    })
    .kep();
    assert_eq!(
        kovetkezo_gorbe(&be, 1)?.rgb,
        ures.rgb,
        "összeomlás után a görbe nem üres"
    );
    // a halott szál sosem lenne tétlen, a sor nem állna le
    varj_tetlenre(&munkas)?;
    munkas.render(0, 2, kep([60, 40, 20]), "bw=1;".to_owned(), None);
    kep_gorbe_nelkul(&be, 2)?;
    kovetkezo_gorbe(&be, 2)?;
    Ok(())
}

/// A kész kép nem vár a görbére, az újabb kérés pedig nem dobja el az elkezdett
/// görbét: húzás közben a doboz követi a képet, a végén az utolsó görbéje marad (#716).
#[test]
fn a_kep_a_gorbe_elott_megy_ki_es_huzas_kozben_a_gorbe_nem_all_meg_716() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas
        .render
        .0
        .teszt_gorbe_kaput_beallit(feloldas_be, elert_ki);
    munkas.render(0, 1, kep([20, 40, 60]), "Invert=1;".to_owned(), None);
    // a kép megérkezik, mielőtt a görbe számolása elindulna
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::SzerkesztoKep {
            verzio: 1,
            kep,
            hisztogram: None,
            ..
        }) => assert!(kep.is_ok()),
        Ok(_) => return Err("nem az első kép érkezett görbe nélkül".to_owned()),
        Err(hiba) => return Err(format!("a kép a görbe miatt várt: {hiba}")),
    }
    elert_be
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("a görbe nem ért a kapuhoz: {hiba}"))?;
    // közben újabb kérés érkezik: a képe a még álló görbe mellett is megjön
    munkas.render(0, 2, kep([60, 40, 20]), "bw=1;".to_owned(), None);
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::SzerkesztoKep {
            verzio: 2,
            hisztogram: None,
            ..
        }) => {}
        Ok(_) => return Err("nem az új kép érkezett görbe nélkül".to_owned()),
        Err(hiba) => return Err(format!("nem érkezett az új kép: {hiba}")),
    }
    let _ = feloldas_ki.send(());
    // az elkezdett görbe is kimegy, és utána az utolsó képé
    for vart in [1, 2] {
        match be.recv_timeout(VARAKOZAS) {
            Ok(Eredmeny::SzerkesztettGorbe { verzio, .. }) if verzio == vart => {}
            Ok(_) => return Err(format!("nem a(z) {vart}. görbe érkezett")),
            Err(hiba) => return Err(format!("nem érkezett a(z) {vart}. görbe: {hiba}")),
        }
    }
    Ok(())
}

/// Az újabb után befejeződő régebbi kép görbéje nem írja felül az újabbét (#716).
#[test]
fn a_kesve_befejezodo_regi_kep_gorbeje_nem_irja_felul_az_ujat_716() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let (feloldas_ki, feloldas_be) = mpsc::channel();
    let (elert_ki, elert_be) = mpsc::channel();
    munkas.render.0.teszt_kaput_beallit(feloldas_be, elert_ki);
    munkas.render(0, 1, kep([20, 40, 60]), "Invert=1;".to_owned(), None);
    elert_be
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| hiba.to_string())?;
    munkas.render(0, 2, kep([60, 40, 20]), "bw=1;".to_owned(), None);
    kep_gorbe_nelkul(&be, 2)?;
    kovetkezo_gorbe(&be, 2)?;
    // a régi kérés csak most fejeződik be: legfeljebb a képe jön, a görbéje nem
    let _ = feloldas_ki.send(());
    varj_tetlenre(&munkas)?;
    while let Ok(eredmeny) = be.try_recv() {
        assert!(
            !matches!(eredmeny, Eredmeny::SzerkesztettGorbe { .. }),
            "a régi görbe az új után érkezett"
        );
    }
    Ok(())
}

/// A néző bezárásakor hívott ürítés után a teljes felbontású görbe forrása nem marad a
/// gyorstárban, és a következő görbe újra dekódol (#716).
#[test]
fn bezaraskor_a_gorbe_forrasa_urul_716() -> Result<(), String> {
    let (munkas, be, _tar) = sajat_munkas();
    let ut = picasapy_referencia_fajl("picasapy-hisztogram-nagy/fullres-minta.png")?;
    let eredeti = crate::munkasok::dekodolt_forras(&ut, (692, 456))?;
    let lanc = "unsharp2=1,0.000000;".to_owned();
    munkas.render_kepernyomerettel(0, 1, eredeti.clone(), lanc.clone(), None, (692, 456));
    kep_gorbe_nelkul(&be, 1)?;
    kovetkezo_gorbe(&be, 1)?;
    assert_eq!(
        munkas.render.0.gorbe_forras_merete(),
        Some((4000, 100)),
        "a teljes felbontású forrás nincs a gyorstárban"
    );
    munkas.gorbe_tar_uritese();
    assert_eq!(
        munkas.render.0.gorbe_forras_merete(),
        None,
        "ürítés után a forrás a gyorstárban maradt"
    );
    munkas.render_kepernyomerettel(0, 2, eredeti, lanc, None, (692, 456));
    kep_gorbe_nelkul(&be, 2)?;
    kovetkezo_gorbe(&be, 2)?;
    assert_eq!(munkas.render.0.gorbe_forras_merete(), Some((4000, 100)));
    Ok(())
}
