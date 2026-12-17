//! A kijelölés legkisebb mérete a Vágás eszközben (#552): a PicasaPy `CropOverlay.qml` `minSelectionPx`
//! értéke, 24 képpont. Új kijelölés húzásakor és fogantyúval való átméretezéskor is, valódi
//! egéresemények a festett képen (888x636-os ablak, a festett kép 608x456).

use super::*;

/// A PicasaPy `minSelectionPx` értéke.
const MINIMUM: f32 = 24.0;
/// A képpontos összevetés tűrése (a kijelölés normált, f32 értékekből számolt mérete).
const TURES: f32 = 0.6;

/// A festett kép doboza az ablakban: `(x, y, szélesség, magasság)`.
type Doboz = (f32, f32, f32, f32);

/// A nyitott Vágás eszköz egy 320x240-es képpel, és a festett kép dobozával.
fn vagas_megnyitva(album: &Path) -> Result<(VagasProba, Doboz), String> {
    let kep = foto_iras(
        &album.join("kep-0.png"),
        &szines_minta(320, 240),
        ImageFormat::Png,
    )?;
    let mut p = VagasProba::uj_merettel(album, &[kep], 888, 636)?;
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    p.kattint(59.0, 152.0);
    p.varj("a vágás panelje megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    let doboz = p.festett_kep_doboz();
    Ok((p, doboz))
}

/// A kijelölés mérete képpontban a festett képen.
fn kijeloles_meret(p: &VagasProba, szel: f32, mag: f32) -> (f32, f32) {
    let vagas = p.app.global::<VagasAllapot>();
    (vagas.get_sel_szel() * szel, vagas.get_sel_mag() * mag)
}

fn egyenlo(a: f32, b: f32) -> bool {
    (a - b).abs() <= TURES
}

#[test]
fn a_24_kepponton_kisebb_uj_kijeloles_felengedeskor_eltunik_a_nagyobb_marad() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-minimum-uj")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let (mut p, (fx, fy, fw, fh)) = vagas_megnyitva(&album)?;

        // szélesség 20, magasság 40: a szélesség a 24 alatt van
        p.huz(fx + 100.0, fy + 100.0, fx + 120.0, fy + 140.0);
        assert!(
            !p.app.global::<VagasAllapot>().get_sel_van(),
            "a 20 képpont széles kijelölésnek el kell tűnnie"
        );
        // szélesség 40, magasság 23: a magasság a 24 alatt van
        p.huz(fx + 100.0, fy + 100.0, fx + 140.0, fy + 123.0);
        assert!(
            !p.app.global::<VagasAllapot>().get_sel_van(),
            "a 23 képpont magas kijelölésnek el kell tűnnie"
        );
        // egy kattintás sem hagy kijelölést
        p.kattint(fx + 200.0, fy + 200.0);
        assert!(!p.app.global::<VagasAllapot>().get_sel_van());

        // 30x30: marad, és a mérete a húzott
        p.huz(fx + 100.0, fy + 100.0, fx + 130.0, fy + 130.0);
        assert!(
            p.app.global::<VagasAllapot>().get_sel_van(),
            "a 30x30 képpontos kijelölés megmarad"
        );
        let (szel, mag) = kijeloles_meret(&p, fw, fh);
        assert!(
            egyenlo(szel, 30.0) && egyenlo(mag, 30.0),
            "a kijelölés 30x30 képpont: {szel}x{mag}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a minimum-teszt szála pánikolt".to_owned())?
}

#[test]
fn a_fogantyuval_nem_lehet_24_kepponton_kisebbre_huzni_sem_szabad_sem_kotott_aranynal(
) -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-minimum-atmeretezes")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let (mut p, (fx, fy, fw, fh)) = vagas_megnyitva(&album)?;

        // szabad kijelölés: a jobb alsó fogantyút a bal felső sarkon túlra húzzuk
        p.huz(fx + 150.0, fy + 120.0, fx + 350.0, fy + 270.0);
        let vagas = p.app.global::<VagasAllapot>();
        let (bal, felso) = (
            fx + vagas.get_sel_bal() * fw,
            fy + vagas.get_sel_felso() * fh,
        );
        let (jobb, also) = (
            bal + vagas.get_sel_szel() * fw,
            felso + vagas.get_sel_mag() * fh,
        );
        p.huz(jobb, also, bal - 60.0, felso - 60.0);
        let (szel, mag) = kijeloles_meret(&p, fw, fh);
        assert!(
            egyenlo(szel, MINIMUM) && egyenlo(mag, MINIMUM),
            "a szabad kijelölés legalább 24x24 képpont marad: {szel}x{mag}"
        );
        // a bal felső sarok helyben maradt: csak a jobb alsó fogantyú mozgott
        let vagas = p.app.global::<VagasAllapot>();
        assert!(egyenlo(fx + vagas.get_sel_bal() * fw, bal));

        // a bal oldali fogantyú sem megy a jobb oldal mögé 24 képponton belül
        p.huz(fx + 150.0, fy + 120.0, fx + 350.0, fy + 270.0);
        let vagas = p.app.global::<VagasAllapot>();
        let (bal, felso) = (
            fx + vagas.get_sel_bal() * fw,
            fy + vagas.get_sel_felso() * fh,
        );
        let (jobb, also) = (
            bal + vagas.get_sel_szel() * fw,
            felso + vagas.get_sel_mag() * fh,
        );
        p.huz(bal, felso + (also - felso) / 2.0, jobb + 80.0, felso + 10.0);
        let (szel, _) = kijeloles_meret(&p, fw, fh);
        assert!(
            szel >= MINIMUM - TURES,
            "a bal fogantyú nem szoríthatja 24 képpont alá: {szel}"
        );

        // kötött arány (16:9, 11. tétel): a rövidebb oldal is legalább 24 képpont
        p.app.global::<VagasAllapot>().set_arany_index(11);
        p.huz(fx + 100.0, fy + 100.0, fx + 400.0, fy + 330.0);
        let vagas = p.app.global::<VagasAllapot>();
        assert!(vagas.get_sel_van());
        let (bal, felso) = (
            fx + vagas.get_sel_bal() * fw,
            fy + vagas.get_sel_felso() * fh,
        );
        let (jobb, also) = (
            bal + vagas.get_sel_szel() * fw,
            felso + vagas.get_sel_mag() * fh,
        );
        p.huz(jobb, also, bal - 60.0, felso - 60.0);
        let (szel, mag) = kijeloles_meret(&p, fw, fh);
        assert!(
            szel >= MINIMUM - TURES && mag >= MINIMUM - TURES,
            "kötött aránynál mindkét oldal legalább 24 képpont: {szel}x{mag}"
        );
        assert!(
            ((szel / mag) - 16.0 / 9.0).abs() < 0.06,
            "a kötött arány megmarad: {szel}x{mag}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az átméretezési minimum-teszt szála pánikolt".to_owned())?
}
