#!/usr/bin/env python3
"""A PicasaPy első indítási mappalistáinak futtatott mérése.

A mérést Python 3.12.12 készíti. Az `expanduser`, `is_dir` és `iterdir`
hívásokat a `MertUt` helyettesítő kezeli, valódi fájlrendszert nem olvas.

A PicasaPy forráskönyvtárát a --picasapy-src kapcsolóval kell megadni.
A könyvtár- és csatolási adatokat memóriában hamisítja, valódi lemezt nem
jár be. A beállításlista oda-vissza írása kizárólag a munkafa .tmp mappájába
történik.
"""

from __future__ import annotations

import argparse
import json
import ntpath
import os
import sys
import tempfile
import types
from contextlib import ExitStack
from pathlib import PurePosixPath, PureWindowsPath, Path
from unittest.mock import patch

sys.dont_write_bytecode = True
from ntpath_meres_284 import ntpath_meresi_forras


class MertUt:
    """Kis Path-helyettesítő, amely csak előre megadott mappákat ismer."""

    windows = False
    letezo_mappak: set[str] = set()
    gyerekek: dict[str, tuple[str, ...]] = {}
    home_nevek: dict[str, str] = {}

    def __init__(self, ertek: str | MertUt) -> None:
        nyers = ertek.ertek if isinstance(ertek, MertUt) else str(ertek)
        tipus = PureWindowsPath if self.windows else PurePosixPath
        self.ertek = str(tipus(nyers))

    @property
    def name(self) -> str:
        tipus = PureWindowsPath if self.windows else PurePosixPath
        return tipus(self.ertek).name

    def __truediv__(self, elem: str) -> MertUt:
        tipus = PureWindowsPath if self.windows else PurePosixPath
        return MertUt(str(tipus(self.ertek) / str(elem)))

    def __str__(self) -> str:
        return self.ertek

    def is_absolute(self) -> bool:
        tipus = PureWindowsPath if self.windows else PurePosixPath
        return tipus(self.ertek).is_absolute()

    def expanduser(self) -> MertUt:
        if not self.ertek.startswith("~"):
            return self
        if self.windows:
            kibontott = ntpath.expanduser(self.ertek)
            if kibontott == self.ertek:
                raise RuntimeError("Could not determine home directory.")
            return MertUt(kibontott)
        hatarolo = "/" if not self.windows else "/\\"
        vege = next(
            (index for index in range(1, len(self.ertek)) if self.ertek[index] in hatarolo),
            len(self.ertek),
        )
        nev = self.ertek[1:vege]
        maradek = self.ertek[vege:].lstrip(hatarolo)
        if not nev:
            home = os.environ.get("USERPROFILE" if self.windows else "HOME", "")
        else:
            home = self.home_nevek.get(nev, "")
        if not home:
            raise RuntimeError("Could not determine home directory.")
        tipus = PureWindowsPath if self.windows else PurePosixPath
        return MertUt(str(tipus(home) / maradek))

    def is_dir(self) -> bool:
        return self.ertek in self.letezo_mappak

    def iterdir(self):
        if self.ertek not in self.gyerekek:
            raise FileNotFoundError(self.ertek)
        return iter(MertUt(elem) for elem in self.gyerekek[self.ertek])


def rust_szoveg(ertek: str) -> str:
    return json.dumps(ertek, ensure_ascii=False)


def rust_bool(ertek: bool) -> str:
    return "true" if ertek else "false"


def rust_option(ertek, atalakit=lambda ertek: str(ertek)) -> str:
    return "None" if ertek is None else f"Some({atalakit(ertek)})"


