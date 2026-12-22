//! Az egyéni képarányok és a javaslatok a Vágás panelen (#552), valódi egéreseményekkel és
//! billentyűzettel: felvétel, kiválasztás, mentés a beállításfájlba, törlés megerősítéssel, a kuka
//! tiltása, a "Ne kérdezze meg újra" jelölő, a betöltés, és az újranyitás képarányos javaslata.
//! Az ablak 888x636-os; a koordináták a panel és a párbeszédek képpontos elrendezéséből valók.

use super::*;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use crate::vagas_arany::{KULCS_EGYENI_ARANYOK, KULCS_TORLES_KIHAGYASA};

/// A képarány-legördülő közepe a képernyőn.
pub(super) const KOMBO: (f32, f32) = (131.0, 227.0);
/// A kuka közepe a képernyőn (14x14 a kombó mellett).
pub(super) const KUKA: (f32, f32) = (263.0, 228.0);
/// A lista egy sora 20 képpont; az első sor közepe a képernyőn y=257.
const LISTA_ELSO_SOR_Y: f32 = 257.0;
/// A hozzáadó sor a 13 beépített sor, a cím és az egyéni sorok után áll.
pub(super) const BEEPITETT: f32 = 13.0;

/// A hozzáadó párbeszéd (265x161) bal felső sarka az 888x636-os ablakban.
const FELVETEL: (f32, f32) = (312.0, 238.0);
/// A törlés megerősítésének (332x111) bal felső sarka.
const MEGEROSITES: (f32, f32) = (278.0, 263.0);

pub(super) fn lista_sor(index: f32) -> (f32, f32) {
    (131.0, LISTA_ELSO_SOR_Y + 20.0 * index)
}

impl VagasProba {
    pub(super) fn gepel(&mut self, szoveg: &str) {
        let w = self.app.window();
        for karakter in szoveg.chars() {
            let jel: slint::SharedString = karakter.to_string().into();
            w.dispatch_event(WindowEvent::KeyPressed { text: jel.clone() });
            w.dispatch_event(WindowEvent::KeyReleased { text: jel });
        }
        let _ = self.rajzol();
    }

    /// Rövid ablakban a lista alsó sorai a vágott eszközterület alá esnek (PicasaPy
    /// `EditorModeTools`): az egérkerék ennyi képponttal viszi feljebb a sorokat.
    pub(super) fn lista_gorget(&mut self) -> f32 {
        const GORGETES: f32 = 160.0;
        self.app
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(131.0, 300.0),
                delta_x: 0.0,
                delta_y: -GORGETES,
            });
        self.kezelo.utem(&self.app);
        let _ = self.rajzol();
        GORGETES
    }

    fn vagas(&self) -> crate::VagasAllapot<'_> {
        self.app.global::<VagasAllapot>()
    }
}

