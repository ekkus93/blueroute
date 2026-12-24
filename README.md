# BlueRoute

[![CI](https://github.com/ekkus93/blueroute/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/ekkus93/blueroute/actions/workflows/ci.yml)

BlueRoute is a friendly Linux application for creating ordinary TCP/IP networks over Bluetooth PAN/BNEP without requiring Wi-Fi infrastructure.

The project is designed around a shared Rust core and background daemon, with CLI, TUI, and Tauri desktop front ends. Multi-hop networking is designed around normal Linux IP routing between Bluetooth PAN segments rather than tunneling IP through Bluetooth Mesh. It is built and tested in software, and has had only limited testing on real hardware.

BlueRoute targets compatible Linux computers with supported Bluetooth PAN hardware. Dell Chromebook 3100 systems are useful development/test fixtures, not a product requirement.

## Project status

BlueRoute is in early development. One computer can host a network, but joining one is not yet open for production use: it stays closed until the maintainer opens it, and hardware testing so far covers a few computers and adapters. See the [user guide](docs/USER_GUIDE.md) for what works today. The architecture and implementation backlog are maintained in:

- `docs/SPEC.md`
- `docs/TODO.md`

See `CONTRIBUTING.md` and `docs/DEVELOPMENT.md` for development conventions and checks.

For current setup, hosting, status and recovery, see the [user guide](docs/USER_GUIDE.md). For current commands and system-service diagnostics, see the [administrator guide](docs/ADMINISTRATOR.md). For common platform and connection failures, see the [troubleshooting guide](docs/TROUBLESHOOTING.md).
