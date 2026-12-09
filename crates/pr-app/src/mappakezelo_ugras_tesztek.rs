//! A figyelt mappák listájából választott mappát a fa követi: kinyitja az őseit, kijelöli és
//! látótérbe görgeti (#360, picasa-mappakezelo.md 14.3). Valódi egéreseményekkel.

use super::*;

// a `mappakezelo.slint` elrendezése a tartalom bal felső sarkához mérve
const FIGYELT_KOZEP_X: f32 = 413.0;
const FIGYELT_ELSO_SOR_Y: f32 = 344.0;
const SOR_MAGAS: usize = 22;
const FA_LATHATO: usize = 388;
const KIJELOLES: [u8; 3] = [0x25, 0x64, 0x8b];
/// A figyelt lista kijelölt sorának háttere, és egy sor jobb szélének helye (a szöveg után).
const LISTA_KIJELOLES: [u8; 3] = [0x83, 0xa7, 0xbd];
const FIGYELT_JOBB_X: f32 = 542.0;
/// Ennyi testvérmappa tolja a célt a fa látótere alá.
const TOLTELEK: usize = 30;

struct Utak {
    gyoker: String,
    kozeli: String,
    mely: String,
    belso: String,
    cel: String,
    eltunt: String,
}

fn kell(feltetel: bool, uzenet: &str) -> Result<(), String> {
    feltetel.then_some(()).ok_or_else(|| uzenet.to_owned())
}

fn kulon_szalon(
    proba: impl FnOnce(&mut Proba) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    thread::spawn(move || proba(&mut Proba::uj(680)?))
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())?
}

/// A mély mappaág, a figyelt lista (a `figyelt` adja a sorrendet) és a megnyitott párbeszéd.
fn elokeszit(proba: &mut Proba, figyelt: fn(&Utak) -> Vec<&String>) -> Result<Utak, String> {
    let gyoker = proba.gyoker.clone();
    let mely = gyoker.join("z-mely");
    let belso = mely.join("belso");
    let cel = belso.join("cel");
    fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
    for sorszam in 0..TOLTELEK {
        fs::create_dir_all(gyoker.join(format!("a-{sorszam:02}")))
            .map_err(|hiba| hiba.to_string())?;
    }
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let utak = Utak {
        gyoker: szoveg(&gyoker),
        kozeli: szoveg(&gyoker.join("a-02")),
        mely: szoveg(&mely),
        belso: szoveg(&belso),
        cel: szoveg(&cel),
        eltunt: szoveg(&mely.join("eltunt")),
    };
    let lista: Vec<String> = figyelt(&utak).into_iter().cloned().collect();
    fs::write(
        proba.adatmappa.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&lista),
    )
    .map_err(|hiba| hiba.to_string())?;
    proba.app.invoke_mappakezelo_kerve();
    proba.varj("a mappafa betöltésére", |proba| {
        proba.app.get_mappakezelo_nyitva() && !proba.app.get_mappakezelo_betoltes()
    })?;
    kell(
        proba.app.get_mappakezelo_sorok().row_count() == 1,
        "a fa nem összecsukva indul",
    )?;
    Ok(utak)
}

fn figyelt_sorra(proba: &Proba, sorszam: u8) {
    proba.kattint(
        proba.app.get_mappakezelo_tartalom_x() + FIGYELT_KOZEP_X,
        proba.app.get_mappakezelo_tartalom_y()
            + FIGYELT_ELSO_SOR_Y
            + f32::from(sorszam) * SOR_MAGAS as f32,
    );
}

fn nyitva(proba: &Proba, ut: &str) -> bool {
    let sorok = proba.app.get_mappakezelo_sorok();
    (0..sorok.row_count()).any(|index| {
        sorok
            .row_data(index)
            .is_some_and(|sor| sor.ut.as_str() == ut && sor.nyitva)
    })
}

fn fa_teteje(proba: &Proba) -> usize {
    proba.app.get_mappakezelo_fa_y() as usize - SOR_MAGAS / 2
}

/// A fa látóterében látszó kijelölés színű sáv: a teteje (a látótér tetejétől) és a magassága.
fn kijelolt_sav(proba: &Proba) -> Option<(usize, usize)> {
    let kep = proba.rajz();
    let x = (proba.app.get_mappakezelo_fa_x() + proba.app.get_mappakezelo_fa_szel() / 2.0 - 40.0)
        as usize;
    let teteje = fa_teteje(proba);
    let talalat: Vec<usize> = (0..FA_LATHATO)
        .filter(|dy| {
            let pont = kep[(teteje + dy) * SZELESSEG + x];
            [pont.r, pont.g, pont.b] == KIJELOLES
        })
        .collect();
    talalat.first().map(|elso| (*elso, talalat.len()))
}

