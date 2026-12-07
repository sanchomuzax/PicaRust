// GENERÁLT FÁJL: a `tests/mappakezelo_megerosites_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd. A mezők jelentése a
// `src/mappakezelo_megerosites_meres_tesztek.rs` fejkommentjében áll.

pub const PICASAPY_SZOVEGEK: &str = r###"gomb.igen|Yes|Igen
gomb.nem|No|Nem
gomb.kerdes_megse|Cancel|Mégse
gomb.ne_kerdezze|Do not ask again|Ne kérdezze meg újra
kerdes.watchWholeDrive|Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|Egy teljes meghajtó figyelése lelassíthatja a rendszert. Jobb lenne több almappát kiválasztani. Biztosan ezt kívánja tenni?
kerdes.removeWatchedFolder|If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|Ha egy figyelt mappát eltávolít, a lemezen oda mentett új fájlokat a PicasaPy nem veszi fel automatikusan. Biztosan ezt szeretné?
kerdes.removeFacesFromExcludedFolder|Are you sure you want to remove all faces and name tags from excluded folders?|Biztosan eltávolítja az összes arcot és névcímkét a kihagyott mappákból?
elutasitas.mar-figyelt|This folder is already being watched:⏎%1|Ezt a mappát már figyeli a program:⏎%1
gomb.elutasitas_ok|OK|OK
elutasitas.nem-mappa|This folder cannot be opened:⏎%1|Ez a mappa nem nyitható meg:⏎%1
elutasitas.ures-utvonal|The folder could not be added:⏎%1|A mappát nem sikerült hozzáadni:⏎%1
gomb.ok|OK|OK
gomb.megse|Cancel|Mégse
gomb.sugo|Help|Súgó
gomb.bezar|Close|Bezárás
sugo.cim|Folder Manager \{2014} Help|Mappakezelő \{2014} Súgó
sugo.szoveg|Scan Always keeps watching the folder: pictures you add to it later show up on their own.⏎⏎Scan Once takes the pictures that are in the folder now and then forgets about it.⏎⏎Remove from PicasaPy takes the folder out of your library. The pictures stay on your disk.⏎⏎Face detection is separate: you can watch a folder and still keep faces in it out of the library.|A „Keresés mindig" tovább figyeli a mappát: a később bele tett képek maguktól megjelennek.⏎⏎A „Keresés egyszer" a most a mappában lévő képeket veszi át, utána elfelejti a mappát.⏎⏎Az „Eltávolítás a PicasaPy-ból" kiveszi a mappát a könyvtárból. A képek a lemezen maradnak.⏎⏎Az arcfelismerés ettől független: egy mappa lehet figyelt úgy is, hogy az arcokat kihagyja a könyvtárból.
"###;

pub const PICASAPY_GOMBOK: &str = r###"folderManagerDriveWarning|YesButton|1|Yes
folderManagerDriveWarning|NoButton|1|No
folderManagerDriveWarning|CancelButton|1|Cancel
folderManagerDriveWarning|RememberCheck|1|Do not ask again
folderManagerRemoveWatchedConfirm|YesButton|1|Yes
folderManagerRemoveWatchedConfirm|NoButton|1|No
folderManagerRemoveWatchedConfirm|CancelButton|1|Cancel
folderManagerRemoveWatchedConfirm|RememberCheck|1|Do not ask again
faceDetectionConfirm|YesButton|1|Yes
faceDetectionConfirm|NoButton|1|No
faceDetectionConfirm|CancelButton|1|Cancel
faceDetectionConfirm|RememberCheck|1|Do not ask again
folderManagerRejectNotice|YesButton|1|OK
folderManagerRejectNotice|NoButton|1|
folderManagerRejectNotice|CancelButton|1|Cancel
folderManagerRejectNotice|RememberCheck|1|Do not ask again
folderManagerDialog|folderManagerOkButton|1|OK
folderManagerDialog|folderManagerCancelButton|1|Cancel
folderManagerDialog|folderManagerHelpButton|1|Help
folderManagerDialog|folderManagerHelpCloseButton|1|Close
"###;

