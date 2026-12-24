// Pembanding "lantai semantik": C dengan pemeriksaan indeks (negatif dari belakang, di luar batas = abort) dan luapan setara JRG.
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

#define N 2000
#define ROUNDS 3000
#include <stdlib.h>
static inline int64_t A(int64_t a,int64_t b){int64_t r; if(__builtin_add_overflow(a,b,&r)) abort(); return r;}
static inline int64_t S(int64_t a,int64_t b){int64_t r; if(__builtin_sub_overflow(a,b,&r)) abort(); return r;}
static inline int64_t M(int64_t a,int64_t b){int64_t r; if(__builtin_mul_overflow(a,b,&r)) abort(); return r;}
static inline int64_t IX(int64_t i){ int64_t j = i < 0 ? i + N : i; if ((uint64_t)j >= (uint64_t)N) abort(); return j; }

int main(void) {
    const int64_t last = N - 1;
    uint64_t hash = UINT64_C(1469598103934665603);
    uint64_t seed = UINT64_C(88172645463325252);
    int any_failed = 0;
    static int64_t data[N];

    for (int64_t r = 0; r < ROUNDS; ++r) {
        for (int64_t i = 0; i < N; ++i) {
            seed = seed * UINT64_C(6364136223846793005) + UINT64_C(1442695040888963407);
            data[IX(i)] = (int64_t)(seed >> 1);
        }

        /* ---- build heap ---- */
        for (int64_t start = (N - 2) / 2; start >= 0; start = S(start, 1)) {
            int64_t root = start;
            for (;;) {
                int64_t child = A(M(root, 2), 1);
                if (child > last) break;
                if (A(child, 1) <= last) {
                    if (data[IX(child)] < data[IX(A(child, 1))]) child = A(child, 1);
                }
                if (data[IX(root)] < data[IX(child)]) {
                    int64_t tmp = data[IX(root)];
                    data[IX(root)] = data[IX(child)];
                    data[IX(child)] = tmp;
                    root = child;
                } else {
                    break;
                }
            }
        }

        /* ---- drain heap ---- */
        for (int64_t end = last; end > 0;) {
            int64_t tmp0 = data[IX(0)];
            data[IX(0)] = data[IX(end)];
            data[IX(end)] = tmp0;
            end = S(end, 1);

            int64_t root = 0;
            for (;;) {
                int64_t child = A(M(root, 2), 1);
                if (child > end) break;
                if (A(child, 1) <= end) {
                    if (data[IX(child)] < data[IX(A(child, 1))]) child = A(child, 1);
                }
                if (data[IX(root)] < data[IX(child)]) {
                    int64_t tmp = data[IX(root)];
                    data[IX(root)] = data[IX(child)];
                    data[IX(child)] = tmp;
                    root = child;
                } else {
                    break;
                }
            }
        }

        int64_t prev = data[IX(0)];
        for (int64_t i = 0; i < N; ++i) {
            if (data[IX(i)] < prev) any_failed = 1;
            prev = data[IX(i)];
            hash = (hash ^ (uint64_t)data[IX(i)]) * UINT64_C(11400714819323198485);
        }
    }

    if (any_failed) {
        printf("SORT_FAILED\n");
    } else {
        printf("%" PRIu64 "\n", hash);
    }
    return 0;
}
