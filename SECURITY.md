# Security

This research preview is unaudited. Do not use it to decide whether untrusted modules are safe to run.
The event parser reads section envelopes. It deliberately leaves most payloads opaque and accepts unknown IDs
below 128. The validator recognizes a restricted module grammar. A rejection can mean an unsupported feature.

Pass a trustworthy end-of-input indication and keep the unconsumed bytes for the next call. Set a limit on the
input and retained buffer before reading. An advertised length can be much larger than the available bytes.
The program does not allocate the declared payload in advance. The memory and data checks verify
metadata and operand types only. They cannot certify that a load will succeed, an active segment will
fit its memory at instantiation, or an initializer has a particular runtime value. The extended validator stores signatures,
control frames and export names. Export uniqueness can require quadratic comparisons up to the profile cap
of 4,096 entries. The aggregate type-size limit counts each supported import and export.
The scalar checker expands local groups and keeps an operand stack for each active frame. A short call
can push up to 1,000 result types and a block can carry a long signature. The body byte limit alone
cannot prevent large operand stacks. Set CPU and memory limits independently. Decoding memory limits provides no assurance
that allocating such a memory is valid or affordable. Proofs cover arithmetic, indexing, progress for
successful integer and operator reads, and the stated transitions. They do not cover process resource exhaustion,
compiler defects, external code or suitability as a sandbox.

The table profile validates declarations and instructions without allocating a WebAssembly table or
executing any code. It cannot establish successful initialization, a non-null slot or the dynamic type
of a callee. The raw branch reader collects target depths. Checking many targets with long signatures
can require substantial CPU time and temporary allocations. Indexed label checks copy each signature. Enforce separate limits on module size,
function body size, CPU and memory before using any reader.

Test the executables with the intended process limits. On the Linux test guest a 256 MiB virtual
address-space cap caused both the example and a separate one-result call probe to terminate with
SIGSEGV before printing a result. The writable ELF load segment alone requested 0x10020000 bytes
of address space in each executable, more than the entire cap. Both ran with a 2 GiB limit. Peak resident memory
alone cannot predict virtual address requirements. A process signal is an execution failure.
Never interpret it as rejection of a module.

Use the full module checker on externally supplied bytes. Standalone body and stack functions expect
trusted context tables. Standalone memory, global and table section readers check the appended entries
and assume a valid imported prefix. They do not revalidate arbitrary type vectors. Never treat a raw field read or
an End event as proof of valid declarations. Reject unsupported sections in any broader application.

Use [private vulnerability reporting](https://github.com/jiayaoqijia/wasmparser-rattle/security/advisories/new)
when available, or contact the maintainer privately. Include a minimal synthetic example, expected result and revision.
Keep credentials, production inputs and personal data out of reports.
