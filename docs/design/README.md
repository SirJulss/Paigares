# Design documents

This folder holds what the plan for Paigares 1.0 was built from: four design drafts, two cross-checks of those drafts, twelve research reports and one completeness critique of the research. All of them date from 2026-12-13. They are kept as written and are not updated; later changes go into [`docs/plan.md`](../plan.md) and the ADRs in [`docs/adr/`](../adr/README.md).

## Which document decides

The order of precedence comes from the plan's section "Context":

1. **[`docs/plan.md`](../plan.md) wins** wherever it and a design document differ. The plan is German and was approved by the owner.
2. **Where the plan is silent and the drafts contradict each other**, one draft decides per topic:

   | Topic | Deciding document |
   | --- | --- |
   | Crates, data formats, ADR numbers | [architecture.md](architecture.md) |
   | Gates, budgets, spikes | [process.md](process.md) |
   | Tokens, fonts, inks, texts | [ux-design-system.md](ux-design-system.md) |
   | Flows | [product-spec.md](product-spec.md) |

3. **Every such decision gets one line in `docs/plan.md`**, so the plan stays the single register.

The research reports and the reviews never decide anything on their own. They explain why the plan and the drafts say what they say.

## What changed against the originals

The files are verbatim copies of the workflow results, with two edits:

- `architecture.md`, §7: the capabilities example named a real person; the name is now "Anna".
- `research/lecture.md`: one link pointed to a mailing-list message whose address contains an `@`. The `@` is written as `%40`, which leaves the link working.

The two reviews came back as JSON. They are rendered as Markdown with unchanged wording; see the note at the top of each file.

## Identifiers in the drafts

The drafts were written in parallel, so their own numbering collides. The plan replaced it:

- **Spikes:** the architecture uses S1 to S11, the process draft S1 to S6 and the UX draft S1 to S9, with different meanings. The plan's ids are `SP-*` for technical spikes and `UX-*` for tuning studies. [`docs/spikes.md`](../spikes.md) maps every draft id to the plan's id.
- **ADRs:** the process draft numbers 13 ADRs of its own. The binding index is the architecture's ADR-0001 to ADR-0033, plus ADR-0034 (quality process) and ADR-0035 (release); see [`docs/adr/README.md`](../adr/README.md).
- **Crates:** the process draft names crates `layout` and `api`. The architecture's crate set (`ink`, `model`, `geom`, `doc`, `store`, `sync`, `recognize`, `export`, `core`, `server`, `app`, plugins, `import-v03`, `testkit`, `xtask`) is the one that was built.

## Files

### Drafts

| File | What it is |
| --- | --- |
| [product-spec.md](product-spec.md) | Product specification: promise, scope tiers, device roles and journeys, organisation model, lecture content catalogue, recognition and correction, feature specs, language and glossary, settings, non-goals |
| [architecture.md](architecture.md) | Architecture: stack, repository layout and seams, data model, storage, sync and collaboration, server modes, recognition, typesetting, input, rendering, security, observability, the ADR list, what to port from 0.3, spikes |
| [ux-design-system.md](ux-design-system.md) | Interface and design system: principles, navigation and screens, layouts per width class, the action registry, gestures, flows with step counts, states, tokens, themes, inks, typography, components, copy, accessibility, the beauty and practicality round |
| [process.md](process.md) | Build process: milestones and exit rules, performance budgets, test strategy, bug hunting, the beauty round, skill map, release and distribution, repository setup, reference devices, definition of done |

### Reviews of the drafts

| File | What it is |
| --- | --- |
| [reviews/product-ux.md](reviews/product-ux.md) | Product and UX cross-check: requirement coverage, 43 issues (P01 and following) with severity, problem and fix, and what is solid |
| [reviews/engineering.md](reviews/engineering.md) | Engineering cross-check: requirement coverage, 43 issues (B, M and m ids) with severity, problem and fix, and what is solid |

### Research

The drafts cite these as `[research:<name>]` and `[critic]`; the file names match.

| File | Topic |
| --- | --- |
| [research/competitors.md](research/competitors.md) | Handwriting note apps and what users love and leave them for |
| [research/stem.md](research/stem.md) | Maths and STEM tools, output formats, correction UX |
| [research/lecture.md](research/lecture.md) | What gets written and drawn in CS lectures, and how a semester is organised |
| [research/recognition.md](research/recognition.md) | Local handwriting recognition, state of the art in December 2026 |
| [research/ink.md](research/ink.md) | Ink engine, latency and pen input in Tauri webviews |
| [research/stack.md](research/stack.md) | App framework, data layer and architecture |
| [research/ux.md](research/ux.md) | Pen-first, finger-friendly, minimal UX |
| [research/design.md](research/design.md) | Design system, minimalism and themes |
| [research/sync.md](research/sync.md) | Sync, home server and the two server modes |
| [research/quality.md](research/quality.md) | Performance budgets and quality engineering |
| [research/extras.md](research/extras.md) | Lecture features beyond writing: photos, slides, flashcards, exports |
| [research/current.md](research/current.md) | Lessons from the Paigares 0.3 code |
| [research/critic.md](research/critic.md) | Completeness critique of the research briefs, with the ten decisions it asked the plan to make |
