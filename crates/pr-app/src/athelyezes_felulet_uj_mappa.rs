//! Az „Áthelyezés új mappába” ablak (#548): megnyitás, válasz, majd a mappa létrehozása és a
//! kötegelt áthelyezés háttérszálon. Mérce: PicasaPy `moveSelectionToNewFolder`: az OK után nincs
//! külön megerősítés, névütközésnél átnevezés. A zene `Tallózás…` gombja (#562) a fájlválasztót
//! szintén háttérszálon nyitja, hogy a felület közben éljen.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use pr_ini::tulajdonsag::MappaTulajdonsagok;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::athelyezes::{self, naptar, uj_mappa};
use crate::fajlvalaszto::{self, FajlValaszto};
use crate::{
    AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, NaptarNap, UjMappaAllapot,
};

/// A PicasaPy `untitledFolderName`.
const NEVTELEN: &str = "Névtelen";

/// A zenefájl választása: a cserélhető választó és a nyitva lévő ablak eredménye.
pub(super) struct ZeneValasztas {
    pub(super) valaszto: FajlValaszto,
    pub(super) fut: Option<Receiver<Result<Option<PathBuf>, String>>>,
}

impl Default for ZeneValasztas {
    fn default() -> Self {
        Self {
            valaszto: fajlvalaszto::rendszer_valaszto(),
            fut: None,
        }
    }
}

/// Az ablak visszahívásai: a zene gombja, a dátum ellenőrzése és a lenyíló naptár.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let mezok = app.global::<UjMappaAllapot>();
    let ki = felulet_ki.clone();
    mezok.on_zene_tallozas(move || {
        let _ = ki.send(FeluletiEsemeny::AthelyezesZeneTallozas);
    });
    mezok.on_datum_jo(|szoveg| uj_mappa::datum_iso(&szoveg).is_some());
    let gyenge = app.as_weak();
    mezok.on_naptar_nyit(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mezok = app.global::<UjMappaAllapot>();
        let datum = mezok.get_datum();
        mezok.set_naptar_honap(naptar::mutatott_honap(&datum, &mezok.get_ma()));
        mezok.set_naptar_valasztott(datum);
        mezok.set_naptar_nyitva(true);
    });
    mezok.on_naptar_cim(|honap| naptar::cim(honap).into());
    mezok.on_naptar_napok(|honap, valasztott| {
        let valasztott = uj_mappa::datum_iso(&valasztott);
        let napok: Vec<NaptarNap> = naptar::racs(honap)
            .into_iter()
            .map(|nap| NaptarNap {
                szam: nap.nap.to_string().into(),
                mezo: uj_mappa::datum_mezo(&nap.iso).into(),
                sajat: nap.sajat_honap,
                valasztott: valasztott.as_deref() == Some(nap.iso.as_str()),
            })
            .collect();
        ModelRc::new(VecModel::from(napok))
    });
}

impl AthelyezesKezelo {
    /// Az ablak a PicasaPy `openFor` kezdőértékeivel; kijelölés nélkül nem nyílik. A `felvetel` a
    /// fókuszban lévő kép ideje, a `ma` a mai nap ISO alakban.
    pub(in super::super) fn uj_mappa_nyitas(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        felvetel: Option<&str>,
        ma: &str,
    ) {
        let mezok = app.global::<UjMappaAllapot>();
        let album = mezok.get_album_mod();
        if !matches!(self.szakasz, Szakasz::Nyugalom) || (!album && utak.is_empty()) {
            return;
        }
        // album módban a kijelölés nem számít (PicasaPy-mérés): a cél az
        // aktuális mappa ini-je, a dátum a mai nap
        let utak = if album {
            aktualis_mappa(app)
                .map(|mappa| vec![mappa.join(".picasa.ini")])
                .unwrap_or_default()
        } else {
            utak
        };
        mezok.set_nev(NEVTELEN.into());
        let datum = if album {
            ma.to_owned()
        } else {
            uj_mappa::kezdo_datum(felvetel, ma)
        };
        mezok.set_datum(uj_mappa::datum_mezo(&datum).into());
        mezok.set_zene_be(false);
        mezok.set_zene(Default::default());
        mezok.set_zene_hiba(Default::default());
        // egy korábbi, még nyitott választó eredménye nem ide tartozik
        self.zene.fut = None;
        mezok.set_hely(Default::default());
        mezok.set_leiras(Default::default());
        mezok.set_naptar_nyitva(false);
        mezok.set_ma(ma.into());
        app.global::<AthelyezesAllapot>()
            .set_lap(AthelyezesLap::UjMappa);
        self.szakasz = Szakasz::UjMappa(utak);
    }

