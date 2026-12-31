//! A program állapotának az a része, amelytől a menü engedélyei és pipái függnek.

use slint::{ComponentHandle, Model};

use crate::athelyezes::mappa::vedett::athelyezheto;
use crate::gyorsbill::{self, Felulet, Nezettipus};
use crate::lemezen_megkeres_felulet::megnyitott_mappa;
use crate::{
    AppWindow, AthelyezesAllapot, DiavetitesAllapot, HelyiMenuAllapot, MentesAllapot,
    NezetMenuAllapot, SzovegMenuAllapot,
};

/// A program állapotának az a része, amelytől a menü függ.
#[derive(Debug, Clone)]
pub(super) struct ProgramAllapot {
    pub(super) nezo_nyitva: bool,
    pub(super) nezo_van_celkep: bool,
    pub(super) mappak: usize,
    pub(super) aktiv_mappa_van_kep: bool,
    pub(super) van_kep: bool,
    pub(super) van_kijeloles: bool,
    pub(super) van_foto_kijeloles: bool,
    /// Van-e legalább egy, saját `hidden=yes` jelzőjű kép a kijelölésben.
    pub(super) van_rejtett_kijeloles: bool,
    /// A rács helyi menüjének jobb kattintott képe még a kijelölés előtt.
    pub(super) helyi_kep_celpont: bool,
    /// Élő-e a Beillesztés pont (PicasaPy `clipboardHasFiles && clipboardPasteAllowed`).
    pub(super) fajl_vagolap_beillesztheto: bool,
    /// Kezeli-e a Ctrl+V a fájlbeillesztést; üres vágólapnál is, mert akkor üzen.
    pub(super) beillesztes_billentyu: bool,
    /// Az első kijelölt képen van másolható szövegréteg.
    pub(super) kijelolt_szoveg_van: bool,
    /// A belső szövegréteg-vágólap nem üres.
    pub(super) szoveg_vagolap_van: bool,
    /// Van-e a Mentés céljai között el nem mentett szerkesztés (#872).
    pub(super) van_mentendo: bool,
    /// Van-e a kijelölésben visszaállítható eredeti kép (#873).
    pub(super) van_visszaallithato: bool,
    pub(super) nezo_video: bool,
    pub(super) tulajdonsag_nyitva: bool,
    pub(super) diavetites_fut: bool,
    /// Fut-e háttérkép-beállítás; ilyenkor a Create menüpont tiltott (#930).
    pub(super) hatterkep_fut: bool,
    /// Saját album (vagy belső gyűjtemény) látszik a rácsban.
    pub(super) album_nezet: bool,
    /// Van-e mit nyitnia a leírás tételének: albumban a Csillagozott kivételével mindig,
    /// mappanézetben megnyitott mappánál (PicasaPy `menuFolderEditDescription`, #1038).
    pub(super) tulajdonsag_nyithato: bool,
    /// A bal oldalsáv nézetmenüjének pipái és engedélyei.
    pub(super) nezet: NezetMenuAllapot,
    pub(super) belyegfelirat_mod: String,
    pub(super) rejtettek_latszanak: bool,
    /// A jobb kattintott szövegmező állapota a menü megnyitásakor.
    pub(super) szoveg_kijelolve: bool,
    pub(super) szoveg_nem_ures: bool,
    pub(super) szoveg_beillesztheto: bool,
    pub(super) szoveg_visszavonhato: bool,
    /// Csak olvasható mező: a módosító parancsai tiltottak (#874).
    pub(super) szoveg_csak_olvashato: bool,
    pub(super) van_masolat: bool,
    pub(super) van_visszavonas: bool,
    /// A rács bélyegmérete a csúszka szerint.
    pub(super) cella_meret: f32,
    pub(super) mappa_menu: crate::mappa_muveletek::MenuAllapot,
    /// Nyitott effekt paraméterpanelnél a Kép menü tételei szürkék.
    pub(super) param_panel_nyitva: bool,
    /// A nyitott mappa áthelyezhető-e (#937): a PicasaPy `folderMoveEnabled` szabálya.
    pub(super) aktiv_mappa_athelyezheto: bool,
    /// A jobb kattintott mappasor áthelyezhető-e (#937).
    pub(super) helyi_mappa_athelyezheto: bool,
}

