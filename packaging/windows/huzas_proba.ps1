# Az ablakra húzott mappa próbája a kész programon (#1020): valódi OLE
# fájlhúzás a főablakra, majd nyitott néző mellett is. Az eredményt a
# figyelt mappák fájlja mutatja, képernyőkép is készül.
param(
  [Parameter(Mandatory)][string]$Exe,
  [Parameter(Mandatory)][string]$Cel,
  [switch]$FelvetelKi,
  [int]$Varj = 0
)
$ErrorActionPreference = 'Stop'

# Az OLE húzás csak egyszálas (STA) folyamatból indul, a C# rész pedig a .NET Framework
# összeállításaira épül: a hívó a Windows PowerShellt használja, nem a pwsh-t.
if ($PSVersionTable.PSEdition -ne 'Desktop' -or [Threading.Thread]::CurrentThread.ApartmentState -ne 'STA') {
  throw 'Windows PowerShell és egyszálas (STA) futás kell.'
}
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Collections.Specialized;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public static class HuzasProba
{
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr ablak, out Negyszog hely);

    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, System.Text.StringBuilder s, int n);

    [DllImport("user32.dll")]
    static extern void mouse_event(uint jel, int dx, int dy, uint adat, UIntPtr extra);

    const uint Mozdul = 0x0001, BalLe = 0x0002, BalFel = 0x0004;

    [StructLayout(LayoutKind.Sequential)]
    public struct Negyszog { public int Bal, Felso, Jobb, Also; }

    // Valódi OLE fájlhúzás: egy kis forrásablakon lenyomott bal gombbal indul, az egér az
    // ablak közepére megy, és ott elengedi a gombot. Lenyomott gomb nélkül a rendszer nem
    // követi az egeret más program ablaka fölött.
    public static int Ejt(string ut, IntPtr ablak)
    {
        Negyszog hely;
        if (!GetWindowRect(ablak, out hely)) return -1;
        int x = (hely.Bal + hely.Jobb) / 2;
        int y = (hely.Felso + hely.Also) / 2;
        var lista = new StringCollection();
        lista.Add(ut);
        var adat = new DataObject();
        adat.SetFileDropList(lista);
        int eredmeny = -2; // a forrásablak meg sem kapta a lenyomást
        using (var forras = new Form())
        {
            forras.FormBorderStyle = FormBorderStyle.None;
            forras.StartPosition = FormStartPosition.Manual;
            forras.Bounds = new Rectangle(4, 300, 48, 48);
            forras.TopMost = true;
            forras.ShowInTaskbar = false;
            forras.MouseDown += (kuldo, e) =>
            {
                DragDropEffects hatas = forras.DoDragDrop(adat, DragDropEffects.Copy);
                eredmeny = hatas == DragDropEffects.Copy ? 0 : 1000 + (int)hatas;
            };
            string elozo = "";
            forras.GiveFeedback += (kuldo, e) =>
            {
                POINT k; GetCursorPos(out k); IntPtr h = WindowFromPoint(k); uint pid; GetWindowThreadProcessId(h, out pid);
                string nev = "?"; try { nev = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch {}
                var o = new System.Text.StringBuilder(128); GetClassNameW(h, o, 128);
                string most = "hatas=" + e.Effect + " ablak=" + h + " folyamat=" + nev + "/" + pid + " osztaly=" + o;
                if (most != elozo) { Console.WriteLine("  " + k.X + "," + k.Y + " " + most); elozo = most; }
            };
            forras.QueryContinueDrag += (kuldo, e) => { if (e.Action != DragAction.Continue) Console.WriteLine("  folytatas: " + e.Action + " esc=" + e.EscapePressed + " bill=" + e.KeyState); };
            forras.Shown += (kuldo, e) =>
            {
                var mozgato = new Thread(() =>
                {
                    Thread.Sleep(500);
                    SetCursorPos(28, 324);
                    Thread.Sleep(200);
                    mouse_event(BalLe, 0, 0, 0, UIntPtr.Zero);
                    Thread.Sleep(300);
                    for (int i = 1; i <= 20; i++)
                    {
                        SetCursorPos(28 + (x - 28) * i / 20, 324 + (y - 324) * i / 20);
                        mouse_event(Mozdul, 0, 0, 0, UIntPtr.Zero);
                        Thread.Sleep(80);
                    }
                    Thread.Sleep(500);
                    mouse_event(BalFel, 0, 0, 0, UIntPtr.Zero);
                    Thread.Sleep(1500);
                    forras.BeginInvoke(new Action(forras.Close));
                });
                mozgato.IsBackground = true;
                mozgato.Start();
            };
            Application.Run(forras);
        }
        return eredmeny;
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
  # A hibakimenet fájlba megy: az eseménykezelős olvasás háttérszálon futna, ahol nincs
  # PowerShell-környezet, és az egész próbát hiba kiírása nélkül megöli.
  $sorok = $ertekek | ForEach-Object { '"' + $_ + '"' }
  $folyamat = Start-Process -FilePath $Exe -ArgumentList $sorok -PassThru -RedirectStandardError $naplo
  if ($null -eq $folyamat) { throw 'A program nem indult el.' }
  return $folyamat
}

function Var-Ablak($folyamat) {
  $ora = [System.Diagnostics.Stopwatch]::StartNew()
  while ($ora.ElapsedMilliseconds -lt 30000 -and -not $folyamat.HasExited) {
    $folyamat.Refresh()
    # A programnak van egy apró, cím nélküli segédablaka is: a rendszer időnként azt adja
    # főablaknak, és a húzás az asztal sarkába menne. A valódi ablaknak címe van.
    if ($folyamat.MainWindowHandle -ne [IntPtr]::Zero -and $folyamat.MainWindowTitle) {
      Start-Sleep -Seconds 3
      return $folyamat.MainWindowHandle
    }
    Start-Sleep -Milliseconds 100
  }
  throw 'A főablak 30 másodperc alatt nem jelent meg.'
}

function Ejt-Es-Var($folyamat, [string]$mappa, [string]$figyelt, [string]$kepnev) {
  $ablak = Var-Ablak $folyamat
  if ($Varj) { Start-Sleep -Seconds $Varj }
  Get-CimInstance Win32_Process -Filter "ParentProcessId=$($folyamat.Id)" | ForEach-Object { Write-Host "  gyerek: $($_.Name) $($_.ProcessId)" }
  Write-Host "Ablak: $ablak, húzom: $mappa"
  # A gépi egérhúzás ritkán hatástalan marad; ha a program valóban nem fogad húzást,
  # mindhárom próbálkozás elbukik.
  foreach ($proba in 1..3) {
    $eredmeny = [HuzasProba]::Ejt($mappa, $ablak)
    Write-Host "A húzás eredménye ($proba. próbálkozás): $eredmeny"
    if ($eredmeny -eq 0) { break }
    Save-Kepernyo "sikertelen-$proba.png"
    Start-Sleep -Seconds 2
  }
  if ($eredmeny -ne 0) { Save-Kepernyo 'hiba.png'; throw "A húzás nem sikerült, kód: $eredmeny" }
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

if ($FelvetelKi) { [IO.File]::WriteAllText((Join-Path $gyorstar 'beallitasok.ini'), "Preferences/EnableScreenCap=false`n") }
# Első kör: húzás a főablakra, a rács mellett.
$folyamat = Indit @('--gyoker', $keptar, '--gyorstar', $gyorstar) (Join-Path $Cel 'naplo-racs.txt')
try {
  Ejt-Es-Var $folyamat $elso $figyelt 'huzas-racs.png'
} finally {
  Leallit $folyamat
}

# Második kör: a program képpel indul, a néző nyitva van, úgy jön a húzás.
$folyamat = Indit @('--gyoker', $keptar, '--gyorstar', $gyorstar, $kep) (Join-Path $Cel 'naplo-nezo.txt')
try {
  Ejt-Es-Var $folyamat $masodik $figyelt 'huzas-nezo.png'
} finally {
  Leallit $folyamat
}
