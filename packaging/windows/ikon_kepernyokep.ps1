# Két képernyőkép a kész programról (#1147): az asztali parancsikon, majd a futó ablak a tálcával.
param(
  [Parameter(Mandatory)][string]$Exe,
  [Parameter(Mandatory)][string]$Cel
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms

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

[void][IO.Directory]::CreateDirectory($Cel)
$keptar = Join-Path ([IO.Path]::GetTempPath()) 'picarust-ikon-keptar'
[void][IO.Directory]::CreateDirectory($keptar)

# ugyanolyan parancsikon, mint a telepítőé: saját ikon nélkül, az exe ikonjával
$hej = New-Object -ComObject WScript.Shell
$parancsikon = Join-Path ([Environment]::GetFolderPath('Desktop')) 'PicaRust.lnk'
$link = $hej.CreateShortcut($parancsikon)
$link.TargetPath = $Exe
$link.Save()
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep -Seconds 4
Save-Kepernyo 'parancsikon.png'

$folyamat = Start-Process -FilePath $Exe -ArgumentList '--gyoker', "`"$keptar`"" -PassThru
try {
  Start-Sleep -Seconds 12
  if ($folyamat.HasExited) { throw 'A program a képernyőkép előtt kilépett.' }
  Save-Kepernyo 'ablak.png'
} finally {
  if (-not $folyamat.HasExited) { $folyamat.Kill(); $folyamat.WaitForExit() }
  Remove-Item -LiteralPath $parancsikon -Force
}
