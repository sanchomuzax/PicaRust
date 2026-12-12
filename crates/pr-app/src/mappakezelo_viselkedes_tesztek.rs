//! A Mappakezelő kérdései, értesítése, mentési hibája, újraépítése és az újraindítás utáni
//! kizárás (#360), a valódi főablakon.

use super::*;

use slint::LogicalPosition;

use crate::mappakezelo_megerosites::{
    Elutasitas, ElutasitasOk, KERDES_ARC_KIZARAS, KERDES_FIGYELT_ELTAVOLITAS,
    KERDES_TELJES_MEGHAJTO,
};

/// Külön szálon futtatja a próbát, mert a Slint-platform szálanként egyszer állítható be.
fn kulon_szalon(
    proba: impl FnOnce(&mut Proba) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    thread::spawn(move || proba(&mut Proba::uj(680)?))
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

fn kell(feltetel: bool, uzenet: &str) -> Result<(), String> {
    feltetel.then_some(()).ok_or_else(|| uzenet.to_owned())
}

fn szoveg(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

pub(super) fn kattints_fasorra(proba: &mut Proba, ut: &Path) -> Result<(), String> {
    let mut szulok = ut.ancestors().skip(1).collect::<Vec<_>>();
    szulok.reverse();
    for szulo in szulok {
        let sorok = proba.app.get_mappakezelo_sorok();
        let index = (0..sorok.row_count()).find(|index| {
            sorok
                .row_data(*index)
                .is_some_and(|sor| sor.ut.as_str() == szulo.to_string_lossy())
        });
        let Some(index) = index else {
            continue;
        };
        let Some(sor) = sorok.row_data(index) else {
            continue;
        };
        if !sor.van_gyerek || sor.nyitva {
            continue;
        }
        proba.kattint(
            proba.app.get_mappakezelo_fa_kinyito_x() + sor.melyseg as f32 * 17.0,
            proba.fa_sor_y(index),
        );
        let szulo_ut = sor.ut.to_string();
        proba
            .varj("a fa szülőmappájának kinyitására", |proba| {
                let sorok = proba.app.get_mappakezelo_sorok();
                (0..sorok.row_count()).any(|index| {
                    sorok
                        .row_data(index)
                        .is_some_and(|sor| sor.ut == szulo_ut && sor.nyitva)
                })
            })
            .map_err(|hiba| format!("{hiba}: {szulo_ut}"))?;
    }
    let sorok = proba.app.get_mappakezelo_sorok();
    let sor = (0..sorok.row_count())
        .find(|index| {
            sorok
                .row_data(*index)
                .is_some_and(|sor| sor.ut.as_str() == szoveg(ut))
        })
        .ok_or_else(|| format!("a mappafa nem tartalmazza: {}", ut.display()))?;
    let vart = szoveg(ut);
    proba.kattint(proba.app.get_mappakezelo_fa_x(), proba.fa_sor_y(sor));
    proba.varj("a fa egérrel választott sorára", |proba| {
        proba.app.get_mappakezelo_kijelolt_utvonal() == vart
    })
}

fn kattint_jelolore(proba: &Proba) {
    proba.kattint(
        proba.app.get_mappakezelo_modal_jelolo_x(),
        proba.app.get_mappakezelo_modal_jelolo_y(),
    );
}

fn kattint_arc_igenre(proba: &Proba) {
    proba.kattint(
        proba.app.get_mappakezelo_modal_igen_x(),
        proba.app.get_mappakezelo_modal_igen_y(),
    );
}

impl Proba {
    fn megnyit_es_betolt(&mut self) -> Result<(), String> {
        self.app.invoke_mappakezelo_kerve();
        self.varj("a mappafa betöltésére", |proba| {
            proba.app.get_mappakezelo_nyitva() && !proba.app.get_mappakezelo_betoltes()
        })
    }

    fn valaszt(&self, ut: &Path) {
        self.app
            .invoke_mappakezelo_mappa_valasztva(szoveg(ut).into());
        let _ = self.rajz();
    }

    fn ok_gombra(&self) {
        self.kattint(
            self.app.get_mappakezelo_ok_x(),
            self.app.get_mappakezelo_ok_y(),
        );
    }

    fn ok_es_bezarodik(&mut self) -> Result<(), String> {
        self.ok_gombra();
        self.varj("a beállítások mentésére", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })
    }

    /// A kérdés és az értesítés gombsora jobbra zárt; a `jobbrol` 0 értéke a jobb szélső gomb.
    /// A méretek a `mappakezelo.slint` modáljáéi: 190 px magas, a gombok 82 px szélesek.
    fn modal_gombra(&self, jobbrol: u8) {
        let panel_szel = (SZELESSEG as f32 - 24.0).min(550.0);
        let panel_mag = (self.magassag as f32 - 24.0).min(450.0);
        let modal_szel = (panel_szel - 32.0).min(470.0);
        let x = (SZELESSEG as f32 + modal_szel) / 2.0 - 53.0 - f32::from(jobbrol) * 89.0;
        let y = (self.magassag as f32 - panel_mag) / 2.0 + (panel_mag + 190.0) / 2.0 - 24.0;
        self.kattint(x, y);
    }

    fn kerdes_latszik(&self, vart: &str, van_megse: bool) -> Result<(), String> {
        kell(
            self.app.get_mappakezelo_modal_tipus() == 1,
            &format!("nem jelent meg a kérdés: {vart}"),
        )?;
        kell(
            self.app.get_mappakezelo_modal_szoveg() == vart,
            &format!("más kérdés jelent meg a várt helyett: {vart}"),
        )?;
        kell(
            self.app.get_mappakezelo_modal_van_megse() == van_megse,
            &format!("a Mégse gomb megléte eltér: {vart}"),
        )
    }

    fn sormodell_epitesek_utemek_alatt(&mut self) -> usize {
        let elotte = self.mappakezelo.borrow().sor_epitesek();
        for _ in 0..20 {
            self.utem();
        }
        self.mappakezelo.borrow().sor_epitesek() - elotte
    }
}

#[test]
fn a_zart_es_a_valtozatlan_parbeszed_nem_epiti_ujra_a_sormodellt() -> Result<(), String> {
    kulon_szalon(|proba| {
        proba.megnyit_es_betolt()?;
        kell(
            proba.sormodell_epitesek_utemek_alatt() == 0,
            "a változatlan, nyitott párbeszéd ütemenként újraépíti a sormodellt",
        )?;
        let elotte = proba.mappakezelo.borrow().sor_epitesek();
        proba.valaszt(&proba.megse_mappa);
        kell(
            proba.mappakezelo.borrow().sor_epitesek() > elotte,
            "a kijelölés változása nem frissítette a modellt (a számláló nem mér)",
        )?;
        proba.kattint(
            proba.app.get_mappakezelo_megse_x(),
            proba.app.get_mappakezelo_megse_y(),
        );
        proba.varj("a Mégse bezárására", |proba| {
            !proba.app.get_mappakezelo_nyitva()
        })?;
        kell(
            proba.sormodell_epitesek_utemek_alatt() == 0,
            "a zárt párbeszéd ütemenként újraépíti a sormodellt",
        )
    })
}

#[test]
fn a_lenyomas_es_a_felengedes_kozti_utem_nem_nyeli_el_a_kattintast() -> Result<(), String> {
    kulon_szalon(|proba| {
        proba.megnyit_es_betolt()?;
        let gyoker = proba.gyoker.clone();
        // a fa csak kinyitás után mutat gyerekeket: kinyitás, majd vissza a gyökérre
        let kizarando = proba.kizarando.clone();
        kattints_fasorra(proba, &kizarando)?;
        kattints_fasorra(proba, &gyoker)?;
        let vart = proba
            .app
            .get_mappakezelo_sorok()
            .row_data(1)
            .ok_or("a mappafa második sora hiányzik")?
            .ut;
        let position = LogicalPosition::new(proba.app.get_mappakezelo_fa_x(), proba.fa_sor_y(1));
        let button = PointerEventButton::Left;
        let ablak = proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        // a ListView késleltetve adja tovább a lenyomást a sorának
        thread::sleep(Duration::from_millis(150));
        for _ in 0..3 {
            proba.utem();
        }
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        let _ = proba.rajz();
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == vart,
            "a lenyomás és a felengedés közti ütem elnyelte a kattintást",
        )
    })
}