    /// A `Tallózás…`: csak bejelölt zenénél, egyszerre egy választóval, külön szálon.
    pub(in super::super) fn zene_tallozas(&mut self, app: &AppWindow) {
        let mezok = app.global::<UjMappaAllapot>();
        let nyitva = matches!(self.szakasz, Szakasz::UjMappa(_));
        if !nyitva || !mezok.get_zene_be() || self.zene.fut.is_some() {
            return;
        }
        mezok.set_zene_hiba(Default::default());
        let valaszto = Arc::clone(&self.zene.valaszto);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(valaszto(&fajlvalaszto::zene_szuro()));
        });
        self.zene.fut = Some(be);
    }

    /// Az időzítőütemben: a választott útvonal a mezőbe kerül, Mégse után a mező marad.
    pub(super) fn zene_utem(&mut self, app: &AppWindow) {
        let Some(be) = &self.zene.fut else { return };
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => eredmeny,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("a választó megszakadt".to_owned()),
        };
        self.zene.fut = None;
        let mezok = app.global::<UjMappaAllapot>();
        match eredmeny {
            Ok(Some(ut)) => mezok.set_zene(ut.to_string_lossy().as_ref().into()),
            Ok(None) => {}
            Err(hiba) => {
                crate::naplo(&format!("zene tallozas: {hiba}"));
                mezok.set_zene_hiba(format!("A fájlválasztó nem indult el: {hiba}").into());
            }
        }
    }

    /// OK vagy Enter: a mappa az első kép mappájában jön létre, a képek oda kerülnek.
    pub(super) fn uj_mappa_valasz(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        kod: i32,
        gyorstar: Option<&Path>,
    ) {
        if app.global::<UjMappaAllapot>().get_album_mod() {
            self.uj_album_valasz(app, utak, kod, gyorstar);
            return;
        }
        bezar(app);
        self.zene.fut = None;
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let nev = mezok.get_nev().to_string();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let tulajdonsagok = MappaTulajdonsagok {
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let eredmeny = utak
                .first()
                .and_then(|ut| ut.parent())
                .ok_or_else(|| "a kép mappája ismeretlen".to_owned())
                .and_then(|szulo| uj_mappa::letrehoz(szulo, &nev, &tulajdonsagok))
                .and_then(|cel| {
                    athelyezes::bemenet_beolvas(utak, &cel)
                        .map_err(|hiba| format!("{}: {hiba}", cel.display()))
                });
            let _ = ki.send(eredmeny);
        });
        self.szakasz = Szakasz::UjMappaElokeszites(be);
    }

    fn uj_album_valasz(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        kod: i32,
        gyorstar: Option<&Path>,
    ) {
        bezar(app);
        self.zene.fut = None;
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let Some(mappa) = utak.first().and_then(|ut| ut.parent()).map(PathBuf::from) else {
            app.global::<HibasavAllapot>()
                .set_szoveg("Az albumot indexelt képmappába kell menteni.".into());
            return;
        };
        let Some(gyorstar) = gyorstar else {
            app.global::<HibasavAllapot>()
                .set_szoveg("Az albumot indexelt képmappába kell menteni.".into());
            return;
        };
        let album = AlbumMezok {
            nev: mezok.get_nev().into(),
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        // A PicasaPy a tag nélküli albumot a profil-indexbe menti (#602).
        let nev = album_mezo(&album.nev);
        let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ =
                ki.send(albumot_ir(&index_ut, &mappa, &album).map(|azonosito| (azonosito, nev)));
        });
        self.szakasz = Szakasz::UjAlbum(be);
    }
}

