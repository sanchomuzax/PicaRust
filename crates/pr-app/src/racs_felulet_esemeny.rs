//! A felület szálának eseménysora: amit a rács, a menük és a párbeszédek a kezelőnek küldenek.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use crate::elrendezes;
use crate::racsmodell::Allapot;
use crate::AppWindow;

/// Ki kéri egy mappa újraolvasását.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ujraolvasas {
    /// A figyelő olvassa újra (poszter, #929).
    Figyelo,
    /// A képernyőfelvétel a saját mappáját a PicasaPy `indexScreenCapture` szerint egyszer
    /// beolvassa, akkor is, ha a mappa ki van zárva (#1017).
    Kepernyofelvetel,
}

/// A felosztás látott tartománya a kéréssel utazik (#1000): a mappa és az `elso`..`veg`
/// hely a látott sorokban, hogy a nyitás keresés nélkül jelöli ki a tartományt, és egy
/// eldobott vagy sorban elmaradt kérés nem hagyja bent a következő kérésnek.
pub(crate) type FelosztasTartomany = Option<(PathBuf, usize, usize)>;

pub(crate) enum FeluletiEsemeny {
    /// A mappa törlésének, eltávolításának és bélyegképfrissítésének lépései (#942).
    Mappa(crate::mappa_muveletek::MappaEsemeny),
    MappaValasztva(usize),
    MappaUtValasztva(String),
    /// A Nézet menü gyorsmappája: kilép a keresésből és az albumból, és megnyitja a mappát (#1311).
    GyorsmappaValasztva(String),
    /// Mappára kattintás élő keresés közben: a keresés marad, a rács a mappára szűkül (#1115).
    MappaSzukites(String),
    AlbumValasztva(String),
    KepKattintas(usize, bool, bool),
    /// A rács kijelölését mozgató billentyű szövege és a Shift állása (#1023).
    RacsBillentyu(String, bool),
    /// Gumikeret a rácsban (#966).
    Lasszo(Keret),
    /// Egy kép kijelölése az útja alapján (kilépés az Időrendből, #380).
    KepUtKijeloles(String),
    /// A mappa első képének kijelölése (kilépés az Időrendből album-nézetben).
    MappaElsoKepe(String),
    BelyegfeliratMod(String),
    MindenKijeloles,
    KijelolesMegforditasa,
    /// Az Esc a könyvtárban.
    KijelolesTorlese,
    /// A fájltípus-szűrés változott: kijelölés és filmszalag frissül (#1003).
    /// A néző horgonya, a csere előtti és utáni képek útvonalai (#1003).
    FajltipusSzuresValtozott(Option<PathBuf>, Vec<PathBuf>, Vec<PathBuf>),
    CellaMeret(f32),
    PicasaMappakUjratoltese(PathBuf),
    /// Egy mappa rendezése kész (#935): csak ez a mappa olvasódott újra.
    MappaRendezesKesz(crate::munkasok::Mappa),
    /// Mappasorrend-írási hiba a munkás szálról (#935).
    MappaRendezesHiba(String),
    /// Album kézi sorrendje kész (#970): token, az új sorrend útjai és a kimaradtak üzenete.
    AlbumRendezesKesz(String, Vec<PathBuf>, Option<String>),
    /// Importálás utáni újraolvasás: parancssori gyökérnél az importált célmappát is tölti (#777).
    ImportUtaniUjratoltes(PathBuf, Vec<PathBuf>),
    LeirasSzerkesztve(usize, String),
    CsillagozottakKijelolese,
    /// Saját csillagírás után: a kép új állapota; a csillagra szűrt nézet ehhez igazodik (#987).
    CsillagValtozott(HashMap<PathBuf, bool>),
    /// A rácsból mappára húzott kép (a lenyomott kép és a célmappa, #548).
    AthelyezesKerelem(usize, PathBuf),
    /// Kézi sorrend a rácson (#970): lenyomott kép és az ejtés pontja.
    KeziSorrendKerelem(usize, f32, f32),
    /// Válasz az áthelyezés párbeszédére (`AthelyezesAllapot.valasz`).
    AthelyezesValasz(i32),
    /// A vágólap beillesztése vagy a szövegréteg művelete.
    FajlmuveletKerelem(i32),
    /// A főmenü megnyitásakor frissítendő rendszer-vágólap állapota.
    RendszerVagolapKeres,
    /// Háttérszálas szövegréteg-beolvasás eredménye.
    SzovegVagolapOlvasva(PathBuf, Option<String>, bool),
    /// Háttérszálas szövegréteg-beillesztés eredménye; a képről átvett réteg a vágólapra kerül.
    SzovegVagolapIrva(Vec<PathBuf>, Result<Option<String>, String>),
    TorlesKesz(Vec<PathBuf>),
    /// Fájl > Áthelyezés új mappába, vagy ugyanez a kép helyi menüjéből; igaz értékkel
    /// Fájl > Új album (#602).
    AthelyezesUjMappaba(bool),
    AtnevezesKerelem,
    /// Mappa > Áthelyezés és a mappa helyi menüinek ugyanilyen pontja (#937).
    MappaAthelyezesKerelem(PathBuf),
    AthelyezesKerelemUtak(Vec<PathBuf>, PathBuf),
    TorlesKerelem(Vec<PathBuf>),
    AtnevezesKerelemUtak(Vec<PathBuf>),
    ExportalasKerelemUtak(Vec<PathBuf>),
    UjMappabaUtak(
        bool,
        Vec<PathBuf>,
        Option<String>,
        Option<PathBuf>,
        FelosztasTartomany,
    ),
    ImportalasKerelem,
    TalcaUjAlbumUtak(Vec<PathBuf>, Option<PathBuf>),
    /// A kép helyi menüjének sorba állított „Új album…” kérése: képek, dátum, célmappa (#1090).
    KepmenuUjAlbumUtak(Vec<PathBuf>, String, Option<PathBuf>),
    /// Sorba állított csillagozás: a mód és a rögzített képek (#1090).
    CsillagozasKerelem(
        crate::felulet::csoportos_szerkesztes_felulet::jelek::Csillagozas,
        Vec<PathBuf>,
    ),
    /// Sorba állított csoportos szerkesztés (forgatás, tükrözés, effekt, szöveg, visszavonás) (#1104).
    CsoportosKerelem(
        crate::felulet::csoportos_szerkesztes_felulet::CsoportosParancs,
        Vec<PathBuf>,
        bool,
    ),
    /// A nézőből kért effekt áthelyezés alatt: sor végén szerkesztőn át, különben kötegben (#1135).
    NezoEffektKerelem(&'static str, PathBuf),
    /// A képtálca sorba állított csillagozása (#1090).
    TalcaCsillagUtak(Vec<PathBuf>),
    /// Az albumsor menüjének kérése vagy háttérszálának válasza (#971).
    AlbumMenu(crate::felulet::albumtagsag_felulet::menu::AlbumMenuEsemeny),
    /// Sorba állított albumhoz adás (#1090).
    AlbumhozAdUtak(String, Vec<PathBuf>),
    /// Sorba állított albumból kivétel megerősítéssel (#1090).
    AlbumbolKivetelKerelem(String, Vec<PathBuf>),
    /// Sorba állított albumból kivétel megerősítés nélkül (#1090).
    AlbumbolKivetelUtak(String, Vec<PathBuf>),
    /// A sorból indított megerősítő ablak elfogadása utáni kivétel (#1090).
    SorbanAlltAlbumbolKivesz(String, Vec<PathBuf>),
    /// A sorból indított csillag- vagy albumírás befejeződött vagy elvetődött (#1090).
    SorbanAlltIrasKesz,
    /// Sorba állított háttérkép-kérés a rögzített képpel (#1090).
    HatterkepKerelemUt(PathBuf),
    /// A sorból indított képtörlés vége; idegen törlés vége nem ez.
    SorbanAlltTorlesKesz,
    /// A sorból vett törlés futó idegen törlésnek ütközött, a sor elejére kerül vissza.
    SorbanAlltTorlesVissza(Vec<PathBuf>),
    /// A sorban álló mappatörlés vagy eltávolítás mappája már nincs a régi helyén.
    SorbanAlltMappaElmaradt,
    MappaTulajdonsagKerelem(PathBuf),
    /// Fájl > Kép exportálása mappába, Ctrl+Shift+S vagy a tálca gombja (#738).
    ExportalasKerelem,
    /// Létrehozás > Beállítás háttérképként… (#930).
    HatterkepKerelem,
    /// Válasz a háttérkép megerősítésére.
    HatterkepValasz(bool),
    /// Válasz az exportálás párbeszédére (0: Mégse, 1: Exportálás, 2: Tallózás).
    ExportalasValasz(i32),
    /// Az új mappa ablakának zene `Tallózás…` gombja.
    AthelyezesZeneTallozas,
    /// A Mentés után frissült bélyegképsorok azonnali újrarajzolása (#872).
    SorokValtoztak(Vec<usize>),
    /// Effektus beillesztés vagy visszavonás után frissülő sorok és képek (#943).
    EffektusSorokValtoztak(Vec<usize>, Vec<PathBuf>),
    RejtettKepekKapcsolo,
    RejtettJelszoKezelesKerve,
    RejtettJelszoImport,
    Gyujtemeny(super::super::oldalsav_felulet::gyujtemenyek::GyujtemenyEsemeny),
    RejtettJelszoBekuldes(String),
    RejtettJelszoCsereKerve,
    RejtettJelszoTorlesKerve,
    RejtettJelszoMegse,
    TulajdonsagokKapcsol,
    /// Egy mappába a program új képeket írt: újra kell olvasni.
    MappaUjraolvasas(PathBuf, Ujraolvasas),
    /// A képtálca kérése vagy háttérszálának válasza (#967).
    Talca(crate::keptalca::felulet::TalcaEsemeny),
    /// A sérült kép elrejtésének elfogadása vagy elvetése a párbeszédben (#987).
    SerultKepekElrejtese,
    SerultKepekElvetese,
}

/// A gumikeret állása: mappa, két sarok (x1, y1, x2, y2) rácskoordinátában, Ctrl, Shift, felengedés.
pub(crate) type Keret = (usize, f32, f32, f32, f32, bool, bool, bool);

/// Ctrl+Home és Ctrl+End: csak a rács görög, a kijelölés és az oldalsáv érintetlen
/// (PicasaPy `LightboxFeed.qml`, `scrollToFeedEdge`).
pub(crate) fn konyvtar_szelere(app: &AppWindow, allapot: &RefCell<Allapot>, vegere: bool) {
    if !vegere {
        app.set_gorgetes(0.0);
        return;
    }
    // szűrés közben az utolsó látszó mappa számít
    let utolso = elrendezes::utolso_mappa(&allapot.borrow().sorok);
    if let Some(mappa) = utolso {
        super::mappa_valasztasa(app, allapot, mappa);
    }
}

/// A rácsban megnyitott kép előnézetét azonnal, a teljes képet háttérben kéri.
pub(crate) fn kep_megnyitasa(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    id: usize,
    ki: &Sender<crate::felulet::munkasok::Eredmeny>,
) -> bool {
    let (foto, elonezet, megnyitas_sorszam, fuggoben_levo_szerkesztes) = {
        let mut allapot = allapot.borrow_mut();
        let Some((foto, elonezet)) = allapot.megnyit(id) else {
            return false;
        };
        let megnyitas_sorszam = allapot.nagy_kep_sorszam_novel();
        let fuggoben_levo_szerkesztes = allapot.fuggoben_levo_szerkesztes(&foto.ut);
        (foto, elonezet, megnyitas_sorszam, fuggoben_levo_szerkesztes)
    };
    app.set_nezo_cim(foto.ut.display().to_string().into());
    // az előnézet a rács már elforgatott bélyegképe: a forgatás a nagy képpel jön (#683)
    app.set_nezo_forgatas(0);
    crate::nezo_felirat::elonezet_latszik(app, true);
    app.set_nezo_kep(elonezet.unwrap_or_default());
    app.set_nezo_aktualis_video(crate::felulet::nezo_felulet::foto_video_e(&foto));
    if !app.get_nezo_nyitva() {
        app.set_nezo_nyitva(true);
    }
    crate::hisztogram::megnyitott_kep_betoltese(
        id,
        megnyitas_sorszam,
        foto,
        fuggoben_levo_szerkesztes,
        ki.clone(),
    );
    true
}