def tabla_forras(
    mintak,
    hibak,
    inditasi_mintak,
    kihagyas_mintak,
    beallitas_kulcs: str,
    beallitas_ertek: str,
) -> bytes:
    sorok = [
        "// A táblát a meres_elso_inditas.py futtatott PicasaPy-kimenetből írta.",
        f"pub const PICASAPY_KIHAGYAS_BEALLITAS_KULCSA: &str = {rust_szoveg(beallitas_kulcs)};",
        f"pub const PICASAPY_KIHAGYAS_BEALLITAS_ERTEKE: &str = {rust_szoveg(beallitas_ertek)};",
        "pub const PICASAPY_KIHAGYAS_MERESI_MINTAK: &[(&str, Option<&str>, bool)] = &[",
    ]
    for nev, bemenet, kihagyas in kihagyas_mintak:
        sorok.append(
            f"    ({rust_szoveg(nev)}, {rust_option(bemenet, rust_szoveg)}, "
            f"{rust_bool(kihagyas)}),"
        )
    sorok.extend([
        "];",
        "pub const PICASAPY_MERESI_MINTAK: &[(&str, &[&str])] = &[",
    ])
    for nev, mappak in mintak:
        elemek = [rust_szoveg(mappa) for mappa in mappak]
        egy_sor = f"    ({rust_szoveg(nev)}, &[{', '.join(elemek)}]),"
        if len(egy_sor) <= 70:
            sorok.append(egy_sor)
            continue
        sorok.extend(["    (", f"        {rust_szoveg(nev)},"])
        tomb_egy_sor = f"        &[{', '.join(elemek)}],"
        if len(tomb_egy_sor) <= 60:
            sorok.append(tomb_egy_sor)
        else:
            sorok.append("        &[")
            sorok.extend(f"            {elem}," for elem in elemek)
            sorok.append("        ],")
        sorok.append("    ),")
    sorok.extend(["];", "pub const PICASAPY_KIVETELEK: &[(&str, &str)] = &["])
    for nev, tipus in hibak:
        sor = f"    ({rust_szoveg(nev)}, {rust_szoveg(tipus)}),"
        if len(sor) <= 67:
            sorok.append(sor)
        else:
            sorok.extend([
                "    (",
                f"        {rust_szoveg(nev)},",
                f"        {rust_szoveg(tipus)},",
                "    ),",
            ])
    sorok.extend([
        "];",
        "pub type PicasaPyElsoInditasMeresiMinta = (&'static str, usize, bool, Option<usize>, bool, bool);",
        "pub const PICASAPY_ELSO_IND_MERESI_MINTAK: &[PicasaPyElsoInditasMeresiMinta] = &[",
    ])
    for nev, figyelt, kihagy, telepitesek, kerdes, migracio in inditasi_mintak:
        sor = (
            f"    ({rust_szoveg(nev)}, {figyelt}, {rust_bool(kihagy)}, "
            f"{rust_option(telepitesek)}, {rust_bool(kerdes)}, {rust_bool(migracio)}),"
        )
        if len(sor) <= 67:
            sorok.append(sor)
        else:
            sorok.extend([
                "    (",
                f"        {rust_szoveg(nev)},",
                f"        {figyelt},",
                f"        {rust_bool(kihagy)},",
                f"        {rust_option(telepitesek)},",
                f"        {rust_bool(kerdes)},",
                f"        {rust_bool(migracio)},",
                "    ),",
            ])
    sorok.append("];")
    sorok.extend(ntpath_meresi_forras(rust_szoveg))
    sorok.append("")
    return "\n".join(sorok).encode("utf-8")


def picasapy_modulok(forras: Path):
    sys.path.insert(0, str(forras))
    from picasapy.app import initial_scan
    from picasapy.scanner.watched import read_watched_folders, write_watched_folders

    return initial_scan, read_watched_folders, write_watched_folders


def kornyezet(windows: bool, mappak=(), gyerekek=None, home_nevek=None) -> None:
    MertUt.windows = windows
    tipus = PureWindowsPath if windows else PurePosixPath
    MertUt.letezo_mappak = {str(MertUt(mappa)) for mappa in mappak}
    MertUt.gyerekek = {}
    for szulo, lista in (gyerekek or {}).items():
        szulo_ut = str(MertUt(szulo))
        elemek = []
        for gyerek in lista:
            gyerek_ut = str(MertUt(gyerek))
            if tipus(gyerek_ut).parent != tipus(szulo_ut):
                raise ValueError(f"Nem közvetlen gyerek: {gyerek_ut!r} szülője nem {szulo_ut!r}")
            elemek.append(gyerek_ut)
        MertUt.gyerekek[szulo_ut] = tuple(elemek)
    MertUt.home_nevek = {
        nev: str(MertUt(home)) for nev, home in (home_nevek or {}).items()
    }


def xdg(dokumentumok="", kepek="", asztal="") -> dict[str, str]:
    return {
        "XDG_DOCUMENTS_DIR": dokumentumok,
        "XDG_PICTURES_DIR": kepek,
        "XDG_DESKTOP_DIR": asztal,
    }


