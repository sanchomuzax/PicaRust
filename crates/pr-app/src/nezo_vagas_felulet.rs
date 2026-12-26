//! A Vágás és Kiegyenesítés eszköz Slint-bekötése a képnézőben (#552).

use crate::beallitas_tar::BeallitasIro;
use crate::felulet_generalt::KetkepAllapot;
use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::szerkeszto::{Elonezet, Szerkeszto};
use crate::szerkeszto_munkas::{JavaslatKeres, SzerkesztoMunkas};
use crate::szerkeszto_vagas::VagasKeret;
use crate::vagas_arany::kivalasztott_arany;
use crate::{
    AppWindow, RetouchAllapot, VagasAllapot, VagasJavaslat, VorosszemAllapot, VorosszemRegio,
};
use slint::{ComponentHandle, Model, VecModel};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::Sender;

#[path = "szerkeszto_szoveg_felulet.rs"]
pub(super) mod szoveg;

/// A panelen kiválasztott képarány a PicasaPy `currentAspect` képlete szerint; 0 a Kézi.
pub(super) fn aktualis_arany(app: &AppWindow, szerkeszto: &Szerkeszto) -> f64 {
    let vagas = app.global::<VagasAllapot>();
    let egyeni = super::vagas_arany_felulet::lista();
    let index = usize::try_from(vagas.get_arany_index()).unwrap_or(0);
    kivalasztott_arany(
        index,
        vagas.get_arany_forgatva(),
        szerkeszto.forras_meret(),
        &egyeni,
    )
}

/// Frissíti a Vágás panel kijelölését és a javaslatait az aktuális képhez: nyitott Vágás eszköznél
/// a kiválasztott képaránnyal új háttérkérést indít, különben törli a javaslatokat.
pub(super) fn vagas_allapot_szinkron(
    app: &AppWindow,
    szerkeszto: &mut Szerkeszto,
    munkas: Option<&SzerkesztoMunkas>,
) {
    let vagas = app.global::<VagasAllapot>();
    vagas.set_lista_nyitva(false);
    vagas.set_tilt_ertek(0.0);
    if let Some(keret) = szerkeszto.hatalyos_keret() {
        vagas.set_sel_bal(keret.bal as f32);
        vagas.set_sel_felso(keret.felso as f32);
        vagas.set_sel_szel(keret.szelesseg() as f32);
        vagas.set_sel_mag(keret.magassag() as f32);
        vagas.set_sel_van(true);
    } else {
        vagas.invoke_torol_kijelolest();
    }
    if szerkeszto.aktiv_eszkoz() == "crop" {
        let arany = aktualis_arany(app, szerkeszto);
        javaslatot_kerni(app, szerkeszto, munkas, arany);
    } else {
        szerkeszto.javaslat_kerese();
        vagas.set_javaslatok(Rc::new(VecModel::default()).into());
    }
    // Lapozás után a nyitva maradt Vörösszem az új képen indul újra,
    // ahogy a PicasaPy enterRedeyeTool hívása képváltáskor: a mentett
    // kézi régiók a pufferbe kerülnek, az automatikus keresés lefut,
    // ini nem íródik. Más hívóknál az eszköz nem Vörösszem, így ez
    // csak a képbetöltés utáni szinkronban fut le.
    if szerkeszto.aktiv_eszkoz() == "redeye" {
        let keres = szerkeszto.vorosszem_nyitas();
        let lanc = szerkeszto.lanc().to_owned();
        match (munkas, szerkeszto.kep_id(), szerkeszto.elonezet()) {
            (Some(munkas), Some(id), Some(eredeti)) => {
                vorosszem_keres_inditasa(app, szerkeszto, munkas, id, eredeti, keres, lanc);
            }
            _ => vorosszem_szinkron(app, szerkeszto),
        }
    }
}