pub const PICASAPY_MEGHAJTOK: &str = r###"|0|0|0
/|1|1|0
//|0|0|0
/home|0|0|0
/home/|0|0|0
C:|1|1|0
C:\|1|1|0
C:/|1|1|0
c:\|1|1|0
z:|1|1|0
Z:/|1|1|0
C:\\|0|0|0
C://|0|0|0
C:\Users|0|0|0
C:\Users\|0|0|0
C:Users|0|0|0
\|0|0|0
\\szerver\megosztas|0|0|0
CD:|0|0|0
1:|0|0|0
C|0|0|0
:|0|0|0
 C:|0|0|0
C: |0|0|0
ő:|0|0|0
/media/KARTYA|0|0|0
"###;

pub const PICASAPY_HELYZETEK: &str = r###"alap|/m335/figyelt|/m335/figyelt/titok|/m335/figyelt/ki=none,/m335/egyszer=once,/m335/mindig=always||
fuggo|/m335/figyelt|/m335/figyelt/titok||/m335/figyelt/al=none,/m335/figyelt/al/vissza=always,/m335/uj=once,/m335/uj/al=none|/m335/figyelt/titok=1,/m335/figyelt/titok/mely=0,/m335/uj=0
windows|C:\Kepek|C:\Kepek\Titok|||
alfigyelt|/m335/figyelt,/m335/figyelt/al|||/m335/figyelt=none|
alfigyelt_tarolt|/m335/figyelt/al||/m335/figyelt=none||
figyelt_tarolt|/m335/figyelt||/m335/figyelt=once||
tarolt_alatta|/m335/figyelt||/m335/figyelt/ki=none|/m335/figyelt=always|
arc_beagyazott|/m335/figyelt|/m335/figyelt/titok,/m335/figyelt/titok/mely|||/m335/figyelt/titok=1
gyoker|/|/|||
meghajtogyoker|C:\|C:\|||
"###;

pub const PICASAPY_OROKLES: &str = r###"alap|||once|0|0|0
alap|/m335||none|0|0|0
alap|/m335/figyelt||always|0|0|1
alap|/m335/figyelt/al||always|0|0|1
alap|/m335/figyelt/titok||always|1|0|1
alap|/m335/figyelt/titok/mely||always|1|1|0
alap|/m335/figyelt/titokzatos||always|0|0|1
alap|/m335/figyelt/ki|none|none|0|0|0
alap|/m335/figyelt/ki/al|none|none|0|0|0
alap|/m335/egyszer|once|once|0|0|1
alap|/m335/egyszer/al||none|0|0|0
alap|/m335/mindig|always|none|0|0|0
alap|/m335/nincs||none|0|0|0
alap|/m335/figyeltek||none|0|0|0
fuggo|/m335/figyelt||always|0|0|1
fuggo|/m335/figyelt/al||none|0|0|0
fuggo|/m335/figyelt/al/mas||none|0|0|0
fuggo|/m335/figyelt/al/vissza||always|0|0|1
fuggo|/m335/figyelt/al/vissza/mely||always|0|0|1
fuggo|/m335/figyelt/titok||always|0|0|1
fuggo|/m335/figyelt/titok/mely||always|1|0|1
fuggo|/m335/figyelt/titok/mely/alatt||always|1|1|0
fuggo|/m335/uj||once|1|0|1
fuggo|/m335/uj/al||none|1|1|0
fuggo|/m335/uj/mas||once|1|1|0
windows|C:\Kepek||always|0|0|1
windows|C:\Kepek\Titok||always|1|0|1
windows|C:\Kepek\Titok\a||always|1|1|0
windows|C:\Kepek\a||always|0|0|1
windows|C:\Mas||none|0|0|0
alfigyelt|/m335/figyelt||none|0|0|0
alfigyelt|/m335/figyelt/al||none|0|0|0
alfigyelt|/m335/figyelt/al/mely||none|0|0|0
alfigyelt|/m335/figyelt/mas||none|0|0|0
alfigyelt_tarolt|/m335/figyelt|none|none|0|0|0
alfigyelt_tarolt|/m335/figyelt/al|none|none|0|0|0
alfigyelt_tarolt|/m335/figyelt/al/mely|none|none|0|0|0
alfigyelt_tarolt|/m335/figyelt/mas|none|none|0|0|0
figyelt_tarolt|/m335/figyelt|once|once|0|0|1
figyelt_tarolt|/m335/figyelt/al||always|0|0|1
tarolt_alatta|/m335/figyelt||always|0|0|1
tarolt_alatta|/m335/figyelt/ki|none|always|0|0|1
tarolt_alatta|/m335/figyelt/ki/al|none|always|0|0|1
tarolt_alatta|/m335/figyelt/mas||always|0|0|1
arc_beagyazott|/m335/figyelt/titok||always|0|0|1
arc_beagyazott|/m335/figyelt/titok/mely||always|0|0|1
arc_beagyazott|/m335/figyelt/titok/mely/alatt||always|0|0|1
arc_beagyazott|/m335/figyelt/titok/mas||always|0|0|1
gyoker|/||always|1|0|1
gyoker|/m335||none|0|0|0
gyoker|/m335/a||none|0|0|0
meghajtogyoker|C:\||always|1|0|1
meghajtogyoker|C:\a||none|0|0|0
meghajtogyoker|C:\a\b||none|0|0|0
"###;

