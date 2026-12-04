//! A dátummódosító modelljének tesztjei a futtatott PicasaPy mért tábláival (#304).
//!
//! A két jelölősor közti táblákat a `tests/idobelyeg_meres.py` írja; kézzel nem szerkesztendők.
//! A mért források a PicasaPy `f344ecf32d840a245da0d379297b33a449dbe151` commitjának
//! `app/timestamp_controller.py` és `qml/PicasaPy/AdjustTimestampDialog.qml` fájlja. A mérés
//! (időzóna: `Europe/Budapest`) és az összevetés:
//!
//! ```sh
//! PICASAPY_ROOT=/ut/a/PicasaPy /ut/a/PicasaPy/.venv/bin/python -B \
//!     crates/pr-app/tests/idobelyeg_meres.py --check
//! ```
//!
//! - `PICASAPY_KEPEK`: `sor|fájlnév|felvételi idő|fájlidő|előnézet`; a `-` hiányzó felvételi idő.
//! - `PICASAPY_URES_FELVETEL`: `felvételi idő|fájlidő|a kép ideje`.
//! - `PICASAPY_ESETEK`: `név|sorok|megjelenített idő|új idő|mód|eredmény`.
//! - `PICASAPY_ALAKOK`: `az új idő szövege|eredmény`; `PICASAPY_ELTERO_ALAKOK` ugyanez azokra
//!   az alakokra, amelyeket a PicasaPy elfogad, a modell nem.
//! - `PICASAPY_PARBESZED`: `jelenet|sorok|lépések|cím|jelenlegi dátum|jelenlegi idő|új dátum|`
//!   `új idő|mód|naptár hónapja|naptárrács|elfogadás`; az állapot az elfogadás előtti.
//! - A mezők nem nyomtatható és határoló jelei `{uXXXX}` alakúak.

use super::*;

