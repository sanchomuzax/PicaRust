//! Az „Album tulajdonságai” ablak (#1038): háttérszál olvassa és menti a mezőket.
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use pr_index::{Index, IndexUresAlbum};
use pr_ini::iras::betolt_vagy_ures;
use pr_ini::mezok::albums;
use slint::ComponentHandle;
use super::{ablakot_zar, Lepes};
use crate::athelyezes::uj_mappa;
use crate::felulet::Kezelo;
use crate::index_sor::{sorra_var, IndexSor};
use crate::keptalca::felulet::album::{mezoket_ir, AlbumDef};
use crate::munkasok::INDEX_FAJL;
use crate::{naplo, AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, UjMappaAllapot};
#[derive(Default)]
pub(super) struct AlbumAdat {
    token: String,
    def: AlbumDef,
    mappak: Vec<PathBuf>,
    fuggo: Option<PathBuf>,
    /// Az index olvasási hibája: az OK ilyenkor hibát ír, nem ment.
    index_hiba: Option<String>,
}
pub(super) type MentesVege = (AlbumAdat, Option<String>, bool);
/// Az index megnyitása a közös sorban állva; a hiba nem vész el (#1038).
fn index_nyit(gyorstar: Option<&Path>) -> Result<Option<(IndexSor, Index)>, String> {
    let ut = gyorstar.map(|gy| gy.join(INDEX_FAJL)).filter(|ut| ut.symlink_metadata().is_ok());
    let Some(ut) = ut else { return Ok(None) };
    let sor = sorra_var(&ut);
    Index::megnyit(&ut).map(|index| Some((sor, index)))
        .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))
}
type Jeloltek = Result<(Option<(IndexSor, Index)>, Vec<PathBuf>, Option<IndexUresAlbum>), String>;
fn jeloltek(gyorstar: Option<&Path>, token: &str,
    tovabbi: impl Iterator<Item = PathBuf>) -> Jeloltek {
    let index = index_nyit(gyorstar)?;
    let (mut jeloltek, fuggo) = match &index {
        Some((_, index)) => {
            let hiba = |hiba: pr_index::Hiba| format!("Az albumot nem sikerült menteni: {hiba}");
            let mappak = index.mappak().map_err(hiba)?.into_iter().map(|sor| sor.ut).collect();
            let fuggo = index.ures_albumok().map_err(hiba)?.into_iter().find(|a| a.token == token);
            (mappak, fuggo)
        }
        None => (Vec::new(), None),
    };
    for mappa in tovabbi {
        if !jeloltek.contains(&mappa) {
            jeloltek.push(mappa);
        }
    }
    Ok((index, jeloltek, fuggo))
}
/// Az album mezői háttérszálon; a név csak a tárolt mezőből jön (#1038).
pub(super) fn olvas(token: String, tagok: Vec<PathBuf>, gyorstar: Option<PathBuf>) -> AlbumAdat {
    let mut adat = AlbumAdat { token, ..Default::default() };
    let szulok = tagok.iter().filter_map(|tag| tag.parent().map(Path::to_path_buf));
    let (jeloltek, fuggo) = match jeloltek(gyorstar.as_deref(), &adat.token.clone(), szulok) {
        Ok((_, jeloltek, fuggo)) => (jeloltek, fuggo),
        Err(hiba) => {
            adat.index_hiba = Some(hiba);
            (Vec::new(), None)
        }
    };
    for mappa in jeloltek {
        let Ok(dokumentum) = betolt_vagy_ures(&mappa.join(".picasa.ini")) else { continue };
        let Some(album) = albums(&dokumentum).find(|album| album.token == adat.token) else {
            continue
        };
        if adat.mappak.is_empty() {
            adat.def.nev = album.name.filter(|n| !n.trim().is_empty()).unwrap_or_default().into();
            adat.def.datum = album.date.unwrap_or_default().into();
            adat.def.hely = album.location.unwrap_or_default().into();
            adat.def.leiras = album.description.unwrap_or_default().into();
            adat.def.zene = Some((album.use_music, album.music_file.into()));
        }
        adat.mappak.push(mappa);
    }
    if adat.mappak.is_empty() {
        if let Some(fuggo) = fuggo {
            adat.def.nev = fuggo.nev.filter(|nev| !nev.trim().is_empty()).unwrap_or_default();
            (adat.def.datum, adat.def.hely, adat.def.leiras) = (fuggo.datum, fuggo.hely,
                fuggo.leiras);
            (adat.def.zene, adat.fuggo) = (Some((fuggo.zene_be, fuggo.zene)), Some(fuggo.mappa));
        }
    }
    adat
}
/// A mentő szál (#1038): a szakaszt hordozó mappákba, üres albumnál az indexbe ment.
fn mentes(mut adat: AlbumAdat, def: &AlbumDef, gyorstar: Option<PathBuf>) -> MentesVege {
    let vege = |adat, hiba, nyitva| (adat, hiba, nyitva);
    let tovabbi: Vec<PathBuf> = adat.mappak.iter().chain(&adat.fuggo).cloned().collect();
    let (mut index, jeloltek, fuggo) =
        match jeloltek(gyorstar.as_deref(), &adat.token.clone(), tovabbi.into_iter()) {
        Ok(par) => par,
        Err(hiba) => return vege(adat, Some(hiba), true),
    };
    if let Some(fuggo) = fuggo {
        adat.fuggo = Some(fuggo.mappa.clone());
        adat.mappak.clear();
        let Some((_, index)) = &mut index else {
            return vege(adat, Some("Az albumot nem sikerült menteni.".into()), true);
        };
        let (zene_be, zene) = def.zene.clone().unwrap_or_default();
        let uj = IndexUresAlbum {
            token: adat.token.clone(),
            mappa: fuggo.mappa,
            nev: Some(def.nev.trim().to_owned()).filter(|nev| !nev.is_empty()),
            datum: def.datum.trim().to_owned(),
            hely: def.hely.trim().to_owned(),
            leiras: def.leiras.trim().to_owned(),
            zene_be,
            zene: zene.trim().to_owned(),
        };
        return match index.ures_albumot_ment(&uj) {
            Ok(true) => {
                adat.def.nev = uj.nev.unwrap_or_default();
                vege(adat, None, false)
            }
            // hibánál az ablak nyitva marad, a beírt szöveg nem vész el (#1038)
            Ok(false) => vege(adat, Some("Az albumot nem sikerült menteni.".into()), true),
            Err(hiba) => vege(adat, Some(format!("Az album mentése nem sikerült: {hiba}")), true),
        };
    }
    drop(index);
    adat.fuggo = None;
    // a szakasz megléte dönt, ahogy a PicasaPy (#1038)
    adat.mappak = jeloltek.into_iter().filter(|mappa| {
        betolt_vagy_ures(&mappa.join(".picasa.ini"))
            .is_ok_and(|dok| dok.section(&format!(".album:{}", adat.token)).is_some())
    }).collect();
    if adat.mappak.is_empty() {
        // szakasz és függő rekord nélküli albumnál az OK csendben nem ír
        return vege(adat, None, false);
    }
    // részleges írás után is minden érintett mappa újra olvasandó
    match mezoket_ir(&adat.mappak, &adat.token, def) {
        Ok(()) => {
            adat.def.nev = def.nev.trim().to_owned();
            vege(adat, None, false)
        }
        Err(hiba) => vege(adat, Some(hiba), false),
    }
}
pub(super) fn ablakot_mutat(app: &AppWindow, adat: &AlbumAdat, ma: &str) {
    let mezok = app.global::<UjMappaAllapot>();
    mezok.set_album_mod(true);
    mezok.set_meglevo_mappa(false);
    mezok.set_nev(adat.def.nev.as_str().into());
    // csak az ISO dátum fordul magyarra, az ismeretlen alak marad (#1038)
    let datum = if uj_mappa::datum_iso(&adat.def.datum).as_deref() == Some(&adat.def.datum) {
        uj_mappa::datum_mezo(&adat.def.datum)
    } else {
        adat.def.datum.clone()
    };
    mezok.set_datum(datum.into());
    let (zene_be, zene) = adat.def.zene.clone().unwrap_or_default();
    mezok.set_zene_be(zene_be);
    mezok.set_zene(zene.into());
    mezok.set_zene_hiba(Default::default());
    mezok.set_hely(adat.def.hely.as_str().into());
    mezok.set_leiras(adat.def.leiras.as_str().into());
    mezok.set_hiba(Default::default());
    mezok.set_naptar_nyitva(false);
    mezok.set_ma(ma.into());
    app.global::<AthelyezesAllapot>().set_lap(AthelyezesLap::UjMappa);
}
impl Kezelo {
    /// Válasz az „Album tulajdonságai” ablakra (#1038).
    pub(super) fn album_tulajdonsag_valasz(&mut self, app: &AppWindow, lepes: Lepes, kod: i32) {
        let adat = match lepes {
            Lepes::AlbumAblak(adat) if kod != 0 => adat,
            Lepes::AlbumAblak(_) | Lepes::AlbumBetoltes(_) => {
                return ablakot_zar(&mut self.athelyezes, app);
            }
            lepes => return self.tulajdonsag_all(lepes),
        };
        let mezok = app.global::<UjMappaAllapot>();
        // hibás dátummal az ablak nyitva marad, a beírt mezők nem vesznek el
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return self.tulajdonsag_all(Lepes::AlbumAblak(adat));
        };
        // indexhibánál az OK hibát ír, a beírt szöveg marad, mentés nincs (#1038)
        if let Some(hiba) = &adat.index_hiba {
            mezok.set_hiba(hiba.as_str().into());
            app.global::<HibasavAllapot>().set_szoveg(hiba.as_str().into());
            return self.tulajdonsag_all(Lepes::AlbumAblak(adat));
        }
        let def = AlbumDef {
            nev: mezok.get_nev().into(),
            datum,
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
            zene: Some((mezok.get_zene_be(), mezok.get_zene().into())),
        };
        if let Some(szal) = self.athelyezes.szal.take() {
            let _ = szal.join();
        }
        let (ki, be) = mpsc::channel();
        let gyorstar = self.gyorstar.clone();
        self.athelyezes.szal = Some(std::thread::spawn(move || {
            let _ = ki.send(mentes(adat, &def, gyorstar));
        }));
        self.tulajdonsag_all(Lepes::AlbumMentes(be));
    }
    /// A mentés vége: minden érintett mappa újra olvasandó (#1038).
    pub(super) fn album_mentes_vege(&mut self, app: &AppWindow, vege: MentesVege) {
        let (adat, hiba, nyitva) = vege;
        for mappa in adat.mappak.iter().chain(&adat.fuggo) {
            self.figyelo_olvasas.ujraolvasast_ker(mappa.clone());
        }
        match hiba {
            None => {
                let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
                let ures = adat.fuggo.is_some();
                // üres névnél az ini és a beépített sor neve marad (#1038)
                if ures || !adat.def.nev.trim().is_empty() {
                    oldalsav.albumok.albumlista.nevet_frissit(&adat.token, &adat.def.nev, ures);
                }
                oldalsav.albumok.szinkronizal(app);
            }
            Some(hiba) => {
                naplo(&format!("album tulajdonsagainak mentese: {hiba}"));
                app.global::<HibasavAllapot>().set_szoveg(hiba.as_str().into());
                if nyitva {
                    app.global::<UjMappaAllapot>().set_hiba(hiba.as_str().into());
                }
            }
        }
        if nyitva {
            self.tulajdonsag_all(Lepes::AlbumAblak(adat));
        } else {
            ablakot_zar(&mut self.athelyezes, app);
        }
    }
}
#[cfg(test)]
mod tesztek {
    use std::fs;
    use slint::platform::{Key, WindowEvent};
    use slint::{ComponentHandle, Model, SharedString};
    use super::super::super::mappa_felulet::tesztek::{kep, Kornyezet};
    use crate::albumlista::{self, AlbumDefinicio, AlbumMappaAdat};
    use crate::{AthelyezesLap, HibasavAllapot, MenuAllapot, UjMappaAllapot};
    type Eredmeny = Result<(), Box<dyn std::error::Error>>;
    const NEV: (f32, f32) = (603.0, 231.0);
    const DATUM: (f32, f32) = (473.0, 265.0);
    const NAPTAR_JEL: (f32, f32) = (524.0, 265.0);
    const NAPTAR_17: (f32, f32) = (519.0, 390.0);
    const ZENE_UTJA: (f32, f32) = (549.0, 319.0);
    const HELY: (f32, f32) = (533.0, 351.0);
    const LEIRAS: (f32, f32) = (606.0, 402.0);
    const OK: (f32, f32) = (644.0, 472.0);
    const MEGSE: (f32, f32) = (736.0, 472.0);
    const INI: &str = "[.album:tok]\nname=Nyári album\ntoken=tok\ndate=2024-07-12\nlocation=Balaton\ndescription=Régi leírás\nusemusic=1\nmusic=/zene/regi.mp3\n[a.jpg]\nalbums=tok\n";
    const ZENE_NELKUL: &str = "[.album:tok]\nname=Nyári album\ntoken=tok\ndate=2024-07-12\nlocation=Balaton\ndescription=Régi leírás\n[a.jpg]\nalbums=tok\n";
    fn kornyezet(ini: &str) -> Result<Kornyezet, Box<dyn std::error::Error>> {
        let ini = ini.to_owned();
        let k = Kornyezet::felepitve(move |gyoker| {
            let harom = ini.replace("[a.jpg]\nalbums=tok", "[b.jpg]\nalbums=masik");
            for (mappa, kep_nev, ini) in [("Egy", "a.jpg", ini.clone()), ("Kettő", "a.jpg",
                ini), ("Három", "b.jpg", harom)] {
                kep(&gyoker.join(mappa).join(kep_nev))?;
                fs::write(gyoker.join(mappa).join(".picasa.ini"), ini)?;
            }
            Ok(())
        })?;
        let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
        let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
        pr_index::Index::megnyit(&index_ut)?.frissit(&mappak)?;
        k.p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista = lista("tok",
            "Nyári album", Vec::new());
        Ok(k)
    }
    fn lista(token: &str, nev: &str, fotok: Vec<albumlista::AlbumFotoAdat>)
        -> albumlista::AlbumLista {
        let albumok = vec![AlbumDefinicio::uj(token, Some(nev)), AlbumDefinicio::uj("masik",
            Some("Másik album"))];
        let mappa = AlbumMappaAdat { albumok, fotok };
        albumlista::osszeallit(&[mappa], u128::MAX)
    }
    fn gepel(k: &mut Kornyezet, szoveg: &str) {
        szoveg.chars().for_each(|betu| billentyu(k, betu.to_string()))
    }
    fn atir_tobb(k: &mut Kornyezet, m: &[((f32, f32), &str)]) {
        m.iter().for_each(|(mezo, szoveg)| atir(k, *mezo, szoveg))
    }
    fn mezok_erteke(k: &Kornyezet, nev: &str, datum: &str, hely: &str, leiras: &str) {
        let mezok = mezok(k);
        assert_eq!(mezok.get_nev(), nev);
        assert_eq!(mezok.get_datum(), datum);
        assert_eq!(mezok.get_hely(), hely);
        assert_eq!(mezok.get_leiras(), leiras);
    }
    fn tetel_allapot(k: &mut Kornyezet, token: &str) -> Option<(bool, String)> {
        k.p.app.set_aktiv_album(token.into());
        k.mappa_menu();
        tetel(k)
    }
    fn ures_album(_k: &Kornyezet, index_ut: &std::path::Path)
        -> Result<pr_index::IndexUresAlbum, Box<dyn std::error::Error>> {
        pr_index::Index::megnyit(index_ut)?.ures_albumok()?.into_iter().find(|a| a.token == "ures1")
            .ok_or_else(|| "az üres album eltűnt az indexből".into())
    }
    fn ment(k: &mut Kornyezet, token: &str, mezok: &[((f32, f32), &str)]) -> Eredmeny {
        nyit(k, token)?;
        atir_tobb(k, mezok);
        kattint(k, OK);
        zar(k)
    }
    fn ini_tartalmaz(k: &Kornyezet, mappak: &[&str], reszek: &[&str]) -> Eredmeny {
        for mappa in mappak {
            let ini = ini(k, mappa)?;
            reszek.iter().for_each(|r| assert!(ini.contains(r), "{mappa}: {ini}"));
        }
        Ok(())
    }
    fn kattint(k: &mut Kornyezet, (x, y): (f32, f32)) {
        k.p.menut_rajzol();
        k.p.kattint(x, y, &[]);
        k.p.kezelo.utem(&k.p.app);
        k.p.menut_rajzol();
    }
    fn billentyu(k: &mut Kornyezet, szoveg: impl Into<SharedString>) {
        let text: SharedString = szoveg.into();
        for esemeny in [WindowEvent::KeyPressed { text: text.clone() },
            WindowEvent::KeyReleased { text }] {
            k.p.app.window().dispatch_event(esemeny);
        }
        k.p.kezelo.utem(&k.p.app);
    }
    fn atir(k: &mut Kornyezet, mezo: (f32, f32), szoveg: &str) {
        kattint(k, mezo);
        let ablak = k.p.app.window();
        let ctrl: SharedString = Key::Control.into();
        for (nyomva, text) in [(true, ctrl.clone()), (true, "a".into()), (false, "a".into()),
            (false, ctrl)] {
            ablak.dispatch_event(if nyomva { WindowEvent::KeyPressed { text } } else {
                WindowEvent::KeyReleased { text } });
        }
        if szoveg.is_empty() {
            billentyu(k, Key::Delete);
        } else {
            gepel(k, szoveg);
        }
    }
    fn nyit(k: &mut Kornyezet, token: &str) -> Eredmeny {
        k.p.app.set_aktiv_album(token.into());
        k.mappa_menu();
        k.nyitott_tetel("menuFolderEditDescription")?;
        k.var("az album ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
        k.p.menut_rajzol();
        Ok(())
    }
    fn mezok(k: &Kornyezet) -> UjMappaAllapot { k.p.app.global() }
    fn hibasav(k: &Kornyezet) -> String {
        k.p.app.global::<HibasavAllapot>().get_szoveg().into()
    }
    fn mentes_vege(k: &mut Kornyezet) -> Eredmeny {
        k.var("a mentő szál vége", |k| {
            !matches!(&k.p.kezelo.athelyezes.szakasz,
                super::super::Szakasz::Tulajdonsag(lepes)
                    if matches!(**lepes, super::super::Lepes::AlbumMentes(_)
                        | super::super::Lepes::Mentes { .. }))
        })
    }
    fn fomenu_cime(k: &Kornyezet) -> Option<String> {
        k.p.app.global::<MenuAllapot>().get_cimek().iter()
            .find(|cim| cim.azonosito == "menuFolder").map(|cim| cim.felirat.to_string())
    }
    fn lathato_nev(k: &Kornyezet, token: &str) -> Option<String> {
        k.p.kezelo.oldalsav_kezelo.borrow().albumok.lista.iter()
            .find(|elem| elem.token == token).map(|elem| elem.nev.to_string())
    }
    fn zar(k: &mut Kornyezet) -> Eredmeny {
        k.var("az ablak bezárása", |k| k.lap() == AthelyezesLap::Nincs)
    }
    fn ini(k: &Kornyezet, mappa: &str) -> std::io::Result<String> {
        fs::read_to_string(k.gyoker.join(mappa).join(".picasa.ini"))
    }
    fn tetel(k: &Kornyezet) -> Option<(bool, String)> {
        k.p.app.global::<MenuAllapot>().get_panelek().iter()
            .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
            .find(|t| t.azonosito == "menuFolderEditDescription").map(|t| (t.tiltott,
                t.felirat.to_string()))
    }
    #[test]
    fn albumnezetben_a_menu_az_album_mezoit_nyitja_es_minden_mappaba_ment() -> Eredmeny {
        let mut k = kornyezet(INI)?;
        k.p.app.set_aktiv_album("tok".into());
        k.p.app.global::<MenuAllapot>().invoke_billentyu("a".into(), false, false, true, false);
        k.p.kezelo.utem(&k.p.app);
        assert_eq!(fomenu_cime(&k).as_deref(), Some("Album"));
        assert_eq!(tetel(&k), Some((false, "Albumleírás szerkesztése...".into())));
        k.p.app.global::<MenuAllapot>().invoke_billentyu("a".into(), false, false, false, false);
        k.p.kezelo.utem(&k.p.app);
        k.var("az album ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
        assert!(mezok(&k).get_album_mod(), "nem album módban nyílt");
        mezok_erteke(&k, "Nyári album", "2024. 07. 12.", "Balaton", "Régi leírás");
        atir_tobb(&mut k, &[(NEV, "Téli album"), (DATUM, "2025. 01. 02."), (ZENE_UTJA,
            "/zene/uj.mp3"), (HELY, "Tihany"), (LEIRAS, "Első sor")]);
        mezok(&k).set_leiras("  Első sor\n[rossz  ".into());
        kattint(&mut k, OK);
        zar(&mut k)?;
        ini_tartalmaz(&k, &["Egy", "Kettő", "Három"], &["name=Téli album", "date=2025-01-02",
            "location=Tihany", "music=/zene/uj.mp3", "description=Első sor [rossz"])?;
        assert!(ini(&k, "Egy")?.contains("albums=tok"));
        let harom = ini(&k, "Három")?;
        assert!(harom.contains("albums=masik"), "{harom}");
        assert!(!harom.contains("albums=tok"), "{harom}");
        ment(&mut k, "tok", &[(NEV, "")])?;
        assert!(ini(&k, "Egy")?.contains("name=Téli album"));
        assert_eq!(lathato_nev(&k, "tok").as_deref(), Some("Téli album"));
        for mappa in ["Egy", "Kettő", "Három"] {
            fs::write(k.gyoker.join(mappa).join(".picasa.ini"), ZENE_NELKUL)?;
        }
        ures(&mut k)
    }
    fn ures(k: &mut Kornyezet) -> Eredmeny {
        let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
        {
            let _sor = crate::index_sor::sorra_var(&index_ut);
            let mut index = pr_index::Index::megnyit(&index_ut)?;
            let mentve = index.ures_albumot_ment(&pr_index::IndexUresAlbum {
                token: "ures1".to_owned(),
                mappa: k.gyoker.join("Egy"),
                nev: Some("Üres album".to_owned()),
                datum: "2024-07-12".to_owned(),
                hely: "Balaton".to_owned(),
                leiras: "Régi leírás".to_owned(),
                ..Default::default()
            })?;
            assert!(mentve, "az üres album nem mentődött az indexbe");
        }
        k.p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista = lista("ures1",
            "Üres album", Vec::new());
        nyit(k, "ures1")?;
        mezok_erteke(k, "Üres album", "2024. 07. 12.", "Balaton", "Régi leírás");
        atir_tobb(k, &[(NEV, "Alma album"), (LEIRAS, "Új leírás")]);
        kattint(k, OK);
        zar(k)?;
        let album = ures_album(k, &index_ut)?;
        assert_eq!(album.nev.as_deref(), Some("Alma album"));
        let oldalsav = k.p.kezelo.oldalsav_kezelo.borrow();
        let sorrend: Vec<&str> = oldalsav.albumok.albumlista.albumok().iter()
            .map(|sor| sor.token()).collect();
        drop(oldalsav);
        assert_eq!(sorrend, ["]star", "ures1", "masik"], "rossz a sorrend");
        assert_eq!(album.leiras, "Új leírás");
        assert_eq!(ini(k, "Egy")?, ZENE_NELKUL, "ini íródott az üres albumnál");
        let lathato = lathato_nev(k, "ures1");
        assert_eq!(lathato.as_deref(), Some("Alma album"), "régi név az oldalsávon");
        let ujra = albumlista::osszeallit(&[], u128::MAX)
            .helyi_uresekkel(&k.p.kezelo.oldalsav_kezelo.borrow().albumok.albumlista);
        let sor = ujra.albumok().iter().find(|sor| sor.token() == "ures1");
        assert_eq!(sor.and_then(|sor| sor.nev()), Some("Alma album"));
        nyit(k, "ures1")?;
        atir(k, NEV, "");
        kattint(k, OK);
        zar(k)?;
        assert_eq!(ures_album(k, &index_ut)?.nev, None);
        assert_eq!(lathato_nev(k, "ures1").as_deref(), Some("Album ures1"));
        nyit(k, "ures1")?;
        atir(k, NEV, "Elveszne");
        fs::remove_dir_all(k.gyoker.join("Egy"))?;
        kattint(k, OK);
        zar(k)?;
        assert!(hibasav(k).is_empty(), "{}", hibasav(k));
        let album = ures_album(k, &index_ut)?;
        assert_eq!(album.nev.as_deref(), Some("Elveszne"));
        nyit(k, "ures1")?;
        atir(k, NEV, "");
        kattint(k, OK);
        zar(k)?;
        crate::keptalca::felulet::album::albumhoz_ad(&[k.gyoker.join("Kettő").join("a.jpg")],
            "ures1", Some(&index_ut), &[])?;
        ini_tartalmaz(k, &["Kettő"], &["[.album:ures1]", "date=2024-07-12",
            "location=Balaton", "description=Új leírás", "albums=tok,ures1"])?;
        assert!(ures_album(k, &index_ut).is_err(), "a függő rekord megmaradt");
        Ok(())
    }
    #[test]
    fn februar_harmincadikaval_az_ok_es_az_enter_sem_ment() -> Eredmeny {
        let mut k = kornyezet(INI)?;
        nyit(&mut k, "tok")?;
        atir(&mut k, DATUM, "2024. 02. 30.");
        kattint(&mut k, OK);
        billentyu(&mut k, Key::Return);
        mentes_vege(&mut k)?;
        assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hibás dátummal bezárult");
        assert_eq!(mezok(&k).get_datum(), "2024. 02. 30.");
        assert_eq!(ini(&k, "Egy")?, INI);
        atir(&mut k, DATUM, "2024. 07. 12.");
        kattint(&mut k, NAPTAR_JEL);
        assert_eq!(mezok(&k).get_naptar_honap(), 2024 * 12 + 6);
        kattint(&mut k, NAPTAR_17);
        assert!(!mezok(&k).get_naptar_nyitva(), "a nap után nyitva maradt");
        assert_eq!(mezok(&k).get_datum(), "2024. 07. 17.");
        atir(&mut k, DATUM, "2024. 07. 17.");
        billentyu(&mut k, Key::Return);
        zar(&mut k)?;
        ini_tartalmaz(&k, &["Egy"], &["date=2024-07-17"])?;
        for mappa in ["Egy", "Kettő", "Három"] {
            fs::write(k.gyoker.join(mappa).join(".picasa.ini"), ZENE_NELKUL)?;
        }
        tiltott(&mut k)?;
        mappaablak(&mut k)
    }
    fn tiltott(k: &mut Kornyezet) -> Eredmeny {
        nyit(k, "tok")?;
        let mezok = mezok(k);
        assert!(!mezok.get_zene_be(), "a zene be van kapcsolva");
        kattint(k, ZENE_UTJA);
        gepel(k, "uj.mp3");
        assert_eq!(mezok.get_zene(), "", "a tiltott mezőbe írt");
        atir(k, NEV, "Másik album");
        kattint(k, MEGSE);
        zar(k)?;
        assert_eq!(ini(k, "Egy")?, ZENE_NELKUL);
        Ok(())
    }
    #[test]
    fn album_irasi_hibanal_az_ablak_bezarul_es_a_hibasav_szol() -> Eredmeny {
        let mut k = kornyezet(INI)?;
        fs::create_dir(k.gyoker.join("Egy").join(".picasa.ini.bak"))?;
        nyit(&mut k, "tok")?;
        atir(&mut k, LEIRAS, "Új leírás");
        kattint(&mut k, OK);
        zar(&mut k)?;
        assert_eq!(ini(&k, "Egy")?, INI);
        assert!(hibasav(&k).contains(".picasa.ini"));
        let kert = k.p.kezelo.figyelo_olvasas.ujraolvasando_elvesz();
        for mappa in ["Egy", "Kettő", "Három"] {
            assert!(kert.contains(&k.gyoker.join(mappa)), "{mappa}: {kert:?}");
        }
        fs::remove_dir(k.gyoker.join("Egy").join(".picasa.ini.bak"))?;
        indexhiba(&mut k)
    }
    #[test]
    fn csillagozott_albumnal_es_mappa_nelkul_a_tetel_szurke() -> Eredmeny {
        assert!(crate::athelyezes::csak_betut_valt(std::path::Path::new("Straße.jpg"),
            std::path::Path::new("STRASSE.jpg")));
        let mut k = kornyezet(INI)?;
        k.p.app.set_aktiv_album("tok".into());
        k.mappa_menu();
        k.p.app.global::<MenuAllapot>().invoke_billentyu("t".into(), false, false, false, false);
        k.p.kezelo.utem(&k.p.app);
        assert!(k.p.app.global::<MenuAllapot>().get_nyitott() >= 0, "a menü bezárult");
        assert_eq!(k.lap(), AthelyezesLap::Nincs);
        k.p.app.global::<MenuAllapot>().invoke_billentyu("Esc".into(), false, false, false, false);
        k.p.kezelo.utem(&k.p.app);
        fs::create_dir(k.gyoker.join("Straße"))?;
        let szam = std::cell::Cell::new(0);
        let atnevez = |a: &std::path::Path, b: &std::path::Path| {
            szam.set(szam.get() + 1);
            fs::rename(a, b)
        };
        let muveletek = crate::athelyezes::mappa::MappaMuveletek {
            atnevez: &atnevez, ..crate::athelyezes::mappa::MappaMuveletek::valodi() };
        crate::athelyezes::mappa::mappat_atnevez(&k.gyoker.join("Straße"),
            &k.gyoker.join("STRASSE"), &muveletek)?;
        assert_eq!(szam.get(), 2, "nem köztes néven át nevezett át");
        assert!(k.gyoker.join("STRASSE").is_dir());
        assert_eq!(tetel_allapot(&mut k, "]star").map(|t| t.0), Some(true));
        k.p.app.set_aktiv_mappa(-1);
        assert_eq!(tetel_allapot(&mut k, "").map(|t| t.0), Some(true));
        legutobb(&mut k)?;
        eltunt(&mut k)
    }
    fn legutobb(k: &mut Kornyezet) -> Eredmeny {
        let foto = albumlista::AlbumFotoAdat { ut: "a.jpg".into(),
            modositva_ns: u128::MAX - 1, felvetel_mp: None, kezi_datum_mp: None,
            csillagos: false, album_tokenek: Vec::new(), albumorder: None };
        k.p.kezelo.oldalsav_kezelo.borrow_mut().albumok.albumlista =
            lista("tok", "Nyári album", vec![foto]);
        assert_eq!(tetel_allapot(k, "]updated").map(|t| t.0), Some(false));
        k.nyitott_tetel("menuFolderEditDescription")?;
        k.var("az album ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
        assert!(mezok(k).get_album_mod());
        assert_eq!(mezok(k).get_nev(), "", "a Név nem üres");
        kattint(k, OK);
        zar(k)?;
        assert!(hibasav(k).is_empty());
        assert_eq!(ini(k, "Egy")?, INI);
        assert_eq!(lathato_nev(k, "]updated").as_deref(), Some("Legutóbb frissítve"));
        Ok(())
    }
    #[test]
    fn a_token_szakasz_a_picasapy_modjara_mezoket_kap() -> Eredmeny {
        let mut k = kornyezet(INI)?;
        let szakasz_nelkul = "[.album:tok]\ntoken=tok\n[a.jpg]\nalbums=masik\n";
        fs::write(k.gyoker.join("Kettő").join(".picasa.ini"), szakasz_nelkul)?;
        ment(&mut k, "tok", &[(NEV, "Téli album")])?;
        assert!(ini(&k, "Egy")?.contains("name=Téli album"));
        assert!(ini(&k, "Három")?.contains("name=Téli album"));
        assert!(ini(&k, "Kettő")?.contains("name=Téli album"), "{}", ini(&k, "Kettő")?);
        let ures_szakasz = "[a.jpg]\nalbums=tok\n";
        for mappa in ["Egy", "Három"] {
            fs::write(k.gyoker.join(mappa).join(".picasa.ini"), ures_szakasz)?;
        }
        ment(&mut k, "tok", &[(NEV, "Új név")])?;
        for m in ["Egy", "Három"] { assert_eq!(ini(&k, m)?, ures_szakasz, "{m}"); }
        assert!(ini(&k, "Kettő")?.contains("name=Új név"));
        assert!(hibasav(&k).is_empty());
        Ok(())
    }
    fn indexhiba(k: &mut Kornyezet) -> Eredmeny {
        let index_ut = k.gyorstar.join(crate::munkasok::INDEX_FAJL);
        fs::remove_file(&index_ut)?;
        fs::create_dir(&index_ut)?;
        nyit(k, "tok")?;
        atir(k, NEV, "Új név");
        kattint(k, OK);
        assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hiba mellett bezárult");
        let mezok = mezok(k);
        assert_eq!(mezok.get_nev(), "Új név", "a beírt szöveg elveszett");
        assert!(mezok.get_hiba().starts_with("Az albumot nem sikerült menteni"),
            "a hiba címe nem albumos: {}", mezok.get_hiba());
        assert_eq!(ini(k, "Egy")?, INI, "indexhiba mellett írt");
        let adat = super::AlbumAdat { token: "tok".into(), ..Default::default() };
        let (_, hiba, nyitva) = super::mentes(adat, &super::AlbumDef::default(),
            Some(k.gyorstar.clone()));
        assert!(hiba.is_some() && nyitva, "a hibaág nem nyitva hagy");
        Ok(())
    }
    fn eltunt(k: &mut Kornyezet) -> Eredmeny {
        let ini = INI.replace("date=2024-07-12", "date=regi-alak");
        fs::write(k.gyoker.join("Egy").join(".picasa.ini"), ini)?;
        nyit(k, "tok")?;
        assert_eq!(mezok(k).get_datum(), "regi-alak");
        kattint(k, MEGSE);
        zar(k)?;
        k.p.app.set_aktiv_album("eltunt-token".into());
        k.mappa_menu();
        k.nyitott_tetel("menuFolderEditDescription")?;
        k.p.kezelo.utem(&k.p.app);
        assert_eq!(k.lap(), AthelyezesLap::Nincs, "eltűnt albumra ablak nyílt");
        Ok(())
    }
    fn mappaablak(k: &mut Kornyezet) -> Eredmeny {
        k.p.app.set_aktiv_album("".into());
        let egy = k.gyoker.join("Egy");
        k.bal_kattintas_a_soron(&egy)?;
        k.mappa_menu();
        assert_eq!(fomenu_cime(k).as_deref(), Some("Mappa"));
        k.nyitott_tetel("menuFolderEditDescription")?;
        k.var("a mappa ablaka", |k| k.lap() == AthelyezesLap::UjMappa)?;
        assert!(!mezok(k).get_album_mod(), "album módban nyílt");
        atir(k, DATUM, "2024. 02. 30.");
        kattint(k, OK);
        billentyu(k, Key::Return);
        mentes_vege(k)?;
        assert_eq!(k.lap(), AthelyezesLap::UjMappa, "hibás dátummal bezárult");
        assert_eq!(mezok(k).get_datum(), "2024. 02. 30.");
        assert_eq!(ini(k, "Egy")?, ZENE_NELKUL);
        atir(k, DATUM, "2024. 07. 12.");
        kattint(k, NAPTAR_JEL);
        assert!(mezok(k).get_naptar_nyitva(), "a jelre nem nyílt meg a naptár");
        kattint(k, NAPTAR_17);
        assert_eq!(mezok(k).get_datum(), "2024. 07. 17.");
        assert!(!mezok(k).get_zene_be(), "a zene be van kapcsolva");
        kattint(k, ZENE_UTJA);
        gepel(k, "uj.mp3");
        assert_eq!(mezok(k).get_zene(), "", "a tiltott mezőbe írt");
        kattint(k, (439.0, 295.0));
        assert!(mezok(k).get_zene_be(), "a jelölő nem kapcsolt be");
        atir(k, ZENE_UTJA, "uj.mp3");
        assert_eq!(mezok(k).get_zene(), "uj.mp3");
        atir(k, DATUM, "2024. 07. 17.");
        billentyu(k, Key::Return);
        zar(k)?;
        k.mappa_menu();
        k.nyitott_tetel("menuFolderEditDescription")?;
        k.var("a mappa ablaka újra", |k| k.lap() == AthelyezesLap::UjMappa)?;
        assert_eq!(mezok(k).get_datum(), "2024. 07. 17.");
        assert_eq!(mezok(k).get_zene(), "uj.mp3");
        kattint(k, MEGSE);
        zar(k)
    }
}
