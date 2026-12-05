//! A PicasaPy-ból mért mentés-készlet táblák (#310) és a visszajátszásuk közös segédei.
//!
//! - A `<picasapy-meres>` jelölősorok közét a `tests/mentes_keszlet_meres.py` írja; kézzel nem
//!   szerkesztendő.
//! - A mezők nem nyomtatható, határoló és széleken álló szóköz jelei `{uXXXX}` alakúak.
//! - `@K` a mérés Képek mappája, `@T` az ideiglenes gyökere.

// <picasapy-meres>
const PICASAPY_SZOVEGEK: &str = r###"alapnev|My Backup Set|Saját mentési készlet
cel_felirat|Save to:|Mentés ide:
cel_gomb|Choose...|Kiválasztás...
fajlok_felirat|Files:|Fájlok:
hiba_modositas|The backup set could not be changed.|A mentés-készletet nem sikerült módosítani.
hiba_nev_foglalt|A backup set with this name already exists.|Ilyen nevű mentés-készlet már van.
hiba_nincs_cel|Choose where to save the backup.|Válaszd ki, hova mentsünk.
hiba_nincs_nev|Give the backup set a name.|Adj nevet a mentés-készletnek.
nev_felirat|Name:|Név:
sav_cim_kivalasztva|Create a Set or use an existing one|Készlet létrehozása vagy egy meglévő használata
sav_cim_ures|Create a Backup CD|Biztonsági másolat létrehozása CD-re/DVD-re
sav_egyiket_sem|Select None|Az összes kijelölés megszüntetése
sav_keszlet|Backup Set|Mentési készlet
sav_kimenet_cd|To CD image (ISO)|CD-lemezképbe (ISO)
sav_kimenet_dvd|To DVD image (ISO)|DVD-lemezképbe (ISO)
sav_megse|Cancel|Mégse
sav_megszakitas|Stop|Megszakítás
sav_mehet_kivalasztva|Backup|Biztonsági mentés
sav_mehet_ures|Burn|Írás
sav_mindet|Select All|Az összes kijelölése
sav_szerkesztes|Edit Set...|Készlet szerkesztése
sav_torles|Delete Set|Készlet törlése
sav_uj|New Set...|Új készlet…
sav_visszaallitas|Restore...|Visszaállítás...
szuro_fenykepezogep|Only JPEGs with camera data|Csak JPEG-ek fényképezőgép-adatokkal
szuro_kepek|All pictures (no movies)|Minden kép (videók nélkül)
szuro_minden|All file types|Minden fájltípus
tipus_cddvd|CD or DVD backup|Mentés CD-re vagy DVD-re
tipus_felirat|Backup type:|Mentés típusa:
tipus_lemez|Disk-to-disk backup (for external and network drives)|Lemezről lemezre mentés (külső és hálózati meghajtókhoz)
torles_cim|Delete Set|Készlet törlése
torles_igen|Yes|Igen
torles_jelolo|Do not ask again|Ne kérdezze meg újra
torles_megse|Cancel|Mégse
torles_nem|No|Nem
torles_uzenet|Are you sure you want to delete the backup set {u0022}%1{u0022}?|Biztosan törli a(z) {u0022}%1{u0022} mentési készletet?
urlap_cim_szerkesztes|Edit Backup Set|Mentési készlet szerkesztése
urlap_cim_uj|New Backup Set|Új mentési készlet
urlap_gomb_szerkesztes|Change|Módosítás
urlap_gomb_uj|Create|Létrehozás
urlap_megse|Cancel|Mégse
valaszto_cel|Choose the backup location|Válaszd ki a mentés helyét
valaszto_forras|Choose backup folder|Válassza ki a mentési mappát
valaszto_lemezkep|Choose the first disc image|Válassza ki az első lemezképet
valaszto_szuro_iso|ISO disc images (*.iso)|ISO-lemezképek (*.iso)
valaszto_szuro_minden|All files (*)|Minden fájl (*)
valaszto_vissza|Choose restore folder|Válassza ki a visszaállítási mappát
vissza_cel_felirat|Restore to:|Visszaállítás ide:
vissza_cel_gomb|Choose...|Kiválasztás...
vissza_cim|Restore Backup|Mentés visszaállítása
vissza_forras_felirat|Choose a backup folder or the first disc image:|Válasszon mentési mappát vagy az első lemezképet:
vissza_gomb|Restore|Visszaállítás
vissza_hianyzik|Select both a backup source and a restore folder.|Válassza ki a mentés forrását és a visszaállítási mappát.
vissza_hiba|The backup could not be restored: %1|A mentés nem állítható vissza: %1
vissza_lemezkep_gomb|Disc image...|Lemezkép...
vissza_mappa_gomb|Folder...|Mappa...
vissza_megse|Cancel|Mégse
vissza_siker|Restored %1 file(s){u003b} skipped %2 existing file(s).|Visszaállított fájlok: %1{u003b} már létező fájlok kihagyva: %2.
"###;
const PICASAPY_MAPPAK: &str = r###"@K|angol|@K/Picasa Backup/ISOs|My Backup Set
@K/|angol|@K/Picasa Backup/ISOs|My Backup Set
@T//Kepek|angol|@K/Picasa Backup/ISOs|My Backup Set
@T/./Kepek|angol|@K/Picasa Backup/ISOs|My Backup Set
/|angol|/Picasa Backup/ISOs|My Backup Set
@K|magyar|@K/Picasa biztonsági másolat/ISO-k|Saját mentési készlet
@K/|magyar|@K/Picasa biztonsági másolat/ISO-k|Saját mentési készlet
@T//Kepek|magyar|@K/Picasa biztonsági másolat/ISO-k|Saját mentési készlet
@T/./Kepek|magyar|@K/Picasa biztonsági másolat/ISO-k|Saját mentési készlet
/|magyar|/Picasa biztonsági másolat/ISO-k|Saját mentési készlet
"###;
const PICASAPY_MEGNYITAS: &str = r###"ures||-|My Backup Set|My Backup Set|1~My Backup Set~cddvd~@K/Picasa Backup/ISOs~minden
ures_regi_jegyzettel||Archive|My Backup Set|My Backup Set|1~My Backup Set~cddvd~@K/Picasa Backup/ISOs~minden
egy|Archive|-|Archive|Archive|1~Archive~lemez~/mnt/x~minden
tobb_jegyzet_nelkul|b;A;á;Z|-|A|A|2~A~lemez~/mnt/x~minden;4~Z~lemez~/mnt/x~minden;1~b~lemez~/mnt/x~minden;3~á~lemez~/mnt/x~minden
tobb_jegyzettel|b;A;á;Z|á|á|á|2~A~lemez~/mnt/x~minden;4~Z~lemez~/mnt/x~minden;1~b~lemez~/mnt/x~minden;3~á~lemez~/mnt/x~minden
eltunt_jegyzet|b;A|nincs ilyen|A|A|2~A~lemez~/mnt/x~minden;1~b~lemez~/mnt/x~minden
mas_betus_jegyzet|b;A|a|A|A|2~A~lemez~/mnt/x~minden;1~b~lemez~/mnt/x~minden
vegi_szokozos_jegyzet|b;A|b{u0020}|A|A|2~A~lemez~/mnt/x~minden;1~b~lemez~/mnt/x~minden
"###;
const PICASAPY_JELENETEK: &str = r###"uj_alap|
uj_nevvel|
uj_csak_szokoz|
uj_vagott_nev|
uj_vagott_utkozes|1~Képek~lemez~/mnt/mentes~minden
uj_foglalt_ascii|1~Archive~lemez~/mnt/mentes~minden
uj_ekezetes_betu|1~Árvíz~lemez~/mnt/mentes~minden
uj_lemez|
uj_lemez_szokoz_cel|
uj_lemez_vagatlan_cel|
uj_valtas|
uj_valtas_alaphely_cellel|
uj_cd_kepek|
uj_cd_exif|
uj_lemez_minden|
uj_lemez_kepek|
uj_lemez_exif|
szerk_cd|1~CD~cddvd~@K/Picasa Backup/ISOs~kepek;2~Z~lemez~/mnt/mentes~minden
szerk_lemez|1~Lemez~lemez~/mnt/l~fenykepezogep
szerk_sajat_nev|1~Mentés~lemez~/mnt/mentes~minden;2~Más~lemez~/mnt/mentes~minden
szerk_sajat_betucsere|1~abc~lemez~/mnt/mentes~minden
szerk_masik_neve|1~a~lemez~/mnt/mentes~minden;2~b~lemez~/mnt/mentes~minden
szerk_ures_nev|1~a~lemez~/mnt/mentes~minden
szerk_csak_szokoz|1~a~lemez~/mnt/mentes~minden
szerk_vegi_szokoz|1~a~lemez~/mnt/mentes~minden;2~b~lemez~/mnt/mentes~minden
szerk_regi_cd_cel|1~R~cddvd~/regi/hely~minden
szerk_lemez_szokoz_cel|1~c~lemez~/mnt/mentes~minden
szerk_lemez_iso_cel|1~d~lemez~@K/Picasa Backup/ISOs~minden
"###;
const PICASAPY_LEPESEK: &str = r###"uj_alap|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_alap|ment|tiltott|
uj_nevvel|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_nevvel|nev=Nyaralás|New Backup Set|Create|Nyaralás|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_nevvel|ment|ok|1~Nyaralás~cddvd~@K/Picasa Backup/ISOs~minden
uj_csak_szokoz|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_csak_szokoz|nev={u0020} {u0020}|New Backup Set|Create|{u0020} {u0020}|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_csak_szokoz|ment|hiba:nincs_nev|
uj_vagott_nev|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_vagott_nev|nev={u0020} Képek {u0020}|New Backup Set|Create|{u0020} Képek {u0020}|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_vagott_nev|ment|ok|1~Képek~cddvd~@K/Picasa Backup/ISOs~minden
uj_vagott_utkozes|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_vagott_utkozes|nev=Képek{u0020}|New Backup Set|Create|Képek{u0020}|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_vagott_utkozes|ment|hiba:nev_foglalt|1~Képek~lemez~/mnt/mentes~minden
uj_foglalt_ascii|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_foglalt_ascii|nev=ARCHIVE|New Backup Set|Create|ARCHIVE|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_foglalt_ascii|ment|tiltott|1~Archive~lemez~/mnt/mentes~minden
uj_foglalt_ascii|nev=Archive2|New Backup Set|Create|Archive2|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_ekezetes_betu|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_ekezetes_betu|nev=árvíz|New Backup Set|Create|árvíz|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_ekezetes_betu|ment|ok|1~Árvíz~lemez~/mnt/mentes~minden;2~árvíz~cddvd~@K/Picasa Backup/ISOs~minden
uj_lemez|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_lemez|nev=L|New Backup Set|Create|L|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_lemez|tipus=lemez|New Backup Set|Create|L|lemez|1|1||1|1|0|0
uj_lemez|ment|tiltott|
uj_lemez|cel=/mnt/kulso|New Backup Set|Create|L|lemez|1|1|/mnt/kulso|1|1|0|1
uj_lemez|ment|ok|1~L~lemez~/mnt/kulso~minden
uj_lemez_szokoz_cel|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_lemez_szokoz_cel|nev=L|New Backup Set|Create|L|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_lemez_szokoz_cel|tipus=lemez|New Backup Set|Create|L|lemez|1|1||1|1|0|0
uj_lemez_szokoz_cel|cel={u0020} {u0020}|New Backup Set|Create|L|lemez|1|1|{u0020} {u0020}|1|1|0|0
uj_lemez_szokoz_cel|ment|tiltott|
uj_lemez_vagatlan_cel|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_lemez_vagatlan_cel|nev=L|New Backup Set|Create|L|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_lemez_vagatlan_cel|tipus=lemez|New Backup Set|Create|L|lemez|1|1||1|1|0|0
uj_lemez_vagatlan_cel|cel={u0020}/mnt/x{u0020}|New Backup Set|Create|L|lemez|1|1|{u0020}/mnt/x{u0020}|1|1|0|1
uj_lemez_vagatlan_cel|ment|ok|1~L~lemez~{u0020}/mnt/x{u0020}~minden
uj_valtas|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_valtas|nev=V|New Backup Set|Create|V|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_valtas|tipus=lemez|New Backup Set|Create|V|lemez|1|1||1|1|0|0
uj_valtas|cel=/mnt/x|New Backup Set|Create|V|lemez|1|1|/mnt/x|1|1|0|1
uj_valtas|tipus=cddvd|New Backup Set|Create|V|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_valtas|tipus=lemez|New Backup Set|Create|V|lemez|1|1|/mnt/x|1|1|0|1
uj_valtas|tipus=cddvd|New Backup Set|Create|V|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_valtas|ment|ok|1~V~cddvd~@K/Picasa Backup/ISOs~minden
uj_valtas_alaphely_cellel|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_valtas_alaphely_cellel|nev=W|New Backup Set|Create|W|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_valtas_alaphely_cellel|tipus=lemez|New Backup Set|Create|W|lemez|1|1||1|1|0|0
uj_valtas_alaphely_cellel|cel=@K/Picasa Backup/ISOs|New Backup Set|Create|W|lemez|1|1|@K/Picasa Backup/ISOs|1|1|0|1
uj_valtas_alaphely_cellel|tipus=lemez|New Backup Set|Create|W|lemez|1|1|@K/Picasa Backup/ISOs|1|1|0|1
uj_valtas_alaphely_cellel|tipus=cddvd|New Backup Set|Create|W|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_valtas_alaphely_cellel|tipus=lemez|New Backup Set|Create|W|lemez|1|1||1|1|0|0
uj_valtas_alaphely_cellel|ment|tiltott|
uj_cd_kepek|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_cd_kepek|nev=K|New Backup Set|Create|K|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_cd_kepek|szuro=1|New Backup Set|Create|K|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|1|1
uj_cd_kepek|ment|ok|1~K~cddvd~@K/Picasa Backup/ISOs~kepek
uj_cd_exif|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_cd_exif|nev=E|New Backup Set|Create|E|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_cd_exif|szuro=2|New Backup Set|Create|E|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|2|1
uj_cd_exif|ment|ok|1~E~cddvd~@K/Picasa Backup/ISOs~fenykepezogep
uj_lemez_minden|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_lemez_minden|nev=M|New Backup Set|Create|M|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_lemez_minden|tipus=lemez|New Backup Set|Create|M|lemez|1|1||1|1|0|0
uj_lemez_minden|cel=/mnt/m|New Backup Set|Create|M|lemez|1|1|/mnt/m|1|1|0|1
uj_lemez_minden|szuro=0|New Backup Set|Create|M|lemez|1|1|/mnt/m|1|1|0|1
uj_lemez_minden|ment|ok|1~M~lemez~/mnt/m~minden
uj_lemez_kepek|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_lemez_kepek|nev=N|New Backup Set|Create|N|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_lemez_kepek|tipus=lemez|New Backup Set|Create|N|lemez|1|1||1|1|0|0
uj_lemez_kepek|cel=/mnt/n|New Backup Set|Create|N|lemez|1|1|/mnt/n|1|1|0|1
uj_lemez_kepek|szuro=1|New Backup Set|Create|N|lemez|1|1|/mnt/n|1|1|1|1
uj_lemez_kepek|ment|ok|1~N~lemez~/mnt/n~kepek
uj_lemez_exif|uj|New Backup Set|Create||cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|0
uj_lemez_exif|nev=O|New Backup Set|Create|O|cddvd|1|1|@K/Picasa Backup/ISOs|0|0|0|1
uj_lemez_exif|tipus=lemez|New Backup Set|Create|O|lemez|1|1||1|1|0|0
uj_lemez_exif|cel=/mnt/o|New Backup Set|Create|O|lemez|1|1|/mnt/o|1|1|0|1
uj_lemez_exif|szuro=2|New Backup Set|Create|O|lemez|1|1|/mnt/o|1|1|2|1
uj_lemez_exif|ment|ok|1~O~lemez~/mnt/o~fenykepezogep
szerk_cd|szerkeszt=CD|Edit Backup Set|Change|CD|cddvd|0|0|@K/Picasa Backup/ISOs|0|0|1|1
szerk_cd|tipus=lemez|Edit Backup Set|Change|CD|cddvd|0|0|@K/Picasa Backup/ISOs|0|0|1|1
szerk_cd|nev=CD uj|Edit Backup Set|Change|CD uj|cddvd|0|0|@K/Picasa Backup/ISOs|0|0|1|1
szerk_cd|ment|ok|1~CD uj~cddvd~@K/Picasa Backup/ISOs~kepek;2~Z~lemez~/mnt/mentes~minden
szerk_lemez|szerkeszt=Lemez|Edit Backup Set|Change|Lemez|lemez|0|0|/mnt/l|1|1|2|1
szerk_lemez|tipus=cddvd|Edit Backup Set|Change|Lemez|lemez|0|0|/mnt/l|1|1|2|1
szerk_lemez|cel=|Edit Backup Set|Change|Lemez|lemez|0|0||1|1|2|0
szerk_lemez|ment|tiltott|1~Lemez~lemez~/mnt/l~fenykepezogep
szerk_lemez|cel=/mnt/m|Edit Backup Set|Change|Lemez|lemez|0|0|/mnt/m|1|1|2|1
szerk_lemez|szuro=0|Edit Backup Set|Change|Lemez|lemez|0|0|/mnt/m|1|1|0|1
szerk_lemez|ment|ok|1~Lemez~lemez~/mnt/m~minden
szerk_sajat_nev|szerkeszt=Mentés|Edit Backup Set|Change|Mentés|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_sajat_nev|ment|ok|1~Mentés~lemez~/mnt/mentes~minden;2~Más~lemez~/mnt/mentes~minden
szerk_sajat_betucsere|szerkeszt=abc|Edit Backup Set|Change|abc|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_sajat_betucsere|nev=ABC|Edit Backup Set|Change|ABC|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_sajat_betucsere|ment|ok|1~ABC~lemez~/mnt/mentes~minden
szerk_masik_neve|szerkeszt=b|Edit Backup Set|Change|b|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_masik_neve|nev=A|Edit Backup Set|Change|A|lemez|0|0|/mnt/mentes|1|1|0|0
szerk_masik_neve|ment|tiltott|1~a~lemez~/mnt/mentes~minden;2~b~lemez~/mnt/mentes~minden
szerk_masik_neve|nev=a|Edit Backup Set|Change|a|lemez|0|0|/mnt/mentes|1|1|0|0
szerk_masik_neve|ment|tiltott|1~a~lemez~/mnt/mentes~minden;2~b~lemez~/mnt/mentes~minden
szerk_masik_neve|nev=c|Edit Backup Set|Change|c|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_masik_neve|ment|ok|1~a~lemez~/mnt/mentes~minden;2~c~lemez~/mnt/mentes~minden
szerk_ures_nev|szerkeszt=a|Edit Backup Set|Change|a|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_ures_nev|nev=|Edit Backup Set|Change||lemez|0|0|/mnt/mentes|1|1|0|0
szerk_ures_nev|ment|tiltott|1~a~lemez~/mnt/mentes~minden
szerk_csak_szokoz|szerkeszt=a|Edit Backup Set|Change|a|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_csak_szokoz|nev={u0020}{u0020}|Edit Backup Set|Change|{u0020}{u0020}|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_csak_szokoz|ment|ok|1~{u0020}{u0020}~lemez~/mnt/mentes~minden
szerk_vegi_szokoz|szerkeszt=b|Edit Backup Set|Change|b|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_vegi_szokoz|nev=a{u0020}|Edit Backup Set|Change|a{u0020}|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_vegi_szokoz|ment|ok|1~a~lemez~/mnt/mentes~minden;2~a{u0020}~lemez~/mnt/mentes~minden
szerk_regi_cd_cel|szerkeszt=R|Edit Backup Set|Change|R|cddvd|0|0|@K/Picasa Backup/ISOs|0|0|0|1
szerk_regi_cd_cel|ment|ok|1~R~cddvd~@K/Picasa Backup/ISOs~minden
szerk_lemez_szokoz_cel|szerkeszt=c|Edit Backup Set|Change|c|lemez|0|0|/mnt/mentes|1|1|0|1
szerk_lemez_szokoz_cel|cel={u0020}{u0020}|Edit Backup Set|Change|c|lemez|0|0|{u0020}{u0020}|1|1|0|0
szerk_lemez_szokoz_cel|ment|tiltott|1~c~lemez~/mnt/mentes~minden
szerk_lemez_iso_cel|szerkeszt=d|Edit Backup Set|Change|d|lemez|0|0|@K/Picasa Backup/ISOs|1|1|0|1
szerk_lemez_iso_cel|tipus=lemez|Edit Backup Set|Change|d|lemez|0|0|@K/Picasa Backup/ISOs|1|1|0|1
szerk_lemez_iso_cel|ment|ok|1~d~lemez~@K/Picasa Backup/ISOs~minden
"###;
const PICASAPY_FOGLALT_KESZLETEK: &str = r###"1|Archive
2|Árvíz
3|Mentés 1
4|x{u0020}
"###;
const PICASAPY_FOGLALT: &str = r###"-1|Archive|1
-1|archive|1
-1|ARCHIVE|1
-1|Archive{u0020}|0
-1|{u0020}Archive|0
-1|Árvíz|1
-1|árvíz|0
-1|ÁRVÍZ|0
-1|ÁrvíZ|1
-1|mentés 1|1
-1|MENTÉS 1|0
-1|MENTéS 1|1
-1|x|0
-1|X{u0020}|1
-1||0
-1|{u0020}|0
-1|uj|0
1|Archive|0
1|archive|0
1|ARCHIVE|0
1|Archive{u0020}|0
1|{u0020}Archive|0
1|Árvíz|1
1|árvíz|0
1|ÁRVÍZ|0
1|ÁrvíZ|1
1|mentés 1|1
1|MENTÉS 1|0
1|MENTéS 1|1
1|x|0
1|X{u0020}|1
1||0
1|{u0020}|0
1|uj|0
"###;
const PICASAPY_LEVAGOTT_JELEK: &str = r###"qml|0009;000a;000b;000c;000d;0020;0085;00a0;1680;2000;2001;2002;2003;2004;2005;2006;2007;2008;2009;200a;2028;2029;202f;205f;3000;feff
python|0009;000a;000b;000c;000d;001c;001d;001e;001f;0020;0085;00a0;1680;2000;2001;2002;2003;2004;2005;2006;2007;2008;2009;200a;2028;2029;202f;205f;3000
"###;
const PICASAPY_FEHER: &str = r###"0020|tiltott|hiba:nincs_nev|ok:{u0020}|ures
0009|tiltott|hiba:nincs_nev|ok:{u0009}|ures
000a|tiltott|hiba:nincs_nev|ok:{u000a}|ures
000b|tiltott|hiba:nincs_nev|ok:{u000b}|ures
000c|tiltott|hiba:nincs_nev|ok:{u000c}|ures
000d|tiltott|hiba:nincs_nev|ok:{u000d}|ures
001c|hiba:nincs_cel|hiba:nincs_nev|ok:{u001c}|indul
001d|hiba:nincs_cel|hiba:nincs_nev|ok:{u001d}|indul
001e|hiba:nincs_cel|hiba:nincs_nev|ok:{u001e}|indul
001f|hiba:nincs_cel|hiba:nincs_nev|ok:{u001f}|indul
0085|tiltott|hiba:nincs_nev|ok:{u0085}|ures
00a0|tiltott|hiba:nincs_nev|ok:{u00a0}|ures
180e|ok:{u180e}|ok:{u180e}|ok:{u180e}|indul
2003|tiltott|hiba:nincs_nev|ok:{u2003}|ures
200b|ok:{u200b}|ok:{u200b}|ok:{u200b}|indul
2028|tiltott|hiba:nincs_nev|ok:{u2028}|ures
2029|tiltott|hiba:nincs_nev|ok:{u2029}|ures
3000|tiltott|hiba:nincs_nev|ok:{u3000}|ures
"###;
const PICASAPY_SAV: &str = r###"ures||-1|0|0|0|0|Create a Backup CD|Burn|0|0|0|0|0|0|1|0|0|0|-
egy_nincs_valasztva|cddvd|-1|0|0|0|0|Create a Backup CD|Burn|0|0|0|0|1|0|1|0|0|0|-
egy_cd|cddvd|0|0|0|0|0|Create a Set or use an existing one|Backup|0|1|0|1|1|1|1|0|0|0|-
egy_cd_mentetlen|cddvd|0|2|0|0|0|Create a Set or use an existing one|Backup|0|1|0|1|1|1|1|0|1|0|-
egy_cd_pipalt|cddvd|0|2|1|0|0|Create a Set or use an existing one|Backup|1|1|0|1|1|1|1|0|1|1|cd
egy_cd_dvd|cddvd|0|2|2|0|1|Create a Set or use an existing one|Backup|1|1|0|1|1|1|1|0|1|1|dvd
egy_cd_fut|cddvd|0|2|1|1|0|Create a Set or use an existing one|Backup|0|1|0|1|1|0|0|1|1|1|-
ketto_lemez|lemez;cddvd|0|1|1|0|0|Create a Set or use an existing one|Backup|1|1|1|1|1|0|1|0|1|1|mappa
ketto_cd|lemez;cddvd|1|1|1|0|0|Create a Set or use an existing one|Backup|1|1|1|1|1|1|1|0|1|1|cd
ketto_nincs_valasztva|lemez;cddvd|-1|0|0|0|0|Create a Backup CD|Burn|0|0|1|0|1|0|1|0|0|0|-
ketto_lemez_fut|lemez;lemez|1|1|1|1|0|Create a Set or use an existing one|Backup|0|1|1|1|1|0|0|1|1|1|-
harom_lemez_pipa_nelkul|lemez;lemez;lemez|2|3|0|0|0|Create a Set or use an existing one|Backup|0|1|1|1|1|0|1|0|1|0|-
"###;
const PICASAPY_TORLES: &str = r###"egyetlen|a|a|nem_elerheto
igen|a;b|b|Delete Set|Are you sure you want to delete the backup set {u0022}b{u0022}?|Yes;No;Cancel|1~Do not ask again~0|igen|a|-
nem|a;b|b|Delete Set|Are you sure you want to delete the backup set {u0022}b{u0022}?|Yes;No;Cancel|1~Do not ask again~0|nem|a;b|-
megse|a;b|a|Delete Set|Are you sure you want to delete the backup set {u0022}a{u0022}?|Yes;No;Cancel|1~Do not ask again~0|megse|a;b|-
idezojeles_nev|A {u0022}B{u0022} C;z|A {u0022}B{u0022} C|Delete Set|Are you sure you want to delete the backup set {u0022}A {u0022}B{u0022} C{u0022}?|Yes;No;Cancel|1~Do not ask again~0|nem|A {u0022}B{u0022} C;z|-
helyorzos_nev|%1;z|%1|Delete Set|Are you sure you want to delete the backup set {u0022}%1{u0022}?|Yes;No;Cancel|1~Do not ask again~0|nem|%1;z|-
szazalekos_nev|100%s %2;z|100%s %2|Delete Set|Are you sure you want to delete the backup set {u0022}100%s %2{u0022}?|Yes;No;Cancel|1~Do not ask again~0|megse|100%s %2;z|-
ekezetes_nev|Őszi képek;z|Őszi képek|Delete Set|Are you sure you want to delete the backup set {u0022}Őszi képek{u0022}?|Yes;No;Cancel|1~Do not ask again~0|igen|z|-
ne_kerdezze_nem|a;b;c|a|Delete Set|Are you sure you want to delete the backup set {u0022}a{u0022}?|Yes;No;Cancel|1~Do not ask again~0|jelolt_nem|a;b;c|1
ne_kerdezze_nem|a;b;c|a|Delete Set|Are you sure you want to delete the backup set {u0022}a{u0022}?|Yes;No;Cancel|1~Do not ask again~0|nem|a;b;c|-
ne_kerdezze_igen|a;b;c|a|Delete Set|Are you sure you want to delete the backup set {u0022}a{u0022}?|Yes;No;Cancel|1~Do not ask again~0|jelolt_igen|b;c|1
"###;
const PICASAPY_VISSZAALLITAS: &str = r###"nyitas|nyit||||-|0|1|0|1|1|
ures|nyit||||-|0|1|0|1|1|
ures|indit|||Select both a backup source and a restore folder.|-|0|1|0|1|1|
csak_forras|nyit||||-|0|1|0|1|1|
csak_forras|forras=/mentes|/mentes|||-|0|1|0|1|1|
csak_forras|indit|/mentes||Select both a backup source and a restore folder.|-|0|1|0|1|1|
csak_cel|nyit||||-|0|1|0|1|1|
csak_cel|cel=/vissza||/vissza||-|0|1|0|1|1|
csak_cel|indit||/vissza|Select both a backup source and a restore folder.|-|0|1|0|1|1|
szokozos|nyit||||-|0|1|0|1|1|
szokozos|forras={u0020} {u0020}|{u0020} {u0020}|||-|0|1|0|1|1|
szokozos|cel=/vissza|{u0020} {u0020}|/vissza||-|0|1|0|1|1|
szokozos|indit|{u0020} {u0020}|/vissza|Select both a backup source and a restore folder.|-|0|1|0|1|1|
vagatlan|nyit||||-|0|1|0|1|1|
vagatlan|forras={u0020}/mentes{u0020}|{u0020}/mentes{u0020}|||-|0|1|0|1|1|
vagatlan|cel={u0020}/vissza{u0020}|{u0020}/mentes{u0020}|{u0020}/vissza{u0020}||-|0|1|0|1|1|
vagatlan|indit|{u0020}/mentes{u0020}|{u0020}/vissza{u0020}||{u0020}/mentes{u0020}~{u0020}/vissza{u0020}|1|1|1|0|0|
hiba_utan_jo|nyit||||-|0|1|0|1|1|
hiba_utan_jo|indit|||Select both a backup source and a restore folder.|-|0|1|0|1|1|
hiba_utan_jo|forras=/mentes|/mentes||Select both a backup source and a restore folder.|-|0|1|0|1|1|
hiba_utan_jo|cel=/vissza|/mentes|/vissza|Select both a backup source and a restore folder.|-|0|1|0|1|1|
hiba_utan_jo|indit|/mentes|/vissza||/mentes~/vissza|1|1|1|0|0|
futas_kozben_megse|nyit||||-|0|1|0|1|1|
futas_kozben_megse|forras=/m|/m|||-|0|1|0|1|1|
futas_kozben_megse|cel=/v|/m|/v||-|0|1|0|1|1|
futas_kozben_megse|indit|/m|/v||/m~/v|1|1|1|0|0|
futas_kozben_megse|megse|/m|/v||/m~/v|1|1|1|0|0|
siker|nyit||||-|0|1|0|1|1|
siker|forras=/m|/m|||-|0|1|0|1|1|
siker|cel=/v|/m|/v||-|0|1|0|1|1|
siker|indit|/m|/v||/m~/v|1|1|1|0|0|
siker|siker=3,2|zarva|Restored 3 file(s){u003b} skipped 2 existing file(s).
siker_nulla|nyit||||-|0|1|0|1|1|
siker_nulla|forras=/m|/m|||-|0|1|0|1|1|
siker_nulla|cel=/v|/m|/v||-|0|1|0|1|1|
siker_nulla|indit|/m|/v||/m~/v|1|1|1|0|0|
siker_nulla|siker=0,0|zarva|Restored 0 file(s){u003b} skipped 0 existing file(s).
vezerlo_hiba|nyit||||-|0|1|0|1|1|
vezerlo_hiba|forras=/m|/m|||-|0|1|0|1|1|
vezerlo_hiba|cel=/v|/m|/v||-|0|1|0|1|1|
vezerlo_hiba|indit|/m|/v||/m~/v|1|1|1|0|0|
vezerlo_hiba|hiba=valami|/m|/v|valami|/m~/v|1|1|0|1|1|
vezerlo_hiba|ujranyit||||/m~/v|1|1|0|1|1|
megse|nyit||||-|0|1|0|1|1|
megse|forras=/m|/m|||-|0|1|0|1|1|
megse|megse|zarva|
"###;
const PICASAPY_FUTAS: &str = r###"elso|siker|5~0|Restored 5 file(s){u003b} skipped 0 existing file(s).
masodik|siker|0~5|Restored 0 file(s){u003b} skipped 5 existing file(s).
nincs|hiba|Válasszon mentési mappát vagy ISO-lemezképet.|The backup could not be restored: Válasszon mentési mappát vagy ISO-lemezképet.
"###;
// </picasapy-meres>

