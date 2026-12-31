//! A képek jelei billentyűből és helyi menüből (#987): forgatás, tükrözés és csillag. Az írás a
//! csoportos szerkesztés kötegén megy (mappánként egy írás háttérszálon, kilépéskor bevárva); itt a
//! tükrözés és a csillag ini-módosítása és a parancsok hozzárendelése van. A viselkedés a
//! PicasaPy-ból mért (`referencia/picasapy-forgatas-csillag`).
use super::{csoportok, koteg, nev, tajekoztatas, video_e, CsoportosParancs, Haladas, Kesz};
use crate::effekt_katalogus::{ful_csempei, ELSO_FUL};
use crate::elrendezes::SorTipus;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::gyorsbill::ParancsAzonosito;
use crate::racsmodell::Allapot;
use crate::{AppWindow, DiavetitesAllapot, EffektAllapot, TarsitasAllapot};
use pr_ini::IniDocument;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

/// Kijelölés nélkül a forgatás és a tükrözés billentyűje ezt írja ki.
const NINCS_KEP_SZOVEG: &str = "Ki kell jelölnie képeket a forgatáshoz.";
/// Kijelölés nélkül a Ctrl+Shift+B és a Ctrl+Shift+E tájékoztatója (PicasaPy
/// `kotegEffekt`, a magyar szöveg a fordításból való).
const NINCS_KIJELOLT_SZOVEG: &str = "Ehhez a művelethez képek kijelölésére van szükség.";
/// A tájékoztató ablakát a csoportos felület nyitja, a bezárását is az köti be: az Esc, a
/// Szóköz és az OK gomb üresre állítja az üzenetet.
pub(crate) fn tajekoztato_bezarasa(app: &AppWindow) {
    let gyenge = app.as_weak();
    app.global::<TarsitasAllapot>().on_hiba_bezar(move || {
        if let Some(app) = gyenge.upgrade() {
            app.global::<TarsitasAllapot>().set_hiba("".into());
        }
    });
}
const VIZSZINTES: u8 = 1;
const FUGGOLEGES: u8 = 2;

/// A csillag billentyűje vált, a helyi menü Csillagozott képek tétele csak hozzáad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Csillagozas {
    Valt,
    Hozzaad,
}

/// A rács és a néző helyi menüjének tételei.
pub(crate) fn tetel_parancsa(azonosito: &str) -> Option<CsoportosParancs> {
    use CsoportosParancs::{Csillag, Forgatas};
    match azonosito {
        "contextMenuRotateRight" | "viewerMenuRotateRight" => Some(Forgatas(1)),
        "contextMenuRotateLeft" | "viewerMenuRotateLeft" => Some(Forgatas(-1)),
        "contextMenuAddToStarredPhotos" | "viewerMenuAddToStarredPhotos" => {
            Some(Csillag(Csillagozas::Hozzaad))
        }
        _ => None,
    }
}

/// A gyorsbillentyű parancsa.
pub(crate) fn billentyu_parancsa(parancs: ParancsAzonosito) -> Option<CsoportosParancs> {
    use CsoportosParancs::{BillentyuEffekt, Csillag, Forgatas, Tukrozes};
    match parancs {
        ParancsAzonosito::FeketeFeherEffektus => Some(BillentyuEffekt("bw")),
        ParancsAzonosito::AutomatikusJavitas => Some(BillentyuEffekt("enhance")),
        ParancsAzonosito::ForgatasJobbra => Some(Forgatas(1)),
        ParancsAzonosito::ForgatasBalra => Some(Forgatas(-1)),
        ParancsAzonosito::VizszintesTukrozes => Some(Tukrozes(VIZSZINTES)),
        ParancsAzonosito::FuggolegesTukrozes => Some(Tukrozes(FUGGOLEGES)),
        ParancsAzonosito::CsillagAllapotValtas => Some(Csillag(Csillagozas::Valt)),
        _ => None,
    }
}

