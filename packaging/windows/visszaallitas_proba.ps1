# A lekicsinyített és visszaállított ablak teljes kirajzolása a kész programon (#1215): a
# visszaállítás utáni képernyőkép egyezzen az előtte készülttel, sima és teljes méretű ablaknál is.
param(
  [Parameter(Mandatory)][string]$Exe,
  [Parameter(Mandatory)][string]$Cel
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;

public static class AblakProba
{
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr ablak, int mod);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr ablak);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr ablak, out Negyszog hely);

    [StructLayout(LayoutKind.Sequential)]
    public struct Negyszog { public int Bal, Felso, Jobb, Also; }
}
'@

# Az ablak képernyőn látszó része, a tálca nélkül.
function Ablakkep($ablak) {
  $hely = New-Object AblakProba+Negyszog
  if (-not [AblakProba]::GetWindowRect($ablak, [ref]$hely)) { throw 'Az ablak helye nem olvasható.' }
  $munka = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  # a keret melletti néhány képpont az árnyék, az nem az ablaké
  $resz = [System.Drawing.Rectangle]::FromLTRB($hely.Bal + 10, $hely.Felso + 40, $hely.Jobb - 10, $hely.Also - 10)
  $resz.Intersect($munka)
  $kep = New-Object System.Drawing.Bitmap $resz.Width, $resz.Height
  $rajz = [System.Drawing.Graphics]::FromImage($kep)
  try { $rajz.CopyFromScreen($resz.Location, [System.Drawing.Point]::Empty, $resz.Size) } finally { $rajz.Dispose() }
  return $kep
}

# Az eltérő mintapontok aránya, 8 képpontos ráccsal.
function Elteres($egyik, $masik) {
  if ($egyik.Size -ne $masik.Size) { throw "A két kép mérete eltér: $($egyik.Size) és $($masik.Size)" }
  $osszes = 0
  $eltero = 0
  for ($y = 0; $y -lt $egyik.Height; $y += 8) {
    for ($x = 0; $x -lt $egyik.Width; $x += 8) {
      $osszes++
      $a = $egyik.GetPixel($x, $y)
      $b = $masik.GetPixel($x, $y)
      if ([Math]::Abs($a.R - $b.R) + [Math]::Abs($a.G - $b.G) + [Math]::Abs($a.B - $b.B) -gt 48) { $eltero++ }
    }
  }
  return $eltero / $osszes
}

[void][IO.Directory]::CreateDirectory($Cel)
$munkamappa = Join-Path ([IO.Path]::GetTempPath()) 'picarust-visszaallitas-proba'
if (Test-Path -LiteralPath $munkamappa) { Remove-Item -LiteralPath $munkamappa -Recurse -Force }
$kepek = Join-Path $munkamappa 'keptar\kepek'
$gyorstar = Join-Path $munkamappa 'gyorstar'
foreach ($mappa in @($kepek, $gyorstar)) { [void][IO.Directory]::CreateDirectory($mappa) }
foreach ($szin in 'SteelBlue', 'SeaGreen', 'Goldenrod', 'Firebrick') {
  $kep = New-Object System.Drawing.Bitmap 320, 240
  $rajz = [System.Drawing.Graphics]::FromImage($kep)
  $rajz.Clear([System.Drawing.Color]::FromName($szin))
  $rajz.Dispose()
  $kep.Save((Join-Path $kepek "$szin.jpg"), [System.Drawing.Imaging.ImageFormat]::Jpeg)
  $kep.Dispose()
}

$sorok = '--gyoker', (Join-Path $munkamappa 'keptar'), '--gyorstar', $gyorstar | ForEach-Object { '"' + $_ + '"' }
$folyamat = Start-Process -FilePath $Exe -ArgumentList $sorok -PassThru
try {
  $ora = [System.Diagnostics.Stopwatch]::StartNew()
  while ($folyamat.MainWindowHandle -eq [IntPtr]::Zero) {
    if ($folyamat.HasExited -or $ora.ElapsedMilliseconds -gt 30000) { throw 'A főablak nem jelent meg.' }
    Start-Sleep -Milliseconds 200
    $folyamat.Refresh()
  }
  $ablak = $folyamat.MainWindowHandle
  [void][AblakProba]::SetCursorPos(2, 2)
  Start-Sleep -Seconds 8
  $hibak = @()
  # 9: sima méret, 3: teljes méret; 6: lekicsinyítés
  foreach ($allapot in @(@('sima', 9), @('teljes', 3))) {
    [void][AblakProba]::ShowWindow($ablak, $allapot[1])
    [void][AblakProba]::SetForegroundWindow($ablak)
    Start-Sleep -Seconds 3
    $elotte = Ablakkep $ablak
    [void][AblakProba]::ShowWindow($ablak, 6)
    Start-Sleep -Seconds 3
    [void][AblakProba]::ShowWindow($ablak, 9)
    Start-Sleep -Seconds 3
    $utana = Ablakkep $ablak
    $elotte.Save((Join-Path $Cel "visszaallitas-$($allapot[0])-elotte.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $utana.Save((Join-Path $Cel "visszaallitas-$($allapot[0])-utana.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $arany = Elteres $elotte $utana
    Write-Host "$($allapot[0]) ablak: az eltérő mintapontok aránya $arany"
    if ($arany -gt 0.01) { $hibak += $allapot[0] }
  }
  if ($hibak) { throw "Visszaállítás után hiányos az ablak: $($hibak -join ', ')" }
} finally {
  if (-not $folyamat.HasExited) { $folyamat.Kill(); $folyamat.WaitForExit() }
}
