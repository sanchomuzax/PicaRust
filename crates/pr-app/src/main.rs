//! PicaRust képtárnéző alkalmazás Slint-felülettel.
//!
//! `picarust [--gyoker <mappa>] [--modell <onnx>] [--gyorstar <mappa>]`
//! `picarust --modell <onnx> --onteszt <kép>`: a modell betöltődik és talál-e arcot.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ablak_ikon;
mod beallitas;
mod beallitas_ertekek;
mod beallitas_nyelv;
mod beallitas_tar;
mod beallitasok_felulet;
mod poszter;
mod poszter_felulet;
mod poszter_papir;
// A rács bélyegképei a meglévő szerkesztésekkel (#549).
mod belyeg_szerkesztes;
// A mentett felirat a rács bélyegképén (#813).
mod belyeg_szoveg;
mod effekt_csempek;
mod effekt_katalogus;
mod effekt_parameterek;
mod effekt_szinpaletta;
// A Finomhangolás fül pipettájának és szín-pálcájának képi számításai (#551).
mod elrendezes;
// Az exportálás felület nélküli motorja (#603).
pub mod exportalas;
mod figyelmezteto_felulet;
mod finomhangolas_minta;
// A háttérkép motorja felület nélkül (#930).
pub mod hatterkep;
// Az első indítás beolvasási kérdésének felület nélküli része (#410).
mod duplikatum;
mod duplikatum_felulet;
mod elso_inditas;
mod feladat;
mod felulet;
mod foablak_geometria;
mod gyorsnezo_932;
mod hisztogram;
mod huzas_felvetel;
mod kepalairas_mentes;
// A Print Screen képernyőfelvétele (#1017).
mod kepernyofelvetel;
mod lomtar;
mod mentesi_ellenorzes;
// Az induló beolvasás és a mappafigyelő gyökerei (#410).
mod oldalsav;
mod programnev;
mod rendszer_vagolap;
// A Windows valódi (átirányított) rendszermappái (#662).
mod rendszermappak_windows;
// A Címkék panel felület nélküli modellje (#311).
pub mod cimkepanel;
#[path = "cimkepanel_munkas.rs"]
pub(crate) mod cimkepanel_munkas;
#[path = "cimkepanel_felulet.rs"]
pub(crate) mod cimkepanel_felulet;
pub mod idobelyeg;
mod idobelyeg_iras;
pub mod idorend;
pub mod idorend_bemenet;
pub mod importalas;
mod importalas_felulet_beallitas;
mod importalas_felulet_eszkozok;
mod importalas_felulet_munkas;
pub mod kijeloles;
// A modell nyilvános, felülettől független API-ja a következő bekötő munkához kell.
pub mod mappafa;
pub mod mappakezelo_megerosites;
mod mappakezelo_utvonalak;
// A mappalista nézetmenüjének felület és lemez nélküli modellje (#324).
pub mod mappalista_nezet;
pub mod mappapanel_megerosites;
// A mappalista Albumok szakaszának felülettől független modellje.
mod album_nezet;
pub mod albumlista;
mod albumok_felulet;
mod albumok_olvasas;
mod index_sor;
mod olvasatlan_torles;
mod rejtett_mappak_pending;
// A rács bélyegképfeliratának felülettől független modellje.
pub mod belyegfelirat;
// A főmenüsor felület nélküli adatmodellje.
pub mod menusor;
// A főablak gyorsbillentyűinek felület nélküli modellje.
pub mod gyorsbill;
// A menüsor és a gyorsbillentyűk bekötése a főablakba (#350).
mod lemezen_megkeres;
mod lemezen_megkeres_felulet;
// Az asztali fájl és a képek telepítése induláskor Linuxon (#1147).
#[cfg(target_os = "linux")]
mod linux_asztali;
mod mappakezelo_felulet;
mod menusor_felulet;
// A Nézet menü Kis és Normál indexképek tétele (#528).
mod indexkep_meret;
// A mappa törlése, eltávolítása, elrejtése és bélyegképfrissítése (#942).
mod mappa_muveletek;
mod mappa_muveletek_felulet;
// Az F5 újraolvasásainak sora (#1001).
mod mappa_f5;
mod picasa_atvetel_felulet;
// A helyi menük felület nélküli adatmodellje.
pub mod helyimenu;
// A helyi menük bekötése a rácsba és a bal oldalsávba (#357).
mod helyimenu_felulet;
mod szovegmenu_felulet;
mod teljes_rajz;
mod tomorit_felulet;
mod webexport_adat;
mod webexport_felulet;
mod webexport_ftp;
mod webexport_kepek;
mod webexport_motor;
mod webexport_sablonok;
#[cfg(test)]
mod webexport_tesztek;
mod webexport_tpl;
mod webexport_vedelem;
// Az Időrend nézet bekötése a főablakba (#375).
mod idorend_felulet;
// A diavetítés modellje és felületi bekötése (#403).
pub mod diavetites;
mod diavetites_atmenet;
mod diavetites_felulet;
mod diavetites_ikonok;
// A dia kirajzolt képe a réteg fizikai méretében (#638).
mod diavetites_kijelzo;
// Az Időrend kártyajelöltjei a mappalistából és az albumlistából (#380).
mod idorend_kartyak;
// A mappa tulajdonságai párbeszéd felület nélküli modellje; a Slint-bekötés külön feladat.
pub mod mappa_tulajdonsag;
// A képtálca felület nélküli modellje és vezérlő-engedélyezése (#278).
pub mod keptalca;
mod level;
// A képek mappába áthelyezésének és másolásának felület nélküli modellje (#302).
pub mod adatbazis_athelyezes;
pub mod fajlmuveletek;
// A terv végrehajtása a lemezen (#548).
mod athelyezes;
// A rendszer fájlválasztója külső folyamatként (#562).
mod fajlvalaszto;
pub mod gyujtemeny_jelszo;
// A geotagok törlésének és a hely módosításának megerősítő modellje (#334).
pub mod helyek_megerosites;
pub mod megnyitas_ezzel;
// A Társítás (Megnyitás ezzel) bekötése a főablakba (#332).
mod megnyitas_ezzel_felulet;
mod mentes_ertesito;
pub mod mentes_keszlet;
// A Mentés másként és a Másolat mentése magja (#601); a menübeli bekötés külön szelet.
mod mentes_eredeti_felulet;
pub mod mentes_masolat;
mod munkasok;
mod nagy_kep_sorszam;
// A rendszer dupla kattintási ideje (#874).
mod nezo_dupla_ido;
// A kép Tulajdonságok panelje (#905).
pub(crate) mod tulajdonsag_felulet;
mod tulajdonsag_formazas;
pub(crate) mod tulajdonsag_munkas;
// A néző képváltáshoz tartozó eszközlezárása és a késve érkező bélyegkép (#609).
mod nezo_eszkuz;
// A mentett feliratok a néző képébe rajzolva (#815).
mod nezo_felirat;
// A néző kirajzolt képe a képterület fizikai méretében (#627).
#[cfg(test)]
#[path = "gyorsnezo_932_tesztek.rs"]
mod gyorsnezo_932_tesztek;
mod nezo_kijelzo;
mod nezo_megjelenitett;
pub mod picasa_atvetel;
mod prioritas;
mod racsmodell;
mod sajat_iras;
mod serult_kep;
mod szerkeszto;
mod szerkeszto_munkas;
mod szerkeszto_tar;
#[cfg(test)]
mod szerkeszto_terheles_tesztek;
mod szerkeszto_vagas;
mod szoveg_betuk;
mod vagas_arany;
mod vagas_javaslat;
// A keresősáv szűrőgombjainak felület nélküli modellje; a Slint-bekötés külön feladat.
pub mod szurogombok;
// A gyorscímkék beállításának és a címkelista párbeszédnek a felület nélküli modellje (#331).
pub mod gyorscimke_beallitas;
// A saját mappagyűjtemények listája, névszabályai és menütételei (#904).
mod gyujtemeny_lista;
pub mod kepernyokep;
mod tipusok;
mod ures_allapot;
mod valtozas_alkalmaz;

