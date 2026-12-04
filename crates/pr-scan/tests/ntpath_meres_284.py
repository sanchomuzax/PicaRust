import ntpath
import os
from unittest.mock import patch


def rust_tuplesor(rust_szoveg, ertekek):
    elemek = [rust_szoveg(ertek) for ertek in ertekek]
    egy_sor = f"    ({', '.join(elemek)}),"
    if len(egy_sor) <= 67:
        return [egy_sor]
    return ["    (", *(f"        {elem}," for elem in elemek), "    ),"]


def ntpath_meresi_forras(rust_szoveg):
    utvonalak = [
        r"\\srv", "\\\\srv\\", "\\\\\\x", r"\\srv\share",
        r"\\srv\share\Profiles\felhasznalo", r"\\?\UNC\srv\share\x",
        r"\\?\C:\x", r"\\.\C:\x", r"\\.\pipe\x",
        r"C:\Profiles\felhasznalo", "C:x", "~C:x", r"\x",
        r"\:x", "/:x", "é:x",
    ]
    osszefuzesek = [
        (r"C:\Profiles", "~C:x"), (r"C:\Profiles", "C:x"), (r"C:\Profiles", "D:x"),
        (r"\\srv\share", "x"), (r"\\srv", "x"), ("\\\\srv\\", "x"),
        (r"\\?\UNC\srv\share", "x"), (r"\\.\C:", "x"), (r"C:\Profiles", r"\x"),
        ("\\\\srv\\", r"\x"), ("\\\\srv/", "x"), (r"C:\Profiles", ""),
        (r"é:\Profiles", "É:x"),
    ]
    profilok = [(r"\\srv", "srv"), (r"\\srv\share\felhasznalo", "felhasznalo"),
                ("\\\\srv\\", "srv"), (r"C:\Profiles\felhasznalo", "felhasznalo")]
    bementek = ["~", "~y", r"~y\z", "~C:x", "~srv"]
    bontasok = [(ut, *ntpath.splitdrive(ut)) for ut in utvonalak]
    osszefuzott = [(alap, ut, ntpath.join(alap, ut)) for alap, ut in osszefuzesek]
    feloldasok = []
    for profil, username in profilok:
        with patch.dict(os.environ, {"USERPROFILE": profil, "USERNAME": username}, clear=True):
            feloldasok.extend(
                (profil, username, ut, ntpath.expanduser(ut)) for ut in bementek
            )
    sorok = [
        "pub const PICASAPY_WINDOWS_SPLITDRIVE_MERESI_MINTAK: &[(&str, &str, &str)] = &[",
    ]
    sorok.extend(
        sor
        for sorok_tuple in (rust_tuplesor(rust_szoveg, sor) for sor in bontasok)
        for sor in sorok_tuple
    )
    sorok.extend([
        "];",
        "pub const PICASAPY_WINDOWS_JOIN_MERESI_MINTAK: &[(&str, &str, &str)] = &[",
    ])
    sorok.extend(
        sor
        for sorok_tuple in (rust_tuplesor(rust_szoveg, sor) for sor in osszefuzott)
        for sor in sorok_tuple
    )
    sorok.extend([
        "];",
        "pub const PICASAPY_WINDOWS_EXPANDUSER_MERESI_MINTAK: &[(&str, &str, &str, &str)] = &[",
    ])
    sorok.extend(
        sor
        for sorok_tuple in (rust_tuplesor(rust_szoveg, sor) for sor in feloldasok)
        for sor in sorok_tuple
    )
    sorok.append("];")
    return sorok
