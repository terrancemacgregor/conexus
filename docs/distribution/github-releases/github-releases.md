# Step 1: GitHub Releases

[[distribution-plan]]

## Input

The input is the source code in this project, at one exact commit.

You do not open GitHub and click "Draft a new release". You put a version name on a commit and push that name. That push starts everything.

Here is what a developer types:

```
# 1. Your work is committed and pushed as normal.
git push

# 2. Put a version name on that exact commit.
git tag v0.1.0

# 3. Send the name to GitHub. This step starts the build.
git push origin v0.1.0
```

A tag is only a label on a commit. Pushing the label is the signal. Everything after that happens on GitHub, with no more typing.

If you push the wrong tag, delete it and push a new one:

```
git tag -d v0.1.0
git push origin :refs/tags/v0.1.0
```

## Output

A GitHub Release page, made for you, with a built archive for every target listed in `ci/targets.toml`, plus the C header, the API file, and a checksum file.

## What the output looks like

Go to `https://github.com/terrancemacgregor/ebedded-dictionary/releases/tag/v0.1.0` and you see:

```
Release v0.1.0

Assets
  conexus-0.1.0-macos-arm64.tar.gz      4.1 MB
  conexus.h                             6 KB
  conexus-openapi.yaml                  12 KB
  SHA256SUMS                            118 B
  Source code (zip)
  Source code (tar.gz)
```

The archive holds three files:

```
conexus              the server binary
libconexus.dylib     the shared library
libconexus.a         the static library
```

A user proves the download is good like this:

```
$ shasum -a 256 -c SHA256SUMS
conexus-0.1.0-macos-arm64.tar.gz: OK
```

## Where the build system lives

The build system is a folder in this repository called `ci/`. GitHub can only read workflow files from `.github/workflows/`, so the workflow file has to stay there, but it holds no logic. It only calls the scripts in `ci/`.

```
.github/workflows/
  ci.yml             tests on every push (this exists today)
  release.yml        runs on a tag, calls the ci/ scripts

ci/
  targets.toml       the list of what we build
  build.sh           builds one target
  package.sh         makes the archive and the checksum
  README.md          how to run all of this by hand

dist/                build output, git ignored
```

Two rules make this work:

1. The workflow file never holds build steps. It checks out the code, installs Rust, and runs the scripts. Nothing else.
2. The same scripts run on a laptop. You can test a release without pushing a tag.

## The config file

`ci/targets.toml` is the only place that says which platforms we build. To add or remove a platform, edit this file. Do not edit the workflow.

```toml
[[target]]
name    = "macos-arm64"
triple  = "aarch64-apple-darwin"
runner  = "macos-14"
archive = "tar.gz"
```

## What each script does

**`ci/build.sh <target-name>`**
Reads the target from `ci/targets.toml`, runs `cargo build --release --target <triple>`, and copies the binary, the `.dylib`, and the `.a` into `dist/`.

**`ci/package.sh <target-name> <version>`**
Makes `dist/conexus-<version>-<target>.tar.gz` from those files, copies in `include/conexus.h` and `api/conexus-openapi.yaml`, and writes `dist/SHA256SUMS`.

Running them by hand on your laptop:

```
$ ./ci/build.sh macos-arm64
   Compiling conexus v0.1.0
    Finished `release` profile [optimized] in 42.10s
   Copied 3 files to dist/

$ ./ci/package.sh macos-arm64 0.1.0
   Wrote dist/conexus-0.1.0-macos-arm64.tar.gz
   Wrote dist/SHA256SUMS
```

The files in `dist/` are the same files that end up on the release page. That is the whole point of keeping the logic in `ci/`.

## What happens after the tag push

1. GitHub sees the new tag and starts `release.yml`.
2. The workflow reads `ci/targets.toml` and starts one build machine per target.
3. Each machine runs `ci/build.sh`, then `ci/package.sh`.
4. A last step collects everything in `dist/` and creates the release page.

## What we must build first

1. The `ci/` folder with `targets.toml`, `build.sh`, `package.sh`, and its README.
2. `.github/workflows/release.yml`, which runs on a tag push and calls those scripts.
3. A `dist/` line in `.gitignore`.

## Done when

Pushing a tag makes a release page holding one archive per target in `ci/targets.toml`, the header, the API file, and a checksum file, and the same two scripts make the same files when run on a laptop.