#[test]
fn a_kizaro_allapotu_mappanal_latszik_es_nem_mukodik_az_arc_kapcsolo() -> Result<(), String> {
    kulon_szalon(|proba| {
        proba.megnyit_es_betolt()?;
        let kizarando = proba.kizarando.clone();
        kattints_fasorra(proba, &kizarando)?;
        kell(
            proba.app.get_mappakezelo_arc_aktiv(),
            "a figyelt gyökér alatti mappánál tiltott az arcfelismerés-kapcsoló",
        )?;
        proba.kattint_allapot("none");
        kell(
            !proba.app.get_mappakezelo_arc_aktiv(),
            "kizárt mappánál aktívnak látszik az arcfelismerés-kapcsoló",
        )?;
        let eredeti = proba.app.get_mappakezelo_arc_bekapcsolva();
        proba.kattint(
            proba.app.get_mappakezelo_arc_kapcsolo_x(),
            proba.app.get_mappakezelo_arc_kapcsolo_y(),
        );
        kell(
            proba.app.get_mappakezelo_arc_bekapcsolva() == eredeti,
            "a tiltott arcfelismerés-kapcsoló megváltoztatta a piszkozatot",
        )
    })
}

#[test]
fn a_mappafa_gyerekei_csak_valodi_kinyitasra_toltodnek_be() -> Result<(), String> {
    kulon_szalon(|proba| {
        proba.megnyit_es_betolt()?;
        let sorok = proba.app.get_mappakezelo_sorok();
        kell(
            sorok.row_count() == 1,
            "a mappafa már megnyitáskor beolvasta a gyökér összes leszármazottját",
        )?;
        let gyoker = sorok
            .row_data(0)
            .ok_or("a mappafa gyökérsora hiányzik")?
            .ut
            .to_string();
        proba.kattint(
            proba.app.get_mappakezelo_fa_kinyito_x(),
            proba.app.get_mappakezelo_fa_y(),
        );
        proba.varj("a gyökérmappa gyerekeinek betöltésére", |proba| {
            let sorok = proba.app.get_mappakezelo_sorok();
            sorok.row_count() > 1
                && (0..sorok.row_count()).any(|index| {
                    sorok
                        .row_data(index)
                        .is_some_and(|sor| sor.ut.as_str() == proba.kizarando.to_string_lossy())
                })
        })?;
        let sorok = proba.app.get_mappakezelo_sorok();
        let gyoker_index = (0..sorok.row_count())
            .find(|index| sorok.row_data(*index).is_some_and(|sor| sor.ut == gyoker))
            .ok_or("a kinyitott gyökérsor hiányzik")?;
        proba.kattint(
            proba.app.get_mappakezelo_fa_kinyito_x(),
            proba.fa_sor_y(gyoker_index),
        );
        proba.varj("a gyökérmappa becsukására", |proba| {
            proba.app.get_mappakezelo_sorok().row_count() == 1
        })
    })
}

