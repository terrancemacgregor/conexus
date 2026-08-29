# Distribution plan

[[fullplan]] · [[remaining-sprints]] · [[home]]

This plan says how Conexus reaches the people who use it. [[fullplan]] says what we build. This file says how we ship it.

## 1. We ship two different things

Keep these apart. They have different users, different release speeds, and different rules.

| | The engine | The dictionary |
|---|---|---|
| What it is | The Conexus library, the HTTP binary, and the client bindings | One company's agreed terms, as a versioned pack |
| Who makes it | Us | Each company that uses Conexus |
| Who uses it | Developers | Developers, agents, writers, trainers |
| Changes | When we add features | When the company agrees a new word or a new meaning |
| Example version | `conexus v0.8.3` | `acme-terms v1.4.0` |

Most distribution plans only cover the engine. The dictionary is the part that gives Conexus its value, so it gets equal weight here.

## 2. Recommended plan (short version)

**Start with GitHub only.** GitHub gives you tags, releases, file attachments, checksums, private access, and build automation. It costs nothing and you already use it. Do not add a second channel until someone asks for one.

Then add channels in this order, and only when the trigger happens:

| Step | Channel | Ships | Trigger to start |
|---|---|---|---|
| 1 | GitHub Releases | Engine binaries, headers, OpenAPI file, dictionary packs | Now (Sprint 4) |
| 2 | crates.io | The Rust crate | When the API stops changing every week |
| 3 | npm | The JavaScript client | When a web project needs it |
| 4 | PyPI | The Python client | When a Python project needs it |
| 5 | GHCR (OCI artifacts) | Private company dictionary packs | When a company will not share repo access |

## 3. The engine

### 3.1 Source of truth

The GitHub repository is the source of truth. Every release starts with a git tag, for example `v0.8.3`. Nothing ships that is not tagged.

### 3.2 What each release contains

A GitHub Release for the engine attaches these files:

- `conexus-<version>-<platform>.tar.gz` for each supported platform. Each archive holds the `conexus` server binary, the `cdylib` shared library, and the `staticlib`.
- `conexus.h`, the C header.
- `conexus-openapi.yaml`, the API contract.
- `SHA256SUMS`, one checksum per file.

Supported platforms for the first release:

- macOS arm64 (Apple Silicon)
- macOS x86_64
- Linux x86_64
- Linux arm64
- Windows x86_64

Build all of them in GitHub Actions on the tag. Do not build releases on a laptop.

### 3.3 Version numbers

The crate uses semantic versioning. The OpenAPI contract has its own version and moves more slowly, as [[fullplan]] section 13 sets out. A crate patch release must not change the contract.

While the crate is below `1.0.0`, treat every minor bump as possibly breaking. Say this in the README so nobody is surprised.

### 3.4 Publishing steps

1. Merge the change.
2. Update the version in `Cargo.toml` and the changelog.
3. Tag the commit.
4. Push the tag. Actions builds, tests, and creates the release.
5. From step 2 of the channel list on, Actions also runs `cargo publish`.

Store the crates.io token as a GitHub Actions secret. Never put a token in the repository.

## 4. The dictionary

This is the part that matters most, because it is what a project embeds.

### 4.1 What a dictionary pack is

A pack is a folder of three files, released as one archive:

- `dictionary.json` - the terms in plain text. This is the source of truth. It is readable, it diffs cleanly, and it can be reviewed in a pull request.
- `dictionary.sqlite` - the same terms, built into a database file. This is what Conexus loads at run time. It is generated, never edited by hand.
- `manifest.json` - the label on the box. It holds the pack name, the version, the language, the schema version, the OpenAPI contract version, the term count, and the SHA256 of the other two files.

### 4.2 Where terms are edited

Each company keeps its terms in its own git repository, separate from the engine repository. People add and change words by opening a pull request against `dictionary.json`.

This gives you four things at no cost: a review step before a word changes, a full history of every meaning, a record of who approved it, and the ability to discuss a definition before it becomes official.

### 4.3 How a pack is released

1. A pull request changes `dictionary.json`.
2. A reviewer approves it. The lifecycle status in the file controls whether a term is draft or published.
3. The change merges.
4. Someone tags the commit, for example `v1.4.0`.
5. GitHub Actions builds `dictionary.sqlite` from the JSON, writes `manifest.json`, checks that the file loads in Conexus, and attaches the pack to a GitHub Release with a checksum.