/// A PicasaPy-hoz hasonlóan a régi javaslatok eltűnnek, és az új a háttérből érkezik: a nyers
/// forrásképből, a kért képaránnyal (`arany <= 0`: a kép saját aránya).
pub(super) fn javaslatot_kerni(
    app: &AppWindow,
    szerkeszto: &mut Szerkeszto,
    munkas: Option<&SzerkesztoMunkas>,
    arany: f64,
) {
    let sorszam = szerkeszto.javaslat_kerese();
    app.global::<VagasAllapot>()
        .set_javaslatok(Rc::new(VecModel::default()).into());
    let (Some(munkas), Some(id), Some(foto), Some(elonezet)) = (
        munkas,
        szerkeszto.kep_id(),
        szerkeszto.foto_ut().map(Path::to_path_buf),
        szerkeszto.elonezet(),
    ) else {
        return;
    };
    munkas.javaslatok(JavaslatKeres {
        id,
        foto,
        sorszam,
        kep: elonezet.kep,
        arany,
    });
}

/// A háttérből érkezett javaslatok átvétele; az elavult (másik kép, másik kérés, zárt eszköz)
/// válasz eldobódik.
pub(super) fn javaslatok_erkeztek(
    app: &AppWindow,
    szerkeszto: &RefCell<Szerkeszto>,
    id: usize,
    foto: &Path,
    sorszam: u64,
    javaslatok: &[VagasKeret],
) {
    if !szerkeszto.borrow().javaslat_ervenyes(id, foto, sorszam) {
        return;
    }
    let lista: Vec<VagasJavaslat> = javaslatok
        .iter()
        .map(|k| VagasJavaslat {
            bal: k.bal as f32,
            felso: k.felso as f32,
            szelesseg: k.szelesseg() as f32,
            magassag: k.magassag() as f32,
        })
        .collect();
    app.global::<VagasAllapot>()
        .set_javaslatok(Rc::new(VecModel::from(lista)).into());
}

/// Az automatikus vörösszem-keresés eredménye: új lánc esetén újrarajzolja a képet.
pub(super) fn vorosszem_auto_kesz(
    app: &AppWindow,
    szerkeszto: &mut Szerkeszto,
    munkas: Option<&SzerkesztoMunkas>,
    sorszam: u64,
    eredmeny: crate::szerkeszto_munkas::VorosszemAutoEredmeny,
) {
    let Some(lanc) = szerkeszto.vorosszem_auto_eredmeny(sorszam, eredmeny) else {
        return;
    };
    if let (Some(munkas), Some(id), Some(elonezet)) =
        (munkas, szerkeszto.kep_id(), szerkeszto.elonezet())
    {
        let verzio = szerkeszto.verzio();
        let crop = szerkeszto.crop().map(str::to_owned);
        app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
        vorosszem_szinkron(app, szerkeszto);
        munkas.render(id, verzio, elonezet, lanc, crop);
    }
}

/// Szerkeszthető forrás nélküli képen (videó, olvashatatlan fájl) bezárja a nyitott eszközt.
pub(super) fn forras_nelkuli_megse(app: &AppWindow, szerkeszto: &mut Szerkeszto) {
    szerkeszto.eszkoz_bezarasa_forras_nelkul();
    app.global::<VagasAllapot>().set_tilt_ertek(0.0);
    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
    vorosszem_szinkron(app, szerkeszto);
}

/// A Vörösszem puffer állapotát a Slint globális objektumba másolja: a panel
/// és a kijelölő réteg ebből rajzol.
pub(in crate::felulet) fn vorosszem_szinkron(app: &AppWindow, szerkeszto: &Szerkeszto) {
    let puffer = szerkeszto.vorosszem_puffer();
    let globalis = app.global::<VorosszemAllapot>();
    let regiok: Vec<VorosszemRegio> = puffer
        .keretek()
        .iter()
        .map(|regio| VorosszemRegio {
            x: regio.bal as f32,
            y: regio.felso as f32,
            szel: regio.szelesseg() as f32,
            mag: regio.magassag() as f32,
        })
        .collect();
    globalis.set_regiok(Rc::new(VecModel::from(regiok)).into());
    globalis.set_talalt(puffer.talalt());
    globalis.set_auto_elerheto(puffer.auto_ujra());
    globalis.set_alaphelyzet_elerheto(puffer.alaphelyzet_elerheto());
    globalis.set_alaphelyzet_uzenet(puffer.alaphelyzet_uzenet());
    globalis.set_keretek_rejtve(puffer.keretek_rejtve());
    globalis.set_figyelmeztetes(puffer.figyelmeztetes());
}

