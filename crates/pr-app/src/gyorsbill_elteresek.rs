//! A spec és a PicasaPy ismert, gyorsbillentyű-modellt érintő eltérései.

/// A specifikáció és a PicasaPy gyorsbillentyű-kezelésének feljegyzett eltérése.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicasaPyElteres {
    /// A tétel rövid, egyedi neve.
    pub azonosito: &'static str,
    /// Az érintett billentyű; több billentyűnél `, ` választja el őket.
    pub billentyu: &'static str,
    /// A specifikációban rögzített működés.
    pub spec: &'static str,
    /// A PicasaPy QML-ben megfigyelt működés.
    pub picasapy: &'static str,
    /// A modellben követett döntés.
    pub dontes: &'static str,
}

/// A spec és a PicasaPy közötti ismert, gyorsbillentyű-modellt érintő eltérések egy helyen.
pub const PICASAPY_ELTERESEK: &[PicasaPyElteres] = &[
    PicasaPyElteres {
        azonosito: "nezo-delete",
        billentyu: "Delete, Ctrl+Delete",
        spec: "5. szakasz, „A néző ága”: a modell a nézőbeli Delete parancságat is követi; a 0x9c9a kezelője (0x005cbaef) felülettől függetlenül a 0x005c9b00-t hívja, de a spec 4.1 szerint a gyorsítótáblás kapcsolat nincs meg; a néző helyi menüje Ctrl+Delete-et ír ki",
        picasapy: "PicasaMenuBar.qml shortcutDeleteFromDisk a nézőben tiltott (!editorActive); sima törlésre a néző a Ctrl+Delete-et köti",
        dontes: "a PicasaPy-t követjük (#600): a nézőben a sima Delete nem töröl, csak a Ctrl+Delete; a Delete kötések hatóköre a rács",
    },
    PicasaPyElteres {
        azonosito: "ures-album-delete",
        billentyu: "Delete",
        spec: "5. szakasz: kijelölés nélkül a Delete tiltott",
        picasapy: "a megnyitott, kép nélküli saját albumot a Delete megerősítés nélkül törli (#7208, canDeleteOpenEmptyAlbum)",
        dontes: "a spec tiltása marad; az UresAlbumTorlese parancsnak és az UresSajatAlbum kapunak nincs kötése",
    },
    PicasaPyElteres {
        azonosito: "shift-delete",
        billentyu: "Shift+Delete",
        spec: "a 3.3 menürekordtáblában és a 6. szakaszban nincs Shift+Delete sor; a Shiftet a 0x005c9b00 lemezága olvassa (paritas-ellenorzes-archiv-1.md, ui-audit-context-menus.md D.7.5)",
        picasapy: "PicasaMenuBar.qml shortcutPermanentDeleteFromDisk: bar.photoActionsEnabled && !bar.editorActive; MainKeyboardShortcuts.qml shortcutPermanentDeleteViewer külön nézői kötés",
        dontes: "a spec 3.3 és 5 nem rendel Shift+Delete-hez gyorsbillentyűt, ezért a PicasaPy többletkötése kimarad",
    },
    PicasaPyElteres {
        azonosito: "ctrl-9",
        billentyu: "Ctrl+9",
        spec: "csak a szerkesztőnézőben hat, a könyvtárban a 0x00579330 őr tiltja (10.34, 12.14)",
        picasapy: "PhotoViewerEditWorkflow.qml toggleEditorDrawerShortcut: enabled: viewer.visible; nem vizsgál szövegfókuszt vagy Gyujtemeny képforrást",
        dontes: "csak a szerkesztőnézőben él; a modell szövegfókuszban és Gyujtemeny-forrásnál tiltja",
    },
    PicasaPyElteres {
        azonosito: "ctrl-4",
        billentyu: "Ctrl+4",
        spec: "üres mappában tiltott (5. szakasz); a főablaki billentyű projektlapon is továbbadódik (10.13)",
        picasapy: "MainKeyboardShortcuts.qml shortcutSlideshow: enabled kizárólag !hostWindow._szovegmezoneVanFokusz, nem ellenőrzi az üres nézetet",
        dontes: "nem üres nézetben projektlapon is él; üres mappa vagy album esetén a spec tiltása érvényes",
    },
    PicasaPyElteres {
        azonosito: "ctrl-shift-p",
        billentyu: "Ctrl+Shift+P",
        spec: "indexképnyomtatás nem üres mappa- vagy albumnézetben (3.3 0xd6e274, 5. szakasz)",
        picasapy: "PicasaMenuBar.qml shortcutPrintContactSheet: egyetlen kapuja a szövegfókusz (!textEntryHasFocus), Gyujtemeny-forráson, nézőben, üres nézetben és projektlapon is él",
        dontes: "a modell a spec kapuit tartja: könyvtári rács, nem üres mappa vagy album",
    },
    PicasaPyElteres {
        azonosito: "ctrl-5",
        billentyu: "Ctrl+5",
        spec: "a Ctrl+5 az Időrend-bemutatót indítja (0x005e6279); a bemutató alatti újabb Ctrl+5 hatása nincs mérve (picasa-idorend-viselkedes.md)",
        picasapy: "MainKeyboardShortcuts.qml: nyitott Időrendből a Ctrl+5 bezár (toggleTimeline)",
        dontes: "a PicasaPy-t követve az Idorend parancs az Időrendben is feloldódik",
    },
    PicasaPyElteres {
        azonosito: "f11",
        billentyu: "F11",
        spec: "2.5 #39 és 10.10: az F11 a teljes képernyő billentyűje (0x005e68a0); 12.14 (kb-5): a könyvtárban keret nélküli teljes képernyőre vált; az Időrendben és a projektlapon nincs mérés",
        picasapy: "viewerFullscreenShortcut: Időrendben és vetítés alatt tiltott, a könyvtárban az ablak teljes képernyőjét váltja, a projektlapot nem vizsgálja",
        dontes: "rácsban és nézőben él; Időrendben (PicasaPy szerint) és projektlapon (nincs mérés) nem",
    },
    PicasaPyElteres {
        azonosito: "f5",
        billentyu: "F5",
        spec: "10.22 és 10.34: az F5 frissítési jelzőt állít (0x005e6869); a lemezolvasás kapui feltételesek, a futó programon nem volt látható változás",
        picasapy: "refreshCurrentFolderShortcut: lemezszinkron (resyncFolder) aktív könyvtárlapon, nem üres mappaútvonallal",
        dontes: "a modell MappaFrissites kérést ad a PicasaPy kapuival; a lemez újraolvasásáról a bekötő dönt",
    },
    PicasaPyElteres {
        azonosito: "lap-muveleti-cel",
        billentyu: "Delete, Shift+Delete, Ctrl+Delete, F2, F4, Ctrl+R, Ctrl+Shift+R, Ctrl+8, Ctrl+Shift+B, Ctrl+Shift+E, Ctrl+Shift+H, Ctrl+Shift+V, Ctrl+Shift+O, Ctrl+S, Ctrl+C, Ctrl+E, Ctrl+P, Ctrl+X, Ctrl+Shift+S, Ctrl+Enter, Alt+Enter, Ctrl+H",
        spec: "10.13: a lapsáv a nem saját billentyűit továbbadja; a célképes parancsok projektlapon való hatása nincs mérve",
        picasapy: "MainKeyboardShortcuts.qml, PicasaMenuBar.qml és TrayBar.qml: ezek kapui nem vizsgálják a libraryActive-ot, ezért projektlapon a rejtett rácskijelölésre hatnának",
        dontes: "a projektlapon nincs műveleti cél: a nem látható képeket sem törlés, sem módosítás, sem küldés nem érheti",
    },
    PicasaPyElteres {
        azonosito: "lap-racsparancs",
        billentyu: "Ctrl+A, Ctrl+D, Ctrl+I, Ctrl+O, Ctrl+M, Ctrl+1, Ctrl+2, Ctrl+0, Ctrl+K, Ctrl+T, Ctrl+3, Ctrl+F, F3, Ctrl+F6, Ctrl+F7, Ctrl+F8, Ctrl+Shift+G, Ctrl+V",
        spec: "10.13: a lapsáv a nem saját billentyűit továbbadja; a rácsparancsok projektlapon való hatása nincs mérve",
        picasapy: "a MainKeyboardShortcuts.qml és a PicasaMenuBar.qml kapui nem vizsgálják a libraryActive-ot, ezek projektlapon is élnek",
        dontes: "a rácshoz kötött parancsok projektlapon nem élnek; a Mindenhol hatókörű kötések és a Ctrl+5 igen",
    },
    PicasaPyElteres {
        azonosito: "nezo-enter",
        billentyu: "Enter",
        spec: "4.1: az Enter (cmd 0x9ca0) a képek helyi menüiben áll, a néző helyi menüje (0x007327a0) nem írja ki",
        picasapy: "PhotoViewerNavigation.qml handleReturnPressed: a nézőben az Enter a beállítástól és az aktív eszköztől függően visszalép a könyvtárba vagy lapoz (#4500)",
        dontes: "a modellben a nézőben nincs Enter-kötés",
    },
    PicasaPyElteres {
        azonosito: "alt-enter",
        billentyu: "Alt+Enter",
        spec: "3.3 0xd6e560 és 4.1: a néző helyi menüje is kiírja; az 5. szakasz táblája tiltást nem ad, célnak a kijelölt képet nevezi meg",
        picasapy: "MainKeyboardShortcuts.qml Alt+Return: csak a könyvtárban él, ott kijelölés nélkül is nyitja vagy zárja a Tulajdonságok panelt",
        dontes: "rácsban és nézőben él, de célképet kér",
    },
    PicasaPyElteres {
        azonosito: "ctrl-3",
        billentyu: "Ctrl+3",
        spec: "5. szakasz: kijelölt kép nélkül tiltott (a Nézet menüben szürke)",
        picasapy: "MainWindowLibraryActions.qml nezdEsSzerkeszd: kijelölés nélkül az első képet nyitja meg",
        dontes: "a spec tiltása marad: kijelölés nélkül nem old fel",
    },
    PicasaPyElteres {
        azonosito: "vetites-effektus",
        billentyu: "Ctrl+Shift+B, Ctrl+Shift+E",
        spec: "6.2 leltár 9. sora (Ctrl+Shift+E): nem fut diavetítés; a Ctrl+Shift+B sora (8.) a vetítésről nem szól",
        picasapy: "MainKeyboardShortcuts.qml batchBwShortcut és batchEnhanceShortcut: a nézői ág vetítés alatt tiltott, a könyvtári ág nem nézi a vetítést",
        dontes: "vetítés alatt a modell mindkét felületen tiltja, hogy nem látható kép ne módosulhasson",
    },
    PicasaPyElteres {
        azonosito: "nezo-kep-nelkul",
        billentyu: "Ctrl+Enter",
        spec: "5. szakasz: kijelölés nélkül a fájlág tiltott; a mappakeresés a Mappa menü tétele (3.3 0xd6e2b0)",
        picasapy: "PicasaMenuBar.qml shortcutLocateOnDisk: fotóművelet nélkül a megnyitott mappát keresi meg, a nézőben is",
        dontes: "kép nélküli nézőben nem old fel; képpel a nézőben a fájlt keresi, mint a PicasaPy",
    },
    PicasaPyElteres {
        azonosito: "nezo-export",
        billentyu: "Ctrl+Shift+S",
        spec: "3.3 0xd6dab4: az Exportálás menürekord, a nézőben is él",
        picasapy: "MainKeyboardShortcuts.qml shortcutExportSelection: !viewerOpen, vetítés alatt is él; a nézőben csak a menütétel exportál (MainMenuBar.qml onExportRequested)",
        dontes: "a Ctrl+Shift+S a nézőben is a látott képet exportálja (#738); vetítés alatt nem old fel, a menütétel is tiltott",
    },
    PicasaPyElteres {
        azonosito: "talca-felulet",
        billentyu: "Ctrl+H, Ctrl+R, Ctrl+Shift+R, Ctrl+Enter, Alt+Enter",
        spec: "4.1 0x00732ee0: a képtálca helyi menüje ezt az öt billentyűt írja ki",
        picasapy: "a képtálcának nincs saját billentyűfelülete: az ablak Shortcut-jai a rácskijelölésre hatnak",
        dontes: "mind az öt a tálca felületén is feloldódik; a Ctrl+H a rácsban a kijelölést tartja meg, mint a PicasaPy-ban",
    },
];
