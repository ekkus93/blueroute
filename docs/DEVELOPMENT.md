# BlueRoute Development Guide

## Baseline

The initial development and packaging baseline is Debian 13 with BlueZ, NetworkManager, systemd, and system D-Bus. This is a practical baseline, not a statement that BlueRoute's architecture is Debian-only.

The initial Rust toolchain is pinned in `rust-toolchain.toml` to Rust 1.95.0. Cargo manifests declare a minimum Rust version of 1.95.

## Debian packages

For the current Rust-only workspace baseline, install the normal build tools plus the runtime services BlueRoute will integrate with:

```bash
sudo apt update
sudo apt install -y \
  build-essential \
  pkg-config \
  bluez \
  network-manager \
  dbus \
  systemd
```

Building the whole workspace also compiles the Tauri 2 desktop shell (`apps/desktop/src-tauri`), which needs the GTK/WebKit development libraries (the same list CI installs):

```bash
sudo apt install -y \
  libwebkit2gtk-4.1-dev \
  libgtk-3-dev \
  libsoup-3.0-dev \
  librsvg2-dev \
  libayatana-appindicator3-dev
```

Keep this list synchronized with `.github/workflows/ci.yml` and package metadata.

## Rust toolchain

Install `rustup`, then enter the repository. Rustup will use `rust-toolchain.toml`; alternatively install the pinned toolchain explicitly:

```bash
rustup toolchain install 1.95.0 --profile minimal --component rustfmt,clippy
```

Verify:

```bash
rustc --version
cargo --version
cargo fmt --version
cargo clippy --version
```

## Required checks

Run these before committing Rust changes:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p blueroute-daemon --all-targets --features experimental-join --locked -- -D warnings
cargo test -p blueroute-daemon --features experimental-join --locked
```

`cargo test --workspace` includes the documentation check in `tools/doc-check`
(`blueroute-doc-check`, CCR-R3-06). It fails on a broken local link or `#fragment` in the tracked
Markdown, a table row with the wrong number of cells, a repeated or missing original task ID in
`TODO.md` and `TODO_CONSOLIDATED.md`, and, in the consolidated remediation and follow-up
registers, a repeated task ID, a requirement without exactly one owner row, a scenario or owner
naming an unknown task, a parent state that disagrees with its tasks, or an evidence row that
disagrees with its parent. It also fails when an `#[ignore]` test is run by no
`cargo test ... --ignored` line in `.github/workflows/ci.yml`, when a test whose ignore reason
mentions a bus is run without `dbus-run-session`, or when such a CI line selects no ignored test
and so would pass while running nothing (CCF-INTEGRATION-04). To list every finding at once:

```bash
cargo run -p blueroute-doc-check --locked
```

Formatting problems can be fixed with:

```bash
cargo fmt --all
```

## Frontend toolchain

The desktop frontend (React + TypeScript, built with Vite) lives in `apps/desktop`; the Tauri 2 Rust shell is `apps/desktop/src-tauri`. Only the desktop frontend needs Node.js; the daemon, CLI and TUI do not.

- Node.js is pinned to **26.13.0** (`.node-version`, `engines` in `apps/desktop/package.json`) and npm to **11.20.0** (the npm bundled with that Node release). `.npmrc` sets `engine-strict=true` and exact saves; CI verifies both versions.
- Dependencies are pinned exactly and locked by `apps/desktop/package-lock.json`. Always install with `npm ci`.
- Run from `apps/desktop`:

```bash
npm ci
npm run format:check   # prettier (npm run format to fix)
npm run lint           # oxlint; warnings fail the run
npm run typecheck
npm test               # vitest
npm run build          # type-check + vite build into ui/dist
npx tauri build --debug --no-bundle   # build the desktop binary without packaging
```

