# Ikon berkas .jrg di Explorer, untuk pemakai ini saja (HKCU, tanpa hak administrator).
# Pakai: powershell -ExecutionPolicy Bypass -File pasang.ps1 [-Copot] [-Ke folder]
param([string]$Asal = $PSScriptRoot, [string]$Ke = (Join-Path $env:LOCALAPPDATA 'Programs\jrg\lib\jrg'), [switch]$Copot)
$ErrorActionPreference = 'Stop'
$akar = [Microsoft.Win32.Registry]::CurrentUser
$jenis = 'JRG.Berkas'
$k = $akar.OpenSubKey('Software\Classes\.jrg')
$pemilik = ''
if ($k) { $pemilik = [string]$k.GetValue(''); $k.Close() }
if ($pemilik -and $pemilik -ne $jenis) {
    Write-Output "ikon berkas dilewati: .jrg sudah dipegang $pemilik"
    return
}
$ico = Join-Path $Ke 'jrg.ico'
if ($Copot) {
    $akar.DeleteSubKeyTree("Software\Classes\$jenis", $false)
    if ($pemilik) { $akar.DeleteSubKeyTree('Software\Classes\.jrg', $false) }
    if (Test-Path -LiteralPath $ico) { Remove-Item -LiteralPath $ico }
    Write-Output 'ikon berkas .jrg dicabut'
} else {
    New-Item -ItemType Directory -Force -Path $Ke | Out-Null
    Copy-Item -LiteralPath (Join-Path $Asal 'jrg.ico') -Destination $ico -Force
    $k = $akar.CreateSubKey('Software\Classes\.jrg')
    $k.SetValue('', $jenis); $k.SetValue('Content Type', 'text/plain'); $k.SetValue('PerceivedType', 'text'); $k.Close()
    $k = $akar.CreateSubKey("Software\Classes\$jenis"); $k.SetValue('', 'JRG'); $k.Close()
    $k = $akar.CreateSubKey("Software\Classes\$jenis\DefaultIcon"); $k.SetValue('', "`"$ico`""); $k.Close()
    Write-Output 'ikon berkas .jrg terpasang'
}
# Explorer menyimpan ikon lama sampai diberi tahu bahwa asosiasi berubah.
if (-not ('Jrg.Cangkang' -as [type])) {
    Add-Type -Namespace Jrg -Name Cangkang -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int apa, uint cara, System.IntPtr a, System.IntPtr b);'
}
[Jrg.Cangkang]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