/// Célkép nélkül a forgatás és a tükrözés billentyűje üzen, a csillagé nem csinál semmit. A
/// forgatóé vetítés alatt nem fut (PicasaPy `shortcutRotateRight`), a tükrözőé igen. A
/// Ctrl+Shift+B és a Ctrl+Shift+E kijelölés nélkül a PicasaPy tájékoztatót mutatja,
/// vetítés alatt némán marad (#944).
pub(crate) fn cel_nelkul(app: &AppWindow, billentyu: &str) {
    let vetites = app.global::<DiavetitesAllapot>().get_nyitva();
    match billentyu {
        "Ctrl+Shift+H" | "Ctrl+Shift+V" => tajekoztatas(app, NINCS_KEP_SZOVEG),
        "Ctrl+R" | "Ctrl+Shift+R" if !vetites => tajekoztatas(app, NINCS_KEP_SZOVEG),
        "Ctrl+Shift+B" | "Ctrl+Shift+E" if !vetites => tajekoztatas(app, NINCS_KIJELOLT_SZOVEG),
        _ => {}
    }
}

pub(super) const NEZO_FORGATAS_JOBBRA: &str = "nezoForgatasJobbra";
pub(super) const NEZO_FORGATAS_BALRA: &str = "nezoForgatasBalra";

/// A nyitott nézőben a helyi menü és a Kép menü forgatása a PicasaPy egyképes `rotateRight`
/// útja, nem a billentyű kötegelt `rotateRightMany` hívása.
pub(crate) fn nezo_forgatasa(app: &AppWindow, azonosito: &str) -> Option<&'static str> {
    if !app.get_nezo_nyitva() {
        return None;
    }
    match azonosito {
        "viewerMenuRotateRight" | "menuBatchRotateRight" => Some(NEZO_FORGATAS_JOBBRA),
        "viewerMenuRotateLeft" | "menuBatchRotateLeft" => Some(NEZO_FORGATAS_BALRA),
        _ => None,
    }
}

/// Az egyképes forgatás videón némán visszatér; a billentyűé üzen.
pub(crate) fn nema_videon(app: &AppWindow, azonosito: &str) -> bool {
    app.get_nezo_aktualis_video() && nezo_forgatasa(app, azonosito).is_some()
}

/// A PicasaPy `rotateRight` és `rotateLeft` egyetlen képre szóló hívása.
pub(super) fn egykepes_forgatas(azonosito: &str) -> bool {
    matches!(azonosito, NEZO_FORGATAS_JOBBRA | NEZO_FORGATAS_BALRA)
}

/// A képtálca forgatógombjának parancsa: több képre a menü néma kötege, egy képre az egyképes.
pub(crate) fn talca_forgatas_azonosito(tobb: bool, jobbra: bool) -> &'static str {
    match (tobb, jobbra) {
        (true, true) => "menuBatchRotateRight",
        (true, false) => "menuBatchRotateLeft",
        (false, true) => NEZO_FORGATAS_JOBBRA,
        (false, false) => NEZO_FORGATAS_BALRA,
    }
}

/// A parancs célképei: nézőben a nézett kép, egyképes forgatásnál a
/// fókuszkép, különben a kijelölés.
pub(super) fn celkepek(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    azonosito: &str,
) -> Vec<PathBuf> {
    match allapot.try_borrow() {
        Ok(allapot) if app.get_nezo_nyitva() => allapot.nezo_celkep_ut().into_iter().collect(),
        Ok(allapot) if egykepes_forgatas(azonosito) => {
            fokuszkep(app, &allapot).into_iter().collect()
        }
        Ok(allapot) => allapot.kijelolt_utak(),
        Err(_) => Vec::new(),
    }
}

/// A rács fókuszképe. A videót az egyképes forgatás szó nélkül kihagyja (PicasaPy
/// `_apply_rotate`).
pub(super) fn fokuszkep(app: &AppWindow, allapot: &Allapot) -> Option<PathBuf> {
    let id = usize::try_from(app.get_fokuszalt_kep()).ok()?;
    let ut = &allapot.fotok.get(id)?.ut;
    (!video_e(ut)).then(|| ut.clone())
}

/// Az írási hiba csak a PicasaPy egyképes hívásainál (`rotateRight`, `toggleStar`) kerül a
/// hibasávba, a kötegeltek (`rotateRightMany`, `toggleStarMany`, `addStarMany`) némák. A csillag
/// váltásánál a kijelölés mérete dönt, a videó is számít.
pub(super) fn hibasav_latszik(parancs: CsoportosParancs, azonosito: &str, kepek: usize) -> bool {
    match parancs {
        CsoportosParancs::Forgatas(_) => egykepes_forgatas(azonosito),
        CsoportosParancs::Tukrozes(_) | CsoportosParancs::Csillag(Csillagozas::Hozzaad) => false,
        CsoportosParancs::Csillag(Csillagozas::Valt) => kepek == 1,
        _ => true,
    }
}