use super::{Keszlet, Mentestipus, Nyelv, TartalomMod};

#[path = "mentes_keszlet_meres_urlap_tesztek.rs"]
mod urlap;

#[path = "mentes_keszlet_meres_sav_tesztek.rs"]
mod sav;

const KEPEK: &str = "/t/Kepek";

/// A `{uXXXX}` jelek visszaalakítása, a mérési helyőrzők behelyettesítésével.
fn dekodol(mezo: &str) -> Result<String, String> {
    let mut reszek = mezo.split("{u");
    let mut ki = reszek.next().unwrap_or_default().to_owned();
    for resz in reszek {
        let (kod, maradek) = resz.split_once('}').ok_or("lezáratlan jel")?;
        let kod = u32::from_str_radix(kod, 16).map_err(|hiba| hiba.to_string())?;
        ki.push(char::from_u32(kod).ok_or("érvénytelen jel")?);
        ki.push_str(maradek);
    }
    Ok(ki.replace("@K", KEPEK).replace("@T", "/t"))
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

/// A `;` mentén bontott lista; üres mezőre üres lista.
fn lista(mezo: &str) -> Vec<&str> {
    mezo.split(';').filter(|elem| !elem.is_empty()).collect()
}

fn jel(ertek: bool) -> String {
    if ertek { "1" } else { "0" }.to_owned()
}

fn tipus(kulcs: &str) -> Result<Mentestipus, String> {
    Mentestipus::kulcsbol(kulcs).ok_or_else(|| format!("ismeretlen típus: {kulcs}"))
}

fn tartalom(kulcs: &str) -> Result<TartalomMod, String> {
    TartalomMod::szuro_kulcsbol(kulcs).ok_or_else(|| format!("ismeretlen szűrő: {kulcs}"))
}

fn nyelv(nev: &str) -> Result<Nyelv, String> {
    match nev {
        "angol" => Ok(Nyelv::Angol),
        "magyar" => Ok(Nyelv::Magyar),
        _ => Err(format!("ismeretlen nyelv: {nev}")),
    }
}

/// Egy `azonosító~név~típus~cél~szűrő` mező készletté.
fn keszlet(mezo: &str) -> Result<Keszlet, String> {
    let reszek: Vec<&str> = mezo.split('~').collect();
    let [azonosito, nev, fajta, cel, szuro] = reszek.as_slice() else {
        return Err(format!("hibás készletmező: {mezo}"));
    };
    Ok(Keszlet {
        azonosito: azonosito
            .parse()
            .map_err(|_| format!("hibás szám: {mezo}"))?,
        nev: dekodol(nev)?,
        cel: dekodol(cel)?,
        tartalom: tartalom(szuro)?,
        tipus: tipus(fajta)?,
    })
}

fn keszletek(mezo: &str) -> Result<Vec<Keszlet>, String> {
    lista(mezo).into_iter().map(keszlet).collect()
}

/// A puszta nevekből képzett készletek, a mérő alapértékeivel, a létrehozás sorrendjében.
fn nevekbol(nevek: &[String]) -> Vec<Keszlet> {
    nevek
        .iter()
        .zip(1..)
        .map(|(nev, azonosito)| Keszlet {
            azonosito,
            nev: nev.clone(),
            cel: "/mnt/x".to_owned(),
            tartalom: TartalomMod::MindenFajl,
            tipus: Mentestipus::Lemez,
        })
        .collect()
}

/// A PicasaPy listájának sorrendje: név szerint, bájtonként.
fn nev_szerint(mut keszletek: Vec<Keszlet>) -> Vec<Keszlet> {
    keszletek.sort_by(|a, b| a.nev.cmp(&b.nev));
    keszletek
}
