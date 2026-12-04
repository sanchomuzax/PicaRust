"""A `file:` célutak, a hibasorok névbontása és a tizedesjegyek mérése (#302).

A `fajlmuveletek_meres.py` hívja, önállóan nem fut. A Windows-sorok Linuxon úgy
mérhetők, hogy a PicasaPy platformfogantyúja `win32`-t ad, a `Path` helyén pedig
`PureWindowsPath` áll. A mappaválasztós Windows-soroknál a mérő végzi el a
`\\` -> `/` cserét, amelyet Windowson a `QUrl.fromLocalFile` maga tesz meg.
"""

from __future__ import annotations

import sys
import unicodedata
from collections.abc import Callable
from pathlib import PurePosixPath, PureWindowsPath

#: `(név, bemenet, windows)`: a PicasaPy `formatting.to_local_path` bemenetei.
URL_ESETEK: tuple[tuple[str, str, bool], ...] = (
    ("url_sima", "file:///cel/mappa", False),
    ("url_szokoz_kodolt", "file:///cel%20mappa", False),
    ("url_szokoz_szo_szerint", "file:///cel mappa", False),
    ("url_kettoskereszt_kodolt", "file:///cel%23mappa", False),
    ("url_kettoskereszt_toredek", "file:///cel#mappa", False),
    ("url_szazalek_kodolt", "file:///cel%25mappa", False),
    ("url_szazalek_csonka", "file:///cel%mappa", False),
    ("url_szazalek_csonka_es_ervenyes", "file:///a%20b%", False),
    ("url_szazalek_ketszeres", "file:///cel%2520mappa", False),
    ("url_ekezetes_kodolt", "file:///k%C3%A9pek/%c5%90sz", False),
    ("url_ekezetes_szo_szerint", "file:///képek/Ősz", False),
    ("url_negybajtos", "file:///a%F0%9F%98%80b", False),
    ("url_hibas_utf8", "file:///a%FFb", False),
    ("url_csonka_utf8", "file:///a%E2%82x", False),
    ("url_tulhosszu_utf8", "file:///a%C0%AFb", False),
    ("url_potpar_utf8", "file:///a%ED%A0%80b", False),
    ("url_nem_karakter", "file:///a%EF%BF%BFb%EF%B7%90", False),
    ("url_vegyes_utf8", "file:///%C3%C3%A9x%A9", False),
    ("url_kerdojel_lekerdezes", "file:///cel?mappa", False),
    ("url_kerdojel_kodolt", "file:///cel%3Fmappa", False),
    ("url_lekerdezes_hibas_szazalek", "file:///a%20b?q=%", False),
    ("url_perjel_kodolt", "file:///cel%2Fmappa", False),
    ("url_hatraperjel_kodolt", "file:///cel%5Cmappa", False),
    ("url_pontok_es_zaroperjel", "file:///cel/./a/../b///", False),
    ("url_gyoker", "file:///", False),
    ("url_ures", "file://", False),
    ("url_egy_perjel", "file:/cel/mappa", False),
    ("url_relativ", "file:cel/mappa", False),
    ("url_unc", "file://szerver/megosztas", False),
    ("url_unc_nagybetus", "file://Szerver/Megosztas%20A", False),
    ("url_unc_negy_perjel", "file:////Szerver/Megosztas", False),
    ("url_unc_kapu_felhasznalo", "file://u:p@Szerver:445/Meg", False),
    ("url_unc_kodolt_nev", "file://%73zerver/Meg", False),
    ("url_unc_ervenytelen_nev", "file://sze%20rver/megosztas", False),
    ("url_unc_kotojeles_cimke", "file://a-.b/megosztas", False),
    ("url_kornyezo_szokoz", "  file:///cel%20mappa  ", False),
    ("nem_url_szazalek", "/cel%20mappa", False),
    ("nem_url_nagybetus_sema", "FILE:///cel", False),
    ("helyi_zaroperjel", "/cel/./mappa//", False),
    ("win_meghajto", "file:///C:/cel/mappa", True),
    ("win_meghajto_gyoker", "file:///C:/", True),
    ("win_meghajto_magaban", "file:///C:", True),
    ("win_meghajto_kodolt", "file:///c%3A/Fot%C3%B3k%20%231", True),
    ("win_meghajto_kerdojel", "file:///C:/a%3Fb", True),
    ("win_meghajto_nelkul", "file:///cel/mappa", True),
    ("win_unc", "file://szerver/megosztas", True),
    ("win_unc_mappa", "file://Szerver/Megosztas/Almappa%20%C3%A9/", True),
    ("win_unc_negy_perjel", "file:////wsl$/Ubuntu", True),
    ("win_helyi", "C:\\cel\\.\\mappa\\", True),
    ("win_helyi_perjeles", "c:/cel//mappa", True),
    ("win_helyi_unc", "\\\\Szerver\\Megosztas", True),
    ("win_helyi_meghajto_relativ", ".\\C:\\x", True),
)

