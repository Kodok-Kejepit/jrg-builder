// jaga_stack.c — penjaga stack untuk biner hasil `--emit-llvm`. Nol biaya per panggilan:
// stack yang habis ditangkap SEKALI lewat sinyal di stack cadangan, lalu dilaporkan.
// Kalimatnya di runtime (`jrg_panic_stack_habis`): WebAssembly dan `--bebas` melapor lewat pintu yang sama.
#if defined(__unix__) || defined(__APPLE__)
#include <signal.h>
#include <stdint.h>
#include <string.h>
#include <sys/resource.h>

void jrg_panic_stack_habis(void);
void jrg_tunda_buang(void);
int jrg_ko_di_stack(uintptr_t alamat);
int jrg_ko_selamatkan(void (*fn)(void));
int jrg_lega_di_segmen(uintptr_t alamat);
extern uintptr_t jrg_stack_tipis;

static char jrg_stack_cadangan[64 * 1024];
static uintptr_t jrg_stack_atas, jrg_stack_bawah;

// Situs panggilan runtime terakhir bukan tempatnya; yang disebut cuma panggilan rekursif yang masih hidup.
static void jrg_lapor_stack(void) { jrg_panic_stack_habis(); }

#if defined(JRG_BEBAS)
// Kernel `--bebas`: penangan page fault (`libc_mini.c`) melapor dari stack IST-nya, tanpa sinyal.
void jrg_bebas_lapor_stack(void) { jrg_lapor_stack(); }
#else

#if defined(__linux__) && (defined(__x86_64__) || defined(__aarch64__))
#include <ucontext.h>
// N3 (rencana-rilis-nol-overhead): panggilan rekursif tidak menulis `jrg_rekursi`; fungsinya duduk di seksi `jrgrek` dan
// `jrg_rek_fungsi` memetakan awal fungsi ke rekamannya. Semua weak: program tanpa rekursi (atau IR lama) tidak punya.
struct jrg_rek_entri { const void *fungsi; const void *rekaman; };
extern const struct jrg_rek_entri jrg_rek_fungsi[] __attribute__((weak));
extern const long jrg_rek_n __attribute__((weak));
extern const char __start_jrgrek[] __attribute__((weak));
extern const char __stop_jrgrek[] __attribute__((weak));
extern const void *volatile jrg_rekursi;

static const void *jrg_rek_dari_alamat(uintptr_t a) {
    if (!&jrg_rek_n || !__start_jrgrek || a < (uintptr_t)__start_jrgrek || a >= (uintptr_t)__stop_jrgrek) return 0;
    const void *rek = 0;
    uintptr_t awal = 0;
    for (long i = 0; i < jrg_rek_n; i++) {
        uintptr_t f = (uintptr_t)jrg_rek_fungsi[i].fungsi;
        if (f <= a && f >= awal) { awal = f; rek = jrg_rek_fungsi[i].rekaman; }
    }
    return rek;
}

