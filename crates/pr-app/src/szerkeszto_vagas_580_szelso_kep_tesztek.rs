//! A mappa szélén álló kép: a nyílnak nincs hova lépnie, az Enter után a Vágás nyitva marad.

use super::*;
use std::time::{Duration, Instant};

/// A háttérben készülő kép megérkezéséig hajtja a felületet.
fn pihen(p: &mut VagasProba) {
    let vege = Instant::now() + Duration::from_millis(600);
    let _ = p.varj("a pihenő letelt", |_| Instant::now() >= vege);
}

#[test]
fn tdd580_szomszed_nelkul_a_nyil_megtartja_a_nyitott_eszkozt_es_a_kijelolest() -> Result<(), String>
{
    let (mut p, _alap, _, _) = proba("580-edge-arrow", 1, false)?;
    vagas_megnyit(&mut p)?;
    kijelol(&mut p)?;
    let keret = |p: &VagasProba| {
        let vagas = p.app.global::<VagasAllapot>();
        (
            vagas.get_sel_van(),
            vagas.get_sel_bal(),
            vagas.get_sel_felso(),
            vagas.get_sel_szel(),
            vagas.get_sel_mag(),
        )
    };
    let elotte = keret(&p);
    for nyil in [Key::RightArrow, Key::LeftArrow] {
        p.billentyu(nyil);
        assert_eq!(
            keret(&p),
            elotte,
            "szomszéd nélkül a kijelölés maradjon meg"
        );
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
    }

    p.kattint(192.0, 413.0);
    p.varj("a Vágás bezárult", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;
    p.kattint(140.0, 152.0);
    p.varj("a Kiegyenesítés megnyílt", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "tilt"
    })?;
    p.billentyu(Key::RightArrow);
    assert_eq!(
        p.app.get_szerkeszto_allapot().aktiv_eszkoz,
        "tilt",
        "szomszéd nélkül a Kiegyenesítés se záruljon be"
    );
    Ok(())
}

#[test]
fn tdd580_az_utolso_kepen_az_enter_utan_a_nyitott_vagas_a_vagatlan_kepet_mutatja(
) -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-edge-enter", 1, false)?;
    vagas_megnyit(&mut p)?;
    pihen(&mut p);
    let teljes = p.app.get_nezo_kep().size();
    kijelol(&mut p)?;
    p.billentyu(Key::Return);
    pihen(&mut p);
    assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
    assert!(p.kezelo.szerkeszto.borrow().hatalyos_crop().is_some());
    assert_eq!(
        p.app.get_nezo_kep().size(),
        teljes,
        "nyitott Vágásnál a teljes kép látszik, a kijelölés ehhez mér"
    );

    p.kattint(192.0, 413.0);
    p.varj(
        "a bezárt eszköz a mentett vágás szerinti, kisebb képet mutatja",
        |p| p.app.get_nezo_kep().size().width < teljes.width,
    )
}

#[test]
fn tdd580_teljes_szelessegnel_is_all_a_felso_fogantyu_szemkozti_ele() -> Result<(), String> {
    let (mut p, _alap, _, _) = proba("580-edge-handle", 1, false)?;
    vagas_megnyit(&mut p)?;
    arany_valaszt(&mut p, 11)?;
    let (x, y, w, h) = p.festett_kep_doboz();
    p.huz(x + w * 0.1, y + h * 0.3, x + w * 0.9, y + h * 0.95);
    let keret = |p: &VagasProba| {
        let vagas = p.app.global::<VagasAllapot>();
        (
            vagas.get_sel_felso(),
            vagas.get_sel_felso() + vagas.get_sel_mag(),
            vagas.get_sel_szel(),
        )
    };
    let (teteje, alja, _) = keret(&p);
    p.huz(x + w * 0.5, y + h * teteje, x + w * 0.5, y + 1.0);
    let (_, uj_alja, uj_szel) = keret(&p);
    assert!(
        (uj_szel - 1.0).abs() < 0.001,
        "a kijelölés érje el a kép teljes szélességét: {uj_szel}"
    );
    assert!(
        (uj_alja - alja).abs() < 0.005,
        "a szemközti él ne mozduljon: {alja} helyett {uj_alja}"
    );
    Ok(())
}
