[Agent Clockwork](../../README.md) / [Documentation](../README.md) / Architecture

# Releases

A tag publishes a release. GitHub does the rest: [`release.yml`](../../.github/workflows/release.yml) runs all checks, builds the program for `x86_64` and `aarch64`, and publishes both archives with a file of checksums. If anything fails, nothing is published.

## Publish

1. Have a reader who did not write the pages check them against the code. Try each agent program, and put the versions you tried into [Agent programs](../reference/agent-programs.md).
2. Set `version` in [`Cargo.toml`](../../Cargo.toml), run `cargo check` so that `Cargo.lock` follows, and commit both on a branch.
3. Open a pull request, and merge it when its checks have passed. GitHub takes no direct push to `main`.
4. On the updated `main`, tag the merge with the same version and a `v` in front, and push the tag:

   ```sh
   git switch main
   git pull
   git tag v0.1.0
   git push origin v0.1.0
   ```

A tag that differs from the version in `Cargo.toml` is refused. The notes list what was merged since the release before. Edit them on GitHub if they need words for a person.

## What is in an archive

- `cwk`, linked with musl, so that it needs no libraries of the system;
- `LICENSE`, and the licences of what is built into it: `LICENSES-OF-CRATES.txt`, `LICENSES-OF-RUST.html` and `LICENSE-OF-MUSL.txt`.

[`package.sh`](../../.github/package.sh) makes it, and refuses a build with uncommitted changes. To try it on your machine, commit first:

```sh
rustup target add x86_64-unknown-linux-musl
.github/package.sh x86_64
```

## Checks

[`checks.yml`](../../.github/workflows/checks.yml) runs for every push to `main` and every pull request: what [`AGENTS.md`](../../AGENTS.md) asks for before a commit, and a build with the oldest Rust that `Cargo.toml` promises. The version of Rust is pinned in both workflows. Raise it in both.

## The landing page

[`site/`](../../site/index.html) is the page at [vasencheg.github.io/agent-clockwork](https://vasencheg.github.io/agent-clockwork/). [`page.yml`](../../.github/workflows/page.yml) publishes it whenever it or a picture in [`docs/images/`](../images/) changes on `main`, without waiting for a release. So it tells only of what is released. The version on it is that of the latest release: [`name-version.sh`](../../.github/name-version.sh) writes it in, and a new release publishes the page again.
