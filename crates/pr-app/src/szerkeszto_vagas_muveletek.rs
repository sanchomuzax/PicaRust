//! A szerkesztő Vágás és Kiegyenesítés műveletei a lánc modelljén (#552).

use super::Szerkeszto;
use std::path::Path;

impl Szerkeszto {
    /// A nézett fájlt átnevezték: az eszközök állapota marad, a mentés az új útvonalra megy.
    pub(crate) fn atnevezve(&mut self, kep_id: usize, ut: &Path) {
        self.kep_id = Some(kep_id);
        self.foto_ut = Some(ut.to_path_buf());
        // a következő előnézet is az új úton jegyződik fel: a régi úttal a nagyított kép eltűnne
        // az átnevezés utáni első szerkesztésnél (#1070)
        if let Some(eredeti) = self.eredeti.as_mut().filter(|kep| kep.foto.is_some()) {
            eredeti.foto = Some(ut.to_path_buf());
        }
    }

    /// Új háttér-javaslatkérés sorszáma: a korábbi kérések válaszai ezzel érvénytelenné válnak.
    pub(crate) fn javaslat_kerese(&mut self) -> u64 {
        self.javaslat_sorszam = self.javaslat_sorszam.wrapping_add(1);
        self.javaslat_sorszam
    }

    /// Igaz, ha a válasz a legutóbbi kérésre jött, ugyanarra a képre, és a Vágás eszköz nyitva van.
    pub(crate) fn javaslat_ervenyes(&self, kep_id: usize, foto: &Path, sorszam: u64) -> bool {
        self.aktiv_eszkoz == "crop"
            && self.javaslat_sorszam == sorszam
            && self.kep_id == Some(kep_id)
            && self.foto_ut.as_deref() == Some(foto)
    }

    pub(crate) fn tilt_elonezet(&self, ertek: f64) -> String {
        let Some(lepes) = crate::szerkeszto_vagas::tilt_lepes_szoveg(ertek) else {
            return self.lanc.clone();
        };
        let elvalaszto = if self.lanc.is_empty() || self.lanc.ends_with(';') {
            ""
        } else {
            ";"
        };
        format!("{}{elvalaszto}{lepes}", self.lanc)
    }

    pub(crate) fn tilt_veglegesitese(&mut self, ertek: f64) -> bool {
        if crate::szerkeszto_vagas::tilt_lepes_szoveg(ertek).is_none() {
            return false;
        }
        let uj_lanc = self.tilt_elonezet(ertek);
        self.rogzit(uj_lanc, "Kiegyenesítés".to_owned());
        true
    }

    pub(crate) fn vagas_alkalmazasa(
        &mut self,
        mut keret: crate::szerkeszto_vagas::VagasKeret,
        forras_meret: (u32, u32),
    ) -> bool {
        let tilt_szogek = crate::szerkeszto_vagas::tilt_szogek_lancbol(&self.lanc);
        if let Some(visszavetitett) = crate::szerkeszto_vagas::crop_tilt_utani_visszavetitese(
            keret,
            forras_meret.0,
            forras_meret.1,
            &tilt_szogek,
        ) {
            keret = visszavetitett;
        }
        let Some(hex) = crate::szerkeszto_vagas::rect64_kodol(keret) else {
            return false;
        };
        let uj_crop = format!("rect64({hex})");
        if self.hatalyos_crop() == Some(uj_crop.as_str()) {
            return false;
        }
        let (uj_lanc, helyben) = crate::szerkeszto_vagas::lanc_vagassal(&self.lanc, &hex);
        if helyben {
            self.lanc = uj_lanc;
            self.crop_frissitese();
            self.verzio = self.verzio.wrapping_add(1);
        } else {
            self.rogzit(uj_lanc, "Vágás".to_owned());
        }
        true
    }

    pub(crate) fn vagas_ures_alkalmazasa(&mut self) -> bool {
        let Some(uj_lanc) = crate::szerkeszto_vagas::lanc_utolso_vagas_nelkul(&self.lanc) else {
            return false;
        };
        self.rogzit(uj_lanc, "Vágás".to_owned());
        true
    }

    pub(crate) fn vagas_alaphelyzet(&mut self) -> bool {
        if self.hatalyos_crop().is_none() {
            return false;
        }
        let uj_lanc = crate::szerkeszto_vagas::vagatlan_lanc(&self.lanc);
        if uj_lanc == self.lanc {
            return false;
        }
        self.rogzit(uj_lanc, "Vágás".to_owned());
        true
    }
}
