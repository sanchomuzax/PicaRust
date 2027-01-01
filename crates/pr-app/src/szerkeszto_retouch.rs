// A Retusálás eszköz piszkozata és műveletei a lánc modelljén (#596).
//
// A PicasaPy `enterRetouchTool` útját követi: a panel megnyitásakor a
// piszkozat a már elmentett `retouch=2` foltokkal indul, így az Alaphelyzet
// azokat is törli a piszkozatból, a Folt visszavonása pedig visszahozza
// őket; Alkalmaz nélkül az ini nem változik. A folt két kattintással jön
// létre: az első a javítandó területet jelöli ki, utána az egérmozgatás a
// csereterület élő előnézetét adja (`previewRetouchSource`), a második
// kattintás véglegesít. A piszkozat egyetlen `retouch=2,<hex>,...;`
// bejegyzésként kerül a láncba, a korábbi retusbejegyzés helyére.
// Az ecsetméret csúszkája induláskor középen áll, de az induló ecset a
// csúszka negyedének felel meg (sugár 25 forrásképpont); a csúszka
// megérintése után a sugár a csúszka állását követi, legfeljebb 100
// forrásképpont. Az állás újranyitáskor megmarad. A legkisebb sugár 3
// képernyőn mért képpont (#615, a PicasaPy ecset képlete): kicsinyítve
// megjelenített képen a forrásképi sugár 3 / nagyítás, ahogy a rajzolt
// ecsetkör is mutatja.

use super::Szerkeszto;

/// Egy retusfolt: cél- és forráspont az eredeti képre normálva, a sugár a
/// kép rövidebb oldalához mérve.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct RetouchFolt {
    cel: (f64, f64),
    forras: (f64, f64),
    sugar: f64,
}

impl RetouchFolt {
    fn hex(&self) -> String {
        let mezo = |ertek: f64| -> String {
            let kod = (ertek.clamp(0.0, 1.0) * 65536.0).round().min(65535.0) as u32;
            format!("{kod:04x}")
        };
        format!(
            "{}{}{}{}{}",
            mezo(self.cel.0),
            mezo(self.cel.1),
            mezo(self.forras.0),
            mezo(self.forras.1),
            mezo(self.sugar)
        )
    }

    fn dekodol(hex: &str) -> Option<Self> {
        if hex.len() != 20 || !hex.bytes().all(|bajt| bajt.is_ascii_hexdigit()) {
            return None;
        }
        let mezo = |index: usize| -> Option<f64> {
            let ertek = u32::from_str_radix(&hex[index * 4..index * 4 + 4], 16).ok()?;
            Some(f64::from(ertek) / 65536.0)
        };
        Some(Self {
            cel: (mezo(0)?, mezo(1)?),
            forras: (mezo(2)?, mezo(3)?),
            sugar: mezo(4)?,
        })
    }
}

/// A lánc elmentett v2 retusfoltjai; más alakú vagy hibás bejegyzésnél üres.
fn mentett_foltok(lanc: &str) -> Vec<RetouchFolt> {
    for tag in lanc.split(';') {
        let Some(mezok) = tag.strip_prefix("retouch=") else {
            continue;
        };
        let mut reszek = mezok.split(',');
        if reszek.next() != Some("2") {
            return Vec::new();
        }
        let foltok: Option<Vec<RetouchFolt>> = reszek.map(RetouchFolt::dekodol).collect();
        return foltok.unwrap_or_default();
    }
    Vec::new()
}

/// A nyitott Retusálás eszköz piszkozata a mentett foltokkal együtt.
#[derive(Default)]
pub(super) struct RetouchPiszkozat {
    foltok: Vec<RetouchFolt>,
    visszavonas: Vec<Vec<RetouchFolt>>,
    ujra: Vec<Vec<RetouchFolt>>,
    fuggoben: Option<(f64, f64)>,
    elonezet_forras: Option<(f64, f64)>,
    /// A nézet nagyítása; a felület minden eseménynél frissíti.
    nagyitas: f64,
    /// A felhasználói nagyítás; 0: még nem jött, az illesztett nézet.
    nezet_nagyitas: f64,
}