The linter is [oxlint](https://oxc.rs) (pinned in `package.json`, configured in `.oxlintrc.json`), chosen because typescript-eslint does not support TypeScript 7, which has no JavaScript compiler API. Correctness rules are errors, suspicious ones warnings (`--deny-warnings` fails on either), and the React hooks rules (`rules-of-hooks`, `exhaustive-deps`) are errors. **No rule is disabled or excepted:** findings are fixed in the code. Consequences worth knowing:

- The frontend uses React's classic JSX transform (`"jsx": "react"`, `jsxRuntime: "classic"` in Vite), and every JSX file imports `React`, as `react/react-in-jsx-scope` requires.
- The compiler-based effect rules cannot analyze `try/finally`, so effects and memoized callbacks avoid `finally`; `useDaemon` uses a never-throwing helper instead.
- Status regions use `<output>` and grouped controls `<fieldset>` rather than explicit `role` attributes.
- Every `vi.fn` mock is typed after the interface member it replaces.
- The stylesheet is linked from `ui/index.html`, not imported for its side effect.

To run the app against the daemon on this machine, use `npm run tauri dev` from `apps/desktop` (it starts the Vite dev server and opens the window).

The look is Material 3: Google's `@material/web` components for buttons, fields, radios and dialogs, the color roles in `ui/src/theme/colors.css`, and the layout in `ui/src/theme/app.css`. Fonts (Plus Jakarta Sans, Inter, JetBrains Mono) and Material Symbols icons are bundled, so the app needs no network access and keeps its strict CSP. To change the palette, edit the seed in `scripts/theme.mjs` and run `npm run theme`; commit the regenerated `colors.css`. For design work without a daemon, run `npx vite` and open `http://127.0.0.1:1420/preview.html?scenario=idle|network|client|blocked|error|lost&page=network|devices|diagnose|settings&theme=light|dark`; it renders the real app against canned answers and is not part of the build.

`packaging/debian/build-package.sh` builds two packages: `blueroute` (daemon, CLI, TUI) and `blueroute-desktop` (the app, launcher and icon). Building them needs the pinned Node.js as well as Rust, because the app embeds its built frontend; it also needs `dpkg-dev` for `dpkg-shlibdeps`.

## Test classes

### Deterministic tests

These must be suitable for ordinary CI whenever feasible:

- domain identifiers and state machines;
- topology and route algorithms;
- addressing policy;
- protocol serialization/parsing;
- persistence migrations;
- adapter translation using fakes/mocks;
- CLI/UI behavior driven by a fake daemon.

Tests put their temporary files under `std::env::temp_dir()`. `.cargo/config.toml` sets `TMPDIR`
to the workspace's git-ignored `tmp/` directory for everything Cargo runs, so they stay out of the
system `/tmp`. An explicitly set `TMPDIR` still takes precedence.

### Linux integration tests

Use namespaces, virtual interfaces, fake D-Bus services, or controlled system services when practical. These tests may require a Linux runner but should avoid physical radio requirements unless the behavior under test is inherently hardware-dependent.

Tests that need a D-Bus broker are `#[ignore]`, so `cargo test --workspace` skips them, and each
runs in CI under its own `dbus-run-session` (the commands are listed in `CLAUDE.md` and
`.github/workflows/ci.yml`). Their isolation:

- **Broker.** A private session bus per CI line. Tests that need the system bus re-run their own
  binary with `DBUS_SYSTEM_BUS_ADDRESS` set to that private bus.
- **Services.** Stand-ins replace BlueZ, NetworkManager, logind and PolicyKit on that bus. No
  host service, adapter or network configuration is touched.
- **State.** File stores live in temporary directories, and control sessions use mutual TLS on
  loopback.

A test ignored with the reason `run by <parent>` is a scenario that its parent runs in a child
process; the parent asserts the child's pass count. The documentation check keeps every ignored
test tied to a CI line (see [Required checks](#required-checks)).

Tests of earlier daemons do not run older binaries. The supported older revisions are `af56171`
(before C-02) and `b5d7b41` (C-02). Their restore and package-removal code is lifted into
test-only modules: `apps/daemon/src/single_star/af56171_restore.rs`, `b5d7b41_restore.rs` and
`apps/daemon/src/removal/older_scope.rs`. That code runs over today's file stores, as ordinary
(not ignored) tests.

### Physical Bluetooth acceptance

Real PAN/BNEP behavior, controller connection limits, throughput, range, suspend/resume, and adapter quirks require physical hardware. Record exact evidence under `docs/platforms/` or `docs/hardware/`. A passing CI job is never a substitute for these tests.

## Repository layout

- `crates/blueroute-core`: hardware-independent domain logic.
- `crates/blueroute-protocol`: shared API/control protocol types.
- `crates/blueroute-linux`: Linux-specific adapters.
- `crates/blueroute-client`: reusable daemon client.
- `apps/daemon`: background service.
- `apps/cli`: command-line client.
- `apps/tui`: terminal UI.
- `apps/desktop`: desktop/Tauri application boundary.
- `tools/doc-check`: documentation and CI-coverage consistency check, run by `cargo test` (not
  shipped).
- `docs/`: product, architecture, development, and test evidence.

Every crate is implemented; [SPEC.md](SPEC.md) ("Current implementation status and boundaries") says what each one does and what is still incomplete. New functionality goes behind these boundaries.