pub const PICASAPY_DONTESEK: &str = r###"figyel||0|0|0|elutasit:ures-utvonal:
figyel|   |0|0|0|elutasit:ures-utvonal:   
figyel|/m335/figyelt|1|0|1|elutasit:mar-figyelt:/m335/figyelt
figyel|/m335/figyelt/al|0|0|1|elfogad
figyel|/m335/uj|0|0|1|elfogad
figyel|/m335/rossz|0|0|0|elutasit:nem-mappa:/m335/rossz
figyel|/m335/eltunt|1|0|0|elutasit:mar-figyelt:/m335/eltunt
figyel|/halo/x|0|1|1|hatter
figyel|/halo/figyelt|1|1|1|elutasit:mar-figyelt:/halo/figyelt
figyel|/halo/rossz|0|1|0|hatter
figyel||1|0|0|elutasit:ures-utvonal:
egyszer||0|0|0|elutasit:ures-utvonal:
egyszer|   |0|0|0|elutasit:ures-utvonal:   
egyszer|/m335/figyelt|1|0|1|kihagy
egyszer|/m335/figyelt/al|0|0|1|elfogad
egyszer|/m335/uj|0|0|1|elfogad
egyszer|/m335/rossz|0|0|0|elutasit:nem-mappa:/m335/rossz
egyszer|/m335/eltunt|1|0|0|kihagy
egyszer|/halo/x|0|1|1|hatter
egyszer|/halo/figyelt|1|1|1|kihagy
egyszer|/halo/rossz|0|1|0|hatter
egyszer||1|0|0|elutasit:ures-utvonal:
"###;

pub const PICASAPY_HATTEREK: &str = r###"figyel||0|0|elutasit:nem-mappa:
figyel||0|1|elfogad
figyel|/halo/x|0|0|elutasit:nem-mappa:/halo/x
figyel|/halo/x|0|1|elfogad
figyel|/halo/figyelt|1|0|elutasit:nem-mappa:/halo/figyelt
figyel|/halo/figyelt|1|1|elutasit:mar-figyelt:/halo/figyelt
egyszer||0|0|elutasit:nem-mappa:
egyszer||0|1|elfogad
egyszer|/halo/x|0|0|elutasit:nem-mappa:/halo/x
egyszer|/halo/x|0|1|elfogad
egyszer|/halo/figyelt|1|0|elutasit:nem-mappa:/halo/figyelt
egyszer|/halo/figyelt|1|1|kihagy
"###;

