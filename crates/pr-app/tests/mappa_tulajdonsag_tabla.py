"""A mappatulajdonság-mérés Rust táblájának kiírója (#279)."""

from __future__ import annotations

import unicodedata

def _rs(szoveg: str) -> str:
    """Rust szövegliterál; a láthatatlan karakterek kódpontként."""
    jelek = {"\\": "\\\\", '"': '\\"', "\n": "\\n", "\r": "\\r", "\t": "\\t"}
    ki = []
    for jel in szoveg:
        if jel in jelek:
            ki.append(jelek[jel])
        elif jel != " " and unicodedata.category(jel)[0] in "CZ":
            ki.append(f"\\u{{{ord(jel):x}}}")
        else:
            ki.append(jel)
    return '"' + "".join(ki) + '"'


def _b(ertek) -> str:
    return "true" if ertek else "false"


def _opcio(ertek) -> str:
    return "None" if ertek is None else f"Some({_rs(ertek)})"


def _szelet(elemek) -> str:
    return "&[" + ", ".join(elemek) + "]"


def _alap(alap) -> str:
    return (
        f"Alap {{ utvonal: {_rs(alap['utvonal'])}, datum: {_rs(alap['datum'])}, "
        f"leiras: {_rs(alap['leiras'])}, helyszin: {_rs(alap['helyszin'])}, "
        f"zene_be: {_b(alap['zene_be'])}, zene_fajl: {_rs(alap['zene_fajl'])} }}"
    )


def _rust_muvelet(fajta, ertek) -> str:
    nevek = {
        "nev": "Nev", "datum": "DatumSzoveg", "hely": "Hely", "leiras": "Leiras",
        "zenefajl": "ZeneFajl", "tallozas": "Tallozas",
    }
    if fajta in nevek:
        return f"Muvelet::{nevek[fajta]}({_rs(ertek)})"
    if fajta == "auto":
        return "Muvelet::AutomatikusDatum"
    if fajta == "naptar":
        ev, honap, nap = (int(r) for r in ertek.split("-"))
        return f"Muvelet::Naptar({ev}, {honap}, {nap})"
    return f"Muvelet::ZeneBe({_b(ertek)})"


def _rust_hatas(hatas) -> str:
    fajta, mappa, *tobbi = hatas
    if fajta in ("Atnevez", "Nev"):
        return f"Hatas::{fajta}({_rs(mappa)}, {_rs(tobbi[0])})"
    if fajta == "Zene":
        return f"Hatas::Zene({_rs(mappa)}, {_b(tobbi[0])}, {_opcio(tobbi[1])})"
    return f"Hatas::{fajta}({_rs(mappa)}, {_opcio(tobbi[0])})"


_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/mappa_tulajdonsag_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd. Az eset ideiglenes gyökerét `$` jelöli.

pub struct Alap {
    pub utvonal: &'static str,
    pub datum: &'static str,
    pub leiras: &'static str,
    pub helyszin: &'static str,
    pub zene_be: bool,
    pub zene_fajl: &'static str,
}

pub struct NyitasMinta {
    pub nev: &'static str,
    pub terulet: &'static str,
    pub minta: &'static str,
    pub alap: Alap,
    pub mezo_nev: &'static str,
    pub mezo_datum: &'static str,
    pub mezo_leiras: &'static str,
    pub mezo_helyszin: &'static str,
    pub mezo_zene_be: bool,
    pub mezo_zene_fajl: &'static str,
    pub zene_mezo_engedett: bool,
    pub tallozas_engedett: bool,
    pub ok_engedett: bool,
    pub naptar_nap: &'static str,
}

