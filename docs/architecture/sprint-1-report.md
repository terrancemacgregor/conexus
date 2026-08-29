# Sprint 1 report

[[sprint-1]] · [[fullplan]] · [[home]]

Date: 28 August 2026  
Crate: conexus 0.1.0  
Tests: 6 passed, 0 failed  
Clippy: clean

**Verdict:** Sprint 1 is done. Milestones 1 through 5 are in. Milestones 6 through 9 are not part of this sprint.

## What shipped

A Rust library that opens a local SQLite file, holds a terms-list knowledge-based system, and can create, read, update, delete, and look up terms in process. Agents do not talk to SQL. HTTP, HTML reports, and language bindings were left for later.

## Sprint test

The seven steps from [[sprint-1]] all pass in `cargo test`:

1. Create a `terms-list` system. Pass.
2. Add Car, Engine, and Tire through the in-process API, not SQL. Pass.
3. Read them back. Word and definition match. Pass.
4. Change Tire's definition. The old text is gone. Pass.
5. Delete Engine. List terms. Engine is gone. Pass.
6. Look up Car by word. The definition comes back. Pass.
7. None of that opens the SQLite file by hand. Pass.

## Stories

| ID | Story | Status |
| --- | --- | --- |
| US-1 | Name the database objects | Done |
| US-2 | Create the local database | Done |
| US-3 | Seed and clear data | Done |
| US-4 | Stand up the Rust crate | Done |
| US-5 | Manage a knowledge-based system | Done |
| US-6 | Manage terms on a terms list | Done |
| US-7 | Look up a term by word | Done |

### US-1

Tables exist for knowledge-based system, term, lifecycle status, versions, and schema migrations. Fields match the full plan: uuid v4 ids, unique word per system, version row with JSON state and optional user id.

### US-2

`Conexus::open_default()` writes `conexus.sqlite` in the current directory. `Conexus::open_path()` uses a host path and creates parent folders. Schema version is 1 after migrate.

### US-3

`seed_lookups` / `clear_lookups` handle lifecycle rows. `seed_test_data` / `clear_test_data` handle Car, Engine, and Tire. Clearing test data leaves lookup rows in place.

### US-4

Crate name is conexus, version 0.1.0. GitHub Actions runs `cargo test` and clippy on push. CI has not been proven on GitHub until this is pushed.

### US-5

Create, read, rename, and delete a system. Rename writes a version row.

### US-6

Add, read, update, and delete terms. A system that is not `terms-list` rejects term writes. Duplicate words in the same system are rejected.

### US-7

Lookup by word stays inside one system. After Engine is deleted, lookup for Engine is not found.

## Defaults used (please review)

You had not weighed in yet, so these were taken from the plan:

1. Default database file: `conexus.sqlite` in the current working directory. Host can pass another path.
2. Lifecycle names: draft, published, deprecation.
3. Deleting a system also deletes its terms and version rows.
4. Version rows store a JSON snapshot. User id is optional. Local library calls often leave it empty.
5. New systems and new terms default to draft unless the caller passes another status. Test seed data uses published.

If any of those is wrong, say so before Sprint 2.

## Not in this sprint

- Reporting engine and branded HTML (Milestone 6)
- `conexus-openapi.yaml` written from the working interface (Milestone 7)
- HTTP server (Milestone 8)
- WebAssembly, C bindings, crates.io, standalone binary (Milestone 9)

## What to review

Read this report, then either accept the five defaults or change them. After that, Sprint 2 can start on HTML reports or on locking the OpenAPI contract.