// <picasapy-meres>
const PICASAPY_KEPEK: &str = r###"0|a.jpg|2020-02-28T23:59:59|2015-05-05T05:00:00|2020-02-28 23:59:59
1|b.jpg|2021-02-28T12:00:00|2015-05-05T05:01:00|2021-02-28 12:00:00
2|c.jpg|2020-01-31T08:00:00|2015-05-05T05:02:00|2020-01-31 08:00:00
3|d.jpg|2019-12-31T23:30:00|2015-05-05T05:03:00|2019-12-31 23:30:00
4|e.jpg|-|2020-03-29T01:59:59.250000|2020-03-29 01:59:59
5|f.mp4|-|2018-06-15T14:30:45.500000|2018-06-15 14:30:45
6|g.jpg|2020-02-29T10:00:00|2015-05-05T05:06:00|2020-02-29 10:00:00
7|h.jpg|nem datum|2015-05-05T05:07:00|kivetel:ValueError
8|i.jpg|9999-12-31T12:00:00|2015-05-05T05:08:00|9999-12-31 12:00:00
9|j.jpg|0001-01-01T00:00:00|2015-05-05T05:09:00|1-01-01 00:00:00
10|k.jpg|0099-05-05T05:05:05|2015-05-05T05:10:00|99-05-05 05:05:05
11|l.jpg|2020-06-01T10:11:12.750000|2015-05-05T05:11:00|2020-06-01 10:11:12
12|m.jpg|2020-06-01|2015-05-05T05:12:00|2020-06-01 00:00:00
13|o.jpg|-|2017-08-09T10:11:12.125000|2017-08-09 10:11:12
"###;
const PICASAPY_URES_FELVETEL: &str = r###"-|2020-03-29T01:59:59.250000|2020-03-29T01:59:59.250000
|2020-03-29T01:59:59.250000|2020-03-29T01:59:59.250000
"###;
const PICASAPY_ESETEK: &str = r###"szokonap_eltolas|0,1,2|2020-02-28 23:59:59|2020-02-29 23:59:59|eltolas|0=2020-02-29T23:59:59;1=2021-03-01T12:00:00;2=2020-02-01T08:00:00
szokonap_azonos|0,1|2020-02-28 23:59:59|2020-02-29 12:00:00|azonos|0=2020-02-29T12:00:00;1=2020-02-29T12:00:00
honap_vege_eltolas|1,2|2021-02-28 12:00:00|2021-03-31 12:00:00|eltolas|1=2021-03-31T12:00:00;2=2020-03-02T08:00:00
evathaladas_elore|0,3|2020-02-28 23:59:59|2020-02-29 00:29:59|eltolas|0=2020-02-29T00:29:59;3=2020-01-01T00:00:00
evathaladas_vissza|0,2|2020-02-28 23:59:59|2019-12-31 23:59:59|eltolas|0=2019-12-31T23:59:59;2=2019-12-03T08:00:00
tobb_ev_eltolas|0,1,2,3|2020-02-28 23:59:59|2025-07-15 06:07:08|eltolas|0=2025-07-15T06:07:08;1=2026-07-15T18:07:09;2=2025-06-16T14:07:09;3=2025-05-17T05:37:09
tobb_ev_azonos|0,1,2,3|2020-02-28 23:59:59|2025-07-15 06:07:08|azonos|0=2025-07-15T06:07:08;1=2025-07-15T06:07:08;2=2025-07-15T06:07:08;3=2025-07-15T06:07:08
idonelkuli_eltolas|4,5|2020-03-29 01:59:59|2020-03-29 03:30:00|eltolas|4=2020-03-29T03:30:00.250000;5=2018-06-15T16:00:46.500000
idonelkuli_azonos|4,5,13|2020-03-29 01:59:59|2022-01-01 00:00:00|azonos|4=2022-01-01T00:00:00;5=2022-01-01T00:00:00;13=2022-01-01T00:00:00
idonelkuli_masodik|0,4,5|2020-02-28 23:59:59|2020-03-01 00:00:00|eltolas|0=2020-03-01T00:00:00;4=2020-03-30T02:00:00.250000;5=2018-06-16T14:30:46.500000
kezi_datum|0,6|2020-02-28 23:59:59|2020-03-01 23:59:59|eltolas|0=2020-03-01T23:59:59;6=2020-03-02T10:00:00
mikromasodperc|11|2020-06-01 10:11:12|2020-06-02 10:11:12|eltolas|11=2020-06-02T10:11:12.750000
mikromasodperc_azonos|11|2020-06-01 10:11:12|2020-06-02 10:11:12|azonos|11=2020-06-02T10:11:12
csak_datum|11,12|2020-06-01 10:11:12|2020-06-02 00:00:00|eltolas|11=2020-06-02T00:00:00.750000;12=2020-06-01T13:48:48
ket_idonelkuli|4,13|2020-03-29 01:59:59|2017-08-10 10:11:12|eltolas|4=2017-08-10T10:11:12.250000;13=2014-12-21T18:22:25.125000
hibas_masodik_eltolas|0,7|2020-02-28 23:59:59|2020-03-01 00:00:00|eltolas|elutasit
hibas_masodik_azonos|0,7|2020-02-28 23:59:59|2020-03-01 00:00:00|azonos|0=2020-03-01T00:00:00;7=2020-03-01T00:00:00
tulcsordul_elore|0,8|2020-02-28 23:59:59|2020-03-01 00:00:00|eltolas|elutasit
tulcsordul_elore_azonos|0,8|2020-02-28 23:59:59|2020-03-01 00:00:00|azonos|0=2020-03-01T00:00:00;8=2020-03-01T00:00:00
hataron_belul_elore|0,8|2020-02-28 23:59:59|2020-02-29 11:59:58|eltolas|0=2020-02-29T11:59:58;8=9999-12-31T23:59:59
hataron_tul_elore|0,8|2020-02-28 23:59:59|2020-02-29 11:59:59|eltolas|elutasit
tulcsordul_vissza|0,9|2020-02-28 23:59:59|2020-02-28 23:59:58|eltolas|elutasit
hataron_belul_vissza|0,9|2020-02-28 23:59:59|2020-02-28 23:59:59|eltolas|0=2020-02-28T23:59:59;9=0001-01-01T00:00:00
valtozatlan|0,1|2020-02-28 23:59:59|2020-02-28 23:59:59|eltolas|0=2020-02-28T23:59:59;1=2021-02-28T12:00:00
ures_kijeloles||2020-01-01 00:00:00|2020-01-02 00:00:00|eltolas|elutasit
ervenytelen_nap_eltolas|0|2020-02-28 23:59:59|2021-02-29 10:00:00|eltolas|elutasit
ervenytelen_nap_azonos|0|2020-02-28 23:59:59|2021-02-29 10:00:00|azonos|elutasit
ervenytelen_ora|0|2020-02-28 23:59:59|2021-03-01 24:00:00|azonos|elutasit
haromjegyu_uj_ev|0|2020-02-28 23:59:59|999-01-01 10:00:00|azonos|elutasit
otjegyu_uj_ev|0|2020-02-28 23:59:59|10000-01-01 00:00:00|azonos|elutasit
ures_uj|0|2020-02-28 23:59:59||azonos|elutasit
ervenytelen_megjelenitett_eltolas|0|999-01-01 00:00:00|2020-01-01 00:00:00|eltolas|elutasit
ervenytelen_megjelenitett_azonos|0|999-01-01 00:00:00|2020-01-01 00:00:00|azonos|elutasit
korulvett_szoveg|0|  2020-02-28 23:59:59 {u001c}|{u00a0} 2020-03-01 00:00:00{u0009}|eltolas|0=2020-03-01T00:00:00
mas_megjelenitett|0,1|2000-01-01 00:00:00|2000-01-02 00:00:00|eltolas|0=2020-02-29T23:59:59;1=2021-03-01T12:00:00
hosszu_tartomany|9|1-01-01 00:00:00|9999-12-31 23:59:59|eltolas|elutasit
"###;
const PICASAPY_ALAKOK: &str = r###"2020-01-01|2020-01-01T00:00:00
2020-02-29|2020-02-29T00:00:00
2000-02-29|2000-02-29T00:00:00
2020-01-01T10|2020-01-01T10:00:00
2020-01-01 10:20|2020-01-01T10:20:00
2020-01-01 10:20:30|2020-01-01T10:20:30
2020-01-01x10:20:30|2020-01-01T10:20:30
2020-01-01é10:20:30|2020-01-01T10:20:30
2020-01-01510:20:30|2020-01-01T10:20:30
2020-01-01_00:00:00|2020-01-01T00:00:00
2020-01-01{u000a}10:20:30|2020-01-01T10:20:30
2020-01-01 10:20:30.5|2020-01-01T10:20:30.500000
2020-01-01 10:20:30,5|2020-01-01T10:20:30.500000
2020-01-01 10:20:30.1234567|2020-01-01T10:20:30.123456
2020-01-01 10:20:30.0000001|2020-01-01T10:20:30
2020-01-01 10:20:30.123456789012|2020-01-01T10:20:30.123456
2020-01-01 10.5|2020-01-01T10:00:00.500000
2020-01-01 10:20.5|2020-01-01T10:20:00.500000
  2020-01-01 10:20:30{u0009}|2020-01-01T10:20:30
{u001c}2020-01-01 10:20:30{u3000}|2020-01-01T10:20:30
0001-01-01 00:00:00|0001-01-01T00:00:00
9999-12-31 23:59:59.999999|9999-12-31T23:59:59.999999
1900-02-29|elutasit
2021-02-29|elutasit
0000-01-01|elutasit
10000-01-01|elutasit
999-01-01|elutasit
2020-1-01|elutasit
2020-01-1|elutasit
2020/01/01|elutasit
2020-13-01|elutasit
2020-00-10|elutasit
2020-04-31|elutasit
2020-01-00|elutasit
2020-01-01  10:20:30|elutasit
2020-01-01T|elutasit
2020-01-01 24:00:00|elutasit
2020-01-01 23:60:00|elutasit
2020-01-01 23:59:60|elutasit
2020-01-01 1:20:30|elutasit
2020-01-01 10:2|elutasit
2020-01-01 10:20:3|elutasit
2020-01-01 10-20-30|elutasit
2020-01-01 10:20:30.|elutasit
2020-01-01 10:20:30.12a|elutasit
2020-01-01 10:20:|elutasit
2020-01-01 10::30|elutasit
2020-01-01 :20:30|elutasit
+2020-01-01|elutasit
-020-01-01|elutasit
2020-01-01 10:2０:30|elutasit
2020-01-0110:20:30|elutasit
|elutasit
   |elutasit
