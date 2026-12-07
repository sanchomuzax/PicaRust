//! A főablak, a néző és a képtálca gyorsbillentyűinek felületfüggetlen modellje.
//!
//! A mérce az eredeti Picasa (`docs/specs/picasa-gyorsbillentyuk.md`, a rács navigációjára a
//! `picasa-eger-es-kijeloles.md`); ahol a spec hallgat, a futó PicasaPy QML (main `f344ecf32`).
//! A modell csak adat és feloldás; a felület (Slint) bekötése külön feladat. Megerősítő ablak
//! (törlés, projektlap bezárása) nyitva tartása alatt a bekötő nem ad billentyűt a modellnek.
//!
//! Szándékos eltérések a spectől vagy a PicasaPy-tól, tételesen a [`PICASAPY_ELTERESEK`]
//! listában:
//!
//! - a modell a `Delete`-et a nézőben is feloldja a spec 5 „A néző ága” szerint, a PicasaPy ott
//!   tiltja; a bináris a `0x9c9a` parancságát igazolja, de a gyorsítótáblával való kapcsolata a
//!   spec 4.1 szerint nincs meg, és a nézőbeli Delete leütésről nincs élő mérés;
//! - a megnyitott, üres saját albumot a `Delete` nem törli (spec 5), a PicasaPy igen;
//! - a `Shift+Delete` többletkötés nincs bekötve: a 3.3 menürekordtábla és az 5. szakasz nem
//!   rendel hozzá gyorsbillentyűt;
//! - a `Ctrl+9` csak a nézőben él, szövegmező-fókuszban ott sem (a PicasaPy ott is engedi);
//! - a `Ctrl+Shift+P` a spec rács- és nem üres nézet kapuját követi (a PicasaPy tágabb);
//! - a `Ctrl+5` az Időrendből is feloldódik, az `F11` ott nem él (PicasaPy);
//! - az `F5` mappafrissítési kérés, a lemez újraolvasásáról a bekötő dönt;
//! - a projektlapon nincs műveleti cél, és a rácshoz kötött parancsok sem élnek;
//! - a PicasaPy-val szemben kijelölés nélkül sem a `Ctrl+3`, sem az `Alt+Enter` nem old fel, az
//!   `Alt+Enter` viszont a nézőben is él; a nézőben nincs `Enter`-kötés, kép nélküli nézőben
//!   nincs `Ctrl+Enter`;
//! - a `Ctrl+Shift+B` és a `Ctrl+Shift+E` vetítés alatt a rácsban is tiltott;
//! - a képtálca külön felület, a saját kijelölésére csak a helyi menüje billentyűi hatnak.
//!
//! A `Ctrl+3` billentyűre mindig a Nézet menü `SzerkesztesiNezet` parancsa jön (spec 10.3,
//! `0x005e624f`, és 3.3); a Kép menü `KepNezeteSzerkesztese` parancsát billentyűről az `Enter`
//! adja. A projektlapon a lap mögötti könyvtári forrás nem szűr. A nyilak mozgása a rács
//! kijelölésmodelljéé (`kijeloles.rs`), a táblában csak a lapsávval ütköző `Ctrl+Left`
//! szerepel.

#[path = "gyorsbill_elteresek.rs"]
mod elteresek;
#[path = "gyorsbill_tabla.rs"]
mod tabla;

pub use elteresek::{PicasaPyElteres, PICASAPY_ELTERESEK};
pub use tabla::KOTESEK;

/// Az a felület, ahol a billentyűt leütötték.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Felulet {
    /// Könyvtári rács.
    Racs,
    /// Egyetlen kép nézete.
    Nezo,
    /// Másik főablaki felület, például az Időrend.
    Egyeb,
    /// A képtálca kijelölése.
    Talka,
    /// Aktív, nem könyvtári projektlap (PicasaPy `!libraryActive`).
    ProjektlapSav,
}

