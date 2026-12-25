//! A feliratmező kurzora (#751): a kattintott pont bájtpozícióra váltása a
//! rajzoló betűmértékeivel, és a kurzorhely visszaadása a beviteli mezőnek.

use super::{szin, Piszkozat};
use crate::szoveg_betuk::felold_betu;
use crate::{AppWindow, SzovegAllapot, SzovegRenderEredmeny};
use pr_render::szoveg_horgony::{sor_bal, sortavolsag};
use pr_render::szoveg_rajzolo::{szoveg_meret, SzovegRajzolasParam};
use slint::ComponentHandle;

/// Fókuszt kér a feliratmezőnek; a `kijeloles` a kijelölés másik vége és a
/// kurzor bájthelye. `None` a szöveg végére teszi a kurzort.
pub(super) fn fokusz_kerelem(globalis: &SzovegAllapot, kijeloles: Option<(usize, usize)>) {
    let hely = |bajt: usize| i32::try_from(bajt).unwrap_or(i32::MAX);
    let (vege, kurzor) = kijeloles.map_or((i32::MAX, i32::MAX), |(a, b)| (hely(a), hely(b)));
    globalis.set_kijeloles_vege(vege);
    globalis.set_kurzor_hely(kurzor);
    globalis.set_fokusz_kerelem(globalis.get_fokusz_kerelem().wrapping_add(1));
}

/// A bájthely körüli szó határai: betűk és számok sorozata, ennek híján az
/// egyéb jeleké, végül a szóközöké; sortörésen nem lép át.
fn szo_hatarok(tartalom: &str, hely: usize) -> (usize, usize) {
    let fajta = |jel: char| match jel {
        '\n' | '\r' => 0,
        j if j.is_alphanumeric() || j == '_' => 3,
        j if j.is_whitespace() => 1,
        _ => 2,
    };
    let elotte = tartalom.get(..hely).unwrap_or(tartalom);
    let utana = &tartalom[elotte.len()..];
    // a kattintott betűhatár két oldala közül a szó felőli számít
    let cel = utana
        .chars()
        .next()
        .map_or(0, fajta)
        .max(elotte.chars().next_back().map_or(0, fajta));
    if cel == 0 {
        return (elotte.len(), elotte.len());
    }
    let kezdet = elotte.trim_end_matches(|j| fajta(j) == cel).len();
    let vege = utana.len() - utana.trim_start_matches(|j| fajta(j) == cel).len();
    (kezdet, elotte.len() + vege)
}

/// A feliratmező egeres kijelölése: kattintás (a két pont azonos), húzás vagy
/// dupla kattintásra a szó.
pub(super) fn kijelolest_bekot(app: &AppWindow) {
    let gyenge = app.as_weak();
    app.global::<SzovegAllapot>()
        .on_kijelol(move |x0, y0, x1, y1, forgatas, betu_px, szot| {
            let Some(app) = gyenge.upgrade() else { return };
            let mut p = super::SZOVEG.with(|allapot| allapot.borrow().piszkozat.clone());
            // forgatott képen a doboz a látott szögben áll, nem a mentettben (#815)
            p.forgatas = f64::from(forgatas);
            let betu_px = f64::from(betu_px);
            let rajz = rajz_geometria(&app, &p, betu_px);
            let bajt =
                |x: f32, y: f32| kurzor_bajt(&rajz, &p, (f64::from(x), f64::from(y)), betu_px);
            let egerhez = bajt(x1, y1);
            let szakasz = if szot {
                szo_hatarok(&p.tartalom, egerhez)
            } else {
                (bajt(x0, y0), egerhez)
            };
            fokusz_kerelem(&app.global::<SzovegAllapot>(), Some(szakasz));
        });
}

/// A piszkozat rajzának geometriája (a kép és a doboz mérete). Kurzorral kérve a festék
/// nélküli feliratnak is van képe, ahogy a rétegen.
fn rajz_geometria(app: &AppWindow, p: &Piszkozat, betu_px: f64) -> SzovegRenderEredmeny {
    let globalis = app.global::<SzovegAllapot>();
    globalis.invoke_szoveg_render(
        p.tartalom.clone().into(),
        p.betutipus.clone().into(),
        betu_px as f32,
        p.felkover,
        p.dolt,
        p.alahuzott,
        p.igazitas as i32,
        szin(p.kitolto_rgb),
        szin(p.korvonal_rgb),
        p.korvonal_vastagsag as f32,
        p.csak_korvonal,
        p.atlatszosag as f32,
        p.forgatas as f32,
        globalis.get_betu_verzio(),
        0,
        -1,
    )
}