/// A nyitott Vágás eszköz egy beállításfájlt író háttérszállal és 320x240-es képpel.
fn vagas_megnyitva(
    alap: &Path,
    elokeszit: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<VagasProba, String> {
    let album = alap.join("album");
    let gyorstar = alap.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    elokeszit(&gyorstar)?;
    let kep = foto_iras(
        &album.join("kep-0.png"),
        &szines_minta(320, 240),
        ImageFormat::Png,
    )?;
    let iro = BeallitasIro::indit(gyorstar.clone());
    let mut p = VagasProba::uj_iroval(&album, &[kep], 888, 636, Some(iro))?;
    super::super::egyeni_aranyok_betoltese(gyorstar, p.kezelo.eredmeny_ki.clone());
    p.kezelo.nyiss_nezot(&p.app, 0);
    p.varj("nagy kép", |p| {
        p.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    p.kattint(59.0, 152.0);
    p.varj(
        "a vágás panelje megnyílt és három javaslat érkezett",
        |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && p.vagas().get_javaslatok().row_count() == 3
        },
    )?;
    Ok(p)
}

/// A javaslatok oldalaránya képpontban, a 320x240-es képen.
fn javaslat_aranyok(p: &VagasProba) -> Vec<f32> {
    p.vagas()
        .get_javaslatok()
        .iter()
        .map(|j| (j.szelesseg * 320.0) / (j.magassag * 240.0))
        .collect()
}

fn beallitas_fajl(gyorstar: &Path) -> String {
    std::fs::read_to_string(gyorstar.join(beallitas_tar::BEALLITAS_FAJL)).unwrap_or_default()
}

pub(super) fn kiir_egyeni(gyorstar: &Path, json: &str, kihagy: Option<bool>) -> Result<(), String> {
    let mut valtozasok = vec![(KULCS_EGYENI_ARANYOK, TaroltErtek::Szoveg(json.to_owned()))];
    if let Some(kihagy) = kihagy {
        valtozasok.push((KULCS_TORLES_KIHAGYASA, TaroltErtek::Logikai(kihagy)));
    }
    beallitas_tar::kiir(gyorstar, &valtozasok)
}

#[test]
fn az_egyeni_arany_felvetele_kivalasztasa_mentese_es_torlese_valodi_kattintassal(
) -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-egyeni-arany")?;
    let alap_ut = alap.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = vagas_megnyitva(&alap_ut, |_| Ok(()))?;

        // beépített aránynál a kuka le van tiltva: a kattintás nem nyit párbeszédet
        p.kattint(KUKA.0, KUKA.1);
        assert_eq!(
            p.vagas().get_parbeszed(),
            0,
            "a kuka beépített aránynál tiltott"
        );

        // a lista végén a cím után a hozzáadó sor áll
        p.kattint(KOMBO.0, KOMBO.1);
        p.varj("a lista kinyílt", |p| p.vagas().get_lista_nyitva())?;
        let (x, y) = lista_sor(BEEPITETT + 1.0);
        let feljebb = p.lista_gorget();
        p.kattint(x, y - feljebb);
        p.varj("a hozzáadó párbeszéd megnyílt", |p| {
            p.vagas().get_parbeszed() == 1
        })?;

        // a szélesség mezője fókuszban nyílik; csak számjegy és egy tizedesjel fér bele
        p.gepel("1x6");
        // a magasság mezője: a 130 és a 34 a mező sarka a párbeszéden, a 23 és a 12 a fele
        p.kattint(FELVETEL.0 + 130.0 + 23.0, FELVETEL.1 + 34.0 + 12.0);
        p.gepel("9");
        p.kattint(FELVETEL.0 + 64.0 + 97.0, FELVETEL.1 + 68.0 + 12.0);
        p.gepel("Széles");
        // OK: a 80 px széles gomb a jobb szélen
        p.kattint(FELVETEL.0 + 91.0 + 40.0, FELVETEL.1 + 129.0 + 12.0);
        p.varj("az egyéni arány felvéve és kiválasztva", |p| {
            p.vagas().get_parbeszed() == 0 && p.vagas().get_egyeni_aranyok().row_count() == 1
        })?;
        let vagas = p.vagas();
        let tetel = vagas
            .get_egyeni_aranyok()
            .row_data(0)
            .ok_or("nincs egyéni tétel")?;
        assert_eq!(tetel.felirat.as_str(), "16 x 9   Széles");
        assert_eq!(vagas.get_arany_index(), 13, "az új arány kiválasztva");
        assert!(!vagas.get_arany_forgatva());

        // a javaslatok az új, 16:9 aránnyal újra elkészülnek a háttérben
        p.varj("a 16:9 javaslatok megjöttek", |p| {
            let aranyok = javaslat_aranyok(p);
            aranyok.len() == 3 && aranyok.iter().all(|a| (a - 16.0 / 9.0).abs() < 0.08)
        })?;

        // a háttérszál mentette: a PicasaPy kulcsa és alakja
        let iro = p.kezelo.oldalsav_kezelo.borrow().iro.clone();
        iro.ok_or("nincs író")?.kivar();
        let fajl = beallitas_fajl(&alap_ut.join("gyorstar"));
        assert!(
            fajl.contains(
                r#"crop/customAspectRatios=[{"name": "Széles", "width": 16.0, "height": 9.0}]"#
            ),
            "a beállításfájl: {fajl}"
        );

        // egyéni aránynál a kuka él: a törlés megerősítést kér
        p.kattint(KUKA.0, KUKA.1);
        p.varj("a törlés megerősítése megnyílt", |p| {
            p.vagas().get_parbeszed() == 2
        })?;
        // Nem: semmi nem változik
        p.kattint(MEGEROSITES.0 + 214.0 + 23.0, MEGEROSITES.1 + 76.0 + 14.0);
        assert_eq!(p.vagas().get_parbeszed(), 0);
        assert_eq!(p.vagas().get_egyeni_aranyok().row_count(), 1);
        // Igen: törlődik, a kiválasztás a lista végére szorul (a 12. tétel, 5:3)
        p.kattint(KUKA.0, KUKA.1);
        p.varj("megint megnyílt", |p| p.vagas().get_parbeszed() == 2)?;
        p.kattint(MEGEROSITES.0 + 162.0 + 22.0, MEGEROSITES.1 + 76.0 + 14.0);
        p.varj("az egyéni arány törölve", |p| {
            p.vagas().get_parbeszed() == 0 && p.vagas().get_egyeni_aranyok().row_count() == 0
        })?;
        assert_eq!(p.vagas().get_arany_index(), 12);
        let iro = p.kezelo.oldalsav_kezelo.borrow().iro.clone();
        iro.ok_or("nincs író")?.kivar();
        let fajl = beallitas_fajl(&alap_ut.join("gyorstar"));
        assert!(
            fajl.contains("crop/customAspectRatios=[]"),
            "a beállításfájl a törlés után: {fajl}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "az egyéni arány tesztszála pánikolt".to_owned())?
}

#[test]
fn a_betoltott_egyeni_aranyok_es_a_kihagyas_jelolo_tartosak() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-egyeni-betoltes")?;
    let alap_ut = alap.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        // a PicasaPy által írt alak: két egyéni arány, a törlés megerősítése kihagyva
        let json = r#"[{"name": "Kisméretű nyomat", "width": 4.0, "height": 6.0}, {"name": "Panoráma", "width": 4.5, "height": 3.0}]"#;
        let mut p = vagas_megnyitva(&alap_ut, |gyorstar| kiir_egyeni(gyorstar, json, Some(true)))?;
        p.varj("az egyéni arányok betöltődtek", |p| {
            p.vagas().get_egyeni_aranyok().row_count() == 2 && p.vagas().get_torles_kihagyva()
        })?;
        let felirat = |p: &VagasProba, i: usize| {
            p.vagas()
                .get_egyeni_aranyok()
                .row_data(i)
                .map(|t| t.felirat.to_string())
        };
        assert_eq!(felirat(&p, 0).as_deref(), Some("4 x 6   Kisméretű nyomat"));
        assert_eq!(felirat(&p, 1).as_deref(), Some("4.5 x 3   Panoráma"));

        // az első egyéni sor a cím után áll (13 beépített + cím), és kiválasztható
        p.kattint(KOMBO.0, KOMBO.1);
        p.varj("a lista kinyílt", |p| p.vagas().get_lista_nyitva())?;
        let (x, y) = lista_sor(BEEPITETT + 1.0);
        let feljebb = p.lista_gorget();
        p.kattint(x, y - feljebb);
        p.varj("az első egyéni arány kiválasztva", |p| {
            p.vagas().get_arany_index() == 13
        })?;
        // a 4 x 6 arány fekvő alakja: 1,5
        p.varj("a 3:2 javaslatok megjöttek", |p| {
            let aranyok = javaslat_aranyok(p);
            aranyok.len() == 3 && aranyok.iter().all(|a| (a - 1.5).abs() < 0.08)
        })?;

        // a kihagyás jelölő miatt a kuka nem kérdez, azonnal töröl
        p.kattint(KUKA.0, KUKA.1);
        p.varj("a törlés kérdés nélkül megtörtént", |p| {
            p.vagas().get_egyeni_aranyok().row_count() == 1
        })?;
        assert_eq!(p.vagas().get_parbeszed(), 0);
        assert_eq!(felirat(&p, 0).as_deref(), Some("4.5 x 3   Panoráma"));
        Ok(())
    })
    .join()
    .map_err(|_| "az egyéni arány betöltési tesztszála pánikolt".to_owned())?
}