abc|elutasit
{u200b}2020-01-01|elutasit
2020-01-01 10:20:30Z|elutasit
2020-01-01 10:20:30+02:00|elutasit
"###;
const PICASAPY_ELTERO_ALAKOK: &str = r###"20200101|2020-01-01T00:00:00
2020-W01-1|2019-12-30T00:00:00
2020-01-01 1020|2020-01-01T10:20:00
2020-01-01 102030|2020-01-01T10:20:30
"###;
const PICASAPY_PARBESZED: &str = r###"egy_kep|0||Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
tobb_kep_forditott_sorrendben|2,1,0||Adjust Photo Date - 3 items|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
idonelkuli|4||Adjust Photo Date|2020-03-29|01:59:59|2020-03-29|01:59:59|eltolas|2020-3|2020-02-24 24- 25- 26- 27- 28- 29- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5-|-
mikromasodpercnel|11||Adjust Photo Date|2020-06-01|10:11:12|2020-06-01|10:11:12|eltolas|2020-6|2020-06-01 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 1- 2- 3- 4- 5- 6- 7- 8- 9- 10- 11- 12-|-
kezi_datum|6||Adjust Photo Date|2020-02-29|10:00:00|2020-02-29|10:00:00|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
ketjegyu_ev|10||Adjust Photo Date|99-05-05|05:05:05|99-05-05|05:05:05|eltolas|99-5|1999-04-26 26- 27- 28- 29- 30- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6-|-
egyes_ev|9||Adjust Photo Date|1-01-01|00:00:00|1-01-01|00:00:00|eltolas|1-1|1900-12-31 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9- 10-|-
utolso_ev|8||Adjust Photo Date|9999-12-31|12:00:00|9999-12-31|12:00:00|eltolas|9999-12|9999-11-29 29- 30- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
hibas_elso|7,11||nem nyilik
egyetlen_hibas|7||nem nyilik
ures_kijeloles|||nem nyilik
hibas_masodik_megnyilik|0,7||Adjust Photo Date - 2 items|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
naptar_evathaladas_elore|3|honap:+1|Adjust Photo Date|2019-12-31|23:30:00|2019-12-31|23:30:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
naptar_oda_vissza|3|honap:+1 honap:+1 honap:-1|Adjust Photo Date|2019-12-31|23:30:00|2019-12-31|23:30:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
naptar_evathaladas_vissza|2|honap:-1|Adjust Photo Date|2020-01-31|08:00:00|2020-01-31|08:00:00|eltolas|2019-12|2019-11-25 25- 26- 27- 28- 29- 30- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5-|-
naptar_szokonap_nelkul|1||Adjust Photo Date|2021-02-28|12:00:00|2021-02-28|12:00:00|eltolas|2021-2|2021-02-01 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 1- 2- 3- 4- 5- 6- 7- 8- 9- 10- 11- 12- 13- 14-|-
naptar_nap_valasztas|0|honap:+1 nap:2020-03-31|Adjust Photo Date|2020-02-28|23:59:59|2020-03-31|23:59:59|eltolas|2020-3|2020-02-24 24- 25- 26- 27- 28- 29- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5-|-
naptar_tiltott_nap|0|nap:2020-01-27|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
naptar_ketjegyu_ev_lepes|10|honap:+1|Adjust Photo Date|99-05-05|05:05:05|99-05-05|05:05:05|eltolas|1999-6|1999-05-31 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 1- 2- 3- 4- 5- 6- 7- 8- 9- 10- 11-|-
naptar_ketjegyu_ev_valasztas|10|nap:1999-05-10 elfogad|Adjust Photo Date|99-05-05|05:05:05|1999-05-10|05:05:05|eltolas|99-5|1999-04-26 26- 27- 28- 29- 30- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6-|99-05-05 05:05:05>1999-05-10 05:05:05>eltolas>elutasit
naptar_ketjegyu_ev_vissza|10|honap:-1|Adjust Photo Date|99-05-05|05:05:05|99-05-05|05:05:05|eltolas|1999-4|1999-03-29 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
naptar_tizezres_ev|8|honap:+1 nap:10000-01-15 elfogad|Adjust Photo Date|9999-12-31|12:00:00|10000-01-15|12:00:00|eltolas|10000-1|9999-12-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6-|9999-12-31 12:00:00>10000-01-15 12:00:00>eltolas>elutasit
ido_lepes_fel_hatar|0|lep:+1|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
ido_lepes_le|0|lep:-1|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:58:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
ido_lepes_le_hatar|9|lep:-1|Adjust Photo Date|1-01-01|00:00:00|1-01-01|00:00:00|eltolas|1-1|1900-12-31 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9- 10-|-
ido_lepes_fel|2|lep:+1 lep:+1|Adjust Photo Date|2020-01-31|08:00:00|2020-01-31|08:02:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
ido_beiras|0|ido:08:30:00|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|08:30:00|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
ido_beiras_ejfel|0|ido:00:00:00|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|00:00:00|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
ido_beiras_hibas_ora|2|ido:25:00:00|Adjust Photo Date|2020-01-31|08:00:00|2020-01-31|08:00:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
ido_beiras_hibas_perc|2|ido:12:60:00|Adjust Photo Date|2020-01-31|08:00:00|2020-01-31|08:00:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
ido_beiras_betu|2|ido:abc|Adjust Photo Date|2020-01-31|08:00:00|2020-01-31|08:00:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|-
mod_valtas|0|mod:abs|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:59:59|azonos|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
mod_vissza|0|mod:abs mod:rel|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
ujranyitas_nem_emlekezik|0|mod:abs ido:01:02:03 honap:+1 ujranyit|Adjust Photo Date|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|-
elfogad_valtozatlan|4,5|elfogad|Adjust Photo Date - 2 items|2020-03-29|01:59:59|2020-03-29|01:59:59|eltolas|2020-3|2020-02-24 24- 25- 26- 27- 28- 29- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5-|2020-03-29 01:59:59>2020-03-29 01:59:59>eltolas>4=2020-03-29T01:59:59.250000;5=2018-06-15T14:30:45.500000
elfogad_szokonap|0,1,2|nap:2020-02-29 elfogad|Adjust Photo Date - 3 items|2020-02-28|23:59:59|2020-02-29|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|2020-02-28 23:59:59>2020-02-29 23:59:59>eltolas>0=2020-02-29T23:59:59;1=2021-03-01T12:00:00;2=2020-02-01T08:00:00
elfogad_forditott_sorrend|2,1,0|nap:2020-02-29 elfogad|Adjust Photo Date - 3 items|2020-02-28|23:59:59|2020-02-29|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|2020-02-28 23:59:59>2020-02-29 23:59:59>eltolas>0=2020-02-29T23:59:59;1=2021-03-01T12:00:00;2=2020-02-01T08:00:00
elfogad_evathaladas|3,4|honap:+1 nap:2020-01-01 ido:00:10:00 elfogad|Adjust Photo Date - 2 items|2019-12-31|23:30:00|2020-01-01|00:10:00|eltolas|2020-1|2019-12-30 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6- 7- 8- 9-|2019-12-31 23:30:00>2020-01-01 00:10:00>eltolas>3=2020-01-01T00:10:00;4=2020-03-29T02:39:59.250000
elfogad_azonos|0,1|mod:abs ido:12:00:00 elfogad|Adjust Photo Date - 2 items|2020-02-28|23:59:59|2020-02-28|12:00:00|azonos|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|2020-02-28 23:59:59>2020-02-28 12:00:00>azonos>0=2020-02-28T12:00:00;1=2020-02-28T12:00:00
elfogad_egy_kep_eltolas|6|nap:2020-02-01 elfogad|Adjust Photo Date|2020-02-29|10:00:00|2020-02-01|10:00:00|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|2020-02-29 10:00:00>2020-02-01 10:00:00>eltolas>6=2020-02-01T10:00:00
elfogad_haromjegyu_ev|10|elfogad|Adjust Photo Date|99-05-05|05:05:05|99-05-05|05:05:05|eltolas|99-5|1999-04-26 26- 27- 28- 29- 30- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5- 6-|99-05-05 05:05:05>99-05-05 05:05:05>eltolas>elutasit
elfogad_tulcsordulas|0,8|honap:+1 nap:2020-03-01 elfogad|Adjust Photo Date - 2 items|2020-02-28|23:59:59|2020-03-01|23:59:59|eltolas|2020-3|2020-02-24 24- 25- 26- 27- 28- 29- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 1- 2- 3- 4- 5-|2020-02-28 23:59:59>2020-03-01 23:59:59>eltolas>elutasit
elfogad_hibas_masodik_eltolas|0,7|elfogad|Adjust Photo Date - 2 items|2020-02-28|23:59:59|2020-02-28|23:59:59|eltolas|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|2020-02-28 23:59:59>2020-02-28 23:59:59>eltolas>elutasit
elfogad_hibas_masodik_azonos|0,7|mod:abs elfogad|Adjust Photo Date - 2 items|2020-02-28|23:59:59|2020-02-28|23:59:59|azonos|2020-2|2020-01-27 27- 28- 29- 30- 31- 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 1- 2- 3- 4- 5- 6- 7- 8-|2020-02-28 23:59:59>2020-02-28 23:59:59>azonos>0=2020-02-28T23:59:59;7=2020-02-28T23:59:59
"###;
const PICASAPY_FELIRATOK: &str = r###"cim_egy|1|Adjust Photo Date
eltolas|-|Adjust all photo dates by the amount
azonos|-|Set all photos to the same date and time
cim_ketto|2|Adjust Photo Date - 2 items
cim_tizenegy|11|Adjust Photo Date - 11 items
"###;
// </picasapy-meres>

