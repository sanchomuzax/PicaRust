//! Az importálás panel állapotának tükrözése a Slint felületre.

use slint::{
    ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

use crate::felulet_generalt::{ImportElonezetElem, ImportalasAllapot};
use crate::importalas::{Elnevezes, Forras, MasolasUtan};

use super::{
    dekodol_kep_dobozba, mai_datum_szoveg, AppWindow, ImportMunkaEsemeny, ImportalasBelso,
    BELYEG_DOBOZ, NAGY_KEP_DOBOZ,
};

/// A még ki nem választott forrás és cél helyén álló szöveg (PicasaPy `(none selected)`).
const NINCS_KIVALASZTVA: &str = "(nincs kiválasztva)";

pub(super) fn forgatott_rgb(kep: &image::RgbImage, forgatas: u8) -> image::RgbImage {
    match forgatas % 4 {
        1 => image::imageops::rotate90(kep),
        2 => image::imageops::rotate180(kep),
        3 => image::imageops::rotate270(kep),
        _ => kep.clone(),
    }
}

pub(super) fn rgb_im_bol(kep: &image::RgbImage) -> Option<Image> {
    let (szel, mag) = kep.dimensions();
    rgb_bol_kep(szel, mag, kep.as_raw())
}

impl ImportalasBelso {
    pub(super) fn belyeg_dekodolast_indit(&mut self, ut: String, _forgatas: u8) {
        if self.belyegek_alap.contains_key(&ut) {
            return;
        }
        let gen = self.dekod_gen;
        let ki = self.ki.clone();
        self.belyeg_sor.hozzaad(move || {
            if let Some((szel, mag, rgb)) =
                dekodol_kep_dobozba(std::path::Path::new(&ut), BELYEG_DOBOZ, 0)
            {
                let _ = ki.send(ImportMunkaEsemeny::BelyegDekodolva {
                    generacio: gen,
                    utvonal: ut,
                    szel,
                    mag,
                    rgb,
                });
            }
        });
    }

    pub(super) fn nagy_kep_dekodolast_indit(&mut self) {
        let Some(kep) = self.panel.elonezet().aktualis() else {
            self.nagy_kep_kerve = None;
            self.nagy_kep_ut = None;
            self.nagy_kep = None;
            return;
        };
        let ut = kep.utvonal().to_owned();
        let forgatas = kep.forgatas();
        self.nagy_kep_ut = Some((ut.clone(), forgatas));
        if let Some((ref nagy_ut, ref alap)) = self.nagy_kep_alap {
            if nagy_ut == &ut {
                self.nagy_kep = rgb_im_bol(&forgatott_rgb(alap, forgatas));
                // a közben kért másik kép eredményét eldobjuk, ezért azt újra kell majd kérni
                self.nagy_kep_kerve = None;
                return;
            }
        }
        if self.nagy_kep_kerve.as_deref() == Some(ut.as_str()) {
            return;
        }
        self.nagy_kep = None;
        self.nagy_kep_kerve = Some(ut.clone());
        let gen = self.dekod_gen;
        let ki = self.ki.clone();
        // gyors lapozásnál csak a legutóbbi kép számít
        self.nagy_kep_sor.urit();
        self.nagy_kep_sor.hozzaad(move || {
            if let Some((szel, mag, rgb)) =
                dekodol_kep_dobozba(std::path::Path::new(&ut), NAGY_KEP_DOBOZ, 0)
            {
                let _ = ki.send(ImportMunkaEsemeny::NagyKepDekodolva {
                    generacio: gen,
                    utvonal: ut,
                    szel,
                    mag,
                    rgb,
                });
            }
        });
    }

    pub(super) fn belyeg_erkezett(
        &mut self,
        generacio: u64,
        utvonal: String,
        szel: u32,
        mag: u32,
        rgb: Vec<u8>,
    ) {
        if generacio != self.dekod_gen {
            return;
        }
        if let Some(alap) = image::RgbImage::from_raw(szel, mag, rgb) {
            self.belyegek_alap.insert(utvonal.clone(), alap);
            let forg = self
                .panel
                .elonezet()
                .kepek()
                .iter()
                .find(|k| k.utvonal() == utvonal)
                .map_or(0, |k| k.forgatas());
            self.forgatott_kepek_frissitese(&utvonal, forg);
        }
    }

    pub(super) fn nagy_kep_erkezett(
        &mut self,
        generacio: u64,
        utvonal: String,
        szel: u32,
        mag: u32,
        rgb: Vec<u8>,
    ) {
        if generacio != self.dekod_gen
            || !self
                .nagy_kep_ut
                .as_ref()
                .is_some_and(|(u, _)| u == &utvonal)
        {
            return;
        }
        if let Some(alap) = image::RgbImage::from_raw(szel, mag, rgb) {
            self.nagy_kep_alap = Some((utvonal.clone(), alap));
            let forg = self
                .panel
                .elonezet()
                .aktualis()
                .filter(|k| k.utvonal() == utvonal)
                .map_or(0, |k| k.forgatas());
            self.forgatott_kepek_frissitese(&utvonal, forg);
        }
    }

    /// Az aktuális bélyegkép és (ha van) nagy előnézet azonnali elforgatása az alappixelekből.
    pub(super) fn forgatott_kepek_frissitese(&mut self, ut: &str, forgatas: u8) {
        let forg = forgatas % 4;
        if let Some(alap) = self.belyegek_alap.get(ut) {
            if let Some(kep) = rgb_im_bol(&forgatott_rgb(alap, forg)) {
                self.belyegek.insert(format!("{ut}@{forg}"), kep);
            }
        }
        if let Some((ref nagy_ut, ref alap)) = self.nagy_kep_alap {
            if nagy_ut == ut {
                self.nagy_kep = rgb_im_bol(&forgatott_rgb(alap, forg));
            }
        }
    }

    /// A rács bélyegképe: a mostani forgatásé, amíg az nincs kész, a forgatás előtt látott.
    pub(super) fn kirajzolt_belyeg(&self, ut: &str, forgatas: u8) -> Option<Image> {
        let forg = forgatas % 4;
        self.belyegek
            .get(&format!("{ut}@{forg}"))
            .cloned()
            .or_else(|| {
                self.belyegek_alap
                    .get(ut)
                    .and_then(|alap| rgb_im_bol(&forgatott_rgb(alap, forg)))
            })
            .or_else(|| self.elozo_belyegek.get(ut).cloned())
    }

    pub(super) fn tukroz(&self, app: &AppWindow) {
        let allapot = app.global::<ImportalasAllapot>();
        let van_forras = !matches!(self.panel.forras(), Forras::Nincs);
        allapot.set_van_forras(van_forras);
        let forras_szoveg = match self.panel.forras() {
            Forras::Nincs => NINCS_KIVALASZTVA.to_owned(),
            Forras::Mappa(u) | Forras::Elozmeny(u) => u.clone(),
            f => f
                .utvonal_szoveg()
                .or_else(|| f.felirat_magyar())
                .unwrap_or_else(|| NINCS_KIVALASZTVA.to_owned()),
        };
        allapot.set_forras_utvonal(forras_szoveg.into());
        allapot.set_forras_torolheto(self.panel.torolheto_forras());

        let elozmeny_forras: Vec<SharedString> = self
            .beallitas
            .elozmeny_forrasok
            .iter()
            .map(SharedString::from)
            .collect();
        allapot.set_elozmeny_forrasok(ModelRc::new(VecModel::from(elozmeny_forras)));

        let meghajto_feliratok: Vec<SharedString> = self
            .meghajtok
            .iter()
            .filter_map(|m| Forras::Meghajto(m.clone()).felirat_magyar())
            .map(SharedString::from)
            .collect();
        allapot.set_meghajto_feliratok(ModelRc::new(VecModel::from(meghajto_feliratok)));

        allapot.set_szuro_index(self.szuro.indexre());
        allapot.set_masodpeldany_kizarva(self.panel.elonezet().auto_kizaras());
        let kepek = self.panel.elonezet().kepek();
        let masodpeldany_db = kepek.iter().filter(|k| k.masodpeldany()).count();
        let bevont_db = kepek.iter().filter(|k| !k.kizart()).count();
        allapot.set_masodpeldany_db(masodpeldany_db as i32);
        allapot.set_beolvasas_fut(self.beolvasas_fut);
        allapot.set_talalt_db(kepek.len() as i32);
        allapot.set_bevont_db(bevont_db as i32);
        allapot.set_kijelolt_db(self.panel.elonezet().kijelolt_darab() as i32);

        let gombok = self.panel.gombok();
        allapot.set_kijelolt_bevont_db(gombok.kijelolt_darab as i32);
        allapot.set_all_engedelyezett(gombok.import_all);
        allapot.set_selected_engedelyezett(gombok.import_selected);

        let hiba_szoveg = self.panel.hiba().unwrap_or(self.hiba_szoveg.as_str());
        allapot.set_van_hiba(!hiba_szoveg.is_empty());
        allapot.set_hiba_szoveg(hiba_szoveg.into());

        let elemek: Vec<ImportElonezetElem> = kepek
            .iter()
            .map(|k| {
                let belyeg = self.kirajzolt_belyeg(k.utvonal(), k.forgatas());
                ImportElonezetElem {
                    utvonal: k.utvonal().into(),
                    van_belyeg: belyeg.is_some(),
                    belyeg: belyeg.unwrap_or_default(),
                    masodpeldany: k.masodpeldany(),
                    kizart: k.kizart(),
                    kijelolt: k.kijelolt(),
                    forgatas: i32::from(k.forgatas()),
                    csillagos: k.csillag(),
                }
            })
            .collect();
        allapot.set_kepek(ModelRc::new(VecModel::from(elemek)));

        let aktualis_index = self.panel.elonezet().aktualis_sorszam();
        allapot.set_aktualis_index(aktualis_index as i32);
        if let Some(aktualis) = self.panel.elonezet().aktualis() {
            // A nagy kép elkészültéig a bélyegkép látszik, forgatás után a forgatás előtti.
            let nagy = self
                .nagy_kep
                .as_ref()
                .filter(|_| {
                    self.nagy_kep_ut
                        .as_ref()
                        .is_some_and(|(u, _)| u == aktualis.utvonal())
                })
                .cloned()
                .or_else(|| self.kirajzolt_belyeg(aktualis.utvonal(), aktualis.forgatas()));
            allapot.set_van_nagy_kep(nagy.is_some());
            allapot.set_nagy_kep(nagy.unwrap_or_default());
            allapot.set_nagy_forgatas(i32::from(aktualis.forgatas()));
            allapot.set_nagy_csillagos(aktualis.csillag());
            allapot.set_nagy_kizart(aktualis.kizart());
            allapot.set_nagy_utvonal(aktualis.utvonal().into());
        } else {
            allapot.set_van_nagy_kep(false);
            allapot.set_nagy_kep(Image::default());
            allapot.set_nagy_forgatas(0);
            allapot.set_nagy_csillagos(false);
            allapot.set_nagy_kizart(false);
            allapot.set_nagy_utvonal("".into());
        }

        let cel_szoveg = if self.cel.is_empty() {
            NINCS_KIVALASZTVA.to_owned()
        } else {
            self.cel.clone()
        };
        allapot.set_cel_utvonal(cel_szoveg.into());

        let cel_lista: Vec<SharedString> = self
            .beallitas
            .cel_lista()
            .into_iter()
            .map(SharedString::from)
            .collect();
        allapot.set_elozmeny_celok(ModelRc::new(VecModel::from(cel_lista)));
        allapot.set_meret_index(self.beallitas.meret_index());

        let mod_index = match self.elnevezes {
            Elnevezes::Kezi => 0,
            Elnevezes::Datum => 1,
            Elnevezes::Ma => 2,
        };
        allapot.set_elnevezes_mod(mod_index);
        allapot.set_kezi_mappanev(self.kezi_mappanev.as_str().into());
        let mai = mai_datum_szoveg(self.oldalsav.borrow().albumok.albumlista.helyi_eltolas_mp());
        allapot.set_mai_datum_cimke(format!("{mai} (ma)").into());
        allapot.set_tipp_szoveg(self.panel.tipp().magyar().into());

        let utan_index = match self.panel.ervenyes_masolas_utan() {
            MasolasUtan::Marad => 0,
            MasolasUtan::MasoltTorlese => 1,
            MasolasUtan::MindTorlese => 2,
        };
        allapot.set_masolas_utan(utan_index);

        allapot.set_importalas_fut(self.importalas_fut);
        allapot.set_kesz_db(self.kesz_db as i32);
        allapot.set_osszes_db(self.osszes_db as i32);
        allapot.set_haladas_szoveg(self.haladas_szoveg.as_str().into());
        allapot.set_utolso_masolt(self.utolso_masolt);
        allapot.set_utolso_hibas(self.utolso_hibas);

        if self.fuggo_parancs.is_none() {
            allapot.set_megerosites_nyitva(false);
        }
    }
}

pub(super) fn rgb_bol_kep(szel: u32, mag: u32, rgb: &[u8]) -> Option<Image> {
    let mut puffer = SharedPixelBuffer::<Rgb8Pixel>::new(szel, mag);
    let cel = puffer.make_mut_bytes();
    if cel.len() != rgb.len() {
        return None;
    }
    cel.copy_from_slice(rgb);
    Some(Image::from_rgb8(puffer))
}
