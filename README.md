## Purpose

The purpose of Conexus is to help people and software use the same terminology for things in order to improve the quality of human life.

## The Problem

People use different words for the same thing, and the same word for different things. Search misses records. Teams talk past each other. Software and AI agents guess at meanings. Training stays slow because there is no single agreed list of what the project means. That costs sales, causes expensive mistakes, and leaves knowledge disconnected.

## Core Concepts

A knowledge type is a way of organizing and structuring information for the semantic web. There are many knowledge types. The first one Conexus implements is a **glossary**: a flat set of agreed terms, with no relationships between them. A term inside it is an official word plus a definition. In the API the type id is `glossary`. The old id, `terms-list`, still works when you make a list.

A **taxonomy** is a tree over the terms of one glossary. It has three parts: the tree, one plain sentence that says the rule the terms are grouped by (the taxonomy hierarchy strategy), and the definitions from the glossary. One glossary can have many taxonomies. Each taxonomy has its own sentence and its own tree. To make one, drag a glossary onto Taxonomies.

A glossary is promoted to a **SKOS list**. The list gets a namespace and each term gets a fixed id, so software can name a term and not only read it. A tree stays a tree. It follows W3C SKOS. This type was called a controlled vocabulary before; the old type id, `controlled-vocabulary`, still works.

## Technical Philosophy

Simple, fast, and embedded everywhere.

## Technical Architecture

Conexus also includes a reporting engine that turns what you have written into branded output, such as training material and glossaries.

- **Local first and self contained.** One Rust binary holds the library, the HTTP server, the command line tool, and the visual editor. Everything lives in one bundled SQLite file. There is no cloud service, no account, and no extra runtime.
- **One core across every surface.** Rust in process, C, Python, JavaScript, the command line, the REST API in [api/conexus-openapi.yaml](api/conexus-openapi.yaml), and the embedded plain HTML, CSS, and JavaScript visual editor all run the same code so they cannot drift apart.
- **Versioned by default.** Every change writes a history snapshot with who made it and when. Nothing is overwritten in silence, and you can restore any edit.
- **Progressive structure on open standards.** Start with a flat glossary, layer on taxonomies, and promote in place to W3C SKOS when software needs fixed ids and a namespace.
- **Human in the loop and safe locally.** Automated imports and document extraction always land as drafts for a person to publish. Sensitive settings such as model keys stay off the web surface.

- Engineering rules: [AGENTS.md](AGENTS.md)
- API contract: [api/conexus-openapi.yaml](api/conexus-openapi.yaml)
- How we test: [docs/testing/testing.md](docs/testing/testing.md)
- Run Conexus in the container of your app: [docs/same-container.md](docs/same-container.md)

---

## 1. Install

### The Short Way

```bash
curl -fsSL https://raw.githubusercontent.com/terrancemacgregor/conexus/main/install.sh | sh
```

That picks the build for your machine, verifies the published checksum, and puts one binary in `~/.local/bin` with no Rust or root required. Read [install.sh](install.sh) for environment settings (`CONEXUS_VERSION`, `CONEXUS_INSTALL_DIR`, `GITHUB_TOKEN`). Builds are published for macOS (Apple silicon and Intel) and Linux (x86_64 and ARM).

### From Source

```bash
git clone https://github.com/terrancemacgregor/conexus.git
cd conexus
cargo install --path .
```

Run `conexus --help` to see all commands and options.

---

## 2. Run the Visual Editor

Start the local server:

```bash
conexus serve
```

Open <http://127.0.0.1:8787> in a browser. Click **Documentation** at the bottom of the left rail for the live editor guide, API reference, and interactive tutorial. Stop the server with `Ctrl+C`, and run `conexus serve --help` for server flags (`--db`, `--bind`, `--name`).

**Security warning.** The server has no login and no API key. Any program on your machine can read and change your terms. Keep the bind address on `127.0.0.1` and do not expose it on a public network.

---

## 3. Use the Command Line

Everything Conexus does works from the command line with no server running. Run `conexus --help` or `conexus <command> --help` for full flags and options.

```bash
conexus lists
conexus terms "Company glossary"
conexus read handbook.md --into "Company glossary" --yes
conexus promote "Company glossary" --namespace https://example.com/vocab/glossary/ --prefix glossary --dry-run
conexus export "Company glossary" --format turtle
```

Imported terms always land as drafts for a person to publish. Model configuration (`conexus model --help`) stays on the command line rather than the web editor so local web traffic cannot redirect document extraction.

---

## 4. Use the REST API

The visual editor uses the same JSON REST API you can call directly. Every change records the caller from the `X-Conexus-User` header.

```bash
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems   -H "content-type: application/json"   -d '{"name":"Company glossary","type":"glossary","supported_language":"en"}'
```

See [api/conexus-openapi.yaml](api/conexus-openapi.yaml) for the complete, authoritative route and schema contract.

---

## 5. Embed the Library in a Rust Project

Add the crate, then call it directly. No server needed.

```rust
use conexus::{Conexus, TYPE_GLOSSARY, LIFECYCLE_PUBLISHED_ID};

let db = Conexus::open_default()?;      // or Conexus::open_path("./my-terms.sqlite")?
db.seed_lookups()?;

let system = db.create_system("Company glossary", TYPE_GLOSSARY, "en", LIFECYCLE_PUBLISHED_ID)?;

db.create_term(
    &system.id,
    "Car",
    "A wheeled vehicle that moves independently, with at least three wheels, powered mechanically, steered by a driver and mostly for personal transportation.",
    LIFECYCLE_PUBLISHED_ID,
)?;

let car = db.get_term_by_word(&system.id, "Car")?;
println!("{}: {}", car.word, car.definition);
```

The default database file is `conexus.sqlite` in the current folder. Pass a path to `open_path` to change it.

The in-process path and the HTTP path run the same code. They cannot drift apart.

---

## 6. Other Languages

| Language | How to call Conexus | File |
|---|---|---|
| C, C++ | Link the shared library and use the header | `include/conexus.h` |
| Python | Call the HTTP server, or load the shared library | `clients/python/conexus.py` |
| JavaScript | Call the HTTP server | `clients/js/conexus.js` |

SQLite does not fit inside browser WebAssembly in this version, so browser code must call the HTTP server.

---

## 7. Versions

Conexus versions four things on purpose.

- **The crate**: the whole library, for example `conexus v0.1.0`.
- **The database schema**: the table structure, for example `schema-v2`.
- **The API contract**: the OpenAPI file, for example `openapi-v1`.
- **Each item**: every system and every term keeps its own version history.

Every change to a system or a term writes a snapshot. That is how `POST /v1/objects/{id}/restore` can undo a bad edit without losing the history.

---

## 8. Develop

```bash
cargo test                              # run every test
cargo clippy --all-targets -- -D warnings
cargo run --example init_db             # make a fresh database file
```

The test page in `scripts/test-page` runs the suite in a browser and shows a pass or fail banner:

```bash
./scripts/test-page/start.sh
```

---

## 9. Sample Definitions

The sample terms in the tutorial, the editor and the tests are car words.
Their definitions come from [Wiktionary](https://en.wiktionary.org), under the
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) license. Some
definitions are cut to one sentence.

| Term | Source |
|---|---|
| Car | https://en.wiktionary.org/wiki/car |
| Engine | https://en.wiktionary.org/wiki/engine |
| Tire | https://en.wiktionary.org/wiki/tire |
| Spare tire | https://en.wiktionary.org/wiki/spare_tire |
| 4 wheel drive | https://en.wiktionary.org/wiki/four-wheel_drive |

## 10. License

MIT. See [LICENSE](LICENSE).