/// A `{uXXXX}` jelek visszaalakítása.
fn dekodol(mezo: &str) -> Result<String, String> {
    let mut reszek = mezo.split("{u");
    let mut ki = reszek.next().unwrap_or_default().to_owned();
    for resz in reszek {
        let (kod, maradek) = resz.split_once('}').ok_or("lezáratlan jel")?;
        let kod = u32::from_str_radix(kod, 16).map_err(|hiba| hiba.to_string())?;
        ki.push(char::from_u32(kod).ok_or("érvénytelen jel")?);
        ki.push_str(maradek);
    }
    Ok(ki)
}

/// A tábla sorai `|` mentén mezőkre bontva; üres táblát hibának vesz.
fn sorok(tabla: &str) -> Result<Vec<Vec<&str>>, String> {
    let ki: Vec<Vec<&str>> = tabla
        .split_terminator('\n')
        .map(|sor| sor.split('|').collect())
        .collect();
    if ki.is_empty() {
        return Err("üres mért tábla".to_owned());
    }
    Ok(ki)
}

fn idopont(szoveg: &str) -> Result<Idopont, String> {
    Idopont::elemez(szoveg).ok_or_else(|| format!("nem értelmezhető mért idő: {szoveg}"))
}

fn mert_kepek() -> Result<Vec<KepIdo>, String> {
    sorok(PICASAPY_KEPEK)?
        .into_iter()
        .map(|mezok| match mezok.as_slice() {
            [sor, _nev, felvetel, fajlido, _elonezet] => Ok(KepIdo {
                sor: sor.parse().map_err(|_| "hibás sorszám".to_owned())?,
                felvetel: match *felvetel {
                    "-" => None,
                    mezo => Some(dekodol(mezo)?),
                },
                fajlido: idopont(fajlido)?,
            }),
            _ => Err(format!("hibás képsor: {mezok:?}")),
        })
        .collect()
}

