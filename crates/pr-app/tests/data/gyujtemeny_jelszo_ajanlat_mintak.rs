// GENERÁLT FÁJL: a `tests/gyujtemeny_jelszo_ajanlat_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd. A mezők jelentése a `src/gyujtemeny_jelszo_ajanlat_tesztek.rs`
// fejkommentjében áll. A jelszavak mintaértékek.

pub const AJANLAT_JELENETEK: &str = r###"nem_jeloles_nelkul|kezdet|
nem_jeloles_nelkul|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_jeloles_nelkul|nem|-||-|1|-
nem_jeloles_nelkul|fed=a|-||-|1|-
nem_jeloles_nelkul|nezet=1|-||-|1|-
nem_jeloles_nelkul|nezet=0|-||-|1|-
nem_jeloles_nelkul|rejt=b|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_jeloles_nelkul|nem|-||-|2|-
nem_jeloles_nelkul|ujra|-||-|2|-
nem_jeloles_nelkul|rejt=c|-||-|3|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_jelolve|kezdet|
nem_jelolve|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_jelolve|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
nem_jelolve|nem|-||=true|1|-
nem_jelolve|fed=a|-||=true|1|-
nem_jelolve|rejt=a|-||=true|1|-
nem_jelolve|ujra|-||=true|1|-
nem_jelolve|rejt=b|-||=true|1|-
igen_jeloles_nelkul|kezdet|
igen_jeloles_nelkul|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
igen_jeloles_nelkul|igen|set:1||-|1|-
igen_jeloles_nelkul|megse|-||-|1|-
igen_jeloles_nelkul|rejt=b|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
igen_jelolve|kezdet|
igen_jelolve|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
igen_jelolve|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
igen_jelolve|igen|set:1||=true|1|-
igen_jelolve|megse|-||=true|1|-
igen_jelolve|rejt=b|-||=true|1|-
igen_jelolve|ujra|-||=true|1|-
igen_jelolve|rejt=c|-||=true|1|-
igen_jelszoval|kezdet|
igen_jelszoval|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
igen_jelszoval|igen|set:1||-|1|-
igen_jelszoval|U=titok|set:1||-|1|-
igen_jelszoval|E=titok|set:1||-|1|-
igen_jelszoval|kuld|-|201016e8206a5f42aa527090511504d5|-|1|-
igen_jelszoval|rejt=b|-|201016e8206a5f42aa527090511504d5|-|1|-
igen_jelszoval|ujra|-|201016e8206a5f42aa527090511504d5|-|1|-
igen_jelszoval|rejt=c|-|201016e8206a5f42aa527090511504d5|-|1|-
igen_jelszoval|torol_jelszo=titok|-||-|1|-
igen_jelszoval|fed=c|-||-|1|-
igen_jelszoval|rejt=c|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
jelolo_vissza|kezdet|
jelolo_vissza|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
jelolo_vissza|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
jelolo_vissza|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|j
jelolo_vissza|nem|-||-|1|-
jelolo_vissza|rejt=b|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
escape|kezdet|
escape|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
escape|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
escape|escape|-||-|1|-
escape|rejt=b|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
enter|kezdet|
enter|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
enter|enter|set:1||-|1|-
enter|megse|-||-|1|-
enter|rejt=b|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
athelyezes|kezdet|
athelyezes|athelyez=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
athelyezes|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
athelyezes|nem|-||=true|1|-
athelyezes|athelyez=b|-||=true|1|-
irhatatlan_ini|kezdet|
irhatatlan_ini|irhatatlan=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
irhatatlan_ini|nem|-||-|1|-
eltunt_mappa|kezdet|
eltunt_mappa|eltunik=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
eltunt_mappa|nem|-||-|1|-
jelszoval_nem_ajanl|kezdet|201016e8206a5f42aa527090511504d5
jelszoval_nem_ajanl|rejt=a|-|201016e8206a5f42aa527090511504d5|-|0|-
jelszoval_nem_ajanl|athelyez=b|-|201016e8206a5f42aa527090511504d5|-|0|-
jelszoval_nem_ajanl|fed=a|-|201016e8206a5f42aa527090511504d5|-|0|-
"###;