fn varj_savra(proba: &mut Proba, uzenet: &str, teteje: usize) -> Result<(), String> {
    proba
        .varj(uzenet, |proba| {
            kijelolt_sav(proba) == Some((teteje, SOR_MAGAS))
        })
        .map_err(|hiba| format!("{hiba}; a látott sáv: {:?}", kijelolt_sav(proba)))
}

/// Az utolsó sor a látótér aljára kerül.
const ALSO_SOR: usize = FA_LATHATO - SOR_MAGAS;

#[test]
fn a_figyelt_listabol_valasztva_a_fa_kinyilik_a_sorig_es_odagorget() -> Result<(), String> {
    kulon_szalon(|proba| {
        let utak = elokeszit(proba, |u| vec![&u.gyoker, &u.cel])?;
        figyelt_sorra(proba, 1);
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == utak.cel.as_str(),
            "a figyelt lista sora nem jelölte ki a mappát",
        )?;
        varj_savra(proba, "a cél sorának látótérbe görgetésére", ALSO_SOR)?;
        for ut in [&utak.gyoker, &utak.mely, &utak.belso] {
            kell(nyitva(proba, ut), &format!("az ős nem nyílt ki: {ut}"))?;
        }
        // a görgetés valódi: a cél fölötti sorra kattintva a szülő lesz a kijelölt
        let y = fa_teteje(proba) + ALSO_SOR - SOR_MAGAS / 2;
        proba.kattint(proba.app.get_mappakezelo_fa_x(), y as f32);
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == utak.belso.as_str(),
            "a cél fölött nem a szülőmappa sora látszik",
        )
    })
}

#[test]
fn a_fa_visszafele_is_gorget_a_latszo_sornal_pedig_nem_mozdul() -> Result<(), String> {
    kulon_szalon(|proba| {
        elokeszit(proba, |u| vec![&u.gyoker, &u.cel, &u.kozeli])?;
        figyelt_sorra(proba, 1);
        varj_savra(proba, "a cél sorának látótérbe görgetésére", ALSO_SOR)?;
        figyelt_sorra(proba, 0);
        varj_savra(proba, "a gyökér sorának visszagörgetésére", 0)?;
        // az a-02 a negyedik sor, már látszik: a görgetés marad
        figyelt_sorra(proba, 2);
        for _ in 0..10 {
            proba.utem();
        }
        varj_savra(proba, "a látszó sor helyben kijelölésére", 3 * SOR_MAGAS)
    })
}

#[test]
fn a_fa_kattintas_megallitja_a_folyamatban_levo_kinyitast() -> Result<(), String> {
    kulon_szalon(|proba| {
        let utak = elokeszit(proba, |u| vec![&u.gyoker, &u.cel])?;
        figyelt_sorra(proba, 1);
        // még egyetlen ütem sem futott, a gyökér gyerekei úton vannak
        proba.kattint(
            proba.app.get_mappakezelo_fa_x(),
            proba.app.get_mappakezelo_fa_y(),
        );
        let gyoker = utak.gyoker.clone();
        proba.varj("a gyökér kinyílására", |proba| nyitva(proba, &gyoker))?;
        for _ in 0..40 {
            proba.utem();
            thread::sleep(Duration::from_millis(5));
        }
        kell(
            !nyitva(proba, &utak.mely),
            "a fa a felhasználó kattintása után is tovább nyílt",
        )?;
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == utak.gyoker.as_str(),
            "a fában kattintott sor nem maradt kijelölve",
        )
    })
}

#[test]
fn a_toltes_kozben_valasztott_celig_eljut_az_eltunt_mappanal_nincs_kiemeles() -> Result<(), String>
{
    kulon_szalon(|proba| {
        let utak = elokeszit(proba, |u| vec![&u.gyoker, &u.eltunt, &u.cel])?;
        // a nyíllal indított betöltés közben jön a választás a figyelt listából
        proba.kattint(
            proba.app.get_mappakezelo_fa_kinyito_x(),
            proba.app.get_mappakezelo_fa_y(),
        );
        figyelt_sorra(proba, 2);
        varj_savra(proba, "a cél sorának látótérbe görgetésére", ALSO_SOR)?;
        figyelt_sorra(proba, 1);
        for _ in 0..10 {
            proba.utem();
        }
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == utak.eltunt.as_str(),
            "az eltűnt figyelt mappa nem lett kijelölve",
        )?;
        kell(
            kijelolt_sav(proba).is_none(),
            "a fában elavult kiemelés maradt",
        )
    })
}

