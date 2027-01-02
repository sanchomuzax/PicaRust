//! A főablak helyének, méretének és nagyra nyitott állapotának mentése (#1014),
//! a PicasaPy (`window_geometry.py`) mintájára, fizikai helykulccsal.

use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, LogicalSize, PhysicalPosition, WindowPosition};

use crate::beallitas_tar::{self, BeallitasIro, KILEPESI_MENTES_HATARIDO};
use crate::mappalista_nezet::TaroltErtek;
use crate::AppWindow;

#[path = "foablak_linux_panel.rs"]
mod linux_panel;

const KULCS_X: &str = "window/physical-x";
const KULCS_Y: &str = "window/physical-y";
const REGI_KULCS_X: &str = "window/x";
const REGI_KULCS_Y: &str = "window/y";
const KULCS_SZELESSEG: &str = "window/width";
const KULCS_MAGASSAG: &str = "window/height";
const KULCS_MAXIMALIZALT: &str = "window/maximized";
/// Ez alatt a mentett méret hibás adatnak számít, ahogy a PicasaPyban is.
const LEGKISEBB_MERET: i32 = 200;
const LATHATO_MARGO: i32 = 48;
const LEGKISEBB_ABLAK: (i32, i32) = (1013, 29);
/// Windowson a kis méretre tett ablak helye -32000 körül van (fizikai képpontban).
const LEBONTOTT_HELY: i32 = -30000;
/// Ennyit vár a felület a háttérolvasásra, hogy a méret a megjelenés előtt beálljon.
const OLVASAS_HATARIDO: Duration = Duration::from_millis(500);
/// Teljes képernyőn (gyorsnéző) ennyi időnként nézzük, kilépett-e már belőle az ablak.
const TELJES_KEPERNYOS_VARAS: Duration = Duration::from_millis(250);
const ASZTAL_VARAS_LEPES: u32 = 50;
/// 50 lépés 10 ms-mal, utána 250 ms-mal: a nagyra nyitás legfeljebb kb. 3 másodpercet vár.
const NAGYRA_NYITOTT_VARAS_LEPES: u32 = 60;
const TERULET_HATARIDO: Duration = Duration::from_secs(2);

pub(crate) trait Ablakfelulet {
    /// A hely fizikai képpontban; `None`, ha az ablakkezelő nem adja meg (Wayland).
    fn fizikai_hely(&self) -> Option<(i32, i32)>;
    /// A méret logikai képpontban.
    fn meret(&self) -> (i32, i32);
    fn kijelzok(&self) -> Vec<Kijelzo>;
    /// Nagyra nyitott vagy teljes képernyős.
    fn nagyra_nyitott(&self) -> bool;
    fn minimalizalt(&self) -> bool;
    fn meretez(&self, szelesseg: i32, magassag: i32);
    fn helyez(&self, x: i32, y: i32);
    fn nagyra_nyit(&self);
}

impl Ablakfelulet for slint::Window {
    fn fizikai_hely(&self) -> Option<(i32, i32)> {
        match self.with_winit_window(|ablak| ablak.outer_position()) {
            Some(Ok(hely)) => Some((hely.x, hely.y)),
            Some(Err(_)) => None,
            // Winit-ablak nélkül (próbaablakon) a (0, 0) nem különböztethető meg az ismeretlentől.
            None => {
                let hely = self.position();
                ((hely.x, hely.y) != (0, 0)).then_some((hely.x, hely.y))
            }
        }
    }

    fn meret(&self) -> (i32, i32) {
        let meret = self.size().to_logical(self.scale_factor());
        (meret.width.round() as i32, meret.height.round() as i32)
    }