impl Szerkeszto {
    /// Megnyitja a Retusálás panelt a mentett foltokkal induló piszkozattal;
    /// az előnézeti láncot adja vissza, a mentett lánc nem változik.
    pub(crate) fn retouch_megnyitasa(&mut self) -> String {
        self.deritofeny_latogatas_lezar();
        self.effekt_piszkozat = None;
        self.retouch_piszkozat = RetouchPiszkozat {
            foltok: mentett_foltok(&self.lanc),
            ..RetouchPiszkozat::default()
        };
        self.aktiv_eszkoz = "retouch".to_owned();
        self.retouch_elonezet_lanc()
    }

    /// Az ecsetméret-csúszka állása; érintetlenül középen áll, a megérintett
    /// csúszka legkisebb állása viszont valódi nulla.
    pub(crate) fn retouch_csuszka(&self) -> f64 {
        self.retouch_csuszka.unwrap_or(0.5)
    }

    /// Az ecset mérete a sugárképlethez: induláskor a csúszka negyede,
    /// megérintés után a csúszka állása, nullánál is nulla.
    pub(crate) fn retouch_ecset(&self) -> f64 {
        self.retouch_ecset.unwrap_or(0.25)
    }

    /// A csúszka mozgatása az ecsetméretet is a csúszka állásához köti.
    /// A nézet nagyítása az ecsetkör rajzolásához (#615): vágott képen a
    /// festett rész méretéhez tartozik. Még nem mért ablaknál 1.
    pub(crate) fn retouch_nagyitas(&self) -> f64 {
        let nagyitas = self.retouch_piszkozat.nagyitas;
        if nagyitas > 0.0 {
            nagyitas
        } else {
            1.0
        }
    }

    pub(crate) fn retouch_csuszka_allitasa(&mut self, ertek: f64) {
        let ertek = if ertek.is_finite() {
            ertek.clamp(0.0, 1.0)
        } else {
            0.5
        };
        self.retouch_csuszka = Some(ertek);
        self.retouch_ecset = Some(ertek);
    }

    /// A függő kijelölés pontja a kirajzolt (esetleg vágott) képre normálva.
    pub(crate) fn retouch_fuggo_cel(&self) -> Option<(f64, f64)> {
        let (x, y) = self.retouch_piszkozat.fuggoben?;
        match self.hatalyos_keret() {
            Some(keret) => Some((
                (x - keret.bal) / keret.szelesseg().max(f64::EPSILON),
                (y - keret.felso) / keret.magassag().max(f64::EPSILON),
            )),
            None => Some((x, y)),
        }
    }

    pub(crate) fn retouch_alkalmazhato(&self) -> bool {
        !self.retouch_piszkozat.foltok.is_empty()
    }

    pub(crate) fn retouch_visszavonhato(&self) -> bool {
        !self.retouch_piszkozat.visszavonas.is_empty()
    }

    pub(crate) fn retouch_ujranezheto(&self) -> bool {
        !self.retouch_piszkozat.ujra.is_empty()
    }

    pub(crate) fn retouch_alaphelyzet_engedelyezett(&self) -> bool {
        !self.retouch_piszkozat.foltok.is_empty() || self.retouch_piszkozat.fuggoben.is_some()
    }

