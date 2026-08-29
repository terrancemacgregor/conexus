# Step 2: crates.io (the Rust crate)

[[distribution-plan]] · before: [[github-releases]] · next: [[npm]]

## Input

The same tag that made the GitHub Release, plus a crates.io API token stored as a GitHub Actions secret named `CARGO_REGISTRY_TOKEN`.

The command that runs is:

```
cargo publish
```

## Output

The crate `conexus` on crates.io, so any Rust developer can add it in one line.

## What the output looks like

The page at `https://crates.io/crates/conexus` shows:

```
conexus 0.1.0
Local knowledge-based system library. First type: terms list.

Install
  cargo add conexus

Documentation   docs.rs/conexus
Repository      github.com/terrancemacgregor/ebedded-dictionary
License         MIT
Owners          terrancemacgregor
```

A developer in a fresh project runs:

```
$ cargo add conexus
    Updating crates.io index
      Adding conexus v0.1.0 to dependencies
```

And their `Cargo.toml` now holds:

```toml
[dependencies]
conexus = "0.1.0"
```

The publish job itself prints:

```
$ cargo publish
   Packaging conexus v0.1.0
   Verifying conexus v0.1.0
    Uploading conexus v0.1.0
     Uploaded conexus v0.1.0 to registry `crates-io`
```

## Steps to make it happen

1. Claim the name `conexus` on crates.io first. Names are first come, first served.
2. Make a token on crates.io and put it in GitHub Actions secrets as `CARGO_REGISTRY_TOKEN`.
3. Check `Cargo.toml` has `description`, `license`, `repository`, and `readme`. crates.io rejects a crate without them.
4. Run `cargo publish --dry-run` once by hand to see what would be sent.
5. Add a publish job to the release workflow that runs after the tests pass.

## Watch out for

- A version can never be published twice. If `0.1.0` is wrong, publish `0.1.1`.
- A published version can be yanked, but it can never be deleted.
- The crate builds `cdylib` and `staticlib` targets. Those do not upload to crates.io. They ship through [[github-releases]].

## Done when

`cargo add conexus` works in a new empty project and the code compiles.
