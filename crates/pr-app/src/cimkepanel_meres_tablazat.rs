//! A Címkék panel PicasaPy-mérésekből származó adatai (#311).

// <picasapy-meres>
pub const PICASAPY_MERES: &str = r###"split|none|<none>|
split|ures||
split|csak_szokoz_es_vesszo|  ,  , {u0009} |
split|egyszeru|alpha, beta|alpha,beta
split|ekezetes_es_szokozok|  Árvíz ,  tűrő  , , kék |Árvíz,tűrő,kék
split|ismetlodo_kis_nagy|Nature, nature, ALPHA, Árvíz, árvíz|Nature,nature,ALPHA,Árvíz,árvíz
split|vezerlo_szokoz|{u001c} alma {u001f}, {u00a0}körte |alma,körte
split|belso_tobbszoros_szokoz|a  b|a  b
split|belso_nem_toro_szokoz|a{u00a0}b|a{u00a0}b
clean|ures||
clean|csak_szokoz|   {u0009}  |
clean|csak_vesszo| , , |
clean|vesszo_szokozze|  első,   második  |első második
clean|ekezetes_tobb_szokoz|  Árvíz   tűrő{u0009}{u000a}Tükör  |Árvíz tűrő Tükör
clean|vezerlo_szokoz|{u001c}  kék  {u001f}|kék
ascii_fold|ascii_vegyes|Alpha BETA gamma|alpha beta gamma
ascii_fold|ekezetes_nagybetu_marad|Árvíz Éva Őr Űr ÄÖÜ ABC|Árvíz Éva Őr Űr ÄÖÜ abc
ascii_fold|szam_es_jel|2026-Tavasz_01!|2026-tavasz_01!
visible|ures_kijeloles|
visible|cimke_nelkuli_kepek|
visible|egykepes_duplikacio_ascii|Nature,Alpha
visible|ekezetes_es_nagybetus_sorrend|árvíz,Árvíz,zebra,Alpha
visible|ekezetes_vs_ekezet_nelkuli|árvíz,Árvíz,béta,arviz
visible|tobb_kep_eltero_cimkekkel|Nature,Alpha,Árvíz,Gamma,Beta
visible|reszleges_kijeloles_elso_irasmod_marad|KÖRTE,banán,ALMA
visible|ervenytelen_sorindex_kimarad|masodik
readonly|ures|false
readonly|csak_irhato|false
readonly|egyetlen_irasvedett|true
readonly|vegyes_irhato_es_vedett|true
readonly|ketto_ugyanabban_a_vedett_mappaban|true
plan|add_tisztitas_es_tobb_kep|a.png=alpha,új címke;b.png=új címke
plan|add_ismetlodes_ascii_kis_nagy|a.png=alpha, beta;b.png=beta,ALPHA
plan|add_ismetlodes_ekezetes_nagybetu|a.png=árvíz;b.png=arviz,ÁRVÍZ
plan|add_ures_nem_modosit|a.png=alpha
plan|add_mentett_belso_szokozok_megmaradnak|a.png=a  b,c{u00a0}d,keep,új
plan|remove_mentett_belso_szokozok_megmaradnak|a.png=a  b,c{u00a0}d
plan|remove_vegyes_es_ekezetes_kis_nagy|a.png=kék;b.png=arviz, kék;c.png=<none>
plan|remove_utolso_cimke_torli_a_kulcsot|a.png=<none>
plan|add_casefold_eszett|a.png=Straße, kék;b.png=STRAẞE, kék
plan|add_casefold_dz|a.png=ǅakovo;b.png=ǄAKOVO
plan|remove_casefold_szigma|a.png=kék;b.png=kék
plan|remove_casefold_i_pont|a.png=kék;b.png=kék
plan_storage|jpeg_iptc_nem_ir_init|index=a.jpg=Árvíz;b.png=Árvíz|ini_jpg=<none>|ini_png=Árvíz
quick|alap_allapot|reserve=true|buttons=,,,,,,,,,
quick|ketto_recent_utan|buttons=Beta,Alpha,Utazás,,,,,,,Tél|config=Kézi0,,Utazás,,,,,,,Tél
quick|azonos_recent_nem_rendez_at|buttons=Beta,Alpha,Utazás,,,,,,,Tél
quick|kisbetus_recent_ujnak_szamit|buttons=alpha,Beta,Utazás,,,,,,,Tél
quick|reserve_kikapcsolva|buttons=Kézi0,,Utazás,,,,,,,Tél
quick|ures_add_nem_ir_recentbe|buttons=alpha,Beta,Utazás,,,,,,,Tél
quick|egyetlen_recent_visszaesik_a_kezi_szlotra|buttons=CsakEgy,Tartalék1,,,,,,,,
quick|autofill_sorrend_es_mar_betoltott|elso=,,t002,Kézi3,t003,t004,t005,t006,t007,t008|masodik=,,t009,Kézi3,t003,t004,t005,t006,t007,t008
quick|autofill_ures_konyvtar|elerheto=false
spec_diff|autofill_szokoz_picasapy|candidates=Alpha,Beta
spec_diff|autofill_szokoz_jelolt_picasapy|slot2=0020|button2=
qml|nincs_kijeloles_ures_submit|input_en=false|plus_en=false|notext=false|qcfg=false|adds=
qml|irasvedett_ures_submit|input_en=false|plus_en=false|notext=false|qcfg=false|adds=
qml_readonly_remove|cimke_eltavolitas|readOnly=true|requested=régi
qml|ures_szoveg_submit|input_en=true|plus_en=false|notext=true|qcfg=false|adds=
qml|csak_szokoz_submit|input_en=true|plus_en=false|notext=true|qcfg=false|adds=
qml|vesszos_submit|input_en=true|plus_en=false|notext=false|qcfg=false|adds=tag1,Árvíz tűrő,tag1
qml_extra|vesszos_plus_es_mezo|plus_elotte=true|mezo_utana=
qml_trim|u001c|plus_elotte=true|notext=false
qml_trim|u001d|plus_elotte=true|notext=false
qml_trim|u001e|plus_elotte=true|notext=false
qml_trim|u001f|plus_elotte=true|notext=false
qml_trim|ufeff|plus_elotte=false|notext=true
qml|ures_gyorscimke_kattintas|input_en=true|plus_en=false|notext=false|qcfg=true|adds=
qml|nem_ures_gyorscimke_kattintas|input_en=true|plus_en=false|notext=false|qcfg=false|adds=Kirándulás
qml_layout|gyorscimke_sorok|counts=2,3,2,3|divider=true|btn_h=21|q0_text=?|q0_tip=Click to configure quick tags|notext_msg=Type in a tag (word or phrase) in the text box to the left of the button you just pressed.{u000a}{u000a}Then press the button again to add the tag to the selected items.{u000a}{u000a}(TIP: Press <ENTER> after you type in your tag to automatically add the tag without pressing the button)
qml_heading|egyelem_es_teljes_album|ures=|egy=Tags in egy.jpg:|egy_teljes=Tags in the current selection (whole album):|tobb=Tags in the current selection:
qml_recent|gepelt_es_gyorscimke|gepelt=Beta,Alpha,Kirándulás,,,,,,,|gyors=Kirándulás,Beta,Kirándulás,,,,,,,|reserve_ki=,,Kirándulás,,,,,,,|reserve_ujra=Kirándulás,Beta,Kirándulás,,,,,,,
"###;
// </picasapy-meres>