    fn kijelzok(&self) -> Vec<Kijelzo> {
        self.with_winit_window(|ablak| {
            ablak
                .available_monitors()
                .filter_map(|monitor| {
                    let hely = monitor.position();
                    let meret = monitor.size();
                    let (Ok(szel), Ok(mag)) =
                        (i32::try_from(meret.width), i32::try_from(meret.height))
                    else {
                        return None;
                    };
                    (szel > 0 && mag > 0).then_some(Kijelzo {
                        hely: (hely.x, hely.y),
                        meret: (szel, mag),
                        arany: monitor.scale_factor(),
                        hasznalhato: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
    }

    fn nagyra_nyitott(&self) -> bool {
        self.is_maximized() || self.is_fullscreen()
    }

    fn minimalizalt(&self) -> bool {
        self.is_minimized()
    }

    fn meretez(&self, szelesseg: i32, magassag: i32) {
        self.set_size(LogicalSize::new(szelesseg as f32, magassag as f32));
    }

    fn helyez(&self, x: i32, y: i32) {
        self.set_position(WindowPosition::Physical(PhysicalPosition::new(x, y)));
    }

    fn nagyra_nyit(&self) {
        self.set_maximized(true);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Kijelzo {
    pub(crate) hely: (i32, i32),
    pub(crate) meret: (i32, i32),
    pub(crate) arany: f64,
    pub(crate) hasznalhato: Option<(i32, i32, i32, i32)>,
}

impl Kijelzo {
    fn arany(&self) -> f64 {
        if self.arany.is_finite() && self.arany > 0.0 {
            self.arany
        } else {
            1.0
        }
    }

    fn terulet(&self) -> (i32, i32, i32, i32) {
        self.hasznalhato
            .unwrap_or((self.hely.0, self.hely.1, self.meret.0, self.meret.1))
    }
}

fn cel_kijelzo(hely: (i32, i32), kijelzok: &[Kijelzo]) -> Option<&Kijelzo> {
    if let Some(k) = kijelzok.iter().find(|k| {
        let tures = (8.0 * k.arany()).round() as i32;
        (1..=tures.max(8)).contains(&k.hely.0.saturating_sub(hely.0))
            && (k.hely.1..k.hely.1.saturating_add(k.meret.1)).contains(&hely.1)
    }) {
        return Some(k);
    }
    let tavolsag = |k: &Kijelzo| {
        let tengely = |kezdet: i32, meret: i32, ertek: i32| {
            i128::from(
                kezdet
                    .saturating_sub(ertek)
                    .max(
                        ertek
                            .saturating_sub(kezdet)
                            .saturating_sub(meret)
                            .saturating_add(1),
                    )
                    .max(0),
            )
        };
        let (dx, dy) = (
            tengely(k.hely.0, k.meret.0, hely.0),
            tengely(k.hely.1, k.meret.1, hely.1),
        );
        dx * dx + dy * dy
    };
    kijelzok.iter().min_by_key(|k| tavolsag(k))
}

fn asztal_terulet(kijelzok: &[Kijelzo]) -> Option<(i32, i32, i32, i32)> {
    let mut szelek: Option<(i32, i32, i32, i32)> = None;
    for k in kijelzok {
        let (x, y, szel, mag) = k.terulet();
        if szel <= 0 || mag <= 0 {
            continue;
        }
        let (jobb, also) = (x.saturating_add(szel), y.saturating_add(mag));
        szelek = Some(match szelek {
            None => (x, y, jobb, also),
            Some((bal, felso, j, a)) => (bal.min(x), felso.min(y), j.max(jobb), a.max(also)),
        });
    }
    szelek.map(|(b, f, j, a)| (b, f, j.saturating_sub(b), a.saturating_sub(f)))
}

type TeruletPar = ((i32, i32, i32, i32), (i32, i32, i32, i32));
type Teruletek = Vec<TeruletPar>;
type HelyEsMeret = (Option<(i32, i32)>, Option<(i32, i32)>);
type ElsoEredmeny = (Option<Mentett>, Option<(i32, i32)>, Option<(i32, i32)>);
type EsemenyEredmeny = (bool, bool, Option<(i32, i32)>, Option<(i32, i32)>);

fn hasznalhato_teruletek_lekerdez() -> Teruletek {
    #[cfg(windows)]
    {
        const PARANCS: &str = "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Screen]::AllScreens | ForEach-Object { '{0},{1},{2},{3},{4},{5},{6},{7}' -f $_.Bounds.X,$_.Bounds.Y,$_.Bounds.Width,$_.Bounds.Height,$_.WorkingArea.X,$_.WorkingArea.Y,$_.WorkingArea.Width,$_.WorkingArea.Height }";
        crate::elso_inditas::meghajtok::powershell_kimenet(PARANCS)
            .map(|kimenet| hasznalhato_teruletek_a_kimenetbol(&kimenet))
            .unwrap_or_else(|hiba| {
                crate::naplo(&format!("a használható terület nem kérhető le: {hiba}"));
                Vec::new()
            })
    }
    #[cfg(target_os = "linux")]
    {
        linux_panel::hasznalhato_teruletek()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Vec::new()
    }
}

#[cfg(any(windows, test))]
fn hasznalhato_teruletek_a_kimenetbol(kimenet: &[u8]) -> Teruletek {
    String::from_utf8_lossy(kimenet)
        .lines()
        .filter_map(|sor| {
            let szamok: Vec<i32> = sor
                .split(',')
                .map(|m| m.trim().parse::<i32>().ok())
                .collect::<Option<_>>()?;
            let [x, y, szel, mag, hx, hy, hszel, hmag] = szamok.as_slice() else {
                return None;
            };
            (*hszel > 0 && *hmag > 0).then_some(((*x, *y, *szel, *mag), (*hx, *hy, *hszel, *hmag)))
        })
        .collect()
}

fn hasznalhato_hozzaad(mut kijelzok: Vec<Kijelzo>, teruletek: &[TeruletPar]) -> Vec<Kijelzo> {
    for k in &mut kijelzok {
        if let Some((_, t)) = teruletek
            .iter()
            .find(|(b, _)| *b == (k.hely.0, k.hely.1, k.meret.0, k.meret.1))
        {
            k.hasznalhato = Some(*t);
        }
    }
    kijelzok
}

/// A visszaállítandó állapot: a hely, a méret és a nagyra nyitott jelző.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mentett {
    hely: Option<(i32, i32)>,
    regi_hely: Option<(i32, i32)>,
    meret: Option<(i32, i32)>,
    maximalizalt: bool,
}

fn ertelmes_meret((szelesseg, magassag): (i32, i32)) -> bool {
    szelesseg >= LEGKISEBB_MERET && magassag >= LEGKISEBB_MERET
}

fn ertelmez(
    x: Option<&str>,
    y: Option<&str>,
    szelesseg: Option<&str>,
    magassag: Option<&str>,
    maximalizalt: Option<&str>,
) -> Mentett {
    let szam = |ertek: Option<&str>| ertek.and_then(|ertek| ertek.trim().parse::<i32>().ok());
    Mentett {
        hely: szam(x).zip(szam(y)),
        regi_hely: None,
        meret: szam(szelesseg)
            .zip(szam(magassag))
            .filter(|meret| ertelmes_meret(*meret)),
        maximalizalt: maximalizalt == Some("true"),
    }
}

/// A beállításfájl olvasása. Csak háttérszálon futhat.
fn olvas(gyorstar: &Path) -> Mentett {
    let ertek = |kulcs| beallitas_tar::ertek(gyorstar, kulcs);
    let mut mentett = ertelmez(
        ertek(KULCS_X).as_deref(),
        ertek(KULCS_Y).as_deref(),
        ertek(KULCS_SZELESSEG).as_deref(),
        ertek(KULCS_MAGASSAG).as_deref(),
        ertek(KULCS_MAXIMALIZALT).as_deref(),
    );
    if mentett.hely.is_none() {
        let szam = |kulcs| ertek(kulcs).and_then(|e| e.trim().parse::<i32>().ok());
        mentett.regi_hely = szam(REGI_KULCS_X).zip(szam(REGI_KULCS_Y));
    }
    mentett
}

fn helye(mentett: Mentett, kijelzok: &[Kijelzo]) -> Option<(i32, i32)> {
    if mentett.hely.is_some() || kijelzok.is_empty() {
        return mentett.hely;
    }
    let regi = mentett.regi_hely?;
    let logikai: Vec<Kijelzo> = kijelzok
        .iter()
        .map(|k| {
            let oszt = |e: i32| (f64::from(e) / k.arany()).round() as i32;
            Kijelzo {
                hely: (oszt(k.hely.0), oszt(k.hely.1)),
                meret: (oszt(k.meret.0), oszt(k.meret.1)),
                ..*k
            }
        })
        .collect();
    let cel = cel_kijelzo(regi, &logikai)?;
    let szor = |e: i32| (f64::from(e) * cel.arany()).round() as i32;
    Some((szor(regi.0), szor(regi.1)))
}

fn igazit_meret(
    (szelesseg, magassag): (i32, i32),
    asztal: Option<(i32, i32, i32, i32)>,
    (min_szel, min_mag): (i32, i32),
) -> Option<(i32, i32)> {
    if !ertelmes_meret((szelesseg, magassag)) {
        return None;
    }
    match asztal {
        Some((_, _, vw, vh)) if vw <= 0 || vh <= 0 => None,
        Some((_, _, vw, vh)) => Some((
            szelesseg.min(vw).max(min_szel),
            magassag.min(vh).max(min_mag),
        )),
        None => Some((szelesseg.max(min_szel), magassag.max(min_mag))),
    }
}

fn igazit_hely(
    hely: (i32, i32),
    logikai_szel: i32,
    cel: &Kijelzo,
    kijelzok: &[Kijelzo],
) -> (i32, i32) {
    let (vx, vy, vw, vh) = asztal_terulet(kijelzok).unwrap_or_else(|| cel.terulet());
    let sav = (f64::from(LATHATO_MARGO) * cel.arany()).round() as i32;
    let szelesseg = (f64::from(logikai_szel) * cel.arany()).round() as i32;
    let fog_x = |x: i32, tx: i32, tw: i32| {
        x.min(tx.saturating_add(tw).saturating_sub(sav))
            .max(tx.saturating_add(sav).saturating_sub(szelesseg))
    };
    let fog_y = |y: i32, ty: i32, th: i32| y.min(ty.saturating_add(th).saturating_sub(sav)).max(ty);
    let (x, y) = (fog_x(hely.0, vx, vw), fog_y(hely.1, vy, vh));
    let lathato = kijelzok.iter().any(|k| {
        let (tx, ty, tw, th) = k.terulet();
        let atfedes = x
            .saturating_add(szelesseg)
            .min(tx.saturating_add(tw))
            .saturating_sub(x.max(tx));
        let atfedes_y = y
            .saturating_add(sav)
            .min(ty.saturating_add(th))
            .saturating_sub(y.max(ty));
        atfedes >= sav.min(szelesseg) && atfedes_y >= sav.min(th)
    });
    if lathato {
        (x, y)
    } else {
        let (tx, ty, tw, th) = cel.terulet();
        (fog_x(x, tx, tw), fog_y(y, ty, th))
    }
}

fn meret_hatar(kijelzok: &[Kijelzo], cel: Option<&Kijelzo>) -> Option<(i32, i32, i32, i32)> {
    match (asztal_terulet(kijelzok), cel) {
        (Some((_, _, szel, mag)), Some(cel)) => {
            let logikai = |e: i32| (f64::from(e) / cel.arany()).round() as i32;
            Some((0, 0, logikai(szel), logikai(mag)))
        }
        _ if kijelzok.is_empty() => None,
        _ => Some((0, 0, 0, 0)),
    }
}

fn alkalmaz_kijelzokkel(
    ablak: &impl Ablakfelulet,
    mentett: Mentett,
    min_meret: (i32, i32),
    kijelzok: &[Kijelzo],
) -> HelyEsMeret {
    let hely = helye(mentett, kijelzok);
    let cel = hely
        .and_then(|h| cel_kijelzo(h, kijelzok))
        .or_else(|| kijelzok.first());
    let mut alkalmazott_hely = None;
    let alkalmazott_meret = match mentett
        .meret
        .and_then(|meret| igazit_meret(meret, meret_hatar(kijelzok, cel), min_meret))
    {
        Some((szel, mag)) => {
            ablak.meretez(szel, mag);
            Some((szel, mag))
        }
        // a kijelzők hibás adata miatt eldobott méretnél a hely sem megbízható
        None if mentett.meret.is_some() => None,
        // mentett méret nélkül a jelenlegi méret marad, de a minimum alá nem eshet,
        // a mentett hely pedig így is visszaáll
        None => {
            let jelenlegi = ablak.meret();
            let emelt = (jelenlegi.0.max(min_meret.0), jelenlegi.1.max(min_meret.1));
            if emelt != jelenlegi {
                ablak.meretez(emelt.0, emelt.1);
            }
            Some(emelt)
        }
    };
    if let (Some(hely), Some(cel), Some((szel, _))) = (hely, cel, alkalmazott_meret) {
        let beallitott = igazit_hely(hely, szel, cel, kijelzok);
        ablak.helyez(beallitott.0, beallitott.1);
        alkalmazott_hely = Some(beallitott);
    }
    if mentett.maximalizalt {
        ablak.nagyra_nyit();
    }
    (alkalmazott_hely, alkalmazott_meret)
}

/// A felhasználó átméretezett a mentett méret óta.
fn felhasznalo_atmeretezett(
    ablak: &impl Ablakfelulet,
    alkalmazott_meret: Option<(i32, i32)>,
) -> bool {
    matches!(alkalmazott_meret, Some(alkalmazott) if ablak.meret() != alkalmazott)
}

fn kesoi_igazitas(
    ablak: &impl Ablakfelulet,
    mentett: Mentett,
    min_meret: (i32, i32),
    kijelzok: &[Kijelzo],
    alkalmazott_hely: Option<(i32, i32)>,
    alkalmazott_meret: Option<(i32, i32)>,
) {
    let elmozditott = matches!(
        (ablak.fizikai_hely(), alkalmazott_hely),
        (Some(most), Some(alkalmazott)) if most != alkalmazott
    );
    if ablak.nagyra_nyitott() || elmozditott {
        return;
    }
    let hely = helye(mentett, kijelzok);
    let cel = hely
        .and_then(|h| cel_kijelzo(h, kijelzok))
        .or_else(|| kijelzok.first());
    let Some(cel) = cel else {
        return;
    };
    let meret = mentett
        .meret
        .and_then(|meret| igazit_meret(meret, meret_hatar(kijelzok, Some(cel)), min_meret));
    if mentett.meret.is_some() && meret.is_none() {
        return;
    }
    let atmeretezett = felhasznalo_atmeretezett(ablak, alkalmazott_meret);
    if let Some(meret) = meret.filter(|meret| !atmeretezett && Some(*meret) != mentett.meret) {
        ablak.meretez(meret.0, meret.1);
    }
    let szel = if atmeretezett {
        ablak.meret().0
    } else {
        meret
            .map(|meret| meret.0)
            .unwrap_or_else(|| ablak.meret().0)
    };
    if let Some(hely) = hely {
        let beallitott = igazit_hely(hely, szel, cel, kijelzok);
        if beallitott != hely {
            ablak.helyez(beallitott.0, beallitott.1);
        }
    }
}

fn elso_alkalmazas(
    ablak: &impl Ablakfelulet,
    mentett: Mentett,
    min_meret: (i32, i32),
    kijelzok: &[Kijelzo],
) -> ElsoEredmeny {
    let kijelzore_var = kijelzok.is_empty()
        && (mentett.hely.is_some()
            || mentett.regi_hely.is_some()
            || (mentett.meret.is_some() && !mentett.maximalizalt));
    let most = Mentett {
        maximalizalt: mentett.maximalizalt && !kijelzore_var,
        ..mentett
    };
    let (alkalmazott_hely, alkalmazott_meret) =
        alkalmaz_kijelzokkel(ablak, most, min_meret, kijelzok);
    (
        kijelzore_var.then_some(mentett),
        alkalmazott_hely,
        alkalmazott_meret,
    )
}

/// A kijelzők listájának megérkezése a várakozás után: a közbeni átméretezés
/// csak a méretet védi, a mentett hely és nagyra nyitás ilyenkor is érvénybe lép.
fn kijelzo_megerkezett(
    ablak: &impl Ablakfelulet,
    mentett: Mentett,
    min_meret: (i32, i32),
    kijelzok: &[Kijelzo],
    alkalmazott_meret: Option<(i32, i32)>,
) -> HelyEsMeret {
    if ablak.nagyra_nyitott() {
        return (None, alkalmazott_meret);
    }
    if felhasznalo_atmeretezett(ablak, alkalmazott_meret) {
        let hely = helye(mentett, kijelzok);
        let cel = hely
            .and_then(|h| cel_kijelzo(h, kijelzok))
            .or_else(|| kijelzok.first());
        let mut alkalmazott_hely = None;
        if let (Some(hely), Some(cel)) = (hely, cel) {
            let beallitott = igazit_hely(hely, ablak.meret().0, cel, kijelzok);
            ablak.helyez(beallitott.0, beallitott.1);
            alkalmazott_hely = Some(beallitott);
        }
        if mentett.maximalizalt {
            ablak.nagyra_nyit();
        }
        return (alkalmazott_hely, Some(ablak.meret()));
    }
    alkalmaz_kijelzokkel(ablak, mentett, min_meret, kijelzok)
}

/// A kijelzők listája a várakozás végéig üres maradt: a mentett nagyra nyitott
/// állapot ilyenkor is érvénybe lép, a közbeni átméretezés csak a méretet védi.
fn varakozas_vege(ablak: &impl Ablakfelulet, mentett: Mentett) {
    if mentett.maximalizalt {
        ablak.nagyra_nyit();
    }
}

fn varasi_hatar(mentett: Mentett) -> u32 {
    if mentett.maximalizalt {
        NAGYRA_NYITOTT_VARAS_LEPES
    } else {
        ASZTAL_VARAS_LEPES
    }
}

#[cfg(test)]
fn alkalmaz(ablak: &impl Ablakfelulet, mentett: Mentett) {
    let _ = alkalmaz_kijelzokkel(ablak, mentett, LEGKISEBB_ABLAK, &ablak.kijelzok());
}

fn app_min_meret(app: &AppWindow) -> (i32, i32) {
    (
        (app.get_ablak_min_szelesseg().round() as i32).max(LEGKISEBB_ABLAK.0),
        (app.get_ablak_min_magassag().round() as i32).max(LEGKISEBB_ABLAK.1),
    )
}

pub(crate) struct Olvasas(mpsc::Receiver<Mentett>, mpsc::Receiver<Teruletek>);

pub(crate) fn olvasas_indit(gyorstar: &Path) -> Olvasas {
    let (mentett_ki, mentett_be) = mpsc::channel();
    let (terulet_ki, terulet_be) = mpsc::channel();
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let _ = mentett_ki.send(olvas(&gyorstar));
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(hasznalhato_teruletek_lekerdez());
        });
        let _ = terulet_ki.send(be.recv_timeout(TERULET_HATARIDO).unwrap_or_default());
    });
    Olvasas(mentett_be, terulet_be)
}

fn elso_esemeny(app: &AppWindow, mentett: Mentett, teruletek: &[TeruletPar]) -> EsemenyEredmeny {
    let kijelzok = hasznalhato_hozzaad(app.window().kijelzok(), teruletek);
    let (varo, hely, meret) = elso_alkalmazas(app.window(), mentett, app_min_meret(app), &kijelzok);
    // alkalmazott méret nélkül is rögzítjük a mostani méretet, hogy a késői
    // kijelzők adata a felhasználó új méretét észrevegye
    let meret = Some(meret.unwrap_or_else(|| app.window().meret()));
    (varo.is_none(), varo.is_some(), hely, meret)
}

pub(crate) fn visszaallit(app: &AppWindow, olvasas: Olvasas) -> Option<Rc<slint::Timer>> {
    let Olvasas(mentett_be, terulet_be) = olvasas;
    let mut mentett: Option<Mentett> = None;
    let mut mentett_vege = false;
    match mentett_be.recv_timeout(OLVASAS_HATARIDO) {
        Ok(ertek) => mentett = Some(ertek),
        Err(mpsc::RecvTimeoutError::Disconnected) => return None,
        Err(mpsc::RecvTimeoutError::Timeout) => {}
    }
    let mut teruletek: Option<Teruletek> = None;
    let mut terulet_kesz = false;
    match terulet_be.try_recv() {
        Ok(ertek) => (teruletek, terulet_kesz) = (Some(ertek), true),
        Err(mpsc::TryRecvError::Disconnected) => terulet_kesz = true,
        Err(mpsc::TryRecvError::Empty) => {}
    }
    let (mut alkalmazva, mut kijelzore_var, mut alkalmazott_hely, mut alkalmazott_meret) =
        (false, false, None, None);
    let mut kesoi_kesz = false;
    if let Some(ertek) = mentett {
        (
            alkalmazva,
            kijelzore_var,
            alkalmazott_hely,
            alkalmazott_meret,
        ) = elso_esemeny(app, ertek, teruletek.as_deref().unwrap_or(&[]));
        kesoi_kesz = teruletek.is_some();
        if alkalmazva && kesoi_kesz {
            return None;
        }
    }
    let gyenge = app.as_weak();
    let idozito = Rc::new(slint::Timer::default());
    let sajat = Rc::downgrade(&idozito);
    let mut varas_lepes = 0_u32;
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(10),
        move || {
            let leallit = || {
                if let Some(idozito) = sajat.upgrade() {
                    idozito.stop();
                }
            };
            let Some(app) = gyenge.upgrade() else {
                leallit();
                return;
            };
            if mentett.is_none() && !mentett_vege {
                match mentett_be.try_recv() {
                    Ok(ertek) => mentett = Some(ertek),
                    Err(mpsc::TryRecvError::Disconnected) => mentett_vege = true,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if !terulet_kesz {
                match terulet_be.try_recv() {
                    Ok(ertek) => (teruletek, terulet_kesz) = (Some(ertek), true),
                    Err(mpsc::TryRecvError::Disconnected) => terulet_kesz = true,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if app.window().is_fullscreen() {
                if let Some(idozito) = sajat.upgrade() {
                    idozito.set_interval(TELJES_KEPERNYOS_VARAS);
                }
                return;
            }
            let Some(ertek) = mentett else {
                if mentett_vege {
                    leallit();
                }
                return;
            };
            if !alkalmazva && !kijelzore_var {
                (
                    alkalmazva,
                    kijelzore_var,
                    alkalmazott_hely,
                    alkalmazott_meret,
                ) = elso_esemeny(&app, ertek, teruletek.as_deref().unwrap_or(&[]));
                kesoi_kesz = teruletek.is_some();
            } else if kijelzore_var {
                let kijelzok = hasznalhato_hozzaad(
                    app.window().kijelzok(),
                    teruletek.as_deref().unwrap_or(&[]),
                );
                if !kijelzok.is_empty() {
                    let atmeretezett = felhasznalo_atmeretezett(app.window(), alkalmazott_meret);
                    (alkalmazott_hely, alkalmazott_meret) = kijelzo_megerkezett(
                        app.window(),
                        ertek,
                        app_min_meret(&app),
                        &kijelzok,
                        alkalmazott_meret,
                    );
                    kesoi_kesz = teruletek.is_some() || atmeretezett;
                    alkalmazva = true;
                    kijelzore_var = false;
                } else {
                    varas_lepes += 1;
                    if varas_lepes == ASZTAL_VARAS_LEPES && ertek.maximalizalt {
                        if let Some(idozito) = sajat.upgrade() {
                            idozito.set_interval(TELJES_KEPERNYOS_VARAS);
                        }
                    }
                    if varas_lepes >= varasi_hatar(ertek) {
                        varakozas_vege(app.window(), ertek);
                        alkalmazva = true;
                        kijelzore_var = false;
                    }
                }
            }
            if alkalmazva && terulet_kesz && !kesoi_kesz {
                if let Some(teruletek) = teruletek.as_ref().filter(|t| !t.is_empty()) {
                    let kijelzok = hasznalhato_hozzaad(app.window().kijelzok(), teruletek);
                    kesoi_igazitas(
                        app.window(),
                        ertek,
                        app_min_meret(&app),
                        &kijelzok,
                        alkalmazott_hely,
                        alkalmazott_meret,
                    );
                }
                kesoi_kesz = true;
            }
            if alkalmazva && kesoi_kesz {
                leallit();
            }
        },
    );
    Some(idozito)
}

fn ismert_hely(ablak: &impl Ablakfelulet) -> Option<(i32, i32)> {
    if ablak.minimalizalt() {
        return None;
    }
    let (x, y) = ablak.fizikai_hely()?;
    (x > LEBONTOTT_HELY && y > LEBONTOTT_HELY).then_some((x, y))
}

fn mentendo(ablak: &impl Ablakfelulet) -> Vec<(&'static str, TaroltErtek)> {
    let maximalizalt = ablak.nagyra_nyitott();
    let jelzo = (KULCS_MAXIMALIZALT, TaroltErtek::Logikai(maximalizalt));
    if maximalizalt {
        return vec![jelzo];
    }
    let szam = |kulcs, ertek: i32| (kulcs, TaroltErtek::Szoveg(ertek.to_string()));
    let meret = Some(ablak.meret())
        .filter(|m| ertelmes_meret(*m))
        .map(|(sz, ma)| [szam(KULCS_SZELESSEG, sz), szam(KULCS_MAGASSAG, ma)]);
    let hely = ismert_hely(ablak).map(|(x, y)| [szam(KULCS_X, x), szam(KULCS_Y, y)]);
    std::iter::once(jelzo)
        .chain(meret.into_iter().flatten())
        .chain(hely.into_iter().flatten())
        .collect()
}

/// Beköti a bezárási kérést: elrejtés előtt sorba teszi a geometria mentését.
pub(crate) fn bekot_bezaras(
    app: &AppWindow,
    oldalsav_kezelo: &Rc<std::cell::RefCell<crate::felulet::oldalsav_felulet::OldalsavKezelo>>,
    szerkeszto_munkas: Option<crate::szerkeszto_munkas::SzerkesztoMunkas>,
) {
    let ok = oldalsav_kezelo.borrow();
    let (iro, geometria_mentve) = (ok.iro.clone(), Rc::clone(&ok.geometria_mentve));
    let (olvasatlan_varakozas, import_varakozas) = (
        ok.olvasatlan_torles_varakozas(),
        ok.import_varakozas.clone(),
    );
    drop(ok);
    let app_gyenge = app.as_weak();
    app.window().on_close_requested(move || {
        crate::felulet::importalas_felulet::bezarasi_keres(&app_gyenge, || {
            if let (Some(app), Some(iro)) = (app_gyenge.upgrade(), iro.as_deref()) {
                iro.ment(mentendo(app.window()));
                geometria_mentve.set(true);
            }
            crate::felulet::oldalsav_felulet::kilepesi_kor(
                iro.as_deref(),
                olvasatlan_varakozas.as_ref(),
                szerkeszto_munkas.as_ref(),
                import_varakozas.as_ref(),
                true,
            );
        })
    });
}

pub(crate) fn ment_kilepes_elott(
    ablak: &impl Ablakfelulet,
    iro: &BeallitasIro,
    mentve: &std::cell::Cell<bool>,
) {
    iro.ment(mentendo(ablak));
    mentve.set(true);
}

pub(crate) fn ment(ablak: &impl Ablakfelulet, iro: Option<&BeallitasIro>) {
    let Some(iro) = iro else {
        return;
    };
    iro.ment(mentendo(ablak));
    let _ = iro.varj_kilepeskor(KILEPESI_MENTES_HATARIDO);
}

#[cfg(test)]
#[path = "foablak_geometria_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "foablak_geometria_hatar_tesztek.rs"]
mod hatar_tesztek;
