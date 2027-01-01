//! A menüsor parancsainak végrehajtása.

use super::*;

pub(crate) fn vegrehajt(app: &AppWindow, parancs: Parancs, kilep: &dyn Fn()) {
    let allapot = ProgramAllapot::olvas(app);
    let athelyezes = app.global::<AthelyezesAllapot>();
    let menu = app.global::<MenuAllapot>();
    if !engedelyezett(&parancs, &allapot) && !fajl_vagolap::uzen_a_billentyu(&parancs, &allapot) {
        return; // a Ctrl+V a szürke pontnál is üzen, miért nincs mit beilleszteni
    }
    match parancs {
        Parancs::Kilepes => kilep(),
        Parancs::Talca(azonosito) => crate::keptalca::felulet::menu_parancs(app, &azonosito),
        Parancs::FajlVagolap(azonosito) => fajl_vagolap::parancs(app, azonosito),
        // az ablak módját a megnyitás állítja be: nyitott párbeszédnél a kérés hatástalan
        Parancs::UjMappaba(_) => athelyezes.invoke_uj_mappa_kert(false),
        Parancs::UjAlbum => athelyezes.invoke_uj_mappa_kert(true),
        Parancs::MappaFelosztas => {
            crate::felulet::athelyezes_felulet::felosztas_kerve();
            athelyezes.invoke_uj_mappa_kert(false);
        }
        Parancs::LemezrolTorles => athelyezes.invoke_torles_kert(),
        Parancs::MentesMasolat(m) => menu.invoke_mentes_kerve(m),
        Parancs::Mentes => app.global::<MentesAllapot>().invoke_kerve(),
        Parancs::Visszaallitas => app.global::<MentesAllapot>().invoke_vissza_kerve(),
        Parancs::Atnevezes => athelyezes.invoke_atnevezes_kert(),
        Parancs::Exportalas => athelyezes.invoke_export_kert(),
        Parancs::Email => app
            .global::<crate::felulet_generalt::KeptalcaAllapot>()
            .invoke_level_kert(),
        Parancs::VisszaAKonyvtarba => app.invoke_vissza(),
        Parancs::Gyujtemeny(azonosito) => app
            .global::<GyujtemenyAllapot>()
            .invoke_menu(azonosito.into()),
        Parancs::Mappa(azonosito) => app
            .global::<crate::felulet_generalt::MappaMuveletAllapot>()
            .invoke_menu(azonosito.into()),
        Parancs::OsszesKijelolese => app.invoke_minden_kijeloles(),
        Parancs::KijelolesTorlese => app.invoke_kijeloles_torles(),
        Parancs::KijelolesMegforditasa => app.invoke_kijeloles_megfordit(),
        Parancs::UgrasAKonyvtarElejere => app.invoke_konyvtar_szele(false),
        Parancs::UgrasAzUtolsoMappahoz => app.invoke_konyvtar_szele(true),
        Parancs::Mappakezelo => app.invoke_mappakezelo_kerve(),
        Parancs::Tulajdonsagok(kapcsol) => crate::tulajdonsag_felulet::parancs(app, kapcsol),
        Parancs::IdobelyegBeallitas(panel_kepe) => app
            .global::<crate::IdobelyegAllapot>()
            .invoke_nyitas_kerve(panel_kepe),
        Parancs::DuplikatumKezeles => app.global::<DuplikatumAllapot>().invoke_nyitas_kerve(),
        // a PicasaPy-ban a menütétel és a Ctrl+F6 csak belép a módba: a kilépés a keresősáv dolga
        Parancs::MasodpeldanyKereses => {
            let kereso = app.global::<KeresoAllapot>();
            if !kereso.get_dupe_aktiv() {
                kereso.invoke_opcio_nyomva(1);
            }
        }
        Parancs::Beallitasok => {
            // a tárolt érték nyitáskor töltődik be, az elfogadás nem írja felül (#874)
            let allapot = app.global::<BeallitasokAllapot>();
            allapot.set_egy_kattintas(app.get_nezo_egy_kattintas_kilepes());
            allapot.invoke_nyitas_kerve();
        }
        Parancs::Poszter => app.global::<crate::PoszterAllapot>().invoke_nyitas_kerve(),
        Parancs::Nyomtatas => app
            .global::<crate::NyomtatasAllapot>()
            .invoke_nyitas_kerve(),
        Parancs::WebExport(cel) => crate::webexport_felulet::menubol(app, cel),
        Parancs::Tomorites => app.global::<crate::TomoritAllapot>().invoke_nyitas_kerve(),
        Parancs::GeocimkeTorles => app
            .global::<crate::FigyelmeztetoAllapot>()
            .invoke_geocimke_kerve(),
        Parancs::Mappanezet(azonosito) => app.invoke_nezet_menu_valasztva(azonosito.into()),
        Parancs::LegutobbiValtoztatasok => {
            app.invoke_nezet_menu_valasztva("menuFolderSortByChanged".into())
        }
        Parancs::Belyegfelirat(azonosito) => app.invoke_nezet_menu_valasztva(azonosito.into()),
        Parancs::RejtettKepek => app.invoke_nezet_menu_valasztva("menuViewHidden".into()),
        Parancs::RejtettJelszoKezeles => {
            app.global::<RejtettJelszoAllapot>().invoke_kezeles_kerve();
        }
        Parancs::MegjeloltKepMegnyitasa => {
            app.invoke_kep_megnyitva(app.global::<HelyiMenuAllapot>().get_kep());
        }
        Parancs::MegjelenitesEsSzerkesztes(_) => {
            crate::keptalca::felulet::menu_parancs(app, "trayMenuViewAndEdit");
        }
        Parancs::Diavetites => app.global::<DiavetitesAllapot>().invoke_indits(),
        Parancs::Idorend => app.global::<IdorendAllapot>().invoke_kapcsol(),
        Parancs::PicasaAdatImport => app.invoke_picasa_import_requested(),
        Parancs::Importalas => app.global::<ImportalasAllapot>().invoke_nyitas_kerve(),
        Parancs::Hatterkep => app
            .global::<crate::felulet_generalt::HatterkepAllapot>()
            .invoke_kerve(),
        Parancs::MappaAthelyezes(helyi) => {
            let ut = if helyi {
                app.global::<HelyiMenuAllapot>().get_mappa_ut()
            } else {
                megnyitott_mappa(app)
                    .map(|ut| ut.to_string_lossy().into_owned().into())
                    .unwrap_or_default()
            };
            athelyezes.invoke_mappa_athelyezes_kert(ut);
        }
        Parancs::MappaTulajdonsag(helyi) => {
            // albumnézetben a menüsor tétele az album azonosítóját adja át (#1038)
            let ut = if helyi {
                app.global::<HelyiMenuAllapot>().get_mappa_ut()
            } else if !app.get_aktiv_album().is_empty() {
                app.get_aktiv_album()
            } else {
                megnyitott_mappa(app)
                    .map(|ut| ut.to_string_lossy().into_owned().into())
                    .unwrap_or_default()
            };
            athelyezes.invoke_mappa_tulajdonsag_kert(ut);
        }
        Parancs::IndexkepMeret(meret) => crate::indexkep_meret::valt(app, meret),
        Parancs::TarsitasValaszto => app.global::<TarsitasAllapot>().invoke_valaszto_kerve(),
        Parancs::TarsitasProgram(program) => {
            app.global::<TarsitasAllapot>()
                .invoke_program_kerve(program.into());
        }
        Parancs::LemezenKereses(cel) => menu.invoke_lemezen_kerve(cel.azonosito().into()),
        Parancs::Effektus(azonosito) => menu.invoke_effektus_kerve(azonosito.into()),
        Parancs::SzovegMenu(parancs) => szovegmenu_felulet::vegrehajt(app, parancs),
        Parancs::MappaRendezes(mod_ertek, helyi) => {
            crate::felulet::mappa_rendezes_felulet::indit(app, mod_ertek, helyi);
        }
        Parancs::Csoportos(parancs) | Parancs::KepJel(parancs) => app
            .global::<MenuAllapot>()
            .invoke_csoportos_kerve(parancs.azonosito().into()),
        Parancs::CsillagozottakKijelolese => app.invoke_fejlec_csillagozottak(),
        Parancs::AlbumHozzaadas(token) => crate::felulet::albumtagsag_felulet::hozzaad(app, &token),
        Parancs::AlbumbolKivetel => crate::felulet::albumtagsag_felulet::kivesz(app),
        Parancs::Ablak(parancs) => ablak::vegrehajt(app, parancs),
        Parancs::AlbumMenu(muvelet) => albummenu::vegrehajt(app, muvelet),
        Parancs::KeresesMentese => crate::felulet::eszkozok_felulet::kereses_mentese(app),
        Parancs::SzinKereses(szin) => {
            ablak::keresobe_ir(app, &format!("color:{szin}"));
        }
    }
}
