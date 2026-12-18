# Bindings

Bindings expose DocSpec to other languages and runtimes. `crates/` holds the Rust library;
`bindings/` holds everything that turns it into a package for another ecosystem.

| Binding                | Crate          | Registry | Package         |
|------------------------|----------------|----------|-----------------|
| [WebAssembly](wasm)    | `docspec-wasm` | npm      | `@docspec/wasm` |

## Layout

Every binding follows the same shape, so adding one means copying the pattern rather than
designing a new one:

```text
bindings/<target>/
├── Cargo.toml     # the binding crate, docspec-<target>, publish = false
├── README.md      # doubles as the registry README
├── src/           # the binding layer over the `docspec` facade
├── tests/         # Rust tests
├── packaging/     # assemble script, package metadata, smoke tests
└── dist/          # assembled, publishable artifact (gitignored)
```

`dist/` is the only directory that is ever published. It is rebuilt from scratch by the
assemble step, never edited by hand, and never committed.

## Commands

Each binding provides two `just` recipes:

- `just <target>-package` builds the binding and assembles `bindings/<target>/dist/`.
- `just <target>-smoke` runs `<target>-package`, then exercises the assembled artifact the
  way a user would install it.

## CI and Release

- **Pull requests**: one CI job per binding builds, assembles, and smoke-tests the package,
  so packaging breaks on the PR that breaks it, not on release day.
- **Releases**: two jobs per binding and registry live inline in
  `.github/workflows/ci.yml`. Both need `release-plz-release` and run only when it reports
  `releases_created == 'true'`.
  - `build-<registry>-<target>` checks out the release tag, builds, assembles, and
    smoke-tests the package, and uploads it as an artifact. It has read-only permissions
    and no environment, so no build tool can request the publishing identity.
  - `publish-<registry>-<target>` runs in the `release` environment, downloads that
    artifact, and publishes it. It:
    - authenticates with OIDC Trusted Publishing, never with a stored token;
    - runs no code and takes no registry client configuration from the artifact: a script
      it needs comes from its own checkout of the release tag, and the package's lifecycle
      scripts stay off;
    - publishes the artifact only if it is exactly the package that the release tag's
      packaging scripts describe: the expected files and manifest and nothing else, checked
      before the first registry client call (`packaging/verify-artifact.mjs` for npm);
    - fails if the artifact version differs from the tag version;
    - skips, successfully, a version the registry already has, so re-runs are safe;
    - never moves a registry channel (`latest` and `next` on npm) back to an older version.

## Versions

Every binding artifact carries the ecosystem version from `[workspace.package].version`,
exactly. A release candidate (`X.Y.Z-rc.N`) goes to the registry's prerelease channel: the
`next` dist-tag on npm, a PEP 440 prerelease on PyPI.

## Names

npm packages live under the `@docspec` scope.

| Name                            | Status   | For                                           |
|---------------------------------|----------|-----------------------------------------------|
| `@docspec/wasm`                 | Shipped  | WebAssembly build, browsers and Node          |
| `@docspec/node`                 | Reserved | Native Node and Bun binding (napi)            |
| `@docspec/node-<platform>`      | Reserved | Prebuilt native binaries for `@docspec/node`  |
| `@docspec/*` on JSR             | Reserved | Deno                                          |
| `docspec` on PyPI               | Reserved | Python                                        |

See [RELEASING.md](../RELEASING.md#bindings-and-npm-distribution) for the publish runbook.
