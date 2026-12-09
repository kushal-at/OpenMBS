# Contributing to OpenMBS

Thank you for your interest in contributing to OpenMBS!

## Development Setup

1. Install the [Rust toolchain](https://rustup.rs/) (`2024` edition) with `rustfmt` and `clippy`.
2. On `x86_64`, install `clang` / `clang++` and `llvm-ar` (optional; `crates/solver/build.rs` automatically falls back to pure-Rust kernels if native C++20/x64 ASM tools are unavailable).
3. Clone and verify the workspace:

```bash
git clone https://github.com/kushal-at/OpenMBS.git
cd OpenMBS
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## Engineering & Code Guidelines

- Preserve existing design invariants: deterministic integer math for quantities/pricing, clear separation between structural analysis (`crates/solver`, `crates/codes`) and detailing (`crates/detailing`, `crates/drawings`), and accurate `UNSIGNED DRAFT` / QA gate reporting.
- Keep documentation, engineering scope tables, and UI labels honest about what is implemented vs. preview-only.
- Add unit or integration tests (`crates/core/tests/verification.rs` or crate `tests` modules) alongside bug fixes and code-check changes.
- Verify `cargo fmt`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --all-targets` pass before opening a pull request.

## Areas Where Contributions Are Welcome

- Additional ASCE 7 / AISC 360-16 / AISI S100 verification benchmarks and regression cases
- Live wiring for ERP views (Material List, Cost Estimate, Work Orders, Shipping List)
- Multi-span, lean-to, mezzanine, and gantry/bridge-crane load combinations
- DXF / IFC4 / DSTV NC1 export improvements and Linux/macOS desktop testing
