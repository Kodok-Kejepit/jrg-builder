// Pembanding "lantai semantik": C dengan pemeriksaan luapan setara janji JRG (luapan = abort, bukan membungkus).
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static inline int64_t A(int64_t a,int64_t b){int64_t r; if(__builtin_add_overflow(a,b,&r)) abort(); return r;}
static inline int64_t S(int64_t a,int64_t b){int64_t r; if(__builtin_sub_overflow(a,b,&r)) abort(); return r;}
static inline int64_t M(int64_t a,int64_t b){int64_t r; if(__builtin_mul_overflow(a,b,&r)) abort(); return r;}

static int64_t fib(int64_t n) {
    if (n < 2) return n;
    return A(fib(S(n, 1)), fib(S(n, 2)));
}

static int64_t ack_lite(int64_t m, int64_t n) {
    if (m == 0) return A(n, 1);
    if (n == 0) return ack_lite(S(m, 1), 1);
    return ack_lite(S(m, 1), ack_lite(m, S(n, 1)));
}

static int64_t step_a(int64_t v) {
    return A(M(v, 3), 1);
}

static int64_t step_b(int64_t v) {
    return step_a(v) ^ (v >> 2);
}

static int64_t step_c(int64_t v) {
    return A(step_b(v), step_a(v >> 1));
}

static int64_t chain(int64_t v) {
    return step_c(step_b(step_a(v)));
}

int main(void) {
    const int64_t iterations = 20000000;
    int64_t acc = 0;

    for (int64_t i = 0; i < iterations; ++i) {
        acc = A(acc, chain(i)) % 1000000007;
    }

    acc = A(acc, fib(39));
    acc = A(acc, ack_lite(2, 8));

    printf("%" PRId64 "\n", acc);
    return 0;
}
