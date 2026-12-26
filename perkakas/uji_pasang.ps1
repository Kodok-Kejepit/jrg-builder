# Menguji rilis/pasang.ps1 dan ikon .jrg di Windows terhadap rilis PALSU di berkas lokal.
# Pakai: powershell -File perkakas\uji_pasang.ps1 [folder untuk gambar ikon]
param([string]$Gambar = '')
$ErrorActionPreference = 'Stop'
$akar = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$kerja = Join-Path ([IO.Path]::GetTempPath()) ('uji-jrg-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path "$kerja\rel\latest\download", "$kerja\jrg-9.9.9-windows-x86_64" | Out-Null
$script:gagal = 0
function Lapor($baik, $apa) { if ($baik) { "  ok   $apa" } else { "  GAGAL $apa"; $script:gagal++ } }

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class IkonBerkas {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Info { public IntPtr ikon; public int nomor; public uint sifat;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string nama; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string jenis; }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SHGetFileInfo(string p, uint a, ref Info i, uint n, uint f);
    public static Bitmap Ambil(string p) { var i = new Info(); SHGetFileInfo(p, 0, ref i, (uint)Marshal.SizeOf(i), 0x100); return Icon.FromHandle(i.ikon).ToBitmap(); }
    // Bagian piksel terlihat yang oranye, warna logo .jrg.
    public static double Oranye(Bitmap b) { int o = 0, n = 0;
        for (int x = 0; x < b.Width; x++) for (int y = 0; y < b.Height; y++) { var c = b.GetPixel(x, y); if (c.A < 128) continue; n++;
            if (c.R > 150 && c.R > c.G + 40 && c.G > c.B) o++; }
        return n == 0 ? 0 : (double)o / n; }
}
'@
function Ikon($nama) {
    # Nama baru tiap kali: tembolok ikon Explorer dikunci per berkas.
    $p = Join-Path $kerja ([guid]::NewGuid().ToString('N') + $nama); Set-Content -LiteralPath $p 'x'
    $b = [IkonBerkas]::Ambil($p)
    if ($Gambar) { New-Item -ItemType Directory -Force -Path $Gambar | Out-Null; $b.Save((Join-Path $Gambar ("$(Get-Random)$nama.png"))) }
    [IkonBerkas]::Oranye($b)
}
function Pasang {
    # Kegagalan yang disengaja menulis ke stderr, dan `Stop` menganggap itu galat skrip ini.
    $ErrorActionPreference = 'Continue'
    powershell -NoProfile -ExecutionPolicy Restricted -Command "Get-Content -Raw '$akar\rilis\pasang.ps1' | Invoke-Expression" 2>&1 | Out-String
}

$isi = "$kerja\jrg-9.9.9-windows-x86_64"
foreach ($b in 'jrgc.exe', 'jrgm.exe') { Copy-Item "$env:SystemRoot\System32\where.exe" "$isi\$b" }
Set-Content "$isi\jrgrt.lib" 'runtime tiruan'
Copy-Item -Recurse "$akar\rilis\ikon" $isi
$zip = "$kerja\rel\latest\download\jrg-9.9.9-windows-x86_64.zip"
Compress-Archive -Path $isi -DestinationPath $zip
function Manifes($sha) {
    @{ skema = 1; versi = '9.9.9'; berkas = @(@{ platform = 'windows-x86_64'; nama = 'jrg-9.9.9-windows-x86_64.zip'; sha256 = $sha; ukuran = (Get-Item $zip).Length; isi = @('jrgc', 'jrgm') }) } |
        ConvertTo-Json -Depth 5 | Set-Content "$kerja\rel\latest\download\manifes.json"
}
$env:JRG_SUMBER = 'file:///' + ("$kerja\rel" -replace '\\', '/')
$env:JRG_KE = "$kerja\pasang\bin"
$kunciPath = 'HKCU:\Environment'
$pathLama = (Get-Item $kunciPath).GetValue('Path', '', 'DoNotExpandEnvironmentNames')
$sha = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
try {
    Lapor ((Ikon '.jrg') -lt 0.2) 'sebelum dipasang, .jrg belum berikon JRG'

    Manifes ('0' * 64); $k = Pasang
    Lapor ($k -match 'CHECKSUM TIDAK COCOK' -and -not (Test-Path $env:JRG_KE)) 'menolak arsip yang checksumnya beda, nol berkas mendarat'

    Manifes $sha; $k = Pasang; $k
    Lapor ((Test-Path "$env:JRG_KE\jrgc.exe") -and (Test-Path "$env:JRG_KE\jrgm.exe") -and (Test-Path "$kerja\pasang\lib\jrg\jrgrt.lib")) 'memasang jrgc, jrgm, dan pustakanya'
    $p = (Get-Item $kunciPath).GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    Lapor (($p -split ';') -contains $env:JRG_KE -and $p.StartsWith($pathLama.TrimEnd(';'))) 'PATH pemakai ditambah, isi lamanya utuh'
    Lapor ((Ikon '.jrg') -gt 0.8) 'berkas .jrg memakai logo JRG'
    Lapor ((Ikon '.toml') -lt 0.2) '.toml milik program lain tidak ikut berubah'

    $null = Pasang
    $p2 = (Get-Item $kunciPath).GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    Lapor ($p2 -eq $p) 'memasang ulang tidak menggandakan PATH'

    powershell -NoProfile -ExecutionPolicy Bypass -File "$akar\rilis\ikon\pasang.ps1" -Copot -Ke "$kerja\pasang\lib\jrg"
    Lapor ((Ikon '.jrg') -lt 0.2 -and -not (Test-Path 'HKCU:\Software\Classes\.jrg')) '-Copot mencabut ikonnya'

    New-Item 'HKCU:\Software\Classes\.jrg' -Value 'Program.Lain' | Out-Null
    $k = powershell -NoProfile -ExecutionPolicy Bypass -File "$akar\rilis\ikon\pasang.ps1" -Ke "$kerja\pasang\lib\jrg" | Out-String
    Lapor ($k -match 'dilewati' -and (Get-Item 'HKCU:\Software\Classes\.jrg').GetValue('') -eq 'Program.Lain') 'asosiasi milik program lain tidak direbut'
} finally {
    Set-ItemProperty $kunciPath -Name Path -Value $pathLama -Type ExpandString
    Remove-Item -Recurse -Force 'HKCU:\Software\Classes\.jrg', 'HKCU:\Software\Classes\JRG.Berkas' -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $kerja -ErrorAction SilentlyContinue
}
''
if ($script:gagal) { "pemasang Windows: $($script:gagal) pemeriksaan GAGAL"; exit 1 }
'pemasang Windows: semuanya lulus'
