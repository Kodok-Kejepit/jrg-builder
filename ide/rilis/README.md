# JRG IDE++

Penyunting kode untuk [JRG](https://jrg-lang.org), JavaScript, Python, C, dan bahasa lain, di Android, Linux, macOS, dan Windows.
Ada terminal, Git, pemeriksa kesalahan, dan pembungkus proyek jadi APK.

Unduh dari [Releases](https://github.com/Olsyren/jrg-ide/releases/latest).

| sistem | berkas | membuka |
|---|---|---|
| Android 8 ke atas (arm64) | `...-android-arm64.apk` | pasang APK-nya |
| Linux x86_64 (Ubuntu 22.04, Debian 12, atau lebih baru) | `...-linux-....tar.gz` | bongkar, jalankan `./jrg-ide`; `./jrg-ide --menu` memasang ikonnya |
| macOS 11 ke atas | `...-macos-aarch64.tar.gz` (Apple Silicon) atau `...-macos-x86_64.tar.gz` (Intel) | bongkar, buka `JRG IDE++.app` |
| Windows 10/11 | `...-windows-....zip` | ekstrak semua, buka `JRG IDE++.cmd` |

Di komputer, IDE-nya terbuka di peramban yang sudah terpasang.

Terminal penuh di Windows butuh [Git for Windows](https://gitforwindows.org).

## Memeriksa unduhan

Paketnya tidak bersertifikat, jadi Windows dan macOS bisa menampilkan peringatan saat pertama dibuka. Cocokkan dulu
checksum-nya, baru izinkan: di Windows **More info > Run anyway**, di macOS **System Settings > Privacy & Security > Open Anyway**.

Untuk checksum, taruh `SHA256SUMS` di folder yang sama dengan unduhanmu.

```sh
sha256sum -c SHA256SUMS --ignore-missing          # Linux, Termux
shasum -a 256 -c SHA256SUMS --ignore-missing      # macOS
```

```powershell
Get-FileHash .\nama-berkas.zip -Algorithm SHA256  # Windows: bandingkan dengan barisnya di SHA256SUMS
```

Kalau tidak cocok, jangan dibuka; unduh ulang dari halaman Releases di atas. Checksum membuktikan berkasnya sama dengan yang ada di halaman
rilis ini, bukan pengganti sertifikat.

APK-nya ditandatangani kunci rilis JRG IDE++. Sidik SHA-256 sertifikatnya, untuk dicocokkan dengan `apksigner verify --print-certs`:
`f3cfc2fcb2876cf8bf8fdb21d1c359c6ae3c43ddfd88b754071520ff0c5d3a9c`.

## Lisensi

JRG IDE++ berlisensi MIT. APK Android membawa [proot](https://github.com/termux/proot) (GPL-2.0) dan talloc; versi, tambalan, dan cara
membangunnya ada di `proot/`.