// Alamat instruksi yang meluap, lalu (aarch64) register kembali, lalu kata-kata stack di atas halaman penjaga — alamat
// kembali pertama yang jatuh di `jrgrek` menunjuk fungsi rekursif yang masih hidup.
static void jrg_rek_dari_konteks(void *konteks, uintptr_t gagal) {
    if (jrg_rekursi || !&jrg_rek_n) return;
    ucontext_t *uc = (ucontext_t *)konteks;
#if defined(__x86_64__)
    // Indeks glibc/musl `REG_RIP` = 16, `REG_RSP` = 15: berkas ini digabung sesudah `primitif.c`, jadi `_GNU_SOURCE` terlambat.
    uintptr_t pc = (uintptr_t)uc->uc_mcontext.gregs[16], sp = (uintptr_t)uc->uc_mcontext.gregs[15], lr = 0;
#else
    uintptr_t pc = (uintptr_t)uc->uc_mcontext.pc, sp = (uintptr_t)uc->uc_mcontext.sp, lr = (uintptr_t)uc->uc_mcontext.regs[30];
#endif
    const void *rek = jrg_rek_dari_alamat(pc);
    if (!rek && lr) rek = jrg_rek_dari_alamat(lr);
    uintptr_t mulai = (gagal & ~(uintptr_t)4095) + 4096;
    if (sp > mulai) mulai = sp;
    mulai = (mulai + 7) & ~(uintptr_t)7;
    // 8 KiB di atas halaman penjaga selalu masih di stack yang sama (goroutine 1 MiB, segmen lega 64 MiB, utama ≥ 8 MiB).
    for (uintptr_t p = mulai; !rek && p < mulai + 8192; p += 8) rek = jrg_rek_dari_alamat(*(const uintptr_t *)p);
    if (rek) jrg_rekursi = rek;
}
#else
static void jrg_rek_dari_konteks(void *konteks, uintptr_t gagal) { (void)konteks; (void)gagal; }
#endif

static void jrg_tangani_stack(int sinyal, siginfo_t *info, void *konteks) {
    uintptr_t alamat = (uintptr_t)info->si_addr;
    // Cuma galat di wilayah stack (plus halaman penjaganya) yang berarti stack habis.
    if ((alamat < jrg_stack_atas && alamat >= jrg_stack_bawah) || jrg_ko_di_stack(alamat) || jrg_lega_di_segmen(alamat)) {
        jrg_rek_dari_konteks(konteks, alamat);
        // Di stack baru `defer` jalan dan goroutine bisa berhenti sendirian; kalau stack
        // penyelamatnya pun habis, laporkan dari sini tanpa menjalankan sisanya.
        jrg_ko_selamatkan(jrg_lapor_stack);
        jrg_tunda_buang();
        jrg_panic_stack_habis();
    }
    // Selain itu bukan urusan penjaga ini: kembalikan perilaku bawaan dan biarkan terulang.
    signal(sinyal, SIG_DFL);
}

__attribute__((constructor)) static void jrg_pasang_jaga_stack(void) {
    char penanda;
    struct rlimit batas;
    uintptr_t besar = (uintptr_t)8 << 20;
    if (getrlimit(RLIMIT_STACK, &batas) == 0 && batas.rlim_cur != RLIM_INFINITY) {
        besar = (uintptr_t)batas.rlim_cur;
    } else {
        besar = (uintptr_t)1 << 30;
    }
    // Atas dibulatkan longgar (argumen dan lingkungan ada di atas penanda); bawah diberi
    // kelonggaran satu megabyte untuk halaman penjaga dan bingkai yang melompatinya.
    jrg_stack_atas = (uintptr_t)&penanda + ((uintptr_t)1 << 20);
    uintptr_t turun = besar + ((uintptr_t)1 << 20);
    jrg_stack_bawah = (uintptr_t)&penanda > turun ? (uintptr_t)&penanda - turun : 0;
    // Stack lega: sisakan 256 KiB di atas batas rlimit sebelum penjelajah nilai pindah ke segmen baru.
    if ((uintptr_t)&penanda > besar + ((uintptr_t)512 << 10)) jrg_stack_tipis = (uintptr_t)&penanda - besar + ((uintptr_t)256 << 10);

    stack_t cadangan;
    memset(&cadangan, 0, sizeof cadangan);
    cadangan.ss_sp = jrg_stack_cadangan;
    cadangan.ss_size = sizeof jrg_stack_cadangan;
    if (sigaltstack(&cadangan, 0) != 0) return;

    struct sigaction aksi;
    memset(&aksi, 0, sizeof aksi);
    aksi.sa_sigaction = jrg_tangani_stack;
    aksi.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&aksi.sa_mask);
    sigaction(SIGSEGV, &aksi, 0);
    sigaction(SIGBUS, &aksi, 0);
}
#endif  // JRG_BEBAS
#endif
