"""Névtér-, objektív-, XML-alak és hibás csomag esetek a mérőszkripthez (PicaRust #244)."""
from __future__ import annotations

import sys

sys.dont_write_bytecode = True

import random

from xmp_meres_csomagok import Eset, Ismetelt, _mp, _mwg
from xmp_meres_kozos import NS_AUX, NS_MPREG, NS_MPRI, NS_MWG, NS_RDF, NS_ST
from xmp_meres_szerkezet import (
    NEVTER_MIND,
    attr_szoveg,
    aux_objektiv_attr,
    aux_objektiv_elem,
    csomag,
    elem_szoveg,
    mp_lista,
    mp_regio,
    mwg_lista,
    mwg_regio,
    xpacket,
)


def _nyers(szoveg: str) -> bytes:
    return szoveg.encode("utf-8")


def nevter_esetek() -> list[Eset]:
    """Névtér-előtag átnevezése, alapértelmezett névtér, hatókör, rossz URI."""
    def sablon(rdf: str = "rdf", mwg: str = "mwg-rs", st: str = "stArea", uri_mwg: str = NS_MWG,
               uri_rdf: str = NS_RDF, uri_st: str = NS_ST) -> bytes:
        return _nyers(
            f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><{rdf}:RDF xmlns:{rdf}="{uri_rdf}" xmlns:{mwg}="{uri_mwg}" '
            f'xmlns:{st}="{uri_st}"><{rdf}:Description {rdf}:about="">'
            f'<{mwg}:RegionList><{rdf}:Bag><{rdf}:li {mwg}:Name="Anna" {mwg}:Type="Face">'
            f'<{mwg}:Area {st}:w="0.1" {st}:h="0.1"/></{rdf}:li></{rdf}:Bag></{mwg}:RegionList>'
            f"</{rdf}:Description></{rdf}:RDF></x:xmpmeta>")

    esetek: list[Eset] = [
        ("nevter_alap", sablon()),
        ("nevter_atnevezett_mwg", sablon(mwg="r")),
        ("nevter_atnevezett_rdf", sablon(rdf="foo")),
        ("nevter_atnevezett_st", sablon(st="a")),
        ("nevter_mind_atnevezett", sablon(rdf="q", mwg="w", st="e")),
        ("nevter_hosszu_elotag", sablon(mwg="metadata-working-group-regions")),
        ("nevter_pont_kotojel_elotag", sablon(mwg="m.w-g_1")),
        ("nevter_ekezetes_elotag", sablon(mwg="régió")),
        ("nevter_rossz_mwg_uri", sablon(uri_mwg=NS_MWG.replace("http:", "https:"))),
        ("nevter_mwg_uri_vegen_nincs_per", sablon(uri_mwg=NS_MWG.rstrip("/"))),
        ("nevter_mwg_uri_nagybetu", sablon(uri_mwg=NS_MWG.replace("regions", "Regions"))),
        ("nevter_rossz_rdf_uri", sablon(uri_rdf=NS_RDF.rstrip("#"))),
        ("nevter_rossz_st_uri", sablon(uri_st=NS_ST.rstrip("#"))),
        ("nevter_mwg_uri_ures_elotaggal", sablon(uri_mwg="")),
    ]
    esetek.append(("nevter_alapertelmezett_rdf", _nyers(
        f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><RDF xmlns="{NS_RDF}" xmlns:mwg-rs="{NS_MWG}" '
        f'xmlns:stArea="{NS_ST}"><Description about=""><mwg-rs:RegionList><Bag>'
        '<li mwg-rs:Name="Anna" mwg-rs:Type="Face"><mwg-rs:Area stArea:w="0.1" stArea:h="0.1"/></li>'
        "</Bag></mwg-rs:RegionList></Description></RDF></x:xmpmeta>")))
    esetek.append(("nevter_alapertelmezett_mwg_elemekre", _nyers(
        f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:stArea="{NS_ST}">'
        f'<rdf:Description><RegionList xmlns="{NS_MWG}"><rdf:Bag><rdf:li xmlns:mwg-rs="{NS_MWG}" '
        'mwg-rs:Name="Anna" mwg-rs:Type="Face"><Area xmlns:s="http://ns.adobe.com/xap/1.0/sType/Area#" '
        's:w="0.1" s:h="0.1"/></rdf:li></rdf:Bag></RegionList></rdf:Description></rdf:RDF></x:xmpmeta>')))
    esetek.append(("nevter_attr_nem_oroklodik_az_alapertelmezettet", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:stArea="{NS_ST}" xmlns="{NS_MWG}">'
        '<RegionList><rdf:Bag><rdf:li Name="Anna" Type="Face"><Area stArea:w="1" stArea:h="1"/></rdf:li>'
        "</rdf:Bag></RegionList></rdf:RDF>")))
    esetek.append(("nevter_a_belso_elemen", _nyers(
        f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="{NS_RDF}"><rdf:Description>'
        f'<mwg-rs:RegionList xmlns:mwg-rs="{NS_MWG}"><rdf:Bag><rdf:li xmlns:stArea="{NS_ST}" mwg-rs:Name="Anna" '
        'mwg-rs:Type="Face"><mwg-rs:Area stArea:w="1" stArea:h="1"/></rdf:li></rdf:Bag></mwg-rs:RegionList>'
        "</rdf:Description></rdf:RDF></x:xmpmeta>")))
    esetek.append(("nevter_hatokor_kint_nem_ervenyes", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}"><rdf:Description><rdf:Bag xmlns:mwg-rs="{NS_MWG}"/>'
        '<mwg-rs:RegionList/></rdf:Description></rdf:RDF>')))
    esetek.append(("nevter_elotag_felulirva_belul", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:m="{NS_MWG}" xmlns:stArea="{NS_ST}"><rdf:Description>'
        '<m:RegionList><rdf:Bag><rdf:li m:Name="Elso" stArea:w="1" stArea:h="1"/>'
        '<rdf:li xmlns:m="urn:masik" m:Name="Masodik" stArea:w="1" stArea:h="1"/>'
        '<rdf:li m:Name="Harmadik" stArea:w="1" stArea:h="1"/></rdf:Bag></m:RegionList>'
        "</rdf:Description></rdf:RDF>")))
    esetek.append(("nevter_hatokor_kint_nem_ervenyes_zart_cimkevel", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:stArea="{NS_ST}"><rdf:Description>'
        f'<rdf:Bag xmlns:mwg-rs="{NS_MWG}"></rdf:Bag><mwg-rs:RegionList><rdf:Bag>'
        '<rdf:li mwg-rs:Name="Anna" stArea:w="1" stArea:h="1"/></rdf:Bag></mwg-rs:RegionList>'
        "</rdf:Description></rdf:RDF>")))
    esetek.append(("nevter_elotag_felulirva_belul_zart_cimkevel", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:m="{NS_MWG}" xmlns:stArea="{NS_ST}"><rdf:Description>'
        '<m:RegionList><rdf:Bag><rdf:li m:Name="Elso" stArea:w="1" stArea:h="1"/>'
        '<rdf:li xmlns:m="urn:masik" m:Name="Masodik" stArea:w="1" stArea:h="1"></rdf:li>'
        '<rdf:li m:Name="Harmadik" stArea:w="1" stArea:h="1"/></rdf:Bag></m:RegionList>'
        "</rdf:Description></rdf:RDF>")))
    esetek.append(("nevter_ket_elotag_ugyanarra_az_uri_ra", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:a="{NS_MWG}" xmlns:b="{NS_MWG}" xmlns:stArea="{NS_ST}">'
        '<rdf:Description><a:RegionList><rdf:Bag><rdf:li a:Name="Elso" stArea:w="1" stArea:h="1"/>'
        '<rdf:li b:Name="Masodik" stArea:w="1" stArea:h="1"/></rdf:Bag></b:RegionList></rdf:Description></rdf:RDF>')))
    esetek.append(("nevter_ugyanaz_ketszer_attr", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:a="{NS_MWG}" xmlns:b="{NS_MWG}" xmlns:stArea="{NS_ST}">'
        '<rdf:Description><a:RegionList><rdf:Bag><rdf:li a:Name="Elso" b:Name="Masodik" stArea:w="1" '
        'stArea:h="1"/></rdf:Bag></a:RegionList></rdf:Description></rdf:RDF>')))
    esetek.append(("nevter_nincs_deklaralva", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}"><rdf:Description><mwg-rs:RegionList/></rdf:Description></rdf:RDF>')))
    esetek.append(("nevter_attr_elotag_nincs_deklaralva", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}"><rdf:Description mwg-rs:Name="Anna"/></rdf:RDF>')))
    esetek.append(("nevter_xml_lang", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:mwg-rs="{NS_MWG}" xmlns:stArea="{NS_ST}"><rdf:Description>'
        '<mwg-rs:RegionList xml:lang="hu"><rdf:Bag><rdf:li mwg-rs:Name="Anna" stArea:w="1" stArea:h="1" '
        'xml:space="preserve"/></rdf:Bag></mwg-rs:RegionList></rdf:Description></rdf:RDF>')))
    esetek.append(("nevter_xml_elotag_ujradeklaralva_jo", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:xml="http://www.w3.org/XML/1998/namespace" '
        f'xmlns:mwg-rs="{NS_MWG}" xmlns:stArea="{NS_ST}"><rdf:Description><mwg-rs:RegionList><rdf:Bag>'
        '<rdf:li mwg-rs:Name="Anna" stArea:w="1" stArea:h="1"/></rdf:Bag></mwg-rs:RegionList>'
        "</rdf:Description></rdf:RDF>")))
    esetek.append(("nevter_xml_elotag_masra_kotve", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:xml="urn:x"><rdf:Description/></rdf:RDF>')))
    esetek.append(("nevter_xmlns_elotag_deklaralva", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:xmlns="urn:x"><rdf:Description/></rdf:RDF>')))
    esetek.append(("nevter_uri_az_xml_nevter", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:p="http://www.w3.org/XML/1998/namespace"><rdf:Description/></rdf:RDF>')))
    esetek.append(("nevter_elotag_ures_uri", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:p=""><rdf:Description/></rdf:RDF>')))
    esetek.append(("nevter_alapertelmezett_visszavonva", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns="urn:x"><rdf:Description xmlns=""/></rdf:RDF>')))
    esetek.append(("nevter_alapertelmezett_xml_uri", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns="http://www.w3.org/XML/1998/namespace"/>')))
    esetek.append(("nevter_ketszer_ugyanaz_az_elotag", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:p="a" xmlns:p="b"/>')))
    esetek.append(("nevter_ketszer_alapertelmezett", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns="a" xmlns="b"/>')))
    esetek.append(("nevter_uri_entitassal", _nyers(
        f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:mwg-rs="{NS_MWG}&amp;" xmlns:stArea="{NS_ST}"><rdf:Description>'
        '<mwg-rs:RegionList/></rdf:Description></rdf:RDF>')))
    return esetek


def objektiv_esetek() -> list[Eset]:
    def leiras(belso: str, attr: str = "") -> bytes:
        return csomag(f"<rdf:Description{attr}>{belso}</rdf:Description>")

    ertekek = {
        "alap": "EF 24-70mm f/2.8L II USM", "ekezetes": "Objektív Ő 50mm", "szokozos": "  EF 50mm  ",
        "tabos": "\tEF 50mm\n", "nbsp": " EF 50mm ", "ures": "", "szokoz": "   ", "hosszu": "L" * 300,
        "cirill": "Объектив 35мм", "emoji": "Lens \U0001F4F7", "belso_sortores": "EF\n50mm",
    }
    esetek: list[Eset] = []
    for kulcs, ertek in ertekek.items():
        esetek.append((f"lens_{kulcs}_attr", csomag("", leiras_attr=aux_objektiv_attr(ertek))))
        esetek.append((f"lens_{kulcs}_elem", csomag(aux_objektiv_elem(ertek))))
    esetek += [
        ("lens_attr_es_elem", csomag("<aux:Lens>Elem</aux:Lens>", leiras_attr=' aux:Lens="Attr"')),
        ("lens_ures_attr_es_elem", csomag("<aux:Lens>Elem</aux:Lens>", leiras_attr=' aux:Lens=""')),
        ("lens_ures_elem_utan_masik_description", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description><aux:Lens/></rdf:Description>'
            "<rdf:Description><aux:Lens>Masodik</aux:Lens></rdf:Description></rdf:RDF>")),
        ("lens_ures_nyitozaro_utan_masik", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description><aux:Lens></aux:Lens>'
            "</rdf:Description><rdf:Description><aux:Lens>Masodik</aux:Lens></rdf:Description></rdf:RDF>")),
        ("lens_ures_attr_utan_masik", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description aux:Lens=""/>'
            "<rdf:Description><aux:Lens>Masodik</aux:Lens></rdf:Description></rdf:RDF>")),
        ("lens_szokozos_elem_utan_masik", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description><aux:Lens>  </aux:Lens>'
            "</rdf:Description><rdf:Description><aux:Lens>Masodik</aux:Lens></rdf:Description></rdf:RDF>")),
        ("lens_elso_nyer", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description><aux:Lens>Elso</aux:Lens>'
            "</rdf:Description><rdf:Description><aux:Lens>Masodik</aux:Lens></rdf:Description></rdf:RDF>")),
        ("lens_ket_elem_egy_description", leiras("<aux:Lens>Elso</aux:Lens><aux:Lens>Masodik</aux:Lens>")),
        ("lens_nem_description_elemben", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><x aux:Lens="Kivul"/>'
            "<y><aux:Lens>Kivul2</aux:Lens></y></rdf:RDF>")),
        ("lens_nem_kozvetlen_gyerek", leiras("<x><aux:Lens>Mely</aux:Lens></x>")),
        ("lens_alt_szerkezet", leiras("<aux:Lens><rdf:Alt><rdf:li>Alt</rdf:li></rdf:Alt></aux:Lens>")),
        ("lens_szoveg_gyerek_elott", leiras("<aux:Lens>Szoveg<b/>Farok</aux:Lens>")),
        ("lens_gyerek_elol_szoveg_utana", leiras("<aux:Lens><b/>Farok</aux:Lens>")),
        ("lens_cdata", leiras("<aux:Lens><![CDATA[EF 50 <f/1.8>]]></aux:Lens>")),
        ("lens_entitas", leiras("<aux:Lens>EF &amp; 50&#109;m &#x1F4F7;</aux:Lens>")),
        ("lens_megjegyzes_a_szovegben", leiras("<aux:Lens>EF <!-- x -->50</aux:Lens>")),
        ("lens_gyoker_description", _nyers(f'<rdf:Description xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}" aux:Lens="Gyoker"/>')),
        ("lens_beagyazott_description", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description>'
            '<rdf:Description aux:Lens="Belso"/></rdf:Description></rdf:RDF>')),
        ("lens_rossz_nevter", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}x"><rdf:Description aux:Lens="Rossz"/></rdf:RDF>')),
        ("lens_atnevezett_elotag", _nyers(
            f'<r:RDF xmlns:r="{NS_RDF}" xmlns:q="{NS_AUX}"><r:Description q:Lens="Atnevezett"/></r:RDF>')),
        ("lens_nincs_elotag_attr", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description Lens="Elotag_nelkul"/></rdf:RDF>')),
        ("lens_alapertelmezett_nevter_elem", _nyers(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}"><rdf:Description><Lens xmlns="{NS_AUX}">Alapertelmezett</Lens>'
            "</rdf:Description></rdf:RDF>")),
        ("lens_szo_nincs_a_csomagban", leiras("<aux:Optika>x</aux:Optika>")),
        ("lens_szo_van_de_nem_aux", leiras("<x:Lens xmlns:x='urn:x'>Mas</x:Lens>")),
        ("lens_szo_csak_szovegben", leiras("<a>Lens</a>")),
        ("lens_kis_l", leiras("<aux:lens>kisbetu</aux:lens>")),
        ("lens_es_regiok", csomag(mwg_lista(mwg_regio("attr", "Anna")) + "<aux:Lens>EF 50mm</aux:Lens>")),
        ("lens_csak_regio_hibas_lens_szoveg_utan", csomag(mwg_lista(mwg_regio("attr", "Anna")) + "<aux:LensInfo>x</aux:LensInfo>")),
    ]
    return esetek


def xml_alak_esetek() -> list[Eset]:
    """Burkok, deklaráció, kódolás, BOM, párna, megjegyzés, PI, DOCTYPE."""
    belso = mwg_lista(mwg_regio("attr", "Anna")) + "<aux:Lens>EF 50mm</aux:Lens>"
    alap = csomag(belso).decode("utf-8")
    teljes = csomag(belso, meta=True).decode("utf-8")
    esetek: list[Eset] = [
        ("xpacket_burok", xpacket(belso)),
        ("xpacket_szokoz_parna", xpacket(belso, (" " * 99 + "\n") * 20)),
        ("xpacket_nul_parna", xpacket(belso) + b"\x00" * 64),
        ("xpacket_nul_elol", b"\x00\x00" + xpacket(belso)),
        ("xpacket_nul_es_szokoz_vegen", xpacket(belso) + b"\x00 \x00\n\r\t \x00"),
        ("xpacket_tab_nl_elol_vegen", b"\t\r\n " + xpacket(belso) + b" \n\t\r"),
        ("xpacket_vt_ff_elol", b"\x0b" + xpacket(belso)),
        ("xpacket_vt_ff_vegen", xpacket(belso) + b"\x0c"),
        ("xpacket_csak_a_pi_nelkul", _nyers(alap)),
        ("xpacket_ket_burok", xpacket(belso) + xpacket(belso)),
        ("xpacket_csak_bevezeto_pi", _nyers('<?xpacket begin="" id="x"?>' + alap)),
        ("xpacket_pi_a_gyoker_utan", _nyers(alap + '<?xpacket end="w"?>')),
        ("xml_deklaracio_utf8", _nyers('<?xml version="1.0" encoding="UTF-8"?>' + alap)),
        ("xml_deklaracio_kisbetus_utf8", _nyers('<?xml version="1.0" encoding="utf-8"?>' + alap)),
        ("xml_deklaracio_nincs_kodolas", _nyers('<?xml version="1.0"?>' + alap)),
        ("xml_deklaracio_aposztrof", _nyers("<?xml version='1.0' encoding='UTF-8'?>" + alap)),
        ("xml_deklaracio_standalone", _nyers('<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' + alap)),
        ("xml_deklaracio_standalone_rossz", _nyers('<?xml version="1.0" standalone="maybe"?>' + alap)),
        ("xml_deklaracio_verzio_1_1", _nyers('<?xml version="1.1"?>' + alap)),
        ("xml_deklaracio_verzio_2_0", _nyers('<?xml version="2.0"?>' + alap)),
        ("xml_deklaracio_verzio_1_99", _nyers('<?xml version="1.99"?>' + alap)),
        ("xml_deklaracio_verzio_ures", _nyers('<?xml version=""?>' + alap)),
        ("xml_deklaracio_verzio_betus", _nyers('<?xml version="abc"?>' + alap)),
        ("xml_deklaracio_verzio_pont_kotojel_alahuzas", _nyers('<?xml version="x_y-z.9"?>' + alap)),
        ("xml_deklaracio_verzio_szokoz_a_vegen", _nyers('<?xml version="1.0 "?>' + alap)),
        ("xml_deklaracio_verzio_kettospont", _nyers('<?xml version="1:0"?>' + alap)),
        ("xml_deklaracio_verzio_ekezetes", _nyers('<?xml version="é"?>' + alap)),
        ("xml_deklaracio_verzio_hianyzik", _nyers('<?xml encoding="UTF-8"?>' + alap)),
        ("xml_deklaracio_forditott_sorrend", _nyers('<?xml encoding="UTF-8" version="1.0"?>' + alap)),
        ("xml_deklaracio_szokoz_nelkul", _nyers('<?xml version="1.0"encoding="UTF-8"?>' + alap)),
        ("xml_deklaracio_extra_attr", _nyers('<?xml version="1.0" foo="x"?>' + alap)),
        ("xml_deklaracio_sortores", _nyers('<?xml\nversion="1.0"\nencoding="UTF-8"\n?>' + alap)),
        ("xml_deklaracio_szokoz_a_pi_elott", _nyers(' <?xml version="1.0"?>' + alap)),
        ("xml_deklaracio_xpacket_utan", _nyers('<?xpacket begin="x" id="y"?><?xml version="1.0"?>' + alap)),
        ("xml_deklaracio_megjegyzes_utan", _nyers('<!-- x --><?xml version="1.0"?>' + alap)),
        ("xml_deklaracio_ures_kodolas", _nyers('<?xml version="1.0" encoding=""?>' + alap)),
        ("xml_deklaracio_rossz_kodolasnev", _nyers('<?xml version="1.0" encoding="1x"?>' + alap)),
        ("xml_deklaracio_utf16_8biten", _nyers('<?xml version="1.0" encoding="UTF-16"?>' + alap)),
        ("xml_deklaracio_utf16le_8biten", _nyers('<?xml version="1.0" encoding="UTF-16LE"?>' + alap)),
        ("xml_deklaracio_utf32", _nyers('<?xml version="1.0" encoding="UTF-32"?>' + alap)),
        ("xml_deklaracio_ismeretlen_kodolas_kivetel", _nyers('<?xml version="1.0" encoding="foo"?>' + alap)),
        ("xml_deklaracio_utf8_kotojel_nelkul", _nyers('<?xml version="1.0" encoding="utf8"?>' + alap)),
        ("xml_deklaracio_lezaratlan", _nyers('<?xml version="1.0">' + alap)),
        ("xml_deklaracio_nagy_xml_pi", _nyers('<?XML version="1.0"?>' + alap)),
        ("xml_pi_xml_stylesheet", _nyers('<?xml-stylesheet href="x"?>' + alap)),
        ("xml_pi_xmlfoo", _nyers("<?xmlfoo x?>" + alap)),
        ("xml_pi_xml_nagybetu_a_gyoker_utan", _nyers(alap + "<?XML x?>")),
        ("xml_pi_ures_adat", _nyers("<?p?>" + alap)),
        ("xml_pi_kettospont", _nyers("<?a:b x?>" + alap)),
        ("xml_pi_lezaratlan", _nyers("<?p x" + alap)),
        ("xml_pi_nagyobb_jel_az_adatban", _nyers("<?p > ?>" + alap)),
        ("xml_pi_a_gyoker_belsejeben", _nyers(alap.replace("<rdf:Description", "<?p x?><rdf:Description", 1))),
        ("xml_pi_a_regiolista_belsejeben", _nyers(alap.replace("<rdf:Bag>", "<?p x?><rdf:Bag>", 1))),
        ("xml_megjegyzes_a_gyoker_elott_es_utan", _nyers("<!-- a -->" + alap + "<!-- b -->")),
        ("xml_megjegyzes_a_listaban", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!-- x -->", 1))),
        ("xml_megjegyzes_ket_kotojellel", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!-- a -- b -->", 1))),
        ("xml_megjegyzes_harom_kotojel_a_vegen", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!-- a --->", 1))),
        ("xml_megjegyzes_ures", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!---->", 1))),
        ("xml_megjegyzes_kotojellel_kezdve", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!--- x -->", 1))),
        ("xml_megjegyzes_lezaratlan", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!-- x ", 1))),
        ("xml_megjegyzes_vezerlo_jel", b"<!-- \x01 -->" + _nyers(alap)),
        ("xml_megjegyzes_gyoker_utan_rossz", _nyers(alap + "<!-- a -- b -->")),
        ("xml_doctype_egyszeru", _nyers("<!DOCTYPE rdf:RDF>" + alap)),
        ("xml_doctype_system", _nyers('<!DOCTYPE x SYSTEM "x.dtd">' + alap)),
        ("xml_doctype_public", _nyers('<!DOCTYPE x PUBLIC "-//x" "y.dtd">' + alap)),
        ("xml_doctype_ures_reszhalmaz", _nyers("<!DOCTYPE x []>" + alap)),
        ("xml_doctype_kisbetus", _nyers("<!doctype x>" + alap)),
        ("xml_doctype_ketszer", _nyers("<!DOCTYPE x><!DOCTYPE x>" + alap)),
        ("xml_doctype_a_gyoker_utan", _nyers(alap + "<!DOCTYPE x>")),
        ("xml_doctype_a_gyokerben", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag><!DOCTYPE x>", 1))),
        ("xml_doctype_megjegyzes_utan", _nyers("<!-- x --><!DOCTYPE x>" + alap)),
        ("xml_doctype_ismeretlen_entitas_kulso", _nyers('<!DOCTYPE x SYSTEM "x.dtd">' + alap.replace("Anna", "A&e;"))),
        ("xml_doctype_megjegyzes_a_reszhalmazban", _nyers("<!DOCTYPE x [<!-- c -->]>" + alap)),
        ("xml_doctype_pi_a_reszhalmazban", _nyers("<!DOCTYPE x [<?p x?>]>" + alap)),
        ("xml_doctype_element_a_reszhalmazban", _nyers("<!DOCTYPE x [<!ELEMENT a EMPTY>]>" + alap)),
        ("xml_doctype_nincs_gyoker_nev", _nyers("<!DOCTYPE>" + alap)),
        ("xml_cdata_a_gyoker_elott", _nyers("<![CDATA[x]]>" + alap)),
        ("xml_szoveg_a_gyoker_elott", _nyers("x" + alap)),
        ("xml_szoveg_a_gyoker_utan", _nyers(alap + "x")),
        ("xml_szokoz_a_gyoker_koruli", _nyers("  \n" + alap + "\n  ")),
        ("xml_ket_gyoker", _nyers(alap + alap)),
        ("xml_ures", b""),
        ("xml_csak_szokoz", b" \n\t "),
        ("xml_csak_nulla", b"\x00\x00\x00"),
        ("xml_csak_megjegyzes", b"<!-- x -->"),
        ("xml_csak_szoveg", b"hello"),
        ("xml_csonka_gyoker", _nyers(teljes[: len(teljes) // 2])),
        ("xml_csonka_a_vegen", _nyers(alap[:-1])),
        ("xml_csonka_a_nyito_cimkeben", _nyers(alap[:60])),
        ("xml_lezaratlan_gyoker", _nyers(teljes.replace("</x:xmpmeta>", ""))),
        ("xml_felesleges_lezaro", _nyers(teljes + "</x:xmpmeta>")),
        ("xml_elteres_lezaro", _nyers(alap.replace("</rdf:Description>", "</rdf:description>", 1))),
        ("xml_elteres_lezaro_nevter", _nyers(alap.replace("</rdf:Bag>", "</r:Bag>", 1))),
        ("xml_lezaro_attributummal", _nyers(alap.replace("</rdf:Bag>", '</rdf:Bag a="1">', 1))),
        ("xml_lezaro_szokozzel", _nyers(alap.replace("</rdf:Bag>", "</rdf:Bag  >", 1))),
        ("xml_ures_lezaro_nev", _nyers(alap.replace("</rdf:Bag>", "</>", 1))),
        ("xml_ismetelt_attributum", _nyers(alap.replace('mwg-rs:Type="Face"', 'mwg-rs:Type="Face" mwg-rs:Type="Face"', 1))),
        ("xml_attributum_idezojel_nelkul", _nyers(alap.replace('mwg-rs:Type="Face"', "mwg-rs:Type=Face", 1))),
        ("xml_attributum_ertek_nelkul", _nyers(alap.replace('mwg-rs:Type="Face"', "mwg-rs:Type", 1))),
        ("xml_attributum_szokoz_nelkul", _nyers(alap.replace('mwg-rs:Name="Anna" ', 'mwg-rs:Name="Anna"', 1))),
        ("xml_attributum_aposztrof", _nyers(alap.replace('mwg-rs:Type="Face"', "mwg-rs:Type='Face'", 1))),
        ("xml_attributum_egyenlosegjel_koruli_szokoz", _nyers(alap.replace('mwg-rs:Type="Face"', 'mwg-rs:Type = "Face"', 1))),
        ("xml_attributum_egyenlosegjel_koruli_sortores", _nyers(alap.replace('mwg-rs:Type="Face"', 'mwg-rs:Type\n=\n"Face"', 1))),
        ("xml_attributum_kisebb_jel", _nyers(alap.replace("Anna", "A<nna", 1))),
        ("xml_attributum_nagyobb_jel", _nyers(alap.replace("Anna", "A>nna", 1))),
        ("xml_attributum_csupasz_amper", _nyers(alap.replace("Anna", "A&nna", 1))),
        ("xml_attributum_aposztrof_idezojelben", _nyers(alap.replace("Anna", "A'nna", 1))),
        ("xml_attributum_idezojel_aposztrofban", _nyers(alap.replace('mwg-rs:Name="Anna"', "mwg-rs:Name='A\"nna'", 1))),
        ("xml_attributum_tab_nl_normalizalva", _nyers(alap.replace("Anna", "A\tn\nna", 1))),
        ("xml_attributum_crlf_normalizalva", _nyers(alap.replace("Anna", "A\r\nn\rna", 1))),
        ("xml_attributum_karakterhivatkozas_sortores", _nyers(alap.replace("Anna", "A&#10;&#9;&#13;nna", 1))),
        ("xml_attributum_nbsp", _nyers(alap.replace("Anna", " Anna ", 1))),
        ("xml_attributum_cdata_jel", _nyers(alap.replace("Anna", "A<![CDATA[x]]>", 1))),
        ("xml_elem_nev_szamjegy_a_vegen", _nyers(alap.replace("rdf:Bag", "rdf:Bag1"))),
        ("xml_elem_nev_pont_kotojel", _nyers(alap.replace("rdf:Bag", "rdf:B.a-g_"))),
        ("xml_elem_nev_ketszer_kettospont", _nyers(alap.replace("rdf:Bag", "rdf:a:Bag", 1))),
        ("xml_elem_nev_kettospont_a_vegen", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag:>", 1))),
        ("xml_elem_nev_kettospont_elol", _nyers(alap.replace("<rdf:Bag>", "<:Bag>", 1))),
        ("xml_elem_nev_szamjegy_a_helyi_nev_elejen", _nyers(alap.replace("<rdf:Bag>", "<rdf:1Bag>", 1))),
        ("xml_elem_nev_szoveg_szokoz_a_nyito_elott", _nyers(alap.replace("<rdf:Bag>", "< rdf:Bag>", 1))),
        ("xml_elem_nev_ekezetes", _nyers(alap.replace("rdf:Bag", "rdf:Zsák"))),
        ("xml_elem_nev_nem_latin", _nyers(alap.replace("rdf:Bag", "rdf:中"))),
        ("xml_elem_nev_tiltott_unicode", _nyers(alap.replace("rdf:Bag", "rdf:×"))),
        ("xml_elem_onzaro_szokozzel", _nyers(alap.replace("<mwg-rs:Area ", "<mwg-rs:Area ", 1).replace("/></rdf:li>", " /></rdf:li>", 1))),
        ("xml_elem_onzaro_szetvalasztva", _nyers(alap.replace("/></rdf:li>", "/ ></rdf:li>", 1))),
        ("xml_szokoz_a_cimkeben", _nyers(alap.replace("<rdf:Bag>", "<rdf:Bag >", 1))),
        ("xml_kisebb_jel_a_szovegben", _nyers(alap.replace("EF 50mm", "EF < 50mm"))),
        ("xml_nagyobb_jel_a_szovegben", _nyers(alap.replace("EF 50mm", "EF > 50mm"))),
        ("xml_cdata_lezaro_a_szovegben", _nyers(alap.replace("EF 50mm", "EF ]]> 50mm"))),
        ("xml_szoveg_idezojel", _nyers(alap.replace("EF 50mm", "EF \"50'mm"))),
        ("xml_vezerlo_jel_a_szovegben", _nyers(alap.replace("EF 50mm", "EF \x01 50mm"))),
        ("xml_fuggoleges_tab_a_szovegben", _nyers(alap.replace("EF 50mm", "EF \x0b 50mm"))),
        ("xml_nulla_a_szovegben", _nyers(alap.replace("EF 50mm", "EF \x00 50mm"))),
        ("xml_del_a_szovegben", _nyers(alap.replace("EF 50mm", "EF \x7f 50mm"))),
        ("xml_c1_a_szovegben", _nyers(alap.replace("EF 50mm", "EF \x85 50mm"))),
        ("xml_fffe_a_szovegben", _nyers(alap.replace("EF 50mm", "EF ￾ 50mm"))),
        ("xml_ffff_a_szovegben", _nyers(alap.replace("EF 50mm", "EF ￿ 50mm"))),
        ("xml_fffd_a_szovegben", _nyers(alap.replace("EF 50mm", "EF � 50mm"))),
        ("xml_nem_karakter_fdd0_a_szovegben", _nyers(alap.replace("EF 50mm", "EF ﷐ 50mm"))),
        ("xml_utolso_kodpont_a_szovegben", _nyers(alap.replace("EF 50mm", "EF \U0010ffff 50mm"))),
        ("xml_crlf_a_szovegben", _nyers(alap.replace("EF 50mm", "EF\r\n50mm"))),
        ("xml_cr_a_szovegben", _nyers(alap.replace("EF 50mm", "EF\r50mm"))),
        ("xml_bom_a_szovegben", _nyers(alap.replace("EF 50mm", "﻿EF 50mm"))),
        ("xml_lens_szovegben_nem_utf8_bajt", alap.encode("utf-8").replace(b"EF 50mm", b"EF \xff 50mm")),
        ("xml_tulrovid_utf8", alap.encode("utf-8").replace(b"EF 50mm", b"EF \xc3 50mm")),
        ("xml_tul_hosszu_utf8_kodolas", alap.encode("utf-8").replace(b"EF 50mm", b"EF \xc0\x80 50mm")),
        ("xml_utf8_helyettes_par", alap.encode("utf-8").replace(b"EF 50mm", b"EF \xed\xa0\x80 50mm")),
        ("xml_utf8_nem_bmp", _nyers(alap.replace("EF 50mm", "EF \U0001F4F7"))),
    ]
    return esetek


def kodolas_esetek() -> list[Eset]:
    """BOM és kódolások: UTF-8 BOM, UTF-16 (BOM-mal és anélkül), Latin-1, ASCII."""
    belso = mwg_lista(mwg_regio("attr", "Ádám")) + "<aux:Lens>Objektív</aux:Lens>"
    alap = csomag(belso).decode("utf-8")
    deklaracio = '<?xml version="1.0" encoding="%s"?>'
    esetek: list[Eset] = [
        ("kodolas_utf8_bom", b"\xef\xbb\xbf" + _nyers(alap)),
        ("kodolas_utf8_bom_deklaracioval", b"\xef\xbb\xbf" + _nyers(deklaracio % "UTF-8" + alap)),
        ("kodolas_utf8_bom_ketszer", b"\xef\xbb\xbf\xef\xbb\xbf" + _nyers(alap)),
        ("kodolas_utf8_bom_szokozzel", b"\xef\xbb\xbf " + _nyers(alap)),
        ("kodolas_utf8_bom_xpacket", b"\xef\xbb\xbf" + xpacket(belso)),
        ("kodolas_bom_jel_az_xpacket_beginben", xpacket(belso)),
        ("kodolas_latin1", (deklaracio % "ISO-8859-1" + alap).encode("latin-1")),
        ("kodolas_latin1_kisbetus", (deklaracio % "iso-8859-1" + alap).encode("latin-1")),
        ("kodolas_latin1_alias", (deklaracio % "latin1" + alap).encode("latin-1")),
        ("kodolas_latin_1_alias", (deklaracio % "latin-1" + alap).encode("latin-1")),
        ("kodolas_iso8859_1_alias", (deklaracio % "iso8859-1" + alap).encode("latin-1")),
        ("kodolas_l1_alias", (deklaracio % "l1" + alap).encode("latin-1")),
        ("kodolas_latin1_utf8_bajtokkal", (deklaracio % "ISO-8859-1" + alap).encode("utf-8")),
        ("kodolas_latin1_bom8_utan", b"\xef\xbb\xbf" + (deklaracio % "ISO-8859-1" + alap).encode("utf-8")),
        ("kodolas_ascii", (deklaracio % "US-ASCII" + csomag(mwg_lista(mwg_regio("attr", "Adam"))).decode()).encode()),
        ("kodolas_ascii_kisbetus", (deklaracio % "us-ascii" + csomag(mwg_lista(mwg_regio("attr", "Adam"))).decode()).encode()),
        ("kodolas_ascii_alias", (deklaracio % "ascii" + csomag(mwg_lista(mwg_regio("attr", "Adam"))).decode()).encode()),
        ("kodolas_ascii_magas_bajt", (deklaracio % "US-ASCII" + alap).encode("utf-8")),
        ("kodolas_utf8_deklaracio_latin1_bajtokkal", (deklaracio % "UTF-8" + alap).encode("latin-1")),
        ("kodolas_nincs_deklaracio_latin1_bajtokkal", alap.encode("latin-1")),
    ]
    for nev, szoveg in (("utf16_le_bom", alap), ("utf16_le_bom_deklaracioval", deklaracio % "UTF-16" + alap),
                        ("utf16_le_deklaracio_le", deklaracio % "UTF-16LE" + alap),
                        ("utf16_le_deklaracio_be", deklaracio % "UTF-16BE" + alap),
                        ("utf16_le_deklaracio_utf8", deklaracio % "UTF-8" + alap),
                        ("utf16_le_deklaracio_latin1", deklaracio % "ISO-8859-1" + alap)):
        esetek.append((f"kodolas_{nev}", b"\xff\xfe" + szoveg.encode("utf-16-le")))
        esetek.append((f"kodolas_{nev.replace('_le', '_be')}", b"\xfe\xff" + szoveg.encode("utf-16-be")))
        esetek.append((f"kodolas_{nev.replace('bom', 'bom_nelkul')}", szoveg.encode("utf-16-le")))
        esetek.append((f"kodolas_{nev.replace('_le', '_be').replace('bom', 'bom_nelkul')}", szoveg.encode("utf-16-be")))
    esetek.append(("kodolas_utf16_le_bom_xpacket_burokkal", b"\xff\xfe" + xpacket(belso).decode().encode("utf-16-le")))
    esetek.append(("kodolas_utf16_be_bom_xpacket_burokkal", b"\xfe\xff" + xpacket(belso).decode().encode("utf-16-be")))
    esetek.append(("kodolas_utf16_le_nem_bmp", b"\xff\xfe" + alap.replace("Objektív", "O\U0001F4F7").encode("utf-16-le")))
    esetek.append(("kodolas_utf16_be_nem_bmp", b"\xfe\xff" + alap.replace("Objektív", "O\U0001F4F7").encode("utf-16-be")))
    esetek.append(("kodolas_utf16_le_csonka_par", b"\xff\xfe" + alap.replace("Objektív", "O\U0001F4F7").encode("utf-16-le")[:-1]))
    esetek.append(("kodolas_utf16_le_hibas_helyettes", b"\xff\xfe" + alap.replace("Objektív", "O").encode("utf-16-le")
                   .replace(b"O\x00", b"O\x00\x00\xd8", 1)))
    esetek.append(("kodolas_utf16_paratlan_hossz", b"\xff\xfe" + alap.encode("utf-16-le") + b"x"))
    esetek.append(("kodolas_utf16_csak_bom", b"\xff\xfe"))
    esetek.append(("kodolas_utf16_le_nulla_parna", b"\xff\xfe" + alap.encode("utf-16-le") + b"\x00\x00\x00\x00"))
    esetek.append(("kodolas_utf16_be_nulla_parna", b"\xfe\xff" + alap.encode("utf-16-be") + b"\x00\x00\x00\x00"))
    esetek.append(("kodolas_utf16_be_szokoz_parna", b"\xfe\xff" + (alap + "   ").encode("utf-16-be")))
    return esetek


def merev_esetek() -> list[Eset]:
    """Nagy és mély csomagok; a határokat a Rust-oldali korlátok védik."""
    regio = mwg_regio("attr", "Anna")
    mp = mp_regio("attr", "Bela")
    nevter = NEVTER_MIND
    eleje = (
        f'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF {nevter}><rdf:Description rdf:about="">'
        '<mwg-rs:Regions rdf:parseType="Resource"><mwg-rs:RegionList><rdf:Bag>'
    ).encode()
    vege = b"</rdf:Bag></mwg-rs:RegionList></mwg-rs:Regions></rdf:Description></rdf:RDF></x:xmpmeta>"
    esetek: list[Eset] = [
        ("nagy_sok_regio_60k", Ismetelt(eleje, regio.encode(), 600, vege)),
        ("nagy_sok_regio_1_5m", Ismetelt(eleje, mwg_regio("attr", "").encode(), 18000, regio.encode() + vege)),
        ("nagy_parna_1m", Ismetelt(xpacket(mwg_lista(regio)).split(b"\n<?xpacket end")[0], b" " * 1000, 1100,
                                  b'\n<?xpacket end="w"?>')),
        ("nagy_szoveg_csomopont", Ismetelt(
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description aux:Lens="Kicsi"><a>'.encode(),
            b"0123456789", 100000, b"</a></rdf:Description></rdf:RDF>")),
        ("nagy_attr_szam", (
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}"><rdf:Description '
            + " ".join(f'a{i}="{i}"' for i in range(400)) + ' aux:Lens="Sok"/></rdf:RDF>').encode()),
        ("nagy_nevter_deklaraciok", (
            f'<rdf:RDF xmlns:rdf="{NS_RDF}" xmlns:aux="{NS_AUX}" '
            + " ".join(f'xmlns:p{i}="urn:p{i}"' for i in range(200))
            + ' ><rdf:Description p199:x="1" aux:Lens="Nevterek"/></rdf:RDF>').encode()),
        ("nagy_regiok_mp_60k", Ismetelt(
            f'<rdf:RDF {nevter}><rdf:Description><MPRI:Regions><rdf:Bag>'.encode(), mp.encode(), 700,
            b"</rdf:Bag></MPRI:Regions></rdf:Description></rdf:RDF>")),
    ]
    for melyseg in (20, 100, 250, 400):
        esetek.append((f"mely_{melyseg}", Ismetelt(
            f'<rdf:RDF {nevter}><rdf:Description aux:Lens="Mely">'.encode(),
            b"<a>", melyseg, b"".join([b"</a>"] * melyseg) + b"</rdf:Description></rdf:RDF>")))
    esetek.append(("mely_regio_a_melyben", Ismetelt(
        f'<rdf:RDF {nevter}><rdf:Description>'.encode(), b"<a>", 200,
        (mwg_lista(regio) + "</a>" * 200 + "</rdf:Description></rdf:RDF>").encode())))
    return esetek


def mutacio_esetek(db: int = 90) -> list[Eset]:
    """Rögzített magú, szerkezet-tudatos mutációk; a PicasaPy dönti el, melyik érvényes."""
    alap_mwg = mwg_lista(mwg_regio("attr", "Anna"), mwg_regio("elem", "Béla")) + "<aux:Lens>EF 50mm</aux:Lens>"
    alapok = [
        csomag(alap_mwg).decode("utf-8"),
        csomag(mp_lista(mp_regio("leiras", "Cili")) + aux_objektiv_attr("Lens X")).decode("utf-8"),
        xpacket(mwg_lista(mwg_regio("lr", "Dóra"))).decode("utf-8"),
    ]
    zaj = ["<", ">", "&", '"', "'", "]]>", "--", "?", "!", "/", "=", ":", " ", "\n", "\x00", "\x0b", "é", " ",
           "&amp;", "&#x41;", "&bogus;", "<!--", "-->", "<![CDATA[", "]]>", "<?", "?>", 'xmlns:q="u"', "q:", "xml:",
           "￾", "\U0001F4F7", "\\", "0", "-1", "nan", "<rdf:li/>", "</rdf:li>", "mwg-rs:Name=\"Z\"", "\r"]
    rnd = random.Random(244)
    esetek: list[Eset] = []
    latott: set[str] = set()
    probalkozas = 0
    while len(esetek) < db and probalkozas < db * 40:
        probalkozas += 1
        szoveg = rnd.choice(alapok)
        for _ in range(rnd.choice((1, 1, 2, 3))):
            hely = rnd.randrange(len(szoveg) + 1)
            muvelet = rnd.choice(("beszur", "torol", "csere", "duplaz", "athelyez"))
            if muvelet == "beszur":
                szoveg = szoveg[:hely] + rnd.choice(zaj) + szoveg[hely:]
            elif muvelet == "torol":
                szoveg = szoveg[:hely] + szoveg[hely + rnd.randrange(1, 6):]
            elif muvelet == "csere":
                szoveg = szoveg[:hely] + rnd.choice(zaj) + szoveg[hely + rnd.randrange(1, 4):]
            elif muvelet == "duplaz":
                veg = min(len(szoveg), hely + rnd.randrange(1, 40))
                szoveg = szoveg[:veg] + szoveg[hely:veg] + szoveg[veg:]
            else:
                veg = min(len(szoveg), hely + rnd.randrange(1, 30))
                cel = rnd.randrange(len(szoveg) + 1)
                darab = szoveg[hely:veg]
                maradek = szoveg[:hely] + szoveg[veg:]
                cel = min(cel, len(maradek))
                szoveg = maradek[:cel] + darab + maradek[cel:]
        if szoveg in latott:
            continue
        latott.add(szoveg)
        esetek.append((f"mutacio_{len(esetek):03d}", szoveg.encode("utf-8", "surrogatepass")))
    return esetek
