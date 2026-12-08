use super::*;

#[test]
fn az_alt_es_a_gyorsbetu_a_megfelelo_fomenut_nyitja() -> Result<(), String> {
    let proba = Proba::uj()?;
    // a magyar gyorsbetűk a PicasaPy-éi, például S&zerkesztés és &Eszközök
    for (sorszam, betu) in ["F", "Z", "N", "M", "P", "R", "E", "S"]
        .into_iter()
        .enumerate()
    {
        proba.billentyuzik(&format!("Alt+{betu}"))?;
        assert_eq!(proba.nyitott(), sorszam as i32, "Alt+{betu}");
        proba.billentyuzik("Esc")?;
        assert_eq!(proba.nyitott(), -1, "Esc az Alt+{betu} után");
    }
    assert_eq!(proba.kilepesek.get(), 0);
    Ok(())
}

#[test]
fn a_mappakezelo_gyorsbetuje_alt_e_utan_mukodik_valodi_billentyuvel() -> Result<(), String> {
    let proba = Proba::uj()?;
    proba.billentyuzik("Alt+E")?;
    assert_eq!(proba.nyitott(), 6);
    proba.billentyuzik("M")?;
    assert!(proba.app.get_mappakezelo_nyitva());
    Ok(())
}

#[test]
fn a_tiltott_pont_billentyuje_semmit_nem_valtoztat() -> Result<(), String> {
    let proba = Proba::uj()?;
    let billentyuk: BTreeSet<&str> = bejar()
        .iter()
        .map(|h| h.tetel.gyorsbillentyu)
        .filter(|b| !b.is_empty())
        .collect();
    assert!(billentyuk.len() >= 20, "{billentyuk:?}");
    for nezoben in [false, true] {
        proba.app.set_nezo_nyitva(nezoben);
        proba.rajz();
        for billentyu in &billentyuk {
            let elotte = proba.lenyomat();
            proba.billentyuzik(billentyu)?;
            assert_eq!(proba.lenyomat(), elotte, "{billentyu}, nézőben: {nezoben}");
            assert_eq!(proba.nyitott(), -1, "{billentyu} menüt nyitott");
        }
    }
    Ok(())
}
