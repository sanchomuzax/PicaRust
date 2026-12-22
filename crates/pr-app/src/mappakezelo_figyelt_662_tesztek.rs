//! A figyelt mappák minden képe látszik induláskor, akkor is, ha egy felettük álló mappa
//! „Eltávolítás” állapotú, vagy ha a képtár adatbázisa sérült vagy félkész (#662). A mappák
//! láthatóságáról a közös szabály dönt: a legközelebbi bejegyzés nyer.

use super::*;

/// Egy külön képtár két figyelt mappával; a szülőjük nem figyelt.
struct Gep {
    gyoker: PathBuf,
    adatmappa: PathBuf,
    figyelt: [PathBuf; 2],
}

impl Gep {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-662-{nev}-{}", std::process::id()));
        let kepek = gyoker.join("kepek");
        let figyelt = [kepek.join("nyaralas"), kepek.join("csalad")];
        for mappa in &figyelt {
            fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
            image::RgbImage::from_pixel(16, 12, image::Rgb([22, 88, 140]))
                .save(mappa.join("kep.png"))
                .map_err(|hiba| hiba.to_string())?;
        }
        let adatmappa = gyoker.join("adatok");
        fs::create_dir_all(&adatmappa).map_err(|hiba| hiba.to_string())?;
        let lista = figyelt
            .each_ref()
            .map(|ut| ut.to_string_lossy().into_owned());
        fs::write(
            adatmappa.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(&lista),
        )
        .map_err(|hiba| hiba.to_string())?;
        Ok(Self {
            gyoker,
            adatmappa,
            figyelt,
        })
    }

    /// Elindítja a programot, és visszaadja, hány kép van a rácsban és hány figyelt mappa az
    /// oldalsávban.
    fn indit(&self) -> Result<(usize, usize), String> {
        self.indit_gyokerrel(&self.figyelt[0])
    }

    /// Mint az [`Self::indit`], a megadott mappával mint a képtár gyökerével. Minden indítás
    /// saját szálon fut: a próbaablak platformja szálanként egyszer állítható be.
    fn indit_gyokerrel(&self, gyoker: &Path) -> Result<(usize, usize), String> {
        thread::scope(|szalak| {
            szalak
                .spawn(|| self.indit_szalon(gyoker))
                .join()
                .map_err(|_| "az indító szál pánikolt".to_owned())?
        })
    }

    fn indit_szalon(&self, gyoker: &Path) -> Result<(usize, usize), String> {
        let (kepek, savban) = self.indit_reszletesen(gyoker)?;
        Ok((kepek.len(), savban.len()))
    }

    fn indit_pontosan_gyokerrel(
        &self,
        gyoker: &Path,
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
        thread::scope(|szalak| {
            szalak
                .spawn(|| self.indit_reszletesen(gyoker))
                .join()
                .map_err(|_| "az indító szál pánikolt".to_owned())?
        })
    }

    fn indit_reszletesen(&self, gyoker: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
        let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let lista = self
            .figyelt
            .iter()
            .map(|ut| ut.to_string_lossy().into_owned())
            .collect();
        let mut racs = crate::felulet::Kezelo::teszt_uj(
            &app,
            gyoker.to_path_buf(),
            self.adatmappa.clone(),
            Default::default(),
            lista,
        );
        crate::munkasok::indit_indulo_beolvasas_nezetre(
            gyoker.to_path_buf(),
            self.adatmappa.clone(),
            self.adatmappa.join("arcok.tsv"),
            racs.eredmeny_kuldo().clone(),
        );
        racs.varj_indulora(&app, Duration::from_secs(20))?;
        racs.utem(&app);
        let kepek = racs
            .allapot
            .borrow()
            .fotok
            .iter()
            .map(|foto| foto.ut.clone())
            .collect();
        let modell = app.get_mappak();
        let savban = (0..modell.row_count())
            .filter_map(|index| modell.row_data(index))
            .filter_map(|sor: MappaElem| {
                self.figyelt
                    .iter()
                    .any(|ut| Path::new(sor.ut.as_str()) == ut.as_path())
                    .then(|| PathBuf::from(sor.ut.as_str()))
            })
            .collect();
        Ok((kepek, savban))
    }
}

impl Drop for Gep {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.gyoker);
    }
}

fn proba(
    nev: &'static str,
    elokeszit: impl FnOnce(&Gep) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    proba_varttal(nev, (2, 2), move |gep| {
        elokeszit(gep)?;
        gep.indit()
    })
}

/// A próba a saját szálán fut: az ablak és a vezérlő nem hagyhatja el a szálát.
fn proba_varttal(
    nev: &'static str,
    vart: (usize, usize),
    futas: impl FnOnce(&Gep) -> Result<(usize, usize), String> + Send + 'static,
) -> Result<(), String> {
    let kapott = thread::spawn(move || {
        let gep = Gep::uj(nev)?;
        futas(&gep)
    })
    .join()
    .map_err(|_| "a próbaszál pánikolt".to_owned())??;
    if kapott == vart {
        Ok(())
    } else {
        Err(format!(
            "{nev}: kép és oldalsáv-mappa: {kapott:?}, várt {vart:?}"
        ))
    }
}

fn szoveg(ut: &Path) -> String {
    ut.to_string_lossy().into_owned()
}

fn scanlistat_ir(
    gep: &Gep,
    egyszer: &[String],
    kizart: &[String],
    mindig: &[String],
) -> Result<(), String> {
    fs::write(
        gep.adatmappa.join("scanlist.txt"),
        pr_scan::scanlist::write_scan_list(egyszer, kizart, mindig),
    )
    .map_err(|hiba| hiba.to_string())
}

