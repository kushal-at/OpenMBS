<div align="center">
  <img src="docs/assets/openmbs-logo.png" alt="OpenMBS Logo" width="140" />
  <h1>OpenMBS</h1>
  <p><strong>Open-source Pre-Engineered Metal Building (PEB) design, structural analysis, connection checking, and shop-drawing workbench — powered by Rust, C++20, and x86-64 SSE2 assembly.</strong></p>
</div>

[![Workspace Build](https://img.shields.io/badge/build-Rust%202024%20%2B%20C%2B%2B20%20%2B%20x64%20ASM-orange)](#architecture--native-solver)
[![Tests](https://img.shields.io/badge/tests-73%20passing-brightgreen)](#verification)
[![Desktop](https://img.shields.io/badge/desktop-egui%203D%20%2B%202D%20CAD-blue)](#interactive-desktop-workbench)
[![License: MIT](https://img.shields.io/badge/license-MIT-lightgrey)](LICENSE)
[![Releases](https://img.shields.io/github/v/release/kushal-at/OpenMBS?label=download)](https://github.com/kushal-at/OpenMBS/releases)

![OpenMBS maximized desktop walkthrough: 3D PEB orbit, live F5 structural solve, AISC 360-16 Direct Analysis results, connection checks, and 2D CAD sheet viewer](docs/assets/openmbs-demo.gif)

<details>
<summary>View full-resolution post-solve desktop screenshot (1920x1051 maximized)</summary>

![OpenMBS Desktop Workbench](docs/assets/openmbs-desktop.png)

</details>

---

## Quick Start (3 Commands)

Requires the [Rust toolchain](https://rustup.rs/) (`2024` edition) and a C++20 compiler (`msvc` / `clang++` / `g++`; builds cleanly without extra setup on standard Rust host toolchains and includes automatic pure-Rust fallback kernels on non-x86_64 targets):

```bash
git clone https://github.com/kushal-at/OpenMBS.git && cd OpenMBS
cargo run -p openmbs-cli -- peb-demo ./demo-out      # Generates full PEB calcs, E1/RF1/ER1 SVG+DXF, NC1, IFC4 STEP, BOM
cargo run -p openmbs-desktop --release                # Launches interactive 3D/2D desktop workbench (press F5 to solve)
```

> **Windows binary releases:** Prebuilt desktop bundles are published on the [GitHub Releases](https://github.com/kushal-at/OpenMBS/releases) page.
> Inside the desktop app, press **`F5`** (or click **Calculate [F5]**) to run the live C++20 + x86-64 SSE2 solver, orbit the 3D warehouse, and inspect sheets in **Drawings → Open Interactive 2D CAD Vector Viewer Canvas**.

---

## What OpenMBS Produces Out of the Box

Every `peb-demo` or `peb-run` export generates engineering calculations, fabrication CNC files, BIM geometry, and dimensioned vector drawings directly from the solved model:

| Erection Plan (`Sheet ER1`) | Foundation Anchor Bolt Plan (`Sheet E1`) | Rigid Frame Shop Assembly (`Mark RF1`) |
| :---: | :---: | :---: |
| ![Roof and Wall Erection Plan ER1](docs/assets/sheet_ER1_erection_plan.svg) | ![Foundation Anchor Bolt Plan E1](docs/assets/sheet_E1_anchor_plan.svg) | ![Rigid Frame Shop Assembly RF1](docs/assets/shop_RF1.svg) |

Full export bundles also include DXF CAD sheets (`anchor_plan.dxf`, `erection_plan.dxf`), ISO 10303-21 IFC4 STEP 3D models (`export_ifc4`), `DSTV NC1` plate profiles, verification reports (`verify`), database consistency checks (`dbcheck`), and CSV BOM / cost ledgers.

---

## Practical Use Cases

- **Rapid PEB Estimating & Parametric Sizing:** Configure span, eave height, roof slope, bay spacings, tapered rigid frames, mezzanines, canopies, cranes, lean-tos, and wall openings to get deterministic steel tonnage (`kg`), member utilizations, and itemized cost breakdowns in seconds.
- **Tapered Web-Frame & P-Delta Analysis (AISC 360-16 / DG-25):** Solve variable-depth built-up I-sections using exact 5-point Gauss-Legendre numerical integration across tapered elements (`K_e + K_g`), optional AISC Chapter C **Direct Analysis Method** (`0.80E` stiffness reduction + `0.002 Y_i` notional loads), discrete flange-brace `C_b` computation, and combined wind + snow + crane + seismic load combinations.
- **Automated Connection & Anchor Checks:** Evaluate AISC 360-16 / DG-4 4-bolt and 8-bolt extended moment end-plates (eave knee and ridge splices) and ACI 318 column base-plate + anchor rod breakout / bolt shear ratios.
- **Shop Drafting & BIM Interoperability:** Generate production-oriented 2D SVGs/DXFs (`E1`, `RF1`, `ER1`, 1:1 base plates), `DSTV NC1` fabrication files, and ISO 10303-21 `IFC4` models for downstream detailing pipelines without proprietary file lock-in.

---

## Architecture & Native Solver

OpenMBS uses a 10-crate Cargo workspace paired with native C++20 and x86-64 assembly kernels inside `crates/solver`:

- **x86-64 SSE2 Assembly (`crates/solver/native/simd_kernels_x64.s`):** Dual-ABI (`System V` & `Win64`) packed SSE2 `f64` primitives (`openmbs_axpy_f64_x64`, `openmbs_dot_f64_x64`) built with explicit non-executable stack annotations.
- **C++20 Frame Kernel (`crates/solver/native/solver_kernel.cpp`):** 5-point Gauss-Legendre tapered Euler-Bernoulli stiffness/geometric-stiffness integration and Jacobi-scaled linear system solver, compiled automatically via `crates/solver/build.rs` with seamless portable Rust fallback on non-x86_64 architectures.
- **Workspace Crates:**

```text
crates/
├── units/      # Type-safe SI / US Customary units & fractional feet-inch formatting
├── solver/     # Hybrid Rust + C++20 + x86-64 SSE2 (.s) 2D P-Delta frame & static-condensation solver
├── inventory/  # Built-up/hot-rolled section catalog, purlin/girt specs, anchor & dbcheck validators
├── geometry/   # Parametric PEB buildings, multi-bay layouts, tapered frames, openings, canopies, cranes
├── codes/      # ASCE 7-22 wind/snow/seismic loads, AISI cold-formed purlins, AISC 360-16 & DG-25 checks
├── detailing/  # AISC 360-16 / DG-4 moment end-plates, ACI 318 base plates, clashes, BOM, CNC/IFC4 STEP
├── drawings/   # Vector SVG/DXF generators (E1 Anchor Plan, RF1 Shop Frame, ER1 Erection Plan) & DSTV NC1
├── core/       # EngineeringProject orchestration, single/multi-building runners, release gates, cost & ZIP bundles
├── cli/        # Headless automation CLI (project-run, peb-new, peb-run, peb-demo, verify, dbcheck)
└── desktop/    # eframe/egui workbench (6 3D/2D viewport modes, CADViewer2D caliper, live property editors)
```

---

## Interactive Desktop Workbench

Launch `cargo run -p openmbs-desktop --release` for the full GUI:

- **6 Viewport Modes:** `Isometric`, `Rigid Frames`, `Roof Framing`, `Elevation`, `Roof Plan`, and `Drawing Sheets` (`CADViewer2D` supporting live layer toggles, zoom/fit, and real-world 2D distance caliper).
- **Live Engineering Controls:** Toggle **Direct Analysis**, configure **Seismic `S_ds` / `R`**, wind exposure (`B`/`C`/`D`), risk category (`I`–`IV`), LRFD/ASD design method, US/SI units, ZIP climate hazard presets, and inspect governing clauses per member and load combination.

---

## Current Capabilities & Honest Scope (`v0.2.1`)

| Area | Implemented in `v0.2.1` | Current Scope / Notes |
| --- | --- | --- |
| **Frame Solver** | 2D tapered PEB frame FEA (Gauss-5 + `K_e + K_g` P-Delta), Direct Analysis (`0.80E` + `0.002 Y_i`), C++20 + x86-64 `.s` FFI | Rigid diaphragm horizontal distribution between frame lines; no 3D plate/shell FEM |
| **Building Codes** | ASCE 7-22 MWFRS wind & snow, AISC 360-16 Ch. F2/F4/F5 (`Lp`/`Lr`/`Rpc`/`C_b`) & H1, DG-25, AISI purlin/girt checks | Seismic uses simplified equivalent lateral force (`S_ds` / `R`), not full modal response spectrum |
| **Connections** | DG-4 extended moment end-plates (4/8-bolt) + ACI 318 anchor breakout & base-plate checks (`Manufacturer` / `ByOthers`) | Standard PEB moment splices & column bases; custom gussets/trusses out of scope |
| **CAD / BIM / CNC** | SVG & DXF (`E1`, `ER1`, 1:1 Base Plate), `RF1` shop SVG, `DSTV NC1`, ISO 10303-21 `IFC4` STEP | 2D orthographic drawings + 3D IFC4 member/end-plate solids |
| **Multi-Building & CLI** | `project-run` batch solver for multi-building projects + single-building `peb-run` / `verify` / `dbcheck` | Exports unsigned draft engineering package unless EOR review gates pass |
| **ERP / Shop UI** | Project Explorer navigation across Engineering, Drawings, Material List, Cost Estimate, Work Orders, Shipping List | **Preview:** Material List, Cost Estimate, Work Orders, Shipping List, and 4-Tier Quote views show static/sample ERP layout previews |

> **Engineering Notice:** Output bundles carry an explicit `UNSIGNED DRAFT` notice unless sealed by an Engineer of Record (EOR). Verify all structural calculations, load paths, and connection details independently before fabrication or construction.

---

## CLI Command Reference

```bash
# Headless PEB & batch workflows
openmbs-cli peb-new project_v2.json
openmbs-cli peb-run project_v2.json ./out-peb
openmbs-cli project-run project_v2.json ./out-batch
openmbs-cli verify project_v2.json
openmbs-cli dbcheck project_v2.json
openmbs-cli peb-demo ./demo-out
```

---

## Verification

Every commit in the workspace is verified with formatting, strict warnings-as-errors linting, and the full test suite (`73` tests across all 10 crates):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
```

## Contributing

Contributions — especially verification benchmarks, AISC/ASCE code checks, CAD/BIM exporters, and UI improvements — are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for local setup and check guidelines.

## License

Licensed under the [MIT License](LICENSE).