/// Azok a felületek, ahol egy kötés élhet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hatokor {
    /// Csak a könyvtári rácsban.
    Racs,
    /// Csak az egyképes nézetben.
    Nezo,
    /// A könyvtári rácsban és az egyképes nézetben.
    RacsEsNezo,
    /// A könyvtári rácsban, a projektlapon és más főablaki felületen, például az Időrendben.
    RacsEsEgyeb,
    /// Minden főablakbeli felületen, a projektlapon is; a képtálcán nem (spec 10.13: a lapsáv a
    /// nem saját billentyűit továbbadja).
    Mindenhol,
    /// Csak a képtálcában.
    Talka,
    /// Csak aktív, nem könyvtári projektlapon.
    ProjektlapSav,
}

/// Annak a forrásnak a típusa, amelyből a rács vagy a néző a képeit veszi (spec §4.1 és §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nezettipus {
    /// Lemezmappa: a törlés a fájlt a Lomtárba viszi.
    Mappa,
    /// Saját album, vagy albumként viselkedő belső gyűjtemény, például a Csillagozott fotók
    /// (`ui-audit-context-menus.md` D.8): a törlés csak a bejegyzést veszi ki, a fájl marad.
    Album,
    /// Az Emberek egyik albuma: a törlés a képet a személy albumából veszi ki, a fájl marad.
    EmberekAlbum,
    /// A bal oldali mappalista gyűjteménye (spec §4.1, `0x00733a40`): a helyi menüjében egyetlen
    /// gyorsbillentyű áll, a `Ctrl+Enter` (mappa keresése a lemezen, `0x9cba`). Innen sem
    /// képtörlés, sem fájlkeresés nem oldódik fel.
    Gyujtemeny,
}

