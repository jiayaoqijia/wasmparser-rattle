---
name: Parsing, validation or build report
about: Show a reproducible difference on synthetic WebAssembly bytes.
title: ""
labels: ""
assignees: ""
---

For a suspected security issue, follow SECURITY.md and keep the report private.

## Reproduction

Give the library commit, compiler revision, target architecture and commands. Include the smallest
synthetic module or section in hexadecimal and the entry point you used. For incremental parsing
give the chunk boundaries, retained input and EOF flags.

## Expected behavior

State which profile covers this case. Include the reference crate version and feature settings if relevant.

## Observed behavior

Give the event kind, byte ranges or validation decision. Redact identifying paths and omit real modules,
private input, credentials and generated build artifacts.
