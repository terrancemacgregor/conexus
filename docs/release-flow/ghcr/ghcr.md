# Step 5: GHCR (the container image)

[[distribution-plan]] · before: [[pypi]]

GHCR is the GitHub Container Registry. It holds container images next to the code, and it uses the same GitHub logins we already have. No new account and no new bill.

## Input

A `Dockerfile` that builds the `conexus` server binary and runs it, published on the same tag.

The commands that run are:

```
docker build -t ghcr.io/terrancemacgregor/conexus:0.1.0 .
docker push ghcr.io/terrancemacgregor/conexus:0.1.0
```

## Output

A container image at `ghcr.io/terrancemacgregor/conexus`, so anyone can run the server with one command and no build tools.

## What the output looks like

The Packages tab of the repository shows:

```
conexus
ghcr.io/terrancemacgregor/conexus

Tags        0.1.0, 0.1, latest
Platforms   linux/amd64, linux/arm64
Size        18 MB
Published   2 minutes ago
```

A user runs:

```
$ docker run -p 8787:8787 ghcr.io/terrancemacgregor/conexus:0.1.0
Unable to find image locally
0.1.0: Pulling from terrancemacgregor/conexus
Status: Downloaded newer image
conexus listening on 0.0.0.0:8787
```

Then, from another window:

```
$ curl http://127.0.0.1:8787/v1/knowledge-based-systems
[]
```

## Steps to make it happen

1. Write a two stage `Dockerfile`. Stage one builds with the Rust image. Stage two copies only the binary into a small base image.
2. Keep the database file on a mounted volume, not inside the image. An image must hold no data.
3. Add a build and push job to the release workflow. It uses the built in `GITHUB_TOKEN`, so there is no secret to manage.
4. Build for `linux/amd64` and `linux/arm64` so the image runs on Apple Silicon and on Graviton servers.
5. Set the package to public in the repository settings. New packages start private.

## Watch out for

- Always tag the exact version. The `latest` tag is a convenience only. Never depend on it in production.
- The image must expose port 8787 and must bind to `0.0.0.0` inside the container, not `127.0.0.1`, or nothing outside can reach it.

## Done when

`docker run -p 8787:8787 ghcr.io/terrancemacgregor/conexus:0.1.0` starts the server on a machine that has no Rust toolchain, and the API answers.
