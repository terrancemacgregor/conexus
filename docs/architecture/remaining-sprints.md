# Remaining sprints

[[fullplan]] · [[sprint-1]] · [[home]]

Sprint 1 is done (Milestones 1 to 5). These stories cover Milestones 6 to 9.

## Sprint 2 - Reporting and restore (Milestone 6)

### US-8: Header template

As a report reader,
I want every report to show the project name and optional logo,
so that exports look like they belong to this project.

### US-9: Output abstraction

As a library author,
I want report bodies to go through one output interface,
so that HTML is first and other formats can be added later.

### US-10: Terms-list HTML report

As a training or marketing user,
I want a branded HTML list of words and definitions for one system,
so that I can share the glossary.

Done when Car and Tire show and Engine (deleted) does not.

### US-11: All-systems HTML report

As a project lead,
I want a branded overview of every knowledge-based system,
so that I can see id, name, type, lifecycle status, and counts.

### US-12: Restore an item from a version

As a library user,
I want to restore an object to an earlier snapshot,
so that a bad edit can be undone without deleting history.

## Sprint 3 - Contract and HTTP (Milestones 7 and 8)

### US-13: Lock OpenAPI

As a client author,
I want `conexus-openapi.yaml` to match the working in-process API,
so that HTTP and in-process share one contract.

### US-14: Serve the API

As an agent,
I want CRUD over HTTP with no authentication,
so that any local process can talk to Conexus.

Done when create, read, update, delete, and lookup work over HTTP the same as in process. 404 when missing. 409 when the system is not a terms list.

## Sprint 4 - Clients (Milestone 9)

### US-15: HTTP binary

As a host,
I want `conexus serve` so the library can run as a local service.

### US-16: C bindings

As a Python or C host,
I want a C ABI that wraps the same Rust library.

### US-17: JavaScript client

As a web host,
I want a small JS client that calls the HTTP API (SQLite cannot ship inside browser WASM in v1).

Not in these sprints: publish to crates.io or GitHub Releases (needs your login). That work is planned in [[distribution-plan]] as Sprint 5.