#[test]
fn a_rejtett_mappa_kattintasra_toltodik_be_allapot_es_arc_jelvennyel() -> Result<(), String> {
    kulon_szalon(|proba| {
        let rejtett = proba.gyoker.join(".rejtett-mappa");
        fs::create_dir(&rejtett).map_err(|hiba| hiba.to_string())?;
        let arckizart = [szoveg(&rejtett)];
        fs::write(
            proba.adatmappa.join("frexcludefolders.txt"),
            pr_scan::exclude::write_exclude_folders(&arckizart),
        )
        .map_err(|hiba| hiba.to_string())?;

        proba.megnyit_es_betolt()?;
        kell(
            proba.app.get_mappakezelo_sorok().row_count() == 1,
            "a mappafa a valódi egérnyitás előtt beolvasta a rejtett mappát",
        )?;
        proba.kattint(
            proba.app.get_mappakezelo_fa_kinyito_x(),
            proba.app.get_mappakezelo_fa_y(),
        );
        let rejtett_ut = szoveg(&rejtett);
        proba.varj("a rejtett mappa betöltésére", |proba| {
            let sorok = proba.app.get_mappakezelo_sorok();
            (0..sorok.row_count()).any(|index| {
                sorok
                    .row_data(index)
                    .is_some_and(|sor| sor.ut == rejtett_ut)
            })
        })?;

        let sorok = proba.app.get_mappakezelo_sorok();
        let index = (0..sorok.row_count())
            .find(|index| {
                sorok
                    .row_data(*index)
                    .is_some_and(|sor| sor.ut == rejtett_ut)
            })
            .ok_or("a betöltött rejtett mappa sora hiányzik")?;
        let sor = sorok
            .row_data(index)
            .ok_or("a rejtett mappa sora nem olvasható")?;
        kell(
            sor.allapot == "always",
            "a rejtett mappa nem a figyelt gyökér beolvasási jelvényét örökölte",
        )?;
        kell(
            sor.arc_kizart,
            "a rejtett mappa arckizárási jelvénye nem látszik a fasor modelljében",
        )?;
        proba.kattint(proba.app.get_mappakezelo_fa_x(), proba.fa_sor_y(index));
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == rejtett_ut,
            "a tényleges egérkattintás nem választotta ki a rejtett fasort",
        )
    })
}

