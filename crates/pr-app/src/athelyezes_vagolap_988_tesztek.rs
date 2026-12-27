//! A fájl-vágólap teljes felületi útja (#988).

use super::*;

fn ctrl_billentyu(k: &mut Kepernyo, billentyu: &str) {
    let ablak = k.proba.app.window();
    ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed {
        text: slint::platform::Key::Control.into(),
    });
    let text = slint::SharedString::from(billentyu);
    ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased {
        text: slint::platform::Key::Control.into(),
    });
    k.proba.kezelo.utem(&k.proba.app);
}

fn mappaba(k: &mut Kepernyo, ut: &Path) -> Eredmeny {
    let (sor, x, y) = k.mappasor(ut)?;
    k.kattint((x, y), &[]);
    k.var("a kattintott célmappa aktív", |k| {
        usize::try_from(k.proba.app.get_aktiv_mappa()).ok() == Some(sor)
    })
}

fn vagolapra(k: &mut Kepernyo, kep: &str, vagas: bool) -> Eredmeny {
    let forras = k.forras.clone();
    mappaba(k, &forras)?;
    let ut = forras.join(kep);
    let pont = k.cella(&ut)?;
    k.kattint(pont, &[]);
    ctrl_billentyu(k, if vagas { "x" } else { "c" });
    let felulet = k.proba.app.global::<AthelyezesAllapot>();
    assert_eq!(
        felulet
            .get_fajl_vagolap_utak()
            .row_data(0)
            .map(|ut| ut.to_string()),
        Some(ut.to_string_lossy().into_owned()),
        "a billentyű a kijelölt fájlt teszi a vágólapra"
    );
    assert_eq!(felulet.get_fajl_vagolap_vagas(), vagas);
    Ok(())
}

fn illeszd_be(k: &mut Kepernyo, elmenti: bool) -> Eredmeny {
    let cel = k.cel.clone();
    mappaba(k, &cel)?;
    ctrl_billentyu(k, "v");
    k.var("a beillesztés megerősítése megjelenik", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.valaszol(if elmenti { ATHELYEZES_GOMB } else { MEGSE_GOMB });
    k.var("a megerősítés bezárul", |k| {
        k.lap() == AthelyezesLap::Nincs
    })
}

#[test]
fn a_vagolap_masol_vag_es_megszakit_valodi_esemenyekkel() -> Eredmeny {
    let mut k = kepernyo("vagolap-988")?;
    let masolt = k.forras.join("a 1.jpg");
    let beillesztett = k.cel.join("a 1.jpg");
    vagolapra(&mut k, "a 1.jpg", false)?;
    illeszd_be(&mut k, true)?;
    k.var("a másolt kép a célmappába került", |_| {
        beillesztett.is_file()
    })?;
    assert!(masolt.is_file(), "másoláskor a forrás megmarad");
    assert!(
        fs::read_to_string(k.cel.join(".picasa.ini")).is_ok_and(|ini| ini.contains("[a 1.jpg]"))
    );

    vagolapra(&mut k, "a 1.jpg", false)?;
    let cel_mappa = k.cel.clone();
    mappaba(&mut k, &cel_mappa)?;
    ctrl_billentyu(&mut k, "v");
    k.var("a második beillesztés kérdez", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.valaszol(ATHELYEZES_GOMB);
    k.var("a névütközésről kérdez", |k| {
        k.lap() == AthelyezesLap::Utkozes
    })?;
    k.valaszol(ATNEVEZES_GOMB);
    let atnevezett = k.cel.join("a 1-1.jpg");
    k.var("a másolat új nevet kap", |_| atnevezett.is_file())?;
    assert!(masolt.is_file(), "névütközésnél az eredeti megmarad");

    vagolapra(&mut k, "b.jpg", false)?;
    illeszd_be(&mut k, false)?;
    assert!(k.forras.join("b.jpg").is_file());
    assert!(
        !k.cel.join("b.jpg").exists(),
        "megszakításkor nincs másolat"
    );

    vagolapra(&mut k, "b.jpg", true)?;
    illeszd_be(&mut k, true)?;
    let forras = k.forras.join("b.jpg");
    let cel = k.cel.join("b.jpg");
    k.var("a kivágott kép átkerül", |_| {
        !forras.exists() && cel.is_file()
    })?;
    Ok(())
}
