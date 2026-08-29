# Versioning

[[distribution-plan]]

A version number is the name of one exact build. Everything in the release flow starts here, because the number decides what the tag is called, what the archive is called, and what a user pins.

There are many schemes for versioning. We use [Semantic Versioning 2.0.0](https://semver.org), the published standard that Rust and Cargo already expect. The strategy is basically this: a version is three numbers, `MAJOR.MINOR.PATCH`, and each number answers a different question for the person using your software. You raise MAJOR when you break their code, MINOR when you add something and their code still works, and PATCH when you only fix something.

## Input

One word. You choose it, and it is the only decision you make.

```
./ci/release.sh patch
```

The word is `patch`, `minor`, or `major`. You never type a number, and you never have to remember what the last version was.

## Output

The new number is written into the project, committed, tagged, and pushed. That push starts the build described in [[github-releases]].

## What the output looks like

```
$ ./ci/release.sh patch

Current version   0.1.0
New version       0.1.1

Checks
  working tree clean          ok
  on branch main              ok
  tests pass                  ok

Changes
  Cargo.toml    version = "0.1.1"
  Cargo.lock    conexus 0.1.1

Commit  chore: release 0.1.1
Tag     v0.1.1

Push both to origin? [y/N] y
  pushed main
  pushed v0.1.1

GitHub is now building the release:
https://github.com/terrancemacgregor/ebedded-dictionary/actions
```

## What the three words mean

| Word | Number goes from | Use it when |
|---|---|---|
| `patch` | 0.1.0 to 0.1.1 | You fixed something. Nothing new, nothing broken. |
| `minor` | 0.1.1 to 0.2.0 | You added something. Old code still works. |
| `major` | 0.2.0 to 1.0.0 | You broke something. Old code must be changed. |

This is called semantic versioning. The whole Rust world uses it, so users already know what your numbers promise.

## While the number starts with 0

Below `1.0.0`, treat every `minor` as possibly breaking. That is the normal rule for young software, and it is why `0.x` exists. Say it in the README so nobody is surprised.

Reaching `1.0.0` is a promise, not a milestone. It says the API will not break again without a `major`. Do not go there until you mean it.

## Where the number lives

`Cargo.toml` holds the one true number:

```toml
[package]
name = "conexus"
version = "0.1.0"
```

Everything else copies it:

- `Cargo.lock` is updated by cargo.
- The git tag is the same number with a `v` in front, `v0.1.0`.
- The archive name uses it, `conexus-0.1.0-macos-arm64.tar.gz`.

Never set the number in two places by hand. If the tag and `Cargo.toml` ever disagree, the release is wrong.

## What the script does

`ci/release.sh` is a thin wrapper around `cargo-release`, a Rust tool that already does this job well. We do not write version maths ourselves.

In order:

1. Stop if the working tree is dirty.
2. Stop if you are not on `main`.
3. Stop if the tests fail.
4. Read the current number from `Cargo.toml` and work out the new one.
5. Write the new number to `Cargo.toml` and `Cargo.lock`.
6. Commit that change.
7. Tag the commit `v<version>`.
8. Ask once, then push the branch and the tag.

Steps 1 to 3 matter more than the rest. They are what stops a release of code that nobody can rebuild.

## Rules

- Never reuse a version number, even for a build that failed.
- Never edit a release that is already out. Ship the next number instead.
- Never tag by hand. Use the script, so the number and the tag can never drift apart.
- One release, one commit. A tag always points at a commit that is on `main`.

## Why we do not guess the number from commit messages

There are tools that read your commit messages and choose the version for you. They work only if every message follows a strict format, like `fix:` and `feat:`, forever, from every person and every agent.

The cost is quiet. A sloppy message produces a wrong version number, and nobody notices until a user's build breaks. One word typed on purpose is safer than a guess made from prose.

If we ever want that, the message format has to become a rule the build enforces first.
