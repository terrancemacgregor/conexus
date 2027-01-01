# Dictionary Connectors and Shared Format

## Summary

Add a **dictionary connector layer** that lets users select a data source for definitions instead of only authoring their own. Each connector pulls from a source dataset and normalizes it into one shared format that Conexus stores.

## Architecture

- **Source adapter per dataset**: one adapter per external source (Wiktionary, WordNet, Century Dictionary, etc.) that maps the source's native schema into Conexus's shared format.
- **Shared format**: the common shape every connector writes into — word, sense, definition, source reference. Swapping Wiktionary for WordNet means loading a different adapter, not touching core code.
- **Native personal connector**: a built-in connector for the individual user's own definitions, using the same shared format so custom entries and imported entries coexist.
- **Source object**: each definition carries a source reference — type (URL, book, journal, statute), identifier (link or citation string), title, accessed date, optional author/publisher. Oxford-style live references can be pointers; archivable sources (Wiktionary) get stored as payloads.

## Module layout

Rust code lives under `src/dictionary/`:

| Module | Role |
|---|---|
| `format` | Shared types: `DictionaryEntry`, `Sense`, `SourceReference`, `SourceKind`, `SourceStorage` |
| `connector` | `DictionaryConnector` trait, `ConnectorInfo`, `CONNECTORS`, `open_connector` |
| `personal` | Native personal connector for user-authored definitions (first adapter) |

External adapters (Wiktionary first) will add their own modules beside `personal` and implement the same trait.

## Shared format

One `DictionaryEntry` is one sense of one word:

- `word` — the headword
- `sense` — local sense id, optional part of speech, 1-based ordinal
- `definition` — the gloss text
- `source` — a `SourceReference`

`SourceKind` is `url`, `book`, `journal`, `statute`, or `personal` (only the personal connector uses the last).

`SourceStorage` is either `payload` (archivable copy of the gloss) or `pointer` (live reference only, for licenses that forbid caching).

## Connector trait

Every adapter implements `DictionaryConnector`:

- `id`, `label`, `license` — facts for pickers and attribution
- `lookup(word, language)` — returns zero or more `DictionaryEntry` values

Built-in id available now: `personal`. Reserved for later: `wiktionary`.

## First implementation

1. Write the design doc in `docs/architecture/` covering the adapter pattern and shared format.
2. Scaffold the shared format and trait, then build the **native personal connector** first so user-authored definitions set the foundation.
3. Add external adapters on top of that foundation — Wiktionary first (CC BY-SA, archivable, human-edited glosses), then others as needed.
4. Users can pick a source dataset per glossary or fall back to authoring definitions manually.

### Status

- Shared format, trait, and personal connector are scaffolded in `src/dictionary/`.
- Wiktionary and other external adapters are not implemented yet; `wiktionary` is reserved in `CONNECTORS` with `available: false`.
- Not yet wired into glossary storage, the HTTP API, or the editor source picker.

## Quality note

Prefer human-curated sources (Wiktionary, WordNet 3.1, Century Dictionary) over LLM-generated sets (OpenGloss, Linguabase, MongoDB/GLM sets) — the latter are the problem this layer exists to solve.

## Open decisions

- Sense ID stability across sources (deferred — easy fix later).
- Whether Oxford live-API references are supported as pointer-only sources given their no-cache license terms.
- How a glossary persists its chosen connector id and imported payloads in SQLite.
