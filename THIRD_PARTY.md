# Third-party crates

The crates `Cargo.lock` resolves for this workspace, on every target it
describes, with the licence each declares in its manifest (`cargo metadata
--format-version 1 --locked`, the `license` field; `/` in old manifests is
written `OR`). 89 crates, all from crates.io.

Every licence here is compatible with GPL-3.0-or-later, the licence of the
first-party code (`NOTICE`): permissive licences (MIT, Apache-2.0, BSD-3-Clause,
Zlib, Unicode-3.0, Unlicense, CC0-1.0, MIT-0), and one crate that offers
LGPL-2.1-or-later only as one choice of three. `deny.toml` lists the licences
allowed, and `cargo deny check` fails CI on any other.

Regenerate this table after a change of `Cargo.lock`, and check it with
`cargo deny check licenses`.

| Crate | Version | Licence |
|---|---|---|
| [`aho-corasick`](https://github.com/BurntSushi/aho-corasick) | 1.1.5 | Unlicense OR MIT |
| [`anstream`](https://github.com/rust-cli/anstyle.git) | 1.0.0 | MIT OR Apache-2.0 |
| [`anstyle`](https://github.com/rust-cli/anstyle.git) | 1.0.14 | MIT OR Apache-2.0 |
| [`anstyle-parse`](https://github.com/rust-cli/anstyle.git) | 1.0.0 | MIT OR Apache-2.0 |
| [`anstyle-query`](https://github.com/rust-cli/anstyle.git) | 1.1.5 | MIT OR Apache-2.0 |
| [`anstyle-wincon`](https://github.com/rust-cli/anstyle.git) | 3.0.11 | MIT OR Apache-2.0 |
| [`anyhow`](https://github.com/dtolnay/anyhow) | 1.0.104 | MIT OR Apache-2.0 |
| [`arrayvec`](https://github.com/bluss/arrayvec) | 0.7.8 | MIT OR Apache-2.0 |
| [`bitflags`](https://github.com/bitflags/bitflags) | 2.13.2 | MIT OR Apache-2.0 |
| [`blake3`](https://github.com/BLAKE3-team/BLAKE3) | 1.8.7 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |
| [`cc`](https://github.com/rust-lang/cc-rs) | 1.11.3 | MIT OR Apache-2.0 |
| [`cfg-if`](https://github.com/rust-lang/cfg-if) | 1.0.5 | MIT OR Apache-2.0 |
| [`clap`](https://github.com/clap-rs/clap) | 4.6.9 | MIT OR Apache-2.0 |
| [`clap_builder`](https://github.com/clap-rs/clap) | 4.6.7 | MIT OR Apache-2.0 |
| [`clap_derive`](https://github.com/clap-rs/clap) | 4.6.9 | MIT OR Apache-2.0 |
| [`clap_lex`](https://github.com/clap-rs/clap) | 1.1.2 | MIT OR Apache-2.0 |
| [`colorchoice`](https://github.com/rust-cli/anstyle.git) | 1.0.5 | MIT OR Apache-2.0 |
| [`constant_time_eq`](https://github.com/cesarb/constant_time_eq) | 0.4.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| [`cpufeatures`](https://github.com/RustCrypto/utils) | 0.3.1 | MIT OR Apache-2.0 |
| [`equivalent`](https://github.com/indexmap-rs/equivalent) | 1.0.3 | Apache-2.0 OR MIT |
| [`errno`](https://github.com/lambda-fairy/rust-errno) | 0.3.15 | MIT OR Apache-2.0 |
| [`fastrand`](https://github.com/smol-rs/fastrand) | 2.5.0 | Apache-2.0 OR MIT |
| [`find-msvc-tools`](https://github.com/rust-lang/cc-rs) | 0.1.15 | MIT OR Apache-2.0 |
| [`getrandom`](https://github.com/rust-random/getrandom) | 0.4.3 | MIT OR Apache-2.0 |
| [`hashbrown`](https://github.com/rust-lang/hashbrown) | 0.17.2 | MIT OR Apache-2.0 |
| [`heck`](https://github.com/withoutboats/heck) | 0.5.0 | MIT OR Apache-2.0 |
| [`indexmap`](https://github.com/indexmap-rs/indexmap) | 2.14.2 | Apache-2.0 OR MIT |
| [`is_terminal_polyfill`](https://github.com/polyfill-rs/is_terminal_polyfill) | 1.70.2 | MIT OR Apache-2.0 |
| [`lazy_static`](https://github.com/rust-lang-nursery/lazy-static.rs) | 1.5.1 | MIT OR Apache-2.0 |
| [`libc`](https://github.com/rust-lang/libc) | 0.2.191 | MIT OR Apache-2.0 |
| [`linux-raw-sys`](https://github.com/sunfishcode/linux-raw-sys) | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [`log`](https://github.com/rust-lang/log) | 0.4.35 | MIT OR Apache-2.0 |
| [`matchers`](https://github.com/hawkw/matchers) | 0.2.0 | MIT |
| [`memchr`](https://github.com/BurntSushi/memchr) | 2.8.3 | Unlicense OR MIT |
| [`nu-ansi-term`](https://github.com/nushell/nu-ansi-term) | 0.50.3 | MIT |
| [`object`](https://github.com/gimli-rs/object) | 0.41.0 | Apache-2.0 OR MIT |
| [`once_cell`](https://github.com/matklad/once_cell) | 1.21.4 | MIT OR Apache-2.0 |
| [`once_cell_polyfill`](https://github.com/polyfill-rs/once_cell_polyfill) | 1.70.2 | MIT OR Apache-2.0 |
| [`opus-pure`](https://github.com/stephenberry/opus-pure) | 0.2.4 | BSD-3-Clause |
| [`pin-project-lite`](https://github.com/taiki-e/pin-project-lite) | 0.2.18 | Apache-2.0 OR MIT |
| [`proc-macro2`](https://github.com/dtolnay/proc-macro2) | 1.0.107 | MIT OR Apache-2.0 |
| [`quote`](https://github.com/dtolnay/quote) | 1.0.47 | MIT OR Apache-2.0 |
| [`r-efi`](https://github.com/r-efi/r-efi) | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| [`regex-automata`](https://github.com/rust-lang/regex) | 0.4.19 | MIT OR Apache-2.0 |
| [`regex-syntax`](https://github.com/rust-lang/regex) | 0.8.12 | MIT OR Apache-2.0 |
| [`rustix`](https://github.com/bytecodealliance/rustix) | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| [`same-file`](https://github.com/BurntSushi/same-file) | 1.0.6 | Unlicense OR MIT |
| [`serde`](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 |
| [`serde_core`](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 |
| [`serde_derive`](https://github.com/serde-rs/serde) | 1.0.229 | MIT OR Apache-2.0 |
| [`serde_spanned`](https://github.com/toml-rs/toml) | 1.1.3 | MIT OR Apache-2.0 |
| [`sharded-slab`](https://github.com/hawkw/sharded-slab) | 0.1.7 | MIT |
| [`shlex`](https://github.com/comex/rust-shlex) | 2.0.1 | MIT OR Apache-2.0 |
| [`smallvec`](https://github.com/smallvec/smallvec) | 1.16.6 | MIT OR Apache-2.0 |
| [`strsim`](https://github.com/rapidfuzz/strsim-rs) | 0.11.1 | MIT |
| [`syn`](https://github.com/dtolnay/syn) | 2.0.119 | MIT OR Apache-2.0 |
| [`syn`](https://github.com/dtolnay/syn) | 3.0.10 | MIT OR Apache-2.0 |
| [`tempfile`](https://github.com/Stebalien/tempfile) | 3.27.0 | MIT OR Apache-2.0 |
| [`thiserror`](https://github.com/dtolnay/thiserror) | 2.0.21 | MIT OR Apache-2.0 |
| [`thiserror-impl`](https://github.com/dtolnay/thiserror) | 2.0.21 | MIT OR Apache-2.0 |
| [`thread_local`](https://github.com/Amanieu/thread_local-rs) | 1.1.10 | MIT OR Apache-2.0 |
| [`toml`](https://github.com/toml-rs/toml) | 1.2.2+spec-1.1.0 | MIT OR Apache-2.0 |
| [`toml_datetime`](https://github.com/toml-rs/toml) | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| [`toml_parser`](https://github.com/toml-rs/toml) | 1.1.6+spec-1.1.0 | MIT OR Apache-2.0 |
| [`toml_writer`](https://github.com/toml-rs/toml) | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| [`tracing`](https://github.com/tokio-rs/tracing) | 0.1.44 | MIT |
| [`tracing-attributes`](https://github.com/tokio-rs/tracing) | 0.1.31 | MIT |
| [`tracing-core`](https://github.com/tokio-rs/tracing) | 0.1.36 | MIT |
| [`tracing-log`](https://github.com/tokio-rs/tracing) | 0.2.0 | MIT |
| [`tracing-subscriber`](https://github.com/tokio-rs/tracing) | 0.3.23 | MIT |
| [`unicode-ident`](https://github.com/dtolnay/unicode-ident) | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| [`utf8parse`](https://github.com/alacritty/vte) | 0.2.2 | Apache-2.0 OR MIT |
| [`valuable`](https://github.com/tokio-rs/valuable) | 0.1.1 | MIT |
| [`walkdir`](https://github.com/BurntSushi/walkdir) | 2.5.1 | Unlicense OR MIT |
| [`winapi-util`](https://github.com/BurntSushi/winapi-util) | 0.1.11 | Unlicense OR MIT |
| [`windows`](https://github.com/microsoft/windows-rs) | 0.62.2 | MIT OR Apache-2.0 |
| [`windows-collections`](https://github.com/microsoft/windows-rs) | 0.3.2 | MIT OR Apache-2.0 |
| [`windows-core`](https://github.com/microsoft/windows-rs) | 0.62.2 | MIT OR Apache-2.0 |
| [`windows-future`](https://github.com/microsoft/windows-rs) | 0.3.2 | MIT OR Apache-2.0 |
| [`windows-implement`](https://github.com/microsoft/windows-rs) | 0.60.2 | MIT OR Apache-2.0 |
| [`windows-interface`](https://github.com/microsoft/windows-rs) | 0.59.3 | MIT OR Apache-2.0 |
| [`windows-link`](https://github.com/microsoft/windows-rs) | 0.2.1 | MIT OR Apache-2.0 |
| [`windows-numerics`](https://github.com/microsoft/windows-rs) | 0.3.1 | MIT OR Apache-2.0 |
| [`windows-result`](https://github.com/microsoft/windows-rs) | 0.4.1 | MIT OR Apache-2.0 |
| [`windows-strings`](https://github.com/microsoft/windows-rs) | 0.5.1 | MIT OR Apache-2.0 |
| [`windows-sys`](https://github.com/microsoft/windows-rs) | 0.61.2 | MIT OR Apache-2.0 |
| [`windows-threading`](https://github.com/microsoft/windows-rs) | 0.2.1 | MIT OR Apache-2.0 |
| [`winnow`](https://github.com/winnow-rs/winnow) | 1.0.5 | MIT |
| [`zlib-rs`](https://github.com/trifectatechfoundation/zlib-rs) | 0.6.8 | Zlib |
