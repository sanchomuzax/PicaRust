# Az ablakra húzott mappa próbája a kész programon (#1020): valódi OLE
# fájlhúzás a főablakra, majd nyitott néző mellett is. Az eredményt a
# figyelt mappák fájlja mutatja, képernyőkép is készül.
param(
  [Parameter(Mandatory)][string]$Exe,
  [Parameter(Mandatory)][string]$Cel
)
$ErrorActionPreference = 'Stop'

# Az OLE húzás csak egyszálas (STA) folyamatból indul, a C# rész pedig a .NET Framework
# összeállításaira épül: a szkript a Windows PowerShellben indul újra, ha nem ott fut.
if ($PSVersionTable.PSEdition -ne 'Desktop' -or [Threading.Thread]::CurrentThread.ApartmentState -ne 'STA') {
  & powershell.exe -STA -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath -Exe $Exe -Cel $Cel
  exit $LASTEXITCODE
}
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
using System;
using System.Collections.Specialized;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public static class HuzasProba
{
    [DllImport("ole32.dll")]
    static extern int DoDragDrop(object adat, object forras, int hatasok, out int hatas);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr ablak);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr ablak, out Negyszog hely);

    [StructLayout(LayoutKind.Sequential)]
    public struct Negyszog { public int Bal, Felso, Jobb, Also; }

    [ComImport]
    [Guid("00000121-0000-0000-C000-000000000046")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IDropSource
    {
        [PreserveSig] int QueryContinueDrag(int menekules, uint gombok);
        [PreserveSig] int GiveFeedback(uint hatas);
    }

    // A húzás forrása: két másodpercig tart, utána elengedi az elemet.
    sealed class Forras : IDropSource
    {
        readonly DateTime vege = DateTime.UtcNow.AddSeconds(2);
        public int QueryContinueDrag(int menekules, uint gombok)
        {
            if (menekules != 0) return 0x00040101;
            return DateTime.UtcNow >= vege ? 0x00040100 : 0;
        }
        public int GiveFeedback(uint hatas) { return 0x00040102; }
    }

    // Valódi OLE fájlhúzás az ablak közepére, mozgó egérrel.
    public static int Ejt(string ut, IntPtr ablak)
    {
        Negyszog hely;
        if (!GetWindowRect(ablak, out hely)) return -1;
        int x = (hely.Bal + hely.Jobb) / 2;
        int y = (hely.Felso + hely.Also) / 2;
        SetForegroundWindow(ablak);
        SetCursorPos(x - 120, y);
        var lista = new StringCollection();
        lista.Add(ut);
        var adat = new DataObject();
        adat.SetFileDropList(lista);
        var mozgato = new Thread(() =>
        {
            for (int i = 0; i <= 12; i++)
            {
                SetCursorPos(x - 120 + i * 10, y);
                Thread.Sleep(120);
            }
        });
        mozgato.Start();
        int hatas;
        int eredmeny = DoDragDrop(adat, new Forras(), 1, out hatas);
        mozgato.Join();
        return eredmeny == 0 && hatas == 1 ? 0 : eredmeny;
    }
}
'@

function Save-Kepernyo([string]$nev) {
  $terulet = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $kep = [System.Drawing.Bitmap]::new($terulet.Width, $terulet.Height)
  $rajz = [System.Drawing.Graphics]::FromImage($kep)
  try {
    $rajz.CopyFromScreen($terulet.Location, [System.Drawing.Point]::Empty, $terulet.Size)
    $kep.Save((Join-Path $Cel $nev), [System.Drawing.Imaging.ImageFormat]::Png)
  } finally {
    $rajz.Dispose()
    $kep.Dispose()
  }
}

function Uj-Kep([string]$ut) {
  $kep = [System.Drawing.Bitmap]::new(320, 240)
  $rajz = [System.Drawing.Graphics]::FromImage($kep)
  try {
    $rajz.Clear([System.Drawing.Color]::SteelBlue)
    $kep.Save($ut, [System.Drawing.Imaging.ImageFormat]::Jpeg)
  } finally {
    $rajz.Dispose()
    $kep.Dispose()
  }
}