/// A Vörösszem előnézet renderelése a puffer láncával, mentés nélkül.
fn vorosszem_elonezet(
    app: &AppWindow,
    szerkeszto: &Szerkeszto,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Elonezet,
    lanc: String,
) {
    let verzio = szerkeszto.verzio();
    let crop = szerkeszto.crop().map(str::to_owned);
    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
    vorosszem_szinkron(app, szerkeszto);
    munkas.render(id, verzio, eredeti, lanc, crop);
}

/// Az automatikus vörösszem-keresés indítása a háttérszálon; az előnézet
/// addig a megadott lánccal renderelődik, a kép nem változik előre.
fn vorosszem_keres_inditasa(
    app: &AppWindow,
    szerkeszto: &Szerkeszto,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Elonezet,
    keres: crate::szerkeszto_munkas::VorosszemKeres,
    elonezet_lanc: String,
) {
    if let Some(foto) = szerkeszto.foto_ut().map(Path::to_path_buf) {
        munkas.vorosszem(id, foto, keres, eredeti.clone());
    }
    vorosszem_elonezet(app, szerkeszto, munkas, id, eredeti, elonezet_lanc);
}

thread_local! {
    /// A „Ne kérdezzen újból" jelölő futás alatti állása (#955).
    static KETKEP_NEM_KERDEZ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Kezeli a Vágás, Kiegyenesítés és Vörösszem panel/eszközsáv eseményeit.
/// `None` = nem ez a modul kezeli.

/// Nyitott és módosult modális eszköz-e a mostani (#955, PicasaPy
/// _nyitottEszkozModosult): Vágás kijelöléssel, Retusálás folttal vagy
/// függő céllal, Szöveg függő elhelyezéssel, Vörösszem régióval.
fn nyitott_eszkoz_modosult(app: &AppWindow, szerkeszto: &Szerkeszto) -> bool {
    match szerkeszto.aktiv_eszkoz() {
        "crop" => app.global::<VagasAllapot>().get_sel_van(),
        "retouch" => szerkeszto.retouch_alkalmazhato(),
        "text" => app.global::<crate::SzovegAllapot>().get_van_hely(),
        "redeye" => app.global::<VorosszemAllapot>().get_regiok().row_count() > 0,
        _ => false,
    }
}

pub(super) fn esemeny_kezelese(
    app: &AppWindow,
    a: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    eredeti: Elonezet,
    esemeny: (&str, f32),
) -> Option<bool> {
    let (muvelet, ertek) = esemeny;
    match muvelet {
        "crop-enter" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("crop");
            let vagatlan = sz.vagatlan_lanc();
            let verzio = sz.render_verzio_novelese();
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vagas_allapot_szinkron(app, &mut sz, Some(munkas));
            munkas.render(id, verzio, eredeti, vagatlan, None);
            Some(false)
        }
        "crop-cancel" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let lanc = sz.lanc().to_owned();
            let crop = sz.crop().map(str::to_owned);
            let verzio = sz.render_verzio_novelese();
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vagas_allapot_szinkron(app, &mut sz, Some(munkas));
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        "crop-reset" => {
            let mut sz = szerkeszto.borrow_mut();
            let mentes = sz.vagas_alaphelyzet();
            let vagatlan = sz.vagatlan_lanc();
            let verzio = if mentes {
                sz.verzio()
            } else {
                sz.render_verzio_novelese()
            };
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vagas_allapot_szinkron(app, &mut sz, Some(munkas));
            munkas.render(id, verzio, eredeti, vagatlan, None);
            if mentes {
                let lanc = sz.lanc().to_owned();
                let crop = sz.crop().map(str::to_owned);
                drop(sz);
                let foto = a.borrow().fotok.get(id).cloned();
                if let Some(foto) = foto {
                    let sorszam = a.borrow_mut().szerkesztes_mentese_kerve(
                        &foto.ut,
                        lanc.clone(),
                        crop.clone(),
                    );
                    munkas.mentes(id, &foto, sorszam, lanc, crop);
                }
            }
            Some(false)
        }
        "crop-empty" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let mentes = sz.vagas_ures_alkalmazasa();
            vagas_allapot_szinkron(app, &mut sz, Some(munkas));
            if !mentes {
                let lanc = sz.lanc().to_owned();
                let crop = sz.crop().map(str::to_owned);
                let verzio = sz.render_verzio_novelese();
                app.set_szerkeszto_allapot(sz.feluleti_allapot());
                munkas.render(id, verzio, eredeti, lanc, crop);
            }
            Some(mentes)
        }
        "tilt-enter" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("tilt");
            app.global::<VagasAllapot>().set_tilt_ertek(0.0);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            Some(false)
        }
        "tilt-preview" => {
            let mut sz = szerkeszto.borrow_mut();
            let lanc = sz.tilt_elonezet(f64::from(ertek));
            let verzio = sz.render_verzio_novelese();
            let crop = sz.crop().map(str::to_owned);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        "tilt-apply" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let mentes = sz.tilt_veglegesitese(f64::from(ertek));
            if !mentes {
                let lanc = sz.lanc().to_owned();
                let crop = sz.crop().map(str::to_owned);
                let verzio = sz.render_verzio_novelese();
                app.set_szerkeszto_allapot(sz.feluleti_allapot());
                munkas.render(id, verzio, eredeti, lanc, crop);
            }
            Some(mentes)
        }
        "retouch" => {
            // A piszkozat a mentett foltokkal indul; az előnézet azt mutatja.
            let mut sz = szerkeszto.borrow_mut();
            let lanc = sz.retouch_megnyitasa();
            // az ecsetkör nagyítása már megnyitáskor a vágott képhez álljon
            let ablak = app.window().size().to_logical(app.window().scale_factor());
            let forgatas = app.get_nezo_forgatas();
            sz.retouch_ablak_merete(f64::from(ablak.width), f64::from(ablak.height), forgatas);
            let verzio = sz.render_verzio_novelese();
            let crop = sz.crop().map(str::to_owned);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        "retouch-brush" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.retouch_csuszka_allitasa(f64::from(ertek));
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            Some(false)
        }
        "retouch-undo-patch"
        | "retouch-redo-patch"
        | "retouch-reset"
        | "retouch-cancel"
        | "retouch-panel-click" => {
            let mut sz = szerkeszto.borrow_mut();
            let elonezet = match muvelet {
                "retouch-undo-patch" => sz.retouch_folt_visszavonasa(),
                "retouch-redo-patch" => sz.retouch_folt_ujra(),
                "retouch-reset" => sz.retouch_alaphelyzet(),
                "retouch-cancel" => sz.retouch_megse(),
                // a panel semleges kattintása csak a függő kijelölést dobja el
                _ => {
                    if sz.retouch_fuggo_cel().is_some() {
                        sz.retouch_megse()
                    } else {
                        None
                    }
                }
            };
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            if let Some(lanc) = elonezet {
                let verzio = sz.verzio();
                let crop = sz.crop().map(str::to_owned);
                munkas.render(id, verzio, eredeti, lanc, crop);
            }
            Some(false)
        }
        "retouch-apply" => {
            let mut sz = szerkeszto.borrow_mut();
            let mentes = sz.retouch_alkalmazasa();
            if !mentes {
                app.set_szerkeszto_allapot(sz.feluleti_allapot());
            }
            Some(mentes)
        }
        "tilt-cancel" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            let lanc = sz.lanc().to_owned();
            let crop = sz.crop().map(str::to_owned);
            let verzio = sz.render_verzio_novelese();
            app.global::<VagasAllapot>().set_tilt_ertek(0.0);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            munkas.render(id, verzio, eredeti, lanc, crop);
            Some(false)
        }
        "redeye-enter" => {
            let mut sz = szerkeszto.borrow_mut();
            if sz.van_kiegyenesites() {
                sz.vorosszem_figyelmeztetes(true);
                app.set_szerkeszto_allapot(sz.feluleti_allapot());
                vorosszem_szinkron(app, &sz);
                return Some(false);
            }
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("redeye");
            let keres = sz.vorosszem_nyitas();
            let lanc = sz.lanc().to_owned();
            vorosszem_keres_inditasa(app, &sz, munkas, id, eredeti, keres, lanc);
            Some(false)
        }
        "redeye-info-ok" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.vorosszem_figyelmeztetes(false);
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("redeye");
            let keres = sz.vorosszem_nyitas();
            let lanc = sz.lanc().to_owned();
            vorosszem_keres_inditasa(app, &sz, munkas, id, eredeti, keres, lanc);
            Some(false)
        }
        "redeye-info-cancel" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.vorosszem_figyelmeztetes(false);
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vorosszem_szinkron(app, &sz);
            Some(false)
        }
        "redeye-auto" => {
            let mut sz = szerkeszto.borrow_mut();
            let keres = sz.vorosszem_auto();
            if let Some(foto) = sz.foto_ut().map(Path::to_path_buf) {
                munkas.vorosszem(id, foto, keres, eredeti);
            }
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vorosszem_szinkron(app, &sz);
            Some(false)
        }
        "redeye-reset" => {
            let mut sz = szerkeszto.borrow_mut();
            if let Some(lanc) = sz.vorosszem_alaphelyzet() {
                vorosszem_elonezet(app, &sz, munkas, id, eredeti, lanc);
            }
            Some(false)
        }
        "redeye-preview" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.vorosszem_keretek_kapcsolasa();
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vorosszem_szinkron(app, &sz);
            Some(false)
        }
        "redeye-apply" => {
            let mut sz = szerkeszto.borrow_mut();
            let mentes = sz.vorosszem_alkalmazasa();
            if mentes {
                sz.set_aktiv_eszkoz("");
            }
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            vorosszem_szinkron(app, &sz);
            Some(mentes)
        }
        "redeye-cancel" => {
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            sz.vorosszem_megse();
            let lanc = sz.lanc().to_owned();
            vorosszem_elonezet(app, &sz, munkas, id, eredeti, lanc);
            Some(false)
        }
        "ketkep" => {
            // Kétképes nézetbe lépés kapuja (#955): módosult nyitott
            // eszköznél kérdés, különben az eszköz csendben lezárul
            // elvetéssel, ahogy a PicasaPy _eszkozZarasKapu.
            let modosult = {
                let sz = szerkeszto.borrow();
                nyitott_eszkoz_modosult(app, &sz)
            };
            if !modosult {
                return esemeny_kezelese(
                    app,
                    a,
                    szerkeszto,
                    munkas,
                    id,
                    eredeti,
                    ("ketkep-elvet", 0.0),
                );
            }
            if KETKEP_NEM_KERDEZ.with(|jelolo| jelolo.get()) {
                return esemeny_kezelese(
                    app,
                    a,
                    szerkeszto,
                    munkas,
                    id,
                    eredeti,
                    ("ketkep-alkalmaz", 0.0),
                );
            }
            let kerdes = app.global::<KetkepAllapot>();
            kerdes.set_ne_kerdezzen(false);
            kerdes.set_nyitva(true);
            Some(false)
        }
        "ketkep-alkalmaz" | "ketkep-elvet" => {
            app.global::<KetkepAllapot>().set_nyitva(false);
            let alkalmaz = muvelet == "ketkep-alkalmaz";
            let eszkoz = szerkeszto.borrow().aktiv_eszkoz().to_owned();
            let folytatas = match (eszkoz.as_str(), alkalmaz) {
                ("crop", true) => {
                    let vagas = app.global::<VagasAllapot>();
                    if vagas.get_sel_van() {
                        vagas.invoke_elfogad(
                            vagas.get_sel_bal(),
                            vagas.get_sel_felso(),
                            vagas.get_sel_bal() + vagas.get_sel_szel(),
                            vagas.get_sel_felso() + vagas.get_sel_mag(),
                            false,
                        );
                    } else {
                        szerkeszto.borrow_mut().set_aktiv_eszkoz("");
                    }
                    return Some(false);
                }
                ("crop", false) => "crop-cancel",
                ("retouch", true) => "retouch-apply",
                ("retouch", false) => "retouch-cancel",
                ("text", true) => "text-apply",
                ("text", false) => "text-cancel",
                ("redeye", true) => "redeye-apply",
                ("redeye", false) => "redeye-cancel",
                _ => return Some(false),
            };
            esemeny_kezelese(app, a, szerkeszto, munkas, id, eredeti, (folytatas, 0.0))
        }
        _ if muvelet == "text" || muvelet.starts_with("text-") => {
            szoveg::esemeny(app, a, szerkeszto, munkas, id, muvelet, ertek)
        }
        _ => None,
    }
}

