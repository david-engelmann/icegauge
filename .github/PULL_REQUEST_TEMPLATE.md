## Summary

Describe the change, why it is needed, and which crate(s) or catalog profiles it touches.

## Verification

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `icegauge verify-outputs` passes with zero leaked secrets on any modified cassettes, reports, docs, or profiles
- [ ] Updated `CHANGELOG.md` and `COMPATIBILITY.md` (if verdict semantics or engine behavior changed)