/// A kötéstábla egyféle, típusos parancskulcsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParancsAzonosito {
    /// Nézet ▸ jobb oldali fiók váltása (`Ctrl+0`, PicasaPy `toggleRightDrawerShortcut`).
    JobbFiokValtas,
    /// Nézet ▸ bal oldali szerkesztőfiók váltása (`Ctrl+9`).
    BalFiokValtas,
    /// Fájl ▸ Új album.
    UjAlbum,
    /// Fájl ▸ Fájl felvétele.
    FajlHozzaadasa,
    /// Fájl ▸ Importálás forrása.
    Importalas,
    /// Fájl ▸ Megnyitás szerkesztőben.
    FajlSzerkesztobenMegnyitasa,
    /// Fájl vagy csoport átnevezése.
    Atnevezes,
    /// Fájl ▸ Mentés.
    Mentes,
    /// Fájl ▸ Kép exportálása.
    KepExportalasa,
    /// A kép fájljának keresése a lemezen (`cmd 0x9c99`).
    FajlLemezenKeresese,
    /// A `cmd 0x9c9a` lemezmappában: a képfájl a Lomtárba kerül. A tábla ezt csak
    /// [`Nezettipus::Mappa`] nézetben adja ki.
    LemezrolTorles,
    /// A `cmd 0x9c9a` albumban: a kép csak az albumból kerül ki, a fájlt a bekötő nem törölheti.
    EltavolitasAlbumbol,
    /// A `cmd 0x9c9a` Emberek-albumban: a kép csak a személy albumából kerül ki, a fájlt a
    /// bekötő nem törölheti.
    EltavolitasEmberekAlbumbol,
    /// A megnyitott, kép nélküli saját album törlése megerősítés nélkül (PicasaPy #7208).
    UresAlbumTorlese,
    /// Kép ▸ Forgatás jobbra (`cmd 0x9ca2`).
    ForgatasJobbra,
    /// Kép ▸ Forgatás balra (`cmd 0x9ca3`).
    ForgatasBalra,
    /// Fájl ▸ Nyomtatás.
    Nyomtatas,
    /// Fájl ▸ E-mail.
    Email,
    /// Szerkesztés ▸ Kivágás.
    Kivagas,
    /// Szerkesztés ▸ Másolás.
    Masolas,
    /// Szerkesztés ▸ Beillesztés.
    Beillesztes,
    /// A kijelölés összes elemét kijelöli.
    OsszesKijelolese,
    /// Megfordítja a kijelölést.
    KijelolesMegforditasa,
    /// Törli a kijelölést.
    KijelolesTorlese,
    /// Kis indexképekre vált.
    KisIndexkepek,
    /// Normál indexképekre vált.
    NormalIndexkepek,
    /// Nézet ▸ Szerkesztési nézet.
    SzerkesztesiNezet,
    /// Megjeleníti a Címkék panelt.
    CimkekPanel,
    /// Diavetítést indít; a Nézet és a Mappa/Album menü tétele ugyanazon az ágon fut.
    Diavetites,
    /// Nézet ▸ Időrend.
    Idorend,
    /// Mappa vagy Album ▸ Indexképek nyomtatása.
    IndexkepekNyomtatasa,
    /// Mappa ▸ Keresés a lemezen (`cmd 0x9cba`).
    MappaLemezenKeresese,
    /// Kép ▸ Megjelenítés és szerkesztés.
    KepNezeteSzerkesztese,
    /// A kijelölést a jelenlegi mappa első képére szűkíti (`Home`, `0x00718880`).
    ElsoKepKijelolese,
    /// A kijelölést a jelenlegi mappa utolsó képére szűkíti (`End`, `0x00718930`).
    UtolsoKepKijelolese,
    /// A horgonytól a mappa elejéig jelöl ki (`Shift+Home`).
    KijelolesBovitesAMappaElejeig,
    /// A horgonytól a mappa végéig jelöl ki, horgony nélkül az egész mappát (`Shift+End`).
    KijelolesBovitesAMappaVegeig,
    /// A könyvtár legelejére görget (`Ctrl+Home`, `0x0076a2f0`).
    GorgetesAKonyvtarElejere,
    /// Az utolsó mappához görget (`Ctrl+End`).
    GorgetesAzUtolsoMappahoz,
    /// A rács kijelölésének mozgatása az előző képre (`Ctrl+Left`).
    ElozoKepKijelolese,
    /// Előző projektlap aktiválása.
    ProjektlapElozo,
    /// Következő projektlap aktiválása.
    ProjektlapKovetkezo,
    /// Aktív projektlap bezárásának kérése.
    ProjektlapBezarasa,
    /// Kép ▸ Tulajdonságok.
    Tulajdonsagok,
    /// Súgó ▸ Tartalom és tárgymutató.
    Sugo,
    /// Váltja a kijelölt képek csillagállapotát.
    CsillagAllapotValtas,
    /// A keresőgomb parancsa.
    Keresogomb,
    /// Kéri az aktuális mappa frissítését.
    MappaFrissites,
    /// Elindítja a másodpéldányok keresését.
    MasodpeldanyKereses,
    /// Hasonló képek keresése (`searchoptions/loadsim`, `Ctrl+F7`).
    HasonloKepKeresese,
    /// A hasonlósági keresés mintájának törlése (`searchoptions/clearsim`, `Ctrl+F8`).
    HasonlosagMintaTorlese,
    /// Fekete-fehér effektus alkalmazása a műveleti célra.
    FeketeFeherEffektus,
    /// Automatikus képjavítás alkalmazása a műveleti célra.
    AutomatikusJavitas,
    /// Vízszintes tükrözés.
    VizszintesTukrozes,
    /// Függőleges tükrözés.
    FuggolegesTukrozes,
    /// A főablak teljes képernyős módjának váltása.
    TeljesKepernyoValtas,
    /// A `0x005c9b00` Shiftes lemezága Lomtár nélkül, véglegesen töröl. A spec nem ad hozzá
    /// billentyűkötést, ezért a modell gyorsbillentyű-táblája nem adja ki.
    VeglegesTorles,
    /// Súgó ▸ Témasúgó (`Shift+F1`, PicasaPy-kötés).
    Temasugo,
    /// Visszatérés a nézőből a könyvtárhoz (`Esc`).
    VisszateresAKonyvtarba,
    /// A képtálcán kijelölt képek megtartása (`Ctrl+H`).
    KijelolesMegtartasa,
    /// A kijelölt képek geocímkézését kéri.
    Geocimkezes,
}