/// A `flipped=` jelzőbitjeinek váltása. A nullára váltott, meglévő sor üresen marad, időbélyeg
/// nem íródik, a videó kimarad.
pub(super) fn tukroz(utak: &[PathBuf], bit: u8, jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    koteg(utak, true, None, false, (jel, haladas), &|regi, uj, ut| {
        let nev = nev(ut);
        let jelzok = pr_ini::mezok::photo_fields(regi, &nev).flip_flags ^ bit;
        let volt_sor = regi
            .section(&nev)
            .is_some_and(|s| s.get("flipped").is_some());
        let uj = if jelzok != 0 {
            uj.ertek_beallitva(&nev, "flipped", &format!("flipped({jelzok})"))?
        } else if volt_sor {
            uj.ertek_beallitva(&nev, "flipped", "")?
        } else {
            uj
        };
        Ok((uj, true, None))
    })
}

/// A PicasaPy `hidden=yes` sorának mappánkénti módosítása. A közös köteg a `pr-ini` íróját
/// használja, ezért a lemezolvasás és -írás a csoportos szerkesztés háttérszálán fut.
pub(super) fn rejtes(
    utak: &[PathBuf],
    rejtett: bool,
    jel: &AtomicBool,
    haladas: &Haladas<'_>,
) -> Kesz {
    koteg(utak, false, None, false, (jel, haladas), &|regi, uj, ut| {
        let nev = nev(ut);
        let volt = regi
            .section(&nev)
            .and_then(|szakasz| szakasz.get("hidden"))
            .is_some_and(|ertek| ertek.eq_ignore_ascii_case("yes"));
        if volt == rejtett {
            return Ok((uj, false, None));
        }
        let uj = if rejtett {
            uj.ertek_beallitva(&nev, "hidden", "yes")?
        } else {
            uj.kulcs_torolve(&nev, "hidden")?
        };
        Ok((uj, true, None))
    })
}

/// Az előszűrés ini-olvasója; a próba a hibáját és a közben érkező idegen írást játssza el vele.
pub(super) type IniOlvaso<'a> = &'a dyn Fn(&Path) -> io::Result<IniDocument>;

/// Azok a képek, amelyeken még nincs csillag; az olvashatatlan ini-jű mappa képei maradnak, hogy
/// az írás a hibát jelezze.
fn csillag_nelkuliek(utak: &[PathBuf], olvas: IniOlvaso<'_>) -> Vec<PathBuf> {
    let Ok(mappak) = csoportok(utak) else {
        return utak.to_vec();
    };
    mappak
        .into_iter()
        .flat_map(|(mappa, kepek)| {
            let ini = olvas(&mappa.join(".picasa.ini")).ok();
            kepek.into_iter().filter(move |ut| {
                !ini.as_ref()
                    .is_some_and(|ini| pr_ini::mezok::photo_fields(ini, &nev(ut)).star)
            })
        })
        .collect()
}

/// A `star=yes` sor váltása vagy hozzáadása, videón is. Egyetlen kép levételekor a szakasz
/// fejléce megmarad, többnél a kiürült szakasz is eltűnik.
pub(super) fn csillagoz(
    utak: &[PathBuf],
    mod_ertek: Csillagozas,
    jel: &AtomicBool,
    haladas: &Haladas<'_>,
) -> Kesz {
    csillagoz_olvasoval(
        utak,
        mod_ertek,
        (jel, haladas),
        &pr_ini::iras::betolt_vagy_ures,
    )
}

