"""XMP-csomagok építőelemei a mérőszkripthez (PicaRust #244): MWG és MP régiók, három RDF-alak."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

from xmp_meres_kozos import NS_AUX, NS_MPREG, NS_MPRI, NS_MWG, NS_RDF, NS_ST

NEVTER_MIND = (
    f'xmlns:rdf="{NS_RDF}" xmlns:mwg-rs="{NS_MWG}" xmlns:stArea="{NS_ST}" '
    f'xmlns:MPRI="{NS_MPRI}" xmlns:MPReg="{NS_MPREG}" xmlns:aux="{NS_AUX}"'
)
MERET_ALAP = 'stArea:x="0.5" stArea:y="0.5" stArea:unit="normalized"'


def attr_szoveg(ertek: str) -> str:
    """Attribútumértékbe szánt szöveg: a `&`, `<`, `"` és a sortörés/tab hivatkozással."""
    return (
        ertek.replace("&", "&amp;").replace("<", "&lt;").replace('"', "&quot;")
        .replace("\n", "&#10;").replace("\r", "&#13;").replace("\t", "&#9;")
    )


def elem_szoveg(ertek: str) -> str:
    return ertek.replace("&", "&amp;").replace("<", "&lt;")


_ELOTAGOK = (
    ("mwg-rs", NS_MWG), ("stArea", NS_ST), ("MPRI", NS_MPRI), ("MPReg", NS_MPREG), ("aux", NS_AUX),
)


def szukitett_nevter(tartalom: str) -> str:
    """Csak a tartalomban használt előtagok névtér-deklarációja (kisebb tábla)."""
    resz = [f'xmlns:rdf="{NS_RDF}"']
    resz += [f'xmlns:{elotag}="{uri}"' for elotag, uri in _ELOTAGOK if f"{elotag}:" in tartalom]
    return " ".join(resz)


def csomag(tartalom: str, nevter: str | None = None, leiras_attr: str = "", meta: bool = False) -> bytes:
    """A kis burok: `rdf:RDF` > `rdf:Description`; `meta=True` esetén `x:xmpmeta` is körülveszi."""
    nevter = szukitett_nevter(tartalom + leiras_attr) if nevter is None else nevter
    belso = (
        f'<rdf:RDF {nevter}><rdf:Description rdf:about=""{leiras_attr}>{tartalom}'
        "</rdf:Description></rdf:RDF>"
    )
    if meta:
        belso = f'<x:xmpmeta xmlns:x="adobe:ns:meta/">{belso}</x:xmpmeta>'
    return belso.encode("utf-8")


def xpacket(tartalom: str, kitoltes: str = "") -> bytes:
    """A szabványos `xpacket` burok, `kitoltes` (szóköz-párna) a záró PI előtt."""
    return (
        '<?xpacket begin="﻿" id="W5M0MpCehiHzreSzNTczkc9d"?>\n'
        + csomag(tartalom, meta=True).decode("utf-8")
        + kitoltes
        + '\n<?xpacket end="w"?>'
    ).encode("utf-8")


# ---------------------------------------------------------------------------------------------
# MWG-régiók
# ---------------------------------------------------------------------------------------------


def _terulet_attr(szeles: str | None, magas: str | None) -> str:
    resz = [MERET_ALAP]
    if szeles is not None:
        resz.append(f'stArea:w="{attr_szoveg(szeles)}"')
    if magas is not None:
        resz.append(f'stArea:h="{attr_szoveg(magas)}"')
    return " ".join(resz)


def _terulet_elem(szeles: str | None, magas: str | None) -> str:
    resz = ["<stArea:x>0.5</stArea:x><stArea:y>0.5</stArea:y>"]
    if szeles is not None:
        resz.append(f"<stArea:w>{elem_szoveg(szeles)}</stArea:w>")
    if magas is not None:
        resz.append(f"<stArea:h>{elem_szoveg(magas)}</stArea:h>")
    return "".join(resz)


def mwg_regio(
    alak: str, nev: str | None = "Anna", tipus: str | None = "Face",
    szeles: str | None = "0.1", magas: str | None = "0.1",
) -> str:
    """Egy MWG-régió `rdf:li` elemmel.

    alak:
      `attr`: a `li` attribútumai (név, típus) és `Area` elem attribútumokkal;
      `elem`: `parseType="Resource"`, elemek (név, típus) és `Area` elemekkel;
      `leiras`: `li` > `rdf:Description` (attribútumok), `Area` > `rdf:Description`;
      `lr`: `li` > `rdf:Description` attribútumokkal, `Area` elem attribútumokkal (Lightroom);
      `vegyes`: elemnév, attribútumtípus, `Area` elemekkel;
      `teruletnelkul`: a `w` és `h` közvetlenül a `li` attribútuma.
    """
    nev_attr = "" if nev is None else f' mwg-rs:Name="{attr_szoveg(nev)}"'
    tipus_attr = "" if tipus is None else f' mwg-rs:Type="{attr_szoveg(tipus)}"'
    if alak == "attr":
        return (
            f"<rdf:li{nev_attr}{tipus_attr}>"
            f"<mwg-rs:Area {_terulet_attr(szeles, magas)}/></rdf:li>"
        )
    if alak == "elem":
        nev_elem = "" if nev is None else f"<mwg-rs:Name>{elem_szoveg(nev)}</mwg-rs:Name>"
        tipus_elem = "" if tipus is None else f"<mwg-rs:Type>{elem_szoveg(tipus)}</mwg-rs:Type>"
        return (
            f'<rdf:li rdf:parseType="Resource">{nev_elem}{tipus_elem}'
            f'<mwg-rs:Area rdf:parseType="Resource">{_terulet_elem(szeles, magas)}</mwg-rs:Area></rdf:li>'
        )
    if alak == "leiras":
        return (
            f"<rdf:li><rdf:Description{nev_attr}{tipus_attr}><mwg-rs:Area>"
            f"<rdf:Description {_terulet_attr(szeles, magas)}/></mwg-rs:Area></rdf:Description></rdf:li>"
        )
    if alak == "lr":
        return (
            f"<rdf:li><rdf:Description{nev_attr}{tipus_attr}>"
            f"<mwg-rs:Area {_terulet_attr(szeles, magas)}/></rdf:Description></rdf:li>"
        )
    if alak == "vegyes":
        nev_elem = "" if nev is None else f"<mwg-rs:Name>{elem_szoveg(nev)}</mwg-rs:Name>"
        return (
            f"<rdf:li{tipus_attr}>{nev_elem}"
            f"<mwg-rs:Area {_terulet_attr(szeles, magas)}/></rdf:li>"
        )
    if alak == "teruletnelkul":
        return f"<rdf:li{nev_attr}{tipus_attr} {_terulet_attr(szeles, magas)}/>"
    raise ValueError(alak)


MWG_ALAKOK = ("attr", "elem", "leiras", "lr", "vegyes", "teruletnelkul")


def mwg_lista(*regiok: str, tarolo: str = "rdf:Bag", lista: str = "mwg-rs:RegionList") -> str:
    """`mwg-rs:Regions` > RegionList > (Bag|Seq|Alt) > li-k."""
    return (
        f'<mwg-rs:Regions rdf:parseType="Resource"><{lista}><{tarolo}>'
        + "".join(regiok)
        + f"</{tarolo}></{lista}></mwg-rs:Regions>"
    )


# ---------------------------------------------------------------------------------------------
# Microsoft (MP) régiók
# ---------------------------------------------------------------------------------------------


def mp_regio(
    alak: str, nev: str | None = "Anna", teglalap: str | None = "0.1, 0.2, 0.3, 0.4",
) -> str:
    """Egy MP-régió; alak: `attr`, `elem` (parseType Resource), `leiras` (li > Description)."""
    nev_attr = "" if nev is None else f' MPReg:PersonDisplayName="{attr_szoveg(nev)}"'
    tegla_attr = "" if teglalap is None else f' MPReg:Rectangle="{attr_szoveg(teglalap)}"'
    if alak == "attr":
        return f"<rdf:li{nev_attr}{tegla_attr}/>"
    if alak == "elem":
        nev_elem = "" if nev is None else f"<MPReg:PersonDisplayName>{elem_szoveg(nev)}</MPReg:PersonDisplayName>"
        tegla_elem = "" if teglalap is None else f"<MPReg:Rectangle>{elem_szoveg(teglalap)}</MPReg:Rectangle>"
        return f'<rdf:li rdf:parseType="Resource">{nev_elem}{tegla_elem}</rdf:li>'
    if alak == "leiras":
        return f"<rdf:li><rdf:Description{nev_attr}{tegla_attr}/></rdf:li>"
    raise ValueError(alak)


MP_ALAKOK = ("attr", "elem", "leiras")


def mp_lista(*regiok: str, tarolo: str = "rdf:Bag") -> str:
    return f"<MPRI:Regions><{tarolo}>" + "".join(regiok) + f"</{tarolo}></MPRI:Regions>"


def aux_objektiv_attr(ertek: str) -> str:
    return f' aux:Lens="{attr_szoveg(ertek)}"'


def aux_objektiv_elem(ertek: str) -> str:
    return f"<aux:Lens>{elem_szoveg(ertek)}</aux:Lens>"