/// Beköti a Vágás panel és az Enter sorozat-vágás visszahívásait.
pub(super) fn bekot_vagas_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    ki: &Sender<Eredmeny>,
    prioritas: &super::StatusPrioritas,
    szerkeszto: &Rc<RefCell<Szerkeszto>>,
    szerkeszto_munkas: Option<SzerkesztoMunkas>,
    iro: Option<Rc<BeallitasIro>>,
) {
    szoveg::bekot(app, iro.clone());
    {
        let gyenge = app.as_weak();
        let iro_ketkep = iro.clone();
        app.global::<KetkepAllapot>()
            .on_valasz(move |alkalmaz, ne_kerdezzen| {
                if ne_kerdezzen {
                    KETKEP_NEM_KERDEZ.with(|jelolo| jelolo.set(true));
                    if let Some(iro) = iro_ketkep.as_deref() {
                        iro.ment(vec![(
                            "confirm/DoNotAskOnEndEditModality/remember",
                            crate::mappalista_nezet::TaroltErtek::Logikai(true),
                        )]);
                    }
                }
                if let Some(app) = gyenge.upgrade() {
                    app.invoke_szerkeszto_esemeny(
                        if alkalmaz {
                            "ketkep-alkalmaz"
                        } else {
                            "ketkep-elvet"
                        }
                        .into(),
                        0.0,
                    );
                }
            });
    }
    // A Retusálás képre kattintása és egérmozgatása (#596): első kattintás
    // a cél, mozgatás a csereterület élő előnézete, második kattintás a forrás.
    for mozgatas in [false, true] {
        let (gyenge, a, sz, munkas) = (
            app.as_weak(),
            Rc::clone(allapot),
            Rc::clone(szerkeszto),
            szerkeszto_munkas.clone(),
        );
        let kezelo = move |nx: f32, ny: f32| {
            let Some(app) = gyenge.upgrade() else { return };
            let Some(munkas) = munkas.as_ref() else {
                return;
            };
            let Some(id) = a.borrow().nezett else { return };
            let Some(foto) = a.borrow().fotok.get(id).cloned() else {
                return;
            };
            let mut szerkeszto = sz.borrow_mut();
            if szerkeszto.kep_id() != Some(id) || szerkeszto.foto_ut() != Some(foto.ut.as_path()) {
                return;
            }
            let Some(eredeti) = szerkeszto.elonezet() else {
                return;
            };
            // A legkisebb ecset képernyő képpontban értendő (#615).
            let ablak = app.window().size().to_logical(app.window().scale_factor());
            let forgatas = app.get_nezo_forgatas();
            szerkeszto.retouch_ablak_merete(
                f64::from(ablak.width),
                f64::from(ablak.height),
                forgatas,
            );
            let elonezet = if mozgatas {
                szerkeszto.retouch_elonezet_mozgatas(f64::from(nx), f64::from(ny))
            } else {
                szerkeszto.retouch_kattintas(f64::from(nx), f64::from(ny))
            };
            app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
            if let Some(lanc) = elonezet {
                let verzio = szerkeszto.verzio();
                let crop = szerkeszto.crop().map(str::to_owned);
                munkas.render(id, verzio, eredeti, lanc, crop);
            }
        };
        if mozgatas {
            app.global::<RetouchAllapot>().on_mozgatas(kezelo);
        } else {
            app.global::<RetouchAllapot>().on_kattintas(kezelo);
        }
    }
    let vagas = app.global::<VagasAllapot>();
    let iro_arany = iro.clone();
    super::vagas_arany_felulet::bekot(app, szerkeszto, szerkeszto_munkas.clone(), iro);
    let munkas_arany = szerkeszto_munkas.clone();
    let (gyenge, a, sz, munkas, ki_klon, pr_klon) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
        ki.clone(),
        Rc::clone(prioritas),
    );
    vagas.on_elfogad(move |bal, felso, jobb, also, leptet| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some(munkas) = munkas.as_ref() else {
            return;
        };
        let Some(id) = a.borrow().nezett else { return };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };
        let keret = VagasKeret {
            bal: f64::from(bal).clamp(0.0, 1.0),
            felso: f64::from(felso).clamp(0.0, 1.0),
            jobb: f64::from(jobb).clamp(0.0, 1.0),
            also: f64::from(also).clamp(0.0, 1.0),
        };
        let (eredeti, forras_meret, lanc, verzio, crop, mentes) = {
            let mut szerk = sz.borrow_mut();
            if szerk.kep_id() != Some(id) || szerk.foto_ut() != Some(foto.ut.as_path()) {
                return;
            }
            let Some(eredeti) = szerk.elonezet() else {
                return;
            };
            let forras_meret = szerk.forras_meret();
            let mentes = szerk.vagas_alkalmazasa(keret, forras_meret);
            let verzio = if mentes {
                szerk.verzio()
            } else {
                szerk.render_verzio_novelese()
            };
            if !leptet {
                szerk.set_aktiv_eszkoz("");
            }
            (
                eredeti,
                forras_meret,
                szerk.lanc().to_owned(),
                verzio,
                szerk.crop().map(str::to_owned),
                mentes,
            )
        };
        let _ = forras_meret;
        if mentes {
            let sorszam =
                a.borrow_mut()
                    .szerkesztes_mentese_kerve(&foto.ut, lanc.clone(), crop.clone());
            munkas.mentes(id, &foto, sorszam, lanc.clone(), crop.clone());
        }
        if leptet {
            let kov = a.borrow().nezo_szomszed(1);
            if let Some(kov) = kov {
                app.global::<VagasAllapot>().invoke_torol_kijelolest();
                super::megnyitas_frissitessel(&app, &a, kov, &ki_klon, &pr_klon, &sz);
                return;
            }
        }
        app.set_szerkeszto_allapot(sz.borrow().feluleti_allapot());
        vagas_allapot_szinkron(&app, &mut sz.borrow_mut(), Some(munkas));
        if leptet {
            // a Vágás nyitva marad: a következő kijelölés a teljes képhez mér, ezért az látszik
            app.global::<VagasAllapot>().invoke_torol_kijelolest();
            let vagatlan = sz.borrow().vagatlan_lanc();
            munkas.render(id, verzio, eredeti, vagatlan, None);
            return;
        }
        munkas.render(id, verzio, eredeti, lanc, crop);
    });

    // A Vörösszem kijelölő réteg húzása és keretkattintása.
    let vorosszem = app.global::<VorosszemAllapot>();
    let (gyenge, a, sz, munkas) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    vorosszem.on_huzas_vege(move |x, y, szel, mag| {
        let (Some(app), Some(munkas), Some(id)) =
            (gyenge.upgrade(), munkas.as_ref(), a.borrow().nezett)
        else {
            return;
        };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };
        let mut szerk = sz.borrow_mut();
        if szerk.kep_id() != Some(id) || szerk.foto_ut() != Some(foto.ut.as_path()) {
            return;
        }
        let Some(eredeti) = szerk.elonezet() else {
            return;
        };
        if let Some(lanc) = szerk.vorosszem_regio_hozzaadasa(
            f64::from(x),
            f64::from(y),
            f64::from(szel),
            f64::from(mag),
        ) {
            vorosszem_elonezet(&app, &szerk, munkas, id, eredeti, lanc);
        }
    });
    let (gyenge, a, sz, munkas) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(szerkeszto),
        szerkeszto_munkas.clone(),
    );
    vorosszem.on_keret_kattintas(move |x, y| {
        let (Some(app), Some(munkas), Some(id)) =
            (gyenge.upgrade(), munkas.as_ref(), a.borrow().nezett)
        else {
            return;
        };
        let Some(foto) = a.borrow().fotok.get(id).cloned() else {
            return;
        };
        let mut szerk = sz.borrow_mut();
        if szerk.kep_id() != Some(id) || szerk.foto_ut() != Some(foto.ut.as_path()) {
            return;
        }
        let Some(eredeti) = szerk.elonezet() else {
            return;
        };
        if let Some(lanc) = szerk.vorosszem_regio_torlese(f64::from(x), f64::from(y)) {
            vorosszem_elonezet(&app, &szerk, munkas, id, eredeti, lanc);
        }
    });

    let (gyenge, sz_arany) = (app.as_weak(), Rc::clone(szerkeszto));
    vagas.on_arany_valtozott(move |arany| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<VagasAllapot>().set_arany_valasztott(true);
        super::vagas_arany_felulet::kivalasztott_mentese(&app, iro_arany.as_deref());
        let mut sz = sz_arany.borrow_mut();
        if sz.aktiv_eszkoz() == "crop" {
            javaslatot_kerni(&app, &mut sz, munkas_arany.as_ref(), f64::from(arany));
        }
    });
}