/// A vesszős sorszámlista képei, a lista sorrendjében.
fn kijeloltek(lista: &str) -> Result<Vec<KepIdo>, String> {
    let kepek = mert_kepek()?;
    lista
        .split_terminator(',')
        .map(|sorszam| {
            kepek
                .iter()
                .find(|kep| kep.sor.to_string() == sorszam)
                .cloned()
                .ok_or_else(|| format!("nincs ilyen mért sor: {sorszam}"))
        })
        .collect()
}

fn mod_nevbol(nev: &str) -> Result<Mod, String> {
    match nev {
        "eltolas" => Ok(Mod::Eltolas),
        "azonos" => Ok(Mod::Azonos),
        _ => Err(format!("ismeretlen mód: {nev}")),
    }
}

fn mod_neve(modja: Mod) -> &'static str {
    match modja {
        Mod::Eltolas => "eltolas",
        Mod::Azonos => "azonos",
    }
}

/// Az eredmény a mérő alakjában: `sor=új idő;...` vagy `elutasit`.
fn eredmeny(kapott: &Result<Vec<UjIdo>, Hiba>) -> String {
    kapott.as_ref().map_or_else(
        |_| "elutasit".to_owned(),
        |idok| {
            idok.iter()
                .map(|uj| format!("{}={}", uj.sor, uj.ido.iso()))
                .collect::<Vec<_>>()
                .join(";")
        },
    )
}

