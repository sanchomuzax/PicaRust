//! A kép helyi menüjének sorba állása mappaáthelyezés alatt (#1090): Új album...,
//! csillagozás, albumhoz adás, albumból kivétel és háttérkép valódi menükattintással.

use super::*;
use crate::felulet_generalt::{BeallitasokAllapot, HatterkepAllapot};
use crate::{HelyiMenuAllapot, UjMappaAllapot};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, SharedString};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(in crate::felulet::athelyezes_felulet::mappa_felulet) fn album_ini_ir(
    forras: &Path,
    b_is: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut tartalom = String::from(
        "[.album:alb1]\r\nname=Nyári album\r\ntoken=alb1\r\n[c.jpg]\r\nalbums=alb1\r\n",
    );
    if b_is {
        tartalom.push_str("[b.jpg]\r\nalbums=alb1\r\n");
    }
    tartalom.push_str("[a.jpg]\r\nalbums=alb1\r\n");
    fs::write(forras.join(".picasa.ini"), tartalom)?;
    Ok(())
}

pub(in crate::felulet::athelyezes_felulet::mappa_felulet) fn albumokkal_feltolt(k: &mut Kornyezet) {
    let iro = k.p.kezelo.oldalsav_kezelo.borrow().iro.clone();
    crate::felulet::albumtagsag_felulet::bekot(
        &k.p.app,
        std::rc::Rc::clone(&k.p.kezelo.allapot),
        k.p.kezelo.felulet_ki.clone(),
        iro,
    );
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let mut forras = AlbumForras::uj_gyokerrel(&k.gyorstar, &k.gyoker);
    let (_, lista, _) = forras.olvas(&mappak);
    let mut oldalsav = k.p.kezelo.oldalsav_kezelo.borrow_mut();
    oldalsav.albumok.alkalmaz(&k.p.app, lista);
    k.p.app.set_albumok(slint::ModelRc::from(std::rc::Rc::clone(
        &oldalsav.albumok.lista,
    )));
}

fn jobb_blokkolo_athelyezes(
    k: &mut Kornyezet,
    forras: &Path,
    elso: Option<PathBuf>,
) -> Result<mpsc::Sender<()>, Box<dyn std::error::Error>> {
    use std::sync::{Arc, Mutex};
    let ((nyitva_ki, nyitva), (valasz_ki, valasz)) = (mpsc::channel(), mpsc::channel::<()>());
    let valasz = Mutex::new(valasz);
    let szamlalo = Arc::new(Mutex::new(0usize));
    k.p.kezelo.athelyezes.mappa_valaszto = Some(Arc::new(move |_: &str, _: &str| {
        let mut db = szamlalo.lock().map_err(|_| "mérgezett zár")?;
        *db += 1;
        if *db > 1 {
            return Ok(None);
        }
        drop(db);
        nyitva_ki.send(()).map_err(|hiba| hiba.to_string())?;
        let valasz: &Mutex<mpsc::Receiver<()>> = &valasz;
        let _ = valasz.lock().map_err(|_| "mérgezett zár")?.recv();
        Ok(elso.clone())
    }));
    helyi_athelyezes(k, forras)?;
    utem(k);
    nyitva.recv_timeout(Duration::from_secs(5))?;
    Ok(valasz_ki)
}

pub(in crate::felulet::athelyezes_felulet::mappa_felulet) fn ini_olvas(mappa: &Path) -> String {
    fs::read_to_string(mappa.join(".picasa.ini")).unwrap_or_default()
}

/// Egy kép saját szakasza: a többi kép és az album sorai nem számítanak bele.
fn kep_szakasza(ini: &str, nev: &str) -> String {
    ini.lines()
        .skip_while(|sor| *sor != format!("[{nev}]"))
        .skip(1)
        .take_while(|sor| !sor.starts_with('['))
        .map(|sor| format!("{sor}\n"))
        .collect()
}

fn hatterkep_beallit(k: &mut Kornyezet) -> PathBuf {
    let kepek = k.gyoker.parent().unwrap_or(&k.gyoker).join("Kepek");
    let _ = fs::create_dir_all(&kepek);
    k.p.kezelo.athelyezes.hatterkep_kepek = Some(kepek.clone());
    k.p.kezelo.athelyezes.hatterkep_beallito = Some(|_| Some("gsettings"));
    kepek
        .join("Picasa")
        .join("Hátterek")
        .join("picasabackground.bmp")
}

