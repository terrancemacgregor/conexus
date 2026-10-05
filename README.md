# Conexus

**The edge hiding in plain sight: your connected terms.**

Conexus is an embeddable open source library. It sits in front of a local knowledge organization system. Agents and programs talk to it through a REST API described in OpenAPI, and a project that embeds it can call the same behaviour in process.

A knowledge type is a way of organizing and structuring information for the semantic web. There are many knowledge types. The first one Conexus implements is a **terms list**: a flat set of agreed terms, with no relationships between them. A term inside it is an official word plus a definition, similar to a glossary.

The second is a **concept scheme**, after [W3C SKOS](https://www.w3.org/TR/skos-reference/): a tree of concepts. Each concept has one official label, the other names people use for it, a definition, and at most one concept above it. A scheme can name its levels, such as Component, Feature, and Subfeature, and nothing can go below the last one. It exports as SKOS in Turtle, so other tools can read it.

Conexus also includes a reporting engine that turns what you have written into branded output, such as training material and glossaries.

People use different words for the same thing, and the same word for different things. Search misses records, teams talk past each other, software guesses, and training stays slow because there is no single list of what the project means. That costs sales, causes expensive mistakes, and leaves knowledge disconnected.

A project embeds a version of the library and builds its own local terms list against it. It runs on your machine, stores everything in one SQLite file, and has no cloud service and no account.

- Full plan: [docs/architecture/fullplan.md](docs/architecture/fullplan.md)
- Project rules: [docs/project-rules.md](docs/project-rules.md)
- API contract: [api/conexus-openapi.yaml](api/conexus-openapi.yaml)
- How we test: [docs/testing/testing.md](docs/testing/testing.md)

---

## 1. Install

### The short way

```bash
curl -fsSL https://raw.githubusercontent.com/terrancemacgregor/conexus/main/install.sh | sh
```

That works out which build fits your machine, checks the download against the published checksum, and puts one file in `~/.local/bin`. It needs no Rust and nothing runs as root. A download that does not match its checksum is thrown away rather than installed. Read [install.sh](install.sh) first if you would rather see what it does; it is short on purpose.

| Setting | What it does |
|---|---|
| `CONEXUS_VERSION=v0.1.0` | Install that exact version instead of the newest |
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
| Hide a whole group | Click the group name, such as **Terms lists** |
| Hide the left rail | Click the arrow next to the logo. The group icons stay, so you can still get back |
| Rename one | Click its name in the toolbar and type |
| Change its status | Use the status box next to the name |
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
| `/k/{system}` | One knowledge system and its terms |
| `/k/{system}/about` | What that system is for, in full, with its history |
| `/k/{system}/t/{term}` | One term, with its definition and its full history |
| `/k/{system}/c/{concept}` | One concept in a concept scheme, with its labels, its place in the tree, and its history |
| `/r` | Every report |
| `/r/{report}` | One report about the whole project |
| `/k/{system}/r/{report}` | One report about one knowledge system |

`k` marks a knowledge system, `t` marks a term, and `c` marks a concept, so you can tell what an address points at by reading it.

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

The left rail groups systems by type, so a terms list sits under **Terms lists** and a concept scheme sits under **Concept schemes**. The editor is built the same way the API is: each type gets its own group in the rail, its own card in the **+** dialog, and its own page in the documentation.

### Concept schemes

| What you want to do | How to do it |
|---|---|
| Make one | Click **+** on **Concept schemes** in the left rail |
| Name the levels | Open the **About** tab and type one name per level, top first, such as Component, Feature, Subfeature |
| Add a top concept | Click **Add concept** |
| Add a concept under another | Click the arrow on that row, or **Add under this** on its page |
| Fold a branch away | Click the small arrow beside the concept's name |
| Give a concept other names | Open it, type a name in **Other names**, and press `Enter` |
| Move a concept | Open it and click the pencil beside **Under**. Only places that fit are offered |
| Export it | Click the menu at the top right, then **Export as SKOS (Turtle)** |

A concept's level comes from how deep it sits, so it can never disagree with the tree. A concept cannot be added below the last level, and a concept with concepts under it cannot be deleted until they are moved or deleted.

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
conexus tree "Product structure"            # a concept scheme as an indented tree
conexus export "Product structure" --base https://example.com/product/ --out product.ttl
```

`conexus export` writes a concept scheme as SKOS in Turtle. `--base` starts every address. Without it, addresses look like `urn:conexus:<scheme id>:<concept id>`, which are valid but not on the web. `--published` leaves drafts out, and anything under a draft. Concepts in deprecation stay in, marked `owl:deprecated`, so a reader knows the old word is retired.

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
# Make a terms list
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems \
  -H 'content-type: application/json' \
  -d '{"name":"Company glossary","type":"terms-list","supported_language":"en"}'

# Keep the id it returns
SYSTEM_ID=<the id from above>

# Add a word
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items \
  -H 'content-type: application/json' \
  -d '{"word":"Car","definition":"A road vehicle with four wheels that carries people."}'

# List the words
curl http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items

# Find one word
curl "http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/items?word=Car"

# Get the branded HTML report
curl http://127.0.0.1:8787/v1/knowledge-based-systems/$SYSTEM_ID/report
```

A concept scheme works the same way:

```bash
# Make a concept scheme and name its levels
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems \
  -H 'content-type: application/json' \
  -d '{"name":"Product structure","type":"concept-scheme"}'
SCHEME_ID=<the id from above>
curl -X PUT http://127.0.0.1:8787/v1/knowledge-based-systems/$SCHEME_ID/levels \
  -H 'content-type: application/json' \
  -d '{"levels":["Component","Feature","Subfeature"]}'

# A top concept, then one under it
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems/$SCHEME_ID/concepts \
  -H 'content-type: application/json' \
  -d '{"pref_label":"Blog","definition":"The articles we publish."}'
BLOG_ID=<the id from above>
curl -X POST http://127.0.0.1:8787/v1/knowledge-based-systems/$SCHEME_ID/concepts \
  -H 'content-type: application/json' \
  -d '{"pref_label":"Listen","alt_labels":["Audio"],"definition":"I can listen to an article.","broader_id":"'$BLOG_ID'"}'

# The whole tree, and the same thing as SKOS
curl http://127.0.0.1:8787/v1/knowledge-based-systems/$SCHEME_ID/tree
curl http://127.0.0.1:8787/v1/knowledge-based-systems/$SCHEME_ID/export.ttl
```

### All routes

| Method and path | What it does |
|---|---|
| `GET /` | The visual editor. `/help`, `/k/{system}`, and `/k/{system}/t/{term}` serve it too |
| `GET /logo.png` | The brand mark used by the editor |
| `GET /v1/lifecycle-statuses` | List draft, published, and deprecation |
| `GET /v1/knowledge-based-systems` | List every system |
| `POST /v1/knowledge-based-systems` | Make a system |
| `GET /v1/knowledge-based-systems/{id}` | Read one system |
| `PATCH /v1/knowledge-based-systems/{id}` | Change one system |
| `DELETE /v1/knowledge-based-systems/{id}` | Remove one system |
| `GET /v1/knowledge-based-systems/{id}/items` | List the terms. Add `?word=Car` to find one |
| `POST /v1/knowledge-based-systems/{id}/items` | Add a term |
| `GET /v1/knowledge-based-systems/{id}/items/{itemId}` | Read one term |
| `PATCH /v1/knowledge-based-systems/{id}/items/{itemId}` | Change one term |
| `DELETE /v1/knowledge-based-systems/{id}/items/{itemId}` | Remove one term |
| `GET /v1/knowledge-based-systems/{id}/levels` | The level names of a concept scheme |
| `PUT /v1/knowledge-based-systems/{id}/levels` | Name the levels, top first |
| `GET /v1/knowledge-based-systems/{id}/concepts` | List the concepts. Add `?label=Audio` to find one by any label, or `?broader={conceptId}` for the ones under a concept |
| `POST /v1/knowledge-based-systems/{id}/concepts` | Add a concept |
| `GET /v1/knowledge-based-systems/{id}/concepts/{conceptId}` | Read one concept |
| `PATCH /v1/knowledge-based-systems/{id}/concepts/{conceptId}` | Change one concept, or move it with `broader_id` |
| `DELETE /v1/knowledge-based-systems/{id}/concepts/{conceptId}` | Remove one concept that has nothing under it |
| `GET /v1/knowledge-based-systems/{id}/tree` | The whole concept scheme as nested JSON |
| `GET /v1/knowledge-based-systems/{id}/export.ttl` | The concept scheme as SKOS in Turtle |
| `GET /v1/knowledge-based-systems/{id}/report` | Branded HTML for one list |
| `GET /v1/reports/overview` | Branded HTML for every list |
| `POST /v1/knowledge-based-systems/{id}/import` | Put a batch of terms on a list. New ones land as drafts |
| `POST /v1/tools/extract` | Read a document and say what it defines. Writes nothing |
| `GET /v1/tools/extract/config` | Which model this machine calls. Read only: change it with `conexus model set` |
| `GET /v1/objects/{objectId}/versions` | List every saved version of one object, oldest first |
| `POST /v1/objects/{objectId}/restore` | Put an object back to an earlier version |

Error codes:

- `404` means the system, the term, or the concept does not exist.
- `409` means the system is the wrong type for that route, or the change breaks a rule: a word or preferred label already in use, a concept under itself, a concept below the last level, or a concept deleted while others sit under it.

`api/conexus-openapi.yaml` is the full contract. It covers both the HTTP calls and the in-process calls.

---

## 5. Embed the library in a Rust project

Add the crate, then call it directly. No server needed.

```rust
use conexus::{Conexus, LIFECYCLE_PUBLISHED_ID, TYPE_CONCEPT_SCHEME, TYPE_TERMS_LIST};

let db = Conexus::open_default()?;      // or Conexus::open_path("./my-terms.sqlite")?
db.seed_lookups()?;
let me = Some("Terry MacGregor");       // who made the change, for the history

let system = db.create_system(
    "Company glossary",
    "The words the parts desk uses with customers.",
    TYPE_TERMS_LIST,
    "en",
    LIFECYCLE_PUBLISHED_ID,
    me,
)?;

db.create_term(
    &system.id,
    "Car",
    "A road vehicle with four wheels that carries people.",
    LIFECYCLE_PUBLISHED_ID,
    me,
)?;

let car = db.get_term_by_word(&system.id, "Car")?;
println!("{}: {}", car.word, car.definition);

// A concept scheme: name the levels, then build the tree.
let product = db.create_system("Product structure", "", TYPE_CONCEPT_SCHEME, "en", LIFECYCLE_PUBLISHED_ID, me)?;
db.set_levels(&product.id, &["Component".into(), "Feature".into(), "Subfeature".into()], me)?;
let blog = db.create_concept(&product.id, "Blog", &[], "The articles we publish.", None, LIFECYCLE_PUBLISHED_ID, me)?;
db.create_concept(&product.id, "Listen", &["Audio".into()], "I can listen to an article.", Some(&blog.id), LIFECYCLE_PUBLISHED_ID, me)?;
println!("{}", db.export_turtle(&product.id, Some("https://example.com/product/"), false)?);
```

`cargo run --example product_structure` builds a small product structure and prints it as Turtle.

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

Conexus versions four things on purpose. See section 13 of [the full plan](docs/architecture/fullplan.md).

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

## 9. License

MIT. See [LICENSE](LICENSE).
