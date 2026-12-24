// jrg-pty.exe <kolom> <baris> <program> [argumen...]: menjalankan program di dalam ConPTY (Windows 10 1809 ke atas) untuk src/terminal.jrg.
// stdin per baris: `t <base64>` ketikan, `u <kolom> <baris>` ukuran baru; stdin tertutup = sesi ditutup. stdout: keluaran terminal mentah.
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using Microsoft.Win32.SafeHandles;

static class JrgPty {
    [StructLayout(LayoutKind.Sequential)] struct Ukuran { public short X, Y; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Mulai {
        public int cb; public IntPtr r1, desktop, judul; public int x, y, lx, ly, cx, cy, warna, tanda; public short tampil, r2; public IntPtr r3, masuk, keluar, galat;
    }
    [StructLayout(LayoutKind.Sequential)] struct MulaiEx { public Mulai dasar; public IntPtr sifat; }
    [StructLayout(LayoutKind.Sequential)] struct Proses { public IntPtr proses, utas; public int pid, tid; }

    [DllImport("kernel32.dll", SetLastError = true)] static extern bool CreatePipe(out SafeFileHandle baca, out SafeFileHandle tulis, IntPtr sifat, int besar);
    [DllImport("kernel32.dll")] static extern int CreatePseudoConsole(Ukuran u, SafeFileHandle masuk, SafeFileHandle keluar, uint tanda, out IntPtr pc);
    [DllImport("kernel32.dll")] static extern int ResizePseudoConsole(IntPtr pc, Ukuran u);
    [DllImport("kernel32.dll")] static extern void ClosePseudoConsole(IntPtr pc);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool InitializeProcThreadAttributeList(IntPtr d, int n, int tanda, ref IntPtr besar);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool UpdateProcThreadAttribute(IntPtr d, uint tanda, IntPtr jenis, IntPtr nilai, IntPtr besar, IntPtr a, IntPtr b);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool CreateProcessW(string app, StringBuilder baris, IntPtr a, IntPtr b, bool waris, uint tanda, IntPtr env, string dir, ref MulaiEx m, out Proses p);
    [DllImport("kernel32.dll")] static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out int kode);

    static Ukuran Jadi(string k, string b) { return new Ukuran { X = short.Parse(k), Y = short.Parse(b) }; }

    // Aturan kutip CommandLineToArgvW: `\` cuma berarti di depan tanda kutip.
    static string Kutip(string s) {
        var t = new StringBuilder("\""); int garis = 0;
        foreach (char c in s) {
            if (c == '\\') { garis++; continue; }
            if (c == '"') t.Append('\\', garis * 2 + 1); else t.Append('\\', garis);
            garis = 0; t.Append(c);
        }
        return t.Append('\\', garis * 2).Append('"').ToString();
    }

    static int Main(string[] arg) {
        if (arg.Length < 3) { Console.Error.WriteLine("pakai: jrg-pty <kolom> <baris> <program> [argumen...]"); return 2; }
        SafeFileHandle masukBaca, masukTulis, keluarBaca, keluarTulis; IntPtr pc;
        if (!CreatePipe(out masukBaca, out masukTulis, IntPtr.Zero, 0) || !CreatePipe(out keluarBaca, out keluarTulis, IntPtr.Zero, 0)) { Console.Error.WriteLine("jrg-pty: pipa tidak bisa dibuat"); return 1; }
        int hr = CreatePseudoConsole(Jadi(arg[0], arg[1]), masukBaca, keluarTulis, 0, out pc);
        if (hr != 0) { Console.Error.WriteLine("jrg-pty: ConPTY gagal (0x" + hr.ToString("x") + ")"); return 1; }
        masukBaca.Dispose(); keluarTulis.Dispose();

        IntPtr besar = IntPtr.Zero;
        InitializeProcThreadAttributeList(IntPtr.Zero, 1, 0, ref besar);
        var m = new MulaiEx(); m.dasar.cb = Marshal.SizeOf(typeof(MulaiEx)); m.sifat = Marshal.AllocHGlobal(besar);
        // STARTF_USESTDHANDLES dengan pegangan kosong: tanpa ini anak mewarisi pipa kita, bukan terminalnya.
        m.dasar.tanda = 0x100;
        if (!InitializeProcThreadAttributeList(m.sifat, 1, 0, ref besar) ||
            !UpdateProcThreadAttribute(m.sifat, 0, (IntPtr)0x20016, pc, (IntPtr)IntPtr.Size, IntPtr.Zero, IntPtr.Zero)) { Console.Error.WriteLine("jrg-pty: atribut proses gagal"); return 1; }
        var baris = new StringBuilder();
        for (int i = 2; i < arg.Length; i++) { if (i > 2) baris.Append(' '); baris.Append(Kutip(arg[i])); }
        Proses p;
        if (!CreateProcessW(null, baris, IntPtr.Zero, IntPtr.Zero, false, 0x80000, IntPtr.Zero, null, ref m, out p)) {
            Console.Error.WriteLine("jrg-pty: " + arg[2] + " tidak bisa dijalankan (galat " + Marshal.GetLastWin32Error() + ")"); return 1;
        }

        var pompa = new Thread(() => {
            var ke = Console.OpenStandardOutput(); var b = new byte[16384];
            try { using (var dari = new FileStream(keluarBaca, FileAccess.Read, 1)) { int n; while ((n = dari.Read(b, 0, b.Length)) > 0) { ke.Write(b, 0, n); ke.Flush(); } } } catch (IOException) { }
        });
        pompa.Start();
        object kunci = new object(); bool tutup = false;
        var masuk = new Thread(() => {
            using (var ke = new FileStream(masukTulis, FileAccess.Write, 1)) using (var dari = new StreamReader(Console.OpenStandardInput(), Encoding.ASCII)) {
                string s;
                while ((s = dari.ReadLine()) != null) {
                    var k = s.Split(' ');
                    try {
                        if (k[0] == "t" && k.Length == 2) { var b = Convert.FromBase64String(k[1]); ke.Write(b, 0, b.Length); ke.Flush(); }
                        else if (k[0] == "u" && k.Length == 3) lock (kunci) { if (!tutup) ResizePseudoConsole(pc, Jadi(k[1], k[2])); }
                    } catch (FormatException) { } catch (IOException) { break; }
                }
            }
            lock (kunci) { if (!tutup) { tutup = true; ClosePseudoConsole(pc); } }
        });
        masuk.IsBackground = true; masuk.Start();

        WaitForSingleObject(p.proses, 0xffffffff);
        int kode; GetExitCodeProcess(p.proses, out kode);
        // Menutup ConPTY menguras sisa keluarannya; pompa harus masih membaca selagi itu.
        lock (kunci) { if (!tutup) { tutup = true; ClosePseudoConsole(pc); } }
        pompa.Join(3000);
        return kode;
    }
}