def meres(forras: Path, tmp: Path):
    initial_scan, read_watched_folders, write_watched_folders = picasapy_modulok(forras)
    from picasapy.app.library_controller import LibraryMixin
    from picasapy.app import library_controller_folders

    mintak: list[tuple[str, tuple[str, ...]]] = []
    hibak: list[tuple[str, str]] = []

    def rogzit(nev, fuggveny):
        try:
            eredmeny = tuple(fuggveny())
        except Exception as hiba:
            hibak.append((nev, type(hiba).__name__))
        else:
            mintak.append((nev, eredmeny))

    _ALAP_USERNAME = object()

    def windows_minta(nev, home, valtozo, ertek, vart, username=_ALAP_USERNAME):
        valtozok = xdg()
        valtozok[valtozo] = ertek
        korny = {**valtozok, "USERPROFILE": home}
        if username is _ALAP_USERNAME:
            korny["USERNAME"] = PureWindowsPath(home).name
        elif username is not None:
            korny["USERNAME"] = username
        with patch.dict(os.environ, korny):
            if username is None:
                os.environ.pop("USERNAME", None)
            kornyezet(True, () if vart is None else (vart,))
            rogzit(
                nev,
                lambda: initial_scan.folders_for_choice(
                    initial_scan.SCAN_NARROW, MertUt(home)
                ),
            )

    windows_home = r"C:\Users\felhasznalo"
    windows_dirs = (
        r"C:\Users\felhasznalo\Documents",
        r"C:\Users\felhasznalo\Pictures",
        r"\\server\share\Fotos",
    )
    MertUt.windows = True
    windows_drives = [("C:", MertUt("C:/")), ("E:", MertUt("E:/")), ("Z:", MertUt("Z:/"))]
    fake_tree = types.ModuleType("picasapy.app.folder_tree_controller")
    fake_tree._windows_meghajtok = lambda: windows_drives
    with ExitStack() as stack:
        stack.enter_context(patch.dict(sys.modules, {"picasapy.app.folder_tree_controller": fake_tree}))
        stack.enter_context(patch.object(initial_scan, "Path", MertUt))
        stack.enter_context(patch.object(initial_scan, "_platform", lambda: "win32"))
        stack.enter_context(
            patch.dict(
                os.environ,
                {
                    **xdg(),
                    "USERPROFILE": windows_home,
                    "USERNAME": PureWindowsPath(windows_home).name,
                },
            )
        )
        kornyezet(True, (*windows_dirs, windows_home))
        rogzit(
            "windows_szeles",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(windows_home)),
        )
        rogzit(
            "windows_szuku_hianyzo_asztal",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(windows_home)),
        )
        with patch.dict(os.environ, xdg(r"C:/Users//felhasznalo/./Documents/")):
            rogzit(
                "windows_xdg_perjeles_normalizalasa",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(windows_home)),
            )
        with patch.dict(os.environ, xdg(r"\\server\share\Fotos" + "\\")):
            rogzit(
                "windows_xdg_unc",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(windows_home)),
            )
        windows_mintak = [
            (
                "windows_xdg_meghajto_relativ_c_foo",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                "C:foo",
                "C:foo",
            ),
            (
                "windows_xdg_meghajto_relativ_c_y",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                "C:y",
                "C:y",
            ),
            (
                "windows_xdg_unc_megosztas_nelkul",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                r"\\x",
                r"\\x",
            ),
            (
                "windows_xdg_perjeles_csupasz_unc",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                "//",
                r"\\",
            ),
            (
                "windows_xdg_unc_vegi_perjellel",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                "\\\\x\\",
                "\\\\x\\",
            ),
            (
                "windows_xdg_unc_home_gyokeres",
                r"\\srv\sh\u",
                "XDG_DOCUMENTS_DIR",
                r"\user",
                r"\\srv\sh\user",
            ),
            (
                "windows_xdg_unc_pont_megosztas",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                r"\\srv\.\x/user",
                r"\\srv\.\x\user",
            ),
            (
                "windows_xdg_csupasz_c_gyoker",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                "C:/",
                "C:\\",
            ),
            (
                "windows_xdg_perjeles_unc",
                r"D:\h",
                "XDG_DOCUMENTS_DIR",
                "//server/share",
                "\\\\server\\share\\",
            ),
            (
                "windows_xdg_csupasz_unc_asztal",
                r"D:\h",
                "XDG_DESKTOP_DIR",
                "//",
                r"\\",
            ),
            (
                "windows_xdg_tilde_masik_felhasznalo",
                r"D:\Users\felhasznalo",
                "XDG_DOCUMENTS_DIR",
                "~felhasznalo2/Pictures",
                r"D:\Users\felhasznalo2\Pictures",
            ),
            (
                "windows_xdg_tilde_username_home_nev_elter",
                r"D:\Users\x",
                "XDG_DOCUMENTS_DIR",
                "~y/P",
                r"D:\Users\x\P",
                "y",
            ),
            (
                "windows_xdg_tilde_username_nem_egyezik",
                r"D:\Users\x",
                "XDG_DOCUMENTS_DIR",
                "~z/P",
                None,
                "y",
            ),
            (
                "windows_xdg_tilde_username_nem_egyezik_kepek",
                r"D:\Users\x",
                "XDG_PICTURES_DIR",
                "~z/P",
                None,
                "y",
            ),
            (
                "windows_xdg_tilde_username_nem_egyezik_asztal",
                r"D:\Users\x",
                "XDG_DESKTOP_DIR",
                "~z/P",
                None,
                "y",
            ),
            ("windows_xdg_tilde_gyoker_hianyzo_username", "C:\\", "XDG_DOCUMENTS_DIR", "~y/P", None, None),
            ("windows_xdg_tilde_gyoker_ures_username", "C:\\", "XDG_DOCUMENTS_DIR", "~y/P", r"C:\y\P", ""),
            ("windows_xdg_tilde_unc_hianyzo_username", r"\\srv\share", "XDG_DOCUMENTS_DIR", "~y/P", None, None),
            ("windows_xdg_tilde_unc_ures_username", r"\\srv\share", "XDG_DOCUMENTS_DIR", "~y/P", r"\\srv\share\y\P", ""),
            ("windows_xdg_tilde_zaro_perjel_username_x", "D:\\Users\\x\\", "XDG_DOCUMENTS_DIR", "~y/P", None, "x"),
            ("windows_xdg_tilde_zaro_perjel_ures_username", "D:\\Users\\x\\", "XDG_DOCUMENTS_DIR", "~y/P", r"D:\Users\x\y\P", ""),
            ("windows_xdg_tilde_zaro_perjel_sajat_username", "D:\\Users\\x\\", "XDG_DOCUMENTS_DIR", "~x/P", r"D:\Users\x\P", "x"),
        ]
        for minta in windows_mintak:
            windows_minta(*minta)
        windows_lista = tuple(initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(windows_home)))

    linux_home = "/home/felhasznalo"
    linux_dirs = (
        linux_home,
        f"{linux_home}/Documents",
        f"{linux_home}/Pictures",
        f"{linux_home}/Desktop",
        f"{linux_home}/Photos",
        f"{linux_home}/Other/Pictures",
        f"{linux_home}/Asztal",
        f"{linux_home}/Képek",
        "/home/felhasznalo-masik/Képek",
        "//srv/images",
        "//home/felhasznalo/Documents",
        "/media/felhasznalo/kulso",
        "/media/felhasznalo/dupla",
        "/media/felhasznalo/sub/x",
        "/run/media/felhasznalo/usb",
        "/home/felhasználó",
        "/home/felhasználó/Képek",
    )
    linux_home_nevek = {"felhasznalo-masik": "/home/felhasznalo-masik"}
    env_alap = {**xdg(), "HOME": linux_home}
    kornyezet(False, linux_dirs, home_nevek=linux_home_nevek)
    with ExitStack() as stack:
        stack.enter_context(patch.object(initial_scan, "Path", MertUt))
        stack.enter_context(patch.object(initial_scan, "_platform", lambda: "linux"))
        stack.enter_context(patch.dict(os.environ, env_alap))
        rogzit(
            "linux_szuku_angol_alapnevek",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
        )
        kornyezet(False, (linux_home, f"{linux_home}/Dokumentumok"))
        with patch.dict(
            os.environ,
            xdg(
                f"{linux_home}/Dokumentumok",
                f"{linux_home}/Képek",
                f"{linux_home}/Asztal",
            ),
        ):
            rogzit(
                "linux_szuku_nem_angol_hianyzo_kepek_asztal",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        kornyezet(False, linux_dirs, home_nevek=linux_home_nevek)
        with patch.dict(os.environ, xdg("~", "~/")):
            rogzit(
                "linux_xdg_tilde_es_tilde_perjellel",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(os.environ, xdg(r"~\Documents")):
            rogzit(
                "linux_xdg_tilde_visszaperjellel",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(os.environ, xdg("~felhasznalo-masik/Képek")):
            rogzit(
                "linux_xdg_masik_felhasznalo",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(os.environ, xdg("Photos", "./Other/Pictures", "Asztal/")):
            rogzit(
                "linux_xdg_relativ_pont_es_zaro_perjel",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(os.environ, xdg("//home//felhasznalo/./Documents/")):
            rogzit(
                "linux_xdg_dupla_perjel_pont_es_zaro_perjel",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(os.environ, xdg("", "", f"{linux_home}/")):
            rogzit(
                "linux_xdg_home_zaro_perjel_asztal",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(os.environ, xdg("", f"{linux_home.replace('felhasznalo', 'felhasználó')}/Képek")):
            rogzit(
                "linux_xdg_ekezetes_utvonal",
                lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
            )
        with patch.dict(
            os.environ,
            xdg(f" \x1c{linux_home}/Documents\x1c ", "\x1c \x1c"),
        ):
            rogzit(
                "linux_xdg_strip_vezerlokarakterekkel",
                lambda: initial_scan.folders_for_choice(
                    initial_scan.SCAN_NARROW, MertUt(linux_home)
                ),
            )
        for minta_nev, korny_xdg in [
            ("linux_xdg_ismeretlen_felhasznalo", xdg("~ismeretlen/Képek")),
            ("linux_xdg_ismeretlen_felhasznalo_kepek", xdg("", "~ismeretlen/Képek", "")),
            ("linux_xdg_ismeretlen_felhasznalo_asztal", xdg("", "", "~ismeretlen/Asztal")),
        ]:
            with patch.dict(os.environ, korny_xdg):
                rogzit(
                    minta_nev,
                    lambda: initial_scan.folders_for_choice(initial_scan.SCAN_NARROW, MertUt(linux_home)),
                )

    media_children = ("/media/felhasznalo/kulso", "/media/felhasznalo/nem-mappa")
    run_children = ("/run/media/felhasznalo/usb",)
    mount_dirs = (*linux_dirs, "/media/masik-felhasznalo/idegen", "/mnt/pelda")
    mount_children = {
        "/media/felhasznalo": media_children,
        "/run/media/felhasznalo": run_children,
        "/media/masik-felhasznalo": ("/media/masik-felhasznalo/idegen",),
        "/mnt": ("/mnt/pelda",),
    }
    kornyezet(False, mount_dirs, mount_children, linux_home_nevek)
    with ExitStack() as stack:
        stack.enter_context(patch.object(initial_scan, "Path", MertUt))
        stack.enter_context(patch.object(initial_scan, "_platform", lambda: "linux"))
        stack.enter_context(
            patch.object(initial_scan, "_MEDIA_PARENTS", (MertUt("/media"), MertUt("/run/media")))
        )
        stack.enter_context(patch.dict(os.environ, env_alap))
        rogzit(
            "linux_szeles",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(linux_home)),
        )
        kornyezet(False, ())
        rogzit(
            "linux_szeles_hianyzo_home",
            lambda: initial_scan.folders_for_choice(
                initial_scan.SCAN_WIDE, MertUt("/home/felhasznalo-nincs")
            ),
        )

    mount_dirs_special = (
        linux_home,
        "/media/felhasznalo/dupla",
        "/media/felhasznalo/sub/x",
        "/run/media/felhasznalo/usb",
    )
    mount_children_special = {
        "/run/media/felhasznalo": ("/run/media/felhasznalo/usb",),
        "/media/felhasznalo": (
            "/media/felhasznalo/nem-mappa",
            "/media/felhasznalo/dupla",
            "/media/felhasznalo/dupla",
            "/media/felhasznalo/sub",
        ),
        "/media/felhasznalo/sub": ("/media/felhasznalo/sub/x",),
        "/mnt": ("/mnt/felhasznalo",),
        "/mnt/felhasznalo": ("/mnt/felhasznalo/ignoralt",),
    }
    kornyezet(False, mount_dirs_special, mount_children_special, linux_home_nevek)
    with ExitStack() as stack:
        stack.enter_context(patch.object(initial_scan, "Path", MertUt))
        stack.enter_context(patch.object(initial_scan, "_platform", lambda: "linux"))
        stack.enter_context(
            patch.object(initial_scan, "_MEDIA_PARENTS", (MertUt("/media"), MertUt("/run/media")))
        )
        stack.enter_context(patch.dict(os.environ, env_alap))
        rogzit(
            "linux_szeles_nem_mappa_duplazas_beagyazott_sub_x_mnt",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(linux_home)),
        )
        home_dupla = "/media/felhasznalo/felhasznalo"
        kornyezet(
            False,
            (home_dupla,),
            {"/media/felhasznalo": (home_dupla,)},
            linux_home_nevek,
        )
        rogzit(
            "linux_szeles_home_dupla_csatolaskent",
            lambda: initial_scan.folders_for_choice(
                initial_scan.SCAN_WIDE, MertUt(home_dupla)
            ),
        )
        # A bemenet sorrendje a PicasaPy fix /media, majd /run/media bejárását nem írja felül.
        fordok = {
            "/run/media/felhasznalo": ("/run/media/felhasznalo/usb",),
            "/media/felhasznalo": ("/media/felhasznalo/dupla",),
        }
        kornyezet(False, (*linux_dirs, "/media/felhasznalo/dupla"), fordok, linux_home_nevek)
        rogzit(
            "linux_szeles_forditott_bemeneti_sorrend",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(linux_home)),
        )
        gyoker_gyerekek = {
            "/run/media": ("/run/media/usb",),
            "/media": ("/media/kulso",),
        }
        kornyezet(False, ("/", "/media/kulso", "/run/media/usb"), gyoker_gyerekek)
        rogzit(
            "linux_szeles_home_gyoker",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt("/")),
        )
        mely_dirs = (linux_home, "/media/felhasznalo/sub", "/media/felhasznalo/sub/x", "/run/media/felhasznalo/usb")
        mely_gyerekek = {
            "/media/felhasznalo": ("/media/felhasznalo/sub",),
            "/media/felhasznalo/sub": ("/media/felhasznalo/sub/x",),
            "/run/media/felhasznalo": ("/run/media/felhasznalo/usb",),
        }
        kornyezet(False, mely_dirs, mely_gyerekek, linux_home_nevek)
        rogzit(
            "linux_szeles_mely_csatolas_kizarva",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(linux_home)),
        )
        kornyezet(
            False,
            ("/", "/media/kulso", "/media/kulso/x", "/run/media/usb"),
            {"/media": ("/media/kulso",), "/media/kulso": ("/media/kulso/x",), "/run/media": ("/run/media/usb",)},
        )
        rogzit(
            "linux_szeles_home_gyoker_mely_csatolas_kizarva",
            lambda: initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt("/")),
        )

    with tempfile.TemporaryDirectory(prefix="picarust-226-linux-", dir=tmp) as ideiglenes:
        # A PicasaPy #206 íróját és olvasóját külön mindkét platform listájával mérjük.
        with ExitStack() as stack:
            stack.enter_context(patch.object(initial_scan, "Path", MertUt))
            stack.enter_context(patch.object(initial_scan, "_platform", lambda: "linux"))
            stack.enter_context(
                patch.object(initial_scan, "_MEDIA_PARENTS", (MertUt("/media"), MertUt("/run/media")))
            )
            stack.enter_context(patch.dict(os.environ, env_alap))
            kornyezet(
                False,
                (*linux_dirs, "/media/felhasznalo/kulso", "/run/media/felhasznalo/usb"),
                {
                    "/media/felhasznalo": ("/media/felhasznalo/kulso",),
                    "/run/media/felhasznalo": ("/run/media/felhasznalo/usb",),
                },
                linux_home_nevek,
            )
            linux_lista = tuple(
                initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(linux_home))
            )
        fajl = Path(ideiglenes) / "LinuxWatchedFolders.txt"
        write_watched_folders(fajl, linux_lista)
        mintak.append(("linux_szeles_mentes_visszaolvasas", tuple(read_watched_folders(fajl))))
        with ExitStack() as stack:
            stack.enter_context(patch.dict(sys.modules, {"picasapy.app.folder_tree_controller": fake_tree}))
            stack.enter_context(patch.object(initial_scan, "Path", MertUt))
            stack.enter_context(patch.object(initial_scan, "_platform", lambda: "win32"))
            stack.enter_context(
                patch.dict(
                    os.environ,
                    {
                        **xdg(),
                        "USERPROFILE": windows_home,
                        "USERNAME": PureWindowsPath(windows_home).name,
                    },
                )
            )
            kornyezet(True, (*windows_dirs, windows_home))
            win_lista = tuple(
                initial_scan.folders_for_choice(initial_scan.SCAN_WIDE, MertUt(windows_home))
            )
        fajl = Path(ideiglenes) / "WatchedFolders.txt"
        write_watched_folders(fajl, win_lista)
        mintak.append(("windows_szeles_mentes_visszaolvasas", tuple(read_watched_folders(fajl))))

    inditasi_esetek = (
        ("kerdez_ures_nem_kihagyott_tiszta", 0, False, 0),
        ("nem_kerdez_ures_kihagyott", 0, True, 0),
        ("nem_kerdez_mar_van_figyelt", 1, False, 0),
        ("kerdez_migracio_jelzessel", 0, False, 1),
        ("hiba_a_telepitesek_felderitesenel", 0, False, None),
    )
    inditasi_mintak = []
    for nev, figyelt_db, kihagy, telepitesek in inditasi_esetek:
        figyeltek = tuple("/pelda" for _ in range(figyelt_db))
        kerdes = initial_scan.needs_initial_scan(figyeltek, kihagy)
        if telepitesek is None:
            telepites_merese = patch.object(
                initial_scan,
                "_installation_count",
                side_effect=RuntimeError("mérési hiba"),
            )
        else:
            telepites_merese = patch.object(
                initial_scan, "_installation_count", return_value=telepitesek
            )
        with telepites_merese:
            migracio = initial_scan.migration_detected()
        inditasi_mintak.append((nev, figyelt_db, kihagy, telepitesek, kerdes, migracio))

    beallitas_olvaso = LibraryMixin.__dict__["needsInitialScan"].fget

    class Settings:
        def __init__(self, value):
            self.value_to_read = value
            self.writes = []

        def value(self, key, default):
            return default if self.value_to_read is None else self.value_to_read

        def setValue(self, key, value):
            self.writes.append((key, value))

    class Reader:
        _roots = []

        def __init__(self, value):
            self.settings = Settings(value)

        def _get_settings(self):
            return self.settings

    kihagyas_mintak = []
    for nev, ertek in [
        ("alapertelmezett", None),
        ("hamis", "false"),
        ("igaz", "true"),
        ("nagybetus_igaz", "TRUE"),
        ("egyes", "1"),
        ("igen", "yes"),
        ("szokozos_igen", " yes "),
    ]:
        kerdes = beallitas_olvaso(Reader(ertek))
        kihagyas_mintak.append((nev, ertek, not kerdes))

    class Event:
        def emit(self):
            pass

    class Writer:
        def __init__(self):
            self.settings = Settings(None)
            self.initialScanChanged = Event()

        def _get_settings(self):
            return self.settings

        def addWatchedFolder(self, folder):
            pass

    iro = Writer()
    with patch.object(library_controller_folders, "folders_for_choice", lambda choice: ()):
        library_controller_folders._LibraryFoldersMixin.__dict__["applyInitialScan"](
            iro, initial_scan.SCAN_NARROW
        )
    beallitas_kulcs, beallitas_ertek = iro.settings.writes[-1]
    return (
        mintak,
        hibak,
        inditasi_mintak,
        kihagyas_mintak,
        beallitas_kulcs,
        beallitas_ertek,
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--picasapy-src", type=Path, required=True)
    parser.add_argument("--check", type=Path)
    args = parser.parse_args()
    forras = args.picasapy_src.resolve()
    if not (forras / "picasapy" / "app" / "initial_scan.py").is_file():
        parser.error("a --picasapy-src könyvtárban nem található a PicasaPy forrása")
    munkafa = Path(__file__).resolve().parents[3]
    ideiglenes = munkafa / ".tmp"
    ideiglenes.mkdir(parents=True, exist_ok=True)
    with patch.dict(os.environ, {"PYTHONDONTWRITEBYTECODE": "1"}):
        eredmeny = tabla_forras(*meres(forras, ideiglenes))
    if args.check is not None:
        if eredmeny != args.check.read_bytes():
            sys.stderr.write("A futtatott PicasaPy-kimenet eltér a beágyazott táblától.\n")
            return 1
        sys.stdout.write("A futtatott PicasaPy-kimenet bájtra egyezik a beágyazott táblával.\n")
        return 0
    sys.stdout.buffer.write(eredmeny)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