#[test]
fn a_kulso_figyelt_gyoker_latszik_mentes_utan_es_ujranyitaskor() -> Result<(), String> {
    kulon_szalon(|proba| {
        let figyelt = [szoveg(&proba.gyoker), szoveg(&proba.kulso)];
        let bajtok = pr_scan::watched::write_watched_folders(&figyelt);
        fs::write(proba.adatmappa.join("watchedfolders.txt"), bajtok)
            .map_err(|hiba| hiba.to_string())?;
        proba.megnyit_es_betolt()?;
        kell(
            proba.app.get_mappakezelo_sorok().row_count() == 2,
            "a képtáron kívüli figyelt gyökér nem jelent meg a fában",
        )?;
        let kulso = proba.kulso.clone();
        // a valódi beolvasás csak a képet tartalmazó mappákat listázza
        fs::write(kulso.join("kulso.jpg"), b"tesztkep").map_err(|hiba| hiba.to_string())?;
        kattints_fasorra(proba, &kulso)?;
        proba.ok_es_bezarodik()?;
        let mentett = fs::read(proba.adatmappa.join("watchedfolders.txt"))
            .map_err(|hiba| hiba.to_string())?;
        let visszaolvasott =
            pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?;
        kell(
            visszaolvasott.contains(&szoveg(&kulso)),
            "a külső figyelt gyökér nem maradt meg mentéskor",
        )?;
        // újraindítás: új vezérlő, ugyanaz az adatmappa, a valódi induló beolvasással
        let latszik = ujrainditas_utan_az_oldalsavban(proba)?;
        kell(
            latszik.contains(&szoveg(&kulso)),
            &format!(
                "a külső figyelt gyökér az újraindítás után hiányzik az oldalsávból: {latszik:?}"
            ),
        )?;
        proba.megnyit_es_betolt()?;
        kell(
            proba
                .app
                .get_mappakezelo_sorok()
                .row_data(1)
                .is_some_and(|sor| sor.ut.as_str() == szoveg(&kulso)),
            "a külső figyelt gyökér újranyitás után hiányzik a fában",
        )
    })
}

