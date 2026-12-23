# Run Conexus in the same container as your app

[[home]]

Conexus is one program and one database file. It does not need a container
of its own. This page shows how to put it in the container of your app.

There are two ways. Use the first way for an app in any language. Use the
second way for a Rust app.

## Way 1: add the program to the image of your app

Conexus runs beside your app, in the same container. Your app calls it at
`http://127.0.0.1:8787`.

1. Copy [examples/same-container/start.sh](../examples/same-container/start.sh) into your project.
2. Open [examples/same-container/Dockerfile](../examples/same-container/Dockerfile).
3. Copy the Conexus lines into the Dockerfile of your app.
4. Set the last line to `CMD ["start.sh", ...]`, followed by the command that starts your app.
5. Build the image: `docker build -t my-app .`
6. Run the image: `docker run -p 3000:3000 -v my-terms:/data my-app`

Your app is the main process. When your app stops, the container stops.

### Rules

- Use a Debian or Ubuntu base image. The Conexus builds do not run on Alpine.
- Keep the bind address on `127.0.0.1`. Conexus has no login.
- Do not publish port 8787. Only your app must call Conexus.
- Mount a volume on `/data`. Without a volume, the terms are lost when the container is removed.

### Settings

| Setting | What it does | Default |
|---|---|---|
| `CONEXUS_DB` | The path of the database file | `conexus.sqlite` in the work folder |
| `CONEXUS_NAME` | The project name that the editor shows | `My app` |
| `CONEXUS_VERSION` | The version that the build installs, such as `v0.3.0` | The newest release |

### Open the editor

The editor is at port 8787 inside the container. To open it from your
machine, change the bind address to `0.0.0.0:8787` in `start.sh` and add
`-p 127.0.0.1:8787:8787` to the `docker run` command. Do this on your own
machine only.

## Way 2: build Conexus into a Rust app

No second program runs. Your app opens the database file directly.

1. Add the library: `cargo add conexus --git https://github.com/terrancemacgregor/conexus`
2. Open the database in your code:

```rust
let db = conexus::Conexus::open_path("/data/conexus.sqlite")?;
db.seed_lookups()?;
let hits = db.search_terms("tire")?;
```

Section 5 of the [README](../README.md) shows more of the library.
