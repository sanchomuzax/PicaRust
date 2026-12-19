//! A késői pipettaminta valódi eseményes próbái (#551, az 1. bukás javítása). A háttérszál valódi
//! válaszát a próba kiveszi a csatornából, közben műveletet végez, és csak utána kézbesíti: így
//! pontosan az a helyzet áll elő, amikor a mérés közben visszavonnak vagy fület váltanak.

use super::*;

/// A pipetta bekapcsolása és a kattintás a nagy képre. A kattintás után NEM pumpálja az
/// eseményeket, hanem kiveszi a háttérszál válaszát a csatornából, és visszaadja: a kézbesítés
/// idejét a próba dönti el. A közben érkező többi eredményt (kép, mentés) feldolgozza.
fn kimert_minta(p: &mut Proba, nx: f32, ny: f32) -> Result<Eredmeny, String> {
    p.kattint(PIPETTA_GOMB.0, PIPETTA_GOMB.1);
    assert!(p.app.global::<FinomAllapot>().get_pipetta_aktiv());
    let _ = p.rajzol();
    let (x, y) = kep_pont(nx, ny);
    let pos = LogicalPosition::new(x, y);
    let ablak = p.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: pos });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: pos,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: pos,
        button: PointerEventButton::Left,
    });
    let hatarido = Instant::now() + VARAKOZAS;
    loop {
        let maradek = hatarido.saturating_duration_since(Instant::now());
        if maradek.is_zero() {
            return Err("a pipetta mintaválasza nem érkezett meg".to_owned());
        }
        let eredmeny = p
            .kezelo
            .be
            .recv_timeout(maradek)
            .map_err(|h| h.to_string())?;
        if matches!(&eredmeny, Eredmeny::SzerkesztoMinta { minta: Some(_), .. }) {
            return Ok(eredmeny);
        }
        p.kezelo.egy_eredmeny(&p.app, eredmeny);
    }
}

/// A szerkesztő állapota a késői válasz előtt és után: a lánc, a Visszavonás-verem és a
/// megjelenített kép verziója nem változhat.
struct Pillanatkep {
    lanc: String,
    visszavonhato: bool,
    verzio: u64,
}

fn pillanatkep(p: &Proba) -> Pillanatkep {
    let szerkeszto = p.kezelo.szerkeszto.borrow();
    Pillanatkep {
        lanc: szerkeszto.lanc().to_owned(),
        visszavonhato: szerkeszto.visszavonhato(),
        verzio: szerkeszto.verzio(),
    }
}

fn valtozatlan(p: &Proba, elotte: &Pillanatkep, mi: &str) {
    let utana = pillanatkep(p);
    assert_eq!(utana.lanc, elotte.lanc, "{mi}: a lánc megváltozott");
    assert_eq!(
        utana.visszavonhato, elotte.visszavonhato,
        "{mi}: a Visszavonás-verem megváltozott"
    );
    assert_eq!(
        utana.verzio, elotte.verzio,
        "{mi}: a kép új állapotot kapott"
    );
    assert!(
        p.kezelo.szerkeszto.borrow().finom_semleges_szin().is_none(),
        "{mi}: a késői minta színt írt a láncba"
    );
}

#[test]
fn finomhangolas_a_keso_pipetta_minta_visszavonas_utan_nem_modositja_a_kepet() -> Result<(), String>
{
    let (alap, foto) = jpg_album("551-keso-minta-visszavonas")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        // nyitott látogatás: a pipetta kérése a látogatás ELŐTTI, üres láncot kapja alapul
        huz_csuszkat(&mut p, FILL_Y, 0.5);
        assert_ne!(lanc(&p), "");
        let kes = kimert_minta(&mut p, 0.5, 0.5)?;

        // a mérés közben visszavonják a látogatást: a lánc pontosan az üres alapra áll vissza
        p.kattint(VISSZAVONAS.0, VISSZAVONAS.1);
        assert_eq!(lanc(&p), "");
        let elotte = pillanatkep(&p);
        assert!(!elotte.visszavonhato);

        p.kezelo.egy_eredmeny(&p.app, kes);
        valtozatlan(&p, &elotte, "visszavonás után a késői minta");
        mentve(&mut p, &foto.ut, "kep.jpg", "")
    })
}

#[test]
fn finomhangolas_a_keso_pipetta_minta_fulvaltas_utan_nem_modositja_a_kepet() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-keso-minta-fulvaltas")?;
    let album = alap.0.join("album");
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        let kes = kimert_minta(&mut p, 0.5, 0.5)?;

        // a mérés közben fület váltanak: a lánc üres marad, az alap tehát ugyanaz
        p.kattint(FUL_GYAKORI.0, FUL_GYAKORI.1);
        assert_eq!(ful(&p), 0);
        let elotte = pillanatkep(&p);

        p.kezelo.egy_eredmeny(&p.app, kes);
        valtozatlan(&p, &elotte, "fülváltás után a késői minta");
        Ok(())
    })
}

#[test]
fn finomhangolas_ket_pipetta_kattintasnal_az_utolso_minta_ervenyes() -> Result<(), String> {
    let (alap, foto) = jpg_album("551-keso-minta-ket-kattintas")?;
    let album = alap.0.join("album");
    let kozep = picasapy_lanc("pipetta-kozep-1")?;
    let masik = picasapy_lanc("pipetta-masik-1")?;
    szerkesztes_szal(move || {
        let mut p = Proba::uj(&album, std::slice::from_ref(&foto))?;
        hangolasra(&mut p)?;
        let elso = kimert_minta(&mut p, 0.5, 0.5)?;
        let utolso = kimert_minta(&mut p, 0.31, 0.77)?;
        let elotte = pillanatkep(&p);

        // a korábbi kattintás későn érkező mintája már nem érvényes
        p.kezelo.egy_eredmeny(&p.app, elso);
        valtozatlan(&p, &elotte, "a korábbi kattintás mintája");

        // az utolsó kattintás mintája érvényes, tehát a szűrés nem mindent dob el
        p.kezelo.egy_eredmeny(&p.app, utolso);
        assert_eq!(lanc(&p), masik);
        assert_ne!(masik, kozep, "a két pont két különböző színt ad");
        mentve(&mut p, &foto.ut, "kep.jpg", &masik)
    })
}
