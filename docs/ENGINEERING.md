# Engineering Calculations & Verification

OpenMBS v0.2.0 implements an end-to-end Pre-Engineered Building (PEB) structural engineering, code compliance, detailing, and manufacturing verification pipeline in pure Rust. While all calculations follow published ASCE, AISC, and AISI specifications and are verified against automated unit and integration tests, final construction documents always require review and seal by a licensed Professional Engineer (PE) for project-specific site and fabrication requirements.

## 1. Dual-Unit Core (`openmbs-units`)

All internal engineering calculations run deterministically in consistent SI base units (meters, Newtons, Pascals, Newton-meters, kilograms). Inputs and displays transparently convert between US Imperial (`ft`, `ft-in`, `kips`, `psf`, `ksi`, `kip-ft`, `mph`) and SI Metric (`m`, `mm`, `kN`, `kPa`, `MPa`, `kN-m`, `m/s`) using exact NIST constants (`0.3048 m/ft`, `4.4482216152605 N/lbf`). Architectural fractional formatting (`format_ft_in`) handles feet-inches-sixteenths conversion.

## 2. Structural Frame Formulation (`openmbs-solver`)

- **Element Types**: 2D Euler-Bernoulli frame elements supporting both prismatic and **linearly tapered built-up I-sections** (`SectionStiffness::TaperedI`).
- **Numerical Quadrature**: Tapered web-depth stiffness matrices ($k_e$) are integrated along the element axis using 5-point Gauss-Legendre quadrature across exact linear web height interpolation $h(x) = h_i + (h_j - h_i)(x/L)$, paired with consistent nodal load vectors ($f_{eq}$) from the same cubic Hermite shape functions.
- **End Releases & Hinges**: Pin-ended columns, pinned ridge joints, or single-end moment releases are applied cleanly via static condensation on combined $(K_e + K_g)$ and $f_{eq}$ before global assembly, preventing rotational lockup and preserving second-order nodal equilibrium.
- **Second-Order Analysis ($P$-$\Delta$)**: Iterative geometric stiffness matrices ($K_g$) assemble axial force effects ($P/L$) per iteration until relative nodal displacement convergence is achieved, capturing global frame sway stability and amplification.
- **Matrix Conditioning**: Assembled systems undergo diagonal scaling prior to partial-pivot Gaussian elimination. Mechanisms (pivots $< 10^{-12}$) and relative equilibrium residuals $> 10^{-7}$ are rejected deterministically.

## 3. Code Load Generation (`openmbs-codes`)

### ASCE 7-22 Directional MWFRS & Gravity Loads
- **Wind (`generate_asce7_loads`)**: Velocity pressure $q_z = 0.613 \cdot K_z \cdot K_{zt} \cdot K_d \cdot K_e \cdot V^2$ (SI) with Exposure Categories B, C, and D terrain coefficients ($K_z$), gust-effect factor $G$, external pressure coefficients ($C_p$) across windward wall, leeward wall, windward roof, and leeward roof slopes, combined with both positive and negative internal pressure cases ($\pm GC_{pi}$).
- **Snow**: Flat roof snow load $p_f = 0.7 \cdot C_e \cdot C_t \cdot I_s \cdot p_g$ and sloped snow reduction $p_s = C_s \cdot p_f$ per roof pitch.
- **Roof Live**: Tributary area and slope reduction factors ($R_1, R_2$) yielding $L_r = L_o \cdot R_1 \cdot R_2$.
- **Seismic**: Equivalent lateral force seismic response coefficient ($C_s$) distributed to frame eave/ridge heights.
- **Combinations**: Full LRFD (1.4D, 1.2D+1.6L_r+0.5W, 1.2D+1.0W+0.5L_r, 0.9D+1.0W, etc.), ASD, and unfactored Serviceability drift/deflection combinations.

## 4. Member Capacity & Stability Checks (`openmbs-codes`)

### AISC 360-16 Built-Up Tapered & Prismatic I-Sections
Evaluated at multiple station points along every frame member:
- **Section Classification (Ch. B)**: Flange and web compactness limits ($\lambda_p, \lambda_r$) differentiating compact, noncompact, and slender elements.
- **Compression (Ch. E)**: Flexural buckling ($F_{cr}$) with effective length factors and slender-element area reduction ($Q_a$).
- **Flexure (Ch. F)**:
  - Compact/noncompact yielding and flange local buckling (FLB).
  - Lateral-torsional buckling (LTB) checking unbraced length $L_b$ against $L_p$ and $L_r$ with moment gradient factor $C_b$.
  - **AISC Design Guide 25 Web Taper Reduction**: For non-prismatic members, nominal LTB capacity incorporates the taper factor $\gamma = (d_{max} - d_{min})/d_{min}$ via reduction factor $\frac{1}{1 + 0.35\gamma}$.
  - **Slender-web bending reduction ($R_{pg}$)** per Chapter F5 for deep built-up PEB web plates where $h_c/t_w > 5.70\sqrt{E/F_y}$.