/// A futtatott PicasaPy (`FolderManagerDialog.qml`, `acceptChanges`) a képtáron kívüli figyelt
/// gyökér arckizárásánál is kérdez; a spec szerint a kérdés akkor jön, ha arcadat törlődne.
#[test]
fn a_kulso_figyelt_gyoker_arckizarasa_megerositest_ker() -> Result<(), String> {
    kulon_szalon(|proba| {
        let figyelt = [szoveg(&proba.gyoker), szoveg(&proba.kulso)];
        fs::write(
            proba.adatmappa.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(&figyelt),
        )
        .map_err(|hiba| hiba.to_string())?;
        let arcos = proba.kulso.join("arcos-alatta");
        fs::create_dir_all(&arcos).map_err(|hiba| hiba.to_string())?;
        fs::write(
            arcos.join(".picasa.ini"),
            "[pelda.jpg]\r\nfaces=rect64(3f845bcb59418507),8e2f1a3b4c5d6e7f\r\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        proba.megnyit_es_betolt()?;
        let kulso = proba.kulso.clone();
        kattints_fasorra(proba, &kulso)?;
        proba.kattint(
            proba.app.get_mappakezelo_arc_kapcsolo_x(),
            proba.app.get_mappakezelo_arc_kapcsolo_y(),
        );
        kell(
            !proba.app.get_mappakezelo_arc_bekapcsolva(),
            "az arcfelismerés kapcsolója a külső gyökéren nem váltott ki",
        )?;
        proba.ok_gombra();
        proba.kerdes_latszik(KERDES_ARC_KIZARAS.magyar, false)?;
        kell(
            proba.app.get_mappakezelo_nyitva(),
            "a kérdés nélkül bezárult a Mappakezelő",
        )
    })
}

#[test]
fn a_keptaron_kivuli_mappa_fabol_felveheto_es_ujranyitas_utan_is_figyelt() -> Result<(), String> {
    thread::spawn(|| {
        let mut proba = Proba::uj_kulso_faval()?;
        proba.megnyit_es_betolt()?;
        let kulso = proba.kulso.clone();
        fs::write(kulso.join("figyelt.jpg"), b"tesztkep").map_err(|hiba| hiba.to_string())?;
        kattints_fasorra(&mut proba, &kulso)?;
        proba.kattint_allapot("always");
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "always",
            "a képtáron kívüli mappa kijelölése után nem választható a mindig keresés",
        )?;
        proba.ok_es_bezarodik()?;
        proba.varj("a külső figyelt mappa háttérbeolvasására", |proba| {
            proba.oldalsavban_latszik(&kulso)
        })?;

        let mentett = fs::read(proba.adatmappa.join("watchedfolders.txt"))
            .map_err(|hiba| hiba.to_string())?;
        let mentett =
            pr_scan::watched::read_watched_folders(&mentett).map_err(|hiba| hiba.to_string())?;
        kell(
            mentett.contains(&szoveg(&kulso)),
            "a fából felvett külső mappa nem került a tartós figyelési listába",
        )?;

        // újraindítás: új vezérlő, ugyanaz az adatmappa, a valódi induló beolvasással
        let latszik = ujrainditas_utan_az_oldalsavban(&proba)?;
        kell(
            latszik.contains(&szoveg(&kulso)),
            &format!("a külső mappa az újraindítás után hiányzik az oldalsávból: {latszik:?}"),
        )?;
        let scanlista = pr_scan::scanlist::read_scan_list(
            &fs::read(proba.adatmappa.join("scanlist.txt")).map_err(|hiba| hiba.to_string())?,
        )
        .map_err(|hiba| format!("{hiba:?}"))?;
        kell(
            scanlista.included.contains(&szoveg(&kulso)),
            "a mindig állapot nem maradt meg a lemezen az újraindításhoz",
        )?;

        proba.megnyit_es_betolt()?;
        kattints_fasorra(&mut proba, &kulso)?;
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "always",
            "az újranyitott Mappakezelő nem mutatja a külső mappa mentett figyelését",
        )
    })
    .join()
    .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

