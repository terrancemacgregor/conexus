# Conexus

**The edge hiding in plain sight: your connected terms.**

## Purpose

Conexus gives a project one local source of truth for its agreed terms and how they relate. The store is one SQLite file. There is no cloud service and no account. People use a visual editor. Agents and programs use a REST API, or they call the library in process.

## The problem

People use different words for the same thing, and the same word for different things. Search misses records. Teams talk past each other. Software and AI agents guess at meanings. Training stays slow because there is no single agreed list of what the project means. That costs sales, causes expensive mistakes, and leaves knowledge disconnected.

## Technical philosophy

Simple, fast, and embeddable everywhere.

- **Local first and self contained.** One binary holds the library, the server, the command line tool, and the visual editor. Everything lives in one SQLite file. There is no cloud service, no account, and no extra runtime.
- **One core across every surface.** Rust in process, C, Python, JavaScript, the command line, the REST API in [api/conexus-openapi.yaml](api/conexus-openapi.yaml), and the visual editor all run the same code. They cannot drift apart.
- **Versioned by default.** Every change writes a history snapshot with who made it and when. Nothing is overwritten in silence. You can restore any edit.
- **Progressive structure on open standards.** Teams start with a simple glossary. They add taxonomies. They promote a list in place to W3C SKOS when software needs fixed ids and a namespace.
- **Human in the loop and safe locally.** Automated imports and extraction always land as drafts for a person to publish. Sensitive settings such as model keys stay off the web surface.

A knowledge type is a way of organizing and structuring information for the semantic web. There are many knowledge types. The first one Conexus implements is a **glossary**: a flat set of agreed terms, with no relationships between them. A term inside it is an official word plus a definition. In the API the type id is `glossary`. The old id, `terms-list`, still works when you make a list.

A **taxonomy** is a tree over the terms of one glossary. It has three parts: the tree, one plain sentence that says the rule the terms are grouped by (the taxonomy hierarchy strategy), and the definitions from the glossary. One glossary can have many taxonomies. Each taxonomy has its own sentence and its own tree. To make one, drag a glossary onto Taxonomies.

A glossary is promoted to a **SKOS list**. The list gets a namespace and each term gets a fixed id, so software can name a term and not only read it. A tree stays a tree. It follows W3C SKOS. This type was called a controlled vocabulary before; the old type id, `controlled-vocabulary`, still works.

Conexus also includes a reporting engine that turns what you have written into branded output, such as training material and glossaries.

- Engineering rules: [AGENTS.md](AGENTS.md)
- API contract: [api/conexus-openapi.yaml](api/conexus-openapi.yaml)
- How we test: [docs/testing/testing.md](docs/testing/testing.md)
- Run Conexus in the container of your app: [docs/same-container.md](docs/same-container.md)

---

## 1. Install

### The short way

```bash
curl -fsSL https://raw.githubusercontent.com/terrancemacgregor/conexus/main/install.sh | sh
```

That works out which build fits your machine, checks the download against the published checksum, and puts one file in `~/.local/bin`. It needs no Rust and nothing runs as root. A download that does not match its checksum is thrown away rather than installed. Read [install.sh](install.sh) first if you would rather see what it does; it is short on purpose.

| Setting | What it does |
|---|---|
| `CONEXUS_VERSION=v0.3.0` | Install that exact version instead of the newest |
| `CONEXUS_INSTALL_DIR=/usr/local/bin` | Put it somewhere else |
| `GITHUB_TOKEN` | Only needed if GitHub rate limits you. `gh auth token` prints one |

Builds are published for macOS on Apple silicon and Intel, and Linux on 64 bit Intel/AMD and ARM. Anything else builds from source.

### From source

You need Rust. If you do not have it:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then:

```bash
git clone https://github.com/terrancemacgregor/conexus.git
cd conexus
cargo install --path .
```

That puts `conexus` on your PATH. To build without installing, `cargo build --release` makes `target/release/conexus`. Either way it is one file: the library, the server, and the command line tool.

```bash
conexus --help
```

---

## 2. Run the visual editor

This is the fastest way to see what Conexus does.

**Step 1.** Start the server:

```bash
conexus serve
```

You will see this:

```
conexus listening on http://127.0.0.1:8787 (no authentication). db=/path/to/conexus.sqlite
```

**Step 2.** Open <http://127.0.0.1:8787> in a browser.

**Step 3.** Use the editor:

| What you want to do | How to do it |
|---|---|
| Learn what the pieces are | Click **Documentation** at the foot of the left rail |
| Make a knowledge system | Click **+** on a group in the left rail, or **+** at the top to pick a type |
| Say what a system is for | Open it and click the pencil on the strip under the toolbar. It saves as you type |
| Write the detailed description | Open the **About** tab. It has no practical limit, and every save is versioned with your name |
| Open one | Click its name in the left rail |
| See every term in every list | Click **Terms** in the Simple section of the left rail. Type in the search box to filter the list. Click a term to see each list that holds it |
| See the logo, the characters and the colours | Click your name at the bottom of the left rail, then **Brand kit** |
| Hide a whole group | Click the group name, such as **Glossaries** |
| Make the left rail wider or narrower | Drag the right edge of the rail. Double-click the edge to go back to the usual width |
| Hide the left rail | Click the arrow next to the logo. The group icons stay, so you can still get back |
| Rename one | Click its name in the toolbar and type |
| Change its status | Use the status box next to the name |
| Put a term below another term | Drag the row of the term onto the row of the parent term. This works in a taxonomy, a thesaurus and a SKOS list. A glossary has no tree |
| Move a term back to the top of the list | Drag the row onto the place above the table |
| See the tree as a picture | Click **Map** in the toolbar. Each term in the tree is a box, and a line joins it to its parent |
| Change the tree in the picture | Drag a box onto another box. The terms that are not in the tree wait in a tray below the picture |
| Change a term in the picture | Click the box. Type the new term or the new definition, then click **Save** |
| Go back to the table | Click **Outline** in the toolbar |
| Close a branch of the tree | Click the arrow next to the parent term. Click **Close all** or **Open all** to do each branch |
| Start a taxonomy from a glossary | Drag the glossary onto **Taxonomies** in the left rail. The glossary opens with a hint |
| Archive a list | Right-click the list in the left rail, then click **Archive**. The list leaves every page. It stays in the database |
| Restore an archived list | Open **Archived** at the bottom of the left rail. Click the list, then click **Restore** |
| Read what a type is, such as a taxonomy | Click the help mark on its row in the left rail, or right click the row. A window shows the explainer |
| Make a term on the Terms page | Click **Add term**, type the term and the definition, and select the list that gets it |
| Add a word | Click **Add term**. A new row opens at the top of the table |
| Open one word on its own page | Click the word |
| Change a word in the table | Click the pencil on that row, or double click the row |
| Remove a word | Click the cross on that row |
| Find a word | Type in the search box, or press `/` |
| Sort the table | Click **Word**, **Definition**, or **Status** in the header |
| Jump between words | Open any word. The rail beside it lists them all |
| See what a word used to say | Open the word. Its history is under the definition |
| See who changed a word | Look at the **Who** column in that history |
| Undo a bad edit | Click **Restore** on an older version |
| See a report | Click **Reports** at the foot of the left rail. It opens in the middle panel, so the rail stays put |
| Save or print a report | Open the report, then click **Printable page** |
| Read the API | Click **Documentation**, then **API** |
| Change who you are | Click your name at the foot of the left rail |

### Page addresses

Every page has its own address, so you can bookmark a word or paste a link to it.

| Address | Page |
|---|---|
| `/` | Home. Opens the first knowledge system |
| `/docs` | The documentation, with a page per topic in its own rail |
| `/docs/{topic}` | One documentation page, such as `/docs/api` |
| `/terms` | Each term in each list |
| `/terms/{term}` | One term on the Terms page |
| `/glossaries/{list}` | One glossary and its terms |
| `/taxonomies/{list}` | One taxonomy and its terms. Add `?view=map` to open the Map |
| `/thesauri/{list}` | One thesaurus and its terms |
| `/skos/{list}` | One SKOS list and its terms |
| `/ontologies/{list}` | One ontology |
| `/taxonomies/{list}/terms/{term}` | One term, with its definition and its full history. Each type of list has this address |
| `/taxonomies/{list}/about` | What that list is for, in full, with its history |
| `/taxonomies/{list}/reports/{report}` | One report about one list |
| `/reports` | Every report |
| `/reports/{report}` | One report about the whole project |

The first part of an address is the type of the list. An address with the wrong type goes to the correct address. The first form of these addresses, `/k/{system}` and `/r`, still works.

`k` marks a knowledge system and `t` marks a term, so you can tell what an address points at by reading it.

Each id is shortened to the first 8 characters, the way git shortens a commit hash. If two ids ever started with the same 8 characters, the editor uses more of them. A full id always works too, so a link never breaks.

### Who changed what

Every change writes a version row that records the time and the person. The server has no login, so the caller says who it is with an `X-Conexus-User` header:

```bash
curl -X PATCH http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items/$TERM_ID \
  -H 'content-type: application/json' \
  -H 'x-conexus-user: Terry MacGregor' \
  -d '{"definition":"A road vehicle that carries people."}'
```

The editor asks for your name the first time you open it and keeps it in your browser. A caller that sends no header is stored as unknown, and the history shows that row as **not recorded** rather than blaming the wrong person.

