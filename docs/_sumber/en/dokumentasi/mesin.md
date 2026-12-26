---
judul: Six engines
ringkas: The interpreter, the bytecode VM, the JIT, native LLVM, WebAssembly, and a kernel with no operating system, and how they are all kept in agreement.
---
All six engines share the same front end (lexer and parser), so their syntax and syntax-error messages are identical.
They differ in how a program is run.

| Command | Engine |
|---|---|
| `jrgc f.jrg` | **Interpreter**: walks the syntax tree directly. For trying things and scripts. |
| `jrgc f.jrg --vm` | **VM**: translates to bytecode, then runs it. For programs that need more speed. |
| `jrgc f.jrg --jit` | **JIT**: a VM that compiles the hot parts to machine code while running. For heavy loops. |
| `jrgc f.jrg --emit-llvm` | **LLVM native**: translates to LLVM IR, which `clang` compiles to machine code. For finished programs, standalone binaries, and canvas APKs. |
| `jrgc f.jrg --emit-wasm` | **WebAssembly**: the same LLVM IR, compiled to a WASI module that Node runs. |
| `jrgc f.jrg --bebas` | **No OS**: the same LLVM IR, built into an x86_64 kernel that boots by itself. |

The interpreter, the VM, and the JIT run the whole language, and their goroutines are OS threads. The three engines
that go through LLVM share one code generator; they do not accept the whole library yet, and their goroutines are
coroutines on one thread.

## One program, one meaning

A program that runs on two engines must print exactly the same output, including its error messages, their column,
and the moment the error happens. When two engines answer differently, one of them is broken and gets fixed; it is
never left as "an implementation difference".

This is guarded by tables of programs that are run on several engines at once, with their output compared:

| Table | Contents | Count |
|---|---|---|
| interpreter = VM | programs whose output must be identical | 705 |
| rejected by both | programs both engines must reject with the right message | 469 |
| interpreter = LLVM | programs whose output must be identical | 719 |
| same failure | programs that must fail at run time with the same message on LLVM | 322 |
| not yet on LLVM | programs LLVM refuses with a clear reason | 36 |
| interpreter = no OS | programs booted in QEMU that must answer the same | 21 |
| conformance | complete semantic test files, on every engine except no OS | 11 of 11 |

These figures are from 26 December 2026; the whole test suite holds 1083 tests. One difference in answers is
known: `arr::sum` over an empty `[]float` gives `0` in the interpreter and `0.0` on LLVM.

## Interpreter

The default engine. It starts fastest, and its error messages carry a call trace. Goroutines here are real
operating-system threads.

## VM

The program is first translated into compact bytecode instructions, then run. For heavy loops and function calls, the
VM is much faster than the interpreter. Its errors point at exactly the same line and column.

## JIT

`--jit` runs the program on the VM while recording which parts run often. Hot functions and loops are compiled to
machine code mid-run, including ones that hold structs, enums, arrays, and text. When machine code meets a case
outside its guess (a 64-bit overflow, a type that changes), it hands the rest to the VM at exactly that instruction,
so its answers and error messages are exactly those of `--vm`.

`JRG_JIT_LOG=ringkas` reports the functions compiled, the ones refused and why, and how many times machine code
handed back to the VM.

## LLVM native

Since 0.6.5 this is JRG's main engine: further development is focused here, and the other engines will follow it.
`--emit-llvm` produces a standalone native program. For number crunching and function calls, its speed is on a par
with C (see [Benchmarks](benchmark.html)).

Worth knowing:

- Integers here are 64-bit, not 128. Overflow is still checked, and a number that does not fit is refused, naming
  `i128`. Selectable widths (`i32`, `i64`, `i128`) are being prepared.
- Concurrency runs as coroutines on one thread: `spawn`, channels, and `select` work, but not in parallel. A deadlock
  is reported, not left hanging.
- Unsupported features are refused at compile time with their reason, never producing a wrong program. The list is in
  [Not done yet](batasan.html#backend-llvm).

## WebAssembly

`--emit-wasm` compiles a JRG program into a WebAssembly (WASI) module and runs it with Node. It goes through the same
LLVM IR as the native backend, so it inherits that backend's meaning and optimisations. This engine is still young: it
needs `node`, `clang`, and wasi-sdk, and `jrgc` names whatever is missing. Figures are in [Benchmark](benchmark.html).

This is different from the [Practice](../index.html) engine on this site, which runs the JRG bytecode VM compiled to
WebAssembly, and from `wasm::`, which runs *other people's* `.wasm` modules from JRG.

## A kernel with no operating system (`--bebas`)

`jrgc f.jrg --bebas` builds a JRG program into an x86_64 kernel that boots with no operating system, using the same
codegen as `--emit-llvm` on top of JRG's own small C library. Run it in QEMU, or write a UEFI image to a USB stick with
`--img jrg.img`. `--layar` opens a screen console, `--berkas DIR` embeds that folder as a RAM file system read and
written by `fs::`, and `tok()` reads a PS/2 or USB keyboard. `asli::` reaches ports, memory, MSRs, interrupts, page
tables and the screen; on other engines `asli::` is refused with one sentence.