#[cfg(test)]
#[path = "idorend_kartyalista_tesztek.rs"]
mod idorend_kartyalista_tesztek;
#[cfg(test)]
#[path = "idorend_tesztek.rs"]
mod idorend_tesztek;
#[cfg(test)]
#[path = "valtozas_alkalmaz_tesztek.rs"]
mod valtozas_alkalmaz_tesztek;

#[cfg(test)]
#[path = "albumlista_tesztek.rs"]
mod albumlista_tesztek;

#[cfg(test)]
#[path = "elvalaszto_felulet_tesztek.rs"]
mod elvalaszto_felulet_tesztek;
#[cfg(test)]
#[path = "mappakezelo_felulet_tesztek.rs"]
mod mappakezelo_felulet_tesztek;

#[cfg(test)]
#[path = "racs_csillag_tesztek.rs"]
mod racs_csillag_tesztek;

#[cfg(test)]
#[path = "nezetvalto_felulet_tesztek.rs"]
mod nezetvalto_felulet_tesztek;

use std::path::Path;
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::Instant;

use pr_faces::arc;

#[expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "A Slint generált kódjában unwrap és panic hívások vannak."
)]
mod felulet_generalt {
    slint::include_modules!();
}

#[cfg(test)]
use felulet_generalt::SzovegCsempe;
use felulet_generalt::{
    AlbumElem, AppWindow, AthelyezesAllapot, AthelyezesLap, Cella, DiavetitesAllapot,
    EffektAllapot, EffektCsempeAdat, EffektParamAdat, ElsoInditasAllapot, FigyelmeztetoAllapot,
    FinomAllapot, GyorsNezoAllapot, GyujtemenyAllapot, GyujtemenyParbeszedFajta, HelyiMenuAllapot,
    HibasavAllapot, HisztogramAllapot, HuzasAllapot, IdobelyegAllapot, IdorendAllapot, IdorendPont,
    KameraInfoSor, KepalairasAllapot, MappaElem, MappakezeloFigyelt, MappakezeloSor, MentesAllapot,
    MentesiCella, MenuAllapot, MenuCim, MenuPanel, MenuTetel, NaptarNap, NezetMenuAllapot,
    NezoFilmszalagCella, PicasaMappaAjanlat, PoszterAllapot, RetouchAllapot, Sor,
    SzerkesztoAllapot, SzovegAllapot, SzovegBlokkAdat, SzovegMenuAllapot, SzovegRenderEredmeny,
    TarsitasAllapot, TomoritAllapot, TulajdonsagAllapot, TulajdonsagSor, UjMappaAllapot,
    VagasAllapot, VagasJavaslat, VorosszemAllapot, VorosszemRegio, WebExportAllapot,
    WebExportFtpFiokElem, WebExportSablonElem,
};

