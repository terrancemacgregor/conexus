# Testing

[[home]] · [[fullplan]]

How we test Conexus, and why it is built this way. One page. Read it before adding a test.

## The rule

**Test the interface, not the inside.** A test may only call what a real caller can call:
the in-process library API, or the REST API. It must not reach into SQL, private
functions, or the shape of a row. That way we are free to change how anything works
inside, and the tests still say whether the product works.

## The shape

One scenario, two drivers.

A scenario is written once, in plain steps, as a story a person could act out: make a
glossary, add three words, change one, put it back, delete one, read the report. It is
then run twice, against two drivers:

| Driver | What it calls | Why it is there |
|---|---|---|
| Library | `Conexus` in process | This is what an embedding project uses |
| REST | the axum router, in memory, no port | This is what agents and other programs use |

Both drivers answer the same small set of verbs and return the same JSON, so a scenario
cannot tell which one it is talking to. If HTTP ever behaves differently from the
library, one scenario fails on one driver and passes on the other, and the drift is
named on the spot. That check is the whole point of the two-driver shape, and the plan
asks for it: OpenAPI is the contract for both surfaces.

Faults are compared the same way. Each driver turns its own error into one of four
words, so a scenario says what it expects in plain language and does not care whether
the answer came back as a Rust enum or a status code:

| Fault | Library | REST |
|---|---|---|
| `NotFound` | `ConexusError::NotFound` | 404 |
| `Conflict` | wrong type for the route, duplicate word or label, a loop, too deep, a concept with others under it | 409 |
| `Refused` | blank field, field too long, too many labels or levels, an unusable base address | 400 |
| `Other` | anything else | any other failure |

## The framework

Plain `cargo test`. Nothing else to install, nothing to learn, and it runs on every
machine that can build the crate.

- `tokio::test` for async, which the REST driver needs.
- `tower::ServiceExt::oneshot` to call the router in memory. No port, no server process,
  no waiting, no flaky sockets.
- `tempfile` for a fresh SQLite file per test, so tests never share state and can run in
  any order or at the same time.
- `serde_json::Value` as the one currency between drivers.

We deliberately do not use a mocking library. There is nothing worth mocking: the store
is a local file, and a real one is faster than a fake.

## What lives where

| File | Holds |
|---|---|
| `tests/support/mod.rs` | The two drivers and the fault mapping. No assertions. |
| `tests/scenario.rs` | Scenarios. Each one runs on both drivers. |
| `tests/http_api.rs` | Things only HTTP has: routes, headers, query strings, the editor deep links, `/v1/limits`, `/v1/endpoints`. |
| `src/lib.rs` tests | A thin layer for things below the interface, such as the schema version and migrations. Keep this small. |
| `tests/migration.rs` | Opens a database written by v0.1.0 (`tests/fixtures/v0.1.0.sql`, a dump of a real file) and checks nothing was lost. The only test that writes SQL, and only to lay down the old file. |

## Adding a test

1. Write it as a scenario in `tests/scenario.rs` if a real caller could do it.
2. Only if the behaviour exists at one surface alone, put it in `tests/http_api.rs`.
3. If it needs a new verb, add the verb to both drivers before writing the scenario. A
   verb that only one driver can answer is a hole in the product, not a testing problem.

## What we do not test yet, and why

- **The editor in a browser.** It is one HTML file that calls the same REST API the
  scenarios cover. When it grows its own logic worth protecting, add browser tests then,
  not before.
- **OpenAPI conformance.** The YAML is written from proven behaviour by hand. A check
  that every route in `ENDPOINTS` appears in the YAML is worth adding when routes start
  changing often.
- **Load and size.** Field limits are tested. How Conexus behaves with a million terms is
  a question for when somebody has a million terms.

## Running them

```bash
cargo test                 # everything
cargo test --test scenario # the scenarios, on both drivers
cargo test -- --nocapture  # with output, when a scenario is being difficult
```