/// Jobb kattintás a megadott kép cellájának közepén: megnyitja és kirajzolja a kép helyi menüjét.
fn kep_helyi_nyit(k: &mut Kornyezet, ut: &Path) -> Eredmeny {
    let id_szam = id(k, ut)?;
    let (x, y) = k.p.cella_kozepe(id_szam)?;
    k.p.menupontok.borrow_mut().retain(|m| m.0 == -1);
    let hely = LogicalPosition::new(x, y);
    let ablak = k.p.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    utem(k);
    utem(k);
    k.p.menut_rajzol();
    Ok(())
}

/// A megnyitott helyi menü egyik tételének valódi kattintása (almenün keresztül is).
pub(in crate::felulet::athelyezes_felulet::mappa_felulet) fn kep_helyi_tetel(
    k: &mut Kornyezet,
    ut: &Path,
    almenu: Option<&str>,
    tetel: &str,
) -> Eredmeny {
    kep_helyi_nyit(k, ut)?;
    if let Some(szulo) = almenu {
        k.nyitott_tetel(szulo)?;
        k.p.menut_rajzol();
    }
    k.nyitott_tetel(tetel)?;
    utem(k);
    Ok(())
}

fn hatterkep_menu_kattintas(k: &mut Kornyezet) -> Eredmeny {
    k.p.menupont_kattintas("menuCreateRoot", "menuCreateWallpaper")?;
    utem(k);
    Ok(())
}

fn szoveg_gepel(k: &mut Kornyezet, szoveg: &str) {
    let ablak = k.p.app.window();
    for ch in szoveg.chars() {
        let s: SharedString = ch.to_string().into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: s.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: s });
    }
    utem(k);
}

/// Az `album_kivetel_kerdes` megerősítő ablak Igen gombjának középpontja a képernyő magasságából.
fn kivetel_igen_pont(magas: u32) -> (f32, f32) {
    let y = (magas as f32 - 680.0) / 2.0 + 389.0;
    (486.0, y)
}

/// A `hatterkep.slint` megerősítő ablak "Háttérkép beállítása" gombjának közepe.
fn hatterkep_igen_pont(magas: u32) -> (f32, f32) {
    let lap_x = ((1000.0_f32 - 332.0) / 2.0).floor();
    let lap_y = ((magas as f32 - 116.0) / 2.0).floor() - 19.0;
    (
        lap_x + 138.0 + 133.0 / 2.0,
        lap_y + 116.0 - 35.0 + 29.0 / 2.0,
    )
}