function Indit([string[]]$ertekek, [string]$naplo) {
  $inditas = [System.Diagnostics.ProcessStartInfo]::new()
  $inditas.FileName = $Exe
  $inditas.UseShellExecute = $false
  $inditas.RedirectStandardError = $true
  $inditas.Arguments = ($ertekek | ForEach-Object { '"' + $_ + '"' }) -join ' '
  $folyamat = [System.Diagnostics.Process]::Start($inditas)
  if ($null -eq $folyamat) { throw 'A program nem indult el.' }
  $folyamat.add_ErrorDataReceived({
    param($kuldo, $esemeny)
    if ($esemeny.Data) { Add-Content -LiteralPath $naplo -Value $esemeny.Data -Encoding utf8 }
  }.GetNewClosure())
  $folyamat.BeginErrorReadLine()
  return $folyamat
}

function Var-Ablak($folyamat) {
  $ora = [System.Diagnostics.Stopwatch]::StartNew()
  while ($ora.ElapsedMilliseconds -lt 30000 -and -not $folyamat.HasExited) {
    $folyamat.Refresh()
    if ($folyamat.MainWindowHandle -ne [IntPtr]::Zero) {
      Start-Sleep -Seconds 3
      return $folyamat.MainWindowHandle
    }
    Start-Sleep -Milliseconds 100
  }
  throw 'A főablak 30 másodperc alatt nem jelent meg.'
}

function Ejt-Es-Var($folyamat, [string]$mappa, [string]$figyelt, [string]$kepnev) {
  $ablak = Var-Ablak $folyamat
  $eredmeny = [HuzasProba]::Ejt($mappa, $ablak)
  if ($eredmeny -ne 0) { throw "A húzás nem sikerült, kód: $eredmeny" }
  $ora = [System.Diagnostics.Stopwatch]::StartNew()
  while ($ora.ElapsedMilliseconds -lt 30000 -and -not $folyamat.HasExited) {
    if (Test-Path -LiteralPath $figyelt) {
      $sorok = Get-Content -LiteralPath $figyelt -Encoding utf8
      if ($sorok | Where-Object { $_ -ieq $mappa }) {
        Save-Kepernyo $kepnev
        return
      }
    }
    Start-Sleep -Milliseconds 250
  }
  Save-Kepernyo 'hiba.png'
  throw "A húzott mappa nem lett figyelt mappa: $mappa"
}

function Leallit($folyamat) {
  if ($folyamat -and -not $folyamat.HasExited) {
    $folyamat.Kill()
    $folyamat.WaitForExit()
  }
}

[void][IO.Directory]::CreateDirectory($Cel)
$munka = Join-Path ([IO.Path]::GetTempPath()) 'picarust-huzas-proba'
if (Test-Path -LiteralPath $munka) { Remove-Item -LiteralPath $munka -Recurse -Force }
$keptar = Join-Path $munka 'keptar'
$gyorstar = Join-Path $munka 'gyorstar'
$elso = Join-Path $munka 'huzott-elso'
$masodik = Join-Path $munka 'huzott-masodik'
foreach ($mappa in @($keptar, $gyorstar, $elso, $masodik)) {
  [void][IO.Directory]::CreateDirectory($mappa)
}
$indulo = Join-Path $keptar 'indulo'
[void][IO.Directory]::CreateDirectory($indulo)
$kep = Join-Path $indulo 'kep.jpg'
Uj-Kep $kep
Uj-Kep (Join-Path $elso 'kep.jpg')
Uj-Kep (Join-Path $masodik 'kep.jpg')
$figyelt = Join-Path $gyorstar 'watchedfolders.txt'
$naplo = Join-Path $Cel 'naplo.txt'
if (Test-Path -LiteralPath $naplo) { Remove-Item -LiteralPath $naplo -Force }

# Első kör: húzás a főablakra, a rács mellett.
$folyamat = Indit @('--gyoker', $keptar, '--gyorstar', $gyorstar) $naplo
try {
  Ejt-Es-Var $folyamat $elso $figyelt 'huzas-racs.png'
} finally {
  Leallit $folyamat
}

# Második kör: a program képpel indul, a néző nyitva van, úgy jön a húzás.
$folyamat = Indit @('--gyoker', $keptar, '--gyorstar', $gyorstar, $kep) $naplo
try {
  Ejt-Es-Var $folyamat $masodik $figyelt 'huzas-nezo.png'
} finally {
  Leallit $folyamat
}