- **Shear (Ch. G)**: Web shear coefficient $C_{v1}$ including tension-field/post-buckling limits based on $h/t_w$.
- **Combined Axial & Flexure (Ch. H)**: Interaction equations **H1-1a** (when $P_r/P_c \ge 0.2$) and **H1-1b** (when $P_r/P_c < 0.2$).

### AISI S100-16 Cold-Formed Secondary Members
Cold-formed Z-purlins and C/Z-girts are checked against:
- Flexural yielding and effective width local buckling under gravity load ($1.2D + 1.6S$ / $1.2D + 1.6L_r$).
- **Net Wind Uplift ($0.9D + 1.0W$)**: Bottom compression flange unbraced capacity reduction ($0.48 M_n$) and distortional buckling limits ($0.85 M_n$).
- Serviceability deflection limits ($L/180$) under unfactored gravity combinations.

## 5. Detailing, Connections & QA (`openmbs-detailing`, `openmbs-inventory` & `openmbs-drawings`)

- **AISC Design Guide 4 (Moment End-Plates)**: Sizes extended 4-bolt and 8-bolt moment end-plate connections and bolt groups at frame knees and ridge splices with spatial bolt dispersion.
- **AISC Design Guide 1 (Base Plates)**: Evaluates axial compression, uplift, shear, and eccentric overturning moments ($M_{base}$) for $e \le L/6$ (trapezoidal bearing) and $e > L/6$ (triangular bearing + anchor rod tension couple).
- **ACI 318-19 Chapter 17 Concrete Anchoring**: Validates group concrete breakout ($N_{cbg}$) and shear pryout ($V_{cpg}$) alongside per-bolt steel tension/shear limits with 5/3 elliptical interaction.
- **DBCHECK (`dbcheck`)**: Audits manufacturer `CompanyDatabase` integrity—checking monotonic plate thicknesses, duplicate marks/finishes/rules, valid material grades, bolt/anchor/cold-formed geometry, and `CostRule` finish references.
- **BOMCHECK (`run_bomcheck`)**: Reconciles all 3D `PartOccurrence` items against piece marks, weights, holes, and erection grid locations (`bomcheck.csv`), purging duplicate counting.
- **3D Clash Detection (`run_clash_detection`)**: Tests diagonal bracing against sidewall openings and 3D `Aabb3` column-vs-opening intersections across all four walls (`clashes.csv`).
- **DSTV NC1 CAM Export (`export_dstv_nc1`)**: Available in `openmbs-drawings`, withheld from automatic bundle emission until full profile/thickness metadata is verified in `PartOccurrence`.
- **BIM IFC4 Solid BRep Export (`export_ifc4`)**: Exports structural members using `IFCISHAPEPROFILEDEF` and `IFCRECTANGLEPROFILEDEF` swept solids.

## 6. Verification Test Suite

The pure-Rust workspace maintains automated unit and integration tests across all 10 crates:
- `openmbs-units`: NIST unit conversions, round-trip accuracy, and architectural fractional formatting.
- `openmbs-solver`: Prismatic/tapered cantilever deflections vs analytical exact integrals, end-hinge releases, $P$-$\Delta$ sway amplification, and second-order equilibrium.
- `openmbs-geometry`: Unequal bay spacings, asymmetric gable elevations, flagship preset validation, and opening girt trimming.
- `openmbs-inventory`: Database rule priority resolution (`resolve_cost_rates`) and `dbcheck` integrity fault injection.
- `openmbs-codes`: ASCE 7-22 wind/snow coefficients, AISC 360-16 slender-web $R_{pg}$, AISC DG-25 taper factors, AISI S100 net wind uplift, and crane impact loads.
- `openmbs-detailing`: DG-4/DG-1 sizing, base plate overturning moments, ACI 318 breakout, BOMCHECK reconciliation, and 3D AABB clash detection.
- `openmbs-drawings`: Valid IFC4 STEP entity references with `IFCISHAPEPROFILEDEF`, DSTV NC1 blocks, SVG drawing sheets, and 1:1 DXF entities.
- `openmbs-core`: End-to-end `process_peb` pipeline, multi-building `project` integrity, `optimize_peb_frame` auto-sizing, Verify report formatting, and bundle exports.
- `openmbs-cli` & `openmbs-desktop`: CLI `dbcheck` exit status, undo/redo history, snapshot-guarded async workers, and headless UI execution.