#[test]
fn a_kepek_ideje_es_elonezete_a_picasapy_szerint() -> Result<(), String> {
    for (mezok, kep) in sorok(PICASAPY_KEPEK)?.into_iter().zip(mert_kepek()?) {
        let [_, nev, _, _, vart] = mezok.as_slice() else {
            return Err(format!("hibás képsor: {mezok:?}"));
        };
        let kapott = elonezet(&kep);
        if vart.starts_with("kivetel:") {
            assert_eq!(
                kapott,
                Err(Hiba::ErvenytelenKepido { sor: kep.sor }),
                "{nev}"
            );
        } else {
            assert_eq!(kapott, Ok((*vart).to_owned()), "{nev}");
        }
    }
    Ok(())
}

#[test]
fn ures_vagy_hianyzo_felvetel_a_fajlidore_esik_vissza() -> Result<(), String> {
    for mezok in sorok(PICASAPY_URES_FELVETEL)? {
        let [felvetel, fajlido, vart] = mezok.as_slice() else {
            return Err(format!("hibás sor: {mezok:?}"));
        };
        let kep = KepIdo {
            sor: 0,
            felvetel: (*felvetel != "-").then(|| (*felvetel).to_owned()),
            fajlido: idopont(fajlido)?,
        };
        assert_eq!(kep.ido().map(Idopont::iso), Ok((*vart).to_owned()));
    }
    Ok(())
}

