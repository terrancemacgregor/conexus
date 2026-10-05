# Plan: a second knowledge type, the concept scheme (SKOS)

[[fullplan]]

Status: approved and built on the `feature/concept-scheme` branch. Where the build
differs from the first proposal, this page says what was built.

## What it is

A **concept scheme** is a knowledge system that holds a tree of ideas, not a flat list.
It follows W3C SKOS. The type id is `concept-scheme`. In the editor it gets its own rail
group ("Concept schemes"), its own card in the "+" dialog, its own pages, and its own
documentation page.

The first real use: the Periscoped product structure. Blog (Component) > Listen (Feature)
> Playback speed control (Subfeature).

## Decisions on SKOS

| SKOS idea | What SKOS allows | What Conexus will do |
|---|---|---|
| `skos:ConceptScheme` | One scheme holds many concepts | The knowledge system itself. Its name, description and language map to the scheme. |
| `skos:prefLabel` | At most one per language | Exactly one. Required. Unique inside one scheme (SKOS recommends this). |
| `skos:altLabel` | Any number | Zero to 20. May not repeat the concept's own preferred label (a SKOS rule). |
| `skos:definition` | Any number | One, optional. Reports flag concepts with none. |
| `skos:broader` / `skos:narrower` | Many parents allowed (polyhierarchy). Narrower is the inverse of broader. | **One parent at most.** Only broader is stored; narrower is worked out from it. A loop (A under B under A) is refused. |
| `skos:topConceptOf` | Concepts at the top of the tree | Any concept with no parent. |
| `skos:Collection` | Named groups of concepts | **Levels.** A scheme may name its levels in order, such as Component, Feature, Subfeature. A concept's level comes from how deep it sits, so a Feature can never be put in the wrong place. A concept cannot be added below the last level. Each level is exported as a `skos:Collection`. |

Why one parent: Terry's rule, and it keeps the tree simple to read and to report. The
storage leaves room to allow more parents later.

Why levels come from depth: a Component is a top concept by definition, and a Feature is
whatever sits under a Component. Working the level out means it can never disagree with
the tree. A scheme with no levels is a plain tree with no depth limit.

## Data model (SQLite migration 6)

Existing databases move forward on open, the same way migrations 2 to 5 did. Nothing
existing changes; only new tables are added.

- `concept`: id, system_id, pref_label, definition, broader_id (empty for a top concept),
  lifecycle_status_id. Unique (system_id, pref_label).
- `concept_alt_label`: concept_id, label. Unique per concept.
- `levels` column on `knowledge_based_system`: the level names as a JSON list, top first.
  The first proposal had a separate `concept_level` table. A column was simpler, and it
  means the levels are part of the system's own version, so restoring a scheme restores
  its levels too.

Versioning: concepts are written to the existing `version` table with the
`X-Conexus-User` name, as type `concept`. A change to the levels writes a new version of
the system. Restore works through the
existing `/v1/objects/{id}/restore`. A restored concept whose parent is gone comes back at
the top.

Deleting a concept that has concepts under it is refused. Move or delete those first.

New limits, published at `/v1/limits`: `label` (120), `alt_labels` (20 per concept),
`levels` (6 per scheme). Definition reuses the existing 4000.

## API

Systems are made the same way as today, with `"type": "concept-scheme"`.

| Method | Path | What it does |
|---|---|---|
| GET, PUT | `/v1/knowledge-based-systems/{id}/levels` | Read or replace the level names, in order |
| GET, POST | `/v1/knowledge-based-systems/{id}/concepts` | List, or add one. `?label=` looks one up by any label. `?broader=` lists the concepts under one |
| GET, PATCH, DELETE | `/v1/knowledge-based-systems/{id}/concepts/{conceptId}` | One concept. PATCH can change labels, definition, status, or move it under a new parent |
| GET | `/v1/knowledge-based-systems/{id}/tree` | The whole tree as nested JSON, with each concept's level |
| GET | `/v1/knowledge-based-systems/{id}/export.ttl` | SKOS in Turtle. `?base=` sets the web address prefix. `?published=1` leaves drafts out |

New refusals, all 409: not a concept scheme, label already used, would make a loop, below
the last level, still has concepts under it. The terms routes stay as they are.

## Command line

- `conexus lists` shows a concept count for a scheme.
- `conexus tree <scheme>` prints the tree, indented, with level names.
- `conexus export <scheme> [--base IRI] [--published] [--out FILE]` writes Turtle.

## Editor

- New type card and rail group.
- Scheme page: the tree, indented, with expand and collapse, a level tag on each row, the
  status, and the definition cut to one line. "Add top concept" on the toolbar and "Add
  under" on each row. The search box filters the tree.
- Concept page at `/k/<id>/c/<conceptId>`: preferred label, alternative labels as tags you
  can add and remove, definition, parent (a picker that only offers valid parents), status,
  the concepts under it, and history with restore. Same rules as today: live counts,
  saves as you type, no Edit buttons.
- Levels are set on the scheme's About tab.

## Export format

Hand-written Turtle, no new library. Concepts get `urn:uuid:` addresses unless a base is
given. Includes the scheme, top concepts, preferred and alternative labels and definitions
in the scheme's language, broader and narrower both ways, one collection per level, and
`owl:deprecated true` for anything in deprecation.

## Reports

- "Concept tree": the outline, with level, labels and definition. Flags concepts with no
  definition.
- The overview report counts concepts for a scheme.
- Each system report now says which type it is for, so the editor only offers the ones
  that fit.

## Tests

- A new two-driver scenario (library and REST): build Blog > Listen > Playback speed
  control, then check every refusal (duplicate label, loop, fourth level, delete with
  children, alt label equal to preferred label, too long), a move, a restore, the tree,
  the limits, and the Turtle export.
- A migration test: open a database made by v0.1.0 and check its terms list is untouched.
- Clippy clean, as CI asks.

## Docs

- In-app documentation page for concept schemes, plus updated wording on the pages that say
  the terms list is the only type, and the new `/k/<id>/c/<id>` address.
- README: a short section on concept schemes and the new commands.
- `fullplan.md`: a domain model entry for the concept and the level. The project rules say
  the plan wins, so it changes first.
- `conexus-openapi.yaml`: the new paths and shapes.

## Left for later

- More than one parent per concept, and `skos:related` links.
- Hand-picked collections (beyond levels), and ordered collections.
- Hidden labels, notations, scope notes, and more than one language per scheme.
- Importing a tree from Turtle or from an indented outline file.
- Drag and drop to move concepts, and a set order for siblings (alphabetical for now).
- Adding concepts from the command line, and the C interface (FFI) for concepts.
- Reading a document to find concepts (the extract tool stays terms only).
