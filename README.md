# Conexus

Conexus is a local knowledge-based system library. It gives a project one agreed list of words and what they mean, so that people, software, and agents all use the same language.

The first knowledge type is a **terms list**, which is a glossary. It holds each word your team uses and the one meaning everybody has agreed on. That way nobody has to guess, and two teams cannot use the same word to mean different things.

Conexus runs on your machine. It stores everything in one SQLite file. It has no cloud service and no account.

- Full plan: [docs/architecture/fullplan.md](docs/architecture/fullplan.md)
- How it ships: [docs/distribution/distribution-plan.md](docs/distribution/distribution-plan.md)
- API contract: [api/conexus-openapi.yaml](api/conexus-openapi.yaml)

---

## 1. Before you start

You need Rust. If you do not have it:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then get the code and build it:

```bash
git clone https://github.com/terrancemacgregor/ebedded-dictionary.git
cd ebedded-dictionary
cargo build --release
```

The build makes `target/release/conexus`. That one file is the server and the command line tool.

---

## 2. Run the visual editor

This is the fastest way to see what Conexus does.

**Step 1.** Start the server:

```bash
cargo run --bin conexus -- serve
```

You will see this:

```
conexus listening on http://127.0.0.1:8787 (no authentication). db=/path/to/conexus.sqlite
```

**Step 2.** Open <http://127.0.0.1:8787> in a browser.

**Step 3.** Use the editor:

| What you want to do | How to do it |
|---|---|
| Learn what the pieces are | Click **Help** at the foot of the left rail |
| Make a knowledge system | Click **+** on a group in the left rail, or **+** at the top to pick a type |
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
| See the branded report | Open the **...** menu, then **Open report** |
| See every system at once | Click **Overview report** at the foot of the left rail |
| Change who you are | Click your name at the foot of the left rail |

### Page addresses

Every page has its own address, so you can bookmark a word or paste a link to it.

| Address | Page |
|---|---|
| `/` | Home. Opens the first knowledge system |
| `/help` | What the pieces are, and the kinds of knowledge system that exist |
| `/k/{system}` | One knowledge system and its terms |
| `/k/{system}/t/{term}` | One term, with its definition and its full history |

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

The left rail groups systems by type, so a terms list sits under **Terms lists**. Right now that is the only type, and the Help page lists the other kinds of knowledge system that exist and are not built yet. The editor is built the same way the API is: when the API gains a type, the type gets its own group in the rail and its own card in the **+** dialog.

The whole editor is one HTML page built into the binary, so there is nothing to install and no build step. Its icons come from [Lucide](https://lucide.dev) and are inlined for the same reason.

**Step 4.** Stop the server with `Ctrl+C`.

### Options

```bash
cargo run --bin conexus -- serve --db ./my-terms.sqlite --bind 127.0.0.1:9000 --name "Acme"
```

| Option | What it does | Default |
|---|---|---|
| `--db PATH` | Which database file to use | `conexus.sqlite` in the current folder |
| `--bind HOST:PORT` | Where the server listens | `127.0.0.1:8787` |
| `--name PROJECT` | The project name printed on reports | `Conexus` |

**Security warning.** The server has no login and no API key. Any program on your machine can read and change your terms. Keep the bind address on `127.0.0.1`. Do not put this server on a public network.

---

## 3. Use the REST API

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
| `GET /v1/knowledge-based-systems/{id}/report` | Branded HTML for one list |
| `GET /v1/reports/overview` | Branded HTML for every list |
| `GET /v1/objects/{objectId}/versions` | List every saved version of one object, oldest first |
| `POST /v1/objects/{objectId}/restore` | Put an object back to an earlier version |

Error codes:

- `404` means the system or the term does not exist.
- `409` means the system is not a terms list, or that word is already in the list.

`api/conexus-openapi.yaml` is the full contract. It covers both the HTTP calls and the in-process calls.

---

## 4. Embed the library in a Rust project

Add the crate, then call it directly. No server needed.

```rust
use conexus::{Conexus, TYPE_TERMS_LIST, LIFECYCLE_PUBLISHED_ID};

let db = Conexus::open_default()?;      // or Conexus::open_path("./my-terms.sqlite")?
db.seed_lookups()?;

let system = db.create_system("Company glossary", TYPE_TERMS_LIST, "en", LIFECYCLE_PUBLISHED_ID)?;

db.create_term(
    &system.id,
    "Car",
    "A road vehicle with four wheels that carries people.",
    LIFECYCLE_PUBLISHED_ID,
)?;

let car = db.get_term_by_word(&system.id, "Car")?;
println!("{}: {}", car.word, car.definition);
```

The default database file is `conexus.sqlite` in the current folder. Pass a path to `open_path` to change it.

The in-process path and the HTTP path run the same code. They cannot drift apart.

---

## 5. Other languages

| Language | How to call Conexus | File |
|---|---|---|
| C, C++ | Link the shared library and use the header | `include/conexus.h` |
| Python | Call the HTTP server, or load the shared library | `clients/python/conexus.py` |
| JavaScript | Call the HTTP server | `clients/js/conexus.js` |

SQLite does not fit inside browser WebAssembly in this version, so browser code must call the HTTP server.

---

## 6. Versions

Conexus versions four things on purpose. See section 13 of [the full plan](docs/architecture/fullplan.md).

- **The crate**: the whole library, for example `conexus v0.1.0`.
- **The database schema**: the table structure, for example `schema-v2`.
- **The API contract**: the OpenAPI file, for example `openapi-v1`.
- **Each item**: every system and every term keeps its own version history.

Every change to a system or a term writes a snapshot. That is how `POST /v1/objects/{id}/restore` can undo a bad edit without losing the history.

---

## 7. Develop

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

## 8. License

MIT.
