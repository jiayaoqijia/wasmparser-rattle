<img src="docs/logo.svg" width="88" alt="WebAssembly section reader">

# wasmparser-rattle

[Build and compare](#quickstart) · [Read a chunk](#incremental-parsing) ·
[Validate tables](#checking-modules-with-tables) · [Proofs and tests](#proofs-and-tests) ·
[Security](SECURITY.md) · [GPL-3.0-only](LICENSE)

Parse WebAssembly core binaries incrementally, inspect sections and instructions, or check a complete
module. This is a **partial port** of [wasmparser 0.264.0](https://crates.io/crates/wasmparser/0.264.0).
It has its own Rattle API.

> **Research preview.** The library and compiler are unaudited and unsuitable for production.
> Use controlled input. A complete parse can still describe an invalid module. A failed check can mean
> an unsupported feature. Never use this port to decide whether to execute untrusted code.

| Scope | Coverage |
|---|---|
| Widest profile | `table_validation::validate` checks core modules with i32, i64, f32 and f64 signatures, structured control, multiple results, memories, globals, tables, indirect calls and branch tables. |
| Limits | At most 4,096 exports, 100 memories, 100,000 tables and 7,654,321 bytes per function body. Limit input size, retained chunks, CPU and memory separately. |
| Missing | Components, reference signatures, SIMD, exceptions, GC, tail calls, atomics, feature configuration and [other exclusions](#missing-coverage). |
| Proved | Byte decoding, successful read bounds, parser transitions, operand checks and validation decisions against the stated AnTT models. |
| Tested | Agreement with the pinned Rust crate on synthetic fixtures. The example and Rust test harness exercise the API. There is no proof of general upstream equivalence. |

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

The build must exit successfully. The example inspects four modules without executing them.
Expect `72432 passed, 0 failed` from the replay. That count includes two explicitly checked differences
in the raw typed-select grammar. See [the proof boundary](SOUNDNESS.md).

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
that selects an i64 using an i32 condition. A third module loads an i32 at an immutable global offset.
A fourth module uses an active element segment and an indirect call.
The example checks these functions without executing them. Field indices are byte offsets in the supplied slice.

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

## Checking modules with tables

```mermaid
flowchart LR
    Input[Module bytes] --> Reader[Ordered section and body events]
    Reader --> Types[Function signatures]
    Reader --> Entries[Imports, definitions and exports]
    Types --> Context[Checked declaration tables]
    Entries --> Context
    Context --> Elements[Active, passive and declared segments]
    Elements --> Body[Function body checks]
    Body --> Stack[Control frames and operand types]
    Stack --> Decision[Complete module decision]
```

Use `table_validation::validate(module)` for the widest profile. It extends the memory and global checker
below. A function can use `call_indirect` through a nullable function table. For example, the bytes
`11 02 01` refer to type index 2 and table index 1. The checker removes the slot index from the operand
stack first, using the table's address type. It then checks the arguments and pushes the result types.
The callee's signature comes from the type section. Validation says nothing about which function
will occupy that slot or whether the call will trap.

| API | Output |
|---|---|
| `fun_tables::read(xs, i)` | Address and reference type bytes, initial size, optional maximum and next offset |
| `fun_tables::tables(xs, prefix)` | Declared tables appended to previously validated imports |
| `elements::read(xs, i, tables, globals, funcs)` | Flags, optional active table index, reference type, item count, first item and first unread byte |
| `elements::segments(xs, tables, globals, funcs)` | Element types in segment order, including passive and declared segments |
| `table_ops::read(xs, i)` | Core instruction tuple and a vector of branch targets. For br_table, tuple field 2 is the default depth |
| `table_externals::{imports, exports}` | Mixed declarations with a fourth index space for tables and a shared type-size budget |
| `table_control::validate` | One function body given validated scalar, storage, table and element contexts |

Table declarations use funcref (112) or externref (111), default null initialization and i32 (127)
or i64 (126) addresses. Each limit must fit the address width. Shared tables are excluded.
Table and element types require the single-byte shorthands `70` and `6f` in hexadecimal.
The equivalent explicit reference spellings `63 70` and `63 6f` are outside this grammar. The profile
allows up to 100,000 tables, 100,000 element segments and ten million items per segment. Each imported
or exported table adds one to the aggregate type size. Active segments require the table's address
type in the offset expression and its reference type in the element list. The segment reader handles
all eight flag forms with function indices or single ref.null and ref.func expressions.

Bodies can use table.get, table.set, table.size, table.grow, table.fill, table.copy, table.init,
elem.drop, ref.null and ref.is_null. Reference operands may appear temporarily on the stack. Declared
parameters, results, locals and globals remain numeric. An untyped select rejects references.
A br_table consumes an i32 selector. Every listed depth must exist, have the default target's arity
and accept the remaining operand suffix. Loop labels use the loop parameters. Other labels use results.

## Checking modules with memory and globals

Use `core_validation::validate(module)` for the table-free profile. It builds the declaration tables itself.
In addition to the scalar functions below it checks memory, global, data count and data sections. Ordinary
imports and exports may mix functions, globals and memories. Each kind has its own index space starting
with imports. Export names must be unique across all three kinds.

| API | Output |
|---|---|
| `core_ops::read(xs, i)` | Tag, scalar immediate or byte offset, two u32 fields and next index. The cursor method is `read_core_operator()`. |
| `core_ops::access(tag)` | Value type and maximum alignment exponent for scalar loads and stores. |
| `storage::memory(xs, i)` | Validated address type and next index. |
| `storage::global(xs, i, globals)` | Scalar type, mutability, and the initializer's start and end. Supply all earlier globals. |
| `storage::segment(xs, i, mem, globals)` | Optional target memory, initializer start, payload start and end. Passive segments use the length prefix position for the second field. |
| `storage_sections::{memories, globals, segments}` | Append declared memory and global types to their imported prefixes or check all data segments. |
| `core_externals::{imports, exports}` | Resolve function indices, memory address types and global types. Track the cumulative type cost of imports and exports. |

A memory32 address has type i32 and its immediate offset must fit in a u32. A memory64 address has type
i64. The profile supports up to 100 memories with 64 KiB pages. A memory can hold at most 65,536 pages
with 32-bit addresses or 2^48 pages with 64-bit addresses. A maximum must cover the initial count.
Shared memories require a maximum. The validator checks types without allocating linear memory.

For loads and stores, the two u32 fields give the alignment exponent and memory index. For example,
`28 42 01 08` reads as i32.load, offset 8, alignment 2, memory 1. The raw reader also represents an
array target by adding 32 to the alignment field. Validation excludes array targets. For memory.size
and memory.grow, the first field gives the memory index. The 0xfc prefix uses a tag of 256 plus the
subopcode. The fields give the indices in wire order. Absent fields are zero.

Global initializers and active segment offsets accept numeric constants, immutable earlier global reads,
and i32 or i64 add, subtract and multiply. The checker requires one value of the expected type at end.
It checks global.get and global.set, all scalar loads and stores, memory.size, memory.grow, memory.copy,
memory.fill, memory.init, data.drop and the eight saturating float-to-integer conversions. memory.init
and data.drop require a declared data count and a valid segment index. Passive data needs no memory.

The previous function and signature limits apply. The profile caps globals at one million, data segments
at 100,000 and exports at 4,096. Each memory or global import or export adds one to the aggregate type
size. Reaching one million fails.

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

**Direct body checks trust the supplied tables.** Use the builders on complete sections in order.
`scalar_tables::funcs` checks the newly appended indices only. A caller-supplied invalid prefix can
survive an empty extension. A fabricated result byte zero acts as a wildcard in the low-level stack
checker. Module validation rejects zero as a result type. Prefer the complete module entry points for
external bytes. The same trust boundary applies to `scalar_control::validate_core` and its memory and
global tables. The standalone `storage_sections::memories` and `storage_sections::globals` functions
also trust the imported prefix. An empty section returns that prefix even if a caller supplied a bogus
address or value type. Use the output of `core_externals::imports` for those prefixes.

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
| [Memory operations](core_ops/specs/Lib.antt) and [stack effects](core_effects/specs/Lib.antt) | Immediate fields, cursor bounds, alignment, address and value types | 3,614 operation reads |
| [Storage](storage/specs/Lib.antt) and [sections](storage_sections/specs/Lib.antt) | Page limits, typed initializers and segment ranges | 8 global entries and 24 data segments |
| [Imports and exports](core_externals/specs/Lib.antt) and [module validation](core_validation/specs/Lib.antt) | Mixed index spaces, charges and exact module decisions | 10,594 additional modules, 657 accepted by Rust |
| [Tables](fun_tables/specs/Lib.antt) and [elements](elements/specs/Lib.antt) | Limits, reference and offset types, function indices and item ranges | 58 table types and 36 element segments |
| [Instructions](table_ops/specs/Lib.antt), [stack](table_stack/specs/Lib.antt) and [branch tables](branch_table/specs/Lib.antt) | Immediates, label depths, stack effects and address widths | 129 additional instruction reads |
| [External declarations](table_externals/specs/Lib.antt), [control](table_control/specs/Lib.antt) and [table validation](table_validation/specs/Lib.antt) | Index spaces, block transitions and module decisions | 5,683 additional modules, 516 accepted by Rust |

The pinned oracle generates 72,432 records. Two capture expected differences for select with zero or two
result types. The upstream reader decodes these forms and validation rejects them. This port's readers
reject them immediately without advancing. The other 72,430 records compare supported cases.
These include repeats, accepted and rejected modules, early EOF, malformed sections, UTF-8 boundaries, padded fields, 128 functions, 128 parameters,
branch depths, mismatched results, duplicate exports and unreachable code. Twenty-eight initial records
exercise the aggregate size limit on imported and exported signatures. Eight more test the one-unit cost
of a global or memory import and export. Another 124 cases vary the relative sizes of the three import
spaces, the start and export indices, and data indices in modules with active and passive segments.
The table cases include mixed-width tables, partially concrete unreachable branch operands and
table.init with active, passive or declared segments. Additional assertions exercise retained
cursors and out-of-range input. The scalar validator also checks the 1,175 original and
1,950 extended cases. For each opcode 0x45 through 0xc4 the generator compares all one-input and
two-input scalar combinations with each scalar result type. The Rust validator accepts exactly one
combination per opcode. The widest checker also replays all earlier validation cases. No independent
audit has been completed.

## Resource probes

The linked replay binary also accepts `--measure calls 16` or `--measure branches 16`.
Choose 1, 16 or 128 result types. Each synthetic module contains 512 calls or 512 shallow indexed
branches. The probe reports median elapsed nanoseconds per scalar validation over 17 groups of five
and the process high-water resident set from Linux. The modules use unreachable to clear the stack
between operations. The probe checks the scalar and memory profiles once before timing the scalar checker.

Both the example and a probe process terminated by signal under a 256 MiB virtual address-space
limit on the test guest. They ran under a 2 GiB limit. See [SECURITY.md](SECURITY.md) before choosing
resource limits for another environment.

## Missing coverage

The widest validator omits tail calls, typed reference signatures, shared tables, expression-initialized
table declarations, ref.func in function bodies, arbitrary heap types,
GC, SIMD, exceptions, compact imports, custom page sizes, atomic instructions, shared globals, components
and configurable proposals. Some unsupported declarations have field readers. The memory and global profile excludes
tables, elements, branch tables and indirect calls. The scalar-only validator excludes memory operations,
globals, data and saturating conversions. The i32 profiles are narrower.
The module reader can still reach End on an invalid module.
Errors lack upstream locations and need-more-data hints.
The profile caps exports at 4,096, below Rust's one million. Full conformance testing and API
compatibility remain open.

[Security](SECURITY.md) · [Contributing](CONTRIBUTING.md) · [Skill](skills/wasmparser-rattle/SKILL.md) ·
[GPL-3.0-only](LICENSE) · [Third-party material](THIRD_PARTY.md)