#[test]
fn a_sikertelen_mentes_hibaja_a_parbeszedben_latszik_es_ujraprobalhato() -> Result<(), String> {
    kulon_szalon(|proba| {
        // írhatatlan cél: a scanlist helyén mappa áll, arra fájl rendszergazdaként sem nevezhető
        let akadaly = proba.adatmappa.join("scanlist.txt");
        fs::create_dir(&akadaly).map_err(|hiba| hiba.to_string())?;
        proba.megnyit_es_betolt()?;
        proba.valaszt(&proba.kizarando);
        proba.kattint_allapot("none");
        proba.ok_gombra();
        proba.varj("a mentési hiba megjelenésére", |proba| {
            !proba.app.get_mappakezelo_mentesi_hiba().is_empty()
        })?;

        let hiba = proba.app.get_mappakezelo_mentesi_hiba();
        kell(
            hiba.starts_with("A beállítást nem sikerült menteni.\n")
                && hiba.contains("scanlist.txt"),
            &format!("váratlan hibaszöveg: {hiba}"),
        )?;
        kell(
            proba.app.get_mappakezelo_nyitva() && !proba.app.get_mappakezelo_betoltes(),
            "hiba után a párbeszéd nem maradt nyitva, használható állapotban",
        )?;
        let pont = proba.pixel(
            proba.app.get_mappakezelo_hiba_pont_x() as usize,
            proba.app.get_mappakezelo_hiba_pont_y() as usize,
        );
        kell(
            pont == Rgb8Pixel::new(0xc0, 0x39, 0x2b),
            &format!("a hibasáv nem rajzolódott ki: {pont:?}"),
        )?;
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "none",
            "hiba után elveszett a függő módosítás",
        )?;

        proba.kattint(
            proba.app.get_mappakezelo_hiba_bezar_x(),
            proba.app.get_mappakezelo_hiba_bezar_y(),
        );
        kell(
            proba.app.get_mappakezelo_mentesi_hiba().is_empty(),
            "a Bezárás nem tüntette el a hibasávot",
        )?;

        fs::remove_dir(&akadaly).map_err(|hiba| hiba.to_string())?;
        proba.ok_es_bezarodik()?;
        let mentett = fs::read(&akadaly).map_err(|hiba| hiba.to_string())?;
        let mentett =
            pr_scan::scanlist::read_scan_list(&mentett).map_err(|hiba| hiba.to_string())?;
        kell(
            mentett.excluded.contains(&szoveg(&proba.kizarando)),
            "az újrapróbált mentés nem írta ki a kizárást",
        )
    })
}

#[test]
fn a_mentes_alatt_a_fuggo_allapot_latszik_es_a_betolto_reteg_felfogja_a_kattintast(
) -> Result<(), String> {
    kulon_szalon(|proba| {
        proba.megnyit_es_betolt()?;
        proba.valaszt(&proba.kizarando);
        proba.kattint_allapot("none");
        proba.ok_gombra();
        kell(
            proba.app.get_mappakezelo_betoltes(),
            "a mentés nem mutatott betöltőréteget",
        )?;
        kell(
            proba.app.get_mappakezelo_kijelolt_allapot() == "none",
            "a mentési réteg a régi mappaállapotra állította vissza a felületet",
        )?;
        let kijelolt = proba.app.get_mappakezelo_kijelolt_utvonal();
        proba.kattint_allapot("always");
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == kijelolt
                && proba.app.get_mappakezelo_kijelolt_allapot() == "none",
            "a betöltőréteg alatti kattintás módosította a piszkozatot",
        )
    })
}

