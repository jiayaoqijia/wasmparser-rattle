# Third-party material

This repository implements a subset of the WebAssembly binary grammar in Rattle. The test oracle uses
[wasmparser 0.264.0](https://crates.io/crates/wasmparser/0.264.0) by the Bytecode Alliance under the
[MIT option](licenses/wasmparser/LICENSE-MIT). Its archive SHA-256 is recorded in
[tests/oracle/Cargo.lock](tests/oracle/Cargo.lock). The crate declares MIT, Apache-2.0 and
Apache-2.0 with LLVM exception as alternatives. Cargo retrieves the dependencies for the oracle.
The Rattle libraries have no Rust crate dependency.

The external compiler and standard library are
[Rattle at 3237c1496](https://github.com/anthropics/rattle/tree/3237c1496bb7566637d2bacf51c67d8c984d4e56).
The build resolves that checkout by a local path in MODULE.bazel. The checkout must be pinned by the caller.
