# FILESYSTEM

## Layout

`filesystem/fs_builder.py` builds `filesystem/fs.bin` from `filesystem/conf.conf`. The image has 3 fixed regions:

| Region     | Address   | Size            | Contents                       |
|------------|-----------|-----------------|--------------------------------|
| Kernel     | `0x00`    | up to `0x10000` | Raw kernel binary              |
| File table | `0x10000` | `0x1000`        | File count (4 bytes) + headers |

Each file table header is 32 bytes:

| Offset        | Size | Field                     |
|---------------|------|---------------------------|
| `0x00`–`0x17` | 24   | File name (null-padded)   |
| `0x18`–`0x1B` | 4    | File size (bytes)         |
| `0x1C`–`0x1F` | 4    | Binary address (absolute) |

## `nex.toml` format

```
[paths]
libs = "os/lib/"
build = "build"

[KERNEL]
path = "KERNEL/kernel.nex"

[PROGRAMS]
shell = "KERNEL/shell.nex"
hello_world = "programs/print.bin"

[FILES]
text-file = "files/text_file.txt"
```

- `[KERNEL]` takes a single path (no `name =` prefix).
- `[PROGRAMS]` entries are compiled and get a file-table entry.
- `[FILES]` entries are copied byte-for-byte into the image untouched (no compilation) — for arbitrary data files.

## Auto-compilation

Any `.nex` path under `[KERNEL]` or `[PROGRAMS]` is compiled automatically — `fs_builder.py` calls `compiler.compiler.main()` on it before building the image, and uses the resulting `.bin`. `.bin` paths are used as-is. This means you never hand-compile the kernel or programs before building the filesystem; just point `conf.conf` at the `.nex` source.

## Building

```
cargo run -- compile {source}
cargo run -- emu build/{filename}.bin

e.g. 
cargo run -- compile tests/compiler.nex
cargo run -- emu build/compiler.bin

in the tui, write run to start execution
```
