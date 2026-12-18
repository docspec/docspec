# Releasing DocSpec

This is the maintainer runbook for releasing DocSpec. It covers the full release lifecycle: from conventional commit on `main` to published crates, signed binaries, and Docker images. The process is designed to be boring. Most releases require a maintainer to review and merge a single PR. The automation handles the rest.

## Overview

DocSpec uses a unified ecosystem version across all its crates. Every release is tagged `vX.Y.Z` at the workspace level, and all publishable crates carry that same version. [release-plz](https://release-plz.dev) is the canonical release driver: it reads Conventional Commits, opens a release PR, and on merge handles tagging and publishing.

Crates publish to crates.io via Trusted Publishing (OIDC). No long-lived API tokens are stored in repository secrets. Binaries for `docspec-cli` are built and distributed by [cargo-dist](https://opensource.axo.dev/cargo-dist/). Docker images are built and pushed from release-plz's native release outputs via the reusable `docker.yml` workflow. All artifacts carry SLSA L2 build provenance attestations and cosign keyless signatures.

## Versioning Policy

DocSpec uses one ecosystem version across all its crates. The version lives in `[workspace.package].version` in the root `Cargo.toml`, and every crate inherits it via `version.workspace = true`. Internal crate-to-crate dependencies are declared in `[workspace.dependencies]` and track the workspace version exactly.

SemVer applies at the ecosystem level. A breaking change in any single crate triggers a major bump for the entire ecosystem. This is intentional: users who depend on the `docspec` facade crate get a clear signal when anything in the stack changed incompatibly, even if the specific sub-crate they use was untouched.

The tradeoff is that ecosystem coherence takes priority over per-crate precision. A breaking change in `docspec-docx-reader` bumps the major version even for users who only use `docspec-markdown-reader`. We accept this cost because the alternative, independent per-crate versioning, creates a combinatorial compatibility matrix that nobody can reason about.

In practice: `feat` commits trigger a minor bump, `fix` commits trigger a patch bump, and any commit with `BREAKING CHANGE` in the footer triggers a major bump. release-plz reads these signals and proposes the correct version in the release PR.

The exception is rc mode: while the workspace version ends in `-rc.N`, every release only increments the rc number until a candidate is promoted. See [Release Candidates](#release-candidates).

## The Release Cycle (Happy Path)

The typical release flows like this:

1. A developer lands a commit on `main` with a conventional commit message.
2. release-plz detects the new commit and opens a release PR. The PR contains the proposed version bump and an updated `CHANGELOG.md`.
3. A maintainer reviews the release PR (see the next section for what to check).
4. The maintainer merges the release PR.
5. The `release-plz-release` job inside `ci.yml` runs after every check job in `ci.yml` passes on `main`. It executes release-plz, which tags `vX.Y.Z` and publishes all publishable crates to crates.io in topological order, with a 30-minute retry wrapper to handle index propagation lag.
6. If release-plz reports that a release was created, the `docker-publish` job (also in `ci.yml`) calls `docker.yml` to build, push, sign, and attest the Docker image. The Docker image tags strip the Git tag's `v` prefix, so `v1.5.0` publishes `ghcr.io/docspec/api:1.5.0` plus `1.5`, `1`, and `latest`.
7. In parallel, the `build-npm-wasm` job (also in `ci.yml`) builds and smoke-tests the WASM build, and the `publish-npm-wasm` job publishes it to npm as `@docspec/wasm`. See [Bindings and npm Distribution](#bindings-and-npm-distribution).

From merge to fully published artifacts typically takes 30 to 60 minutes, depending on crates.io index propagation.

## The Release PR: What to Review

Before merging a release PR, check:

- **Version bump matches commit content.** A `feat` commit should produce a minor bump. A `fix` should produce a patch. If the bump looks wrong, check whether release-plz picked up a commit it shouldn't have, or missed one.
- **CHANGELOG diff is reasonable.** Skim the generated entries. They should match what actually landed. Entries that look garbled usually mean a commit message didn't follow the conventional format.
- **No unexpected `Cargo.toml` mass-edits.** release-plz should only touch `version` fields and `[workspace.dependencies]` version pins. If you see other fields changing, investigate before merging.
- **No `[workspace.dependencies]` drift.** All internal dependency version pins should match the new workspace version exactly.
- **`docspec-wasm` shows a version bump but no publish line.** The wasm crate is `publish = false`. release-plz will still bump its version in `Cargo.toml` to keep it in sync, but it won't attempt to publish it to crates.io. Confirm this is the case. The bumped version is the one the `publish-npm-wasm` job publishes to npm.

If anything looks off, close the release PR, fix the underlying issue (usually a malformed commit message or a release-plz config problem), and let release-plz open a fresh PR.

## Release Candidates

DocSpec can ship release candidates (`X.Y.Z-rc.N`) ahead of a stable release, so a version can be deployed and tested before it becomes the one users get by default. While `[workspace.package].version` carries an `-rc.N` suffix, the repository is in **rc mode**: every release is a release candidate until a maintainer promotes one to stable.

### What Changes in rc Mode

- **Versioning.** release-plz only increments the rc number. Whatever landed since the last candidate (`fix`, `feat` or a breaking change), the next release PR proposes `X.Y.Z-rc.N+1`. The stable target `X.Y.Z` stays fixed until promotion, so choose one that covers whatever may land during the rc period. A major target covers everything.
- **crates.io.** Every publishable crate is published at the rc version. Cargo never selects a pre-release for an ordinary requirement such as `docspec = "1"` or `docspec = "2"`, and `cargo install` without `--version` skips pre-releases, so only users who ask for a candidate get it: `docspec = "=2.0.0-rc.1"` or `cargo install docspec-cli --version 2.0.0-rc.1`.
- **GitHub.** The release is marked as a pre-release and never as Latest (`git_release_type = "auto"` in `release-plz.toml`).
- **Docker.** Only the exact tag is pushed, e.g. `ghcr.io/docspec/api:2.0.0-rc.1`. `latest`, `X` and `X.Y` keep pointing at the last stable release, so deploy a candidate by its exact tag.
- **Binaries.** No release gets `docspec-cli` binary assets today, candidate or stable: release-plz creates the tag with `GITHUB_TOKEN`, and GitHub never starts a tag-triggered workflow (`release.yml`) for events made with that token.
- **No stable patches.** `main` already carries the next version and releases only run from `main`, so no `X.Y.Z` fix for the previous line can ship during rc mode. Keep rc periods short.
- **Permanent versions.** Each candidate adds a section to `CHANGELOG.md` and a version of every publishable crate to crates.io, which can be yanked but never deleted. The release PR is still the gate: merge it when you want a candidate to deploy, not on every update.

### Entering rc Mode

Open an ordinary PR to `main` that sets the version to the first candidate, e.g. `2.0.0-rc.1`. release-plz keeps a version that is already ahead of crates.io, so the first release PR proposes exactly that version:

1. Set `[workspace.package].version` and every internal pin in `[workspace.dependencies]` of the root `Cargo.toml` to `X.Y.Z-rc.1`.
2. Run `cargo update --workspace` so `Cargo.lock` follows. Only the workspace crates should change.
3. Leave `CHANGELOG.md` alone. release-plz writes it.

Do not make this change inside an open release PR. release-plz rewrites or replaces its release PR whenever `main` moves, which discards manual edits.

Merging this PR publishes nothing, because it is not a release PR. release-plz opens a release PR titled `chore: release vX.Y.Z-rc.1` with the changelog. Review and merge that PR as usual to publish the first candidate.

### Promoting a Candidate to Stable

Promote a candidate that has been deployed and tested, and only when `main` holds nothing unreleased since it (no open release PR). If `main` has moved on, cut and test the next candidate first, so the stable release is exactly what was tested.

1. Create a branch from `main` whose name starts with `release-plz-`, e.g. `release-plz-promote-v2.0.0`. The prefix matters: with `release_always = false`, release-plz publishes only when the merged PR comes from a `release-plz-` branch.
2. Set the stable version by hand, the same way as when entering rc mode: `[workspace.package].version` and every internal pin to `X.Y.Z`, then `cargo update --workspace`. Do not use `release-plz set-version`: it refuses a bare version in a multi-package workspace, and the `docspec@X.Y.Z` form replaces `version.workspace = true` in that one crate and leaves the other pins at the rc version.
3. In the newest `CHANGELOG.md` section, replace the candidate version with the stable one in both the heading and the end of its compare link, so `[2.0.0-rc.3](.../v2.0.0-rc.2...v2.0.0-rc.3)` becomes `[2.0.0](.../v2.0.0-rc.2...v2.0.0)`. The code is identical, so the notes stay accurate. This is the one case where `CHANGELOG.md` is edited by hand; release-plz reads that section for the GitHub release body.
4. Open a PR, review it like a release PR, and merge it. The `release-plz-release` job publishes `X.Y.Z` to crates.io, tags `vX.Y.Z`, and creates a normal GitHub release marked Latest. The Docker image gets `X.Y.Z`, `X.Y`, `X` and `latest`.
5. The GitHub release body holds only the last candidate's notes. Edit the GitHub release (not `CHANGELOG.md`) to add upgrade notes that cover the whole rc period.

rc mode ends with the promotion: from the next commit on, release-plz proposes ordinary `patch`, `minor` and `major` bumps again.

## Trusted Publishing Setup (One-Time Per Crate)

Trusted Publishing lets crates.io verify the publish request came from a specific GitHub Actions workflow, with no stored API token. You configure it once per crate on crates.io, and then the workflow just works.

For each publishable crate, add two Trusted Publishing entries:

1. Log in to [crates.io](https://crates.io) and navigate to the crate's page.
2. Go to **Settings** > **Trusted Publishing**.
3. Click **Add a publisher**.
4. Fill in the form for the automated release workflow:
   - **Repository owner**: `docspec`
   - **Repository name**: `docspec`
   - **Workflow filename**: `ci.yml`
   - **Environment**: `release`
5. Save.
6. Click **Add a publisher** again.
7. Fill in the form for the manual emergency publish workflow:
   - **Repository owner**: `docspec`
   - **Repository name**: `docspec`
   - **Workflow filename**: `publish-crate-manual.yml`
   - **Environment**: `release`
8. Save.

The 16 publishable crates are: `docspec-core`, `docspec-zip`, `docspec-xml`, `docspec-json`, `docspec-markdown-reader`, `docspec-html-reader`, `docspec-docx-reader`, `docspec-odt-reader`, `docspec-blocknote-writer`, `docspec-oxa-writer`, `docspec-html-writer`, `docspec-markdown-writer`, `docspec-pandoc-native-writer`, `docspec`, `docspec-cli`, and `docspec-http`.

`docspec-wasm` is **not** configured for Trusted Publishing. It has `publish = false` and never reaches crates.io.

## Trusted Publishing Filename Migrations

Trusted Publishing identity is `{repo owner, repo name, workflow filename, environment}`. Any change to the workflow filename invalidates existing TP configs on crates.io. DocSpec has gone through two filename migrations:

1. **`publish-crates.yml` → `release-plz-release.yml`** when we adopted release-plz as the primary publishing driver.
2. **`release-plz-release.yml` → `ci.yml`** when we consolidated the release pipeline as downstream jobs of CI (via `needs:`) so release-plz can never publish from a red commit.

If your crate's TP config still points at any old filename, update it now. On crates.io, go to each crate's **Settings** > **Trusted Publishing**, delete entries pointing to obsolete filenames, and ensure the following two entries exist:

- Workflow filename `ci.yml`, environment `release` (used by the automated release pipeline).
- Workflow filename `publish-crate-manual.yml`, environment `release` (used by the manual single-crate publish workflow).

Failing to update means the OIDC token exchange will fail silently when the new workflow runs. The publish step will error with an authentication failure. For routine releases there is no fallback: re-publishing an existing crate requires Trusted Publishing. Fix the TP config on crates.io and re-run the workflow.

The repo does retain a single `CARGO_REGISTRY_TOKEN` secret, but only for the **first-ever** publish of a new crate (see [First-time publish of a new crate](#first-time-publish-of-a-new-crate)). Trusted Publishing tokens cannot create new crates on crates.io, so the bootstrap insert must use an API token. Once a crate exists, every subsequent publish flows through OIDC.

## Supply Chain Guarantees

Every release artifact carries two layers of supply chain verification.

**SLSA L2 build provenance** is generated by `actions/attest-build-provenance@v4` for all binary tarballs and the Docker image. To verify a binary:

```bash
gh attestation verify docspec-cli-x86_64-unknown-linux-gnu.tar.gz \
  --owner docspec \
  --repo docspec
```

**cosign keyless signatures** are applied to binary tarballs and the Docker image using Fulcio (certificate authority) and Rekor (transparency log). No private key is stored anywhere. To verify a binary tarball:

```bash
cosign verify-blob \
  --certificate docspec-cli-x86_64-unknown-linux-gnu.tar.gz.pem \
  --signature docspec-cli-x86_64-unknown-linux-gnu.tar.gz.sig \
  --certificate-identity-regexp "https://github.com/docspec/docspec/.github/workflows/release.yml" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  docspec-cli-x86_64-unknown-linux-gnu.tar.gz
```

To verify the Docker image:

```bash
cosign verify \
  --certificate-identity-regexp "https://github.com/docspec/docspec/.github/workflows/ci.yml" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  ghcr.io/docspec/api:1.5.0
```

The `.pem` and `.sig` files are attached to the GitHub Release alongside the tarballs.

## Publishing Order and Index Propagation

release-plz publishes crates in topological dependency order so that each crate's dependencies are already on crates.io before it publishes. The order is:

1. `docspec-core` (leaf, no internal dependencies)
2. `docspec-zip`, `docspec-xml`, `docspec-json`, `docspec-markdown-reader`, `docspec-html-reader`, `docspec-html-writer`, `docspec-markdown-writer`, `docspec-pandoc-native-writer` (depend only on `docspec-core`), then `docspec-docx-reader` and `docspec-odt-reader` (depend on `docspec-core`, `docspec-zip`, and `docspec-xml`)
3. `docspec-blocknote-writer`, `docspec-oxa-writer` (depend on `docspec-core` and `docspec-json`)
4. `docspec` (the facade, depends on readers and writers)
5. `docspec-http` (depends on the facade and core crates)
6. `docspec-cli` (depends on the facade, core crates and, through the default `http` feature, `docspec-http`)

After each publish, crates.io needs time to propagate the new version to its index before the next crate can resolve it as a dependency. `release-plz` waits for newly published crates according to `publish_timeout = "30m"` in `release-plz.toml`, so normal propagation lag should not need manual intervention.

If propagation takes longer than the configured timeout, the workflow will fail. In that case, wait for the index to catch up and re-run the workflow manually. release-plz skips crates that are already published at the target version, so re-running is safe.

## First-time publish of a new crate

When a brand-new crate is added to the workspace, the very first publish to crates.io cannot use Trusted Publishing. crates.io rejects the request with `HTTP 403: Trusted Publishing tokens do not support creating new crates. Publish the crate manually, first`. This is by design: a Trusted Publisher config can only be attached to an existing crate, and the crate has to exist first.

Bootstrap the new crate with the **`publish-crate-initial.yml`** workflow:

1. Go to the Actions tab and pick **Publish crate (initial)**.
2. Click **Run workflow**.
3. In the **Crate name** field, type the crate name exactly (e.g. `docspec-markdown-writer`). It must match a directory under `crates/` and must not have `publish = false`.
4. Leave **Register Trusted Publisher configs on crates.io** ticked unless you have a reason to opt out.
5. Run.

The workflow:

- Validates the crate exists, is publishable, and that the declared `[package].name` matches the input.
- Publishes with `CARGO_REGISTRY_TOKEN` (the repo secret scoped exclusively to new-crate creation).
- Best-effort: POSTs two Trusted Publisher configs to `https://crates.io/api/v1/trusted_publishing/github_configs` so future versions can flow through OIDC without any web-UI steps:
  - `ci.yml` + environment `release` (automated release pipeline)
  - `publish-crate-manual.yml` + environment `release` (manual emergency publish)

If the registration step warns (HTTP 403 or anything other than 200/201/409), the `CARGO_REGISTRY_TOKEN` likely lacks the `trusted-publishing` scope. The publish itself has already succeeded; just configure the two TP entries manually via the web UI as described in [Trusted Publishing Setup (One-Time Per Crate)](#trusted-publishing-setup-one-time-per-crate).

After this bootstrap step the crate is permanently set up for OIDC-only releases. The next time release-plz runs, it picks up the new crate alongside the rest of the ecosystem.

After a failed mid-release that left a new crate unpublished (the classic symptom: the `Tag and publish crates` job stops on the new crate with the 403 above, while earlier crates in topological order land successfully), the recovery path is:

1. Run `publish-crate-initial.yml` for the new crate.
2. Re-run the failed `CI` workflow run on `main` (Actions → failed run → **Re-run failed jobs**). release-plz skips the crates already at the target version and publishes the remaining ones via OIDC.

## Manual Operations

**Single-crate emergency publish.** If you need to publish one crate outside the normal release cycle (for example, to push a security fix to a single crate before the full release machinery runs), use the `publish-crate-manual.yml` workflow. Trigger it from the Actions tab, select the crate name, and confirm. This workflow also uses Trusted Publishing, so no token is needed.

**Re-running a failed release.** release-plz is idempotent: it checks whether each crate is already published at the target version before attempting to publish. Re-running the failed CI workflow run on `main` after a partial failure is safe. Go to the Actions tab, find the failed `CI` run on `main`, and click "Re-run all jobs" (or "Re-run failed jobs"). The check jobs in `ci.yml` re-execute and the release jobs follow, skipping anything already published.

**Deleting a stuck release PR.** If a release PR is stale or was opened in error, close it without merging. release-plz will open a fresh one the next time it runs (triggered by the next commit to `main`).

## Yank Policy

Under unified ecosystem versioning, yanking one crate at a release version without yanking the others breaks the ecosystem version story. A user who depends on `docspec = "1.5.0"` expects all DocSpec crates at `1.5.0` to be coherent.

If a bad release slips through, the policy is: yank all publishable crates at the bad version simultaneously, then rush a `1.5.x+1` patch release with the fix. Do not yank selectively.

To yank all crates at a version:

```bash
for crate in docspec-core docspec-zip docspec-xml docspec-json docspec-markdown-reader docspec-html-reader \
  docspec-docx-reader docspec-odt-reader docspec-blocknote-writer docspec-oxa-writer \
  docspec-html-writer docspec-markdown-writer docspec-pandoc-native-writer docspec docspec-cli \
  docspec-http; do
  cargo yank --version 1.5.0 "$crate"
done
```

Announce the yank in the GitHub Release notes and open a tracking issue.

## Recovery Procedures

**Tag pushed but workflow failed.** The tag is sticky; pushing it again won't help. Instead, go to the Actions tab and re-run the failed workflow. The workflow is idempotent: it skips already-published crates and already-built artifacts.

**Crate publish failed halfway.** Re-run the failed `CI` workflow run on `main`. The `release-plz-release` job will skip the crates already published and retry the ones that failed.

**Wrong tag pushed by mistake.** Delete the release and the tag, then push the correct tag:

```bash
gh release delete v1.5.0 --yes
git push --delete origin v1.5.0
git tag -d v1.5.0
# Fix whatever was wrong, then:
git tag v1.5.0 <correct-commit-sha>
git push origin v1.5.0
```

**release-plz opened a release PR with the wrong version.** Close the PR without merging. Fix the commit messages that caused the wrong version calculation (usually a `BREAKING CHANGE` footer that shouldn't be there, or a missing one). Push a fixup commit to `main` and let release-plz open a fresh PR.

**Trusted Publishing OIDC failure.** Check that the workflow filename in the crates.io TP config matches the failing workflow exactly (`ci.yml` for automated releases, or `publish-crate-manual.yml` for emergency single-crate publishes), the environment name is `release`, and the repository owner and name are correct. A single character mismatch causes a silent OIDC failure.

## Bindings and npm Distribution

Bindings for other languages and runtimes live under `bindings/`. [bindings/README.md](bindings/README.md) sets the layout, naming, versioning, and release convention every binding follows. The binding crates are `publish = false`: they never reach crates.io, and ship only to their own registry.

Today that is one package: `bindings/wasm` (crate `docspec-wasm`) is published to npm as [`@docspec/wasm`](https://www.npmjs.com/package/@docspec/wasm). It contains the wasm-pack `nodejs` build (for Node, both `require` and `import`) and the `web` build (for browsers and bundlers), selected by the package's conditional `exports`.

**How it publishes.** After `release-plz-release` reports a release, two jobs in `ci.yml` run in sequence. `build-npm-wasm` checks out the release tag, runs the same steps as `just wasm-smoke`, and uploads `bindings/wasm/dist` as the `npm-wasm` artifact. `publish-npm-wasm` downloads that artifact and publishes it with npm Trusted Publishing (OIDC). npm attaches provenance automatically. Only the publish job runs in the `release` environment with `id-token: write`, so the build tools cannot request the token that the registries trust. The publish job runs no code and takes no npm configuration from the artifact. Its scripts come from its own checkout of the release tag. Before the first npm call, `bindings/wasm/packaging/verify-artifact.mjs` checks that the artifact is exactly the package that `assemble.mjs` builds for the release version, and fails the job otherwise: it must hold the expected files and nothing else (no `.git` directory, no `.npmrc`, no symbolic link), and its `package.json` must have the expected fields and values and no other field (no `tag` or `scripts`, no other `name` or `publishConfig`). The job then publishes with `--ignore-scripts` and runs npm outside the package directory. The content of the built files is not checked; it is whatever the build produced. The publish job is inline in `ci.yml`, not a separate workflow, because the npm Trusted Publisher pins the workflow filename and environment, exactly like crates.io.

- **Version.** The npm version is always the ecosystem version. The job fails if the package version differs from the release tag.
- **Release candidates.** A version with a pre-release part (`2.0.0-rc.1`) is published under the `next` dist-tag and leaves `latest` alone, so once a stable release exists, `npm install @docspec/wasm` keeps resolving to it. A plain `X.Y.Z` is published as `latest`. Until the first stable release, `latest` points at the hand-published first version (see step 3 of the setup below), so install a candidate with `npm install @docspec/wasm@next`.
- **Late publishes.** `latest` and `next` only move forward. A version that is not newer than its channel's current target, such as a failed job re-run after a newer release shipped, is published under the `backfill` dist-tag instead (`bindings/wasm/packaging/dist-tag.mjs` decides). It is still installable by exact version. Publish jobs run one at a time, so two releases cannot race for a channel.
- **Re-runs.** If the version is already on npm, the job logs "already published" and succeeds, so re-running a failed `CI` run is safe.

### One-Time npm Setup

npm only lets you configure a Trusted Publisher on a package that already exists, so the first version is published by hand. npm also expires a new Trusted Publisher configuration that has not completed its first successful publish within 2 days, so create it just before a release, not straight after the hand publish. Both rules are in [npm's trusted publishing docs](https://docs.npmjs.com/trusted-publishers).

1. Make sure the [`docspec` npm organization](https://www.npmjs.com/org/docspec) exists and you are an owner.
2. On a release tag checkout, run `just wasm-package`. It needs `wasm-pack` and Node 24.
3. From `bindings/wasm/dist`, run `npm publish`, adding `--tag next` for a release candidate. `publishConfig.access` is already `public`. npm gives a package's first version the `latest` dist-tag as well, even with `--tag next`, so `npm install @docspec/wasm` resolves to this version until the first stable release. The job never moves `latest` to a candidate; to do that in the meantime, run `npm dist-tag add @docspec/wasm@<version> latest` by hand.
4. Wait until the next release PR is ready to merge. Then, on npmjs.com, open `@docspec/wasm` > **Settings** > **Trusted Publisher** and add GitHub Actions with owner `docspec`, repository `docspec`, workflow filename `ci.yml`, and environment `release`. Under **Allowed actions**, allow `npm publish`: a new configuration allows only `npm stage publish`, and the job publishes directly with `npm publish`. Leave `npm dist-tag` off; the job never runs it.
5. Merge the release PR within 2 days and check that `publish-npm-wasm` published the new version. That first publish validates the configuration. Re-running `CI` for the hand-published version does not, because the job skips a version that is already on npm.
6. In the package's **Settings**, set **Publishing access** to "Require two-factor authentication and disallow tokens".

After that, `publish-npm-wasm` publishes every release automatically.

### npm Recovery

- **Job failed or was cancelled before publishing.** Fix the cause and re-run the failed `CI` run. If a newer version reached npm in the meantime, the re-run publishes under `backfill` and leaves `latest` and `next` alone. GitHub keeps only one publish job waiting behind the running one, so a third release queued in quick succession cancels the waiting job; re-run it.
- **Artifact verification failed.** The log of the publish step has one `verify-artifact:` error per problem: an unexpected or missing file, or a `package.json` field that differs. `build-npm-wasm` runs the same check before it uploads the package, and so does the `wasm` job on every pull request, so a failure here means that the package changed between the build job's check and the publish job, or that the crate version at the release tag is not the tag's version. Do not publish that package by hand. Find out what changed it, starting with the `build-npm-wasm` log and the `npm-wasm` artifact of the run. Re-running the failed job downloads the same artifact and fails the same way. If the cause is a bug in the packaging scripts, fix it and ship a patch release: both jobs take the scripts from the release tag.
- **`backfill` points at an old version.** That is expected after a late publish and changes nothing for `npm install @docspec/wasm`. To drop the tag, run `npm dist-tag rm @docspec/wasm backfill`.
- **A broken version was published.** npm never lets you republish a version. Deprecate it with `npm deprecate @docspec/wasm@X.Y.Z "<reason>"`, then ship a patch release. Within 72 hours you can `npm unpublish` instead, but only if nothing depends on it.
- **Trusted Publishing OIDC failure.** Check that the npm Trusted Publisher settings name `ci.yml` and `release` exactly, that **Allowed actions** includes `npm publish`, that the configuration has not expired, and that the `publish-npm-wasm` job still has `id-token: write`.
- **Trusted Publisher configuration expired.** A configuration that did not publish within 2 days of being created can no longer be used or edited. Delete it, add it again as in step 4 of the setup, and publish with it within 2 days: re-run the failed `CI` run if its version is not on npm yet, otherwise merge the next release PR.

### Adding a Binding

Follow [bindings/README.md](bindings/README.md): put the crate at `bindings/<target>/`, give it `just <target>-package` and `just <target>-smoke` recipes, add a PR job that runs them, and add `build-<registry>-<target>` and `publish-<registry>-<target>` jobs next to the npm ones. Then add a one-time setup section here for its registry.

## Historical Notes

Before v1.5.0, DocSpec used independent per-crate versioning. Each crate had its own version, and releases were tagged with component-specific tags like `docspec-core-v0.3.1` or `docspec-cli-v0.2.0`. These tags are retained in git history and will not be rewritten.

The very early tags `v0.2.0` and `v0.3.0` predate the monorepo split. They refer to a single-crate era before the workspace was restructured. They are also retained as-is.

Starting with `v1.5.0`, all releases use the unified ecosystem version. The tag format is `vX.Y.Z` with no component prefix. Anything before `v1.5.0` predates the unified-version policy and should be treated as historical context, not as a model for current practice.

If you're looking at an old tag and wondering why the version numbers don't add up, that's why.
