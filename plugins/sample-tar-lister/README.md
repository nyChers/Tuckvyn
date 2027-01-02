# sample-tar-lister

Example external plugin for Tuckvyn's process plugin protocol v1 (see
`docs/design/adr-plugin-system.md`). It is a standalone Rust executable that
speaks JSON Lines over stdin/stdout and can list, read and extract plain TAR
archives.

## Build

```sh
cargo build --release --manifest-path plugins/sample-tar-lister/Cargo.toml
```

The executable is `plugins/sample-tar-lister/target/release/sample-tar-lister`
(`sample-tar-lister.exe` on Windows).

## Install

Create `%APPDATA%\tuckvyn\plugins\sample-tar-lister\` (on Linux/macOS:
`$XDG_CONFIG_HOME/tuckvyn/plugins/sample-tar-lister/`, default
`~/.config/tuckvyn/plugins/sample-tar-lister/`), copy `plugin.toml` and the
built executable into it, then run:

```sh
tuckvyn plugins list
tuckvyn plugins enable sample-tar-lister
tuckvyn plugins test sample-tar-lister
tuckvyn plugins test sample-tar-lister --archive path/to/archive.tar
```

External plugins are disabled by default; `plugins enable` writes the choice to
`plugins.json` next to the `plugins` directory.

For a quick try without installing, point the CLI at a scratch root:

```sh
mkdir -p /tmp/tuckvyn-demo/plugins/sample-tar-lister
cp plugins/sample-tar-lister/plugin.toml plugins/sample-tar-lister/target/release/sample-tar-lister* /tmp/tuckvyn-demo/plugins/sample-tar-lister/
TUCKVYN_PLUGIN_CONFIG_DIR=/tmp/tuckvyn-demo tuckvyn plugins enable sample-tar-lister
TUCKVYN_PLUGIN_CONFIG_DIR=/tmp/tuckvyn-demo tuckvyn plugins test sample-tar-lister
TUCKVYN_PLUGIN_CONFIG_DIR=/tmp/tuckvyn-demo tuckvyn plugins test sample-tar-lister --archive path/to/archive.tar
```

Plugin-location overrides use the `TUCKVYN_*` prefix:
`TUCKVYN_PLUGIN_CONFIG_DIR`, `TUCKVYN_PLUGINS_DIR` and
`TUCKVYN_BUILTIN_PLUGINS_DIRS`. The previously documented `TUCKUYN_*`
spellings are deprecated aliases that are still accepted, with the new name
taking precedence and the old name used as a fallback.

## Protocol

The host injects `TUCKVYN_PLUGIN_PROTOCOL` (`1`) and `TUCKVYN_PLUGIN_ID` (`<id>`). For backward compatibility it also injects the deprecated aliases `TUCKUYN_PLUGIN_PROTOCOL` and `TUCKUYN_PLUGIN_ID` with the same values; plugin authors should read the `TUCKVYN_*` names first and fall back to the old spelling when the new name is unset or empty.

One JSON request line on stdin, one JSON response line on stdout, then exit.

| request `op` | fields | success fields |
| --- | --- | --- |
| `probe` | `archive` (may be empty for a handshake) | `format`: `"tar"` or `null` |
| `list` | `archive` | `entries`: `[{path, is_dir, size?, modified?}]` |
| `read` | `archive`, `entry`, `dest` | `size`: bytes written to `dest` |
| `extract` | `archive`, `dest` (directory) | `files`, `bytes` |

Failures answer `{"v":1,"ok":false,"code":"E_...","message":"..."}`. The
sample uses `E_SAMPLE_BAD_REQUEST`, `E_SAMPLE_BAD_OP`, `E_SAMPLE_IO`,
`E_SAMPLE_BAD_TAR`, `E_SAMPLE_ENTRY_NOT_FOUND` and `E_SAMPLE_UNSAFE_PATH`.
