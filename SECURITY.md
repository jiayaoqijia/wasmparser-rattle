# Security

This private research project is unaudited. Do not use it to decide whether untrusted modules are safe to run.
The event parser reads section envelopes. It deliberately leaves most payloads opaque and accepts unknown IDs
below 128. The validator recognizes a restricted module grammar. A rejection can mean an unsupported feature.

Pass a trustworthy end-of-input indication and keep the unconsumed bytes for the next call. Set a limit on the
input and retained buffer before reading. An advertised length can be much larger than the available bytes.
The program does not allocate the declared payload in advance. The extended validator stores signatures,
control frames and export names. Export uniqueness can require quadratic comparisons up to the profile cap
of 4,096 entries. The aggregate type-size limit counts each function import and export.
The scalar checker expands local groups and keeps an operand stack for each active frame. A short call
can push up to 1,000 result types and a block can carry a long signature. The body byte limit alone
cannot prevent large operand stacks. Set CPU and memory limits independently. Decoding memory limits provides no assurance
that allocating such a memory is valid or affordable. Proofs cover arithmetic, indexing, progress for
successful integer and operator reads, and the stated transitions. They do not cover process resource exhaustion,
compiler defects, external code or suitability as a sandbox.

Report problems privately to the maintainer. Include a minimal synthetic example, expected result and revision.
Keep credentials, production inputs and personal data out of reports.