pub const AJANLAT_FOKUSZ: &str = r###"jelolon|kezdet|
jelolon|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
jelolon|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
jelolon|enter|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
jelolon|fokusz=i|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|i
jelolon|enter|set:1||=true|1|-
jelolon|megse|-||=true|1|-
jelolon|rejt=b|-||=true|1|-
nem_gombon|kezdet|
nem_gombon|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_gombon|fokusz=n|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|n
nem_gombon|enter|-||-|1|-
nem_gombon|rejt=b|-||-|2|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_gombon_jelolve|kezdet|
nem_gombon_jelolve|rejt=a|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|0|i
nem_gombon_jelolve|jelol|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|j
nem_gombon_jelolve|fokusz=n|-||-|1|Add Password|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|Add Password|Don't Add Password|0|Do not ask me again.|1|n
nem_gombon_jelolve|enter|-||=true|1|-
nem_gombon_jelolve|rejt=b|-||=true|1|-
"###;

pub const AJANLAT_FELTETEL: &str = r###"rejt||0|0|1
rejt||0|1|0
rejt||1|0|1
rejt||1|1|0
rejt|201016e8206a5f42aa527090511504d5|0|0|0
rejt|201016e8206a5f42aa527090511504d5|0|1|0
rejt|201016e8206a5f42aa527090511504d5|1|0|0
rejt|201016e8206a5f42aa527090511504d5|1|1|0
rejt|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|0|0
rejt|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|1|0
rejt|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0|0
rejt|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|1|0
rejt|nem-lenyomat|0|0|0
rejt|nem-lenyomat|0|1|0
rejt|nem-lenyomat|1|0|0
rejt|nem-lenyomat|1|1|0
fed||0|0|0
fed||0|1|0
fed||1|0|0
fed||1|1|0
fed|201016e8206a5f42aa527090511504d5|0|0|0
fed|201016e8206a5f42aa527090511504d5|0|1|0
fed|201016e8206a5f42aa527090511504d5|1|0|0
fed|201016e8206a5f42aa527090511504d5|1|1|0
fed|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|0|0
fed|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|1|0
fed|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0|0
fed|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|1|0
fed|nem-lenyomat|0|0|0
fed|nem-lenyomat|0|1|0
fed|nem-lenyomat|1|0|0
fed|nem-lenyomat|1|1|0
athelyez||0|0|1
athelyez||0|1|0
athelyez||1|0|1
athelyez||1|1|0
athelyez|201016e8206a5f42aa527090511504d5|0|0|0
athelyez|201016e8206a5f42aa527090511504d5|0|1|0
athelyez|201016e8206a5f42aa527090511504d5|1|0|0
athelyez|201016e8206a5f42aa527090511504d5|1|1|0
athelyez|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|0|0
athelyez|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|0|1|0
athelyez|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|0|0
athelyez|picasapy-pbkdf2-sha256$400000$AAECAwQFBgcICQoLDA0ODw==$i5e2EYrwXymC+fpzIGoJwU/OFaVdgQk8L1HwH//ya2M=|1|1|0
athelyez|nem-lenyomat|0|0|0
athelyez|nem-lenyomat|0|1|0
athelyez|nem-lenyomat|1|0|0
athelyez|nem-lenyomat|1|1|0
"###;

pub const AJANLAT_BEALLITAS: &str = r###"-|1
=true|0
=false|1
=True|1
=TRUE|1
=1|1
=0|1
=yes|1
= true|1
=|1
"###;

pub const AJANLAT_FORDITASOK: &str = r###"MainWindowDialogStack|Add Password|Jelszó hozzáadása
MainWindowDialogStack|The "Hidden Folders" collection is not currently password protected.\{a}Would you like to add a password now?|A "Rejtett mappák" gyűjteményt jelenleg nem védi jelszó.\{a}Szeretne most megadni egy jelszót?
MainWindowDialogStack|Add Password|Jelszó hozzáadása
MainWindowDialogStack|Don't Add Password|Jelszó hozzáadásának mellőzése
MainWindowDialogStack|Do not ask me again.|Ne kérdezzen újra.
"###;
