# Step 1: GitHub Releases

[[distribution-plan]] · next: [[crates-io]]

## Input

A git tag on a commit that passes the tests.

```
git tag v0.1.0
git push origin v0.1.0
```

## Output

A GitHub Release page with built files attached, one set per platform.

## What the output looks like

Go to `https://github.com/terrancemacgregor/ebedded-dictionary/releases/tag/v0.1.0` and you see:

```
Release v0.1.0

Assets
  conexus-0.1.0-macos-arm64.tar.gz      4.1 MB
  conexus-0.1.0-macos-x86_64.tar.gz     4.3 MB
  conexus-0.1.0-linux-x86_64.tar.gz     4.6 MB
  conexus-0.1.0-linux-arm64.tar.gz      4.4 MB
  conexus-0.1.0-windows-x86_64.zip      4.5 MB
  conexus.h                             6 KB
  conexus-openapi.yaml                  12 KB
  SHA256SUMS                            412 B
  Source code (zip)
  Source code (tar.gz)
```

Each `.tar.gz` holds three files:

```
conexus              the server binary
libconexus.dylib     the shared library (.so on Linux, .dll on Windows)
libconexus.a         the static library
```

A user proves the download is good like this:

```
$ shasum -a 256 -c SHA256SUMS
conexus-0.1.0-macos-arm64.tar.gz: OK
```

## Steps to make it happen

1. Make the tests pass on `main`.
2. Set the new number in `Cargo.toml` and write the changelog entry.
3. Commit, tag, and push the tag.
4. GitHub Actions builds all five platforms, makes the checksum file, and creates the release.

## What we must build first

A workflow file, `.github/workflows/release.yml`, that runs on a tag push. It needs one build job per platform, then one job that collects the files and creates the release.

## Done when

Pushing a tag makes a release page that has all five archives, the header, the OpenAPI file, and a checksum file, and no human touched a build machine.