pub const PICASAPY_KEZDETEK: &str = r###"meghajto_igen|/m335/figyelt,/m335/kizart|/m335/kizart|
meghajto_nem|/m335/figyelt,/m335/kizart|/m335/kizart|
meghajto_elvet|/m335/figyelt,/m335/kizart|/m335/kizart|
meghajto_figyelt_nem|/||
meghajto_ures|/m335/figyelt,/m335/kizart|/m335/kizart|
eltavolitas_igen|/m335/figyelt,/m335/kizart|/m335/kizart|
eltavolitas_nem|/m335/figyelt,/m335/kizart|/m335/kizart|
eltavolitas_nem_figyelt|/m335/figyelt,/m335/kizart|/m335/kizart|
eltavolitas_ujra|/m335/figyelt,/m335/kizart|/m335/kizart|
egyszeri|/m335/figyelt,/m335/kizart|/m335/kizart|
orokolt_mindig|/m335/figyelt,/m335/kizart|/m335/kizart|
sorrend|/m335/figyelt,/m335/kizart|/m335/kizart|
arc_igen|/m335/figyelt,/m335/kizart|/m335/kizart|
arc_nem|/m335/figyelt,/m335/kizart|/m335/kizart|
arc_oda_vissza|/m335/figyelt,/m335/kizart|/m335/kizart|
arc_visszaengedes|/m335/figyelt,/m335/kizart|/m335/kizart|
arc_tiltott|/m335/figyelt,/m335/kizart|/m335/kizart|
megse|/m335/figyelt,/m335/kizart|/m335/kizart|
cimsor|/m335/figyelt,/m335/kizart|/m335/kizart|
esc|/m335/figyelt,/m335/kizart|/m335/kizart|
sugo|/m335/figyelt,/m335/kizart|/m335/kizart|
nemitas_meghajto|/m335/figyelt,/m335/kizart|/m335/kizart|
nemitas_nem|/m335/figyelt,/m335/kizart|/m335/kizart|
nemitas_eltavolitas|/m335/figyelt,/m335/kizart|/m335/kizart|
nemitas_arc|/m335/figyelt,/m335/kizart|/m335/kizart|
elore_nemitott|/m335/figyelt,/m335/kizart|/m335/kizart|watchWholeDrive,removeWatchedFolder,removeFacesFromExcludedFolder
elutasitas|/m335/figyelt,/m335/kizart|/m335/kizart|
elutasitas_mentes|/m335/figyelt,/m335/kizart|/m335/kizart|
elutasitas_ketto|/m335/figyelt,/m335/kizart|/m335/kizart|
elutasitas_kerdes|/m335/figyelt,/m335/kizart|/m335/kizart|
halozat|/m335/figyelt,/m335/kizart|/m335/kizart|
eltavolitas_alfigyelt|/m335/figyelt,/m335/figyelt/al||
elutasito_gombok|/m335/figyelt,/m335/kizart|/m335/kizart|
"###;