#[test]
fn az_elfogadas_esetei_a_picasapy_szerint() -> Result<(), String> {
    for mezok in sorok(PICASAPY_ESETEK)? {
        let [nev, lista, megjelenitett, uj, modja, vart] = mezok.as_slice() else {
            return Err(format!("hibás esetsor: {mezok:?}"));
        };
        let kapott = uj_idok(
            &kijeloltek(lista)?,
            &dekodol(megjelenitett)?,
            &dekodol(uj)?,
            mod_nevbol(modja)?,
        );
        assert_eq!(eredmeny(&kapott), *vart, "{nev}");
    }
    Ok(())
}

/// Az új idő szövege azonos módban, az első mért kép előnézete mellett.
fn alak_eredmenye(szoveg: &str) -> Result<Result<Vec<UjIdo>, Hiba>, String> {
    let kepek = kijeloltek("0")?;
    let elso = kepek.first().ok_or("nincs mért kép")?;
    let megjelenitett = elonezet(elso).map_err(|hiba| hiba.to_string())?;
    Ok(uj_idok(&kepek, &megjelenitett, szoveg, Mod::Azonos))
}

#[test]
fn a_datumszovegek_ertelmezese_a_picasapy_szerint() -> Result<(), String> {
    for mezok in sorok(PICASAPY_ALAKOK)? {
        let [bemenet, vart] = mezok.as_slice() else {
            return Err(format!("hibás alaksor: {mezok:?}"));
        };
        let kapott = alak_eredmenye(&dekodol(bemenet)?)?;
        assert_eq!(
            eredmeny(&kapott).trim_start_matches("0="),
            *vart,
            "{bemenet}"
        );
    }
    Ok(())
}

#[test]
fn a_tomor_es_a_heti_alakot_a_modell_a_picasapytol_elteroen_elutasitja() -> Result<(), String> {
    for mezok in sorok(PICASAPY_ELTERO_ALAKOK)? {
        let [bemenet, picasapy] = mezok.as_slice() else {
            return Err(format!("hibás alaksor: {mezok:?}"));
        };
        assert_ne!(*picasapy, "elutasit", "{bemenet}: már nem eltérés");
        assert_eq!(
            alak_eredmenye(bemenet)?,
            Err(Hiba::ErvenytelenUjIdo),
            "{bemenet}"
        );
    }
    Ok(())
}

/// A naptárrács a mérő alakjában: az első cella dátuma, majd a 42 felirat.
fn racs(parbeszed: &IdoParbeszed) -> String {
    let cellak = parbeszed.naptar_cellai();
    let elso = cellak
        .first()
        .map(|cella| cella.nap.szoveg())
        .unwrap_or_default();
    let feliratok: Vec<String> = cellak
        .iter()
        .map(|cella| {
            let tiltas = if cella.engedelyezett { "" } else { "-" };
            format!("{}{tiltas}", cella.nap.nap())
        })
        .collect();
    format!("{elso} {}", feliratok.join(" "))
}

