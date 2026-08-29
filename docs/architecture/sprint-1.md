# Sprint 1

[[fullplan]] · [[plans]] · [[home]]

One sprint. Two weeks. Goal: a Rust crate that creates a local SQLite file, holds a terms-list knowledge-based system, and can create, read, update, delete, and look up terms in process. No HTTP, no HTML reports, no WASM, no C bindings.

That is Milestones 1 through 5 on [[fullplan]]. Milestones 6 through 9 wait for Sprint 2.

Done when Car, Engine, and Tire go through the in-process loop: create the system, write the three terms, read them back, change Tire, delete Engine, fetch Car by word.

## Out of this sprint

- Reporting engine and branded HTML (Milestone 6)
- Writing `conexus-openapi.yaml` from the working interface (Milestone 7)
- HTTP server (Milestone 8)
- WebAssembly, C bindings, crates.io, standalone binary (Milestone 9)

## Stories

### US-1: Name the database objects

Milestones: 1

As a library author,
I want every core object named in DDL,
so that the store has one shape before we write business logic.

Acceptance:

- Given the plan's domain model, when I read the DDL, then I see tables for knowledge-based system, term, lifecycle status, and versions.
- Given a knowledge-based system, then it has `id` (uuid v4), `knowledge_based_system_name`, `type`, `supported_language`, and `lifecycle_status_id`.
- Given a term, then it has `id` (uuid v4), `word`, `definition`, and `lifecycle_status_id`, and `word` is unique inside its system.
- Given a version row, then it has the object id, object type, a version number, a timestamp, a JSON blob of that object, and an optional user id.
- Given lifecycle status, then draft, published, and deprecation exist as named rows we can point at.

### US-2: Create the local database

Milestones: 2

As a host project,
I want Conexus to create a SQLite file from that DDL,
so that each project has its own local store.

Acceptance:

- Given no database file, when the library starts with defaults, then it creates a SQLite file in a path that works on macOS, Linux, and Windows.
- Given a host override path, when the library starts, then it uses that path instead of the default.
- Given the DDL, when the file is created, then migrations have been applied and schema version is recorded.

### US-3: Seed and clear data

Milestones: 2, 5

As a developer,
I want seed and clear functions for lookup tables and for test terms,
so that tests start from a known place.

Acceptance:

- Given an empty store, when I seed lookup tables, then lifecycle statuses exist.
- Given seeded lookups, when I clear lookup tables, then those rows are gone.
- Given a store, when I seed test data, then a terms-list exists with Car, Engine, and Tire.
- Given test data, when I clear test data, then user-inserted terms and systems are gone and lookup rows can remain.

### US-4: Stand up the Rust crate

Milestones: 3

As a library author,
I want a versioned Rust crate with CI,
so that we can build and test Conexus as one package.

Acceptance:

- Given a clean checkout, when CI runs, then the crate builds.
- Given the crate, then it has a crate version we can bump (example: 0.1.0).
- Given CI, when tests are present, then they run on each push.

### US-5: Manage a knowledge-based system

Milestones: 4, 5

As a host or agent,
I want to create, read, update, and delete a knowledge-based system,
so that I have a container for a terms list.

Acceptance:

- Given the library, when I create a system with type `terms-list`, then I get an id and the name I sent.
- Given that system, when I read it, then name, type, language, and lifecycle status match.
- Given that system, when I rename it, then a later read shows the new name and a version row was written.
- Given that system, when I delete it, then a later read returns not found.

### US-6: Manage terms on a terms list

Milestones: 4, 5

As a host or agent,
I want to create, read, update, and delete terms,
so that the project has official words and definitions.

Acceptance:

- Given a `terms-list` system, when I add Car, Engine, and Tire, then I can read all three by id.
- Given Tire, when I change its definition, then a later read shows only the new text and a version row was written.
- Given Engine, when I delete it, then list terms returns Car and Tire only.
- Given a system whose type is not `terms-list`, when I try to add a term, then the write is rejected.

### US-7: Look up a term by word

Milestones: 4, 5

As an agent,
I want to fetch a term by its official word inside a system,
so that I can use the definition without knowing the id.

Acceptance:

- Given Car is in the system, when I look up the word "Car", then I get that term's definition.
- Given Engine was deleted, when I look up "Engine", then I get not found.
- Given two systems, when I look up "Car" in system A, then I do not get a term from system B.

## Sprint test

Run this by hand or in CI at the end of the sprint:

1. Create a `terms-list` system.
2. Add Car, Engine, and Tire through the in-process API, not SQL.
3. Read them back. Word and definition match.
4. Change Tire's definition. Read it back. The old text is gone.
5. Delete Engine. List terms. Engine is gone.
6. Look up Car by word. The definition comes back.
7. Do not open the SQLite file to do any of that.

If those seven pass, Sprint 1 is done.
