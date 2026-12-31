//! A Képernyővédő ablak billentyűzete (#996), a futtatott PicasaPy mért viselkedése
//! szerint: Tab és Shift+Tab a források, a hatás, a csúszka, a feliratok, az Előnézet,
//! az OK és a Mégse között; a Space működtet, a nyilak a hatást és a csúszkát állítják,
//! az Enter semmit nem tesz, az Esc zár. Nyitáskor az OK fókuszos, gyűrű nélkül.

use slint::platform::Key;
use slint::{ComponentHandle, Model, SharedString};

use crate::felulet_generalt::{KepernyovedoAllapot, KepernyovedoFokusz};
use crate::AppWindow;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Hely {
    fajta: i32,
    forras: i32,
}

/// A fókuszálható vezérlők a PicasaPy sorrendjében; a letiltott Előnézet kimarad.
fn sorrend(app: &AppWindow) -> Vec<Hely> {
    let allapot = app.global::<KepernyovedoAllapot>();
    let fokusz = app.global::<KepernyovedoFokusz>();
    let darab = i32::try_from(allapot.get_forrasok().row_count()).unwrap_or(0);
    let mut helyek: Vec<Hely> = (0..darab)
        .map(|forras| Hely {
            fajta: fokusz.get_forras(),
            forras,
        })
        .collect();
    let mut egy = |fajta| helyek.push(Hely { fajta, forras: 0 });
    egy(fokusz.get_hatas());
    egy(fokusz.get_csuszka());
    egy(fokusz.get_felirat());
    if allapot.get_elonezet_lehet() {
        egy(fokusz.get_elonezet());
    }
    egy(fokusz.get_ok());
    egy(fokusz.get_megse());
    helyek
}

fn lep(app: &AppWindow, irany: isize) {
    let allapot = app.global::<KepernyovedoAllapot>();
    let helyek = sorrend(app);
    let most = helyek.iter().position(|hely| {
        hely.fajta == allapot.get_fokusz_fajta()
            && (hely.fajta != app.global::<KepernyovedoFokusz>().get_forras()
                || hely.forras == allapot.get_fokusz_forras())
    });
    let darab = helyek.len() as isize;
    if darab == 0 {
        return;
    }
    // eltűnt fókusz esetén az elejéről, illetve a végéről
    let kovetkezo = match most {
        Some(most) => (most as isize + irany).rem_euclid(darab),
        None if irany > 0 => 0,
        None => darab - 1,
    };
    let hely = helyek[kovetkezo as usize];
    allapot.set_fokusz_fajta(hely.fajta);
    allapot.set_fokusz_forras(hely.forras);
    allapot.set_fokusz_lathato(true);
}

fn mukodtet(app: &AppWindow) {
    let allapot = app.global::<KepernyovedoAllapot>();
    let fokusz = app.global::<KepernyovedoFokusz>();
    let fajta = allapot.get_fokusz_fajta();
    if fajta == fokusz.get_forras() {
        let hely = usize::try_from(allapot.get_fokusz_forras()).unwrap_or(0);
        if let Some(sor) = allapot.get_forrasok().row_data(hely) {
            allapot.invoke_forras_valtas(sor.kulcs, !sor.kivalasztva);
        }
    } else if fajta == fokusz.get_hatas() {
        allapot.set_hatas_kiemelt(allapot.get_hatas_index());
        allapot.set_hatas_lista(true);
    } else if fajta == fokusz.get_felirat() {
        allapot.invoke_felirat_valtas(!allapot.get_felirat());
    } else if fajta == fokusz.get_elonezet() {
        allapot.invoke_elonezet();
    } else if fajta == fokusz.get_ok() || fajta == fokusz.get_megse() {
        allapot.invoke_bezar();
    }
}

pub(crate) fn billentyu(app: &AppWindow, szoveg: &str, shift: bool) {
    let egy = |k: Key| SharedString::from(k).as_str() == szoveg;
    let allapot = app.global::<KepernyovedoAllapot>();
    let fokusz = app.global::<KepernyovedoFokusz>();
    let utolso = i32::try_from(allapot.get_hatasok().row_count()).unwrap_or(1) - 1;
    let lefele = egy(Key::DownArrow);
    let felfele = egy(Key::UpArrow);
    if allapot.get_hatas_lista() {
        // nyitott lista: a nyilak a kiemelést mozgatják, a Space és az Enter választ
        if egy(Key::Escape) || egy(Key::Tab) || egy(Key::Backtab) {
            allapot.set_hatas_lista(false);
        } else if lefele || felfele {
            let lepes = if lefele { 1 } else { -1 };
            allapot.set_hatas_kiemelt((allapot.get_hatas_kiemelt() + lepes).clamp(0, utolso));
        } else if szoveg == " " || egy(Key::Return) {
            allapot.set_hatas_lista(false);
            allapot.invoke_hatas_valtas(allapot.get_hatas_kiemelt());
        }
        return;
    }
    let fajta = allapot.get_fokusz_fajta();
    if egy(Key::Escape) {
        allapot.invoke_bezar();
    } else if egy(Key::Backtab) || (egy(Key::Tab) && shift) {
        lep(app, -1);
    } else if egy(Key::Tab) {
        lep(app, 1);
    } else if szoveg == " " {
        mukodtet(app);
    } else if fajta == fokusz.get_hatas() && (lefele || felfele) {
        let lepes = if lefele { 1 } else { -1 };
        let uj = (allapot.get_hatas_index() + lepes).clamp(0, utolso);
        if uj != allapot.get_hatas_index() {
            allapot.invoke_hatas_valtas(uj);
        }
    } else if fajta == fokusz.get_csuszka() {
        if egy(Key::RightArrow) {
            allapot.invoke_masodperc_valtas(allapot.get_masodperc() + 1);
        } else if egy(Key::LeftArrow) {
            allapot.invoke_masodperc_valtas(allapot.get_masodperc() - 1);
        }
    }
}