fn ket_ablakmagassagos_proba(magas: u32) -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        let forras = gyoker.join("Nyári képek");
        kep(&forras.join("a.jpg"))?;
        kep(&forras.join("b.jpg"))?;
        kep(&forras.join("c.jpg"))?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))?;
        kep(&gyoker.join("Évek").join("2024").join("x.jpg"))
    })?;
    k.p.ablak.set_size(PhysicalSize::new(1000, magas));
    k.p.kezelo.atmeretezes(&k.p.app);
    utem(&mut k);

    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    fs::write(
        forras.join(".picasa.ini"),
        "[.album:alb1]\r\nname=Nyári album\r\ntoken=alb1\r\n[c.jpg]\r\nalbums=alb1\r\n",
    )?;
    let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
        &k.p.app,
        &k.p.kezelo,
        &k.gyorstar,
    );
    albumokkal_feltolt(&mut k);
    let bmp = hatterkep_beallit(&mut k);
    let _torles = torlest_bekot(&k, None);

    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;

    // Választó alatt minden kérés elutasítódik foglalt üzenettel, nem ír és nem nyit ablakot
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToStarredPhotos",
    )?;
    assert_eq!(hibasav(&mut k), FOGLALT, "csillag választó alatt");
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToAlbumItem_alb1",
    )?;
    assert_eq!(hibasav(&mut k), FOGLALT, "albumhoz adás választó alatt");
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuNewAlbum",
    )?;
    assert_eq!(hibasav(&mut k), FOGLALT, "új album választó alatt");
    hatterkep_menu_kattintas(&mut k)?;
    assert_eq!(hibasav(&mut k), FOGLALT, "háttérkép választó alatt");
    assert!(sor_ures(&k), "választó alatt nincs sor");

    // Mozgatás alatt valódi menükattintással sorba állnak
    mozgatas_szakasz(&k);
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToStarredPhotos",
    )?;
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToAlbumItem_alb1",
    )?;
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuNewAlbum",
    )?;
    hatterkep_menu_kattintas(&mut k)?;
    assert_eq!(hibasav(&mut k), "", "mozgatás alatt nincs foglalt üzenet");
    assert_eq!(sor_hossz(&k), 4, "mind a négy kérés sorban áll");

    // Áthelyezés alatt a .picasa.ini nem módosul, és párbeszéd sem nyílik
    std::thread::sleep(Duration::from_millis(80));
    utem(&mut k);
    let ini_alatta = ini_olvas(&forras);
    assert!(
        !ini_alatta.contains("star=yes") && !ini_alatta.contains("[a.jpg]"),
        "az áthelyezés alatt nem írhat a forrásba: {ini_alatta}"
    );
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    assert!(!k.p.app.global::<HatterkepAllapot>().get_nyitva());
    assert!(!bmp.exists());

    // Más képre váltunk: a sorba állt műveletek a saját rögzített képükkel fussanak le
    let x = k.mappa("Évek").join("2024").join("x.jpg");
    kijelolt(&mut k, &x)?;

    // Áthelyezés befejezése
    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("az áthelyezés után az új album ablak nyílik", |k| {
        uj.is_dir() && k.lap() == AthelyezesLap::UjMappa
    })?;

    // Addigra a csillag és az albumhoz adás már lefutott az új helyen
    let ini_kozben = kep_szakasza(&ini_olvas(&uj), "a.jpg");
    assert!(
        ini_kozben.contains("star=yes"),
        "csillag lefutott: {ini_kozben}"
    );
    assert!(
        ini_kozben.contains("albums=alb1"),
        "albumhoz adás lefutott: {ini_kozben}"
    );
    assert!(
        k.p.app.global::<UjMappaAllapot>().get_album_mod(),
        "album módban nyílt meg"
    );

    // Az Új album elfogadása Enterrel
    szoveg_gepel(&mut k, "Sor");
    billentyu(&k, Key::Return);
    k.var("a háttérkép megerősítő ablak nyílik", |k| {
        k.p.app.global::<HatterkepAllapot>().get_nyitva()
    })?;

    // A Háttérkép elfogadása valódi kattintással
    let (hx, hy) = hatterkep_igen_pont(magas);
    k.p.kattint(hx, hy, &[]);
    k.var("a háttérkép BMP elkészül és a sor kiürül", |k| {
        bmp.is_file() && sor_ures(k) && k.p.kezelo.athelyezes.hatterkep_fut.is_none()
    })?;

    let vegso_ini = ini_olvas(&uj);
    assert!(
        kep_szakasza(&vegso_ini, "b.jpg").is_empty(),
        "a másik kép nem kaphatott jelet: {vegso_ini}"
    );
    let vegso_ini = kep_szakasza(&vegso_ini, "a.jpg");
    assert!(vegso_ini.contains("star=yes"), "{vegso_ini}");
    assert!(
        vegso_ini.contains("albums=alb1,"),
        "mindkét album tagja: {vegso_ini}"
    );
    assert!(!forras.exists(), "a régi mappa már nem létezik");
    assert!(!k.mappa("Évek").join("2024").join(".picasa.ini").exists());
    Ok(())
}

#[test]
fn a_kepmenu_ot_muvelete_valodi_kattintassal_sorba_all_es_utana_lefut() -> Eredmeny {
    for magas in [675_u32, 680, 685] {
        kulon_szalon(move || ket_ablakmagassagos_proba(magas))?;
    }
    Ok(())
}