The build must fail if a published word has no definition, if two words collide inside one system, or if the schema version does not match the engine.

### 4.4 How a project pulls a pack in

A project that wants the dictionary adds a small file, `conexus.toml`:

```toml
[dictionary]
source  = "github:acme/acme-terms"
version = "1.4.0"
sha256  = "9f2c...e41a"
```

Then it runs `conexus pull`. That command downloads the pack, checks the checksum, and puts it where the library expects it. The checksum means a build fails loudly if the file ever changes under you.

Rules for this file:

- Always pin an exact version. Never point at `latest` and never point at a branch. A dictionary that changes without notice is worse than no dictionary.
- Commit `conexus.toml` to the project. The pinned version is part of the project's history.
- A project that must work offline or in an air-gapped network commits the pack file itself into the repository. The checksum check still runs.

### 4.5 Version rules for a dictionary

These rules are different from software rules. Write them down, because this is where teams get it wrong.

- **Major** (`2.0.0`): the meaning of a published word changed, or a published word was removed. Anyone who relied on the old meaning is now wrong.
- **Minor** (`1.5.0`): new words were added. Existing meanings did not change.
- **Patch** (`1.4.1`): a typo, an example, or formatting changed. The meaning is the same.

Three more rules:

- Never reuse a version number.
- Never edit a release that is already published. Publish a new version instead.
- Do not delete a word. Set its lifecycle status to deprecated and point to the word that replaces it. Something out there still uses it.

### 4.6 Private dictionaries

Most company dictionaries are private. Two options:

1. **Private GitHub repository.** The project uses a token to download the release. This works today and needs no new tools. Use this first.
2. **GHCR as an OCI artifact.** The pack is pushed to a container registry like any other artifact. This suits a company that will not hand out repository access, and it works with the access controls they already run. Add this only when a company asks for it.

## 5. How agents get the terms

An agent working inside a project needs two things:

1. The pack, pulled in by `conexus pull` and served by the local Conexus server or called in process.
2. A short block of instructions in the project's `AGENTS.md` that tells the agent to check its wording against the dictionary before it writes.

Add a `conexus check <path>` command that scans text files and reports words that are off the list or that use a deprecated meaning. Run it in the project's build. That turns the dictionary from a document people ignore into a rule the build enforces.

## 6. What we will not do

- We will not treat the SQLite file as the source of truth. It is binary, so it cannot be reviewed or merged.
- We will not publish a `latest` pointer for dictionaries. Pinning is the whole point.
- We will not keep company terms inside the engine repository. They release at different speeds and have different owners.
- We will not ship release builds from a laptop.
- We will not add npm, PyPI, or Homebrew before a real user asks. Each one is a package to maintain forever.

## 7. Where this fits in the sprints

[[remaining-sprints]] currently says publishing is out of scope because it needs a login. These stories close that gap and belong in Sprint 5.

### US-18: Release the engine on a tag

As a developer,
I want a tagged commit to produce a GitHub Release with binaries for every supported platform,
so that I can use Conexus without building it.

Done when pushing a tag produces a release with archives for all five platforms, the C header, the OpenAPI file, and a checksum file.

### US-19: Publish the crate

As a Rust developer,
I want `conexus` on crates.io,
so that I can add it with one line in `Cargo.toml`.

Done when `cargo add conexus` works in a fresh project.

### US-20: Build a dictionary pack

As a dictionary owner,
I want a tag on my terms repository to build and release a pack,
so that projects can use an approved version of our words.

Done when a tag produces an archive holding the JSON, the SQLite file, and a manifest with checksums, and the build fails on a published word with no definition.

### US-21: Pull a pinned dictionary

As a project developer,
I want `conexus pull` to fetch the exact version named in `conexus.toml` and check its checksum,
so that my project always uses the words we agreed on.

Done when the command fetches a public pack and a private pack, and fails clearly when the checksum does not match.

### US-22: Check a project against the dictionary

As a project lead,
I want `conexus check` to report wording that is off the list,
so that our build enforces our language.

Done when the command reports a deprecated word and returns a non-zero exit code.