impl ProgramAllapot {
    pub(super) fn olvas(app: &AppWindow) -> Self {
        let mappalista = app.get_mappak();
        let aktiv_mappa = usize::try_from(app.get_aktiv_mappa())
            .ok()
            .and_then(|index| mappalista.row_data(index))
            .or_else(|| mappalista.row_data(0));
        let nezo_nyitva = app.get_nezo_nyitva();
        let nezo_filmszalag = app.get_nezo_filmszalag();
        let nezo_van_celkep = (0..nezo_filmszalag.row_count()).any(|index| {
            nezo_filmszalag
                .row_data(index)
                .is_some_and(|cella| cella.aktualis)
        });
        let van_mappakep = (0..mappalista.row_count())
            .any(|index| mappalista.row_data(index).is_some_and(|mappa| mappa.db > 0));
        let szoveg = app.global::<SzovegMenuAllapot>();
        let fajl_vagolap = app.global::<AthelyezesAllapot>();
        let celmappa = megnyitott_mappa(app);
        let vagolap = fajl_vagolap.get_fajl_vagolap_utak();
        let aktiv_album = app.get_aktiv_album();
        let sajat_album = !nezo_nyitva && !aktiv_album.is_empty() && !aktiv_album.starts_with(']');
        let nem_nezo = !nezo_nyitva;
        let van_rejtett_kijeloles = rejtett_kijeloles(app);
        // A billentyűs parancs a beillesztéskor olvas, a menünyitás háttérszála tölti a menüállapotot.
        let rendszer = fajl_vagolap.get_rendszer_vagolap_van();
        let rendszer_olvasva = fajl_vagolap.get_rendszer_vagolap_olvasva();
        let rendszer_utak = fajl_vagolap.get_rendszer_vagolap_utak();
        let utak: Vec<String> = if rendszer_olvasva {
            rendszer_utak.iter().map(|ut| ut.to_string()).collect()
        } else {
            vagolap.iter().map(|ut| ut.to_string()).collect()
        };
        let szabaly = crate::fajlmuveletek::UtSzabaly::futo();
        let feloldott_cel = celmappa.as_ref().and_then(|cel| {
            let egyezik =
                std::path::Path::new(fajl_vagolap.get_vagolap_cel_ut().as_str()) == cel.as_path();
            let kulcs = fajl_vagolap.get_vagolap_cel_kulcs();
            (egyezik && !kulcs.is_empty()).then(|| kulcs.to_string())
        });
        let cel_kulcs = feloldott_cel.or_else(|| {
            celmappa
                .as_ref()
                .map(|cel| crate::fajlmuveletek::utkulcs(cel, szabaly))
        });
        let vizsgalt = fajl_vagolap.get_vagolap_vizsgalt_utak();
        let kulcsok = fajl_vagolap.get_vagolap_szulo_kulcsok();
        let kulcsok_ervenyesek = vizsgalt.row_count() == utak.len()
            && kulcsok.row_count() == utak.len()
            && utak.iter().enumerate().all(|(i, ut)| {
                vizsgalt
                    .row_data(i)
                    .is_some_and(|v| v.as_str() == ut.as_str())
            });
        let mind_helyben = !utak.is_empty()
            && cel_kulcs.as_ref().is_some_and(|cel_kulcs| {
                utak.iter().enumerate().all(|(i, ut)| {
                    let szulo = if kulcsok_ervenyesek {
                        kulcsok.row_data(i).map(|k| k.to_string())
                    } else {
                        crate::fajlmuveletek::ut_szulo_kulcs(std::path::Path::new(ut), szabaly)
                    };
                    szulo.as_ref() == Some(cel_kulcs)
                })
            });
        let fajl_vagolap_beillesztheto =
            nem_nezo && !utak.is_empty() && (sajat_album || !mind_helyben);
        let beillesztes_billentyu = nem_nezo && (sajat_album || rendszer || !mind_helyben);
        Self {
            nezo_nyitva,
            nezo_van_celkep,
            mappak: mappalista.row_count(),
            aktiv_mappa_van_kep: aktiv_mappa.as_ref().is_some_and(|mappa| mappa.db > 0),
            van_kep: nezo_nyitva || van_mappakep || !app.get_aktiv_album().is_empty(),
            van_kijeloles: app.get_van_kijeloles(),
            van_rejtett_kijeloles,
            helyi_kep_celpont: app.global::<HelyiMenuAllapot>().get_kattintott() >= 0,
            // a rács üteme a fotójelző frissítése nélkül is törölheti a kijelölést
            van_foto_kijeloles: app.get_van_kijeloles() && app.get_van_foto_kijeloles(),
            fajl_vagolap_beillesztheto,
            beillesztes_billentyu,
            kijelolt_szoveg_van: fajl_vagolap.get_kijelolt_szoveg_van(),
            szoveg_vagolap_van: fajl_vagolap.get_szoveg_vagolap_van(),
            nezo_video: app.get_nezo_aktualis_video(),
            tulajdonsag_nyitva: app.global::<crate::TulajdonsagAllapot>().get_nyitva(),
            van_mentendo: app.global::<MentesAllapot>().get_van_menu_mentendo(),
            van_visszaallithato: app.global::<MentesAllapot>().get_van_visszaallithato(),
            diavetites_fut: app.global::<DiavetitesAllapot>().get_nyitva(),
            hatterkep_fut: app
                .global::<crate::felulet_generalt::HatterkepAllapot>()
                .get_fut(),
            album_nezet: !app.get_aktiv_album().is_empty(),
            tulajdonsag_nyithato: match aktiv_album.as_str() {
                "" => celmappa.is_some(),
                album => album != "]star",
            },
            nezet: app.get_nezet_menu(),
            belyegfelirat_mod: app.get_belyegfelirat_mod().to_string(),
            rejtettek_latszanak: app
                .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
                .get_rejtettek_latszanak(),
            szoveg_kijelolve: szoveg.get_kijelolt(),
            szoveg_nem_ures: szoveg.get_nem_ures(),
            szoveg_beillesztheto: szoveg.get_beillesztheto(),
            szoveg_visszavonhato: szoveg.get_visszavonhato(),
            szoveg_csak_olvashato: szoveg.get_csak_olvashato(),
            van_masolat: crate::felulet::effektus_vagolap_felulet::van_masolat(),
            van_visszavonas: crate::felulet::effektus_vagolap_felulet::van_visszavonas(),
            cella_meret: app.get_cella_meret(),
            mappa_menu: crate::mappa_muveletek_felulet::menu_allapot(app),
            param_panel_nyitva: app
                .global::<crate::EffektAllapot>()
                .get_param_panel_nyitva(),
            aktiv_mappa_athelyezheto: app.get_aktiv_album().is_empty()
                && megnyitott_mappa(app).is_some_and(|ut| athelyezheto(&ut.to_string_lossy())),
            helyi_mappa_athelyezheto: athelyezheto(
                &app.global::<HelyiMenuAllapot>().get_mappa_ut(),
            ),
        }
    }
}

