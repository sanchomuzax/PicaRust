//! A rács nagyító kivágata (#1015): teljes képből 161x161, 1:1 célrajz háttérszálon.
use crate::elrendezes::{csoport_koz, foto_sora, koz_utana, sor_teteje_fejleccel, SorTipus};
use crate::felulet_generalt::RacsNagyitoAllapot;
use crate::racsmodell::Allapot;
use crate::AppWindow;
use image::RgbImage;
use pr_thumbs::belyegkep::dekodol_tajolva;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::time::Duration;
const KIVAGAT: u32 = 161;
struct Keres {
    huzas: u64,
    id: i32,
    ut: PathBuf,
    meret: u64,
    mtime_ns: i128,
    arany_x: f32,
    arany_y: f32,
}
/// A 161x161 célrajz közepe a kurzor alatti képpont, a lencse 65-ös közepe látszik.
/// A látható 65x65 kivágat a kép határain belülre szorul, ahogy a PicasaPy
/// `sourceClipRect` számítása: a sarokban sem marad átlátszó rész a lencsében.
fn kivagat(kep: &RgbImage, arany_x: f32, arany_y: f32) -> Vec<u8> {
    let (szel, mag) = (kep.width().max(1), kep.height().max(1));
    let kezdo = |arany: f32, meret: u32| -> i64 {
        let lathato = (arany.clamp(0.0, 1.0) * meret as f32).round() as i64 - 32;
        lathato.clamp(0, (meret as i64 - 65).max(0)) - 48
    };
    let (kezdo_x, kezdo_y) = (kezdo(arany_x, szel), kezdo(arany_y, mag));
    let mut rgba = Vec::with_capacity((KIVAGAT * KIVAGAT * 4) as usize);
    for dy in 0..KIVAGAT as i64 {
        for dx in 0..KIVAGAT as i64 {
            let (x, y) = (kezdo_x + dx, kezdo_y + dy);
            if (0..szel as i64).contains(&x) && (0..mag as i64).contains(&y) {
                let pont = kep.get_pixel(x as u32, y as u32).0;
                rgba.extend_from_slice(&[pont[0], pont[1], pont[2], 255]);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    rgba
}
struct Valasz {
    huzas: u64,
    id: i32,
    kep: Option<Vec<u8>>,
}
pub(crate) fn video_fajl(ut: &std::path::Path) -> bool {
    const VIDEOK: [&str; 24] = [
        "3g2", "3gp", "asf", "avi", "divx", "m2t", "m2ts", "m2v", "m4v", "mkv", "mmv", "mod",
        "mov", "mp4", "mpeg", "mpg", "mts", "ogg", "ogv", "tod", "tp", "ts", "ty", "wmv",
    ];
    ut.extension()
        .and_then(|k| k.to_str())
        .is_some_and(|k| VIDEOK.iter().any(|v| k.eq_ignore_ascii_case(v)))
}
fn szal(keresek: Receiver<Keres>, valaszok: Sender<Valasz>) {
    let mut tarolt: Option<(PathBuf, u64, i128, RgbImage)> = None;
    let mut hibas: HashSet<(PathBuf, u64, i128)> = HashSet::new();
    while let Ok(mut keres) = keresek.recv() {
        let mut leallitas = keres.id < 0;
        while let Ok(ujabb) = keresek.try_recv() {
            leallitas |= ujabb.id < 0;
            keres = ujabb;
        }
        if leallitas {
            tarolt = None;
            hibas.clear();
        }
        if keres.id < 0 {
            tarolt = None;
            hibas.clear();
            continue;
        }
        let kulcs = (keres.ut.clone(), keres.meret, keres.mtime_ns);
        if video_fajl(&keres.ut) || hibas.contains(&kulcs) {
            let _ = valaszok.send(Valasz {
                huzas: keres.huzas,
                id: keres.id,
                kep: None,
            });
            continue;
        }
        if tarolt.as_ref().is_none_or(|(ut, meret, mtime_ns, _)| {
            *ut != keres.ut || *meret != keres.meret || *mtime_ns != keres.mtime_ns
        }) {
            match dekodol_tajolva(&keres.ut, u16::MAX) {
                Ok(kep) => {
                    tarolt = Some((keres.ut.clone(), keres.meret, keres.mtime_ns, kep));
                }
                Err(_) => {
                    tarolt = None;
                    hibas.insert(kulcs);
                    let _ = valaszok.send(Valasz {
                        huzas: keres.huzas,
                        id: keres.id,
                        kep: None,
                    });
                    continue;
                }
            }
        }
        let Some((_, _, _, kep)) = &tarolt else {
            continue;
        };
        let kivagott = kivagat(kep, keres.arany_x, keres.arany_y);
        let _ = valaszok.send(Valasz {
            huzas: keres.huzas,
            id: keres.id,
            kep: Some(kivagott),
        });
    }
}
thread_local! {
    static IDOZITOK: RefCell<Vec<Rc<Timer>>> = const { RefCell::new(Vec::new()) };
}
fn csoport_hatar(allapot: &Allapot, foto: usize) -> Option<(f32, f32)> {
    let sor = foto_sora(&allapot.sorok, allapot.foto_helye(foto)?)?;
    let kepsor = |index: usize| matches!(allapot.sorok.get(index), Some(SorTipus::Kepek { .. }));
    let mut elso = sor;
    while elso > 0 && kepsor(elso - 1) {
        elso -= 1;
    }
    let mut utolso = sor;
    while kepsor(utolso + 1) {
        utolso += 1;
    }
    let magassag = allapot.sor_magassag();
    // keresés közben a kompakt fejléc és a térköz nélküli csoportlista érvényes
    let fejlec = allapot.fejlec_magassag();
    let teteje = sor_teteje_fejleccel(&allapot.sorok, elso, magassag, fejlec);
    let mut alja = sor_teteje_fejleccel(&allapot.sorok, utolso + 1, magassag, fejlec);
    if koz_utana(&allapot.sorok, utolso) {
        alja -= csoport_koz(fejlec);
    }
    Some((teteje, alja))
}
fn valasz_ervenyes(huzas: u64, valasz: &Valasz, lathato: bool, mutatott: i32) -> bool {
    valasz.huzas == huzas && lathato && mutatott == valasz.id
}
pub(super) fn bekot(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) {
    let (ki, be): (Sender<Keres>, Receiver<Keres>) = channel();
    let (valasz_ki, valasz_be): (Sender<Valasz>, Receiver<Valasz>) = channel();
    std::thread::spawn(move || szal(be, valasz_ki));
    let gyenge = app.as_weak();
    let idozito = Rc::new(Timer::default());
    let idozito_gyenge: Weak<Timer> = Rc::downgrade(&idozito);
    let valasz_be = Rc::new(RefCell::new(valasz_be));
    // az időzítő húzás közben fut, elengedéskor leáll
    let huzas = Rc::new(Cell::new(0_u64));
    let fut = Rc::new(Cell::new(false));
    let fut_utem = Rc::clone(&fut);
    let huzas_utem = Rc::clone(&huzas);
    let valasz_utem = Rc::clone(&valasz_be);
    let utem: Rc<dyn Fn()> = Rc::new(move || loop {
        match valasz_utem.borrow().try_recv() {
            Ok(valasz) => {
                let Some(app) = gyenge.upgrade() else { return };
                let allapot = app.global::<RacsNagyitoAllapot>();
                match valasz.kep {
                    Some(kivagott)
                        if valasz_ervenyes(
                            huzas_utem.get(),
                            &valasz,
                            allapot.get_lathato(),
                            allapot.get_mutatott_id(),
                        ) =>
                    {
                        allapot.set_kep_id(valasz.id);
                        let puffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                            &kivagott, KIVAGAT, KIVAGAT,
                        );
                        allapot.set_kep(Image::from_rgba8(puffer));
                    }
                    Some(_) => {}
                    None if valasz_ervenyes(
                        huzas_utem.get(),
                        &valasz,
                        allapot.get_lathato(),
                        allapot.get_mutatott_id(),
                    ) =>
                    {
                        allapot.set_kep_id(-1);
                    }
                    None => {}
                }
            }
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                fut_utem.set(false);
                if let Some(idozito) = idozito_gyenge.upgrade() {
                    idozito.stop();
                }
                return;
            }
        }
    });
    let indit = {
        let (idozito, utem, fut) = (Rc::clone(&idozito), Rc::clone(&utem), Rc::clone(&fut));
        move || {
            if !fut.get() {
                fut.set(true);
                let utem = Rc::clone(&utem);
                idozito.start(TimerMode::Repeated, Duration::from_millis(20), move || {
                    utem()
                });
            }
        }
    };
    IDOZITOK.with(|idozitok| idozitok.borrow_mut().push(Rc::clone(&idozito)));
    let allapot = Rc::clone(allapot);
    let leallito_ki = ki.clone();
    let leallito_idozito = Rc::clone(&idozito);
    let leallito_huzas = Rc::clone(&huzas);
    let leallito_valasz = Rc::clone(&valasz_be);
    let leallito_fut = Rc::clone(&fut);
    app.global::<RacsNagyitoAllapot>().on_leallitva(move || {
        leallito_fut.set(false);
        leallito_idozito.stop();
        leallito_huzas.set(leallito_huzas.get() + 1);
        while leallito_valasz.borrow().try_recv().is_ok() {}
        let _ = leallito_ki.send(Keres {
            huzas: leallito_huzas.get(),
            id: -1,
            ut: PathBuf::new(),
            meret: 0,
            mtime_ns: 0,
            arany_x: 0.0,
            arany_y: 0.0,
        });
    });
    let gyenge = app.as_weak();
    app.global::<RacsNagyitoAllapot>()
        .on_kivagat_kerve(move |id, arany_x, arany_y| {
            let foto = usize::try_from(id).ok().and_then(|id| {
                allapot.try_borrow().ok().and_then(|a| {
                    if let (Some(app), Some((teteje, alja))) =
                        (gyenge.upgrade(), csoport_hatar(&a, id))
                    {
                        let nagyito = app.global::<RacsNagyitoAllapot>();
                        nagyito.set_csoport_teteje(teteje);
                        nagyito.set_csoport_alja(alja);
                    }
                    a.fotok
                        .get(id)
                        .map(|foto| (foto.ut.clone(), foto.meret, foto.mtime_ns))
                })
            });
            if let Some((ut, meret, mtime_ns)) = foto {
                indit();
                let _ = ki.send(Keres {
                    huzas: huzas.get(),
                    id,
                    ut,
                    meret,
                    mtime_ns,
                    arany_x,
                    arany_y,
                });
            }
        });
}
#[cfg(test)]
mod tesztek {
    use super::{kivagat, valasz_ervenyes, video_fajl, Valasz};
    use image::{Rgb, RgbImage};
    fn pont(kep: &[u8], x: usize, y: usize) -> [u8; 4] {
        let hely = (y * 161 + x) * 4;
        [kep[hely], kep[hely + 1], kep[hely + 2], kep[hely + 3]]
    }
    #[test]
    fn a_kivagat_a_kurzorra_kozepez_es_egy_az_egy() -> Result<(), String> {
        let kep = RgbImage::from_fn(300, 200, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 7]));
        let kivagott = kivagat(&kep, 0.5, 0.5);
        if kivagott.len() != 161 * 161 * 4
            || pont(&kivagott, 80, 80) != [150, 100, 7, 255]
            || pont(&kivagott, 81, 80)[0] != 151
            || pont(&kivagott, 0, 0) != [70, 20, 7, 255]
            || pont(&kivagott, 160, 160) != [230, 180, 7, 255]
        {
            return Err("a célrajz nem 161-es, a kurzor képpontja nincs a közepén".to_string());
        }
        // a korábbi húzás késve érkező válasza nem jelenhet meg újra
        let regi = Valasz {
            huzas: 1,
            id: 5,
            kep: Some(Vec::new()),
        };
        if valasz_ervenyes(2, &regi, true, 5)
            || !valasz_ervenyes(1, &regi, true, 5)
            || valasz_ervenyes(1, &regi, false, 5)
            || valasz_ervenyes(1, &regi, true, 6)
        {
            return Err("a régi húzás válasza átjutott az őrfeltételen".to_string());
        }
        if !video_fajl(std::path::Path::new("a.mp4"))
            || !video_fajl(std::path::Path::new("a.MOV"))
            || video_fajl(std::path::Path::new("a.jpg"))
        {
            return Err("a videó kiterjesztés felismerése rossz".to_string());
        }
        Ok(())
    }
    #[test]
    fn a_kivagat_a_sarokban_is_teljes() -> Result<(), String> {
        let kep = RgbImage::from_fn(300, 200, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 0]));
        // a látható 65x65 rész a célrajz közepén áll, átlátszó képpont nélkül
        let tele =
            |kivagott: &[u8]| (48..113).all(|y| (48..113).all(|x| pont(kivagott, x, y)[3] == 255));
        let sarok = kivagat(&kep, 0.0, 0.0);
        if !tele(&sarok)
            || pont(&sarok, 48, 48) != [0, 0, 0, 255]
            || pont(&sarok, 80, 80) != [32, 32, 0, 255]
            || pont(&sarok, 112, 112) != [64, 64, 0, 255]
        {
            return Err("a sarokban a kivágat nem szorul a kép határain belülre".to_string());
        }
        let tulso = kivagat(&kep, 1.0, 1.0);
        if !tele(&tulso)
            || pont(&tulso, 48, 48) != [235, 135, 0, 255]
            || pont(&tulso, 80, 80) != [11, 167, 0, 255]
            || pont(&tulso, 112, 112) != [43, 199, 0, 255]
        {
            return Err("a túlsó sarokban a kivágat nem szorul a kép határain belülre".to_string());
        }
        let kis = RgbImage::from_fn(50, 40, |x, y| Rgb([x as u8, y as u8, 7]));
        let kis_kivagat = kivagat(&kis, 0.5, 0.5);
        if pont(&kis_kivagat, 48, 48) != [0, 0, 7, 255]
            || pont(&kis_kivagat, 80, 80) != [32, 32, 7, 255]
            || pont(&kis_kivagat, 97, 87) != [49, 39, 7, 255]
            || pont(&kis_kivagat, 98, 48)[3] != 0
            || pont(&kis_kivagat, 48, 88)[3] != 0
        {
            return Err("a kis kép nem natív képpontokkal áll a négyzetben".to_string());
        }
        Ok(())
    }
}