pub enum Muvelet {
    Nev(&'static str),
    DatumSzoveg(&'static str),
    AutomatikusDatum,
    Naptar(u16, u8, u8),
    Hely(&'static str),
    Leiras(&'static str),
    ZeneBe(bool),
    ZeneFajl(&'static str),
    Tallozas(&'static str),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Hatas {
    Atnevez(&'static str, &'static str),
    Nev(&'static str, &'static str),
    Hely(&'static str, Option<&'static str>),
    Leiras(&'static str, Option<&'static str>),
    Datum(&'static str, Option<&'static str>),
    Zene(&'static str, bool, Option<&'static str>),
}

pub struct OkMinta {
    pub nev: &'static str,
    pub terulet: &'static str,
    pub minta: &'static str,
    pub windows: bool,
    pub alap: Alap,
    pub letezik: bool,
    pub rendszer: bool,
    pub szerkesztes: bool,
    pub foglalt: &'static [&'static str],
    pub muveletek: &'static [Muvelet],
    pub ok_gomb: bool,
    pub ok_engedett: bool,
    pub hatasok: &'static [Hatas],
    pub hiba: &'static str,
    pub hiba_cim: &'static str,
    pub nyitva: bool,
}

pub struct NevMinta {
    pub beirt: &'static str,
    pub foglalt: &'static [&'static str],
    pub cel: &'static str,
    pub hiba: &'static str,
}
"""


def _lista(sorok: list[str], nev: str, tipus: str, elemek) -> None:
    sorok.append("#[rustfmt::skip]")
    sorok.append(f"pub const {nev}: &[{tipus}] = &[")
    sorok.extend(f"    {e}," for e in elemek)
    sorok.append("];\n")


_HONAPNEV_FEJLEC = """\
// GENERÁLT FÁJL: a `tests/mappa_tulajdonsag_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd. A hónapnevek a Qt területi adatai.

pub struct TeruletNevek {
    pub terulet: &'static str,
    pub rovid: [&'static str; 12],
    pub hosszu: [&'static str; 12],
    pub onallo: [&'static str; 12],
}

pub struct HonapnevMinta {
    pub terulet: &'static str,
    pub minta: &'static str,
    /// (ISO-nap, a mező szövege, a mező visszaolvasva)
    pub alakok: &'static [(&'static str, &'static str, Option<&'static str>)],
    /// (beírt szöveg, `None` hibás, "" automatikus, különben ISO)
    pub elemzesek: &'static [(&'static str, Option<&'static str>)],
}
"""


def honapnev_tabla(nevek, mintak) -> str:
    """A hónapneves minták külön Rust táblája."""
    sorok = [_HONAPNEV_FEJLEC]
    _lista(sorok, "TERULET_NEVEK", "TeruletNevek", (
        f"TeruletNevek {{ terulet: {_rs(terulet)},\n"
        f"        rovid: [{', '.join(map(_rs, rovid))}],\n"
        f"        hosszu: [{', '.join(map(_rs, hosszu))}],\n"
        f"        onallo: [{', '.join(map(_rs, onallo))}] }}"
        for terulet, (rovid, hosszu, onallo) in nevek.items()
    ))
    for i, (terulet, alak, alakok, elemzesek) in enumerate(mintak):
        _lista(sorok, f"ALAKOK_{i}", "(&str, &str, Option<&str>)",
               (f"({_rs(a)}, {_rs(b)}, {_opcio(c)})" for a, b, c in alakok))
        _lista(sorok, f"ELEMZESEK_{i}", "(&str, Option<&str>)",
               (f"({_rs(a)}, {_opcio(b)})" for a, b in elemzesek))
    _lista(sorok, "HONAPNEV_MINTAK", "HonapnevMinta", (
        f"HonapnevMinta {{ terulet: {_rs(terulet)}, minta: {_rs(alak)}, "
        f"alakok: ALAKOK_{i}, elemzesek: ELEMZESEK_{i} }}"
        for i, (terulet, alak, _, _) in enumerate(mintak)
    ))
    return "\n".join(sorok).rstrip("\n") + "\n"


def tabla(nyitasok, okok, nevek, alakok, elemzesek, zeneutak, windows_utak, szuro) -> str:
    sorok = [_FEJLEC]

    def lista(nev, tipus, elemek):
        _lista(sorok, nev, tipus, elemek)

    logikai = ("mezo_zene_be", "zene_mezo_engedett", "tallozas_engedett", "ok_engedett")
    szoveges = ("mezo_nev", "mezo_datum", "mezo_leiras", "mezo_helyszin",
                "mezo_zene_fajl", "naptar_nap")
    lista("NYITASOK", "NyitasMinta", (
        f"NyitasMinta {{ nev: {_rs(s['nev'])}, terulet: {_rs(s['terulet'])}, "
        f"minta: {_rs(s['minta'])},\n"
        f"        alap: {_alap(s['alap'])},\n        "
        + ", ".join([f"{k}: {_rs(s[k])}" for k in szoveges]
                    + [f"{k}: {_b(s[k])}" for k in logikai])
        + " }"
        for s in nyitasok
    ))
    lista("OK_ESETEK", "OkMinta", (
        f"OkMinta {{ nev: {_rs(s['nev'])}, terulet: {_rs(s['terulet'])}, "
        f"minta: {_rs(s['minta'])}, windows: {_b(s['windows'])},\n"
        f"        alap: {_alap(s['alap'])},\n"
        f"        letezik: {_b(s['letezik'])}, rendszer: {_b(s['rendszer'])}, "
        f"szerkesztes: {_b(s['szerkesztes'])}, "
        f"foglalt: {_szelet(map(_rs, s['foglalt']))},\n"
        f"        muveletek: {_szelet(_rust_muvelet(*m) for m in s['muveletek'])},\n"
        f"        ok_gomb: {_b(s['ok_gomb'])}, ok_engedett: {_b(s['ok_engedett'])}, "
        f"nyitva: {_b(s['nyitva'])}, hiba: {_rs(s['hiba'])}, "
        f"hiba_cim: {_rs(s['hiba_cim'])},\n"
        f"        hatasok: {_szelet(map(_rust_hatas, s['hatasok']))} }}"
        for s in okok
    ))
    lista("NEVEK", "NevMinta", (
        f"NevMinta {{ beirt: {_rs(s['beirt'])}, "
        f"foglalt: {_szelet(map(_rs, s['foglalt']))}, "
        f"cel: {_rs(s['cel'])}, hiba: {_rs(s['hiba'])} }}"
        for s in nevek
    ))
    sorok.append("/// (területi minta, ISO-nap, a mező szövege)")
    lista("DATUM_ALAKOK", "(&str, &str, &str)",
          (f"({_rs(a)}, {_rs(b)}, {_rs(c)})" for a, b, c in alakok))
    sorok.append("/// (területi minta, beírt szöveg, `None` hibás, \"\" automatikus, különben ISO)")
    lista("DATUM_ELEMZESEK", "(&str, &str, Option<&str>)",
          (f"({_rs(a)}, {_rs(b)}, {_opcio(c)})" for a, b, c in elemzesek))
    sorok.append("/// (beírt zeneútvonal vagy URL, a mentendő helyi útvonal)")
    lista("ZENE_UTAK", "(&str, &str)",
          (f"({_rs(a)}, {_rs(b)})" for a, b in zeneutak))
    sorok.append("/// ugyanez a PicasaPy Windows-ágával")
    lista("ZENE_UTAK_WINDOWS", "(&str, &str)",
          (f"({_rs(a)}, {_rs(b)})" for a, b in windows_utak))
    sorok.append("/// A Tallózás fájlszűrője a mérőgépen (Linux).")
    sorok.append(f"pub const ZENE_SZURO: &str = {_rs(szuro)};")
    return "\n".join(sorok) + "\n"