#[test]
fn a_modal_jelolo_elveteskor_es_mentesi_hibakor_visszaall() -> Result<(), String> {
    kulon_szalon(|proba| {
        fs::write(
            proba.kizarando.join(".picasa.ini"),
            "[pelda.jpg]\r\nfaces=rect64(3f845bcb59418507),8e2f1a3b4c5d6e7f\r\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        proba.megnyit_es_betolt()?;
        let kizarando = proba.kizarando.clone();
        kattints_fasorra(proba, &kizarando)?;
        proba.kattint(
            proba.app.get_mappakezelo_arc_kapcsolo_x(),
            proba.app.get_mappakezelo_arc_kapcsolo_y(),
        );
        proba.ok_gombra();
        kell(
            proba.app.get_mappakezelo_modal_tipus() == 1,
            "az arc-megerősítés hiányzik",
        )?;
        // A jelölő és a válasz is valódi egér-esemény.
        kattint_jelolore(proba);
        kell(
            proba.app.get_mappakezelo_modal_jelolo(),
            "az egérkattintás nem pipálta be a jelölőt",
        )?;
        proba.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        let _ = proba.rajz();
        kell(
            !proba.app.get_mappakezelo_modal_jelolo(),
            "a Mégse után beragadt a jelölő",
        )?;

        let akadaly = proba.adatmappa.join("scanlist.txt");
        fs::create_dir(&akadaly).map_err(|hiba| hiba.to_string())?;
        proba.ok_gombra();
        kell(
            proba.app.get_mappakezelo_modal_tipus() == 1,
            "az újra megnyitott kérdés hiányzik",
        )?;
        kattint_jelolore(proba);
        kell(
            proba.app.get_mappakezelo_modal_jelolo(),
            "a jelölő az újra feltett kérdésnél nem pipálható",
        )?;
        kattint_arc_igenre(proba);
        proba.varj("a sikertelen arckizárási mentésre", |proba| {
            !proba.app.get_mappakezelo_mentesi_hiba().is_empty()
        })?;
        kell(
            proba.mappakezelo.borrow().elnemitott_test().is_empty()
                && !proba.app.get_mappakezelo_modal_jelolo(),
            "a sikertelen mentés tartósította az elnémítási jelölőt",
        )
    })
}

#[test]
fn az_eltunt_mappa_elutasitasa_a_kovetkezo_megnyitaskor_latszik() -> Result<(), String> {
    for allapot in ["always", "once"] {
        kulon_szalon(move |proba| {
            proba.megnyit_es_betolt()?;
            proba.valaszt(&proba.megse_mappa);
            proba.kattint_allapot(allapot);
            fs::remove_dir(&proba.megse_mappa).map_err(|hiba| hiba.to_string())?;
            proba.ok_es_bezarodik()?;

            let figyelt = fs::read(proba.adatmappa.join("watchedfolders.txt"))
                .map_err(|hiba| hiba.to_string())?;
            let figyelt = pr_scan::watched::read_watched_folders(&figyelt)
                .map_err(|hiba| hiba.to_string())?;
            kell(
                figyelt == [szoveg(&proba.gyoker)],
                &format!("az elutasított mappa bekerült a figyeltek közé: {figyelt:?}"),
            )?;

            proba.megnyit_es_betolt()?;
            let vart = Elutasitas::uj(&szoveg(&proba.megse_mappa), ElutasitasOk::NemMappa)
                .uzenet()
                .magyar;
            kell(
                proba.app.get_mappakezelo_modal_tipus() == 2
                    && proba.app.get_mappakezelo_modal_szoveg() == vart.as_str(),
                &format!("nem jelent meg az elutasítás ({allapot})"),
            )?;
            proba.modal_gombra(0);
            kell(
                proba.app.get_mappakezelo_modal_tipus() == 0 && proba.app.get_mappakezelo_nyitva(),
                "az értesítés OK gombja nem csak az értesítést zárta be",
            )
        })?;
    }
    Ok(())
}

#[test]
fn a_harom_megerosito_kerdes_megjelenik_es_a_nemleges_valasz_nem_ment() -> Result<(), String> {
    kulon_szalon(|proba| {
        fs::write(
            proba.kizarando.join(".picasa.ini"),
            "[pelda.jpg]\r\nfaces=rect64(3f845bcb59418507),8e2f1a3b4c5d6e7f\r\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        proba.megnyit_es_betolt()?;
        let elotte = beallitasok(&proba.adatmappa)?;

        proba.valaszt(&proba.gyoker);
        proba.kattint_allapot("none");
        proba.kerdes_latszik(KERDES_FIGYELT_ELTAVOLITAS.magyar, true)?;
        proba.modal_gombra(0); // Mégse
        kell(
            proba.app.get_mappakezelo_modal_tipus() == 0
                && proba.app.get_mappakezelo_kijelolt_allapot() == "always",
            "a Mégse után a figyelt mappa állapota megváltozott",
        )?;

        proba.valaszt(Path::new("/"));
        proba.kattint_allapot("always");
        proba.kerdes_latszik(KERDES_TELJES_MEGHAJTO.magyar, false)?;
        proba.modal_gombra(0); // Nem
        kell(
            proba.app.get_mappakezelo_modal_tipus() == 0
                && proba.app.get_mappakezelo_kijelolt_allapot() == "none",
            "a teljes meghajtó Nem válasza nem az eltávolítást állította be",
        )?;

        proba.valaszt(&proba.kizarando);
        proba.kattint(
            proba.app.get_mappakezelo_arc_x(),
            proba.app.get_mappakezelo_arc_y(),
        );
        kell(
            !proba.app.get_mappakezelo_arc_bekapcsolva(),
            "az arcfelismerés kapcsolója nem váltott ki",
        )?;
        proba.ok_gombra();
        proba.kerdes_latszik(KERDES_ARC_KIZARAS.magyar, false)?;
        proba.modal_gombra(0); // Nem
        kell(
            proba.app.get_mappakezelo_modal_tipus() == 0 && proba.app.get_mappakezelo_nyitva(),
            "a Nem után a párbeszéd nem maradt nyitva",
        )?;
        kell(
            beallitasok(&proba.adatmappa)? == elotte,
            "a kérdések nemleges válaszai után beállítás íródott",
        )
    })
}

/// Új vezérlő ugyanazzal az adatmappával: a valódi induló beolvasás utáni oldalsáv mappái.
fn ujrainditott_oldalsav(gyoker: &Path, adatmappa: &Path) -> Result<Vec<String>, String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let (eredmeny_ki, eredmeny_be) = mpsc::channel();
    let (arc_ki, _arc_be) = mpsc::channel();
    let mut racs = crate::felulet::Kezelo::uj_kepernyokephez(
        &app,
        gyoker.to_path_buf(),
        Arc::new(Sorban::<Munka>::uj()),
        eredmeny_ki,
        eredmeny_be,
        arc_ki,
        "none",
    );
    crate::munkasok::indit_indulo_beolvasas_nezetre(
        gyoker.to_path_buf(),
        adatmappa.to_path_buf(),
        adatmappa.join("arcok.tsv"),
        racs.eredmeny_kuldo().clone(),
    );
    racs.varj_indulora(&app, Duration::from_secs(20))?;
    let mappak = app.get_mappak();
    Ok((0..mappak.row_count())
        .filter_map(|index| mappak.row_data(index))
        .map(|sor| sor.ut.to_string())
        .collect())
}

/// A próba képtárával és adatmappájával újraindított alkalmazás oldalsávjának mappái.
fn ujrainditas_utan_az_oldalsavban(proba: &Proba) -> Result<Vec<String>, String> {
    let (gyoker, adatmappa) = (proba.gyoker.clone(), proba.adatmappa.clone());
    thread::spawn(move || ujrainditott_oldalsav(&gyoker, &adatmappa))
        .join()
        .map_err(|_| "az újraindított próbaszál pánikolt".to_owned())?
}

#[test]
fn a_mentett_kizaras_ujrainditas_utan_is_ervenyes_az_oldalsavban() -> Result<(), String> {
    kulon_szalon(|proba| {
        // a valódi beolvasás csak a képet tartalmazó mappákat listázza
        for mappa in [&proba.kizarando, &proba.megse_mappa] {
            fs::write(mappa.join("pelda.jpg"), []).map_err(|hiba| hiba.to_string())?;
        }
        proba.megnyit_es_betolt()?;
        proba.valaszt(&proba.kizarando);
        proba.kattint_allapot("none");
        proba.ok_es_bezarodik()?;

        let (gyoker, adatmappa) = (proba.gyoker.clone(), proba.adatmappa.clone());
        let latszik = thread::spawn(move || ujrainditott_oldalsav(&gyoker, &adatmappa))
            .join()
            .map_err(|_| "az újraindított próbaszál pánikolt".to_owned())??;
        kell(
            latszik.contains(&szoveg(&proba.megse_mappa)),
            &format!("a nem kizárt mappa hiányzik az oldalsávból: {latszik:?}"),
        )?;
        kell(
            !latszik.contains(&szoveg(&proba.kizarando)),
            "a kizárt mappa újraindítás után újra látszik az oldalsávban",
        )
    })
}