/// Egy naplósor a hibakimenetre, az indulás óta eltelt idővel (a mérő fájlba irányítja).
pub fn naplo(szoveg: &str) {
    static KEZDET: OnceLock<Instant> = OnceLock::new();
    let t = KEZDET.get_or_init(Instant::now).elapsed().as_secs_f64();
    eprintln!("{t:9.3} {szoveg}");
}

fn main() -> ExitCode {
    naplo("PicaRust-proba indul");
    let beallitas = match beallitas::Beallitas::ertelmez(std::env::args().skip(1)) {
        Ok(b) => b,
        Err(e) => {
            naplo(&e);
            return ExitCode::from(2);
        }
    };
    if let Some(kep) = &beallitas.onteszt_kep {
        return onteszt(&beallitas.modell, kep);
    }
    if let Some(cel) = &beallitas.kepernyokep {
        return match kepernyokep::futtat(&beallitas, cel) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                naplo(&format!("hiba: {e}"));
                ExitCode::FAILURE
            }
        };
    }
    // a bélyegképek gyorstára a beállított méret alatt marad (#1027)
    pr_thumbs::gyorstar_takaritas::indits_hatterben(&beallitas.gyorstar);
    // Wayland alatt az ikon az asztali fájlból jön, ezért az és a képek az ablak
    // létrehozása előtt a helyükre kerülnek, rövid várakozással (#1147)
    #[cfg(target_os = "linux")]
    linux_asztali::indits_ablak_elott();
    // a korábbi e-mailek ideiglenes képei induláskor törlődnek (#983)
    level::regi_masolatok_torlese_hatterben();
    match felulet::futtat(&beallitas) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            naplo(&format!("hiba: {e}"));
            ExitCode::FAILURE
        }
    }
}

/// A mérés előtti gyors ellenőrzés. Kilépési kód: 0 rendben, 3 nincs modell, 4 nincs arc.
fn onteszt(modell: &Path, kep: &Path) -> ExitCode {
    let mut detektor = match arc::Detektor::betolt(modell) {
        Ok(detektor) => detektor,
        Err(hiba) => {
            println!("onteszt: az arckereses nem indult el: {hiba}");
            return ExitCode::from(3);
        }
    };
    let t = Instant::now();
    match detektor.arcok_szama(kep) {
        Ok(n) => {
            println!("onteszt: {n} arc, {} ms", t.elapsed().as_millis());
            if n > 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(4)
            }
        }
        Err(e) => {
            println!("onteszt: hiba: {e}");
            ExitCode::FAILURE
        }
    }
}
