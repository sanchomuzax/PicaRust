$ErrorActionPreference='Stop'
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class PicaRustMappavalaszto
{
    [ComImport, Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IElem
    {
        void Kezelo(IntPtr kornyezet, ref Guid kezelo, ref Guid tipus, out IntPtr ki);
        void Szulo(out IElem szulo);
        void Nev(uint alak, [MarshalAs(UnmanagedType.LPWStr)] out string nev);
    }

    // az IFileDialog tagjai a vtábla sorrendjében, az elsőtől az eredményig
    [ComImport, Guid("42f85136-db7e-439c-85f1-e4075d135fc8")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IAblak
    {
        [PreserveSig] int Show(IntPtr szulo);
        void SetFileTypes(uint darab, IntPtr tipusok);
        void SetFileTypeIndex(uint index);
        void GetFileTypeIndex(out uint index);
        void Advise(IntPtr esemenyek, out uint suti);
        void Unadvise(uint suti);
        void SetOptions(uint jelzok);
        void GetOptions(out uint jelzok);
        void SetDefaultFolder(IElem mappa);
        void SetFolder(IElem mappa);
        void GetFolder(out IElem mappa);
        void GetCurrentSelection(out IElem elem);
        void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string nev);
        void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string nev);
        void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string cim);
        void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string felirat);
        void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string felirat);
        void GetResult(out IElem elem);
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    static extern int SHCreateItemFromParsingName(
        string ut, IntPtr kornyezet, ref Guid tipus, out IElem elem);

    const uint MappatValaszt = 0x20, CsakFajlrendszer = 0x40, FajlrendszerbeliUt = 0x80058000;
    const int Megse = unchecked((int)0x800704C7);

    static IAblak Uj()
    {
        Type tipus = Type.GetTypeFromCLSID(new Guid("dc1c5a9c-e88a-4dde-a5a1-60f82a20aef7"));
        var ablak = (IAblak)Activator.CreateInstance(tipus);
        uint jelzok;
        ablak.GetOptions(out jelzok);
        ablak.SetOptions(jelzok | MappatValaszt | CsakFajlrendszer);
        return ablak;
    }

    static void Kiindulo(IAblak ablak, string ut)
    {
        IElem elem;
        Guid tipus = typeof(IElem).GUID;
        if (!string.IsNullOrEmpty(ut)
            && SHCreateItemFromParsingName(ut, IntPtr.Zero, ref tipus, out elem) == 0)
            ablak.SetFolder(elem);
    }

    // Megjelenítés nélküli próba: az ablak felépül, a kezdőmappája visszaolvasható.
    public static string Proba(string cim, string ut)
    {
        IAblak ablak = Uj();
        ablak.SetTitle(cim);
        Kiindulo(ablak, ut);
        IElem elem;
        string nev;
        ablak.GetFolder(out elem);
        elem.Nev(FajlrendszerbeliUt, out nev);
        return nev;
    }

    public static string Valassz(string cim, string ut)
    {
        IAblak ablak = Uj();
        ablak.SetTitle(cim);
        Kiindulo(ablak, ut);
        int kod = ablak.Show(IntPtr.Zero);
        if (kod == Megse) return "";
        Marshal.ThrowExceptionForHR(kod);
        IElem elem;
        string nev;
        ablak.GetResult(out elem);
        elem.Nev(FajlrendszerbeliUt, out nev);
        return nev;
    }
}
'@