fn kivetel_proba(magas: u32) -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        let forras = gyoker.join("Nyári képek");
        kep(&forras.join("a.jpg"))?;
        kep(&forras.join("b.jpg"))?;
        kep(&forras.join("c.jpg"))?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))
    })?;
    k.p.ablak.set_size(PhysicalSize::new(1000, magas));
    k.p.kezelo.atmeretezes(&k.p.app);
    utem(&mut k);

    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    album_ini_ir(&forras, true)?;
    albumokkal_feltolt(&mut k);
    let _torles = torlest_bekot(&k, None);

    // Album-nézetbe lépünk az alb1 albumban
    kuld(&k, FeluletiEsemeny::AlbumValasztva("alb1".into()))?;
    utem(&mut k);
    assert_eq!(k.p.app.get_aktiv_album(), "alb1");

    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = jobb_blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()))?;
    assert_eq!(k.p.app.get_aktiv_album(), "alb1");

    // Választó alatt foglalt üzenet, nem nyílik megerősítő ablak
    kep_helyi_tetel(&mut k, &a, None, "contextMenuRemoveFromAlbum")?;
    assert_eq!(hibasav(&mut k), FOGLALT, "kivétel választó alatt");
    assert!(!k
        .p
        .app
        .global::<HelyiMenuAllapot>()
        .get_album_kivetel_kerdes());
    assert!(sor_ures(&k));

    // Mozgatás alatt valódi menükattintással sorba áll, mögötte F2 vár
    mozgatas_szakasz(&k);
    kep_helyi_tetel(&mut k, &a, None, "contextMenuRemoveFromAlbum")?;
    assert!(!k
        .p
        .app
        .global::<HelyiMenuAllapot>()
        .get_album_kivetel_kerdes());
    let b = forras.join("b.jpg");
    kijelolt(&mut k, &b)?;
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 2, "kivétel és F2 vár a sorban");
    assert!(ini_olvas(&forras).contains("[a.jpg]"), "még nem írhat");

    // Áthelyezés vége -> megnyílik a megerősítő ablak, az F2 még vár rá
    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("az albumból kivétel megerősítése megnyílik", |k| {
        k.p.app
            .global::<HelyiMenuAllapot>()
            .get_album_kivetel_kerdes()
    })?;
    assert_ne!(k.lap(), AthelyezesLap::Atnevezes, "az F2 a kivételre vár");

    // Valódi kattintás az Igen gombra
    let (kx, ky) = kivetel_igen_pont(magas);
    k.p.kattint(kx, ky, &[]);
    k.var("a kivétel lefut és az F2 megnyílik", |k| {
        k.lap() == AthelyezesLap::Atnevezes && !ini_olvas(&uj).contains("[a.jpg]")
    })?;
    assert!(ini_olvas(&uj).contains("[b.jpg]\r\nalbums=alb1"));
    assert!(!forras.exists());
    Ok(())
}

#[test]
fn az_albumbol_kivetel_valodi_kattintassal_sorba_all_es_utana_lefut() -> Eredmeny {
    for magas in [675_u32, 680, 685] {
        kulon_szalon(move || kivetel_proba(magas))?;
    }
    Ok(())
}

#[test]
fn a_sorban_torles_utan_elmarado_es_kerdes_nelkuli_es_megse_esetek() -> Eredmeny {
    // 1. Delete után a következő csillag, albumhoz adás, új album, háttérkép elmarad
    let mut k = Kornyezet::felepitve(|gyoker| {
        let forras = gyoker.join("Nyári képek");
        kep(&forras.join("a.jpg"))?;
        kep(&forras.join("b.jpg"))?;
        kep(&forras.join("c.jpg"))?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))
    })?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    fs::write(
        forras.join(".picasa.ini"),
        "[.album:alb1]\r\nname=Nyári album\r\ntoken=alb1\r\n[c.jpg]\r\nalbums=alb1\r\n",
    )?;
    let _orles_orzo = torlest_bekot(&k, None);
    let _csop_orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
        &k.p.app,
        &k.p.kezelo,
        &k.gyorstar,
    );
    albumokkal_feltolt(&mut k);
    let bmp = hatterkep_beallit(&mut k);

    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    billentyu(&k, Key::Delete);
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToStarredPhotos",
    )?;
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToAlbumItem_alb1",
    )?;
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuNewAlbum",
    )?;
    hatterkep_menu_kattintas(&mut k)?;
    assert_eq!(sor_hossz(&k), 5);
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_torles_valasz(1);
    k.var("a sor elmaradókkal kiürül", sor_ures)?;
    assert_eq!(hibasav(&mut k), ELMARADT);
    let uj = masik.join("Nyári képek");
    assert!(!uj.join("a.jpg").exists());
    assert!(!ini_olvas(&uj).contains("star=yes"));
    assert!(!bmp.exists());

    // 2. Kérdés nélküli albumból kivétel + Mégse ág
    kulon_szalon(move || {
        let mut k = Kornyezet::felepitve(|gyoker| {
            let forras = gyoker.join("Nyári képek");
            kep(&forras.join("a.jpg"))?;
            kep(&forras.join("b.jpg"))?;
            kep(&forras.join("c.jpg"))?;
            kep(&gyoker.join("Cél mappa").join("z.jpg"))
        })?;
        let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
        album_ini_ir(&forras, true)?;
        albumokkal_feltolt(&mut k);
        let _torles = torlest_bekot(&k, None);
        kuld(&k, FeluletiEsemeny::AlbumValasztva("alb1".into()))?;
        utem(&mut k);

        let a = forras.join("a.jpg");
        let b = forras.join("b.jpg");
        kijelolt(&mut k, &a)?;
        let valasz = jobb_blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()))?;
        mozgatas_szakasz(&k);
        // Először megerősítéses kivétel a-ra, amit majd Mégse-vel elvetünk, utána kérdés nélküli b-re
        kep_helyi_tetel(&mut k, &a, None, "contextMenuRemoveFromAlbum")?;
        kijelolt(&mut k, &b)?;
        k.p.app
            .global::<BeallitasokAllapot>()
            .set_album_kivetel_kerdes_nelkul(true);
        // a tálca kérése és a kérdés nélküli kivétel az albumból is sorba áll
        kep_helyi_tetel(&mut k, &b, None, "contextMenuRemoveFromAlbum")?;
        k.p.app
            .global::<BeallitasokAllapot>()
            .set_album_kivetel_kerdes_nelkul(false);
        assert_eq!(sor_hossz(&k), 2);
        valasz.send(())?;
        let uj = masik.join("Nyári képek");
        k.var("az első kivétel megerősítése nyílik", |k| {
            k.p.app
                .global::<HelyiMenuAllapot>()
                .get_album_kivetel_kerdes()
        })?;
        k.p.app
            .global::<HelyiMenuAllapot>()
            .invoke_album_kivetel_valasz(false, false);
        k.var(
            "a második kivétel Mégse után kérdés nélkül lefut",
            |k| sor_ures(k) && !ini_olvas(&uj).contains("[b.jpg]"),
        )?;
        assert!(ini_olvas(&uj).contains("[a.jpg]\r\nalbums=alb1"));
        Ok(())
    })?;
    Ok(())
}

