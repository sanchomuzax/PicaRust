//! Terheléses felületi próba: sok effekt egymásra, a valódi csempékre kattintva (#658).

use super::*;
use crate::effekt_katalogus::ful_csempei;
use crate::HibasavAllapot;

/// Egy lépés képére ennyit vár: a részeredmény-tárral minden lépés egyetlen effekt számolása.
const LEPES_VARAKOZAS: Duration = Duration::from_secs(60);
/// A Visszavonás és az Újra gombja a hisztogramdoboz (#611) fölött, a tizenkét csempés füleken.
const VISSZAVONAS: (f32, f32) = (73.0, 404.0);
const UJRA: (f32, f32) = (210.0, 404.0);

/// Vár, amíg a nagy kép kirajzolt részlete megfelel a feltételnek, és visszaadja.
fn var_nagy_kepre(p: &mut Proba, feltetel: impl Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    let hatarido = Instant::now() + LEPES_VARAKOZAS;
    while Instant::now() < hatarido {
        slint::platform::update_timers_and_animations();
        // a panel előnézete és az Alkalmaz két külön kép: csak a legutolsó kérésé számít
        let szamol = p
            .kezelo
            .szerkeszto_munkas
            .as_ref()
            .is_some_and(|munkas| munkas.render_fut());
        p.kezelo.utem(&p.app);
        let reszlet = nagy_reszlet(&p.rajzol());
        if !szamol && feltetel(&reszlet) {
            return Some(reszlet);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

/// Kattintás, majd az egér elhagyja az ablakot: a gombon maradó egér súgója a kép fölé érne.
fn gombra_kattint(p: &mut Proba, (x, y): (f32, f32)) {
    p.kattint(x, y);
    p.app.window().dispatch_event(WindowEvent::PointerExited);
    slint::platform::update_timers_and_animations();
}

/// Két képrészlet eltérése egy bukás üzenetéhez: az eltérő bájtok száma, helye és nagysága.
fn elteres(mostani: &[u8], vart: &[u8]) -> String {
    let elterok: Vec<(usize, u8)> = mostani
        .iter()
        .zip(vart)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| (i, a.abs_diff(*b)))
        .collect();
    let legnagyobb = elterok.iter().map(|(_, d)| *d).max().unwrap_or(0);
    format!(
        "{} eltérő bájt {} közül, az első és az utolsó helye {:?} és {:?}, a legnagyobb eltérés {legnagyobb}",
        elterok.len(),
        vart.len(),
        elterok.first().map(|(i, _)| i),
        elterok.last().map(|(i, _)| i),
    )
}

/// A csempe valódi kattintása. A paraméteres effekt panelje az alapértékekkel, az Alkalmaz gomb
/// visszahívásával zárul, mert a gomb helye a panel sorainak számától függ. `true`, ha a lánc
/// pontosan a korábbi folytatásaként nőtt.
fn effektet_kattint(p: &mut Proba, sorszam: u32) -> Result<bool, String> {
    let elotte = lanc(p);
    kattint_csempe(p, sorszam);
    var_csempere(p, "a csempe lépése vagy panelje", |p| {
        lanc(p) != elotte || p.app.global::<EffektAllapot>().get_param_panel_nyitva()
    })?;
    if p.app.global::<EffektAllapot>().get_param_panel_nyitva() {
        p.app.global::<EffektAllapot>().invoke_param_alkalmaz();
        p.kezelo.utem(&p.app);
    }
    let utana = lanc(p);
    Ok(utana.len() > elotte.len() && utana.starts_with(&elotte))
}

/// A négy effektfül első kilenc-kilenc csempéje egymás után, ugyanarra a képre: minden lépés után
/// megváltozik a nagy kép. A három tizenkét csempés fülön minden harmadik lépés után a
/// Visszavonás az előző képet, az Újra az újat adja vissza, két visszavont lépés helyére pedig
/// más effekt kerül. A görgethető hatodik fülön a gombok helyén csempe áll, ott csak effekt jön.
#[test]
fn terheles_harmincnal_tobb_effekt_valodi_csempekattintassal_es_visszavonassal_658(
) -> Result<(), String> {
    let (alap, foto) = egy_kepes_album("658-csempek")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let kepek = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        let kezdo = kivagas(&minta(), 0, 0);
        let mut elozo = var_nagy_kepre(&mut p, |kep| kep == kezdo.as_slice())
            .ok_or("a megnyitott kép nem rajzolódott ki")?;
        let mut hibak = Vec::new();
        let (mut effektek, mut visszavonasok, mut ujrak) = (0_usize, 0_usize, 0_usize);
        for ful in 2..=5 {
            fulre(&mut p, ful)?;
            for sorszam in 0..9_u32 {
                let nev = ful_csempei(ful)
                    .get(sorszam as usize)
                    .map_or("ismeretlen", |csempe| csempe.alap.kulcs);
                let lanc_elotte = lanc(&p);
                if !effektet_kattint(&mut p, sorszam)? {
                    hibak.push(format!("{nev}: a kattintás nem adott új lépést"));
                    continue;
                }
                effektek += 1;
                let lanc_utana = lanc(&p);
                let Some(uj) = var_nagy_kepre(&mut p, |kep| kep != elozo.as_slice()) else {
                    hibak.push(format!(
                        "{nev} ({effektek}. effekt): a nagy kép nem változott"
                    ));
                    continue;
                };
                if effektek % 3 != 0 || ful == 5 {
                    elozo = uj;
                    continue;
                }
                gombra_kattint(&mut p, VISSZAVONAS);
                visszavonasok += 1;
                if lanc(&p) != lanc_elotte
                    || var_nagy_kepre(&mut p, |kep| kep == elozo.as_slice()).is_none()
                {
                    hibak.push(format!("{nev}: a Visszavonás nem az előző képet adta"));
                }
                if effektek % 12 == 0 {
                    // a visszavont lépés visszavonva marad: a következő effekt a helyére kerül
                    continue;
                }
                gombra_kattint(&mut p, UJRA);
                ujrak += 1;
                if lanc(&p) != lanc_utana
                    || var_nagy_kepre(&mut p, |kep| kep == uj.as_slice()).is_none()
                {
                    hibak.push(format!(
                        "{nev}: az Újra nem az effektes képet adta (a lánc {}; {})",
                        if lanc(&p) == lanc_utana {
                            "jó"
                        } else {
                            "más"
                        },
                        elteres(&nagy_reszlet(&p.rajzol()), &uj),
                    ));
                }
                elozo = uj;
            }
        }
        let vegso = lanc(&p);
        let a_kepen = vegso.split(';').filter(|tag| !tag.is_empty()).count();
        var_csempere(&mut p, "a teljes lánc az ini-ben", |_| {
            std::fs::read_to_string(&ini).is_ok_and(|s| s.contains(&format!("filters={vegso}")))
        })?;
        let hibasav = p.app.global::<HibasavAllapot>().get_szoveg().to_string();
        if !hibasav.is_empty() {
            hibak.push(format!("a hibasáv nem üres: {hibasav}"));
        }
        let sor = format!(
            "TERHELES-658-FELULET {effektek} csempekattintás, {visszavonasok} Visszavonás, \
             {ujrak} Újra, a végső láncban {a_kepen} lépés\n"
        );
        let _ = std::io::stdout().write_all(sor.as_bytes());
        assert!(hibak.is_empty(), "{}", hibak.join("\n"));
        assert!(
            effektek >= 30 && a_kepen >= 30,
            "{effektek} effekt, {a_kepen} lépés"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az ablak szála pánikolt".to_owned())?
}

/// A hibasáv szövege.
fn hibasav(p: &Proba) -> String {
    p.app.global::<HibasavAllapot>().get_szoveg().to_string()
}

/// Egy előnézeti eredmény a felület feldolgozóján át, friss render-sorszámmal.
fn elonezet_erkezik(p: &Proba, kep: Result<RgbImage, String>, figyelmeztetes: Option<&str>) {
    let verzio = p.kezelo.szerkeszto.borrow_mut().render_verzio_novelese();
    let eredmeny = Eredmeny::SzerkesztoKep {
        id: 0,
        verzio,
        kep: kep.map(Into::into),
        figyelmeztetes: figyelmeztetes.map(str::to_owned),
        hisztogram: None,
    };
    let _ = crate::felulet::nezo_felulet::feldolgoz_eredmenyt(
        &p.app,
        &p.kezelo.allapot,
        &p.kezelo.szerkeszto,
        None,
        eredmeny,
    );
}

/// A képre nem került lépés a megnyitáskor előnézeti üzenetet kap, nem "olvasási hiba" szöveget;
/// a következő hibátlan kép eltünteti a sávot, a hibás vágás és a leállt számolás is ide kerül,
/// más forrású üzenetet (például mentési hibát) viszont a kész kép nem töröl (#658).
#[test]
fn a_kimaradt_lepes_elonezeti_uzenet_es_a_hibatlan_kep_eltunteti_658() -> Result<(), String> {
    const ELOTAG: &str = "Szerkesztési előnézet: ";
    let (alap, foto) = egy_kepes_album("658-hibasav")?;
    let album = alap.0.join("album");
    crate::szerkeszto::filters_mentese(
        &album.join(".picasa.ini"),
        "kep.png",
        "Boost=1,hibas;Invert=1;",
        None,
    )
    .map_err(|hiba| hiba.to_string())?;
    let kepek = vec![foto];
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &kepek)?;
        megnyit(&mut p)?;
        let megnyitaskor = hibasav(&p);
        let nev = crate::szerkeszto::muvelet_neve("boost");
        assert!(
            megnyitaskor.starts_with(&format!("{ELOTAG}nem került a képre: {nev} (")),
            "{megnyitaskor}"
        );
        assert!(!megnyitaskor.contains("olvasási hiba"), "{megnyitaskor}");

        // a hibátlan új kép után a sáv eltűnik
        let kep = RgbImage::from_pixel(40, 30, Rgb([10, 200, 10]));
        elonezet_erkezik(&p, Ok(kep.clone()), None);
        assert_eq!(hibasav(&p), "");

        // a kimaradt vágás a képpel együtt érkezik, és a következő hibátlan kép ezt is törli
        let vagas = "nem került a képre: Vágás (üres vágási téglalap)";
        elonezet_erkezik(&p, Ok(kep.clone()), Some(vagas));
        assert_eq!(hibasav(&p), format!("{ELOTAG}{vagas}"));
        elonezet_erkezik(&p, Ok(kep.clone()), None);
        assert_eq!(hibasav(&p), "");

        // a leállt számolás a mentési hiba ablakát nyitja, és az előző üzenet sem marad a
        // hibasávon (#931)
        elonezet_erkezik(&p, Ok(kep.clone()), Some(vagas));
        elonezet_erkezik(&p, Err("a számolás váratlanul leállt".to_owned()), None);
        assert_eq!(hibasav(&p), "");
        assert_eq!(
            p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak(),
            2,
            "a mentési hiba ablaka"
        );
        p.billentyu(Key::Escape);
        assert_eq!(p.app.global::<crate::FigyelmeztetoAllapot>().get_ablak(), 0);
        elonezet_erkezik(&p, Ok(kep.clone()), None);
        assert_eq!(hibasav(&p), "");

        // más forrású üzenetet a kész kép nem töröl
        let mentes = "A mentés nem sikerült";
        p.app.global::<HibasavAllapot>().set_szoveg(mentes.into());
        elonezet_erkezik(&p, Ok(kep), None);
        assert_eq!(hibasav(&p), mentes);
        Ok(())
    })
    .join()
    .map_err(|_| "az ablak szála pánikolt".to_owned())?
}
