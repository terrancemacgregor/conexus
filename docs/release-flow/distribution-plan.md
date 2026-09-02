# Distribution plan
[[home]]

This page is the short version. It says what we ship, where we ship it, and in what order. Each channel has its own page with the exact steps.

## What we ship

We ship one thing from this repository: **the engine**. The engine is the Conexus library, the `conexus` server binary, and the small client files that talk to that server.

We do not ship a company's words from here. A company keeps its own terms in its own repository. That is a separate job and it gets its own plan later.

## The steps, in order

| Step | Page | Ships | Start it when |
|---|---|---|---|
| 0 | [[version-standard]] | The version number every channel uses | Now |
| 1 | [[github-releases]] | The build, the C header, the OpenAPI file, checksums | Now |
| 2 | [[crates-io]] | The Rust crate `conexus` | The API stops changing every week |
| 3 | [[npm]] | The JavaScript client | A web project asks for it |
| 4 | [[pypi]] | The Python client | A Python project asks for it |
| 5 | [[ghcr]] | A container image of the server | Someone wants to run the server in Docker |

Each channel has its own folder beside this page. Notes, checklists, and screenshots for that channel go in its folder, so this page stays short.

Do them in this order. Do not start a channel before its trigger. Every channel is a package that we must keep alive forever, so we only add one when a real person needs it.

## The one rule that ties them together

Everything starts with a version number on a commit. That number becomes a git tag, and the tag is the only way to publish. GitHub Actions does the build. We never publish from a laptop.

```
./ci/release.sh patch
```

That one command feeds every channel above. [[version-standard]] says how the number is chosen. Each channel page says what comes out the other end.

## What we will not do

- We will not build a release on a laptop.
- We will not put a token in the repository. Tokens live in GitHub Actions secrets.
- We will not publish a `latest` pointer that people can depend on.
- We will not add a channel before a real user asks for it.