Times are stored in UTC and shown in the time zone of the browser reading them. Hover over a time to see the stored UTC value.

The editor opens read-only, so you can look up a word without anything getting in the way. Editing appears only on the row you are changing. Inside a row, `Enter` saves and `Escape` cancels.

The left rail groups systems by type, so a glossary sits under **Glossaries** and a SKOS list sits under **SKOS lists**. The editor is built the same way the API is: when the API gains a type, the type gets its own group in the rail, its own card in the **+** dialog, and its own page in the documentation.

### Promote a glossary to a SKOS list

Open a glossary and click **Promote**. Type the namespace and the prefix. The page shows the concept id that each term will get, and every problem that blocks the promotion. You can change each concept id there. Nothing changes until you click **Promote** in the dialog.

Promotion changes the list in place, so the list and its terms keep their ids. It only goes up: there is no way back to a glossary. After promotion, **Export SKOS** gives the list as a Turtle file. The documentation in the editor has a page on this, at `/docs/skos`.

Click your name at the bottom of the left rail, then **Tutorial**. The tutorial shows it step by step. Every word the tutorial shows is in one file, [src/ui/tutorial.md](src/ui/tutorial.md), so you can rewrite the words and change no code. When Conexus runs from source, save the file and load the page again to see the change. The tutorial makes a practice list and takes you through a promotion one click at a time: the namespace, the prefix, two problems to fix, the promotion, and the export. The practice list is a short list of car parts. The tutorial changes only that list. The list stays after the tutorial, so you can look at it later, and the next run of the tutorial replaces it.

### Limits

The server decides how much text each field takes and refuses anything longer with a 400 that names the field. It publishes those numbers at `/v1/limits`, and the editor reads them at start up so a browser stops you at the same point the server would. That way one pasted page cannot break a screen or fill the database.

A long definition is shown in the table as its first three lines and then an ellipsis, so one entry can never push the rest off the screen. Open the word to read all of it.

