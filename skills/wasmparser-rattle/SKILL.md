---
name: wasmparser-rattle
description: Use the local Rattle WebAssembly core-module reader for incremental section and code-body events, 32-bit and 64-bit LEB values, typed entries, selected operators and typed scalar validation, memories, globals, tables and element segments.
license: GPL-3.0-only
---

# wasmparser-rattle

Check the [README](../../README.md) and [proof boundaries](../../SOUNDNESS.md) first.
This port supports a restricted numeric core profile. Use a separate complete validator for general WebAssembly.

Use x86-64 Linux and a sibling Rattle checkout pinned at
`3237c1496bb7566637d2bacf51c67d8c984d4e56`. The module name is `wasmparser_rattle`.
Add dependencies for the required targets only.

| Target | Operation |
|---|---|
| `//wasm_binary` | Read u32 or s32 bit patterns with `read32`. A successful read gives status 2 and a next index. |
| `//module_reader` | Use one `Parser::new()` per module for ordering and count checks. Retain the entire unread suffix after event 0. |
| `//wasmparser` | Envelope framing alone. This reports some budget errors earlier than the module reader. |
| `//binary_reader`, `//wide` | Borrow an input slice with BinaryReader or use read64 at a byte offset. Memory metadata decoding includes 64-bit limits. |
| `//section_reader`, `//names` | Read numeric signatures and local groups, UTF-8 names, function imports and exports at explicit offsets. |
| `//declarations` | Resolve i32 signatures and imported or defined function indices from complete sections. |
| `//type_budget` | Account for the aggregate cost of every imported and exported function, starting at one. A total of 1,000,000 or more fails. |
| `//control` | Validate a single structured i32 body against a table of parameter and result counts. |
| `//module_validation` | Validate the extended function-only i32 profile. Check the supported section, operator and size limits first. |
| `//table_validation` | Check the widest profile. This adds table declarations, element segments, table operations, call_indirect and br_table. |
| `//fun_tables`, `//elements` | Read nullable funcref and externref tables, limits, segment flags and item ranges. |
| `//table_ops`, `//branch_table`, `//table_stack` | Decode instructions with branch vectors and check table-specific operand rules. |
| `//table_externals`, `//table_control` | Validate mixed imports or exports and bodies using trusted declaration contexts. |
| `//core_validation` | Use validate for modules with scalar functions, globals, memories and data. It builds and checks its own context tables. |
| `//core_ops`, `//core_effects` | Decode global and memory operands or apply their stack rules. Array targets are read and rejected by validation. |
| `//storage`, `//storage_sections` | Check memory types, typed global initializers and active or passive data segments. |
| `//core_externals` | Validate mixed imports or exports with a cumulative cost and separate index spaces. |
| `//scalar_ops` | Decode scalar operators with u64 immediates. For block types 256 plus the index identifies an indexed signature. |
| `//scalar_tables` | Preserve complete scalar signatures. Build imported function indices first, then append the defined functions. |
| `//scalar_control`, `//scalar_stack` | Check a body against the tables and its function index. Stack type zero is reserved for polymorphism. |
| `//scalar_validation` | Use validate for whole function-only modules with mixed numeric values, multiple results and indexed blocks. |
| `//operators` | Read selected opcodes from an instruction offset. Validate a body with its zero local count. |
| `//validation` | Check the one-type, i32-only module profile. Unsupported features return false. |

For parsing, consume tuple field 3 bytes on events 2 through 5. Use fields 2 and 3 as the payload start and end.
Stop on event 1 or 6. Never interpret framing success as general module validation. Set a buffer bound and pass an
accurate EOF flag. The parser holds counts and offsets internally and leaves the input buffer with the caller.

In proofs, use `Rattle.module_reader.specs.parse` for the module parser's state and event pair. Use the range
clauses before slicing. The extended validator contract refers to `Rattle.module_validation.specs.validate`.
The widest validator refers to `Rattle.table_validation.specs.validate`. It excludes atomics, reference
signatures, shared tables and compact imports. Reference operands are transient. Direct body checkers rely on previously validated
context tables. Use BinaryReader's `read_core_operator` for the wider opcode set. It yields raw bits and preserves the cursor on failure.
Read table and branch instructions with `table_ops::read`. Include the default depth when interpreting
a branch table. Table and element declarations accept the one-byte reference shorthands only.
Use [the example](../../example/src/main.rt) and run the documented full Linux build and locked
comparison. Inspect any disagreement separately from the two expected typed-select exclusions.