/// A feliratba kattintott pontot a renderer betűmértékeivel bájtpozícióra váltja.
fn kurzor_bajt(
    rajz: &SzovegRenderEredmeny,
    p: &Piszkozat,
    (x, y): (f64, f64),
    betu_px: f64,
) -> usize {
    let sorok: Vec<(usize, usize)> = {
        let mut sorok = Vec::new();
        let mut kezdet = 0;
        for (index, karakter) in p.tartalom.char_indices() {
            if karakter == '\n' {
                let mut veg = index;
                if veg > kezdet && p.tartalom.as_bytes()[veg - 1] == b'\r' {
                    veg -= 1;
                }
                sorok.push((kezdet, veg));
                kezdet = index + karakter.len_utf8();
            }
        }
        let mut veg = p.tartalom.len();
        if veg > kezdet && p.tartalom.as_bytes()[veg - 1] == b'\r' {
            veg -= 1;
        }
        sorok.push((kezdet, veg));
        sorok
    };
    let szelesseg = f64::from(rajz.doboz_szel).max(0.0);
    let magassag = f64::from(rajz.doboz_mag).max(1.0);
    let kepmeret = rajz.kep.size();
    let dx = x - f64::from(kepmeret.width) * 0.5;
    let dy = y - f64::from(kepmeret.height) * 0.5;
    let helyi_x = szelesseg * 0.5 + dx * p.forgatas.cos() + dy * p.forgatas.sin();
    let helyi_y = magassag * 0.5 - dx * p.forgatas.sin() + dy * p.forgatas.cos();
    // a sorok a sorközzel követik egymást, az utolsó alatt marad a betű lenyúlása (#843)
    let sorkoz = sortavolsag(betu_px);
    let lenyulas = magassag - sorkoz * sorok.len() as f64;
    let index = ((helyi_y - lenyulas) / sorkoz).floor() as isize;
    let sor_index = index.clamp(0, sorok.len() as isize - 1) as usize;
    let (kezdet, veg) = sorok[sor_index];
    let sor = &p.tartalom[kezdet..veg];
    // csak mérés, raszterizálás nélkül: húzás közben minden mozdulatnál fut
    let betu = felold_betu(&p.betutipus, p.felkover, p.dolt);
    let mertes = |resz: &str| {
        szoveg_meret(&SzovegRajzolasParam {
            tartalom: resz,
            betu_bajtok: betu.bajtok.as_slice(),
            subfont: betu.subfont,
            betu_px,
            szintetikus_felkover: betu.szintetikus_felkover,
            szintetikus_dolt: betu.szintetikus_dolt,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0,
            korvonal_rgb: 0,
            korvonal_vastagsag: 0.0,
            csak_korvonal: false,
            atlatszosag: 1.0,
            forgatas: 0.0,
            kurzor: None,
            kijeloles: None,
        })
        .0
    };
    let teljes_sor_szel = mertes(sor);
    let cel_x = helyi_x - sor_bal(p.igazitas, szelesseg, teljes_sor_szel);
    let mut hatarok = vec![(kezdet, "")];
    for (offset, karakter) in sor.char_indices() {
        let vege = offset + karakter.len_utf8();
        hatarok.push((kezdet + vege, &sor[..vege]));
    }
    let mut bal = 0;
    let mut jobb = hatarok.len();
    while bal < jobb {
        let kozep = bal + (jobb - bal) / 2;
        if mertes(hatarok[kozep].1) < cel_x {
            bal = kozep + 1;
        } else {
            jobb = kozep;
        }
    }
    let jeloltek = [bal.saturating_sub(1), bal.min(hatarok.len() - 1)];
    let legjobb = jeloltek
        .into_iter()
        .min_by(|&a, &b| {
            (mertes(hatarok[a].1) - cel_x)
                .abs()
                .total_cmp(&(mertes(hatarok[b].1) - cel_x).abs())
        })
        .unwrap_or(0);
    hatarok[legjobb].0
}

#[cfg(test)]
mod tesztek {
    use super::szo_hatarok;

    #[test]
    fn tdd751_a_szo_hatarai_a_kattintott_betuhatar_korul() {
        let szoveg = "alma körte, szilva";
        let szo = |hely: usize| {
            let (a, b) = szo_hatarok(szoveg, hely);
            &szoveg[a..b]
        };
        assert_eq!(szo(0), "alma");
        assert_eq!(szo(4), "alma", "a szó utáni határ a szóhoz tartozik");
        assert_eq!(szo(8), "körte", "ékezetes betűn belül");
        assert_eq!(szo(szoveg.len()), "szilva");
        assert_eq!(szo_hatarok("a  .  b", 3), (3, 4), "jel a szóközök között");
        assert_eq!(szo_hatarok("a   b", 2), (1, 4), "szóközök sorozata");
        assert_eq!(szo_hatarok("a\n\nb", 2), (2, 2), "üres sorban nincs mit");
    }
}
