"""A PicasaPy fájlműveleti mérésének köteg- és útkulcs-esetei (#302)."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class KotegEset:
    """Egy kötegelt másolás/áthelyezés mérési esete."""

    nev: str
    muvelet: str
    hazirend: str
    forrasok: tuple[str, ...]
    cel_meglevo: tuple[str, ...]
    forras_extra: tuple[str, ...] = ()
    cel_eredetik: tuple[str, ...] = ()


KOTEG_ESETEK: tuple[KotegEset, ...] = (
    KotegEset(
        nev="masolas_utkozes_nelkul",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/b.png"),
        cel_meglevo=("mas.jpg",),
    ),
    KotegEset(
        nev="athelyezes_utkozes_nelkul",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/b.png"),
        cel_meglevo=("mas.jpg",),
    ),
    KotegEset(
        nev="masolas_egy_utkozes_atnevez",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/b.jpg"),
        cel_meglevo=("a.jpg",),
    ),
    KotegEset(
        nev="athelyezes_egy_utkozes_atnevez",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/b.jpg"),
        cel_meglevo=("a.jpg",),
    ),
    KotegEset(
        nev="masolas_tobb_utkozes_sorozat",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a.jpg", "src3/a.jpg"),
        cel_meglevo=("a.jpg", "a-1.jpg", "a-2.jpg"),
    ),
    KotegEset(
        nev="athelyezes_tobb_utkozes_sorozat",
        muvelet="move",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a.jpg"),
        cel_meglevo=("a.jpg", "a-1.jpg"),
    ),
    KotegEset(
        nev="masolas_lyuk_az_atnevezesi_sorban",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.jpg", "a-2.jpg"),
    ),
    KotegEset(
        nev="masolas_kotegen_beluli_utkozes_ures_cel",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a.jpg"),
        cel_meglevo=(),
    ),
    KotegEset(
        nev="masolas_kotegen_beluli_utkozes_kihagy",
        muvelet="copy",
        hazirend="skip",
        forrasok=("src1/a.jpg", "src2/a.jpg"),
        cel_meglevo=(),
    ),
    KotegEset(
        nev="athelyezes_forrasban_foglalt_potnev",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.jpg",),
        forras_extra=("src/a-1.jpg",),
    ),
    KotegEset(
        nev="athelyezes_kotegben_masik_forras_foglal",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/a-1.jpg"),
        cel_meglevo=("a.jpg",),
    ),
    KotegEset(
        nev="athelyezes_forras_arva_eredeti_foglal_potnevet",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.jpg",),
        forras_extra=("src/.picasaoriginals/a.jpg", "src/.picasaoriginals/a-1.jpg"),
    ),
    KotegEset(
        nev="masolas_forrasban_foglalt_potnev",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.jpg",),
        forras_extra=("src/a-1.jpg",),
    ),
    KotegEset(
        nev="masolas_kiterjesztes_nelkul",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src1/kep", "src2/kep"),
        cel_meglevo=("kep", "kep-1"),
    ),
    KotegEset(
        nev="athelyezes_kiterjesztes_nelkul_kihagy",
        muvelet="move",
        hazirend="skip",
        forrasok=("src/kep", "src/uj"),
        cel_meglevo=("kep",),
    ),
    KotegEset(
        nev="masolas_tobb_pontos_rejtett_es_zaropont",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/foto.edit.jpg", "src/.hidden", "src/nev.", "src/a..jpg"),
        cel_meglevo=("foto.edit.jpg", ".hidden", "nev.", "a..jpg"),
    ),
    KotegEset(
        nev="masolas_kis_nagybetu_eltero",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/KEP.JPG",),
        cel_meglevo=("kep.jpg",),
    ),
    KotegEset(
        nev="masolas_kis_nagybetu_azonos",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/KEP.JPG",),
        cel_meglevo=("KEP.JPG",),
    ),
    KotegEset(
        nev="masolas_kihagy_vegyes",
        muvelet="copy",
        hazirend="skip",
        forrasok=("src1/a.jpg", "src1/a-1.jpg", "src1/uj.jpg"),
        cel_meglevo=("a.jpg",),
    ),
    KotegEset(
        nev="masolas_lancolt_utkozes_atnevez",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a-1.jpg", "src3/a.jpg"),
        cel_meglevo=("a.jpg",),
    ),
    KotegEset(
        nev="masolas_celban_arva_eredeti",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=(),
        cel_eredetik=(".picasaoriginals/a.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_gazdas_pillanatkep_kisero_nelkul",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.2.jpg",),
        cel_eredetik=("Originals/a.2.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_gazdas_pillanatkep_kiserovel",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.2.jpg",),
        forras_extra=("src/.picasaoriginals/a.jpg",),
        cel_eredetik=("Originals/a.2.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_gazdas_pillanatkep_originals_kiserovel",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.2.jpg",),
        forras_extra=("src/Originals/a.jpg",),
        cel_eredetik=("Originals/a.2.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_gazdas_pillanatkep_sajat_pillanatkepevel",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.2.jpg",),
        forras_extra=("src/.picasaoriginals/.picasapy-snapshots/a.1.jpg",),
        cel_eredetik=("Originals/a.2.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_arva_pillanatkep_kisero_nelkul",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=(),
        cel_eredetik=(".picasaoriginals/a.2.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_uj_pillanatkep_gazdassal_kisero_nelkul",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.1.jpg",),
        cel_eredetik=(".picasaoriginals/.picasapy-snapshots/a.1.jpg",),
    ),
    KotegEset(
        nev="masolas_kiserok_hatnak_kovetkezo_kepre",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a.1.jpg"),
        cel_meglevo=(),
        forras_extra=("src1/.picasaoriginals/a.1.jpg",),
    ),
    KotegEset(
        nev="athelyezes_kiserok_hatnak_kovetkezo_kepre",
        muvelet="move",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a.1.jpg"),
        cel_meglevo=(),
        forras_extra=("src1/.picasaoriginals/a.1.jpg",),
    ),
    KotegEset(
        nev="athelyezes_forras_gazdas_pillanatkep_kisero_nelkul",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.jpg",),
        forras_extra=("src/a-1.1.jpg", "src/.picasaoriginals/a-1.1.jpg"),
    ),
    KotegEset(
        nev="athelyezes_forras_gazdas_pillanatkep_kiserovel",
        muvelet="move",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=("a.jpg",),
        forras_extra=(
            "src/.picasaoriginals/a.jpg",
            "src/a-1.1.jpg",
            "src/.picasaoriginals/a-1.1.jpg",
        ),
    ),
    KotegEset(
        nev="masolas_cel_pillanatkep_arab_indiai_sorszam",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg",),
        cel_meglevo=(),
        cel_eredetik=(".picasaoriginals/a.\u0662.jpg",),
    ),
    KotegEset(
        nev="masolas_cel_pillanatkep_teljes_szelessegu_es_devanagari_sorszam",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/b.jpg"),
        cel_meglevo=(),
        cel_eredetik=("Originals/a.\uff11.jpg", "Originals/.picasapy-snapshots/b.\u0967.jpg"),
    ),
    KotegEset(
        nev="masolas_cel_felso_index_es_romai_szam_nem_sorszam",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src/a.jpg", "src/b.jpg"),
        cel_meglevo=(),
        cel_eredetik=(".picasaoriginals/a.\u00b2.jpg", ".picasaoriginals/b.\u2163.jpg"),
    ),
    KotegEset(
        nev="masolas_arab_indiai_sorszamu_kisero_hat_a_kovetkezo_kepre",
        muvelet="copy",
        hazirend="rename",
        forrasok=("src1/a.jpg", "src2/a.\u0662.jpg"),
        cel_meglevo=(),
        forras_extra=("src1/.picasaoriginals/a.\u0662.jpg",),
    ),
)

UTKULCS_ESETEK: tuple[tuple[str, str, str, bool], ...] = (
    ("posix_pont_es_zaroperjel", "/vagolap/m1/./", "/vagolap/m1", False),
    ("posix_szulolepes", "/vagolap/m2/../m1/", "/vagolap/m1", False),
    ("posix_kis_nagybetu_eltero", "/vagolap/M1", "/vagolap/m1", False),
    ("posix_ket_kezdo_perjel", "//szerver/megosztas/m1/", "//szerver/megosztas/m1", False),
    ("posix_harom_kezdo_perjel", "///vagolap/m1/", "/vagolap/m1", False),
    ("win_kis_nagybetu_es_perjel", r"C:\Fotos\A\..\Nyár/", "c:/fotos/nyár", True),
    ("win_unc_kis_nagybetu_es_perjel", r"\\Szerver\Megosztas\Mappa/.", "//szerver/megosztas/mappa/", True),
    ("win_unc_eltero_mappa", r"\\Szerver\Megosztas\Masik", r"\\szerver\megosztas\mappa", True),
)