fn allapot(parbeszed: &IdoParbeszed) -> String {
    let (ev, honap) = parbeszed.naptar_honapja();
    [
        parbeszed.cim(),
        parbeszed.jelenlegi_datum(),
        parbeszed.jelenlegi_ido(),
        parbeszed.uj_datum(),
        parbeszed.uj_ido(),
        mod_neve(parbeszed.modja()).to_owned(),
        format!("{ev}-{honap}"),
        racs(parbeszed),
    ]
    .join("|")
}

fn lep(parbeszed: &IdoParbeszed, lepes: &str, lista: &str) -> Result<IdoParbeszed, String> {
    let (fajta, adat) = lepes.split_once(':').unwrap_or((lepes, ""));
    let irany = || adat.parse::<i32>().map_err(|hiba| hiba.to_string());
    Ok(match fajta {
        "honap" => parbeszed.with_naptar_lepes(irany()?),
        "lep" => parbeszed.with_ido_lepes(irany()?),
        "ido" => parbeszed.with_ido_szoveg(adat),
        "mod" if adat == "abs" => parbeszed.with_mod(Mod::Azonos),
        "mod" if adat == "rel" => parbeszed.with_mod(Mod::Eltolas),
        "nap" => {
            let cella = parbeszed
                .naptar_cellai()
                .iter()
                .position(|cella| cella.nap.szoveg() == adat)
                .ok_or_else(|| format!("a naptárban nincs ilyen nap: {adat}"))?;
            parbeszed.with_naptar_cella(cella)
        }
        "ujranyit" => IdoParbeszed::nyit(kijeloltek(lista)?).map_err(|hiba| hiba.to_string())?,
        _ => return Err(format!("ismeretlen lépés: {lepes}")),
    })
}

/// A jelenet lejátszása a modellen, a mérő sorának negyedik mezőjétől kezdődő alakban.
fn jatssz(lista: &str, lepesek: &str) -> Result<String, String> {
    let Ok(mut parbeszed) = IdoParbeszed::nyit(kijeloltek(lista)?) else {
        return Ok("nem nyilik".to_owned());
    };
    let mut elfogadas = "-".to_owned();
    for lepes in lepesek.split_whitespace() {
        if lepes == "elfogad" {
            elfogadas = format!(
                "{} {}>{} {}>{}>{}",
                parbeszed.jelenlegi_datum(),
                parbeszed.jelenlegi_ido(),
                parbeszed.uj_datum(),
                parbeszed.uj_ido(),
                mod_neve(parbeszed.modja()),
                eredmeny(&parbeszed.elfogad()),
            );
        } else {
            parbeszed = lep(&parbeszed, lepes, lista)?;
        }
    }
    Ok(format!("{}|{elfogadas}", allapot(&parbeszed)))
}

#[test]
fn a_parbeszed_jelenetei_a_picasapy_szerint() -> Result<(), String> {
    for mezok in sorok(PICASAPY_PARBESZED)? {
        let [nev, lista, lepesek, vart @ ..] = mezok.as_slice() else {
            return Err(format!("hibás jelenetsor: {mezok:?}"));
        };
        assert_eq!(jatssz(lista, lepesek)?, vart.join("|"), "{nev}");
    }
    Ok(())
}

#[test]
fn a_cim_es_a_modok_felirata_a_qml_szerint() -> Result<(), String> {
    let kepek = mert_kepek()?;
    for mezok in sorok(PICASAPY_FELIRATOK)? {
        let [kulcs, darab, vart] = mezok.as_slice() else {
            return Err(format!("hibás feliratsor: {mezok:?}"));
        };
        let kapott = if let Ok(darab) = darab.parse::<usize>() {
            // a hibás idejű kép nem lehet az első: a mért kijelölések az a.jpg-vel kezdődnek
            IdoParbeszed::nyit(kepek.iter().take(darab).cloned().collect())
                .map_err(|hiba| hiba.to_string())?
                .cim()
        } else {
            mod_nevbol(kulcs)?.felirat().to_owned()
        };
        assert_eq!(kapott, *vart, "{kulcs}");
    }
    Ok(())
}
