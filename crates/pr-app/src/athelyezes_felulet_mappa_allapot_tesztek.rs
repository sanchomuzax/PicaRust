//! A Mappa áthelyezése a futó programban (#937): a program állapota, a háttérszálak és a közben
//! érkező kérések. A próbakörnyezet a `tesztek` modulé.

use super::tesztek::{kep, Kornyezet};
use super::Szakasz;
use crate::albumok_olvasas::AlbumForras;
use crate::belyeg_szerkesztes::{gyorstar_ut, Szerkesztesek};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::lemezen_megkeres::Platform;
use crate::lemezen_megkeres_felulet::{
    bekot_inditoval, bekot_lomtarral, LomtarFuggveny, Orzo, TorlesHiba, ValodiIndito,
};
use crate::munkasok::{Foto, KeresoKeres};
use crate::{AthelyezesAllapot, AthelyezesLap, HibasavAllapot, TarsitasAllapot};
use pr_index::Index;
use pr_thumbs::belyegkep;
use slint::ComponentHandle;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;
pub(super) type Eredmeny = Result<(), Box<dyn std::error::Error>>;
pub(super) const FOGLALT: &str = "Egy másik fájlművelet még tart. Próbáld újra, ha befejeződött.";
pub(super) const ELMARADT: &str = "A sorban álló kérés képei már nincsenek a képtárban.";
const BEOLVASAS: &str = "A képtár beolvasása még tart. Próbáld újra, ha befejeződött.";
/// Csillag, felirat, szerkesztés és albumtagság egy képen.
const SZERKESZTETT_INI: &str = "[Picasa]\r\n[.album:alb937]\r\nname=Kirándulás\r\n\
     token=alb937\r\n[a.jpg]\r\nstar=yes\r\ncaption=Kép\r\nfilters=bw=1;\r\nalbums=alb937\r\n";