    /// A lánc a megadott foltokkal: a régi retusbejegyzés helyére egyetlen
    /// `retouch=2,...;` kerül, üres foltlistánál a bejegyzés elmarad.
    fn lanc_foltokkal(&self, foltok: &[RetouchFolt]) -> String {
        let bejegyzes = (!foltok.is_empty()).then(|| {
            let hexek: Vec<String> = foltok.iter().map(RetouchFolt::hex).collect();
            format!("retouch=2,{}", hexek.join(","))
        });
        let mut tagok: Vec<String> = Vec::new();
        let mut volt_retouch = false;
        for tag in self.lanc.split(';') {
            if tag.is_empty() {
                continue;
            }
            if tag.starts_with("retouch=") {
                if !volt_retouch {
                    if let Some(bejegyzes) = &bejegyzes {
                        tagok.push(bejegyzes.clone());
                    }
                }
                volt_retouch = true;
            } else {
                tagok.push(tag.to_owned());
            }
        }
        if !volt_retouch {
            if let Some(bejegyzes) = bejegyzes {
                tagok.push(bejegyzes);
            }
        }
        if tagok.is_empty() {
            String::new()
        } else {
            format!("{};", tagok.join(";"))
        }
    }

    /// A piszkozat foltjaival kiegészített lánc az előnézethez.
    fn retouch_elonezet_lanc(&self) -> String {
        self.lanc_foltokkal(&self.retouch_piszkozat.foltok)
    }

    /// A kirajzolt képre normált pont az eredeti képre átszámítva.
    fn retouch_pont(&self, nx: f64, ny: f64) -> Option<(f64, f64)> {
        if self.aktiv_eszkoz != "retouch" || !nx.is_finite() || !ny.is_finite() {
            return None;
        }
        Some(match self.hatalyos_keret() {
            Some(keret) => (
                keret.bal + nx.clamp(0.0, 1.0) * keret.szelesseg(),
                keret.felso + ny.clamp(0.0, 1.0) * keret.magassag(),
            ),
            None => (nx.clamp(0.0, 1.0), ny.clamp(0.0, 1.0)),
        })
    }

    /// A nézet nagyítása az ablakból (#608 margóival, vágott képre is).
    pub(crate) fn retouch_ablak_merete(
        &mut self,
        ablak_szel: f64,
        ablak_mag: f64,
        forgatas: i32,
        fiok_szel: f64,
    ) {
        let (forras_szel, forras_mag) = (
            f64::from(self.forras_meret.0.max(1)),
            f64::from(self.forras_meret.1.max(1)),
        );
        let (festett_szel, festett_mag) = match self.hatalyos_keret() {
            Some(keret) => (
                keret.szelesseg().max(f64::EPSILON) * forras_szel,
                keret.magassag().max(f64::EPSILON) * forras_mag,
            ),
            None => (forras_szel, forras_mag),
        };
        // a bal fiók valódi szélessége és a két oldali 14 képpontos margó (#1001)
        let mut terulet_szel = (ablak_szel - fiok_szel.max(0.0) - 28.0).max(1.0);
        let mut terulet_mag = (ablak_mag - 224.0).max(1.0);
        // negyedfordulatnál a látott kép oldalai cserélve illeszkednek a területre (#683)
        if forgatas.rem_euclid(2) == 1 {
            (terulet_szel, terulet_mag) = (terulet_mag, terulet_szel);
        }
        let skala = (terulet_szel / festett_szel).min(terulet_mag / festett_mag);
        let nagyitas = (festett_szel * skala).round() / festett_szel;
        self.retouch_piszkozat.nagyitas = if nagyitas.is_finite() && nagyitas > 0.0 {
            nagyitas
        } else {
            1.0
        };
    }

    /// A felhasználói nagyítás az illesztett nézethez képest (#965).
    pub(crate) fn retouch_nezet_nagyitas(&mut self, szorzo: f64) {
        self.retouch_piszkozat.nezet_nagyitas = szorzo;
    }