The whole editor is one HTML page built into the binary, so there is nothing to install and no build step. Its icons come from [Lucide](https://lucide.dev) and are inlined for the same reason.

**Step 4.** Stop the server with `Ctrl+C`.

### Options

```bash
conexus serve --db ./my-terms.sqlite --bind 127.0.0.1:9000 --name "Acme"
```

| Option | What it does | Default |
|---|---|---|
| `--db PATH` | Which database file to use | `conexus.sqlite` in the current folder |
| `--bind HOST:PORT` | Where the server listens | `127.0.0.1:8787` |
| `--name PROJECT` | The project name printed on reports | `Conexus` |

**Security warning.** The server has no login and no API key. Any program on your machine can read and change your terms. Keep the bind address on `127.0.0.1`. Do not put this server on a public network.

---

## 3. Use the command line

Everything Conexus does can be done with no browser and no server running. Run these in the folder that holds your database, or add `--db PATH` to any of them.

```bash
conexus lists                 # every knowledge system here
conexus terms "Company glossary"
```

### Promote a list and export it

```bash
# Look, and change nothing
conexus promote "Company glossary" --namespace https://example.com/vocab/glossary/ --prefix glossary --dry-run

# Promote
conexus promote "Company glossary" --namespace https://example.com/vocab/glossary/ --prefix glossary

# The SKOS file, in Turtle
conexus export "Company glossary" --format turtle
```

| Option | What it does |
|---|---|
| `--namespace URL` | The web address of the list. It starts with `http://` or `https://` and ends in `/` or `#`. It cannot change after promotion |
| `--prefix NAME` | The short name for the namespace. Lowercase letters, digits and underscores, and the first one is a letter |
| `--id WORD=CONCEPT_ID` | Use this concept id for this word, in place of the one made from the word. Can be given more than once |
| `--dry-run` | Show the concept ids and the problems. Change nothing |

A promotion is refused while a problem remains, such as two terms with the same concept id.

### Read a document into a list

Most teams already wrote their words down somewhere. Point Conexus at that file and it finds the terms it defines.

```bash
# Look, and write nothing
conexus read handbook.md --into "Company glossary"

# Put the new ones on the list as drafts
conexus read handbook.md --into "Company glossary" --yes
```

| Option | What it does |
|---|---|
| `--into <list>` | Mark each word against this list: new, already the same, or says something else. A name, or the start of an id |
| `--yes` | Actually write. Without it, nothing is written |
| `--replace` | Also take the words that say something else. The old wording stays in the history |
| `--no-model` | Plain reading only. Calls nobody and costs nothing |
| `--json` | Print what it found as JSON, for a script |

With no `--into`, `--yes` makes a new list named after the file, so an import can never damage a list you did not name. New words always land as **drafts**: a word found in a file is a suggestion, and only a person publishes.

### Set up the model

Two passes run when you read a document. The first is plain reading of the shapes that are already a definition, and it costs nothing. The second sends the prose to a language model. That second pass needs a model set up.

```bash
conexus model providers                                  # what Conexus can call
conexus model set --provider xai --keychain MY_KEY_ITEM  # read the key from the keychain
conexus model models                                     # what your key can reach
conexus model set --model grok-4.5
conexus model test                                       # one tiny call, to prove it
```

Where the key comes from, in order:

1. The `CONEXUS_API_KEY` environment variable. This beats everything.
2. A keychain item, if you named one with `--keychain`. Read at the moment of the call, so nothing secret is written to the database. macOS only.
3. The database, if you used `--key` or `--key-stdin`.

A model running on your own machine, through Ollama or LM Studio, needs no key at all:

```bash
conexus model set --provider local --model llama3.2
```

A key stored for a service on the internet is never sent to an address on this machine. If you meant to send one to a local server, set `CONEXUS_API_KEY` for that run.

**Why this is not in the editor.** The server has no login, so anything running on your machine can call it. If a web page could change this setup, any of those programs could quietly point the address at a service they own and have your documents sent there. The editor shows you what is set up and the commands to change it, and nothing more.

---

## 4. Use the REST API

The editor uses the same API you can call yourself. Every route returns JSON.

Start the server, then:

```bash
# Make a glossary
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems \
  -H 'content-type: application/json' \
  -d '{"name":"Company glossary","type":"glossary","supported_language":"en"}'

# Keep the id it returns
SYSTEM_ID=<the id from above>

# Add a word
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items \
  -H 'content-type: application/json' \
  -d '{"word":"Car","definition":"A wheeled vehicle that moves independently, with at least three wheels, powered mechanically, steered by a driver and mostly for personal transportation."}'

# List the words
curl http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items

# Find one word
curl "http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items?word=Car"

# Get the branded HTML report
curl http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/report
```

### All routes

| Method and path | What it does |
|---|---|
| `GET /` | The visual editor. `/docs`, `/terms`, `/taxonomies/{list}`, and `/taxonomies/{list}/terms/{term}` serve it too |
| `GET /logo.png` | The brand mark used by the editor |
| `GET /v1/lifecycle-statuses` | List draft, published, and deprecation |
| `GET /v1/knowledge-based-systems` | List every system |
| `POST /v1/knowledge-based-systems` | Make a system |
| `GET /v1/knowledge-based-systems/{id}` | Read one system |
| `PATCH /v1/knowledge-based-systems/{id}` | Change one system |
| `DELETE /v1/knowledge-based-systems/{id}` | Remove one system |
| `POST /v1/knowledge-based-systems/{id}/archive` | Archive one system. It stays in the database |
| `POST /v1/knowledge-based-systems/{id}/restore` | Restore an archived system |
| `GET /v1/knowledge-based-systems/{id}/items` | List the terms. Add `?word=Car` to find one |
| `POST /v1/knowledge-based-systems/{id}/items` | Add a term |
| `GET /v1/knowledge-based-systems/{id}/items/{itemId}` | Read one term |
| `PATCH /v1/knowledge-based-systems/{id}/items/{itemId}` | Change one term |
| `DELETE /v1/knowledge-based-systems/{id}/items/{itemId}` | Remove one term |
| `GET /v1/knowledge-based-systems/{id}/report` | Branded HTML for one list |
| `GET /v1/reports/overview` | Branded HTML for every list |
| `POST /v1/knowledge-based-systems/{id}/import` | Put a batch of terms on a list. New ones land as drafts |
| `POST /v1/knowledge-based-systems/{id}/promote` | Promote a glossary to a SKOS list. Send `"dry_run": true` first to see what it will do |
| `GET /v1/knowledge-based-systems/{id}/export?format=turtle` | A SKOS list as a Turtle file |
| `POST /v1/tools/extract` | Read a document and say what it defines. Writes nothing |
| `GET /v1/tools/extract/config` | Which model this machine calls. Read only: change it with `conexus model set` |
| `GET /v1/objects/{objectId}/versions` | List every saved version of one object, oldest first |
| `POST /v1/objects/{objectId}/restore` | Put an object back to an earlier version |

Error codes:

- `404` means the system or the term does not exist.
- `409` means the system does not hold terms, or that word is already in the list. It also means a promotion is blocked or was already done, or a concept id is already used.

`api/conexus-openapi.yaml` is the full contract. It covers both the HTTP calls and the in-process calls.

---

## 5. Embed the library in a Rust project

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

## 6. Other languages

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

## 9. Sample definitions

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
