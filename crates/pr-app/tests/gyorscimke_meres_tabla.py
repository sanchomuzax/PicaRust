"""A gyorscímke-mérés Rust-táblájának írója (#331)."""

from __future__ import annotations

from typing import Any

TIPUSOK = """pub struct BetoltesMinta {
    pub nev: &'static str,
    pub mezok: &'static [&'static str],
    pub foglalas: Option<&'static str>,
    pub legutobbi: &'static [&'static str],
    pub vart_mezok: [&'static str; 10],
    pub vart_foglalt: bool,
    pub vart_legutobbi: &'static [&'static str],
    pub vart_gombok: [&'static str; 10],
}

pub struct ElozmenyMinta {
    pub nev: &'static str,
    pub legutobbi: &'static [&'static str],
    pub foglalas: Option<&'static str>,
    pub cimke: &'static str,
    pub vart_tarolt: &'static [&'static str],
    pub vart_iras: bool,
}

pub struct JeloltMinta {
    pub nev: &'static str,
    pub konyvtar: &'static [&'static [&'static str]],
    pub legutobbi: &'static [&'static str],
    pub foglalas: Option<&'static str>,
    pub vart: &'static [&'static str],
}

pub enum BeallitoLepes {
    Beir(usize, &'static str),
    Gepel(usize, &'static str),
    Pipa,
    Kitolt,
}

pub struct BeallitoAllapot {
    pub mezok: [&'static str; 10],
    pub engedett: [bool; 10],
    pub pipa: bool,
    pub kitoltes: bool,
}

pub struct BeallitoMinta {
    pub nev: &'static str,
    pub konyvtar: &'static [&'static [&'static str]],
    pub mezok: &'static [&'static str],
    pub foglalas: Option<&'static str>,
    pub legutobbi: &'static [&'static str],
    pub nyitas: BeallitoAllapot,
    pub lepesek: &'static [(BeallitoLepes, BeallitoAllapot)],
    pub megse: bool,
    pub veg_mezok: [&'static str; 10],
    pub veg_foglalt: bool,
    pub veg_gombok: [&'static str; 10],
}

pub enum ListaLepes {
    Beir(&'static str),
    Add,
    Enter,
    Kijelol(usize),
    Remove,
    Done,
    Ujra,
}

pub struct ListaAllapot {
    pub cimkek: &'static [&'static str],
    pub kijelolt: Option<usize>,
    pub mezo: &'static str,
    pub mezo_engedett: bool,
    pub hozzaadas: bool,
    pub eltavolitas: bool,
    pub figyelmeztetes: bool,
    pub nyitva: bool,
    pub kepek: &'static [&'static [&'static str]],
    pub legutobbi: &'static [&'static str],
}

pub struct ListaMinta {
    pub nev: &'static str,
    pub kepek: &'static [&'static [&'static str]],
    pub irasvedett: bool,
    pub foglalas: Option<&'static str>,
    pub legutobbi: &'static [&'static str],
    pub nyitas: ListaAllapot,
    pub lepesek: &'static [(ListaLepes, ListaAllapot)],
}

pub struct MigracioMinta {
    pub nev: &'static str,
    pub mezok: &'static [&'static str],
    pub foglalas: Option<&'static str>,
    pub legutobbi: &'static [&'static str],
    pub regi: Option<&'static str>,
    pub vart_tarolt: &'static [&'static str],
    pub vart_regi_maradt: bool,
    pub vart_gombok: [&'static str; 10],
}
"""


class Nyers(str):
    """Már kész Rust-kifejezés, idézőjelezés nélkül."""


def _jel(jel: str) -> str:
    if jel in '"\\':
        return "\\" + jel
    return jel if jel.isprintable() else f"\\u{{{ord(jel):x}}}"


def rust(ertek: Any) -> str:
    """Python-érték Rust-literálként: lista szelet, a `tuple` tömb vagy pár (`Nyers` fejjel)."""
    if isinstance(ertek, Nyers):
        return str(ertek)
    if isinstance(ertek, bool):
        return "true" if ertek else "false"
    if isinstance(ertek, int):
        return str(ertek)
    if isinstance(ertek, str):
        return '"' + "".join(map(_jel, ertek)) + '"'
    if isinstance(ertek, list):
        return "&[" + ", ".join(map(rust, ertek)) + "]"
    if isinstance(ertek, tuple):
        return "(" + ", ".join(map(rust, ertek)) + ")"
    raise TypeError(f"Nem írható Rust-literálként: {ertek!r}")


def tomb(ertekek: Any) -> Nyers:
    return Nyers("[" + ", ".join(map(rust, ertekek)) + "]")


def opcio(ertek: Any) -> Nyers:
    return Nyers("None" if ertek is None else f"Some({rust(ertek)})")


def jelkod(kod: int) -> Nyers:
    return Nyers(f"'\\u{{{kod:x}}}'")


def hivas(nev: str, *adatok: Any) -> Nyers:
    belso = f"({', '.join(map(rust, adatok))})" if adatok else ""
    return Nyers(nev + belso)


def szerkezet(tipus: str, mezok: dict[str, Any]) -> Nyers:
    belso = ", ".join(f"{nev}: {rust(ertek)}" for nev, ertek in mezok.items())
    return Nyers(f"{tipus} {{ {belso} }}")


def allando(nev: str, tipus: str, elemek: list[Any], soronkent: int = 1) -> str:
    darabok = [elemek[i : i + soronkent] for i in range(0, len(elemek), soronkent)]
    sorok = ["    " + " ".join(f"{rust(elem)}," for elem in darab) for darab in darabok]
    return "\n".join([f"pub const {nev}: &[{tipus}] = &[", *sorok, "];"])


def tabla(allandok: list[str]) -> str:
    fej = "// A gyorscimke_meres.py futtatott PicasaPy-kimenete (#331). Kézzel nem szerkesztendő."
    return "\n\n".join([f"{fej}\n{TIPUSOK.rstrip()}", *allandok]) + "\n"
