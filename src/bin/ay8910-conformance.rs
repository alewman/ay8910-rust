// SPDX-License-Identifier: MIT
//! `ay8910-conformance`: ay8910-python's conformance command line (`python -m
//! ay8910_python.conformance`), for this crate.
//!
//! ```text
//! ay8910-conformance trace MANIFEST.json [--out FILE]
//! ay8910-conformance diff MANIFEST.json PORT.trace
//! ay8910-conformance check tests/conformance
//! ```

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = ay8910_rust::conformance::main(&args, &mut std::io::stdout().lock());
    std::process::exit(status);
}
