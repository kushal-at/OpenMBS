# MBS implementation program

Research date: 2026-11-23. Based on public vendor documentation and repository source, excluding the README. This is a functional compatibility program; proprietary file compatibility and numerical equivalence remain unverified.

## Source evidence

- https://mbsweb.com/program-overview-rigid-frame/ describes a common input driving manufacturer inventory, design, detailing, BOM, costs, proposals, shipping and drawings.
- https://mbsweb.com/building-features-rigid-frame/ distinguishes fully processed features from workflows requiring input edits. It describes unequal bays, multiple frame configurations and connected buildings with transferred reactions.
- https://mbsweb.com/program-overview-mini-storage/ describes component quantities, cut lengths, trim, reports and shipping for storage systems.
- https://mbsweb.com/building-features-mini-storage/ lists corridors, stepped geometry, firewalls and climate-controlled systems.

Public feature pages establish workflow targets, not the formulas, manufacturer conventions or acceptance tolerances needed to prove equivalence. Licensed reference input/output fixtures are needed for comparative acceptance.

## Implementation order and acceptance

1. Frame results: retain a result for every frame line and load combination. Unequal bays must conserve tributary length and preserve distinct end-frame reactions. Initial implementation replaces governing-width sampling in process_peb; shared section families and existing endwall assumptions remain.
2. Project consistency: one canonical building collection, stable member identities, revision-bound calculations, and explicit load transfer between connected buildings. Acceptance: editing one building updates its derived quantities and invalidates dependent calculations.
3. Engineering: independently benchmark tapered elements, load cases, stability, serviceability, secondary members and connections. Acceptance: numerical reference cases with documented assumptions, units, tolerances and governing clauses.
4. Fabrication: derive plate, hole, weld, fastener, panel and trim quantities from the same detailed parts that generate drawings. Acceptance: reconcile occurrence counts, weights, cut dimensions and hole coordinates across BOM and drawings; round-trip CAD/CNC exports.
5. Commercial workflow: inventory-driven costing, saved proposal alternatives, orders, piece-based packing and shipments. Acceptance: trace every price and shipped piece to a project revision and source part.
6. Expanded families: independently validate openings, endwalls, lean-tos, canopies, cranes, mezzanines and mini-storage. Model fields or visible tabs alone do not satisfy acceptance.

## Current iteration

Multi-building workflow: `openmbs project-run PROJECT_V2 NEW_OUTPUT_FOLDER` analyzes each building independently and writes per-building bundles, buildings.csv, combined_bom.csv, project.json and project_run.json. The desktop Projects screen exposes Analyze & Export All Buildings. Switching the active building now preserves its edited geometry. Shared hazard, sections and pricing apply to all buildings; placement is metadata and does not transfer loads. The active working copy overrides its saved collection entry during analysis. Project totals sum the individual rounded building totals. Output folders use generated names rather than user IDs. Regression tests cover edit preservation, quantity/cost reconciliation, duplicate IDs and stale export rejection.

Implemented: all frame lines now enter process_peb with their actual tributary widths and stable FL labels. Added an unequal-bay regression covering every combination, unequal end tributaries and total tributary length.

Remaining: per-frame section assignments, foundation drawings using location-specific reactions, connected-building analysis, reference-result comparison, and the subsequent milestones above. The current change does not establish full MBS parity.
