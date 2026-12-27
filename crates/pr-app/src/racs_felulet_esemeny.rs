//! A felület szálának eseménysora: amit a rács, a menük és a párbeszédek a kezelőnek küldenek.

use std::path::PathBuf;

pub(crate) enum FeluletiEsemeny {
    MappaValasztva(usize),
    MappaUtValasztva(String),
    AlbumValasztva(String),
    KepKattintas(usize, bool, bool),
    /// Egy kép kijelölése az útja alapján (kilépés az Időrendből, #380).
    KepUtKijeloles(String),
    /// A mappa első képének kijelölése (kilépés az Időrendből album-nézetben).
    MappaElsoKepe(String),
    BelyegfeliratMod(String),
    MindenKijeloles,
    KijelolesMegforditasa,
    /// Az Esc a könyvtárban.
    KijelolesTorlese,
    CellaMeret(f32),
    PicasaMappakUjratoltese(PathBuf),
    /// Importálás utáni újraolvasás: parancssori gyökérnél az importált célmappát is tölti (#777).
    ImportUtaniUjratoltes(PathBuf, Vec<PathBuf>),
    LeirasSzerkesztve(usize, String),
    CsillagozottakKijelolese,
    /// A rácsból mappára húzott kép (a lenyomott kép és a célmappa, #548).
    AthelyezesKerelem(usize, PathBuf),
    /// Válasz az áthelyezés párbeszédére (`AthelyezesAllapot.valasz`).
    AthelyezesValasz(i32),
    TorlesKesz(Vec<PathBuf>),
    /// Fájl > Áthelyezés új mappába, vagy ugyanez a kép helyi menüjéből; igaz értékkel
    /// Fájl > Új album (#602).
    AthelyezesUjMappaba(bool),
    AtnevezesKerelem,
    /// Mappa > Áthelyezés és a mappa helyi menüinek ugyanilyen pontja (#937).
    MappaAthelyezesKerelem(PathBuf),
    /// Fájl > Kép exportálása mappába, Ctrl+Shift+S vagy a tálca gombja (#738).
    ExportalasKerelem,
    /// Létrehozás > Beállítás háttérképként… (#930).
    HatterkepKerelem,
    /// Válasz a háttérkép megerősítésére.
    HatterkepValasz(bool),
    /// Válasz az exportálás párbeszédére (0: Mégse, 1: Exportálás, 2: Tallózás).
    ExportalasValasz(i32),
    /// Az új mappa ablakának zene `Tallózás…` gombja.
    AthelyezesZeneTallozas,
    /// A Mentés után frissült bélyegképsorok azonnali újrarajzolása (#872).
    SorokValtoztak(Vec<usize>),
    /// Effektus beillesztés vagy visszavonás után frissülő sorok és képek (#943).
    EffektusSorokValtoztak(Vec<usize>, Vec<PathBuf>),
    RejtettKepekKapcsolo,
    RejtettJelszoKezelesKerve,
    RejtettJelszoImport,
    Gyujtemeny(super::super::oldalsav_felulet::gyujtemenyek::GyujtemenyEsemeny),
    RejtettJelszoBekuldes(String),
    RejtettJelszoCsereKerve,
    RejtettJelszoTorlesKerve,
    RejtettJelszoMegse,
    TulajdonsagokKapcsol,
    /// Egy mappába a program új képeket írt: a figyelő olvassa újra (poszter, #929).
    MappaUjraolvasas(PathBuf),
    /// A tálcáról mappára húzott képek felengedése a mutatónál (#967).
    TalcaHuzasVege(Vec<PathBuf>, f32, f32),
    /// A képtálca helyi menüjének vagy album menüjének parancsa a tálca
    /// képeivel (#967): 0 megjelenítés, 3 forgatás jobbra, 4 forgatás
    /// balra, 5 megkeresés a lemezen, 7 tulajdonságok, 8 új album.
    TalcaParancs(i32, Vec<PathBuf>),
}