/// A figyelt lista adott sorának háttere kiemelt-e (a sor jobb szélén, a szöveg után mérve).
fn lista_kiemelt(proba: &Proba, sorszam: u8) -> bool {
    let kep = proba.rajz();
    let x = (proba.app.get_mappakezelo_tartalom_x() + FIGYELT_JOBB_X) as usize;
    let y = (proba.app.get_mappakezelo_tartalom_y()
        + FIGYELT_ELSO_SOR_Y
        + f32::from(sorszam) * SOR_MAGAS as f32) as usize;
    let pont = kep[y * SZELESSEG + x];
    [pont.r, pont.g, pont.b] == LISTA_KIJELOLES
}

fn kell_lista(proba: &Proba, kiemelt: [bool; 2], uzenet: &str) -> Result<(), String> {
    let latott = [lista_kiemelt(proba, 0), lista_kiemelt(proba, 1)];
    kell(
        latott == kiemelt,
        &format!("{uzenet}; a lista sorai: {latott:?}"),
    )
}

#[test]
fn a_fa_es_a_figyelt_lista_kijelolese_kizarja_egymast() -> Result<(), String> {
    kulon_szalon(|proba| {
        let utak = elokeszit(proba, |u| vec![&u.gyoker, &u.cel])?;
        // nyitáskor a kezdő kijelölés a fában van, ugyanaz a mappa a listában nem kiemelt
        varj_savra(proba, "a kezdő kijelölés kiemelésére a fában", 0)?;
        kell_lista(
            proba,
            [false, false],
            "a fában kijelölt mappa a listában is kiemelt",
        )?;

        // a fában kattintva a lista kijelölése törlődik
        proba.kattint(
            proba.app.get_mappakezelo_fa_x(),
            proba.app.get_mappakezelo_fa_y(),
        );
        varj_savra(proba, "a fasor kiemelésére", 0)?;
        kell_lista(
            proba,
            [false, false],
            "a fa kattintása nem törölte a lista kiemelését",
        )?;

        // a listából választva a kiemelés átkerül a listába, amíg a fa a sorhoz nem ér
        figyelt_sorra(proba, 1);
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == utak.cel.as_str(),
            "a lista sora nem jelölte ki a mappát",
        )?;
        kell(
            kijelolt_sav(proba).is_none(),
            "a lista kattintása után a fában is kiemelt sor maradt",
        )?;
        kell_lista(
            proba,
            [false, true],
            "a választott lista sora nem emelődött ki",
        )?;

        // a fa odaér: a kiemelés a fában van, a lista sora nem kiemelt
        varj_savra(proba, "a cél sorának látótérbe görgetésére", ALSO_SOR)?;
        kell_lista(
            proba,
            [false, false],
            "a fa kiemelése mellett a lista sora is kiemelt",
        )?;

        // újra a fában kattintva (a cél fölötti szülősor) továbbra is csak a fa kiemelt
        let y = fa_teteje(proba) + ALSO_SOR - SOR_MAGAS / 2;
        proba.kattint(proba.app.get_mappakezelo_fa_x(), y as f32);
        varj_savra(proba, "a szülősor kiemelésére", ALSO_SOR - SOR_MAGAS)?;
        kell_lista(
            proba,
            [false, false],
            "a fa kattintása után a lista sora kiemelt",
        )
    })
}

#[test]
fn az_el_nem_ert_figyelt_sor_a_listaban_marad_kiemelve() -> Result<(), String> {
    kulon_szalon(|proba| {
        let utak = elokeszit(proba, |u| vec![&u.gyoker, &u.eltunt])?;
        figyelt_sorra(proba, 1);
        for _ in 0..10 {
            proba.utem();
        }
        kell(
            proba.app.get_mappakezelo_kijelolt_utvonal() == utak.eltunt.as_str(),
            "az eltűnt figyelt mappa nem lett kijelölve",
        )?;
        kell(
            kijelolt_sav(proba).is_none(),
            "a fában elavult kiemelés maradt",
        )?;
        kell_lista(
            proba,
            [false, true],
            "a fában nem található sor a listában sem látszik",
        )
    })
}
