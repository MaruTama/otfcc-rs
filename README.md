<p align="center"><img src="https://raw.githubusercontent.com/caryll/design/master/caryll-logo-libs-githubreadme.png" width=200></p><h1 align="center">otfcc-rs</h1><p align="center"><a target="_blank" href="https://github.com/MaruTama/otfcc-rs/actions/workflows/rust.yml"><img src="https://github.com/MaruTama/otfcc-rs/actions/workflows/rust.yml/badge.svg" alt=""></a> <a href="https://github.com/caryll/otfcc/releases"><img src="https://img.shields.io/github/release/caryll/otfcc.svg" alt="Version"></a> <a target="_blank" href="https://gitter.im/caryll/otfcc"><img src="https://img.shields.io/gitter/room/caryll/otfcc.svg" alt=""></a></p>

`otfcc-rs` is a fork of [otfcc](https://github.com/caryll/otfcc), a library and
utility for parsing and writing OpenType font files, migrated from C to Rust
— see [`RUST_MIGRATION.md`](RUST_MIGRATION.md) for the migration's status,
design decisions, and full history. The original C implementation has since
been fully retired; the sections below (installation, usage) describe
prebuilt binaries and package-manager installs from the project's C-era
releases, which still work the same way. For building or testing the Rust
port itself from source, see `RUST_MIGRATION.md`'s "Everyday use" section
instead.

## Key features

* JSON serialization of TrueType and CFF OpenType fonts.
* Building OpenType fonts from JSON.
* Full support for OpenType features (`GSUB`, `GPOS` and `GDEF`), CID-keyed CFF, vertical metrics, and more.
* **4× faster than `ttx` on CFF OTF, and 40× on TTF.**
* **900× faster than `makeotf` for building a fully-optimized CFF OTF.**

## Installation

### Prebuilt binaries

Each [release](https://github.com/MaruTama/otfcc-rs/releases) carries
`otfccbuild` and `otfccdump` for two platforms:

| Platform | Archive |
| --- | --- |
| Linux x64 (glibc 2.34 or newer: Ubuntu 22.04, Debian 12 and later) | `otfcc-rs-<tag>-x86_64-unknown-linux-gnu.tar.gz` |
| macOS arm64 (Apple silicon) | `otfcc-rs-<tag>-aarch64-apple-darwin.tar.gz` |

An archive holds the two tools with no directory around them, and three
text files: `LICENSE` (Apache License 2.0, the license of otfcc-rs),
`NOTICE`, and `THIRD-PARTY-LICENSES.txt`, the licenses of the code the
tools are built from. Keep the three with the tools when you pass the
binaries on. Beside each archive is `<archive>.sha256`, one line in the form
`sha256sum` writes. The address of a file is
`https://github.com/MaruTama/otfcc-rs/releases/download/<tag>/<file>`.

To download a release, check it and unpack it on Linux:

```bash
tag=v0.10.5
archive=otfcc-rs-$tag-x86_64-unknown-linux-gnu.tar.gz
curl -fsSLO "https://github.com/MaruTama/otfcc-rs/releases/download/$tag/$archive"
curl -fsSLO "https://github.com/MaruTama/otfcc-rs/releases/download/$tag/$archive.sha256"
sha256sum -c "$archive.sha256"
tar -xzf "$archive" otfccbuild otfccdump
./otfccdump --version
```

On macOS, use `aarch64-apple-darwin` in the name and
`shasum -a 256 -c "$archive.sha256"` for the check.

The `.sha256` file comes from the same place as the archive, so it shows
that the download is whole, not who made it. A build that must not change
under you should keep the SHA-256 of the archive it was tested with in its
own repository, and compare with that:

```bash
echo "<sha256 you recorded>  $archive" | sha256sum -c -
```

### Other platforms

Build from source; see [Building](#building).

## Usage

### `otfccdump` : Dump an OpenType font file into JSON
```
otfccdump [OPTIONS] input.[otf|ttf|ttc]

 -h, --help              : Display this help message and exit.
 -v, --version           : Display version information and exit.
 -o <file>               : Set output file path to <file>. When absent the dump
                           will be written to STDOUT.
 -n <n>, --ttc-index <n> : Use the <n>th subfont within the input font.
 --pretty                : Prettify the output JSON.
 --ugly                  : Force uglify the output JSON.
 --verbose               : Show more information when building.
 --ignore-glyph-order    : Do not export glyph order information.
 --glyph-name-prefix pfx : Add a prefix to the glyph names.
 --ignore-hints          : Do not export hinting information.
 --decimal-cmap          : Export 'cmap' keys as decimal number.
 --format <v1|v2>        : Output format. v1 (the default) is one JSON file.
                           v2 writes the directory given by -o: font.json,
                           plus one file per glyph under glyf/, with contour
                           points as [x, y] arrays ([x, y, 0] off-curve), and
                           glyph lists that chaining rules share named.
 --name-by-hash          : Name glyphs using its hash value.
 --add-bom               : Add BOM mark in the output. (It is default on Windows
                           when redirecting to another program. Use --no-bom to
                           turn it off.)
```

#### The v2 format

`otfccdump --format v2 -o font.otfccdir font.ttf` writes a directory meant
for reading and editing by hand. The output directory must not exist yet or
must be empty.

```
font.otfccdir/
  font.json      every table but the glyphs; "glyf" maps each glyph name,
                 in glyph order, to its file
  glyf/
    A_.json      one glyph per file, laid out for reading
    a.json
    _notdef.json
```

- A glyph's file name comes from its name so that it is safe on every file
  system: an upper-case letter is followed by `_` (so `A` and `a` stay apart
  where case is ignored), other characters outside `A-Z a-z 0-9 - _ .` and a
  leading `.` become `_`, Windows device names (`con`, `aux`, ...) get a `_`
  prefix, and a name that would still clash gets `~2`, `~3`, ... The real
  name is the key in `font.json`.
- A contour point is `[x, y]` on the curve and `[x, y, 0]` off it, instead of
  `{"x": x, "y": y, "on": true}`. In a variable font a coordinate can be the
  same `[default, {"delta": ...}]` array as in v1.
- In a chaining lookup, a glyph list of two or more glyphs that the rules use
  more than once is written once, in the lookup's `classes`, and the rules
  name it instead of repeating it:

  ```json
  "classes": { "@c1": ["LamIni", "LamMed", "KafIni"] },
  "subtables": [
      { "match": ["@c1", ["AlefFin"]], "apply": [...], ... },
      { "match": ["@c1", ["HehFin"]], "apply": [...], ... }
  ]
  ```

  Changing a list in `classes` changes every rule that names it. Class-based
  (format 2) subtables become many rules over the same few lists, so this
  shortens fonts that use them a lot (Noto Nastaliq Urdu: 13 MB to 4.9 MB).
  `otfccbuild` accepts `classes` in v1 JSON too.
- `otfccbuild font.otfccdir -o font.ttf` reads it back; the result is the same
  font, byte for byte, as building from the v1 dump. It only reads regular
  files directly under `glyf/` (not a symbolic link, a FIFO or a device), each
  glyph its own file, and refuses an index of more than 65,535 glyphs.

### `otfccbuild` : Build an OpenType font file from JSON
```
Usage : otfccbuild [OPTIONS] [input.json] -o output.[ttf|otf]

 input.json                : Path to input file. When absent the input will be
                             read from the STDIN. A directory is read as a
                             v2 dump (otfccdump --format v2).

 -h, --help                : Display this help message and exit.
 -v, --version             : Display version information and exit.
 -o <file>                 : Set output file path to <file>.
 -s, --dummy-dsig          : Include an empty DSIG table in the font. For some
                             Microsoft applications, DSIG is required to enable
                             OpenType features.
 -O<n>                     : Specify the level for optimization.
     -O0                     Turn off any optimization.
     -O1                     Default optimization.
     -O2                     More aggressive optimizations for web font. In this
                             level, the following options will be set:
                               --merge-features
                               --short-post
                               --subroutinize
     -O3                     The most aggressive opptimization strategy will be
                             used. In this level, these options will be set:
                               --force-cid
                               --ignore-glyph-order
 --verbose                 : Show more information when building.

 --ignore-hints            : Ignore the hinting information in the input.
 --keep-average-char-width : Keep the OS/2.xAvgCharWidth value from the input
                             instead of stating the average width of glyphs.
                             Useful when creating a monospaced font.
 --keep-unicode-ranges     : Keep the OS/2.ulUnicodeRange[1-4] as-is.
 --keep-modified-time      : Keep the head.modified time in the json, instead of
                             using current time.

 --short-post              : Don't export glyph names in the result font.
 --ignore-glyph-order, -i  : Ignore the glyph order information in the input.
 --keep-glyph-order, -k    : Keep the glyph order information in the input.
                             Use to preserve glyph order under -O2 and -O3.
 --dont-ignore-glyph-order : Same as --keep-glyph-order.
 --merge-features          : Merge duplicate OpenType feature definitions.
 --dont-merge-features     : Keep duplicate OpenType feature definitions.
 --merge-lookups           : Merge duplicate OpenType lookups.
 --dont-merge-lookups      : Keep duplicate OpenType lookups.
 --force-cid               : Convert name-keyed CFF OTF into CID-keyed.
 --subroutinize            : Subroutinize CFF table.
 --stub-cmap4              : Create a stub `cmap` format 4 subtable if format
                             12 subtable is present.
```

## Building

otfcc-rs is written in Rust and builds with Cargo on Linux, macOS and
Windows. Install Rust with [rustup](https://rustup.rs/); the toolchain
version is pinned in `rust-toolchain.toml` and rustup fetches it on the
first build.

```bash
cargo build --release --locked
```

The two tools are then at `target/release/otfccdump` and
`target/release/otfccbuild`.


## License

otfcc-rs is licensed under the [Apache License 2.0](LICENSE). It is a Rust
port of [otfcc](https://github.com/caryll/otfcc), which is under the same
license; [`NOTICE`](NOTICE) names the copyright holders, and
[`THIRD-PARTY-NOTICES`](THIRD-PARTY-NOTICES) holds the notices of the code
and data otfcc carried from other projects.