    fn retouch_folt_keszitese(&self, cel: (f64, f64), forras: (f64, f64)) -> RetouchFolt {
        let rovidebb = f64::from(self.forras_meret.0.min(self.forras_meret.1).max(1));
        // A képernyő sugara max(3, 100 * ecset * nagyítás), a forrásképi
        // sugár ennek a nagyítással osztott értéke (#615).
        let pozitiv = |ertek: f64| if ertek > 0.0 { ertek } else { 1.0 };
        let nagyitas = pozitiv(self.retouch_piszkozat.nagyitas)
            * pozitiv(self.retouch_piszkozat.nezet_nagyitas);
        let kepernyo_sugar = (100.0 * self.retouch_ecset() * nagyitas).max(3.0);
        let sugar = (kepernyo_sugar / nagyitas / rovidebb).min(1.0);
        RetouchFolt { cel, forras, sugar }
    }

    /// Egérmozgatás a cél kijelölése után: a csereterület élő előnézete.
    /// Cél nélkül vagy változatlan pontnál nincs teendő.
    pub(crate) fn retouch_elonezet_mozgatas(&mut self, nx: f64, ny: f64) -> Option<String> {
        let cel = self.retouch_piszkozat.fuggoben?;
        let pont = self.retouch_pont(nx, ny)?;
        if let Some(elozo) = self.retouch_piszkozat.elonezet_forras {
            if (elozo.0 - pont.0).abs() < 0.001 && (elozo.1 - pont.1).abs() < 0.001 {
                return None;
            }
        }
        self.retouch_piszkozat.elonezet_forras = Some(pont);
        let mut foltok = self.retouch_piszkozat.foltok.clone();
        foltok.push(self.retouch_folt_keszitese(cel, pont));
        self.verzio = self.verzio.wrapping_add(1);
        Some(self.lanc_foltokkal(&foltok))
    }

    /// Kattintás a képre: az első a célt jelöli ki, a második a forrással
    /// véglegesíti a foltot. Folt létrejöttekor az előnézeti láncot adja.
    pub(crate) fn retouch_kattintas(&mut self, nx: f64, ny: f64) -> Option<String> {
        let pont = self.retouch_pont(nx, ny)?;
        let Some(cel) = self.retouch_piszkozat.fuggoben.take() else {
            self.retouch_piszkozat.fuggoben = Some(pont);
            // Új cél kijelölésekor a régi előnézeti folt eltűnik.
            if self.retouch_piszkozat.elonezet_forras.take().is_some() {
                self.verzio = self.verzio.wrapping_add(1);
                return Some(self.retouch_elonezet_lanc());
            }
            return None;
        };
        let folt = self.retouch_folt_keszitese(cel, pont);
        let piszkozat = &mut self.retouch_piszkozat;
        piszkozat.visszavonas.push(piszkozat.foltok.clone());
        piszkozat.ujra.clear();
        piszkozat.foltok.push(folt);
        piszkozat.elonezet_forras = None;
        self.verzio = self.verzio.wrapping_add(1);
        Some(self.retouch_elonezet_lanc())
    }

    /// A legutóbbi piszkozat-lépés visszavonása (folt vagy Alaphelyzet).
    pub(crate) fn retouch_folt_visszavonasa(&mut self) -> Option<String> {
        let elozo = self.retouch_piszkozat.visszavonas.pop()?;
        let jelenlegi = std::mem::replace(&mut self.retouch_piszkozat.foltok, elozo);
        self.retouch_piszkozat.ujra.push(jelenlegi);
        self.verzio = self.verzio.wrapping_add(1);
        Some(self.retouch_elonezet_lanc())
    }

    /// A visszavont piszkozat-lépés újraalkalmazása.
    pub(crate) fn retouch_folt_ujra(&mut self) -> Option<String> {
        let kovetkezo = self.retouch_piszkozat.ujra.pop()?;
        let jelenlegi = std::mem::replace(&mut self.retouch_piszkozat.foltok, kovetkezo);
        self.retouch_piszkozat.visszavonas.push(jelenlegi);
        self.verzio = self.verzio.wrapping_add(1);
        Some(self.retouch_elonezet_lanc())
    }

