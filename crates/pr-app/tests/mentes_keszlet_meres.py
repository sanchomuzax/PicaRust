#!/usr/bin/env python3
"""A PicasaPy mentés-készlet és visszaállító párbeszédének fej nélküli mérése (#310).

Futtatás a PicasaPy saját környezetével, a munkafa gyökeréből:

    PICASAPY_ROOT=/ut/a/PicasaPy ~/Documents/PicasaPy/.venv/bin/python -B \\
        crates/pr-app/tests/mentes_keszlet_meres.py [--check]

Kapcsoló nélkül újraírja a `src/mentes_keszlet_meres_tesztek.rs` mért tábláit (a két jelölősor
közét), a `--check` kapcsolóval csak összeveti a meglévőkkel (eltérésnél 1 a kilépési kód).

A mérés a valódi `BackupController`-t és a valódi `BackupHost.qml` felületet futtatja ideiglenes
mappán, valódi kattintásokkal. Három csere van, mind a mérő alosztályában vagy moduljában: a Képek
mappa (`_kepek_mappaja`) az ideiglenes mappa, a beállítástár egy ideiglenes `ini` fájl, a
mentés-terv és a visszaállítás indítása (`tervezdHattereben`, `visszaallitastFuttat`) pedig csak
feljegyzi a bemenetét. A magyar szövegek a PicasaPy `picasapy_hu.ts` szótárából ideiglenes
mappába fordított `.qm`-ből jönnek. A PicasaPy munkafájába a mérő nem ír.
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import os
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True

from mentes_keszlet_esetek import (  # noqa: E402
    FEHER_JELEK,
    FOGLALT_ESETEK,
    FOGLALT_KESZLETEK,
    JELENETEK,
    KEPEK_ALAKOK,
    MEGNYITASOK,
    SAVOK,
    TORLESEK,
    VISSZAALLITASOK,
)
from mentes_keszlet_felulet import (  # noqa: E402
    Ablak,
    Kornyezet,
    jelzo,
    kodol,
    listava,
    osszefuz,
)

_CSOMAG = Path(__file__).resolve().parents[1]
_TESZT = _CSOMAG / "src/mentes_keszlet_meres_tesztek.rs"
_IDEIGLENES = _CSOMAG.parents[1] / ".tmp"
_KEZDET = "// <picasapy-meres>\n"
_VEG = "// </picasapy-meres>\n"
_FORRASOK = (
    "src/picasapy/app/backup_controller.py",
    "src/picasapy/app/backup_controller_sets.py",
    "src/picasapy/app/backup_controller_runs.py",
    "src/picasapy/backup/keszlet.py",
    "src/picasapy/backup/visszaallitas.py",
    "src/picasapy/index/backup_sets.py",
    "src/picasapy/app/qml/PicasaPy/BackupHost.qml",
    "src/picasapy/app/qml/PicasaPy/PublishPanel.qml",
    "src/picasapy/app/qml/PicasaPy/ConfirmDialog.qml",
    "src/picasapy/app/i18n/picasapy_hu.ts",
)


def _megnyitas_tabla(k: Kornyezet) -> str:
    sorok = []
    for eset, nevek, jegyzet in MEGNYITASOK:
        vezerlo = k.vezerlo()
        k.keszleteket_ir(vezerlo, [(nev, "lemez", "/mnt/x", "minden") for nev in nevek])
        if jegyzet is not None:
            tar = vezerlo._get_settings()
            tar.setValue("backup/lastSet", jegyzet)
            tar.sync()
        ablak = Ablak(k, vezerlo)
        try:
            ablak.hivd("nyisd")
            lista = vezerlo.keszletek()
            valasztott = lista[ablak.host.property("kivalasztott")]["nev"]
            utana = str(vezerlo._get_settings().value("backup/lastSet", ""))
            sorok.append("|".join((
                eset,
                ";".join(kodol(nev) for nev in nevek),
                "-" if jegyzet is None else kodol(jegyzet),
                kodol(valasztott),
                kodol(utana),
                k.keszlet_mezok(vezerlo),
            )))
        finally:
            ablak.lezar()
    return osszefuz(sorok)


def _jelenet_tablak(k: Kornyezet) -> tuple[str, str]:
    jelenetek, lepesek = [], []
    for eset, keszletek, valasztott, lepes_sor in JELENETEK:
        vezerlo = k.vezerlo()
        k.keszleteket_ir(vezerlo, keszletek)
        mezok = ";".join(
            f"{hely}~{kodol(nev)}~{tipus}~{kodol(cel)}~{szuro}"
            for hely, (nev, tipus, cel, szuro) in enumerate(keszletek, start=1)
        )
        jelenetek.append(f"{eset}|{mezok}")
        ablak = Ablak(k, vezerlo)
        try:
            ablak.frissits()
            if valasztott is not None:
                nevek = [sor["nev"] for sor in vezerlo.keszletek()]
                ablak.valaszd(nevek.index(valasztott))
            for lepes in lepes_sor:
                fajta, jel, adat = lepes.partition("=")
                kulcs = f"{fajta}{jel}{kodol(adat)}" if jel else fajta
                if fajta in ("uj", "szerkeszt"):
                    ablak.lepj(lepes)
                    kulcs = fajta if fajta == "uj" else f"szerkeszt={kodol(valasztott)}"
                    lepesek.append(f"{eset}|{kulcs}|{ablak.urlap_allapot()}")
                elif fajta == "ment":
                    eredmeny = ablak.mentsd()
                    lepesek.append(f"{eset}|ment|{eredmeny}|{k.keszlet_mezok(vezerlo)}")
                else:
                    ablak.lepj(lepes)
                    lepesek.append(f"{eset}|{kulcs}|{ablak.urlap_allapot()}")
        finally:
            ablak.lezar()
    return osszefuz(jelenetek), osszefuz(lepesek)


def _foglalt_tablak(k: Kornyezet) -> tuple[str, str]:
    vezerlo = k.vezerlo()
    k.keszleteket_ir(vezerlo, [(nev, "lemez", "/mnt/x", "minden") for nev in FOGLALT_KESZLETEK])
    azonositok = {sor["nev"]: sor["id"] for sor in vezerlo.keszletek()}
    keszletek = [f"{azonositok[nev]}|{kodol(nev)}" for nev in FOGLALT_KESZLETEK]
    sorok = [
        f"{szerkesztett}|{kodol(nev)}|{jelzo(vezerlo.keszletNevFoglalt(nev, szerkesztett))}"
        for szerkesztett, nev in FOGLALT_ESETEK
    ]
    return osszefuz(keszletek), osszefuz(sorok)


def _feher_eset(k: Kornyezet, keszletek, lepesek) -> str:
    """Egy rövid űrlap-jelenet: `tiltott`, `hiba:kulcs` vagy `ok:` a mentett készlet mezőivel."""
    vezerlo = k.vezerlo()
    k.keszleteket_ir(vezerlo, keszletek)
    ablak = Ablak(k, vezerlo)
    try:
        ablak.frissits()
        if keszletek:
            ablak.valaszd(0)
        for lepes in lepesek:
            ablak.lepj(lepes)
        elotte = {sor["id"]: sor for sor in vezerlo.keszletek()}
        eredmeny = ablak.mentsd()
        if eredmeny != "ok":
            return eredmeny
        utana = vezerlo.keszletek()
        valtozott = [sor for sor in utana if elotte.get(sor["id"]) != sor] or utana
        sor = valtozott[0]
        mezo = "cel" if any(lepes.startswith("cel=") for lepes in lepesek) else "nev"
        return f"ok:{k.mezo(sor[mezo])}"
    finally:
        ablak.lezar()


def _visszaallito(k: Kornyezet):
    ablak = Ablak(k, k.vezerlo())
    ablak.kattints("publishBackupRestore")
    ablak.nyitva("backupRestoreDialog")
    return ablak


def _levagott_jelek_tabla() -> str:
    """A BMP azon jelei, amelyeket a QML motorjának `trim`-je, illetve a Python `strip` levág."""
    from PySide6.QtQml import QJSEngine

    motor = QJSEngine()
    qml = motor.evaluate(
        "(function () { var ki = []; for (var j = 0; j < 65536; j++) {"
        " if (j >= 55296 && j < 57344) continue;"
        " if (String.fromCharCode(j).trim() === '') ki.push(j) }"
        " return ki.join(';') })()"
    )
    if qml.isError():
        raise RuntimeError(f"A JavaScript-mérés elszállt: {qml.toString()}")
    qml_jelek = ";".join(f"{int(ertek):04x}" for ertek in qml.toString().split(";"))
    python_jelek = ";".join(
        f"{j:04x}" for j in range(65536) if not 0xD800 <= j < 0xE000 and chr(j).strip() == ""
    )
    return osszefuz([f"qml|{qml_jelek}", f"python|{python_jelek}"])


def _feher_tabla(k: Kornyezet) -> str:
    sorok = []
    for pont in FEHER_JELEK:
        jel = chr(pont)
        cel = _feher_eset(k, (), ("uj", "nev=L", "tipus=lemez", f"cel={jel}"))
        nev = _feher_eset(k, (), ("uj", f"nev={jel}"))
        szerkesztett = _feher_eset(
            k, (("a", "lemez", "/mnt/x", "minden"),), ("szerkeszt", f"nev={jel}")
        )
        ablak = _visszaallito(k)
        try:
            ablak.allits("visszaallitasForras", jel)
            ablak.allits("visszaallitasCel", "/vissza")
            ablak.kattints("backupRestoreGo")
            indult = bool(ablak.vezerlo.visszaallitasok)
        finally:
            ablak.lezar()
        sorok.append(f"{pont:04x}|{cel}|{nev}|{szerkesztett}|{'indul' if indult else 'ures'}")
    return osszefuz(sorok)


def _sav_tabla(k: Kornyezet) -> str:
    sorok = []
    for eset, tipusok, kivalasztott, mentetlen, pipalt, fut, lemezfajta in SAVOK:
        vezerlo = k.vezerlo()
        k.keszleteket_ir(
            vezerlo,
            [(f"k{hely}", tipus, "/mnt/x", "minden") for hely, tipus in enumerate(tipusok)],
        )
        ablak = Ablak(k, vezerlo)
        try:
            ablak.frissits()
            ablak.valaszd(kivalasztott)
            mappak = [f"/m{hely}" for hely in range(mentetlen)]
            ablak.allits("mentetlenek", [
                {"mappa": ut, "nev": ut[1:], "fajlok": [], "utak": [], "darab": 1, "bajt": 1}
                for ut in mappak
            ])
            ablak.allits("pipaltMappak", mappak[:pipalt])
            ablak.elem("publishBackupOutputMode").setProperty("currentIndex", lemezfajta)
            ablak.allits("fut", fut)
            mezok = [
                eset, ";".join(tipusok), str(kivalasztott), str(mentetlen), str(pipalt),
                jelzo(fut), str(lemezfajta),
                ablak.ertek("publishBackupCdHeader", "text"),
                ablak.ertek("publishBackupGo", "text"),
                ablak.engedelyezett("publishBackupGo"),
                ablak.engedelyezett("publishEditBackupSet"),
                ablak.lathato("publishDeleteBackupSet"),
                ablak.engedelyezett("publishDeleteBackupSet"),
                ablak.lathato("publishBackupSetMenu"),
                ablak.lathato("publishBackupOutputMode"),
                ablak.lathato("publishBackupRestore"),
                ablak.lathato("publishBackupStop"),
                ablak.engedelyezett("publishBackupSelectAll"),
                ablak.engedelyezett("publishBackupSelectNone"),
            ]
            ablak.kattints("publishBackupGo")
            if vezerlo.tervek:
                mezok.append(vezerlo.tervek[0][1] or "mappa")
            else:
                mezok.append("-")
            sorok.append("|".join(mezok))
        finally:
            ablak.lezar()
    return osszefuz(sorok)


def _torles_parbeszed(ablak: Ablak) -> str:
    gombok = ";".join(
        ablak.ertek(f"backupDelete{nev}Button", "text") for nev in ("Yes", "No", "Cancel")
    )
    jelolo = ablak.elem("backupDeleteRememberCheck")
    return "|".join((
        ablak.ertek("backupDeleteDialog", "title"),
        kodol(ablak.ertek("backupDeleteMessageLabel", "text")),
        gombok,
        f"{jelzo(jelolo.property('visible'))}~{jelolo.property('text')}~{jelzo(jelolo.property('checked'))}",
    ))


def _torles_tabla(k: Kornyezet) -> str:
    sorok = []
    for eset, nevek, torlendo, valaszok in TORLESEK:
        vezerlo = k.vezerlo()
        k.keszleteket_ir(vezerlo, [(nev, "lemez", "/mnt/x", "minden") for nev in nevek])
        ablak = Ablak(k, vezerlo)
        try:
            ablak.frissits()
            ablak.valaszd([sor["nev"] for sor in vezerlo.keszletek()].index(torlendo))
            alap = f"{eset}|{';'.join(kodol(nev) for nev in nevek)}|{kodol(torlendo)}"
            if not ablak.ertek("publishDeleteBackupSet", "visible"):
                sorok.append(f"{alap}|nem_elerheto")
                continue
            ablak.kattints("publishDeleteBackupSet")
            ablak.nyitva("backupDeleteDialog")
            megjelenik = _torles_parbeszed(ablak)
            for valasz in valaszok:
                if valasz.startswith("jelolt_"):
                    ablak.kattints("backupDeleteRememberCheck")
                    valasz = valasz.removeprefix("jelolt_")
                    if not ablak.ertek("backupDeleteRememberCheck", "checked"):
                        raise RuntimeError("A jelölő nem kapcsolt be")
                    jelolt = "jelolt_"
                else:
                    jelolt = ""
                if not ablak.ertek("backupDeleteDialog", "opened"):
                    ablak.kattints("publishDeleteBackupSet")
                    ablak.nyitva("backupDeleteDialog")
                gomb = {"igen": "Yes", "nem": "No", "megse": "Cancel"}[valasz]
                ablak.kattints(f"backupDelete{gomb}Button")
                ablak.zarva("backupDeleteDialog")
                if not ablak.vezerlo.waitForBackgroundWorkers(30.0):
                    raise RuntimeError("A háttérmunka nem állt le")
                maradt = ";".join(kodol(sor["nev"]) for sor in vezerlo.keszletek())
                ujra = "-"
                if jelolt:
                    # a „ne kérdezze újra" után is kérdez-e a következő törlés
                    ablak.valaszd(0)
                    ablak.kattints("publishDeleteBackupSet")
                    ablak.nyitva("backupDeleteDialog")
                    ujra = jelzo(ablak.ertek("backupDeleteDialog", "opened"))
                    ablak.kattints("backupDeleteCancelButton")
                    ablak.zarva("backupDeleteDialog")
                    ablak.valaszd([sor["nev"] for sor in vezerlo.keszletek()].index(torlendo)
                                  if torlendo in maradt.split(";") else 0)
                sorok.append(f"{alap}|{megjelenik}|{jelolt}{valasz}|{maradt}|{ujra}")
            if not valaszok:
                sorok.append(f"{alap}|{megjelenik}|-|-|-")
        finally:
            ablak.lezar()
    return osszefuz(sorok)


def _visszaallitas_allapot(ablak: Ablak) -> str:
    hiba = ablak.elem("backupRestoreError")
    nyitva = ablak.host.property("visszaallitasNyitva")
    hivas = ablak.vezerlo.visszaallitasok
    return "|".join((
        ablak.k.mezo(ablak.ertek("backupRestoreSource", "text")),
        ablak.k.mezo(ablak.ertek("backupRestoreTarget", "text")),
        kodol(hiba.property("text")),
        f"{kodol(hivas[-1][0])}~{kodol(hivas[-1][1])}" if hivas else "-",
        str(len(hivas)),
        jelzo(nyitva),
        jelzo(ablak.host.property("visszaallitasFut")),
        jelzo(ablak.ertek("backupRestoreGo", "enabled")),
        jelzo(ablak.ertek("backupRestoreCancel", "enabled")),
        kodol(ablak.host.property("uzenet")),
    ))


def _visszaallitas_tabla(k: Kornyezet) -> str:
    sorok = []
    for eset, lepesek in VISSZAALLITASOK:
        ablak = _visszaallito(k)
        try:
            sorok.append(f"{eset}|nyit|{_visszaallitas_allapot(ablak)}")
            for lepes in lepesek:
                fajta, _, adat = lepes.partition("=")
                if fajta in ("forras", "cel"):
                    nev = "visszaallitasForras" if fajta == "forras" else "visszaallitasCel"
                    ablak.allits(nev, adat)
                elif fajta == "indit":
                    ablak.kattints("backupRestoreGo")
                elif fajta == "megse":
                    ablak.kattints("backupRestoreCancel")
                    if not ablak.host.property("visszaallitasNyitva"):
                        ablak.zarva("backupRestoreDialog")
                elif fajta == "siker":
                    ablak.vezerlo.visszaallitasKesz.emit(*map(int, adat.split(",")))
                    ablak.zarva("backupRestoreDialog")
                elif fajta == "hiba":
                    ablak.vezerlo.hibatJelez.emit(adat)
                    k.pihen()
                elif fajta == "ujranyit":
                    ablak.kattints("backupRestoreCancel")
                    ablak.zarva("backupRestoreDialog")
                    ablak.kattints("publishBackupRestore")
                    ablak.nyitva("backupRestoreDialog")
                else:
                    raise RuntimeError(f"Ismeretlen lépés: {lepes}")
                kulcs = f"{fajta}={kodol(adat)}" if adat else fajta
                if fajta in ("siker", "megse") and not ablak.host.property("visszaallitasNyitva"):
                    sorok.append(
                        f"{eset}|{kulcs}|zarva|{kodol(ablak.host.property('uzenet'))}"
                    )
                else:
                    sorok.append(f"{eset}|{kulcs}|{_visszaallitas_allapot(ablak)}")
        finally:
            ablak.lezar()
    return osszefuz(sorok)


def _futas_tabla(k: Kornyezet) -> str:
    """Valódi mentés és visszaállítás ideiglenes mappán: a záró üzenetek mért darabszámokkal."""
    from PIL import Image

    forras = k.gyoker / "futas" / "kepek"
    (forras / "a").mkdir(parents=True)
    for nev in ("a/1.jpg", "a/2.jpg", "3.jpg"):
        Image.new("RGB", (32, 24), (10, 20, 30)).save(forras / nev, "JPEG")
    mentes = k.gyoker / "futas" / "mentes"
    vissza = k.gyoker / "futas" / "vissza"
    vezerlo = k.vezerlo(forras)
    k.keszleteket_ir(vezerlo, [("F", "lemez", str(mentes), "minden")])
    vezerlo._futtatas_hattereben(1)
    if vezerlo.hibak:
        raise RuntimeError(f"A minta-mentés elszállt: {vezerlo.hibak}")
    sorok = []
    for eset, honnan in (("elso", mentes), ("masodik", mentes), ("nincs", k.gyoker / "nincs_ilyen")):
        ablak = Ablak(k, vezerlo)
        try:
            ablak.kattints("publishBackupRestore")
            ablak.nyitva("backupRestoreDialog")
            vezerlo.eredmenyek.clear()
            vezerlo.hibak.clear()
            ablak.allits("visszaallitasFut", True)
            vezerlo._visszaallitas_hattereben(str(honnan), str(vissza))
            k.pihen()
            if vezerlo.eredmenyek:
                darab, kihagyott = vezerlo.eredmenyek[0]
                ablak.zarva("backupRestoreDialog")
                uzenet = ablak.host.property("uzenet")
                sorok.append(f"{eset}|siker|{darab}~{kihagyott}|{kodol(uzenet)}")
            else:
                hiba = ablak.host.property("visszaallitasHiba")
                if hiba != vezerlo.hibak[0] or ablak.host.property("visszaallitasFut"):
                    raise RuntimeError(f"Váratlan hibaállapot: {hiba} / {vezerlo.hibak}")
                reszlet = hiba.removeprefix("The backup could not be restored: ")
                sorok.append(f"{eset}|hiba|{kodol(reszlet)}|{kodol(hiba)}")
        finally:
            ablak.lezar()
    return osszefuz(sorok)


def _vezerlo_hibak(k: Kornyezet) -> dict[str, str]:
    """A vezérlő hibaszövegei, a valódi hívásokból."""
    vezerlo = k.vezerlo()
    szovegek = {}

    def mer(kulcs, eredmeny):
        if eredmeny or not vezerlo.hibak:
            raise RuntimeError(f"A hívásnak hibát kellett volna adnia: {kulcs}")
        szovegek[kulcs] = vezerlo.hibak[-1]
        vezerlo.hibak.clear()

    mer("hiba_nincs_nev", vezerlo.ujKeszlet("", "/mnt/x", "minden", "lemez"))
    mer("hiba_nincs_cel", vezerlo.ujKeszlet("a", "", "minden", "lemez"))
    if not (vezerlo.ujKeszlet("a", "/x", "minden", "lemez")
            and vezerlo.ujKeszlet("b", "/x", "minden", "lemez")):
        raise RuntimeError(f"A mintakészletek nem jöttek létre: {vezerlo.hibak}")
    mer("hiba_nev_foglalt", vezerlo.ujKeszlet("a", "/x", "minden", "lemez"))
    mer("hiba_modositas", vezerlo.modositsdAKeszletet(2, "a", "/x", "minden", "lemez"))
    return szovegek


def _feliratok(k: Kornyezet) -> dict[str, str]:
    """Egy nyelv minden szövege a valódi felületről."""
    szovegek = _vezerlo_hibak(k)
    vezerlo = k.vezerlo()
    ablak = Ablak(k, vezerlo)
    try:
        ablak.hivd("nyisd")
        szovegek["alapnev"] = vezerlo.keszletek()[0]["nev"]
        szovegek["sav_cim_kivalasztva"] = ablak.ertek("publishBackupCdHeader", "text")
        szovegek["sav_mehet_kivalasztva"] = ablak.ertek("publishBackupGo", "text")
        for kulcs, nev in (
            ("sav_uj", "publishNewBackupSet"), ("sav_szerkesztes", "publishEditBackupSet"),
            ("sav_torles", "publishDeleteBackupSet"), ("sav_keszlet", "publishLabelBackupName"),
            ("sav_visszaallitas", "publishBackupRestore"), ("sav_megszakitas", "publishBackupStop"),
            ("sav_mindet", "publishBackupSelectAll"), ("sav_egyiket_sem", "publishBackupSelectNone"),
            ("sav_megse", "publishBackupCancel"),
        ):
            szovegek[kulcs] = ablak.ertek(nev, "text")
        kimenet = listava(ablak.elem("publishBackupOutputMode").property("model"))
        szovegek["sav_kimenet_cd"], szovegek["sav_kimenet_dvd"] = kimenet
        ablak.valaszd(-1)
        szovegek["sav_cim_ures"] = ablak.ertek("publishBackupCdHeader", "text")
        szovegek["sav_mehet_ures"] = ablak.ertek("publishBackupGo", "text")
        ablak.valaszd(0)

        ablak.urlapot_nyit("publishNewBackupSet")
        szovegek["urlap_cim_uj"] = ablak.ertek("backupSetDialog", "title")
        szovegek["urlap_gomb_uj"] = ablak.ertek("backupFormSave", "text")
        szovegek["urlap_megse"] = ablak.ertek("backupFormCancel", "text")
        racs = ablak.elem("backupSetDialog").property("contentItem").childItems()
        for kulcs, hely in (
            ("nev_felirat", 0), ("tipus_felirat", 2), ("cel_felirat", 4), ("fajlok_felirat", 6),
        ):
            szovegek[kulcs] = racs[hely].property("text")
        szovegek["tipus_cddvd"] = ablak.ertek("backupTypeCdDvd", "text")
        szovegek["tipus_lemez"] = ablak.ertek("backupTypeDisk", "text")
        szovegek["cel_gomb"] = ablak.ertek("backupChooseTarget", "text")
        for kulcs, felirat in zip(
            ("szuro_minden", "szuro_kepek", "szuro_fenykepezogep"),
            listava(ablak.host.property("szuroFeliratok")),
        ):
            szovegek[kulcs] = felirat
        ablak.kattints("backupFormCancel")
        ablak.zarva("backupSetDialog")
        ablak.urlapot_nyit("publishEditBackupSet")
        szovegek["urlap_cim_szerkesztes"] = ablak.ertek("backupSetDialog", "title")
        szovegek["urlap_gomb_szerkesztes"] = ablak.ertek("backupFormSave", "text")
        ablak.kattints("backupFormCancel")
        ablak.zarva("backupSetDialog")

        if not vezerlo.ujKeszlet("NEVHELY", "/x", "minden", "lemez"):
            raise RuntimeError(f"A második készlet nem jött létre: {vezerlo.hibak}")
        ablak.frissits()
        ablak.valaszd([sor["nev"] for sor in vezerlo.keszletek()].index("NEVHELY"))
        ablak.kattints("publishDeleteBackupSet")
        ablak.nyitva("backupDeleteDialog")
        szovegek["torles_cim"] = ablak.ertek("backupDeleteDialog", "title")
        szovegek["torles_uzenet"] = ablak.ertek("backupDeleteMessageLabel", "text").replace(
            "NEVHELY", "%1"
        )
        for kulcs, nev in (("torles_igen", "Yes"), ("torles_nem", "No"), ("torles_megse", "Cancel")):
            szovegek[kulcs] = ablak.ertek(f"backupDelete{nev}Button", "text")
        szovegek["torles_jelolo"] = ablak.ertek("backupDeleteRememberCheck", "text")
        ablak.kattints("backupDeleteCancelButton")
        ablak.zarva("backupDeleteDialog")

        ablak.kattints("publishBackupRestore")
        ablak.nyitva("backupRestoreDialog")
        szovegek["vissza_cim"] = ablak.ertek("backupRestoreDialog", "title")
        oszlop = ablak.elem("backupRestoreDialog").property("contentItem").childItems()
        szovegek["vissza_forras_felirat"] = oszlop[0].property("text")
        szovegek["vissza_cel_felirat"] = oszlop[2].property("text")
        for kulcs, nev in (
            ("vissza_mappa_gomb", "backupRestoreChooseFolder"),
            ("vissza_lemezkep_gomb", "backupRestoreChooseIso"),
            ("vissza_cel_gomb", "backupRestoreChooseTarget"),
            ("vissza_gomb", "backupRestoreGo"),
            ("vissza_megse", "backupRestoreCancel"),
        ):
            szovegek[kulcs] = ablak.ertek(nev, "text")
        ablak.kattints("backupRestoreGo")
        szovegek["vissza_hianyzik"] = ablak.ertek("backupRestoreError", "text")
        vezerlo._visszaallitas_hattereben(str(k.gyoker / "nincs_ilyen"), str(k.gyoker / "v"))
        k.pihen()
        szovegek["vissza_hiba"] = ablak.ertek("backupRestoreError", "text").replace(
            "Válasszon mentési mappát vagy ISO-lemezképet.", "%1"
        )
        vezerlo.visszaallitasKesz.emit(7001, 7002)
        ablak.zarva("backupRestoreDialog")
        szovegek["vissza_siker"] = (
            ablak.host.property("uzenet").replace("7001", "%1").replace("7002", "%2")
        )

    finally:
        ablak.lezar()
    return szovegek


def _valaszto_cimek(k: Kornyezet) -> dict[str, str]:
    """A három mappaválasztó címe a QML deklarációjának sorrendjében, és a lemezkép-választó."""
    ablak = Ablak(k, k.vezerlo())
    try:
        gyerekek = ablak.host.children()
        mappa = [e for e in gyerekek if e.metaObject().indexOfProperty("selectedFolder") >= 0]
        fajl = [e for e in gyerekek if e.metaObject().indexOfProperty("selectedFile") >= 0]
        if len(mappa) != 3 or len(fajl) != 1:
            raise RuntimeError(f"Váratlan választók: {len(mappa)} mappa, {len(fajl)} fájl")
        szovegek = dict(zip(
            ("valaszto_cel", "valaszto_forras", "valaszto_vissza"),
            (e.property("title") for e in mappa),
        ))
        szovegek["valaszto_lemezkep"] = fajl[0].property("title")
        szovegek["valaszto_szuro_iso"], szovegek["valaszto_szuro_minden"] = listava(
            fajl[0].property("nameFilters")
        )
    finally:
        ablak.lezar()
    return szovegek


def _szoveg_es_mappa_tablak(k: Kornyezet) -> tuple[str, str]:
    from PySide6.QtCore import QTranslator

    ts = k.picasapy / "src/picasapy/app/i18n/picasapy_hu.ts"
    qm = k.gyoker / "picasapy_hu.qm"
    lrelease = Path(sys.executable).parent / "pyside6-lrelease"
    subprocess.run(
        [str(lrelease), str(ts), "-qm", str(qm), "-silent"],
        check=True, capture_output=True, timeout=120,
    )
    nyelvek = {}
    mappak = []
    for nyelv in ("angol", "magyar"):
        fordito = QTranslator()
        if nyelv == "magyar":
            if not fordito.load(str(qm)):
                raise RuntimeError("A magyar szótár nem tölthető be")
            k.app.installTranslator(fordito)
        try:
            szovegek = {**_feliratok(k), **_valaszto_cimek(k)}
            for alak in KEPEK_ALAKOK:
                k.kepek_utja = k.csere(alak)
                alaphely = k.vezerlo().lemezkepAlapHely()
                mappak.append(f"{alak}|{nyelv}|{k.vissza(alaphely)}|{szovegek['alapnev']}")
            k.kepek_utja = str(k.kepek)
            nyelvek[nyelv] = szovegek
        finally:
            if nyelv == "magyar":
                k.app.removeTranslator(fordito)
    if set(nyelvek["angol"]) != set(nyelvek["magyar"]):
        raise RuntimeError("A két nyelv kulcsai eltérnek")
    sorok = [
        f"{kulcs}|{kodol(nyelvek['angol'][kulcs])}|{kodol(nyelvek['magyar'][kulcs])}"
        for kulcs in sorted(nyelvek["angol"])
    ]
    return osszefuz(sorok), osszefuz(mappak)


def _mer(picasapy: Path, gyoker: Path) -> dict[str, str]:
    sys.path.insert(0, str(picasapy / "src"))
    from PySide6.QtCore import QLocale

    QLocale.setDefault(QLocale.c())
    k = Kornyezet(picasapy, gyoker)
    szovegek, mappak = _szoveg_es_mappa_tablak(k)
    jelenetek, lepesek = _jelenet_tablak(k)
    foglalt_keszletek, foglalt = _foglalt_tablak(k)
    return {
        "PICASAPY_SZOVEGEK": szovegek,
        "PICASAPY_MAPPAK": mappak,
        "PICASAPY_MEGNYITAS": _megnyitas_tabla(k),
        "PICASAPY_JELENETEK": jelenetek,
        "PICASAPY_LEPESEK": lepesek,
        "PICASAPY_FOGLALT_KESZLETEK": foglalt_keszletek,
        "PICASAPY_FOGLALT": foglalt,
        "PICASAPY_LEVAGOTT_JELEK": _levagott_jelek_tabla(),
        "PICASAPY_FEHER": _feher_tabla(k),
        "PICASAPY_SAV": _sav_tabla(k),
        "PICASAPY_TORLES": _torles_tabla(k),
        "PICASAPY_VISSZAALLITAS": _visszaallitas_tabla(k),
        "PICASAPY_FUTAS": _futas_tabla(k),
    }


def _rust_blokk(tablak: dict[str, str]) -> str:
    return "".join(
        f'const {nev}: &str = r###"{tabla}"###;\n' for nev, tabla in tablak.items()
    )


def _felosztas(forras: str) -> tuple[str, str, str]:
    elo, kezdet, maradek = forras.partition(_KEZDET)
    blokk, veg, utan = maradek.partition(_VEG)
    if not kezdet or not veg:
        raise RuntimeError(f"A Rust tesztben nincsenek meg a jelölősorok: {_TESZT}")
    return elo + kezdet, blokk, veg + utan


def main() -> int:
    elemzo = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    elemzo.add_argument("--check", action="store_true", help="csak összevetés")
    kapcsolok = elemzo.parse_args()
    gyoker_ertek = os.environ.get("PICASAPY_ROOT")
    if not gyoker_ertek:
        print("Állítsd be a PICASAPY_ROOT változót a PicasaPy munkafára.", file=sys.stderr)
        return 2
    picasapy = Path(gyoker_ertek).resolve()
    for ut in _FORRASOK:
        print(f"{ut}: sha256 {hashlib.sha256((picasapy / ut).read_bytes()).hexdigest()}")
    _IDEIGLENES.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="mentes-meres-", dir=_IDEIGLENES) as mappa:
        ideiglenes = Path(mappa)
        # a mérés ne olvassa és ne írja a felhasználó beállításait
        for valtozo in ("HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
            os.environ[valtozo] = str(ideiglenes / valtozo.lower())
        os.environ["QT_QPA_PLATFORM"] = "offscreen"
        os.environ["QML_DISABLE_DISK_CACHE"] = "1"
        tablak = _mer(picasapy, ideiglenes)
    elo, regi, utan = _felosztas(_TESZT.read_text(encoding="utf-8"))
    uj = _rust_blokk(tablak)
    sorszam = {nev: tabla.count("\n") for nev, tabla in tablak.items()}
    print(f"Mért sorok: {sorszam}")
    if not kapcsolok.check:
        _TESZT.write_text(elo + uj + utan, encoding="utf-8")
        print(f"Kiírva: {_TESZT}")
        return 0
    if regi == uj:
        print("A PicasaPy-mérés egyezik a Rust teszt tábláival.")
        return 0
    elteres = difflib.unified_diff(regi.splitlines(), uj.splitlines(), "teszt", "mérés", lineterm="")
    print("\n".join(elteres), file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
