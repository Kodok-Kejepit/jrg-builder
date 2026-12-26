# Pemasang JRG untuk Windows:
#   irm https://raw.githubusercontent.com/Olsyren/jrg/main/rilis/pasang.ps1 | iex
# Pengaturan lewat variabel lingkungan: JRG_VERSI (bawaan: terbaru), JRG_KE (folder biner), JRG_SUMBER.
& {
    $ErrorActionPreference = 'Stop'
    $repo = if ($env:JRG_REPO) { $env:JRG_REPO } else { 'Olsyren/jrg' }
    $sumber = if ($env:JRG_SUMBER) { $env:JRG_SUMBER } else { "https://github.com/$repo/releases" }
    $ke = if ($env:JRG_KE) { $env:JRG_KE } else { Join-Path $env:LOCALAPPDATA 'Programs\jrg\bin' }
    $plat = 'windows-x86_64'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor 3072
    $kerja = Join-Path ([IO.Path]::GetTempPath()) ('jrg-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $kerja | Out-Null
    $web = New-Object Net.WebClient
    try {
        $dasar = if ($env:JRG_VERSI) { "$sumber/download/v$($env:JRG_VERSI)" } else { "$sumber/latest/download" }
        Write-Output '-> mengambil manifes'
        try { $web.DownloadFile("$dasar/manifes.json", "$kerja\manifes.json") }
        catch { throw "manifes tidak bisa diambil dari $dasar/manifes.json" }
        $manifes = Get-Content -Raw -LiteralPath "$kerja\manifes.json" | ConvertFrom-Json
        $berkas = $manifes.berkas | Where-Object { $_.platform -eq $plat } | Select-Object -First 1
        if (-not $berkas) { throw "manifes tidak memuat berkas untuk $plat. Yang ada: $($manifes.berkas.platform -join ', ')" }
        if ($berkas.nama -notmatch '^[A-Za-z0-9._-]+\.zip$') { throw "nama berkas di manifes tidak wajar: $($berkas.nama)" }

        Write-Output "-> mengunduh $($berkas.nama)"
        $zip = Join-Path $kerja $berkas.nama
        $web.DownloadFile("$dasar/$($berkas.nama)", $zip)
        $nyata = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash
        if ($nyata -ne $berkas.sha256) { throw "CHECKSUM TIDAK COCOK, pemasangan dibatalkan. manifes: $($berkas.sha256), berkas: $nyata" }
        Write-Output '-> sha256 cocok'

        Expand-Archive -LiteralPath $zip -DestinationPath "$kerja\isi"
        $isi = (Get-ChildItem -LiteralPath "$kerja\isi" -Directory | Select-Object -First 1).FullName
        New-Item -ItemType Directory -Force -Path $ke | Out-Null
        $ke = (Resolve-Path -LiteralPath $ke).Path
        foreach ($b in 'jrgc.exe', 'jrgm.exe') { Copy-Item -LiteralPath "$isi\$b" -Destination $ke -Force }
        $pustaka = Join-Path (Split-Path -Parent $ke) 'lib\jrg'
        if (Test-Path -LiteralPath "$isi\jrgrt.lib") {
            New-Item -ItemType Directory -Force -Path $pustaka | Out-Null
            Copy-Item -LiteralPath "$isi\jrgrt.lib" -Destination $pustaka -Force
        }

        # PATH dibaca mentah, supaya %VARIABEL% milik pemakai di dalamnya tidak ikut terurai.
        $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
        $lama = [string]$k.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        if (($lama -split ';') -notcontains $ke) {
            $k.SetValue('Path', (@($lama.TrimEnd(';'), $ke) | Where-Object { $_ }) -join ';', 'ExpandString')
            # Menghapus variabel yang tidak ada membuat Windows mengumumkan PATH baru ke program lain.
            [Environment]::SetEnvironmentVariable('JRG_PASANG', $null, 'User')
            $env:Path = "$env:Path;$ke"
        }
        $k.Close()

        # Lewat blok skrip, bukan berkasnya: kebijakan bawaan Windows menolak berkas .ps1.
        if (Test-Path -LiteralPath "$isi\ikon\pasang.ps1") {
            & ([scriptblock]::Create((Get-Content -Raw -LiteralPath "$isi\ikon\pasang.ps1"))) -Asal "$isi\ikon" -Ke $pustaka
        }
        Write-Output ''
        Write-Output "JRG $($manifes.versi) terpasang di $ke"
        Write-Output 'Buka jendela terminal baru, lalu coba:  jrgc --version   dan   jrgc   (REPL)'
    } finally {
        $web.Dispose()
        Remove-Item -Recurse -Force -LiteralPath $kerja
    }
}
