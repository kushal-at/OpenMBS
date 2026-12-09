# Five-reviewer software audit

Date: 2026-11-23. Five independent subagents used the lower-tier `gpt-6-luna` model. Three ran in the first batch and two in the second because the parent and reviewers share four concurrency slots. Reviews were read-only, excluded README claims, and used source evidence without computer use. The parent verified findings before implementation. This is a source audit, not independent professional engineering validation or a certification of MBS parity.

## Architecture review

| Finding | Disposition |
| --- | --- |
| Cached ProjectRun can contain substituted inputs or edited results | Addressed: export verifies the canonical per-building inputs/identity, nested run integrity digests, building count and reconciled project totals. Digests detect accidental edits; they are unkeyed and are not authenticated signatures. Previously cached runs without a digest must be regenerated. |
| Top-level project JSON can disagree with analyzed active geometry | Fixed: canonical working-copy synchronization is used for project revision and exported project JSON. A regression deliberately diverges the working copy and collection entry. |
| Legacy storage accepts invalid projects if hashes match | Rejected: `storage::verify` calls `pipeline::fingerprint`, which already calls `validate`. Adding another validation would duplicate the existing invariant. |
| Desktop installs invalid collection indices and hides synchronization errors | Addressed: opening v2 documents validates schema, active index, building IDs, placement and geometry before installation. Engineering processing uses the same document validation. Edit synchronization failures now produce a visible error. Full canonical-model consolidation remains future work. |

## UI and usability review

| Finding | Disposition |
| --- | --- |
| Opening deletion executes twice | Fixed: one bounds-checked removal; regressions cover first, middle and last items and selected-item clearing. |
| Closing a modified project discards edits | Fixed: root-window close requests are canceled until Save, Discard or Cancel is resolved. Canceled/failed saves do not close. Regression tests cover state decisions and an actual failed save to a directory. OS interaction was not automated. |
| Analysis filter unexpectedly hides BOM rows | Fixed: analysis and BOM have independent filter state; both reset when replacing a document. |
| Global undo consumes Ctrl+Z while editing text | Addressed: project shortcuts are suppressed while egui wants keyboard input so focused text controls handle their own undo/redo. Interactive focus behavior still merits manual review. |

## Engineering calculation review

| Finding | Disposition |
| --- | --- |
| Tapered uniform-load vector uses hand-selected depth-ratio factors | Fixed for the current finite element interpolation: equivalent uniform loads now use the integral of the same Hermite shape functions as the stiffness formulation. Taper changes stiffness, not these shape functions. A regression checks the analytic consistent vector. This does not prove exact single-element tapered-beam accuracy. |
| P-Delta force recovery omits geometric-stiffness contributions | Deferred for independent numerical formulation review. Simply adding a tangent-stiffness force to recovered physical section forces is not justified without establishing the formulation and equilibrium conventions. The reviewer hypothesis is not treated as a proven fix. |
| Three uniform stations miss interior moment extrema | Fixed: recovery adds the exact shear-zero station for uniform loading, sorts/deduplicates stations, and keeps the requested regular samples. A quarter-span extremum regression covers the missed case. Variable-section utilization maxima can still require further refinement. |
| Vertical rafter deflection is displayed but not checked against a criterion | Accepted, deferred: introduce explicit serviceability inputs and member/span-based checks; do not silently assume a code limit. |

## Export and fabrication review

| Finding | Disposition |
| --- | --- |
| BOM, cost, reconciliation and clash CSV text is inconsistently escaped | Fixed for CSV structure: all text cells in these exports are quoted and embedded quotes doubled; commas/newlines are preserved. Spreadsheet formula execution remains a consumer/import concern; formula-prefix text is not silently modified. A dedicated typed spreadsheet export remains desirable. |
| Exported certificate contains an invented PE license | Fixed: default output is explicitly marked UNSIGNED DRAFT, reviewer unassigned and license NOT PROVIDED. No hard-coded PE identifier is emitted. |
| NC1 header writes fixed web/flange thicknesses | Contained: automatic NC1 files are withheld and fabrication_notes.txt explains the missing verified profile metadata. The legacy NC1 generator remains an unvalidated API; restore automatic output only after actual section thickness/profile data and dimensional round-trip tests exist. |

## Commercial and production workflow review

| Finding | Disposition |
| --- | --- |
| Sample quotation versions can remain approved after estimate changes | Accepted, deferred: quotation snapshots need a source revision, calculated scope, immutable approval records and stale-state display. Existing sample records are not a completed quoting workflow. |
| Manufacturing/shipping are display-only sample records | Accepted, deferred: implement BOM-linked piece assignments, validated stage transitions, payload constraints and persistence. |
| CLI dbcheck prints errors but exits successfully | Fixed: error-severity findings return a nonzero exit status; clean databases succeed. Verified with subprocess integration tests. |

## Additional parent findings and verification

- Panel material rate plus finish adder now uses checked arithmetic rather than overflowing.
- JSON float round-trip parsing is enabled so cached engineering results preserve their numeric values and their integrity digest after serialization/deserialization.
- Regression suite after fixes: 65 tests passed across the workspace. Desktop tests run headlessly; no computer use or visual review was performed.
- Exported summaries still require domain review. Passing this suite does not validate every code clause, all building families, CNC machinery compatibility or a professional release process.

## Next implementation priorities

1. Independent solver/reference corpus including tapered distributed-load convergence and second-order equilibrium/force conventions.
2. Explicit vertical serviceability criteria and member-relative deflection checks.
3. Revision-bound quotation snapshots and removal of ambiguous sample approval records from normal workflows.
4. BOM-linked manufacturing and shipping actions, identity tracking and audited transitions.
5. Verified fabrication profile metadata and target-machine/CAD round-trip acceptance before restoring NC1 export.