    /// Alaphelyzet: a piszkozat minden foltja (a mentettek is) és a függő
    /// kijelölés elvész, de a Folt visszavonása visszahozza őket.
    pub(crate) fn retouch_alaphelyzet(&mut self) -> Option<String> {
        if !self.retouch_alaphelyzet_engedelyezett() {
            return None;
        }
        let piszkozat = &mut self.retouch_piszkozat;
        piszkozat.visszavonas.push(piszkozat.foltok.clone());
        piszkozat.ujra.clear();
        piszkozat.foltok.clear();
        piszkozat.fuggoben = None;
        piszkozat.elonezet_forras = None;
        self.verzio = self.verzio.wrapping_add(1);
        Some(self.retouch_elonezet_lanc())
    }

    /// Mégse: függő kijelölésnél csak azt dobja el és az eszköz nyitva marad,
    /// különben az egész piszkozatot eldobva kilép. Semmit nem ír a láncba,
    /// a mentett foltok az előnézetben is visszaállnak.
    pub(crate) fn retouch_megse(&mut self) -> Option<String> {
        if self.retouch_piszkozat.fuggoben.take().is_some() {
            if self.retouch_piszkozat.elonezet_forras.take().is_some() {
                self.verzio = self.verzio.wrapping_add(1);
                return Some(self.retouch_elonezet_lanc());
            }
            return None;
        }
        self.aktiv_eszkoz.clear();
        let elter = self.retouch_elonezet_lanc() != self.lanc
            || self.retouch_piszkozat.elonezet_forras.is_some();
        self.retouch_piszkozat = RetouchPiszkozat::default();
        if elter {
            self.verzio = self.verzio.wrapping_add(1);
            Some(self.lanc.clone())
        } else {
            None
        }
    }

    /// Alkalmaz: a piszkozat foltjai egyetlen retusbejegyzésként kerülnek a
    /// láncba egy visszavonható lépésben. Igaz, ha volt mit alkalmazni.
    pub(crate) fn retouch_alkalmazasa(&mut self) -> bool {
        if self.retouch_piszkozat.foltok.is_empty() {
            return false;
        }
        let uj_lanc = self.retouch_elonezet_lanc();
        self.aktiv_eszkoz.clear();
        self.retouch_piszkozat = RetouchPiszkozat::default();
        self.rogzit(uj_lanc, "Retusálások".to_owned());
        true
    }
}

#[cfg(test)]
mod tesztek {
    use super::super::Szerkeszto;

    fn nyitott() -> Szerkeszto {
        let mut szerkeszto = Szerkeszto::betolt(0, String::new());
        szerkeszto.forras_meret = (400, 200);
        szerkeszto.retouch_megnyitasa();
        szerkeszto
    }