/// Az állapot, amelyben a billentyűleütést fel kell oldani.
///
/// Szándékosan nincs `Default` értéke: a nézettípust a bekötőnek meg kell adnia, mert tőle
/// függ, hogy a törlés a lemezt érinti-e.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allapot {
    /// Az aktuális felület.
    pub felulet: Felulet,
    /// A rács vagy a néző képforrásának típusa.
    pub nezettipus: Nezettipus,
    /// Igaz, ha szövegszerkesztő mező kapta a fókuszt.
    pub szovegmezo_fokuszban: bool,
    /// Igaz, ha a keresőmező kapta a fókuszt.
    pub keresomezo_fokuszban: bool,
    /// Igaz, ha aktív keresés van.
    pub kereses_aktiv: bool,
    /// Igaz, ha diavetítés fut.
    pub diavetites_fut: bool,
    /// Igaz, ha a könyvtár lapja az aktív, nem egy projektlap (PicasaPy
    /// `DocumentTabStrip.libraryActive`).
    pub aktiv_konyvtari_mappa: bool,
    /// Igaz, ha van nyitott projektlap (PicasaPy `DocumentTabStrip.hasProjectTabs`, az
    /// eredetiben a lapsáv kezelője csak nem nulla `[panel+0xccc]` mellett fut). A lapváltó
    /// billentyűk ettől függnek, nem attól, hogy melyik lap az aktív.
    pub van_nyitott_projektlap: bool,
    /// Igaz, ha az aktuális mappa útvonala nem üres. Az album- és a személynézet az előző
    /// mappát megtartja (PicasaPy `currentFolder`).
    pub aktualis_mappa_utvonala_nem_ures: bool,
    /// A rácsban kijelölt sorok száma.
    pub kijelolt_sorok: usize,
    /// Igaz, ha az aktuális mappa vagy album nem tartalmaz képet.
    pub aktualis_nezet_ures: bool,
    /// Igaz, ha a nézőben van aktuális kép. A néző képhez kötött billentyűi erre vonatkoznak,
    /// nem a rácsbeli kijelölésre.
    pub nezoben_aktualis_kep: bool,
    /// Igaz, ha a megnyitott saját albumnak nincs képe. A specifikáció tiltja a Delete-et
    /// kijelölés nélkül, ezért ez a PicasaPy-eltérés nem szerepel a kötéstáblában.
    pub megnyitott_sajat_album_ures: bool,
    /// Igaz, ha a műveleti cél (a kijelölés, nézőben az aktuális kép) legalább egy képének van
    /// mentetlen szerkesztése (PicasaPy `muveletiCelbanVanMentetlenSzerkesztes`).
    pub mentetlen_szerkesztes_a_celban: bool,
    /// Igaz, ha a mostani nézet és a vágólap tartalma mellett lehet beilleszteni (PicasaPy
    /// `vagolapBeillesztesEngedelyezett`; a nézőbeli tiltást a hatókör adja).
    pub beillesztes_engedelyezett: bool,
    /// Igaz, ha a képtálcán van kijelölt kép. A képtálca billentyűi (spec §4.1 `0x00732ee0`)
    /// erre vonatkoznak, nem a rácsbeli kijelölésre.
    pub talcaban_van_kijeloles: bool,
}

