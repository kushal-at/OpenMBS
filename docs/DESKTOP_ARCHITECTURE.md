# Desktop workbench

The interface uses a conventional desktop arrangement: a menu bar, standard toolbar, document caption, collapsible Project Explorer, right-hand Properties/Input pane, central model/drawing area, and a single-line status bar. Reports use the document area without the properties pane. The theme is light gray with square controls, compact spacing and dark text; the drafting canvas retains a neutral charcoal background. Windows Segoe UI is used when installed, with bundled fonts as the portable fallback. View selection, display layers and drawing measurement controls are grouped into compact menus. No computer-use or screenshot review was performed for this layout revision; verification uses compilation and headless UI execution.

The desktop uses egui for presentation and calls the core domain engine through background workers. Domain calculations remain in the workspace crates.

## Responsibilities

- `main.rs`: document lifecycle, job completion, edit checkpoints, workspace composition.
- `toolbar.rs`: file actions, unit selection, analysis commands and undo/redo.
- `workspace.rs`: visual styling and searchable module navigation.
- `editors.rs`: building and project input forms.
- `overview.rs`: active-building summary and next actions from current state.
- `results.rs`: frame checks, reactions, connection dimensions, BOM and QA findings.
- `viewport.rs`: model and drawing interaction.
- `dialogs.rs`: project templates and result dialogs.
- `jobs.rs`: workers that own input snapshots and communicate through channels.

## State rules

The editable building is synchronized into its active collection entry at edit checkpoints. Changes from the toolbar, dialogs, input forms and viewport share bounded undo history. Restoring history also restores the checkpoint so idle rendering cannot consume redo entries.

Analysis and sizing own a project snapshot. The UI accepts results only if the snapshot still equals the current project. Workers report errors through their result channel. Replacing a document drops the old analysis receiver, resets selections and filters, and clears history. The old computation may finish in the background, but cannot install a result in the replacement document.

Export workers own the selected project/run snapshot. Edits after starting export do not alter that export. Project exports analyze independent buildings; adjacent loads are not transferred. Export completion reports the output path or error to the UI. Only one export is started at a time.

Result pages occupy the full workspace and show only results whose project fingerprint is current. Member strength checks and serviceability displacements are displayed separately. Reactions identify the global axes and frame/foundation sign convention. Numeric outputs explicitly label their units.

## Verification and remaining work

Tests cover background analysis and failures, snapshot rejection after editing, document replacement, undo/redo across different input sources, headless rendering of result screens, and background project export. Headless rendering verifies execution, not visual layout.

Remaining architectural work includes typed edit commands with interaction-level undo grouping, cancellable computations, a single canonical building model without a separate working copy, viewport selection linked to result rows, and a consolidated issue model. The legacy drawing renderer and input forms still need deeper redesign. This refactor does not establish full MBS feature parity or independent engineering validation.