    #[test]
    fn ket_kattintas_foltot_hoz_letre_es_az_alkalmaz_a_lancba_irja() -> Result<(), String> {
        let mut szerkeszto = nyitott();
        assert_eq!(szerkeszto.aktiv_eszkoz(), "retouch");
        // induló csúszka középen, induló ecset a negyede: sugár 25 képpont
        assert_eq!(szerkeszto.retouch_csuszka(), 0.5);
        assert_eq!(szerkeszto.retouch_ecset(), 0.25);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        assert_eq!(szerkeszto.retouch_fuggo_cel(), Some((0.5, 0.5)));
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.5)
            .ok_or("a második kattintás foltot hoz létre")?;
        // cél (0,5; 0,5), forrás (0,25; 0,5), sugár 25/200 = 0,125
        assert_eq!(elonezet, "retouch=2,80008000400080002000;");
        assert!(szerkeszto.retouch_alkalmazhato());
        assert!(szerkeszto.retouch_alkalmazasa());
        assert_eq!(szerkeszto.lanc(), "retouch=2,80008000400080002000;");
        assert_eq!(szerkeszto.aktiv_eszkoz(), "");
        assert_eq!(szerkeszto.visszavonas_felirat(), "Visszavonás: Retusálások");
        assert!(szerkeszto.visszavonas());
        assert_eq!(szerkeszto.lanc(), "");
        Ok(())
    }

    #[test]
    fn a_cel_utan_az_egermozgatas_elo_elonezetet_ad() -> Result<(), String> {
        let mut szerkeszto = nyitott();
        // cél nélkül az egérmozgatás néma
        assert_eq!(szerkeszto.retouch_elonezet_mozgatas(0.25, 0.5), None);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        // mozgatás a forrásterületre: a teljes bejegyzés előnézetben látszik,
        // forrással és sugárral, de a folt még nem végleges
        let elonezet = szerkeszto
            .retouch_elonezet_mozgatas(0.25, 0.5)
            .ok_or("élő előnézet")?;
        assert_eq!(elonezet, "retouch=2,80008000400080002000;");
        assert!(!szerkeszto.retouch_alkalmazhato());
        assert_eq!(szerkeszto.lanc(), "");
        // másik forráspont másik előnézetet ad, a második kattintás véglegesít
        let masik = szerkeszto
            .retouch_elonezet_mozgatas(0.75, 0.5)
            .ok_or("másik forrás előnézete")?;
        assert_eq!(masik, "retouch=2,80008000c00080002000;");
        let vegleges = szerkeszto
            .retouch_kattintas(0.75, 0.5)
            .ok_or("véglegesítés")?;
        assert_eq!(vegleges, masik);
        assert!(szerkeszto.retouch_alkalmazhato());
        Ok(())
    }

    #[test]
    fn a_panel_a_mentett_foltokkal_indul_es_az_alaphelyzet_visszavonhato() -> Result<(), String> {
        let mentett = "autocolor=1;retouch=2,80008000400080002000;";
        let mut szerkeszto = Szerkeszto::betolt(0, mentett.to_owned());
        szerkeszto.forras_meret = (400, 200);
        // megnyitáskor a piszkozat a mentett folttal indul, a lánc nem változik
        assert_eq!(szerkeszto.retouch_megnyitasa(), mentett);
        assert!(szerkeszto.retouch_alkalmazhato());
        assert!(szerkeszto.retouch_alaphelyzet_engedelyezett());
        assert!(!szerkeszto.retouch_visszavonhato());
        // Alaphelyzet a mentett foltot is törli a piszkozatból, ini nem változik
        assert_eq!(
            szerkeszto.retouch_alaphelyzet(),
            Some("autocolor=1;".to_owned())
        );
        assert_eq!(szerkeszto.lanc(), mentett);
        assert!(!szerkeszto.retouch_alkalmazhato());
        // a Folt visszavonása visszahozza a mentett foltot
        assert!(szerkeszto.retouch_visszavonhato());
        assert_eq!(
            szerkeszto.retouch_folt_visszavonasa(),
            Some(mentett.to_owned())
        );
        assert!(szerkeszto.retouch_alkalmazhato());
        // Mégse után a mentett állapot marad, semmi nem íródik
        assert_eq!(szerkeszto.retouch_megse(), None);
        assert_eq!(szerkeszto.lanc(), mentett);
        // új folt a mentett mellé egyetlen bejegyzésbe kerül
        szerkeszto.retouch_megnyitasa();
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.25), None);
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.25)
            .ok_or("új folt a mentett mellé")?;
        assert_eq!(
            elonezet,
            "autocolor=1;retouch=2,80008000400080002000,80004000400040002000;"
        );
        assert!(szerkeszto.retouch_alkalmazasa());
        assert_eq!(szerkeszto.lanc(), elonezet);
        Ok(())
    }

    #[test]
    fn a_megse_fuggo_kijelolesnel_az_eszkozben_marad_kulonben_kilep() {
        let mut szerkeszto = nyitott();
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        assert_eq!(szerkeszto.retouch_megse(), None);
        assert_eq!(szerkeszto.aktiv_eszkoz(), "retouch");
        assert_eq!(szerkeszto.retouch_fuggo_cel(), None);
        // a következő kattintás újra első kattintás, nem folt
        assert_eq!(szerkeszto.retouch_kattintas(0.25, 0.5), None);
        assert!(!szerkeszto.retouch_alkalmazhato());
        assert_eq!(szerkeszto.retouch_megse(), None);
        assert_eq!(szerkeszto.retouch_megse(), None);
        assert_eq!(szerkeszto.aktiv_eszkoz(), "");
        assert_eq!(szerkeszto.lanc(), "");
    }

    #[test]
    fn a_folt_visszavonasa_ujraja_es_az_alaphelyzet_a_piszkozaton_belul_mukodik(
    ) -> Result<(), String> {
        let mut szerkeszto = nyitott();
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        assert!(szerkeszto.retouch_kattintas(0.25, 0.5).is_some());
        assert_eq!(szerkeszto.retouch_folt_visszavonasa(), Some(String::new()));
        assert!(szerkeszto.retouch_ujranezheto());
        assert!(!szerkeszto.retouch_alkalmazhato());
        let ujra = szerkeszto.retouch_folt_ujra().ok_or("újra")?;
        assert_eq!(ujra, "retouch=2,80008000400080002000;");
        // az Alaphelyzet is visszavonható lépés
        assert_eq!(szerkeszto.retouch_alaphelyzet(), Some(String::new()));
        assert!(szerkeszto.retouch_visszavonhato());
        assert_eq!(szerkeszto.retouch_folt_visszavonasa(), Some(ujra));
        assert_eq!(szerkeszto.retouch_alaphelyzet(), Some(String::new()));
        assert!(!szerkeszto.retouch_alkalmazasa());
        Ok(())
    }

    #[test]
    fn a_csuszka_megerintese_utan_a_sugar_a_csuszkat_koveti_es_megmarad() -> Result<(), String> {
        let mut szerkeszto = nyitott();
        szerkeszto.retouch_csuszka_allitasa(0.1);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.5)
            .ok_or("folt a kis ecsettel")?;
        // sugár 10 képpont, a 200-as rövidebb oldalhoz mérve 0,05 = 0x0ccd
        assert_eq!(elonezet, "retouch=2,80008000400080000ccd;");
        // újranyitáskor a csúszka és az ecsetméret megmarad, a mentett folt is
        assert!(szerkeszto.retouch_alkalmazasa());
        szerkeszto.retouch_megnyitasa();
        assert_eq!(szerkeszto.retouch_csuszka(), 0.1);
        assert_eq!(szerkeszto.retouch_ecset(), 0.1);
        assert!(szerkeszto.retouch_alkalmazhato());
        Ok(())
    }

    #[test]
    fn a_csuszka_legkisebb_allasa_valodi_nulla_es_a_sugar_a_minimum() -> Result<(), String> {
        let mut szerkeszto = nyitott();
        // a csúszka minimumra húzása nem az induló középállás: az állás és
        // az ecset is nulla marad, a folt sugara a 3 képpontos minimum
        szerkeszto.retouch_csuszka_allitasa(0.0);
        assert_eq!(szerkeszto.retouch_csuszka(), 0.0);
        assert_eq!(szerkeszto.retouch_ecset(), 0.0);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.5)
            .ok_or("folt a legkisebb ecsettel")?;
        // sugár 3 képpont, a 200-as rövidebb oldalhoz mérve 0,015 = 0x03d7
        assert_eq!(elonezet, "retouch=2,800080004000800003d7;");
        // újranyitáskor a nulla állás megmarad, nem ugrik vissza középre
        assert!(szerkeszto.retouch_alkalmazasa());
        szerkeszto.retouch_megnyitasa();
        assert_eq!(szerkeszto.retouch_csuszka(), 0.0);
        assert_eq!(szerkeszto.retouch_ecset(), 0.0);
        Ok(())
    }

    #[test]
    fn tdd965_a_legkisebb_folt_sugara_a_latott_nagyitassal_szamol() -> Result<(), String> {
        let mut szerkeszto = nyitott();
        szerkeszto.retouch_csuszka_allitasa(0.0);
        szerkeszto.retouch_ablak_merete(508.0, 424.0, 0, 280.0);
        // illesztve 0,5, kétszeres nagyítással 1:1: a 3 képpontos minimum 3 forrásképpont
        szerkeszto.retouch_nezet_nagyitas(2.0);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.5)
            .ok_or("folt nagyított nézetben")?;
        assert!(elonezet.ends_with("03d7;"), "sugár 3 képpont: {elonezet}");
        Ok(())
    }

    #[test]
    fn a_legkisebb_ecset_kicsinyitett_nezetben_a_kepernyo_minimumot_adja() -> Result<(), String> {
        // 400x200-as kép, 508x424-es ablak: képterület 200x200, a kép
        // 200x100-ban jelenik meg, nagyítás 0,5, a minimum 6 képpont.
        let mut szerkeszto = nyitott();
        szerkeszto.retouch_csuszka_allitasa(0.0);
        szerkeszto.retouch_ablak_merete(508.0, 424.0, 0, 280.0);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.5)
            .ok_or("folt a legkisebb ecsettel kicsinyítve")?;
        // sugár 6 képpont, a 200-as rövidebb oldalhoz mérve 0,03 = 0x07ae
        assert_eq!(elonezet, "retouch=2,800080004000800007ae;");
        // 708x424-es ablak, 400x200-as képterület: 1:1, minimum 3.
        szerkeszto.retouch_ablak_merete(708.0, 424.0, 0, 280.0);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto
            .retouch_kattintas(0.25, 0.5)
            .ok_or("folt a legkisebb ecsettel 1:1-ben")?;
        assert!(elonezet.ends_with("03d7;"), "sugár 3 képpont: {elonezet}");
        // Vágott kép: a bal fél (200x200) 200x200-as képterületen 1:1,
        // a minimum 3 forrásképpont, nem a vágás arányával nagyobb.
        let mut vagott = Szerkeszto::betolt(0, "crop64=1,000000008000ffff;".to_owned());
        vagott.forras_meret = (400, 200);
        vagott.crop = Some("rect64(000000008000ffff)".to_owned());
        vagott.retouch_megnyitasa();
        vagott.retouch_csuszka_allitasa(0.0);
        vagott.retouch_ablak_merete(508.0, 424.0, 0, 280.0);
        assert_eq!(vagott.retouch_kattintas(0.5, 0.5), None);
        let elonezet = vagott
            .retouch_kattintas(0.25, 0.5)
            .ok_or("folt vágott képen")?;
        assert!(elonezet.ends_with("03d7;"), "sugár 3 képpont: {elonezet}");
        // Magasságra korlátozott nézet: 508x324-es ablak, 200x100-as
        // képterület, a 400x200-as kép 200x100-ban, nagyítás 0,5.
        szerkeszto.retouch_ablak_merete(508.0, 324.0, 0, 280.0);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto.retouch_kattintas(0.25, 0.5).ok_or("folt")?;
        assert!(elonezet.ends_with("07ae;"), "sugár 6 képpont: {elonezet}");
        // Legnagyobb ecset kicsinyítve: sugárkorlát 1,0 (0xffff).
        szerkeszto.retouch_csuszka_allitasa(1.0);
        szerkeszto.retouch_ablak_merete(312.0, 228.0, 0, 280.0);
        assert_eq!(szerkeszto.retouch_kattintas(0.5, 0.5), None);
        let elonezet = szerkeszto.retouch_kattintas(0.25, 0.5).ok_or("folt")?;
        assert!(elonezet.ends_with("ffff;"), "sugárkorlát 1,0: {elonezet}");
        Ok(())
    }
}
