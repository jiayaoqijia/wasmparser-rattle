---
name: wasmparser-rattle
description: Use the local Rattle WebAssembly core-module reader for incremental section and code-body events, 32-bit LEB values, selected operators and restricted straight-line i32 validation.
license: GPL-3.0-only
---

# wasmparser-rattle

Check the [README](../../README.md) and [proof boundaries](../../SOUNDNESS.md) first.
This is a private partial implementation. Use a separate complete validator for general WebAssembly.

Use the local checkout with a shared built Rattle checkout. The module name is `wasmparser_rattle`.
Add dependencies for the required targets only.

| Target | Operation |
|---|---|
| `//wasm_binary` | Read u32 or s32 bit patterns with `read32`. A successful read gives status 2 and a next index. |
| `//wasmparser` | Use one `Parser::new()` per module. Keep the whole unread suffix for event 0. |
| `//operators` | Read selected opcodes from an instruction offset. Validate a body with its zero local count. |
| `//validation` | Check the one-type, i32-only module profile. Unsupported features return false. |

For parsing, consume tuple field 3 bytes on events 2 through 5. Use fields 2 and 3 as the payload start and end.
Stop on event 1 or 6. Never interpret framing success as general module validation. Set a buffer bound and pass an
accurate EOF flag. The parser holds counts and offsets internally and leaves the input buffer with the caller.

In proofs, use `Rattle.wasmparser.specs.event` and `next` for the return value and state. Use the range clauses
before slicing. The validator contract refers to `Rattle.validation.specs.validate`. Run the documented Linux
build and comparator whenever adding a production.