/// Az áthelyezés lezárult, a program az új útvonalat mutatja.
pub(super) fn lezarult(k: &Kornyezet, uj_kep: &Path) -> bool {
    matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Nyugalom)
        && k.fotok().iter().any(|ut| ut == uj_kep)
}
pub(super) fn id(k: &Kornyezet, ut: &Path) -> Result<usize, Box<dyn std::error::Error>> {
    let hely = k.fotok().iter().position(|foto| foto == ut);
    hely.ok_or_else(|| format!("nincs {} a képek között", ut.display()).into())
}
pub(super) fn helyi_athelyezes(k: &mut Kornyezet, forras: &Path) -> Eredmeny {
    k.jobb_kattintas_a_soron(forras)?;
    k.nyitott_tetel("folderMenuMoveFolder")
}
#[cfg(unix)]
#[test]
fn a_jelkepes_linken_valasztott_cel_feloldott_uton_jelenik_meg() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let link = k.gyoker.parent().ok_or("nincs szülő")?.join("rövidítés");
    std::os::unix::fs::symlink(&cel, &link)?;
    k.valaszt(&link)?;
    helyi_athelyezes(&mut k, &forras)?;
    let uj = cel.join("Nyári képek");
    k.var("az áthelyezett sor a valódi úton", |k| {
        k.sor(&uj).is_ok()
    })?;
    let fotok = k.fotok();
    assert!(fotok.contains(&uj.join("a.jpg")), "{fotok:?}");
    assert!(!fotok.iter().any(|ut| ut.starts_with(&link)), "{fotok:?}");
    Ok(())
}
/// A program állapota egy szerkesztett, albumban lévő, csillagos, kijelölt képpel; a mappafigyelő
/// és a kereső fut.
fn szerkesztett_kornyezet() -> Result<Kornyezet, Box<dyn std::error::Error>> {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    fs::write(forras.join(".picasa.ini"), SZERKESZTETT_INI)?;
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let mut albumok = AlbumForras::uj_gyokerrel(&k.gyorstar, &k.gyoker);
    let (_, lista, csillagok) = albumok.olvas(&mappak);
    k.p.kezelo.csillagok_beallit(csillagok);
    k.p.kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .alkalmaz(&k.p.app, lista);
    let kuldo = k.p.kezelo.eredmeny_kuldo().clone();
    k.p.kezelo.figyelo_olvasas = crate::felulet::oldalsav_felulet::indit_mappafigyelot(
        k.gyoker.clone(),
        Some(k.gyorstar.clone()),
        Some(k.gyorstar.clone()),
        Default::default(),
        mappak.clone(),
        kuldo,
        Some(albumok),
    );
    k.p.kezelo.inditsd_a_keresot(&k.p.app, &k.gyorstar);
    k.p.kezelo.kereses.borrow_mut().mappak_valtoztak(mappak);
    let kep = forras.join("a.jpg");
    k.var("a felirat az indexből", |k| {
        let allapot = k.p.kezelo.allapot.borrow();
        allapot.felirat_adatok().contains_key(kep.as_os_str())
    })?;
    Ok(k)
}
#[test]
fn athelyezes_utan_a_csillag_a_felirat_a_szerkesztes_az_album_es_a_kijeloles_megmarad() -> Eredmeny
{
    let mut k = szerkesztett_kornyezet()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let uj = cel.join("Nyári képek").join("a.jpg");
    let regi = forras.join("a.jpg");
    let regi_id = id(&k, &regi)?;
    let adat = fs::metadata(&regi)?;
    let foto = Foto {
        ut: regi.clone(),
        meret: adat.len(),
        mtime_ns: pr_scan::modositasi_ido_ns(&adat),
    };
    k.p.kezelo
        .allapot
        .borrow_mut()
        .szerkesztett_erkezett(regi_id, &foto, true);
    k.p.kezelo.kijeloles.kattintas(regi_id, false, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    let szerkesztes = Szerkesztesek::uj().olvas(&regi);
    let uj_foto = Foto {
        ut: uj.clone(),
        ..foto.clone()
    };
    let regi_kulcs = gyorstar_ut(&foto, &k.gyorstar, &szerkesztes);
    let uj_kulcs = gyorstar_ut(&uj_foto, &k.gyorstar, &szerkesztes);
    let sima = belyegkep::gyorstar_ut(&k.gyorstar, &regi, foto.meret, foto.mtime_ns);
    assert_ne!(regi_kulcs, sima, "a lánc a kulcs része");
    fs::create_dir_all(regi_kulcs.parent().ok_or("nincs szülő")?)?;
    fs::write(&regi_kulcs, b"lancos")?;
    k.valaszt(&cel)?;
    helyi_athelyezes(&mut k, &forras)?;
    k.var("az áthelyezés vége", |k| lezarult(k, &uj))?;
    k.var("az album az új úton", |k| {
        let oldalsav = k.p.kezelo.oldalsav_kezelo.borrow();
        oldalsav.albumok.albumlista.tagok("alb937", true) == [uj.clone()]
    })?;
    let uj_id = id(&k, &uj)?;
    let mut allapot = k.p.kezelo.allapot.borrow_mut();
    assert!(allapot.csillag_e(&uj), "a csillag megmarad");
    let felirat = allapot
        .felirat_adatok()
        .get(uj.as_os_str())
        .and_then(|adat| adat.felirat.clone());
    assert_eq!(felirat.as_deref(), Some("Kép"), "a felirat megmarad");
    let cella = allapot.cella(uj_id);
    assert!(cella.szerkesztett, "a szerkesztés megmarad");
    assert!(cella.kijelolt, "a kijelölés megmarad");
    assert_eq!(fs::read(&uj_kulcs)?, b"lancos");
    assert!(!regi_kulcs.exists());
    Ok(())
}
#[test]
fn athelyezes_utan_a_kulso_ini_valtozas_frissiti_a_belyegkepet() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = k.mappa("Cél mappa");
    let uj = cel.join("Nyári képek").join("a.jpg");
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &k.p.kezelo.munkak,
        k.p.kezelo.eredmeny_kuldo(),
        &k.gyorstar,
    );
    let regi_id = id(&k, &forras.join("a.jpg"))?;
    k.var("a megjelenített bélyegkép", |k| {
        k.p.kezelo.allapot.borrow_mut().cella(regi_id).van
    })?;
    k.valaszt(&cel)?;
    helyi_athelyezes(&mut k, &forras)?;
    k.var("az áthelyezés vége", |k| lezarult(k, &uj))?;
    let uj_id = id(&k, &uj)?;
    assert!(!k.p.kezelo.allapot.borrow_mut().cella(uj_id).szerkesztett);
    fs::write(
        uj.with_file_name(".picasa.ini"),
        "[a.jpg]\r\nfilters=bw=1;\r\n",
    )?;
    k.var("a frissített sarokjel", |k| {
        k.p.kezelo.allapot.borrow_mut().cella(uj_id).szerkesztett
    })
}
/// A felbukkanó hibasáv szövege; a következő próbához törli.
pub(super) fn hibasav(k: &mut Kornyezet) -> String {
    utem(k);
    let sav = k.p.app.global::<HibasavAllapot>();
    let szoveg = sav.get_szoveg().to_string();
    sav.set_szoveg(Default::default());
    szoveg
}
use slint::platform::Key;
pub(super) fn billentyu(k: &Kornyezet, gomb: slint::platform::Key) {
    let (ablak, szoveg): (_, slint::SharedString) = (k.p.app.window(), gomb.into());
    ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed {
        text: szoveg.clone(),
    });
    ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text: szoveg });
}
pub(super) fn kijelolt(k: &mut Kornyezet, ut: &Path) -> Eredmeny {
    k.p.kezelo
        .kijeloles
        .kattintas(id(k, ut)?, false, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    Ok(())
}
pub(super) fn torlest_bekot(k: &Kornyezet, lomtar: Option<LomtarFuggveny>) -> Orzo {
    let (app, allapot, ki) = (&k.p.app, &k.p.kezelo.allapot, k.p.kezelo.felulet_ki.clone());
    let (indito, mero) = (Arc::new(ValodiIndito), Some(k.gyoker.join("lomtar-proba")));
    let platform = Platform::futo();
    match lomtar {
        Some(f) => bekot_lomtarral(app, allapot, platform, indito, ki, (mero, f), (None, None)),
        None => bekot_inditoval(app, allapot, platform, indito, ki, mero, (None, None)),
    }
}
pub(super) fn blokkolo_athelyezes(
    k: &mut Kornyezet,
    forras: &Path,
    elso: Option<PathBuf>,
    tobbi: Option<PathBuf>,
) -> Result<mpsc::Sender<()>, Box<dyn std::error::Error>> {
    let ((nyitva_ki, nyitva), (valasz_ki, valasz)) = (mpsc::channel(), mpsc::channel::<()>());
    let valasz = Mutex::new(valasz);
    let szamlalo = Arc::new(Mutex::new(0usize));
    k.p.kezelo.athelyezes.mappa_valaszto = Some(Arc::new(move |_: &str, _: &str| {
        let mut db = szamlalo.lock().map_err(|_| "mérgezett zár")?;
        *db += 1;
        if *db > 1 {
            return Ok(tobbi.clone());
        }
        drop(db);
        nyitva_ki.send(()).map_err(|hiba| hiba.to_string())?;
        let valasz: &Mutex<Receiver<()>> = &valasz;
        let _ = valasz.lock().map_err(|_| "mérgezett zár")?.recv();
        Ok(elso.clone())
    }));
    k.bal_kattintas_a_soron(forras)?;
    k.menusor_athelyezes()?;
    utem(k);
    nyitva.recv_timeout(Duration::from_secs(5))?;
    Ok(valasz_ki)
}
/// Egy próba egy szálon csak egy környezetet nyithat: a továbbiak külön szálon futnak.
pub(super) fn kulon_szalon(proba: impl FnOnce() -> Eredmeny + Send + 'static) -> Eredmeny {
    let szal = std::thread::spawn(move || proba().map_err(|hiba| hiba.to_string()));
    match szal.join() {
        Ok(eredmeny) => eredmeny.map_err(Into::into),
        Err(panik) => std::panic::resume_unwind(panik),
    }
}
pub(super) fn utem(k: &mut Kornyezet) {
    slint::platform::update_timers_and_animations();
    k.p.kezelo.utem(&k.p.app);
}
pub(super) fn sor_ures(k: &Kornyezet) -> bool {
    k.p.kezelo.athelyezes.varakozo.is_empty()
}
pub(super) fn sor_hossz(k: &Kornyezet) -> usize {
    k.p.kezelo.athelyezes.varakozo.len()
}
pub(super) fn lap_var(k: &mut Kornyezet, lap: AthelyezesLap) -> Eredmeny {
    let eredmeny = k.var("a várt lap", |k| k.lap() == lap);
    eredmeny.map_err(|h| format!("{h}: {:?}, sor: {}", k.lap(), sor_hossz(k)).into())
}
pub(super) fn mozgatas_szakasz(k: &Kornyezet) {
    use std::sync::atomic::Ordering::SeqCst;
    k.p.kezelo.athelyezes.mappa_mozgat.store(true, SeqCst);
}
type SorProba = (Kornyezet, PathBuf, PathBuf, Orzo, mpsc::Sender<()>);
fn sor_proba(
    lomtar: Option<LomtarFuggveny>,
    elso: Option<PathBuf>,
) -> Result<SorProba, Box<dyn std::error::Error>> {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let torles = torlest_bekot(&k, lomtar);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, elso, None)?;
    mozgatas_szakasz(&k);
    Ok((k, forras, masik, torles, valasz))
}
/// Lomtár, amely jelzi az indulást, és jelre vár a törléssel.
fn lassu_lomtar() -> (LomtarFuggveny, Receiver<()>, mpsc::Sender<()>) {
    let (indult_ki, indult) = mpsc::channel::<()>();
    let (enged_ki, enged) = mpsc::channel::<()>();
    let enged = Mutex::new(enged);
    let fuggveny: LomtarFuggveny = Arc::new(move |ut, _| {
        let _ = indult_ki.send(());
        let _ = enged
            .lock()
            .map_err(|_| TorlesHiba::Uzenet("zár".into()))?
            .recv();
        fs::remove_file(ut)
            .map(|()| ut.to_path_buf())
            .map_err(|h| TorlesHiba::Uzenet(h.to_string()))
    });
    (fuggveny, indult, enged_ki)
}
fn billentyuk(k: &Kornyezet, gombok: &[Key]) {
    for g in gombok {
        billentyu(k, *g);
    }
}
pub(super) fn kuld(k: &Kornyezet, esemeny: FeluletiEsemeny) -> Eredmeny {
    Ok(k.p.kezelo.felulet_ki.send(esemeny)?)
}
fn torles_indul(k: &mut Kornyezet, valasz: &mpsc::Sender<()>, ertek: i32) -> Eredmeny {
    valasz.send(())?;
    lap_var(k, AthelyezesLap::Megerosites)?;
    let a = k.p.app.global::<AthelyezesAllapot>();
    a.invoke_torles_valasz(ertek);
    Ok(())
}
#[test]
fn a_futo_athelyezes_alatt_kert_muvelet_uzenetet_kap_nem_vesz_el_szotlanul() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, None);
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let kep_id = id(&k, &forras.join("a.jpg"))?;
    let valasz_ki = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    // választó alatt minden művelet foglalt üzenetet kap, egyik sem áll sorba
    billentyu(&k, Key::F2);
    assert_eq!(hibasav(&mut k), FOGLALT, "átnevezés választó alatt");
    k.p.menupont_kattintas("menuFile", "menuFileExport")?;
    assert_eq!(hibasav(&mut k), FOGLALT, "export választó alatt");
    k.p.menupont_kattintas("menuFile", "menuFileMoveToNewFolder")?;
    assert_eq!(hibasav(&mut k), FOGLALT, "új mappa választó alatt");
    billentyu(&k, Key::Delete);
    assert_eq!(hibasav(&mut k), FOGLALT, "törlés választó alatt");
    let ki = k.p.kezelo.felulet_ki.clone();
    ki.send(FeluletiEsemeny::AthelyezesKerelem(kep_id, masik.clone()))?;
    assert_eq!(hibasav(&mut k), FOGLALT, "húzás választó alatt");
    helyi_athelyezes(&mut k, &masik)?;
    assert_eq!(hibasav(&mut k), FOGLALT, "mappaáthelyezés választó alatt");
    assert!(sor_ures(&k), "választó alatt nincs sor");
    mozgatas_szakasz(&k);
    helyi_athelyezes(&mut k, &masik)?;
    billentyu(&k, Key::F2);
    k.p.menupont_kattintas("menuFile", "menuFileExport")?;
    k.p.menupont_kattintas("menuFile", "menuFileMoveToNewFolder")?;
    billentyu(&k, Key::Delete);
    let ki = k.p.kezelo.felulet_ki.clone();
    ki.send(FeluletiEsemeny::AthelyezesKerelem(kep_id, masik.clone()))?;
    ki.send(FeluletiEsemeny::MappaTulajdonsagKerelem(forras.clone()))?;
    ki.send(FeluletiEsemeny::FajlmuveletKerelem(0))?;
    use crate::keptalca::felulet::TalcaEsemeny as T;
    ki.send(FeluletiEsemeny::Talca(T::Athelyezes(
        vec![forras.join("a.jpg")],
        masik.clone(),
    )))?;
    // a húzás a mostani kijelölést viszi, ezért az állítása előtt áll sorba
    assert_eq!(hibasav(&mut k), "", "nincs foglalt üzenet");
    // a tálcás új album a rács sorrendjét rögzíti, nem a kijelölését
    k.p.kezelo.kijeloles.kattintas(kep_id, false, false, None);
    k.p.kezelo
        .kijeloles
        .kattintas(id(&k, &masik.join("z.jpg"))?, true, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    ki.send(FeluletiEsemeny::Talca(T::UjAlbum))?;
    assert_eq!(hibasav(&mut k), "", "nincs foglalt üzenet");
    use FeluletiEsemeny as E;
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(matches!(&sor[0], E::MappaAthelyezesKerelem(_)), "első");
    assert!(matches!(&sor[1], E::AtnevezesKerelemUtak(_)), "második");
    let kep = forras.join("a.jpg");
    assert!(
        matches!(&sor[4], E::TorlesKerelem(u) if *u == [kep.clone()]),
        "törlés"
    );
    assert!(
        matches!(&sor[5], E::AthelyezesKerelemUtak(u, c) if *u == [kep.clone()] && *c == masik),
        "húzás"
    );
    assert!(
        matches!(&sor[6], E::MappaTulajdonsagKerelem(u) if u == &forras),
        "tulajdonság"
    );
    assert!(matches!(&sor[2], E::ExportalasKerelemUtak(u) if *u == [kep.clone()]));
    assert!(matches!(&sor[3], E::UjMappabaUtak(false, u, ..) if *u == [kep.clone()]));
    assert!(matches!(&sor[7], E::FajlmuveletKerelem(0)), "beillesztés");
    assert!(
        matches!(&sor[8], E::AthelyezesKerelemUtak(u, c) if *u == [kep.clone()] && *c == masik)
    );
    assert!(
        matches!(&sor[9], E::TalcaUjAlbumUtak(u, _) if *u == [masik.join("z.jpg"), kep.clone()])
    );
    assert_eq!(sor.len(), 10, "tíz kérés vár");
    valasz_ki.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    let uj = masik.join("Nyári képek");
    let sor = &k.p.kezelo.athelyezes.varakozo;
    assert!(sor.iter().any(
        |e| matches!(e, E::AthelyezesKerelemUtak(u, _) if u.len() == 1 && u[0] == uj.join("a.jpg"))
    ));
    assert!(sor
        .iter()
        .any(|e| matches!(e, E::MappaTulajdonsagKerelem(u) if u == &uj)));
    assert_eq!(
        k.p.kezelo.athelyezes.atnevezendo_eredeti_utak,
        [uj.join("a.jpg")]
    );
    assert_eq!(sor.len(), 8, "a többi kérés sorrendben vár");
    assert!(
        matches!(&sor[0], E::ExportalasKerelemUtak(u) if *u == [uj.join("a.jpg")]),
        "az export a következő, már az új úttal"
    );
    Ok(())
}
#[test]
fn a_sorban_allt_torles_vege_tovabbengedi_a_sort() -> Eredmeny {
    let (lassu, indult, enged_ki) = lassu_lomtar();
    let (mut k, forras, masik, _torles, valasz) = sor_proba(Some(lassu), None)?;
    billentyu(&k, Key::Delete);
    billentyuk(&k, &[Key::Delete, Key::F2]);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "három kérés vár");
    torles_indul(&mut k, &valasz, 1)?;
    indult.recv_timeout(Duration::from_secs(5))?;
    std::thread::sleep(Duration::from_millis(300));
    utem(&mut k);
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "nem nyílik");
    assert!(!sor_ures(&k), "a sor a törlés végére vár");
    enged_ki.send(())?;
    k.var("a sor vége", |k| {
        sor_ures(k) && !k.p.kezelo.athelyezes.varakozo_fut
    })?;
    assert!(!forras.join("a.jpg").exists(), "az első Delete törölt");
    assert!(masik.join("z.jpg").is_file(), "a kép marad");
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "nem nyílt másikra");
    assert_eq!(hibasav(&mut k), ELMARADT, "az elmaradt kérés üzenetet kap");
    Ok(())
}
#[test]
fn a_sorban_allt_torles_megse_valasza_tovabbengedi_a_sort() -> Eredmeny {
    let (mut k, forras, _masik, _torles, valasz) = sor_proba(None, None)?;
    billentyuk(&k, &[Key::Delete, Key::F2]);
    utem(&mut k);
    torles_indul(&mut k, &valasz, 0)?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    assert!(forras.join("a.jpg").is_file(), "Mégse után a kép marad");
    Ok(())
}
#[test]
fn a_sorban_allt_torles_hibaja_az_ablak_bezarasa_utan_engedi_tovabb_a_sort() -> Eredmeny {
    let lomtar: LomtarFuggveny = Arc::new(|_, _| Err(TorlesHiba::Uzenet("próba hiba".into())));
    let (mut k, forras, _masik, _torles, valasz) = sor_proba(Some(lomtar), None)?;
    billentyuk(&k, &[Key::Delete, Key::F2]);
    utem(&mut k);
    torles_indul(&mut k, &valasz, 1)?;
    k.var("a hibaablak", |k| {
        !k.p.app.global::<TarsitasAllapot>().get_hiba().is_empty()
    })?;
    assert_eq!(k.lap(), AthelyezesLap::Nincs, "a sor a hibaablak alatt vár");
    k.p.app
        .global::<TarsitasAllapot>()
        .set_hiba(Default::default());
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    assert!(forras.join("a.jpg").is_file(), "hiba után a kép marad");
    Ok(())
}
#[cfg(unix)]
fn link_cel_hibaja(nev: &str, cel_nev: Option<&str>, vart: &str) -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let cel = match cel_nev {
        None => forras.clone(),
        Some("") => k.gyoker.clone(),
        Some(al) => forras.join(al),
    };
    let link = k.gyoker.parent().ok_or("nincs szülő")?.join(nev);
    std::os::unix::fs::symlink(&cel, &link)?;
    k.valaszt(&link)?;
    helyi_athelyezes(&mut k, &forras)?;
    k.var("a hibaablak", |k| k.lap() == crate::AthelyezesLap::Hiba)?;
    assert_eq!(k.hibaszoveg(), vart, "{nev}");
    assert!(forras.join("a.jpg").is_file(), "a forrás sértetlen: {nev}");
    Ok(())
}
#[cfg(unix)]
#[test]
fn a_forrasra_es_a_szulojere_mutato_link_cel_a_picasapy_hibajat_adja() -> Eredmeny {
    for (nev, cel_nev, vart) in [
        ("link-forras", None, "A mappa nem helyezhető át önmagába."),
        ("link-al", Some("Al"), "A mappa nem helyezhető át önmagába."),
        (
            "link-szulo",
            Some(""),
            "A mappa már ebben a célmappában van.",
        ),
    ] {
        kulon_szalon(move || link_cel_hibaja(nev, cel_nev, vart))?;
    }
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    let link = k.gyoker.parent().ok_or("nincs szülő")?.join("keptar-link");
    std::os::unix::fs::symlink(&k.gyoker, &link)?;
    k.p.kezelo.gyoker = link.clone();
    k.valaszt(&link.join("Cél mappa"))?;
    helyi_athelyezes(&mut k, &forras)?;
    let uj_mappa = k.gyoker.join("Cél mappa").join("Nyári képek");
    let uj = uj_mappa.join("a.jpg");
    k.var("a célba került mappa", |k| {
        uj.is_file() && k.fotok().contains(&uj)
    })?;
    // a gyökér linkje feloldva szerepel, ahogy a PicasaPy normalizálása adja
    assert!(
        !k.fotok().iter().any(|ut| ut.starts_with(&link)),
        "nincs link alak"
    );
    assert!(k.sor(&uj_mappa).is_ok(), "nem került kívülre");
    assert!(!forras.exists(), "a forrás átkerült");
    let (kesz, _a) = super::kiserok_atirasa(
        None,
        Path::new("src"),
        &mut Vec::new(),
        PathBuf::from("src/regi"),
        PathBuf::from("src/oldalsav"),
        None,
    );
    assert!(!kesz.kivul, "relatív gyökér gyorstár nélkül is belül van");
    Ok(())
}
#[test]
fn az_indulas_alatt_kert_athelyezes_uzenetet_kap() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    k.p.kezelo.indulo.kesz = false;
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_mappa_athelyezes_kert(forras.to_string_lossy().as_ref().into());
    assert_eq!(hibasav(&mut k), BEOLVASAS);
    assert!(k.hivasok().is_empty(), "a választó sem nyílt ki");
    Ok(())
}
#[test]
fn a_mappafigyelo_az_athelyezes_zarja_alatt_nem_lep() -> Eredmeny {
    for figyelt in [false, true] {
        let alap = TesztMappa::uj("figyelo-zar")?;
        let gyoker = alap.0.join("képek");
        kep(&gyoker.join("a").join("a.jpg"))?;
        let gyorstar = alap.0.join("gyorstar");
        fs::create_dir_all(&gyorstar)?;
        let mappak = pr_scan::fa_beolvas(&gyoker);
        let (ki, be) = mpsc::channel();
        let jelzo = if figyelt {
            crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
                gyoker.clone(),
                gyorstar,
                Default::default(),
                mappak,
                ki,
                None,
            )
        } else {
            crate::munkasok::indit_mappafigyelo(
                gyoker.clone(),
                Default::default(),
                mappak,
                ki,
                None,
            )
        };
        let zar = jelzo.athelyezes_zar();
        kep(&gyoker.join("a").join("uj.jpg"))?;
        assert!(
            be.recv_timeout(Duration::from_millis(2500)).is_err(),
            "lépett: {figyelt}"
        );
        drop(zar);
        be.recv_timeout(Duration::from_secs(10))?;
    }
    Ok(())
}
#[test]
fn a_keresoszal_a_korabban_kuldott_allapot_utan_irja_at_az_indexet() -> Eredmeny {
    let alap = TesztMappa::uj("kereso-athelyezes")?;
    let keptar = alap.0.join("képek");
    let regi = keptar.join("régi");
    let uj: PathBuf = keptar.join("új");
    kep(&regi.join("a.jpg"))?;
    let masik = keptar.join("másik");
    kep(&masik.join("b.jpg"))?;
    let index_ut = alap.0.join("index.db");
    let mappak = pr_scan::fa_beolvas(&keptar);
    let mut index = Index::megnyit(&index_ut)?;
    index.frissit(&mappak)?;
    index.olvasatlanra_allit(&regi)?;
    drop(index);
    let (ki, _be) = mpsc::channel();
    let kereso = crate::munkasok::indit_kereso(index_ut.clone(), ki);
    let (nyugta, nyugta_be) = mpsc::channel();
    let zar = crate::index_sor::sorra_var(&index_ut);
    kereso.send(KeresoKeres::Mappak(mappak.clone()))?;
    std::thread::sleep(Duration::from_millis(200));
    kereso.send(KeresoKeres::Mappak(mappak))?;
    kereso.send(KeresoKeres::Athelyezes {
        regi: regi.clone(),
        uj: uj.clone(),
        nyugta: nyugta.clone(),
    })?;
    drop(zar);
    nyugta_be.recv_timeout(Duration::from_secs(10))?;
    kereso.send(KeresoKeres::KepSzovege(masik.join("b.jpg")))?;
    let nincs = keptar.join("nincs");
    kereso.send(KeresoKeres::Athelyezes {
        regi: nincs.clone(),
        uj: nincs,
        nyugta,
    })?;
    nyugta_be.recv_timeout(Duration::from_secs(10))?;
    let index = Index::megnyit(&index_ut)?;
    assert!(index.kepek(&regi)?.is_empty(), "régi út nem jön vissza");
    assert_eq!(index.kepek(&uj)?.len(), 1);
    assert_eq!(index.kepek(&masik)?.len(), 1);
    assert!(index.olvasatlan_mappak()?.contains(&uj));
    Ok(())
}
fn relativ_ut(cel: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    // kanonikus alak mindkét oldalon: a relatív út függetlenül helyes
    let cwd = std::env::current_dir()?.canonicalize()?;
    let cel = &cel.canonicalize()?;
    let (a, b): (Vec<_>, Vec<_>) = (cwd.components().collect(), cel.components().collect());
    let kozos = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut ut = PathBuf::new();
    for _ in kozos..a.len() {
        ut.push("..");
    }
    for resz in &b[kozos..] {
        ut.push(resz.as_os_str());
    }
    Ok(ut)
}
#[test]
fn relativ_gyokernel_az_athelyezett_mappa_relativ_uton_jelenik_meg() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, cel) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let gyoker = relativ_ut(&k.gyoker)?;
    k.p.kezelo.gyoker = gyoker.clone();
    k.valaszt(&cel)?;
    helyi_athelyezes(&mut k, &forras)?;
    let uj = gyoker.join("Cél mappa").join("Nyári képek").join("a.jpg");
    k.var("a relatív mappa", |k| k.fotok().contains(&uj))?;
    let abszolut = cel.join("Nyári képek").join("a.jpg");
    assert!(abszolut.is_file(), "a mappa átkerült");
    assert!(!k.fotok().contains(&abszolut), "nem jelenik meg kétszer");
    Ok(())
}
#[test]
fn a_sorban_allt_atnevezes_utan_az_export_es_az_uj_mappa_az_uj_uton_folytatodik() -> Eredmeny {
    let (mut k, forras, masik, _torles, valasz) = sor_proba(None, None)?;
    let (z, a) = (masik.join("z.jpg"), forras.join("a.jpg"));
    k.p.kezelo
        .kijeloles
        .kattintas(id(&k, &a)?, false, false, None);
    k.p.kezelo
        .kijeloles
        .kattintas(id(&k, &z)?, true, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    billentyu(&k, Key::F2);
    k.p.app.global::<AthelyezesAllapot>().invoke_export_kert();
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_uj_mappa_kert(false);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "három kérés vár");
    let x = k.mappa("Évek").join("2024").join("x.jpg");
    kijelolt(&mut k, &x)?;
    valasz.send(())?;
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    k.p.app
        .global::<AthelyezesAllapot>()
        .set_atnevezes_nev("másik".into());
    kuld(&k, FeluletiEsemeny::AthelyezesValasz(1))?;
    // az export és az új mappa is a kijelölés (a kattintások) sorrendjét viszi
    let vart = vec![forras.join("másik.jpg"), masik.join("másik.jpg")];
    k.var("az átnevezés vége", |k| {
        matches!(&k.p.kezelo.athelyezes.varakozo[0],
            FeluletiEsemeny::ExportalasKerelemUtak(u) if !u.contains(&a))
    })?;
    assert!(
        !matches!(k.p.kezelo.athelyezes.szakasz, Szakasz::Exportalas(_)),
        "a rácsra vár"
    );
    let sor = &k.p.kezelo.athelyezes.varakozo;
    let FeluletiEsemeny::ExportalasKerelemUtak(kapott) = &sor[0] else {
        return Err("nem az export az első".into());
    };
    assert_eq!(*kapott, vart, "a sor útjait a produkciós út írta át");
    // csak a rács modellje vár a következő beolvasásra, azt pótolja ez a sor
    for (regi, uj) in [(a, &vart[0]), (z, &vart[1])] {
        k.p.kezelo.allapot.borrow_mut().mappat_atir(&regi, uj);
    }
    k.var(
        "az export ablaka",
        |k| matches!(&k.p.kezelo.athelyezes.szakasz, Szakasz::Exportalas(u) if *u == vart),
    )?;
    assert_eq!(k.p.kezelo.kijeloles.kijelolt(), [id(&k, &x)?], "marad");
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_export_valasz(0);
    k.var(
        "az új mappa ablaka",
        |k| matches!(&k.p.kezelo.athelyezes.szakasz, Szakasz::UjMappa(u) if *u == vart),
    )?;
    assert_eq!(k.p.kezelo.kijeloles.kijelolt(), [id(&k, &x)?], "marad");
    assert!(!k.p.app.get_nezo_nyitva(), "a néző állapota marad");
    Ok(())
}
#[test]
fn a_sor_megvarja_a_vegleges_torles_befejezeset() -> Eredmeny {
    let lomtar: LomtarFuggveny = Arc::new(|ut, _| {
        if ut.file_name().is_some_and(|nev| nev == "z.jpg") {
            Err(TorlesHiba::Azonnali)
        } else {
            fs::remove_file(ut)
                .map(|()| ut.to_path_buf())
                .map_err(|h| TorlesHiba::Uzenet(h.to_string()))
        }
    });
    let (mut k, forras, masik, _torles, valasz) = sor_proba(Some(lomtar), None)?;
    k.p.kezelo
        .kijeloles
        .kattintas(id(&k, &masik.join("z.jpg"))?, true, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    billentyu(&k, Key::Delete);
    kijelolt(&mut k, &masik.join("z.jpg"))?;
    billentyu(&k, Key::F2);
    utem(&mut k);
    torles_indul(&mut k, &valasz, 1)?;
    k.var("a végleges kérdés", |k| {
        k.p.app.global::<AthelyezesAllapot>().get_torles_azonnali()
    })?;
    assert_eq!(sor_hossz(&k), 1, "az átnevezés a végleges törlésre vár");
    k.var("a kép eltűnése", |k| {
        !k.fotok().contains(&forras.join("a.jpg"))
    })?;
    assert!(k.fotok().contains(&masik.join("z.jpg")), "a kép marad");
    assert_ne!(k.lap(), AthelyezesLap::Atnevezes, "még nem nyílik");
    std::thread::sleep(Duration::from_millis(500));
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_torles_valasz(1);
    k.var("a sor vége", sor_ures)?;
    assert!(!masik.join("z.jpg").exists(), "a kép végleg törlődött");
    assert_eq!(hibasav(&mut k), ELMARADT, "az átnevezés képei eltűntek");
    Ok(())
}
#[test]
fn az_importalas_a_mappa_torlese_es_eltavolitasa_is_sorba_all() -> Eredmeny {
    let (mut k, _forras, masik, _torles, valasz) = sor_proba(None, None)?;
    let kuka = k.gyoker.parent().ok_or("nincs szülő")?.join("kuka-1056");
    let evek = k.mappa("Évek");
    let ki = k.p.kezelo.felulet_ki.clone();
    use crate::mappa_muveletek::MappaEsemeny as M;
    ki.send(FeluletiEsemeny::Mappa(M::Torles(masik.clone(), Some(kuka))))?;
    ki.send(FeluletiEsemeny::Mappa(M::Eltavolitas(evek)))?;
    k.p.menupont_kattintas("menuFile", "menuFileImportFrom")?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "három kérés vár");
    assert!(masik.is_dir(), "a mappa törlése még nem indult");
    k.p.kezelo.gyorstar = None; // gyorstár nélküli eltávolítás sem ragasztja be a sort
    valasz.send(())?;
    k.var("az eltávolítás hibája", |k| {
        !k.p.app.global::<TarsitasAllapot>().get_hiba().is_empty()
    })?;
    assert_eq!(sor_hossz(&k), 1, "az importálás a hibaablak alatt vár");
    k.p.app
        .global::<TarsitasAllapot>()
        .set_hiba(Default::default());
    k.var("az importálás panelje", |k| {
        k.p.app
            .global::<crate::felulet_generalt::ImportalasAllapot>()
            .get_nyitva()
    })?;
    assert!(!masik.exists(), "a mappa a lomtárba került");
    assert!(sor_ures(&k), "a sor kiürült");
    Ok(())
}
#[test]
fn a_futo_torles_alatti_masodik_delete_hatastalan() -> Eredmeny {
    let (lassu, indult, enged_ki) = lassu_lomtar();
    let (mut k, forras, masik, _torles, valasz) = sor_proba(Some(lassu), None)?;
    billentyuk(&k, &[Key::Delete, Key::F2]);
    utem(&mut k);
    torles_indul(&mut k, &valasz, 1)?;
    indult.recv_timeout(Duration::from_secs(5))?;
    kijelolt(&mut k, &masik.join("z.jpg"))?;
    billentyu(&k, Key::Delete);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "csak az átnevezés vár");
    enged_ki.send(())?;
    k.var("a sor vége", sor_ures)?;
    assert!(!forras.join("a.jpg").exists(), "az első Delete törölt");
    assert!(masik.join("z.jpg").is_file(), "a második Delete hatástalan");
    Ok(())
}

#[path = "athelyezes_felulet_mappa_sor_tesztek.rs"]
mod sor_tesztek;

#[path = "athelyezes_felulet_mappa_kepmenu_sor_tesztek.rs"]
pub(super) mod kepmenu_sor_tesztek;