/// A gyorsbillentyű és a parancs, hatókör, nézettípus, tiltás, valamint forrás kapcsolata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kotes {
    /// A billentyű megjelenített alakja.
    pub billentyu: &'static str,
    /// A művelet egységes, típusos azonosítója.
    pub parancsazonosito: ParancsAzonosito,
    /// A felületek, ahol a kötés él.
    pub hatokor: Hatokor,
    /// A nézettípusok, amelyekben a kötés él; a projektlapon a forrás nem számít.
    pub nezettipusok: &'static [Nezettipus],
    /// A feloldást tiltó állapot.
    pub tiltasi_feltetel: TiltoFeltetel,
    /// Azok a menütételek, amelyek ezt a parancsot ezzel a billentyűvel írják ki.
    pub menutetelek: &'static [&'static str],
    /// A specifikációs és bináris forráshivatkozás.
    pub forras: &'static str,
}

/// A kötéshez tartozó tiltási szabály.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltoFeltetel {
    /// Nem könyvtári rács vagy szövegmező-fókusz.
    Konyvtari,
    /// Könyvtári rács szövegfókusz nélkül, legalább egy kijelölt képpel.
    Kijeloles,
    /// Szövegfókusz vagy üres mappa/album.
    NemUresNezet,
    /// Szövegfókusz vagy üres mappa/album, bármely felületen.
    MindenholNemUresNezet,
    /// Mint a `Konyvtari`, és diavetítés alatt is tiltott.
    KonyvtariDiavetitesNelkul,
    /// Nem könyvtári rács, szövegmező-fókusz vagy nincs frissíthető mappa.
    AktivMappa,
    /// Szövegmező-fókusz, vagy nincs célkép: a rácsban nincs kijelölt sor, a nézőben nincs
    /// aktuális kép, a képtálcán nincs kijelölés.
    KepCel,
    /// Mint a `KepCel`, és diavetítés alatt is tiltott.
    KepCelVetitesNelkul,
    /// Szövegmező-fókusz, üres mappaútvonal, vagy kijelölt kép (kivéve a mappalista
    /// gyűjteményét, ahol képkijelölés nem számít).
    MappaCel,
    /// Szövegmező-fókusz vagy diavetítés.
    MindenholDiavetitesNelkul,
    /// Szövegmező-fókusz.
    MindenholSzovegNelkul,
    /// Könyvtári kötés; keresőmező-fókuszban csak aktív keresés mellett engedélyezett.
    KeresesiKivetel,
    /// A PicasaPy üresalbumos Delete-ágának feltétele; a specifikáció miatt nincs aktív kötése.
    UresSajatAlbum,
    /// Szövegmező-fókusz, nincs célkép, vagy a célban nincs mentetlen szerkesztés.
    MentetlenSzerkesztes,
    /// Nem könyvtári rács, szövegmező-fókusz, vagy a nézet és a vágólap mellett nem lehet
    /// beilleszteni.
    BeillesztesiKapu,
    /// Nem a képtálca, szövegfókusz, vagy nincs kijelölés a képtálcán.
    TalcaiKijeloles,
    /// Mint a `NemUresNezet`, és nyitott projektlapnál is tiltott.
    NemUresNezetProjektlapNelkul,
    /// Szövegmező-fókusz, vagy nincs nyitott projektlap.
    NyitottProjektlap,
    /// Mint a `NyitottProjektlap`, és aktív könyvtárlapnál is tiltott.
    AktivProjektlap,
}

fn konyvtari_engedelyezes(allapot: Allapot) -> bool {
    allapot.felulet == Felulet::Racs && !allapot.szovegmezo_fokuszban
}

fn van_celkep(allapot: Allapot) -> bool {
    match allapot.felulet {
        Felulet::Racs => allapot.kijelolt_sorok > 0,
        Felulet::Nezo => allapot.nezoben_aktualis_kep,
        Felulet::Talka => allapot.talcaban_van_kijeloles,
        Felulet::Egyeb | Felulet::ProjektlapSav => false,
    }
}