#[test]
fn a_ne_kerdezze_meg_ujra_jelolo_mentodik_es_a_masodik_torles_mar_nem_kerdez() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-egyeni-jelolo")?;
    let alap_ut = alap.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let json = r#"[{"name": "Egy", "width": 2.0, "height": 3.0}, {"name": "Kettő", "width": 3.0, "height": 5.0}]"#;
        let mut p = vagas_megnyitva(&alap_ut, |gyorstar| kiir_egyeni(gyorstar, json, None))?;
        p.varj("az egyéni arányok betöltődtek", |p| {
            p.vagas().get_egyeni_aranyok().row_count() == 2
        })?;
        assert!(!p.vagas().get_torles_kihagyva());

        p.kattint(KOMBO.0, KOMBO.1);
        let (x, y) = lista_sor(BEEPITETT + 1.0);
        let feljebb = p.lista_gorget();
        p.kattint(x, y - feljebb);
        p.varj("az első egyéni arány kiválasztva", |p| {
            p.vagas().get_arany_index() == 13
        })?;
        p.kattint(KUKA.0, KUKA.1);
        p.varj("a megerősítés megnyílt", |p| p.vagas().get_parbeszed() == 2)?;
        // a jelölőnégyzet (14x14 a 12, 42 helyen), majd az Igen
        p.kattint(MEGEROSITES.0 + 19.0, MEGEROSITES.1 + 49.0);
        p.kattint(MEGEROSITES.0 + 162.0 + 22.0, MEGEROSITES.1 + 76.0 + 14.0);
        p.varj("az első törölve", |p| {
            p.vagas().get_egyeni_aranyok().row_count() == 1 && p.vagas().get_torles_kihagyva()
        })?;
        // a második törlésnél nincs kérdés
        p.kattint(KUKA.0, KUKA.1);
        p.varj("a második törlés kérdés nélkül", |p| {
            p.vagas().get_egyeni_aranyok().row_count() == 0
        })?;
        assert_eq!(p.vagas().get_parbeszed(), 0);

        let iro = p.kezelo.oldalsav_kezelo.borrow().iro.clone();
        iro.ok_or("nincs író")?.kivar();
        let fajl = beallitas_fajl(&alap_ut.join("gyorstar"));
        assert!(
            fajl.contains("confirm/deleteCustomAspectRatio/remember=true"),
            "a jelölő a PicasaPy kulcsán mentve: {fajl}"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a jelölő tesztszála pánikolt".to_owned())?
}