#: `(név, helyi mappa, windows)`: a mappaválasztóban kijelölt célmappák.
MAPPA_ESETEK: tuple[tuple[str, str, bool], ...] = (
    ("mappa_sima", "/cel/mappa", False),
    ("mappa_szokoz", "/cel mappa", False),
    ("mappa_kettoskereszt", "/cel #1", False),
    ("mappa_szazalek", "/100% kész", False),
    ("mappa_szazalek_hexa", "/cel%20mappa", False),
    ("mappa_ekezetes", "/képek/Árvíztűrő tükörfúrógép", False),
    ("mappa_kodolt_jelek", "/a?b[c]{d}|e^f`g\"h<i>j\\k", False),
    ("mappa_szo_szerinti_jelek", "/a!$&'()*+,;=:@~-._b", False),
    ("mappa_vezerlo", "/a\tb\x7fc", False),
    ("mappa_zaroperjel", "/cel/", False),
    ("mappa_unc", "//Szerver/Megosztás A", False),
    ("mappa_unc_gyoker", "//NAS", False),
    ("mappa_unc_ervenytelen_nev", "//wsl$/Ubuntu #1", False),
    ("mappa_unc_kotojeles_cimke", "//a-.b/Meg", False),
    ("win_mappa_meghajto", "C:\\Fotók\\Nyár #1", True),
    ("win_mappa_szazalek", "C:\\100% [kész]", True),
    ("win_mappa_unc", "\\\\Szerver\\Megosztás\\A b", True),
    ("win_mappa_perjeles", "c:/cel/mappa", True),
)

#: `(név, forrásút, windows)`: a hibaösszegzés névbontásának esetei.
HIBA_NEV_ESETEK: tuple[tuple[str, str, bool], ...] = (
    ("posix_sima", "/a/rossz.jpg", False),
    ("posix_hatraperjel_a_nevben", "/a/b\\c.jpg", False),
    ("posix_windows_alaku", "C:\\src\\kep.jpg", False),
    ("posix_zaroperjel_es_pont", "/a/mappa/./", False),
    ("win_hatraperjel", "C:\\src\\rossz.jpg", True),
    ("win_vegyes_elvalaszto", "C:\\src/al\\kep.jpg", True),
    ("win_unc", "\\\\szerver\\megosztas\\unc.jpg", True),
    ("win_meghajto_relativ", "C:kep.jpg", True),
    ("win_zaroperjel_es_pont", "C:\\a\\mappa\\.\\", True),
)


def _csereld_platformot(modul, windows: bool, fn: Callable[[], str]) -> str:
    """A modul `Path`-ja és platformfogantyúja a kért rendszerre cserélve futtat."""
    eredeti_path = modul.Path
    eredeti_plat = getattr(modul, "_platform", None)
    modul.Path = PureWindowsPath if windows else PurePosixPath
    if eredeti_plat is not None:
        modul._platform = lambda: "win32" if windows else "linux"
    try:
        return fn()
    finally:
        modul.Path = eredeti_path
        if eredeti_plat is not None:
            modul._platform = eredeti_plat


def _helyi_ut(bemenet: str, windows: bool) -> str:
    from picasapy.app import formatting

    return _csereld_platformot(formatting, windows, lambda: formatting.to_local_path(bemenet))


def mer_mappavalaszto(
    obj, szoveg_torzs: Callable
) -> list[tuple[str, str, bool, str, str, str]]:
    """A valódi mappaválasztó -> `moveConfirmDialog` út mérése egy betöltött QML-en.

    Visszaad: `(név, helyi, windows, átadott URL, megerősítő szöveg, feloldott út)`.
    """
    from PySide6.QtCore import QMetaObject, QObject, QUrl

    valaszto = obj.findChild(QObject, "moveFolderDialog")
    megerosito = obj.findChild(QObject, "moveConfirmDialog")
    # A FolderDialog az első megnyitásig eldobja a `selectedFolder` beállítását.
    QMetaObject.invokeMethod(valaszto, "open")
    QMetaObject.invokeMethod(valaszto, "close")
    eredmeny = []
    for nev, helyi, windows in MAPPA_ESETEK:
        qt_ut = helyi.replace("\\", "/") if windows else helyi
        valaszto.setProperty("paths", ["/src/a.jpg"])
        valaszto.setProperty("selectedFolder", QUrl.fromLocalFile(qt_ut))
        megerosito.setProperty("dest", "")
        QMetaObject.invokeMethod(valaszto, "accepted")
        atadott = megerosito.property("dest")
        if not atadott:
            raise RuntimeError(f"A mappaválasztó nem adta tovább a célt: {nev}")
        szoveg = szoveg_torzs(megerosito)
        QMetaObject.invokeMethod(megerosito, "close")
        eredmeny.append((nev, helyi, windows, atadott, szoveg, _helyi_ut(atadott, windows)))
    return eredmeny