/// A már felépített rácsmodellből olvassa a kijelölt képek rejtett jelzőjét. Nem indít lemez- vagy
/// adatbázis-lekérdezést, a bélyegképek beolvasását pedig a rács modellje a saját háttérsorán kezeli.
fn rejtett_kijeloles(app: &AppWindow) -> bool {
    let cel = if app.get_nezo_nyitva() {
        let filmszalag = app.get_nezo_filmszalag();
        (0..filmszalag.row_count()).find_map(|sor| {
            filmszalag
                .row_data(sor)
                .filter(|cella| cella.aktualis)
                .and_then(|cella| usize::try_from(cella.id).ok())
        })
    } else {
        None
    };
    let sorok = app.get_sorok();
    for sor in 0..sorok.row_count() {
        let Some(sor) = sorok.row_data(sor) else {
            continue;
        };
        for index in 0..sor.cellak.row_count() {
            let Some(cella) = sor.cellak.row_data(index) else {
                continue;
            };
            if cella.rejtett
                && (cel == Some(cella.id as usize)
                    || (!app.get_nezo_nyitva() && cella.kijelolt))
            {
                return true;
            }
        }
    }
    false
}

/// A billentyű feloldásához a program mostani állapota. A keresőmező a saját billentyűit maga
/// kapja, ezért ide szövegmező fókusza nélkül érkezik esemény; a mezőből jövő Ctrl+F-hez a
/// kereső mezőit a `ablak::feloldasi_allapot` tölti ki. Ami még nincs a programban (projektlap,
/// képtálca), az nem aktív.
pub(super) fn billentyu_allapot(allapot: &ProgramAllapot) -> gyorsbill::Allapot {
    gyorsbill::Allapot {
        felulet: if allapot.nezo_nyitva {
            Felulet::Nezo
        } else {
            Felulet::Racs
        },
        nezettipus: if allapot.album_nezet {
            Nezettipus::Album
        } else {
            Nezettipus::Mappa
        },
        szovegmezo_fokuszban: false,
        keresomezo_fokuszban: false,
        kereses_aktiv: false,
        diavetites_fut: allapot.diavetites_fut,
        // albumban nincs megnyitott mappa: az F5 ott tiltott (#1001)
        aktiv_konyvtari_mappa: !allapot.album_nezet,
        van_nyitott_projektlap: false,
        aktualis_mappa_utvonala_nem_ures: allapot.mappak > 0,
        // a kötések csak azt nézik, van-e kijelölés
        kijelolt_sorok: usize::from(allapot.van_kijeloles),
        aktualis_nezet_ures: !allapot.aktiv_mappa_van_kep,
        nezoben_aktualis_kep: allapot.nezo_nyitva,
        megnyitott_sajat_album_ures: false,
        mentetlen_szerkesztes_a_celban: allapot.van_mentendo,
        beillesztes_engedelyezett: allapot.beillesztes_billentyu,
        talcaban_van_kijeloles: false,
    }
}

/// Élő-e a lemezről törlés: albumban nem, különben nézőben vagy kijelölésnél.
pub(super) fn torles_engedelyezett(album: bool, nezo: bool, kijeloles: bool) -> bool {
    !album && (nezo || kijeloles)
}
