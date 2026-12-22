## Behavior

Describe the supported grammar or API change. Include a synthetic input and the expected result.

## Contracts and assumptions

Which AnTT models, contracts or invariants changed? State any differences from wasmparser 0.264.0.

## Checks

- [ ] The full README build succeeded on x86-64 Linux.
- [ ] The example and locked comparison passed. I included counts and relevant new cases.
- [ ] I checked malformed input, truncation and the caller's state after failure.
- [ ] I documented changes to the validation profile, resource limits and trust assumptions.
- [ ] I excluded generated fixtures, private inputs, credentials and identifying paths.
