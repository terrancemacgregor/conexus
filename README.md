## Purpose

The purpose of Conexus is to help people and software use the same terminology for things in order to improve the quality of human life.

## The Problem

People use different words for the same thing, and the same word for different things. Search misses records. Teams talk past each other. Software and AI agents guess at meanings. Training stays slow because there is no single agreed list of what the project means. That costs sales, causes expensive mistakes, and leaves knowledge disconnected.

## Core Concepts

A knowledge type is a way of organizing and structuring information so it makes sense to humans.

- **Term**: A word plus a definition, and the simplest knowledge type.
- **Glossary**: A collection of agreed terms and their definitions.
- **Taxonomy**: A tree that organizes the terms from a glossary according to one clear grouping rule.
- **Thesaurus**: A structured vocabulary that connects terms through broader, narrower, related, and preferred-term relationships.
- **SKOS**: A glossary promoted with a namespace and permanent IDs for every term so software and AI agents can reference each term unambiguously.

## Technical Philosophy

Simple, fast, and embedded everywhere.

## Technical Architecture

Conexus ships as two local artifacts on disk: one compiled binary (`conexus`) and one SQLite file (`conexus.sqlite`). No cloud service, separate database, or container is required.

```mermaid
flowchart LR
    subgraph Callers
        direction TB
        apps["Apps & Agents"]
        human["Human"]
        cli["Command Line"]
    end

    subgraph ConexusLocal["Conexus Local"]
        web["Web Viewer"]
        rest["REST API"]
        core["Conexus Core<br/>(Reporting Engine)"]
        web --> rest
        rest --> core
    end

    db[("SQLite<br/>conexus.sqlite")]

    apps --> rest
    human --> web
    cli --> core
    core --> db
```

- **Visual Editor**: Embedded web UI served locally at `127.0.0.1:8787` for people to browse and edit terms.
- **Local HTTP REST Server**: Single JSON API (described in [api/conexus-openapi.yaml](api/conexus-openapi.yaml)) used by the visual editor, apps, and AI agents.
- **Single Local Binary (`conexus`)**: Bundles the visual editor, REST server, core engine, reporting engine, and CLI into one file.
- **Local SQLite File (`conexus.sqlite`)**: Stores every knowledge system, term, and version snapshot locally.

- Engineering rules: [AGENTS.md](AGENTS.md)
- API contract: [api/conexus-openapi.yaml](api/conexus-openapi.yaml)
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

## 5. Versions

Conexus versions four things on purpose.

- **The crate**: the whole library, for example `conexus v0.1.0`.
- **The database schema**: the table structure, for example `schema-v2`.
- **The API contract**: the OpenAPI file, for example `openapi-v1`.
- **Each item**: every system and every term keeps its own version history.

Every change to a system or a term writes a snapshot. That is how `POST /v1/objects/{id}/restore` can undo a bad edit without losing the history.