struct AlbumMezok {
    nev: String,
    datum: String,
    zene_be: bool,
    zene: String,
    hely: String,
    leiras: String,
}

fn aktualis_mappa(app: &AppWindow) -> Option<PathBuf> {
    let mappak = app.get_mappak();
    let sor = usize::try_from(app.get_aktiv_mappa()).ok();
    let elem = sor
        .and_then(|i| mappak.row_data(i))
        .filter(|e| e.fajta == "folder" && !e.ut.is_empty())?;
    Some(PathBuf::from(elem.ut.as_str()))
}

fn album_token() -> String {
    let mut bajtok = [0_u8; 16];
    let olvasott = std::fs::File::open("/dev/urandom")
        .and_then(|mut fajl| std::io::Read::read_exact(&mut fajl, &mut bajtok))
        .is_ok();
    if !olvasott {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |ido| ido.as_nanos());
        let kevert = nanos ^ u128::from(std::process::id()) << 64;
        bajtok = kevert.to_be_bytes();
    }
    bajtok.iter().map(|b| format!("{b:02x}")).collect()
}

fn album_mezo(ertek: &str) -> Option<String> {
    let egy_soros = ertek.replace(['\r', '\n'], " ");
    let vagott = egy_soros.trim();
    (!vagott.is_empty()).then(|| vagott.to_owned())
}

/// A PicasaPy módjára az üres album mezőit a profil-indexbe menti.
fn albumot_ir(index_ut: &Path, mappa: &Path, album: &AlbumMezok) -> Result<String, String> {
    let token = album_token();
    let adat = pr_index::IndexUresAlbum {
        token: token.clone(),
        mappa: mappa.to_path_buf(),
        nev: album_mezo(&album.nev),
        datum: album.datum.clone(),
        hely: album.hely.clone(),
        leiras: album.leiras.clone(),
        zene_be: album.zene_be,
        zene: album.zene.clone(),
    };
    let _sor = crate::index_sor::sorra_var(index_ut);
    let mut index = pr_index::Index::megnyit(index_ut)
        .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))?;
    let indexelt = index
        .ures_albumot_ment(&adat)
        .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))?;
    if !indexelt {
        return Err("Az albumot indexelt képmappába kell menteni.".to_owned());
    }
    Ok(token)
}

#[cfg(test)]
mod tesztek {
    use super::super::super::racs_tesztek::Proba;
    use super::*;
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, SharedString};

    struct IdeiglenesMappa(PathBuf);

    impl std::ops::Deref for IdeiglenesMappa {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for IdeiglenesMappa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn ideiglenes_mappa(nev: &str) -> Result<IdeiglenesMappa, String> {
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-602-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        std::fs::write(
            ut.join(".picasa.ini"),
            "[.album:regi]\r\nname=Regi album\r\ntoken=regi\r\n[b.jpg]\r\nstar=yes\r\n",
        )
        .map_err(|h| h.to_string())?;
        Ok(IdeiglenesMappa(ut))
    }

    fn rajzol(proba: &Proba) -> Vec<slint::Rgb8Pixel> {
        proba.ablak.request_redraw();
        let magassag = proba.ablak.size().height as usize;
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        puffer
    }

    fn parbeszed_elmozdulas(magassag: u32) -> f32 {
        ((magassag as f32 - 315.0) / 2.0).round() - 183.0
    }

    fn kattint(proba: &mut Proba, x: f32, y: f32) {
        rajzol(proba);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        proba.kezelo.utem(&proba.app);
        rajzol(proba);
    }

    fn gepel(proba: &mut Proba, szoveg: &str) {
        for betu in szoveg.chars() {
            let text: SharedString = betu.to_string().into();
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
        proba.kezelo.utem(&proba.app);
    }

    #[path = "athelyezes_felulet_uj_mappa_602_tesztek.rs"]
    mod album_602;
}
