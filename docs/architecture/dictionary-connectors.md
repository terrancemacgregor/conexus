# Dictionary Connectors and Shared Format

## Summary

Add a **dictionary connector layer** that lets users select a data source for definitions instead of only authoring their own. Each connector pulls from a source dataset and normalizes it into one shared format that Conexus stores.

## Architecture

- **Source adapter per dataset**: one adapter per external source (Wiktionary, WordNet, Century Dictionary, etc.) that maps the source's native schema into Conexus's shared format.
- **Shared format**: the common shape every connector writes into — word, sense, definition, source reference. Swapping Wiktionary for WordNet means loading a different adapter, not touching core code.
- **Native personal connector**: a built-in connector for the individual user's own definitions, using the same shared format so custom entries and imported entries coexist.
- **Source object**: each definition carries a source reference — type (URL, book, journal, statute), identifier (link or citation string), title, accessed date, optional author/publisher. Oxford-style live references can be pointers; archivable sources (Wiktionary) get stored as payloads.

## First implementation

1. Write the design doc in `docs/architecture/` covering the adapter pattern and shared format.
2. Build the first native connector against a human-curated source — **Wiktionary** is the obvious start (CC BY-SA, archivable, human-edited glosses).
3. Users can pick a source dataset per glossary or fall back to authoring definitions manually.

## Quality note

Prefer human-curated sources (Wiktionary, WordNet 3.1, Century Dictionary) over LLM-generated sets (OpenGloss, Linguabase, MongoDB/GLM sets) — the latter are the problem this layer exists to solve.

## Open decisions

- Sense ID stability across sources (deferred — easy fix later).
- Whether Oxford live-API references are supported as pointer-only sources given their no-cache license terms.