fn figyeltet_ir(gep: &Gep, figyelt: &[String]) -> Result<(), String> {
    fs::write(
        gep.adatmappa.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(figyelt),
    )
    .map_err(|hiba| hiba.to_string())
}

#[test]
fn a_figyelt_mappak_kepei_indulaskor_latszanak_662() -> Result<(), String> {
    proba("alap", |_| Ok(()))
}

#[test]
fn az_eltavolitott_szulo_alatti_figyelt_mappa_latszik_662() -> Result<(), String> {
    proba("szulo", |gep| {
        let szulo = gep.gyoker.join("kepek").to_string_lossy().into_owned();
        fs::write(
            gep.adatmappa.join("scanlist.txt"),
            pr_scan::scanlist::write_scan_list(&[], &[szulo], &[]),
        )
        .map_err(|hiba| hiba.to_string())
    })
}

#[test]
fn serult_adatbazissal_is_latszanak_a_figyelt_mappak_662() -> Result<(), String> {
    proba("serult", |gep| {
        fs::write(
            gep.adatmappa.join(crate::munkasok::INDEX_FAJL),
            b"ez nem db",
        )
        .map_err(|hiba| hiba.to_string())
    })
}

#[test]
fn felkesz_ures_adatbazissal_is_latszanak_a_figyelt_mappak_662() -> Result<(), String> {
    proba("felkesz", |gep| {
        fs::write(gep.adatmappa.join(crate::munkasok::INDEX_FAJL), b"")
            .map_err(|hiba| hiba.to_string())
    })
}

/// A már elrontott mentett állapot: maga a képtár gyökere (a figyelt mappák szülője) kizárt. A
/// javítás után a figyelt mappák maguktól látszanak, a felhasználónak nincs teendője.
#[test]
fn a_kizart_keptargyoker_alatti_figyelt_mappak_latszanak_662() -> Result<(), String> {
    proba_varttal("gyoker", (2, 2), |gep| {
        let szulo = gep.gyoker.join("kepek");
        scanlistat_ir(gep, &[], &[szoveg(&szulo)], &[])?;
        gep.indit_gyokerrel(&szulo)
    })
}

/// A már mentett Windows-szerű állapotból induló próba konkrét mappákat és konkrét képfájlokat
/// vár. A szülő kizárt, a közelebbi figyelt bejegyzés mégis mindkét almappát visszahozza.
#[test]
fn a_kizart_keptargyoker_alatti_figyelt_mappak_es_kepeik_latszanak_662() -> Result<(), String> {
    thread::spawn(|| {
        let gep = Gep::uj("konkret-kepek")?;
        let szulo = gep.gyoker.join("kepek");
        scanlistat_ir(&gep, &[], &[szoveg(&szulo)], &[])?;
        let (mut kepek, mut savban) = gep.indit_pontosan_gyokerrel(&szulo)?;
        let mut vart_kepek: Vec<PathBuf> = gep
            .figyelt
            .iter()
            .map(|mappa| mappa.join("kep.png"))
            .collect();
        let mut vart_mappak = gep.figyelt.clone();
        kepek.sort();
        savban.sort();
        vart_kepek.sort();
        vart_mappak.sort();
        if kepek == vart_kepek && savban == vart_mappak {
            Ok(())
        } else {
            Err(format!(
                "figyelt mappák vagy képek eltérnek: mappa={savban:?}, kép={kepek:?}"
            ))
        }
    })
    .join()
    .map_err(|_| "a próbaszál pánikolt".to_owned())?
}

/// A "Keresés egyszer" mappára is a legközelebbi bejegyzés érvényes: a kizárt szülő alatt
/// újraindítás után is látszik, a nem figyelt testvére nem.
#[test]
fn a_kizart_szulo_alatti_egyszer_beolvasott_mappa_ujrainditas_utan_is_latszik_662(
) -> Result<(), String> {
    proba_varttal("egyszer", (2, 2), |gep| {
        let szulo = gep.gyoker.join("kepek");
        let egyeb = szulo.join("egyeb");
        fs::create_dir_all(&egyeb).map_err(|hiba| hiba.to_string())?;
        image::RgbImage::from_pixel(16, 12, image::Rgb([140, 88, 22]))
            .save(egyeb.join("kep.png"))
            .map_err(|hiba| hiba.to_string())?;
        figyeltet_ir(gep, &[szoveg(&gep.figyelt[0])])?;
        scanlistat_ir(gep, &[szoveg(&gep.figyelt[1])], &[szoveg(&szulo)], &[])?;
        // két egymást követő indítás ugyanazt adja: a mentett állapot dönt, nem a munkamenet
        let elso = gep.indit_gyokerrel(&szulo)?;
        let masodik = gep.indit_gyokerrel(&szulo)?;
        if elso == masodik {
            Ok(masodik)
        } else {
            Err(format!("a két indítás eltér: {elso:?}, {masodik:?}"))
        }
    })
}

/// A fordított irány: a figyelt mappa alatti kizárt almappa nem látszik, a testvére igen.
#[test]
fn a_figyelt_mappa_alatti_kizart_almappa_nem_latszik_662() -> Result<(), String> {
    proba_varttal("almappa", (1, 1), |gep| {
        let szulo = gep.gyoker.join("kepek");
        figyeltet_ir(gep, &[szoveg(&szulo)])?;
        scanlistat_ir(gep, &[], &[szoveg(&gep.figyelt[1])], &[])?;
        gep.indit_gyokerrel(&szulo)
    })
}
