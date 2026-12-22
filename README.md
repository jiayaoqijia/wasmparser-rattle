# wasmparser-rattle

<img src="docs/logo.svg" width="88" alt="Section reader">

**Partial, private research port.** Parse a WebAssembly core module a chunk at a time, inspect its
declarations and instructions, or check modules containing scalar functions. The widest validator handles
i32, i64, f32 and f64, multiple functions and results, calls and structured control. It rejects modules
with memory, globals, tables and other unsupported features. The component model remains outside the profile.
Unaudited and unsuitable for production.

The upstream reference is [wasmparser 0.264.0](https://crates.io/crates/wasmparser/0.264.0).
The public APIs below are specific to this port.

## Incremental parsing

Create one `module_reader::Parser::new()` per module. Call `parse(&mut self, xs, eof)` with the unread suffix and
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

The parser rejects duplicate or out-of-order standard sections. It reads each section's vector count
or singleton field, validates custom section names, and checks function/code and data count consistency.
Unknown section IDs 14 through 127 remain opaque. Successful parsing alone says little about individual
section entries or the types of instructions.

For envelope-only access, `wasmparser::Parser` keeps the same tuple convention. It skips these semantic
checks and returns an error as soon as it knows a code item cannot fit. For example, given the code
section bytes `0a 01 80` and more input expected, the envelope reader rejects the incomplete count
while the module reader waits for another byte. The module reader rejects a wrong magic number after
four bytes. The envelope reader waits for eight.

## Inspecting payloads

[The example](example/src/main.rt) inspects a function exported as `answer` and checks a second function
that selects an i64 using an i32 condition. Neither function executes. Field indices are byte offsets in the slice supplied to each reader.

| API | Output |
|---|---|
| `binary_reader::BinaryReader::new(xs)` | Borrowed cursor. Read bytes, UTF-8 names, signed or unsigned integer bits, memory types and selected operators. A failed read preserves the cursor. |
| `wide::read64(xs, i, signed)` | Status, 64-bit pattern and next index, with the same status convention as `read32`. |
| `binary_reader::memory(xs, i)` | Raw flags, initial and optional maximum pages, optional page size exponent and next offset. Reads 64-bit limits. Applies no validation policy to those limits. |
| `names::read(xs, i)` | Half-open range of a length-prefixed, valid UTF-8 name of at most 100,000 bytes. |
| `section_reader::signature(xs, i, only)` | Parameter and result ranges for function types with i32, i64, f32, f64 or v128 fields. Set `only` for i32. |
| `section_reader::local_group(xs, i)` | Count, value type and next offset of one numeric local declaration. |
| `section_reader::function_import(xs, i)` | Module and field name ranges, type index and next offset of a single function import. |
| `section_reader::export(xs, i)` | Name range, kind, index and next offset. Supports function, table, memory, global and tag exports. |
| `declarations::{types, funcs, exports}` | Decode all-i32 types, resolve function indices in declaration order and check function exports. |
| `control::read(xs, i)` | Extends `operators::read` with block, loop and if, with empty or i32 direct block types. |
| `scalar_ops::read(xs, i)` | Opcode, u64 immediate and next index. Includes scalar constants, typed select and indexed control signatures. The cursor method is `read_scalar_operator()`. |
| `scalar_ops::shape(op)` | Input type, operand count and output type for numeric opcodes 0x41 through 0xc4. Constants have no input and use zero for the input type. |
| `scalar_tables::{types, funcs, locals}` | Parse parameter and result vectors, resolve indices and expand local groups in declaration order. |

## Checking scalar functions

Use `scalar_validation::validate(xs)` to check a complete function-only module. Its section and resource
limits match the i32 module profile below. Within that grammar, signatures, locals and operands may
mix i32 (127), i64 (126), f32 (125) and f64 (124). Function bodies support numeric constants, comparisons,
arithmetic, conversions, reinterpretation and sign extension through opcode 0xc4.
The control instructions include block, loop, if, else, end, br, br_if, return and unreachable. Both untyped and single-type
select require an i32 condition. The selected operands must agree in type. Values are type-checked without evaluating
any numeric operations.

For a single body, call `scalar_control::validate(body, types, indices, k)`. Supply the complete body starting
with the local group count. Build the type table with `scalar_tables::types` and append function type indices
with `scalar_tables::funcs`, imports first. Here `k` is the function index, including the imported functions
that precede it. The table stores each declared type once.

For example, a function taking i64 and i32 and returning i64 can use the following body.

| Bytes in hex | Meaning | Operand types after the instruction |
|---|---|---|
| `00` | Zero additional local groups | empty |
| `20 00` | Read the first parameter | i64 |
| `42 2a` | Push i64 constant 42 | i64, i64 |
| `20 01` | Read the condition | i64, i64, i32 |
| `1b` | Select | i64 |
| `0b` | End | one i64 result |

Changing `42` to `41` keeps the same operand count but pushes i32. The checker then rejects the select.

The scalar instruction reader preserves integer and floating-point bits, including the exact NaN payload. A 32-bit constant
occupies the low 32 bits. For block, loop and if, `scalar_ops::block_type` returns 64 for empty, a scalar
type byte for one result, or 256 plus the nonnegative s33 type index. Indexed signatures allow multiple
inputs and results. A loop branch consumes its parameter types. Other branches use the target's results.
Conditional branches put those types back for fallthrough.

## Checking an i32 module

`module_validation::validate(xs)` accepts the core version 1 header and a sequence of supported sections.
Custom sections can appear between standard sections. It handles type, import, function, export, start and
code sections. Imports and exports must refer to functions. Start must name a function with no arguments
or results. The checker resolves each call against a table of imported and defined signatures.
Padded LEB counts and indices are allowed. The profile limits types and functions to one million each,
parameters and results to 1,000 each per signature, exports to 4,096, and each body to 7,654,321 bytes.
The [effective type size](type_budget/specs/Lib.antt) starts at one and must remain below 1,000,000.
Every function import and export adds two plus its parameter and result counts, including repeated
references to the same function. With 1,000 parameters and no results, importing the same type 998
times costs 999,997. A further import exceeds the cap.

`control::validate(body, funcs, params, results)` checks a complete body with i32 parameters, local
groups and results. Pass a slice of (parameter count, result count) pairs in function index order.
The checker limits locals including parameters to 50,000. It accepts local reads and writes, i32
constants, comparisons, arithmetic, rotations, sign extension, drop, untyped select, direct calls,
nop, unreachable, block, loop, if, else, end, br, br_if and return. Block signatures have no parameters
and return either nothing or one i32. Unsupported forms return false.

## Original lower-level APIs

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
The listed fixtures test agreement with the pinned Rust crate. See [SOUNDNESS.md](SOUNDNESS.md).

| Area | Machine-checked behavior | Comparison with Rust |
|---|---|---|
| [Integer readers](wasm_binary/specs/Lib.antt) and [wide values](wide/specs/Lib.antt) | Exact bit patterns, final-byte restrictions, progress and bounds | 9,216 narrow and 14,336 wide |
| [Envelope](wasmparser/specs/Lib.antt) and [module parser](module_reader/specs/Lib.antt) | Exact event and state, bounds, failure atomicity, body accounting and count checks | 40 delivery schedules with 4,458 calls and 1,764 prefix traces with 4,658 calls |
| [Fields](binary_reader/specs/Lib.antt), [names](names/specs/Lib.antt) and [declarations](section_reader/specs/Lib.antt) | Cursor transitions, name byte classes, section entry layouts and bounds | 6,370 typed reads and 656 memory types |
| [Instructions](operators/specs/Lib.antt) and [control](control/specs/Lib.antt) | Exact reads, frame stack transitions and body acceptance | 733 reads from accepted bodies and 231 standalone cases |
| [Original validator](validation/specs/Lib.antt) and [extended profile](module_validation/specs/Lib.antt) | Exact decisions for the specified grammars and [declaration checks](declarations/specs/Lib.antt) | 1,175 original checks and 1,950 extended module cases |
| [Scalar operators](scalar_ops/specs/Lib.antt) | Constant bits, block signatures, cursor progress and numeric stack effects | 986 additional reads including truncations, NaN payloads and padded s33 indices |
| [Scalar declarations](scalar_tables/specs/Lib.antt), [operands](scalar_stack/specs/Lib.antt), [control](scalar_control/specs/Lib.antt) and [module checks](scalar_validation/specs/Lib.antt) | Exact typed stack transitions and module decisions | 14,827 additional modules including 633 accepted by Rust |

The pinned oracle generates 52,284 comparison records. These include repeats, accepted and rejected
modules, early EOF, malformed sections, UTF-8 boundaries, padded fields, 128 functions, 128 parameters,
branch depths, mismatched results, duplicate exports and unreachable code. Twenty-eight records
exercise the aggregate size limit on imported and exported signatures, including mixed cases. Additional assertions
exercise retained cursors and out-of-range input. The scalar validator also checks the 1,175 original and
1,950 extended cases. For each opcode 0x45 through 0xc4 the generator compares all one-input and
two-input scalar combinations with each scalar result type. The Rust validator accepts exactly one
combination per opcode. No benchmark or independent audit has been completed.

## Quickstart

Use x86-64 Linux with AVX2, Bazel 9.3.1, Rust 1.97 and a built
[Rattle checkout](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56)
beside this checkout. From this directory run

```bash
set -eu
bazel build //...
bazel-bin/example/example
mkdir -p build
cargo run --locked --manifest-path tests/oracle/Cargo.toml > build/vectors
bazel-bin/tests/vector_test/vector_test build/vectors
```

## Missing coverage

The scalar validator omits memory operations and declarations, globals, tables, data and element segments,
indirect calls, branch tables, tail calls, saturating conversions, references, exceptions, SIMD, components
and configurable proposals. Some unsupported declarations have field readers. The i32 profiles have
narrower operator sets and support no mixed types. The module reader can still reach End on an invalid module.
Errors lack upstream locations and need-more-data hints.
The profile caps exports at 4,096, below Rust's one million. API and feature compatibility, full
conformance testing and independent review remain open.

[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Skill](skills/wasmparser-rattle/SKILL.md) ·
[GPL-3.0-only](LICENSE) · [Third-party material](THIRD_PARTY.md)
