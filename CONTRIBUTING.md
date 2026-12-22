# Contributing

Start with the precise grammar production and the API behavior to support. Update the matching AnTT definition,
contract and implementation together. Keep existing callers and proofs working. Extend the deterministic comparator
with both accepted and rejected fixtures. Avoid changing the reference and the port in ways that share one decoder.

Use the [Linux quickstart](README.md#quickstart). A complete Bazel build must exit successfully. Retain the
comparison result separately. A development target alone provides no proof verdict. Do not weaken a contract
to silence a proof error. A changed implementation is a useful check when it leaves a contract goal open for a
wrong value. Syntax or name resolution failures say nothing about the contract.

Keep generated vectors, build outputs and local configuration out of Git. See [SECURITY.md](SECURITY.md)
before reporting problems. Contributions use GPL-3.0-only.