def _mer_hibanevek() -> list[tuple[str, str, bool, str]]:
    from picasapy.app import fileops_controller
    from picasapy.fileops.batch import BatchResult

    eredmeny = []
    for nev, ut, windows in HIBA_NEV_ESETEK:
        koteg = BatchResult(failed=((ut, "oka"),))
        sor = _csereld_platformot(
            fileops_controller,
            windows,
            lambda koteg=koteg: fileops_controller._first_failure_reason(koteg),
        )
        eredmeny.append((nev, ut, windows, sor))
    return eredmeny


def _mer_tizedes_tartomanyok() -> list[tuple[int, int]]:
    """A `str.isdecimal()` szerint tizedesjegy kódpontok összefüggő tartományai."""
    tartomanyok: list[tuple[int, int]] = []
    for kod in range(sys.maxunicode + 1):
        if not chr(kod).isdecimal():
            continue
        if tartomanyok and tartomanyok[-1][1] == kod - 1:
            tartomanyok[-1] = (tartomanyok[-1][0], kod)
        else:
            tartomanyok.append((kod, kod))
    return tartomanyok


def tabla_sorok(
    mappa_angol: list, mappa_magyar: list, szoveg: Callable[[str], str]
) -> list[str]:
    """A mért `file:` utak, hibanevek és tizedesjegyek Rust-táblái."""

    def logikai(ertek: bool) -> str:
        return "true" if ertek else "false"

    sorok = [
        "pub struct UrlHelyiMinta {",
        "    pub nev: &'static str,",
        "    pub bemenet: &'static str,",
        "    pub windows: bool,",
        "    pub helyi: &'static str,",
        "}",
        "",
        "pub struct MappaValasztoMinta {",
        "    pub nev: &'static str,",
        "    pub helyi: &'static str,",
        "    pub windows: bool,",
        "    pub url: &'static str,",
        "    pub uzenet_angol: &'static str,",
        "    pub uzenet_magyar: &'static str,",
        "    pub feloldott: &'static str,",
        "}",
        "",
        "pub struct HibaNevMinta {",
        "    pub nev: &'static str,",
        "    pub ut: &'static str,",
        "    pub windows: bool,",
        "    pub hibaok: &'static str,",
        "}",
        "",
        "#[rustfmt::skip]",
        "pub const URL_HELYI_MINTAK: &[UrlHelyiMinta] = &[",
    ]
    for nev, bemenet, windows in URL_ESETEK:
        sorok.append(
            f"    UrlHelyiMinta {{ nev: {szoveg(nev)}, bemenet: {szoveg(bemenet)}, "
            f"windows: {logikai(windows)}, helyi: {szoveg(_helyi_ut(bemenet, windows))} }},"
        )
    sorok += ["];", "", "#[rustfmt::skip]"]
    sorok.append("pub const MAPPA_VALASZTO_MINTAK: &[MappaValasztoMinta] = &[")
    for angol, magyar in zip(mappa_angol, mappa_magyar, strict=True):
        nev, helyi, windows, url, uzenet_angol, feloldott = angol
        sorok.append(
            f"    MappaValasztoMinta {{ nev: {szoveg(nev)}, helyi: {szoveg(helyi)}, "
            f"windows: {logikai(windows)}, url: {szoveg(url)}, "
            f"uzenet_angol: {szoveg(uzenet_angol)}, uzenet_magyar: {szoveg(magyar[4])}, "
            f"feloldott: {szoveg(feloldott)} }},"
        )
    sorok += ["];", "", "#[rustfmt::skip]"]
    sorok.append("pub const HIBA_NEV_MINTAK: &[HibaNevMinta] = &[")
    for nev, ut, windows, hibaok in _mer_hibanevek():
        sorok.append(
            f"    HibaNevMinta {{ nev: {szoveg(nev)}, ut: {szoveg(ut)}, "
            f"windows: {logikai(windows)}, hibaok: {szoveg(hibaok)} }},"
        )
    sorok += ["];", ""]
    sorok.append(f"// A mérő Pythonjának Unicode-adatbázisa: {unicodedata.unidata_version}.")
    sorok.append("#[rustfmt::skip]")
    sorok.append("pub const TIZEDES_TARTOMANYOK: &[(u32, u32)] = &[")
    sorok.extend(f"    (0x{a:04X}, 0x{b:04X})," for a, b in _mer_tizedes_tartomanyok())
    sorok += ["];", ""]
    return sorok