fn hatokorben(hatokor: Hatokor, felulet: Felulet) -> bool {
    match hatokor {
        Hatokor::Racs => felulet == Felulet::Racs,
        Hatokor::Nezo => felulet == Felulet::Nezo,
        Hatokor::RacsEsNezo => matches!(felulet, Felulet::Racs | Felulet::Nezo),
        Hatokor::RacsEsEgyeb => matches!(
            felulet,
            Felulet::Racs | Felulet::Egyeb | Felulet::ProjektlapSav
        ),
        Hatokor::Mindenhol => felulet != Felulet::Talka,
        Hatokor::Talka => felulet == Felulet::Talka,
        Hatokor::ProjektlapSav => felulet == Felulet::ProjektlapSav,
    }
}

fn kotes_engedelyezett(kotes: &Kotes, allapot: Allapot) -> bool {
    // Spec 10.13: a projektlapon a lapsáv a saját billentyűit kezeli, a többit továbbadja; a lap
    // mögött álló könyvtári forrás egyiket sem szűri.
    let forras_illik = allapot.felulet == Felulet::ProjektlapSav
        || kotes.nezettipusok.contains(&allapot.nezettipus);
    hatokorben(kotes.hatokor, allapot.felulet)
        && forras_illik
        && feltetel_teljesul(kotes.tiltasi_feltetel, allapot)
}

fn feltetel_teljesul(feltetel: TiltoFeltetel, allapot: Allapot) -> bool {
    let nincs_szovegmezo = !allapot.szovegmezo_fokuszban;
    match feltetel {
        TiltoFeltetel::Konyvtari => konyvtari_engedelyezes(allapot),
        TiltoFeltetel::Kijeloles => konyvtari_engedelyezes(allapot) && allapot.kijelolt_sorok > 0,
        TiltoFeltetel::NemUresNezet => {
            konyvtari_engedelyezes(allapot) && !allapot.aktualis_nezet_ures
        }
        TiltoFeltetel::MindenholNemUresNezet => nincs_szovegmezo && !allapot.aktualis_nezet_ures,
        TiltoFeltetel::KonyvtariDiavetitesNelkul => {
            konyvtari_engedelyezes(allapot) && !allapot.diavetites_fut
        }
        TiltoFeltetel::AktivMappa => {
            konyvtari_engedelyezes(allapot)
                && allapot.aktiv_konyvtari_mappa
                && allapot.aktualis_mappa_utvonala_nem_ures
        }
        TiltoFeltetel::KepCel => nincs_szovegmezo && van_celkep(allapot),
        TiltoFeltetel::KepCelVetitesNelkul => {
            nincs_szovegmezo && !allapot.diavetites_fut && van_celkep(allapot)
        }
        TiltoFeltetel::MappaCel => {
            nincs_szovegmezo
                && allapot.aktualis_mappa_utvonala_nem_ures
                && (allapot.nezettipus == Nezettipus::Gyujtemeny || !van_celkep(allapot))
        }
        TiltoFeltetel::MindenholDiavetitesNelkul => nincs_szovegmezo && !allapot.diavetites_fut,
        TiltoFeltetel::MindenholSzovegNelkul => nincs_szovegmezo,
        TiltoFeltetel::KeresesiKivetel => {
            konyvtari_engedelyezes(allapot)
                || (allapot.felulet == Felulet::Racs
                    && allapot.szovegmezo_fokuszban
                    && allapot.keresomezo_fokuszban
                    && allapot.kereses_aktiv)
        }
        TiltoFeltetel::UresSajatAlbum => {
            nincs_szovegmezo && allapot.megnyitott_sajat_album_ures && allapot.kijelolt_sorok == 0
        }
        TiltoFeltetel::MentetlenSzerkesztes => {
            nincs_szovegmezo && van_celkep(allapot) && allapot.mentetlen_szerkesztes_a_celban
        }
        TiltoFeltetel::BeillesztesiKapu => {
            konyvtari_engedelyezes(allapot) && allapot.beillesztes_engedelyezett
        }
        TiltoFeltetel::TalcaiKijeloles => {
            allapot.felulet == Felulet::Talka && nincs_szovegmezo && allapot.talcaban_van_kijeloles
        }
        TiltoFeltetel::NemUresNezetProjektlapNelkul => {
            konyvtari_engedelyezes(allapot)
                && !allapot.aktualis_nezet_ures
                && !allapot.van_nyitott_projektlap
        }
        TiltoFeltetel::NyitottProjektlap => nincs_szovegmezo && allapot.van_nyitott_projektlap,
        TiltoFeltetel::AktivProjektlap => {
            nincs_szovegmezo && allapot.van_nyitott_projektlap && !allapot.aktiv_konyvtari_mappa
        }
    }
}

