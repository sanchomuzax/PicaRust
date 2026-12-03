"""A mért XMP-csomag esetek (PicaRust #244): MWG/MP régiók, névterek, objektív, XML-alakok."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

from dataclasses import dataclass

from xmp_meres_kozos import NS_AUX, NS_MPREG, NS_MPRI, NS_MWG, NS_RDF, NS_ST
from xmp_meres_szerkezet import (
    MP_ALAKOK,
    MWG_ALAKOK,
    NEVTER_MIND,
    aux_objektiv_attr,
    aux_objektiv_elem,
    csomag,
    mp_lista,
    mp_regio,
    mwg_lista,
    mwg_regio,
    xpacket,
)


@dataclass(frozen=True)
class Ismetelt:
    """`eleje + kozep * db + vege`: nagy csomag a táblában tömören."""

    eleje: bytes
    kozep: bytes
    db: int
    vege: bytes

    def bajtok(self) -> bytes:
        return self.eleje + self.kozep * self.db + self.vege


Tartalom = bytes | Ismetelt
Eset = tuple[str, Tartalom]


def _mwg(*regiok: str) -> bytes:
    return csomag(mwg_lista(*regiok))


def _mp(*regiok: str) -> bytes:
    return csomag(mp_lista(*regiok))


def alak_esetek() -> list[Eset]:
    """Alapalakok: minden MWG- és MP-alak egy és két régióval."""
    esetek: list[Eset] = []
    for alak in MWG_ALAKOK:
        esetek.append((f"mwg_{alak}", _mwg(mwg_regio(alak))))
        esetek.append((f"mwg_{alak}_ketto", _mwg(mwg_regio(alak, "Anna"), mwg_regio(alak, "Béla"))))
    for alak in MP_ALAKOK:
        esetek.append((f"mp_{alak}", _mp(mp_regio(alak))))
        esetek.append((f"mp_{alak}_ketto", _mp(mp_regio(alak, "Anna"), mp_regio(alak, "Béla"))))
    for tarolo in ("rdf:Seq", "rdf:Alt"):
        esetek.append((f"mwg_{tarolo[4:].lower()}", csomag(mwg_lista(mwg_regio("attr"), tarolo=tarolo))))
        esetek.append((f"mp_{tarolo[4:].lower()}", csomag(mp_lista(mp_regio("attr"), tarolo=tarolo))))
    return esetek


def nev_esetek() -> list[Eset]:
    nevek = {
        "ascii": "Anna",
        "ekezetes": "Kovács Ádám",
        "cirill": "Анна Иванова",
        "kinai": "田中太郎",
        "arab": "أحمد",
        "emoji": "Anna \U0001F642",
        "kulso_szokoz": "  Anna  ",
        "tab_nl": "\t\nAnna\n\t",
        "nbsp": " Anna ",
        "nel": "\u0085Anna\u0085",
        "ideografikus_szokoz": "　Anna　",
        "belso_sortores": "Anna\nBéla",
        "belso_tab": "Anna\tBéla",
        "ures": "",
        "szokoz": "   ",
        "csak_tab_nl": "\t\n",
        "csak_nbsp": " ",
        "kis_nagy": "aNNa",
        "idezojelek": 'Anna "Annus" O\'Hara',
        "amper_kisebb": "A & B <C>",
        "hosszu": "N" * 300,
        "zws": "​Anna",
        "bom_jel": "﻿Anna",
    }
    esetek: list[Eset] = []
    mp_nevek = {"ascii", "ekezetes", "kulso_szokoz", "belso_sortores", "ures", "szokoz", "nbsp", "emoji"}
    for kulcs, nev in nevek.items():
        esetek.append((f"nev_{kulcs}_attr", _mwg(mwg_regio("attr", nev))))
        esetek.append((f"nev_{kulcs}_elem", _mwg(mwg_regio("elem", nev))))
        if kulcs in mp_nevek:
            esetek.append((f"nev_{kulcs}_mp", _mp(mp_regio("attr", nev))))
            esetek.append((f"nev_{kulcs}_mp_elem", _mp(mp_regio("elem", nev))))
    return esetek


ATTR_NYERS = {
    "entitasok", "karakter_dec", "karakter_hex", "karakter_ujsor", "karakter_nulla_zero", "karakter_nagy_x",
    "ismeretlen_entitas", "csupasz_amper", "cdata", "megjegyzes_a_szovegben", "kisebb_jel", "nagyobb_jel",
}


def nyers_nev_esetek() -> list[Eset]:
    """Entitás, karakterhivatkozás és CDATA a névben (nyers XML-szöveggel)."""
    lista = (
        ("entitasok", "&amp;&lt;&gt;&quot;&apos;"),
        ("karakter_dec", "&#75;&#225;ra"),
        ("karakter_hex", "&#x4B;&#xE1;ra"),
        ("karakter_nem_bmp", "Anna &#x1F642;"),
        ("karakter_ujsor", "A&#10;B"),
        ("karakter_tab", "&#9;Anna&#9;"),
        ("karakter_cr", "&#13;Anna"),
        ("karakter_nbsp", "&#160;Anna&#160;"),
        ("karakter_nulla_zero", "&#0;Anna"),
        ("karakter_vezerlo", "&#1;Anna"),
        ("karakter_nagy_x", "&#X41;nna"),
        ("karakter_hianyzo_pontosvesszo", "&#65nna"),
        ("karakter_vezeto_nullak", "&#000065;nna"),
        ("karakter_fffe", "&#xFFFE;Anna"),
        ("karakter_helyettes", "&#xD800;Anna"),
        ("karakter_tul_nagy", "&#x110000;Anna"),
        ("karakter_utolso", "&#x10FFFF;Anna"),
        ("karakter_fffd", "&#xFFFD;Anna"),
        ("ismeretlen_entitas", "Anna&nbsp;"),
        ("csupasz_amper", "Anna & Béla"),
        ("cdata", "<![CDATA[Anna & <Béla>]]>"),
        ("cdata_es_szoveg", "Anna <![CDATA[Béla]]> Cili"),
        ("cdata_ures", "<![CDATA[]]>"),
        ("cdata_csak_szokoz", "<![CDATA[   ]]>"),
        ("megjegyzes_a_szovegben", "An<!-- x -->na"),
        ("megjegyzes_csak", "<!-- x -->"),
        ("feldolgozasi_utasitas", "An<?pi x?>na"),
        ("cdata_lezaro_a_szovegben", "A]]>B"),
        ("zarojel_a_szovegben", "A]]B"),
        ("kisebb_jel", "A<B"),
        ("nagyobb_jel", "A>B"),
    )
    esetek: list[Eset] = []
    for kulcs, nyers in lista:
        sablon = (
            f'<rdf:li><rdf:Description mwg-rs:Type="Face"><mwg-rs:Name>{nyers}</mwg-rs:Name>'
            f'<mwg-rs:Area stArea:w="0.1" stArea:h="0.1"/></rdf:Description></rdf:li>'
        )
        esetek.append((f"nyers_nev_{kulcs}_elem", csomag(mwg_lista(sablon))))
        if kulcs not in ATTR_NYERS:
            continue
        attr_nyers = nyers.replace('"', "&quot;")
        sablon_attr = (
            f'<rdf:li mwg-rs:Name="{attr_nyers}" mwg-rs:Type="Face">'
            f'<mwg-rs:Area stArea:w="0.1" stArea:h="0.1"/></rdf:li>'
        )
        esetek.append((f"nyers_nev_{kulcs}_attr", csomag(mwg_lista(sablon_attr))))
    return esetek


def tipus_esetek() -> list[Eset]:
    tipusok = {
        "face": "Face", "kisbetu": "face", "nagybetu": "FACE", "vegyes": "fAcE",
        "szokozos": " Face ", "tabos": "\tFace\n", "nbsp": " Face", "pet": "Pet",
        "focus": "Focus", "barcode": "BarCode", "ures": "", "szokoz": " ", "teljes_szeles": "ＦＡＣＥ",
        "face_utan_szoveg": "Faces", "hosszu_s": "Faceſ", "torolt": "Fa ce",
    }
    esetek: list[Eset] = []
    for kulcs, tipus in tipusok.items():
        esetek.append((f"tipus_{kulcs}_attr", _mwg(mwg_regio("attr", tipus=tipus))))
        if kulcs in ("face", "nagybetu", "szokozos", "ures", "pet", "teljes_szeles"):
            esetek.append((f"tipus_{kulcs}_elem", _mwg(mwg_regio("elem", tipus=tipus))))
    esetek.append(("tipus_hianyzik_attr", _mwg(mwg_regio("attr", tipus=None))))
    esetek.append(("tipus_hianyzik_elem", _mwg(mwg_regio("elem", tipus=None))))
    esetek.append(("tipus_ures_elem_onzaro", csomag(mwg_lista(
        '<rdf:li><rdf:Description mwg-rs:Name="Anna"><mwg-rs:Type/><mwg-rs:Area stArea:w="1" stArea:h="1"/>'
        "</rdf:Description></rdf:li>"))))
    esetek.append(("tipus_ures_elem_nyitozaro", csomag(mwg_lista(
        '<rdf:li><rdf:Description mwg-rs:Name="Anna"><mwg-rs:Type></mwg-rs:Type><mwg-rs:Area stArea:w="1" '
        'stArea:h="1"/></rdf:Description></rdf:li>'))))
    esetek.append(("tipus_cdata", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Type><![CDATA[Face]]></mwg-rs:Type>'
        '<mwg-rs:Area stArea:w="1" stArea:h="1"/></rdf:li>'))))
    esetek.append(("tipus_attr_es_elem", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna" mwg-rs:Type="Face"><mwg-rs:Type>Pet</mwg-rs:Type>'
        '<mwg-rs:Area stArea:w="1" stArea:h="1"/></rdf:li>'))))
    esetek.append(("tipus_elem_gyerekkel", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Type><x>q</x>Face</mwg-rs:Type>'
        '<mwg-rs:Area stArea:w="1" stArea:h="1"/></rdf:li>'))))
    return esetek


SZAMOK = {
    "pozitiv": "0.1", "egesz": "2", "nulla": "0", "negativ_nulla": "-0", "nulla_tizedes": "0.0",
    "negativ": "-0.1", "szoveg": "abc", "ures": "", "szokoz": " ", "kornyezo_szokoz": "  0.2  ",
    "nbsp": " 0.2 ", "tab_nl": "\t0.3\n", "nan": "nan", "nan_nagy": "NaN", "nan_elojel": "-nan",
    "inf": "inf", "inf_nagy": "Infinity", "inf_negativ": "-inf", "inf_plusz": "+inf", "tulcsordulas": "1e999",
    "alulcsordulas": "1e-400", "legkisebb": "5e-324", "felvalto": "2e-324", "kitevos": "1E-3",
    "kitevo_jel": "1e+2", "kitevo_hianyzik": "1e", "pont_nelkul_vegen": "5.", "pont_elol": ".5",
    "csak_pont": ".", "elojel_plusz": "+0.5", "elojel_ketszer": "+-1", "alahuzas": "1_0", "alahuzas_vegen": "10_",
    "alahuzas_ketszer": "1__0", "alahuzas_pont_mellett": "1_.5", "alahuzas_kitevoben": "1e1_0",
    "alahuzas_elol": "_1", "arab_jegyek": "٣", "teljes_szeles_jegyek": "０.５",
    "devanagari": "१२", "hexa": "0x10", "vesszo": "1,5", "szokoz_belul": "1 5", "tobb_pont": "1.2.3",
    "nagy": "1" + "0" * 400, "hosszu_tizedes": "0." + "0" * 400 + "1", "szamjegy_felso_index": "²",
    "tort": "½", "romai": "Ⅵ", "kor_szamjegy": "①",
}


def terulet_esetek() -> list[Eset]:
    esetek: list[Eset] = []
    for kulcs, szam in SZAMOK.items():
        esetek.append((f"szeles_{kulcs}_attr", _mwg(mwg_regio("attr", szeles=szam))))
        if kulcs in ("pozitiv", "nulla", "szoveg", "nan", "alahuzas", "arab_jegyek", "negativ", "ures"):
            esetek.append((f"magas_{kulcs}_elem", _mwg(mwg_regio("elem", magas=szam))))
            esetek.append((f"mp_teglalap_{kulcs}", _mp(mp_regio("attr", teglalap=f"0.1, 0.2, {szam}, 0.4"))))
            esetek.append((f"mp_magas_{kulcs}", _mp(mp_regio("elem", teglalap=f"0.1,0.2,0.3,{szam}"))))
    for alak in MWG_ALAKOK:
        esetek.append((f"szeles_hianyzik_{alak}", _mwg(mwg_regio(alak, szeles=None))))
        esetek.append((f"magas_hianyzik_{alak}", _mwg(mwg_regio(alak, magas=None))))
        esetek.append((f"nulla_szeles_{alak}", _mwg(mwg_regio(alak, szeles="0"))))
    esetek.append(("terulet_nincs", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna" mwg-rs:Type="Face"/>'))))
    esetek.append(("terulet_ures_elem", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna" mwg-rs:Type="Face"><mwg-rs:Area/></rdf:li>'))))
    esetek.append(("terulet_attr_a_li_en_es_ures_area", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna" stArea:w="1" stArea:h="1"><mwg-rs:Area/></rdf:li>'))))
    esetek.append(("terulet_elem_a_li_alatt", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><stArea:w>1</stArea:w><stArea:h>1</stArea:h></rdf:li>'))))
    esetek.append(("terulet_ket_area", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Area stArea:w="0" stArea:h="0"/>'
        '<mwg-rs:Area stArea:w="1" stArea:h="1"/></rdf:li>'))))
    esetek.append(("terulet_ket_description", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Area><rdf:Description stArea:w="0" stArea:h="0"/>'
        '<rdf:Description stArea:w="1" stArea:h="1"/></mwg-rs:Area></rdf:li>'))))
    esetek.append(("terulet_description_es_szoveg", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Area>x<rdf:Description stArea:w="1" stArea:h="1"/>'
        "</mwg-rs:Area></rdf:li>"))))
    esetek.append(("terulet_attr_es_elem_w", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Area stArea:w="1" stArea:h="1"><stArea:w>0</stArea:w>'
        "</mwg-rs:Area></rdf:li>"))))
    esetek.append(("terulet_elem_w_ures_attr_nem", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Area stArea:w=""><stArea:w>1</stArea:w><stArea:h>1</stArea:h>'
        "</mwg-rs:Area></rdf:li>"))))
    esetek.append(("terulet_elem_ures_onzaro", csomag(mwg_lista(
        '<rdf:li mwg-rs:Name="Anna"><mwg-rs:Area><stArea:w/><stArea:h/></mwg-rs:Area></rdf:li>'))))
    for darab in (0, 1, 2, 3, 5, 6):
        esetek.append((f"mp_reszek_{darab}", _mp(mp_regio("attr", teglalap=",".join(["0.5"] * darab)))))
    esetek.append(("mp_teglalap_hianyzik", _mp(mp_regio("attr", teglalap=None))))
    esetek.append(("mp_teglalap_ures", _mp(mp_regio("attr", teglalap=""))))
    esetek.append(("mp_teglalap_csak_vesszok", _mp(mp_regio("attr", teglalap=",,,"))))
    esetek.append(("mp_teglalap_pontosvesszo", _mp(mp_regio("attr", teglalap="0.1;0.2;0.3;0.4"))))
    esetek.append(("mp_teglalap_szokozzel_elvalasztva", _mp(mp_regio("attr", teglalap="0.1 0.2 0.3 0.4"))))
    return esetek


def kiszoritas_esetek() -> list[Eset]:
    """A két régiórendszer együtt; az érvényes MWG-név kiszorítja az MP-t."""
    mwg_jo = mwg_regio("attr", "MwgAnna")
    mwg_rossz_nev = mwg_regio("attr", "")
    mwg_rossz_tipus = mwg_regio("attr", "MwgPet", tipus="Pet")
    mwg_rossz_meret = mwg_regio("attr", "MwgNulla", szeles="0")
    mp_jo = mp_regio("attr", "MpBéla")
    mp_rossz = mp_regio("attr", "MpNulla", teglalap="0,0,0,0")
    esetek: list[Eset] = [
        ("ketto_mwg_jo_mp_jo", csomag(mwg_lista(mwg_jo) + mp_lista(mp_jo))),
        ("ketto_mp_elobb_mwg_jo", csomag(mp_lista(mp_jo) + mwg_lista(mwg_jo))),
        ("ketto_mwg_csupa_ures_nev", csomag(mwg_lista(mwg_rossz_nev) + mp_lista(mp_jo))),
        ("ketto_mwg_csupa_rossz_tipus", csomag(mwg_lista(mwg_rossz_tipus) + mp_lista(mp_jo))),
        ("ketto_mwg_csupa_rossz_meret", csomag(mwg_lista(mwg_rossz_meret) + mp_lista(mp_jo))),
        ("ketto_mwg_vegyes_jo_es_rossz", csomag(mwg_lista(mwg_rossz_nev, mwg_jo, mwg_rossz_tipus) + mp_lista(mp_jo))),
        ("ketto_mwg_ures_lista", csomag(mwg_lista() + mp_lista(mp_jo))),
        ("ketto_mwg_nincs_mp_rossz", csomag(mp_lista(mp_rossz))),
        ("ketto_mwg_jo_mp_rossz", csomag(mwg_lista(mwg_jo) + mp_lista(mp_rossz))),
        ("ketto_mwg_rossz_mp_rossz", csomag(mwg_lista(mwg_rossz_nev) + mp_lista(mp_rossz))),
        ("ketto_mp_tobb_mwg_egy", csomag(mwg_lista(mwg_jo) + mp_lista(mp_jo, mp_regio("attr", "MpCili")))),
        ("ketto_mwg_tobb_mp_egy", csomag(mwg_lista(mwg_jo, mwg_regio("attr", "MwgDora")) + mp_lista(mp_jo))),
        ("ketto_kulon_description", (
            f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF {NEVTER_MIND}>'
            f'<rdf:Description rdf:about="">{mp_lista(mp_jo)}</rdf:Description>'
            f'<rdf:Description rdf:about="">{mwg_lista(mwg_jo)}</rdf:Description>'
            "</rdf:RDF></x:xmpmeta>").encode()),
        ("ketto_mp_regi_alakok", csomag(mwg_lista(mwg_regio("elem", "MwgElem")) + mp_lista(mp_regio("leiras", "MpLeiras")))),
        ("ketto_mwg_ures_nev_elem_mp_jo", csomag(mwg_lista(mwg_regio("elem", "")) + mp_lista(mp_jo))),
    ]
    return esetek


def szerkezet_esetek() -> list[Eset]:
    """Sorrend, ismétlődés, beágyazás."""
    nevek = ["Zsuzsa", "Anna", "Béla", "Anna", "Cili"]
    esetek: list[Eset] = [
        ("sorrend_mwg_dokumentum", _mwg(*(mwg_regio("attr", nev) for nev in nevek))),
        ("sorrend_mp_dokumentum", _mp(*(mp_regio("attr", nev) for nev in nevek))),
        ("sorrend_vegyes_alakok", _mwg(
            mwg_regio("attr", "A1"), mwg_regio("elem", "B2"), mwg_regio("leiras", "C3"),
            mwg_regio("lr", "D4"), mwg_regio("vegyes", "E5"), mwg_regio("teruletnelkul", "F6"))),
        ("ismetlodo_nevek", _mwg(mwg_regio("attr", "Anna"), mwg_regio("attr", "Anna"), mwg_regio("attr", "Anna"))),
        ("ket_regiolista", csomag(
            mwg_lista(mwg_regio("attr", "Elso")) + mwg_lista(mwg_regio("attr", "Masodik")))),
        ("beagyazott_regiolista", csomag(
            '<mwg-rs:RegionList><rdf:Bag><rdf:li mwg-rs:Name="Kulso"><mwg-rs:Area stArea:w="1" stArea:h="1"/>'
            '<mwg-rs:RegionList><rdf:Bag>' + mwg_regio("attr", "Belso")
            + "</rdf:Bag></mwg-rs:RegionList></rdf:li></rdf:Bag></mwg-rs:RegionList>")),
        ("beagyazott_regiolista_ketszer_szamolt", csomag(
            "<mwg-rs:RegionList><mwg-rs:RegionList>" + mwg_regio("attr", "Dupla")
            + "</mwg-rs:RegionList></mwg-rs:RegionList>")),
        ("harom_szint_regiolista", csomag(
            "<mwg-rs:RegionList><mwg-rs:RegionList><mwg-rs:RegionList>" + mwg_regio("attr", "Haromszor")
            + "</mwg-rs:RegionList></mwg-rs:RegionList></mwg-rs:RegionList>")),
        ("beagyazott_li", _mwg(
            '<rdf:li mwg-rs:Name="Kulso" mwg-rs:Type="Face"><mwg-rs:Area stArea:w="1" stArea:h="1"/>'
            '<mwg-rs:Extensions><rdf:Bag>' + mwg_regio("attr", "Bennulakó")
            + "</rdf:Bag></mwg-rs:Extensions></rdf:li>")),
        ("li_a_regiolistan_kivul", csomag(
            mwg_regio("attr", "Kivul") + mwg_lista(mwg_regio("attr", "Bent")))),
        ("li_egyetlen_description_gyerek_plusz_szoveg", csomag(mwg_lista(
            '<rdf:li>x<rdf:Description mwg-rs:Name="Anna" mwg-rs:Type="Face"><mwg-rs:Area stArea:w="1" '
            'stArea:h="1"/></rdf:Description></rdf:li>'))),
        ("li_ket_description", csomag(mwg_lista(
            '<rdf:li><rdf:Description mwg-rs:Name="Egy"/><rdf:Description mwg-rs:Name="Ketto" '
            'stArea:w="1" stArea:h="1"/></rdf:li>'))),
        ("li_description_description", csomag(mwg_lista(
            '<rdf:li><rdf:Description><rdf:Description mwg-rs:Name="Anna" stArea:w="1" stArea:h="1"/>'
            "</rdf:Description></rdf:li>"))),
        ("li_description_megjegyzessel", csomag(mwg_lista(
            '<rdf:li><!-- k --><rdf:Description mwg-rs:Name="Anna" stArea:w="1" stArea:h="1"/><!-- v -->'
            "</rdf:li>"))),
        ("li_description_es_nev_elem", csomag(mwg_lista(
            '<rdf:li><rdf:Description stArea:w="1" stArea:h="1"/><mwg-rs:Name>Kint</mwg-rs:Name></rdf:li>'))),
        ("regiok_kulon_description_blokkokban", (
            f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF {NEVTER_MIND}>'
            f'<rdf:Description rdf:about="">{mwg_lista(mwg_regio("attr", "Elso"))}</rdf:Description>'
            f'<rdf:Description rdf:about="">{mwg_lista(mwg_regio("attr", "Masodik"))}</rdf:Description>'
            "</rdf:RDF></x:xmpmeta>").encode()),
        ("regiolista_a_gyokerben", (
            f'<mwg-rs:RegionList xmlns:mwg-rs="{NS_MWG}" xmlns:rdf="{NS_RDF}" xmlns:stArea="{NS_ST}">'
            + mwg_regio("attr", "Gyoker") + "</mwg-rs:RegionList>").encode()),
        ("mp_regions_a_gyokerben", (
            f'<MPRI:Regions xmlns:MPRI="{NS_MPRI}" xmlns:rdf="{NS_RDF}" xmlns:MPReg="{NS_MPREG}">'
            + mp_regio("attr", "Gyoker") + "</MPRI:Regions>").encode()),
        ("mp_beagyazott_regions", csomag(
            "<MPRI:Regions><MPRI:Regions>" + mp_regio("attr", "Dupla") + "</MPRI:Regions></MPRI:Regions>")),
        ("mp_regions_es_regionlist", csomag(
            "<MPRI:Regions><MPRI:RegionList><rdf:Bag>" + mp_regio("attr", "Lista")
            + "</rdf:Bag></MPRI:RegionList></MPRI:Regions>")),
        ("mwg_regiok_elem_regiolista_nelkul", csomag(
            '<mwg-rs:Regions rdf:parseType="Resource"><rdf:Bag>' + mwg_regio("attr", "Nincs")
            + "</rdf:Bag></mwg-rs:Regions>")),
        ("regiolista_ures", csomag("<mwg-rs:RegionList/>")),
        ("regio_nev_mp_nevtere_mwg_lista_alatt", csomag(
            "<mwg-rs:RegionList><rdf:Bag>" + mp_regio("attr", "MpAlatt") + "</rdf:Bag></mwg-rs:RegionList>")),
        ("mwg_nev_mp_lista_alatt", csomag(
            "<MPRI:Regions><rdf:Bag>" + mwg_regio("attr", "MwgAlatt") + "</rdf:Bag></MPRI:Regions>")),
    ]
    return esetek