#[test]
fn athelyezes_nelkul_azonnal_futnak_a_kepmenu_muveletei() -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        let forras = gyoker.join("Nyári képek");
        kep(&forras.join("a.jpg"))?;
        kep(&forras.join("b.jpg"))?;
        kep(&forras.join("c.jpg"))
    })?;
    let forras = k.mappa("Nyári képek");
    fs::write(
        forras.join(".picasa.ini"),
        "[.album:alb1]\r\nname=Nyári album\r\ntoken=alb1\r\n[c.jpg]\r\nalbums=alb1\r\n",
    )?;
    let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
        &k.p.app,
        &k.p.kezelo,
        &k.gyorstar,
    );
    albumokkal_feltolt(&mut k);
    let bmp = hatterkep_beallit(&mut k);
    let a = forras.join("a.jpg");

    kijelolt(&mut k, &a)?;
    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToStarredPhotos",
    )?;
    assert!(sor_ures(&k));
    k.var("csillag azonnal megvan", |_| {
        ini_olvas(&forras).contains("star=yes")
    })?;

    kep_helyi_tetel(
        &mut k,
        &a,
        Some("contextMenuAddToAlbum"),
        "contextMenuAddToAlbumItem_alb1",
    )?;
    assert!(sor_ures(&k));
    k.var("albumhoz adás azonnal megvan", |_| {
        kep_szakasza(&ini_olvas(&forras), "a.jpg").contains("albums=alb1")
    })?;

    hatterkep_menu_kattintas(&mut k)?;
    assert!(k.p.app.global::<HatterkepAllapot>().get_nyitva());
    let (hx, hy) = hatterkep_igen_pont(680);
    k.p.kattint(hx, hy, &[]);
    k.var("háttérkép azonnal elkészül", |_| bmp.is_file())?;
    Ok(())
}

#[test]
fn futo_athelyezes_alatt_a_talcas_es_gyorsbillentyus_csillag_sem_ir_a_forrasba() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
        &k.p.app,
        &k.p.kezelo,
        &k.gyorstar,
    );
    let a = forras.join("a.jpg");
    k.p.kezelo
        .csillagok_beallit(std::collections::HashSet::from([a.clone()]));
    let b = forras.join("Al").join("c.jpg");
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    kijelolt(&mut k, &b)?;
    utem(&mut k);
    billentyu(&k, Key::F4);
    kijelolt(&mut k, &a)?;
    kuld(
        &k,
        FeluletiEsemeny::Talca(crate::keptalca::felulet::TalcaEsemeny::Csillag),
    )?;
    utem(&mut k);
    std::thread::sleep(Duration::from_millis(80));
    utem(&mut k);
    assert!(!ini_olvas(&forras.join("Al")).contains("star=yes"));
    assert!(ini_olvas(&forras).contains("star=yes"));
    assert_eq!(sor_hossz(&k), 2);
    valasz.send(())?;
    let uj_al = masik.join("Nyári képek").join("Al");
    let uj = masik.join("Nyári képek");
    k.var("a két csillag lefut", |k| {
        sor_ures(k)
            && ini_olvas(&uj_al).contains("star=yes")
            && !ini_olvas(&uj).contains("star=yes")
    })?;
    Ok(())
}