/// A tábla egyetlen engedélyezett kötése a billentyűre; ha kettő is illeszkedik, egyik sem, a
/// `Ctrl+3` menürekord-párját kivéve ([`ctrl3_nezet_menu_rekordja`]).
fn egyetlen_engedelyezett<'a>(
    kotesek: &'a [Kotes],
    billentyu: &str,
    allapot: Allapot,
) -> Option<&'a Kotes> {
    let mut talalatok = kotesek
        .iter()
        .filter(|kotes| kotes.billentyu == billentyu && kotes_engedelyezett(kotes, allapot));
    let elso = talalatok.next()?;
    let Some(masodik) = talalatok.next() else {
        return Some(elso);
    };
    if talalatok.next().is_some() {
        return None;
    }
    ctrl3_nezet_menu_rekordja(billentyu, elso, masodik)
}

/// A `Ctrl+3`-at a Nézet és a Kép menü rekordja is kiírja. A billentyű útja a `thumbui/fullview`
/// (spec 10.3, `0x005e624f`), ezért a Nézet menü rekordja jön, a tábla sorrendjétől függetlenül.
/// Más kötéspárra nincs találat.
fn ctrl3_nezet_menu_rekordja<'a>(
    billentyu: &str,
    elso: &'a Kotes,
    masodik: &'a Kotes,
) -> Option<&'a Kotes> {
    use ParancsAzonosito::{KepNezeteSzerkesztese, SzerkesztesiNezet};
    match (billentyu, elso.parancsazonosito, masodik.parancsazonosito) {
        ("Ctrl+3", SzerkesztesiNezet, KepNezeteSzerkesztese) => Some(elso),
        ("Ctrl+3", KepNezeteSzerkesztese, SzerkesztesiNezet) => Some(masodik),
        _ => None,
    }
}

/// A billentyű feloldása az aktuális felület és állapot szerint.
pub fn felold(billentyu: &str, allapot: Allapot) -> Option<&'static Kotes> {
    let kanonikus = match billentyu {
        "Return" => "Enter",
        "Ctrl+Return" => "Ctrl+Enter",
        "Alt+Return" => "Alt+Enter",
        _ => billentyu,
    };
    egyetlen_engedelyezett(KOTESEK, kanonikus, allapot)
}

#[cfg(test)]
#[path = "gyorsbill_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "gyorsbill_menu_tesztek.rs"]
mod menu_tesztek;

#[cfg(test)]
#[path = "gyorsbill_kapu_tesztek.rs"]
mod kapu_tesztek;

#[cfg(test)]
#[path = "gyorsbill_spec_tesztek.rs"]
mod spec_tesztek;

#[cfg(test)]
#[path = "gyorsbill_nezo_tesztek.rs"]
mod nezo_tesztek;

#[cfg(test)]
#[path = "gyorsbill_torles_tesztek.rs"]
mod torles_tesztek;

#[cfg(test)]
#[path = "gyorsbill_navigacio_tesztek.rs"]
mod navigacio_tesztek;

#[cfg(test)]
#[path = "gyorsbill_leltar_tesztek.rs"]
mod leltar_tesztek;

#[cfg(test)]
#[path = "gyorsbill_elteres_tesztek.rs"]
mod elteres_tesztek;

#[cfg(test)]
#[path = "gyorsbill_picasapy_kapu_tesztek.rs"]
mod picasapy_kapu_tesztek;
