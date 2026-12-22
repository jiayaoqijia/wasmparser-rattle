# Scope of verification

The contracts use AnTT lists of natural numbers to model byte slices. The implementation runs on x86-64
Linux. The target assumptions include a 64-bit address space. The proofs rely on Rattle's checker,
compiler, standard library contracts and the target's execution assumptions. See the
[compiler threat model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md).

## Specification map

1. [Binary values](https://webassembly.github.io/spec/core/binary/values.html) motivate
   [read32](wasm_binary/specs/Lib.antt). Groups have weights 1, 128, 16384, 2097152 and 268435456.
   For signed values ending before byte five, the model extends the sign to 32 bits. The fifth byte accepts
   0 through 15 for unsigned values, or 0 through 7 and 120 through 127 for signed values. A successful read
   advances one through five bytes and stays within the supplied slice.
2. [Binary modules](https://webassembly.github.io/spec/core/binary/modules.html) motivate
   [event and next](wasmparser/specs/Lib.antt). The parser state records the phase, remaining function count
   and remaining byte budget. The exact contract covers both state and event. A body event removes one
   expected function and accounts for its length prefix and body bytes. A code section can finish only
   when the count and budget both reach zero. The payload range always lies within the input.
3. [Instruction encodings](https://webassembly.github.io/spec/core/binary/instructions.html) motivate the
   selected operator decoder. A successful read advances past the instruction. In
   [the i32 checker](operators/specs/Lib.antt) all values share one type, so stack height suffices.
   The loop invariant ties the remaining instruction stream and stack height to the initial decision and
   bounds the height by the byte cursor. Each iteration consumes at least one byte or returns.
4. [Module validation](validation/specs/Lib.antt) checks a restricted grammar. Index zero always denotes
   the one supported function type. Each encoded body is checked inside its own slice. The loop tracks
   the remaining bodies and requires the entire vector to be consumed.

## What the proofs do not establish

The specifications describe this implementation's supported subset. No theorem connects those definitions to
a mechanization of the WebAssembly specification or every behavior of Rust wasmparser. The
[comparison generator](tests/oracle/src/main.rs) and [replay program](tests/vector_test/src/main.rs) are Rust
test infrastructure. Their assertions, the pinned upstream implementation and file handling are outside the
functional proofs. Integer comparisons check upstream acceptance, decoded values and positions. The distinction
between a short and malformed integer is derived by the test generator from the available width on a rejected read.
Operator positions and immediate values come from upstream. The replay reads the opcode byte at the upstream
instruction start. Validation cases compare both the body and a complete module against the Rust validator.
Fragmentation traces compare event shapes and consumed ranges on valid modules.

No general equivalence under arbitrary rechunking, runtime bound, allocation guarantee or independent audit is claimed.