/// A `csillagoz` az előszűrés cserélhető olvasójával.
pub(super) fn csillagoz_olvasoval(
    utak: &[PathBuf],
    mod_ertek: Csillagozas,
    folyamat: (&AtomicBool, &Haladas<'_>),
    olvas: IniOlvaso<'_>,
) -> Kesz {
    let celok = match mod_ertek {
        Csillagozas::Valt => utak.to_vec(),
        // a már csillagos kép mappája nem is íródik
        Csillagozas::Hozzaad => csillag_nelkuliek(utak, olvas),
    };
    let egyetlen = utak.len() == 1;
    let allapotok: RefCell<HashMap<PathBuf, bool>> = RefCell::default();
    let kesz = koteg(&celok, false, None, false, folyamat, &|regi, uj, ut| {
        let nev = nev(ut);
        let csillagos = pr_ini::mezok::photo_fields(regi, &nev).star;
        // a hozzáadás sosem vesz le: az előszűrés hibája vagy egy közben érkező idegen
        // csillag után is megmarad a meglévő
        if csillagos && mod_ertek == Csillagozas::Hozzaad {
            return Ok((uj, false, None));
        }
        let uj = if !csillagos {
            uj.ertek_beallitva(&nev, "star", "yes")?
        } else if egyetlen {
            uj.kulcs_torolve_szakaszt_megtartva(&nev, "star")?
        } else {
            uj.kulcs_torolve(&nev, "star")?
        };
        allapotok.borrow_mut().insert(ut.to_path_buf(), !csillagos);
        Ok((uj, true, None))
    });
    // csak a ténylegesen kiírt képek új állapota megy tovább
    let mut csillagok = allapotok.into_inner();
    csillagok.retain(|ut, _| kesz.utak.contains(ut));
    Kesz { csillagok, ..kesz }
}

/// A rács csillaghalmazának átvezetése; a változott sorokat adja, a mappafejlécet is (a
/// csillaggombja a mappa csillagos képeinek számától függ).
pub(crate) fn csillagok_atvezetese(
    allapot: &mut Allapot,
    csillagok: &HashMap<PathBuf, bool>,
) -> Vec<usize> {
    let valtozok: Vec<&PathBuf> = csillagok
        .iter()
        .filter(|(ut, uj)| allapot.csillag_e(ut) != **uj)
        .map(|(ut, _)| ut)
        .collect();
    let kepsorok: Vec<usize> = valtozok
        .into_iter()
        .flat_map(|ut| allapot.csillag_kapcsol(ut))
        .collect();
    let fejlecek = kepsorok.iter().filter_map(|&sor| {
        allapot.sorok[..sor]
            .iter()
            .rposition(|s| matches!(s, SorTipus::Fejlec { .. }))
    });
    fejlecek.chain(kepsorok.iter().copied()).collect()
}

/// Egyetlen kép csillagállapotának váltása és lemezre írása (.picasa.ini, pl. diavetítésből).
pub(crate) fn egy_kep_csillag_valtas(ut: &Path) -> Result<bool, String> {
    let kesz = csillagoz(
        &[ut.to_path_buf()],
        Csillagozas::Valt,
        &AtomicBool::new(false),
        &|_, _, _, _| {},
    );
    if let Some(hiba) = kesz.hiba {
        return Err(hiba);
    }
    Ok(kesz.csillagok.get(ut).copied().unwrap_or(false))
}

/// Egyetlen kép negyedfordulatos forgatása és lemezre írása (.picasa.ini, pl. diavetítésből).
/// `None`, ha a fájlhoz nem íródott forgatás (videó).
pub(crate) fn egy_kep_forgatasa(ut: &Path, delta: i32) -> Result<Option<i32>, String> {
    let kesz = super::forgat(
        &[ut.to_path_buf()],
        delta,
        &AtomicBool::new(false),
        &|_, _, _, _| {},
    );
    if let Some(hiba) = kesz.hiba {
        return Err(hiba);
    }
    Ok(kesz.forgatasok.get(ut).copied())
}

/// Képek elrejtése a lemezen (`hidden=yes`, pl. a sérült képek figyelmeztetéséből).
pub(crate) fn kepek_elrejtese(utak: &[PathBuf]) -> (Vec<PathBuf>, Option<String>) {
    let kesz = koteg(
        utak,
        false,
        None,
        false,
        (&AtomicBool::new(false), &|_, _, _, _| {}),
        &|_, uj, ut| {
            let uj = uj.ertek_beallitva(&nev(ut), "hidden", "yes")?;
            Ok((uj, true, None))
        },
    );
    (kesz.utak, kesz.hiba)
}

/// A nézői effekt őre: videón, nyitott beállítópanel mellett és aktív eszköz
/// (vágás, retusálás, vörösszem és a többi mód-eszköz) alatt nem fut, mint a
/// PicasaPy `runMenuEffect` kapuja (#944).
fn nezoi_effekt_tiltott(app: &AppWindow) -> bool {
    app.get_nezo_aktualis_video()
        || app.global::<EffektAllapot>().get_param_panel_nyitva()
        || !app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
}

/// A nézőben a Ctrl+Shift+B és a Ctrl+Shift+E fület nem vált, és ismételve sem
/// kerül rá kétszer az effekt: a javítást a szerkesztő utolsó tag őre, a
/// fekete-fehér effektet a `menu-bw` esemény őre védi (#944).
pub(crate) fn nezoben_billentyuvel(app: &AppWindow, effekt: &str) {
    if nezoi_effekt_tiltott(app) {
        return;
    }
    match effekt {
        "bw" => app.invoke_szerkeszto_esemeny("menu-bw".into(), 0.0),
        _ => app.invoke_szerkeszto_esemeny(effekt.into(), 0.0),
    }
}

/// A nézőben az effekt a szerkesztőn át hat, ott a Visszavonás veszi vissza.
pub(crate) fn nezoben(app: &AppWindow, effekt: &str) {
    let fulek = app.global::<EffektAllapot>();
    if nezoi_effekt_tiltott(app) {
        return;
    }
    if matches!(effekt, "autolight" | "autocolor" | "enhance") {
        fulek.set_ful(0);
        app.invoke_szerkeszto_esemeny(effekt.into(), 0.0);
        return;
    }
    fulek.set_ful(ELSO_FUL);
    let kulcs = if effekt == "unsharp" {
        "unsharp2"
    } else {
        effekt
    };
    match ful_csempei(ELSO_FUL)
        .iter()
        .position(|csempe| csempe.alap.kulcs == kulcs)
    {
        Some(hely) => app.invoke_szerkeszto_esemeny("effekt".into(), hely as f32),
        None => app.invoke_szerkeszto_esemeny(format!("menu-{effekt}").into(), 0.0),
    }
}

/// Áthelyezés alatt a nézőből kért effekt sorba áll, videón néma.
pub(super) fn nezo_effekt_sorba(
    app: &AppWindow,
    effekt: &'static str,
    cel: Vec<PathBuf>,
    ki: &Sender<FeluletiEsemeny>,
) {
    // nyitott panel vagy aktív eszköz mellett kért effekt a PicasaPy szerint nem fut és nem áll sorba;
    // csak a panel nyitása előtt sorba állt kérés vár a sor elején
    if app.global::<EffektAllapot>().get_param_panel_nyitva()
        || !app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    {
        return;
    }
    if let Some(ut) = cel.into_iter().next() {
        if !video_e(&ut) {
            let _ = ki.send(FeluletiEsemeny::NezoEffektKerelem(effekt, ut));
        }
    }
}

/// A nézőben nyitott kép azonnal az új állapotot mutatja. A forgatás és a szöveg a szűrőláncot
/// nem érinti: a kép nem töltődik újra, így a szerkesztőben a visszavonás és az ismétlés lépései
/// megmaradnak, mint a PicasaPy-ban.
pub(super) fn nezo_frissitese(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    parancs: CsoportosParancs,
    kesz: &Kesz,
) {
    use CsoportosParancs::{
        BillentyuEffekt, Csillag, Effekt, Forgatas, Rejtes, RejtesValtas, Szoveg, Tukrozes,
        Visszavonas,
    };
    let nezett = allapot.try_borrow().ok().and_then(|allapot| {
        let id = allapot.nezett?;
        let ut = allapot.fotok.get(id)?.ut.clone();
        kesz.utak.contains(&ut).then_some((id, ut))
    });
    let Some((id, ut)) = nezett else { return };
    match parancs {
        Forgatas(_) => {
            if let Some(lepes) = kesz.forgatasok.get(&ut) {
                app.set_nezo_forgatas(*lepes);
            }
        }
        Szoveg(lathato) => {
            super::super::nezo_felulet::szoveg_lathatosag_valtozott(app, &ut, lathato);
        }
        Effekt(_) | BillentyuEffekt(_) | Visszavonas => {
            if let Ok(id) = i32::try_from(id) {
                app.invoke_kep_megnyitva(id);
            }
        }
        // a PicasaPy nézője a tükrözést nem rajzolja a nagy képre
        Tukrozes(_) => {}
        Csillag(_) => {
            if let Some(&csillagos) = kesz.csillagok.get(&ut) {
                app.global::<crate::GyorsNezoAllapot>()
                    .set_csillagos(csillagos);
            }
        }
        Rejtes(_) | RejtesValtas => {}
    }
}