pub const PICASAPY_JELENETEK: &str = r###"meghajto_igen|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_igen|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_igen|igen|1|0|-|-|/m335/figyelt,/m335/kizart,/|/=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_igen|ok|0|0|-|-|-|-|-|begin;figyel /;allapot / always;commit|figyelt=/m335/figyelt,/m335/kizart,/;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart,/|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_nem|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_nem|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_nem|nem|1|0|-|-|/m335/figyelt,/m335/kizart|/=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_nem|ok|0|0|-|-|-|-|-|begin;allapot / none;eltavolit /;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=/;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|valaszt always C:\|1|0|watchWholeDrive;C:\;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|elvet|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|valaszt always C:|1|0|watchWholeDrive;C:;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|esc|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|valaszt once C:\|1|0|-|-|/m335/figyelt,/m335/kizart|C:\=once||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|valaszt none C:\|1|0|-|-|/m335/figyelt,/m335/kizart|C:\=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|valaszt always D:/|1|0|watchWholeDrive;D:/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|C:\=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|nem|1|0|-|-|/m335/figyelt,/m335/kizart|C:\=none,D:/=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_elvet|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_figyelt_nem|nyit|1|0|-|-|/|||-|-||/|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_figyelt_nem|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/|||-|-||/|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_figyelt_nem|nem|1|0|-|-||/=none||-|-||/|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_figyelt_nem|ok|0|0|-|-|-|-|-|begin;eltavolit /;allapot / none;commit|figyelt=;sirko=/;kizarasfajl=-|||||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_ures|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_ures|valaszt always |1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_ures|valaszt none |1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
meghajto_ures|ok|0|0|-|-|-|-|-|begin;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_igen|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_igen|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_igen|igen|1|0|-|-|/m335/kizart|/m335/figyelt=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_igen|ok|0|0|-|-|-|-|-|begin;eltavolit /m335/figyelt;allapot /m335/figyelt none;commit|figyelt=/m335/kizart;sirko=/m335/figyelt;kizarasfajl=-||/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|nem|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|elvet|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|esc|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem|ok|0|0|-|-|-|-|-|begin;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem_figyelt|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem_figyelt|valaszt none /m335/figyelt/al|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/figyelt/al=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem_figyelt|valaszt none /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/figyelt/al=none,/m335/uj=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem_figyelt|valaszt always /m335/uj2|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/figyelt/al=none,/m335/uj=none,/m335/uj2=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem_figyelt|valaszt none /m335/uj2|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/figyelt/al=none,/m335/uj=none,/m335/uj2=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_nem_figyelt|ok|0|0|-|-|-|-|-|begin;allapot /m335/figyelt/al none;allapot /m335/uj none;allapot /m335/uj2 none;eltavolit /m335/figyelt/al;eltavolit /m335/uj;eltavolit /m335/uj2;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=/m335/figyelt/al,/m335/uj,/m335/uj2;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|igen|1|0|-|-|/m335/kizart|/m335/figyelt=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/kizart|/m335/figyelt=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|igen|1|0|-|-|/m335/kizart|/m335/figyelt=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|valaszt always /m335/figyelt|1|0|-|-|/m335/kizart,/m335/figyelt|/m335/figyelt=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_ujra|ok|0|0|-|-|-|-|-|begin;allapot /m335/figyelt always;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
egyszeri|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
egyszeri|valaszt once /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/uj=once||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
egyszeri|valaszt once /m335/figyelt|1|0|-|-|/m335/kizart|/m335/figyelt=once,/m335/uj=once||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
egyszeri|ok|0|0|-|-|-|-|-|begin;eltavolit /m335/figyelt;allapot /m335/uj once;allapot /m335/figyelt once;egyszer /m335/uj;egyszer /m335/figyelt;commit|figyelt=/m335/kizart;sirko=/m335/figyelt;kizarasfajl=-||/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
orokolt_mindig|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
orokolt_mindig|valaszt always /m335/figyelt/al|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/figyelt/al=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
orokolt_mindig|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/figyelt/al=always,/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
orokolt_mindig|valaszt always /m335/uj/al|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/figyelt/al=always,/m335/uj=always,/m335/uj/al=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
orokolt_mindig|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/figyelt/al=always,/m335/uj=always,/m335/uj/al=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
orokolt_mindig|ok|0|0|-|-|-|-|-|begin;figyel /m335/uj;allapot /m335/figyelt/al always;allapot /m335/uj always;allapot /m335/uj/al always;commit|figyelt=/m335/figyelt,/m335/kizart,/m335/uj;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart,/m335/uj|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|valaszt once /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/uj=once||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|valaszt always /m335/uj2|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=once,/m335/uj2=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|valaszt none /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=none,/m335/uj2=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|arc /m335/uj2|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=none,/m335/uj2=always|/m335/uj2=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=none,/m335/uj2=always|/m335/figyelt=0,/m335/uj2=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|arc /m335/uj2|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=none,/m335/uj2=always|/m335/figyelt=0,/m335/uj2=1|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|arc /m335/uj2|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=none,/m335/uj2=always|/m335/figyelt=0,/m335/uj2=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart,/m335/uj2|/m335/uj=none,/m335/uj2=always|/m335/figyelt=0,/m335/uj2=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sorrend|igen|0|0|-|-|-|-|-|begin;figyel /m335/uj2;allapot /m335/uj none;allapot /m335/uj2 always;eltavolit /m335/uj;arc /m335/uj2 0;arc /m335/figyelt 0;commit|figyelt=/m335/figyelt,/m335/kizart,/m335/uj2;sirko=/m335/uj;kizarasfajl=/m335/kizart,/m335/uj2,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj2|/m335/kizart,/m335/uj2,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_igen|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_igen|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_igen|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_igen|igen|0|0|-|-|-|-|-|begin;arc /m335/figyelt 0;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=/m335/kizart,/m335/figyelt||/m335/figyelt,/m335/kizart|/m335/kizart,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|nem|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|elvet|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|esc|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_nem|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_oda_vissza|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_oda_vissza|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_oda_vissza|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=1|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_oda_vissza|ok|0|0|-|-|-|-|-|begin;arc /m335/figyelt 1;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_visszaengedes|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_visszaengedes|arc /m335/kizart|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/kizart=1|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_visszaengedes|ok|0|0|-|-|-|-|-|begin;arc /m335/kizart 1;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=||/m335/figyelt,/m335/kizart|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|arc /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|valaszt once /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/uj=once||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|arc /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/uj=once|/m335/uj=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|arc /m335/kizart/al|1|0|-|-|/m335/figyelt,/m335/kizart|/m335/uj=once|/m335/uj=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|arc |1|0|-|-|/m335/figyelt,/m335/kizart|/m335/uj=once|/m335/uj=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart|/m335/uj=once|/m335/uj=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
arc_tiltott|igen|0|0|-|-|-|-|-|begin;allapot /m335/uj once;egyszer /m335/uj;arc /m335/uj 0;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=/m335/kizart,/m335/uj||/m335/figyelt,/m335/kizart|/m335/kizart,/m335/uj||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
megse|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
megse|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
megse|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always|/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
megse|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
megse|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
megse|ok|0|0|-|-|-|-|-|begin;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
cimsor|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
cimsor|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
cimsor|x|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
cimsor|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
cimsor|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
esc|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
esc|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
esc|esc|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
esc|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
esc|esc|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|sugo|1|1|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|bezar|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|sugo|1|1|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|sugoesc|0|1|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|bezar|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
sugo|ok|0|0|-|-|-|-|-|begin;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|igen!|1|0|-|-|/m335/figyelt,/m335/kizart,/|/=always||-|-|watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|valaszt none /|1|0|-|-|/m335/figyelt,/m335/kizart|/=none||-|-|watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|valaszt always /|1|0|-|-|/m335/figyelt,/m335/kizart,/|/=always||-|-|watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|megse|0|0|-|-|-|-|-|-|-|watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-|watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_meghajto|valaszt always C:\|1|0|-|-|/m335/figyelt,/m335/kizart,C:\|C:\=always||-|-|watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_nem|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_nem|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_nem|nem!|1|0|-|-|/m335/figyelt,/m335/kizart|/=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_nem|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|/=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_nem|elvet!|1|0|-|-|/m335/figyelt,/m335/kizart|/=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_nem|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|/=none||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|igen!|1|0|-|-|/m335/kizart|/m335/figyelt=none||-|-|removeWatchedFolder|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|megse|0|0|-|-|-|-|-|-|-|removeWatchedFolder|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-|removeWatchedFolder|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|valaszt none /m335/figyelt|1|0|-|-|/m335/kizart|/m335/figyelt=none||-|-|removeWatchedFolder|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/kizart|/m335/figyelt=none||-|-|removeWatchedFolder|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_eltavolitas|igen|1|0|-|-|/m335/kizart,/|/=always,/m335/figyelt=none||-|-|removeWatchedFolder|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|arc /m335/figyelt|1|0|-|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|ok|1|0|removeFacesFromExcludedFolder;;Are you sure you want to remove all faces and name tags from excluded folders?|-|/m335/figyelt,/m335/kizart||/m335/figyelt=0|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|igen!|0|0|-|-|-|-|-|begin;arc /m335/figyelt 0;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=/m335/kizart,/m335/figyelt|removeFacesFromExcludedFolder|/m335/figyelt,/m335/kizart|/m335/kizart,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-|removeFacesFromExcludedFolder|/m335/figyelt,/m335/kizart|/m335/kizart,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|valaszt always /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always||-|-|removeFacesFromExcludedFolder|/m335/figyelt,/m335/kizart|/m335/kizart,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|arc /m335/uj|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|/m335/uj=always|/m335/uj=0|-|-|removeFacesFromExcludedFolder|/m335/figyelt,/m335/kizart|/m335/kizart,/m335/figyelt||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
nemitas_arc|ok|0|0|-|-|-|-|-|begin;figyel /m335/uj;allapot /m335/uj always;arc /m335/uj 0;commit|figyelt=/m335/figyelt,/m335/kizart,/m335/uj;sirko=;kizarasfajl=/m335/kizart,/m335/figyelt,/m335/uj|removeFacesFromExcludedFolder|/m335/figyelt,/m335/kizart,/m335/uj|/m335/kizart,/m335/figyelt,/m335/uj||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|valaszt always /|1|0|-|-|/m335/figyelt,/m335/kizart,/|/=always||-|-|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|valaszt none /m335/figyelt|1|0|-|-|/m335/kizart,/|/=always,/m335/figyelt=none||-|-|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|arc /m335/kizart|1|0|-|-|/m335/kizart,/|/=always,/m335/figyelt=none|/m335/kizart=1|-|-|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|valaszt once /m335/uj|1|0|-|-|/m335/kizart,/|/=always,/m335/figyelt=none,/m335/uj=once|/m335/kizart=1|-|-|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|arc /m335/uj|1|0|-|-|/m335/kizart,/|/=always,/m335/figyelt=none,/m335/uj=once|/m335/kizart=1,/m335/uj=0|-|-|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elore_nemitott|ok|0|0|-|-|-|-|-|begin;eltavolit /m335/figyelt;figyel /;allapot / always;allapot /m335/figyelt none;allapot /m335/uj once;egyszer /m335/uj;arc /m335/kizart 1;arc /m335/uj 0;commit|figyelt=/m335/kizart,/;sirko=/m335/figyelt;kizarasfajl=/m335/uj|removeFacesFromExcludedFolder,removeWatchedFolder,watchWholeDrive|/m335/kizart,/|/m335/uj||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertesites mar-figyelt /m335/uj|1|0|-|This folder is already being watched:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|esc|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertesites nem-mappa /m335/uj|1|0|-|This folder cannot be opened:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertok|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertesites ures-utvonal x|1|0|-|The folder could not be added:⏎x|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertok|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertesites mas-ok /m335/uj|1|0|-|The folder could not be added:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertok|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|ertesites nem-mappa /m335/y|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|valaszt always /m335/rossz|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/rossz|/m335/rossz=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|ok|0|0|-|-|-|-|-|begin;figyel /m335/rossz;allapot /m335/rossz always;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|nyit|1|0|-|This folder cannot be opened:⏎/m335/rossz|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|ertok|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_mentes|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|valaszt always /m335/rossz|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/rossz|/m335/rossz=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|valaszt once /m335/rossz2|1|0|-|-|/m335/figyelt,/m335/kizart,/m335/rossz|/m335/rossz=always,/m335/rossz2=once||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|ok|0|0|-|-|-|-|-|begin;figyel /m335/rossz;allapot /m335/rossz always;allapot /m335/rossz2 once;egyszer /m335/rossz2;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|nyit|1|0|-|This folder cannot be opened:⏎/m335/rossz2|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|esc|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_ketto|esc|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_kerdes|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_kerdes|valaszt always /|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_kerdes|ertesites nem-mappa /m335/uj|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|This folder cannot be opened:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_kerdes|ertok|1|0|watchWholeDrive;/;Watching an entire drive can slow down the system. It would be better to select several sub-folders. Are you sure you want to do this?|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasitas_kerdes|igen|1|0|-|-|/m335/figyelt,/m335/kizart,/|/=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
halozat|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
halozat|valaszt always /halo/x|1|0|-|-|/m335/figyelt,/m335/kizart,/halo/x|/halo/x=always||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
halozat|ok|0|0|-|-|-|-|-|begin;figyel /halo/x;allapot /halo/x always;commit|figyelt=/m335/figyelt,/m335/kizart;sirko=;kizarasfajl=-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
halozat|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_alfigyelt|nyit|1|0|-|-|/m335/figyelt,/m335/figyelt/al|||-|-||/m335/figyelt,/m335/figyelt/al|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_alfigyelt|valaszt none /m335/figyelt|1|0|removeWatchedFolder;/m335/figyelt;If you remove a watched folder, new items that you add to that folder on disk will not be automatically added to PicasaPy. Are you sure you want to do this?|-|/m335/figyelt,/m335/figyelt/al|||-|-||/m335/figyelt,/m335/figyelt/al|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_alfigyelt|igen|1|0|-|-|/m335/figyelt/al|/m335/figyelt=none||-|-||/m335/figyelt,/m335/figyelt/al|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_alfigyelt|ok|0|0|-|-|-|-|-|begin;eltavolit /m335/figyelt;allapot /m335/figyelt none;commit|figyelt=/m335/figyelt/al;sirko=/m335/figyelt;kizarasfajl=-||/m335/figyelt/al|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
eltavolitas_alfigyelt|nyit|1|0|-|-|/m335/figyelt/al|||-|-||/m335/figyelt/al|||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|ertesites nem-mappa /m335/uj|1|0|-|This folder cannot be opened:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|ertnem|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|ertesites nem-mappa /m335/uj|1|0|-|This folder cannot be opened:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|ertmegse|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|ertesites nem-mappa /m335/uj|1|0|-|This folder cannot be opened:⏎/m335/uj|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|ertok!|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|megse|0|0|-|-|-|-|-|-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
elutasito_gombok|nyit|1|0|-|-|/m335/figyelt,/m335/kizart|||-|-||/m335/figyelt,/m335/kizart|/m335/kizart||/m335/figyelt,/m335/kizart,/m335/uj,/m335/uj2
"###;
