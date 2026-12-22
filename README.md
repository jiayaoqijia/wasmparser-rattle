# wasmparser-rattle

<img src="docs/logo.svg" width="88" alt="Section reader">

**Partial, private research port.** This reads WebAssembly core module envelopes, individual function bodies
and selected operators. Module validation covers only a straight-line i32 fragment. Most section contents remain
opaque. No component support. Unaudited and unsuitable for production.

The upstream reference is [wasmparser 0.264.0](https://crates.io/crates/wasmparser/0.264.0).
The public APIs below are specific to this port.

## Incremental parsing

Create one `wasmparser::Parser::new()` per module. Call `parse(&mut self, xs, eof)` with the unread suffix and
a flag indicating whether the whole input has arrived. The output tuple is
`(kind, section_id, start, consumed, function_count, code_bytes_remaining)`.
Offsets are relative to this call. A payload occupies `xs[start..consumed]`.

| Kind | Meaning | Caller action |
|---|---|---|
| 0 | Need more data | Keep the whole suffix and append more bytes. |
| 1 | Malformed or truncated | Stop parsing. The failed call leaves the parser unchanged. |
| 2 | Version | The core version 1 header consumed eight bytes. |
| 3 | Ordinary section | Read the payload as bytes. The section ID and encoded length precede it. |
| 4 | Code section start | The payload contains the encoded count. Record the count and remaining byte budget. |
| 5 | Function body | Read the local declarations and instructions inside this body, excluding its encoded length. |
| 6 | End | Finish. Further calls return an error. |

For events 2 through 5, remove exactly `consumed` bytes before calling again. A code section need not be buffered
in full. The parser waits for one complete body at a time. A caller must impose a buffer limit.

```mermaid
stateDiagram-v2
    [*] --> Header
    Header --> Sections: magic and version
    Sections --> Sections: ordinary payload
    Sections --> Bodies: code count and byte budget
    Bodies --> Bodies: one length and body
    Bodies --> Sections: count and budget exhausted
    Sections --> [*]: EOF
```

## Other APIs

- `wasm_binary::read32(xs, i, signed)` returns a status, 32 bits and the first unread index. Status 0 means
  incomplete, 1 malformed and 2 complete. Signed values use two's complement. The number reader accepts padded
  encodings within five bytes. `number` simplifies incomplete and malformed inputs to `None`.
  `block` returns the range of an unsigned length-prefixed byte string.
- `operators::read(xs, i)` yields an opcode, immediate bits and the next index. It handles `i32.const`,
  local, global and table access, direct calls, `br`, `br_if`, selected control and stack operators, and scalar
  opcodes 0x45 through 0xc4. A missing immediate value is represented by zero for operand-free instructions.
  Unknown or truncated instructions return `None`. This reader does no control-context or type checking.
- `operators::validate_i32(body, arity)` expects zero local declaration groups. The parameters are all i32.
  It checks local indices, i32 constants, nop, drop, select, i32 comparisons and arithmetic through rotations.
  The final instruction must be `end`, with one i32 result and no trailing bytes.
- `validation::validate(module)` requires exactly a type section, a function section and a code section.
  One function type has zero through 127 i32 parameters and one i32 result. The type count, parameter count,
  result count and zero type indices must each use a single byte. The function and body counts must agree.
  Every body must pass the preceding validator. A valid module outside this profile can return false.

## Proofs and tests

Every library uses total Rattle contracts. These establish behavior relative to executable AnTT definitions.
Agreement with upstream and the WebAssembly standard is tested on the listed fixtures. See [SOUNDNESS.md](SOUNDNESS.md).

| Area | Machine-checked behavior | Comparison with Rust |
|---|---|---|
| [Integer reader](wasm_binary/specs/Lib.antt) | Exact result, fifth-byte restrictions, progress and bounds | 7,680 inputs |
| [Parser](wasmparser/specs/Lib.antt) | Exact event and state, payload bounds, unchanged state on incomplete or invalid input, body accounting | 40 traces and 4,458 calls |
| [Instructions](operators/specs/Lib.antt) | Exact read and progress, restricted i32 stack effects and acceptance | 733 reads |
| [Module validation](validation/specs/Lib.antt) | Exact fragment grammar, counts and body validation | 1,175 module and body cases |

The peer driver generates both accepted and rejected cases with the pinned Rust dependency. The 9,628 records
also exercise one-byte delivery, a multi-byte body length, 128 functions, and an opaque custom section.
Additional boundary checks exercise replay of short input, budget violations, corrupt headers and truncations.
No benchmark or independent audit has been completed.

## Quickstart

Use x86-64 Linux with AVX2, Bazel 9.3.1, Rust 1.97 and a built
[Rattle checkout](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56)
beside this checkout. From this directory run

```sh
set -eu
mkdir -p build
cargo run --locked --manifest-path tests/oracle/Cargo.toml > build/vectors
bazel build //...
bazel-bin/tests/vector_test/vector_test build/vectors
```

## Missing coverage

The framing parser does not check section ordering, uniqueness, names, section internals, cross-references or
general validation. It can report End for an invalid module. The validator does not support general type
signatures, extra locals, imports, exports, calls, structured control, globals, memory, tables, exceptions, SIMD,
components or configurable proposals. Error locations and upstream API compatibility remain open.

[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Skill](skills/wasmparser-rattle/SKILL.md) ·
[GPL-3.0-only](LICENSE) · [Third-party material](THIRD_PARTY.md)