#[test]
fn az_ujranyitott_vagas_a_kivalasztott_arannyal_kerj_javaslatot_nem_nullaval() -> Result<(), String>
{
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("552-ujranyitas-arany")?;
    let alap_ut = alap.0.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = vagas_megnyitva(&alap_ut, |_| Ok(()))?;
        // 16:9 (a 11. beépített tétel) kiválasztása a listából
        p.kattint(KOMBO.0, KOMBO.1);
        let (x, y) = lista_sor(11.0);
        p.kattint(x, y);
        p.varj("a 16:9 javaslatok megjöttek", |p| {
            let aranyok = javaslat_aranyok(p);
            p.vagas().get_arany_index() == 11
                && aranyok.len() == 3
                && aranyok.iter().all(|a| (a - 16.0 / 9.0).abs() < 0.08)
        })?;

        // Mégse, majd a vágás újranyitása: a panel ugyanazt az arányt tartja, és a javaslat is arra készül
        p.kattint(192.0, 413.0);
        p.varj("a vágás mégse kilépett", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
        })?;
        p.kattint(59.0, 152.0);
        p.varj("a vágás újranyílt, a javaslatok 16:9 arányúak", |p| {
            let aranyok = javaslat_aranyok(p);
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
                && aranyok.len() == 3
                && aranyok.iter().all(|a| (a - 16.0 / 9.0).abs() < 0.08)
        })?;
        assert_eq!(p.vagas().get_arany_index(), 11);
        Ok(())
    })
    .join()
    .map_err(|_| "az újranyitási teszt szála pánikolt".to_owned())?
}
