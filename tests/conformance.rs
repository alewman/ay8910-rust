// SPDX-License-Identifier: MIT
//! The conformance kit: the examples still trace the same, and the formats hold.
//!
//! ay8910-python's `tests/test_conformance.py`, transcribed; the 19 examples are vendored in
//! `tests/conformance/` from ay8910-python's `examples/conformance/` at the pin. One test is
//! not transcribed: `test_make_examples_is_reproducible` runs the reference's own Python
//! script, which this crate does not have (rungs 2 and 3 run the reference itself instead).

use std::path::{Path, PathBuf};

use ay8910_rust::conformance::{
    check, diff_traces, load_manifest, main, manifest_from_json, trace_manifest, Event, Manifest,
    TRACE_HEADER,
};
use ay8910_rust::{PSG, VARIANTS};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance")
}

fn manifests() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(examples())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    paths.sort();
    paths
}

#[test]
fn test_there_are_examples() {
    let paths = manifests();
    assert_eq!(paths.len(), 19);
    let mut found: Vec<String> = paths
        .iter()
        .map(|p| load_manifest(p).unwrap().variant)
        .collect();
    found.sort();
    found.dedup();
    let mut all: Vec<String> = VARIANTS.iter().map(|v| v.name.to_string()).collect();
    all.sort();
    assert_eq!(found, all);
}

#[test]
fn test_this_chip_still_writes_every_reference_trace() {
    for path in manifests() {
        let reference = std::fs::read_to_string(path.with_extension("trace")).unwrap();
        let difference = diff_traces(
            reference.lines(),
            trace_manifest(&load_manifest(&path).unwrap()),
        );
        assert!(
            difference.is_none(),
            "{}: {}",
            path.display(),
            difference.unwrap()
        );
    }
}

#[test]
fn test_check_passes_on_the_examples() {
    assert_eq!(check(&examples()).unwrap(), Vec::<String>::new());
}

fn small() -> Manifest {
    let events = vec![
        Event::new(0, "write", 7, 0x3E).unwrap(),
        Event::new(0, "write", 8, 15).unwrap(),
        Event::new(4, "write", 0, 2).unwrap(),
        Event::new(40, "read", 0, 0).unwrap(),
        Event::new(41, "write", 7, 0x7E).unwrap(),
        Event::new(41, "write", 14, 0x21).unwrap(),
    ];
    Manifest::new("small", "AY-3-8910", events, 60).unwrap()
}

#[test]
fn test_a_trace_is_the_output_at_every_clock() {
    let lines = trace_manifest(&small());
    assert_eq!(
        lines[..4],
        [
            TRACE_HEADER,
            "# small AY-3-8910",
            "L 0 0 0 0",
            "P 0 255 255"
        ]
    );
    assert!(lines.iter().any(|l| l == "R 40 2") && lines.iter().any(|l| l == "P 41 33 255"));
    assert_eq!(lines.last().unwrap(), "# end 60 clocks 6 events");
    let mut chip = PSG::default();
    chip.write_register(7, 0x3E);
    chip.write_register(8, 15);
    chip.run(4);
    chip.write_register(0, 2);
    chip.run(56);
    let mut outputs = vec![[0u8, 0, 0]];
    outputs.extend(chip.take_outputs());
    let changes: std::collections::BTreeMap<usize, [u8; 3]> = lines
        .iter()
        .filter(|l| l.starts_with("L "))
        .map(|l| {
            let n: Vec<usize> = l[2..].split(' ').map(|x| x.parse().unwrap()).collect();
            (n[0], [n[1] as u8, n[2] as u8, n[3] as u8])
        })
        .collect();
    let mut current = None;
    for (clock, expected) in outputs.iter().enumerate() {
        current = changes.get(&clock).copied().or(current);
        assert_eq!(current, Some(*expected));
    }
}

#[test]
fn test_diff_names_the_first_line_that_differs() {
    let reference = trace_manifest(&small());
    assert!(diff_traces(&reference, &reference).is_none());
    let mut changed: Vec<String> = reference[..5].to_vec();
    changed.push("L 9 9 9 9".into());
    changed.extend(reference[6..].iter().cloned());
    let difference = diff_traces(&reference, &changed).unwrap();
    assert_eq!(difference.line, 6);
    assert_eq!(
        diff_traces(&reference, &reference[..reference.len() - 1])
            .unwrap()
            .external,
        "(end of trace)"
    );
}

#[test]
fn test_a_manifest_round_trips_through_json() {
    let manifest = small();
    assert_eq!(manifest_from_json(&manifest.to_json()).unwrap(), manifest);
}

fn manifest_dict(changes: &[(&str, &str)]) -> String {
    let mut base: Vec<(String, String)> = [
        ("version", "1"),
        ("name", "\"x\""),
        ("variant", "\"AY-3-8910\""),
        ("clocks", "9"),
        ("events", "[]"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    for (key, value) in changes {
        match base.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 = value.to_string(),
            None => base.push((key.to_string(), value.to_string())),
        }
    }
    let fields: Vec<String> = base.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
    format!("{{{}}}", fields.join(", "))
}

#[test]
fn test_a_bad_manifest_is_refused() {
    let cases = [
        manifest_dict(&[("version", "2")]),
        manifest_dict(&[("variant", "\"AY-3-8911\"")]),
        manifest_dict(&[("extra", "0")]),
        manifest_dict(&[("events", "[[5, \"poke\", 0, 0]]")]),
        manifest_dict(&[("events", "[[5, \"write\", 0]]")]),
        manifest_dict(&[("events", "[[5, \"write\", 0, 256]]")]),
        manifest_dict(&[("events", "[[5, \"write\", 0, 0]]"), ("clocks", "3")]),
        manifest_dict(&[("events", "[[5, \"write\", 0, 0], [4, \"write\", 0, 0]]")]),
        manifest_dict(&[("events", "[[5, \"divider\", 2, 0]]")]),
        manifest_dict(&[
            ("events", "[[5, \"divider\", 3, 0]]"),
            ("variant", "\"YM2149\""),
        ]),
    ];
    for bad in cases {
        assert!(manifest_from_json(&bad).is_err(), "accepted: {bad}");
    }
    // And the base itself is good.
    assert!(manifest_from_json(&manifest_dict(&[])).is_ok());
}

fn run(args: &[&str]) -> (i32, String) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let mut out = Vec::new();
    let status = main(&args, &mut out);
    (status, String::from_utf8(out).unwrap())
}

#[test]
fn test_the_command_line() {
    let tmp = std::env::temp_dir().join(format!("ay8910-rust-cli-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let path = &manifests()[0];
    let path_s = path.to_str().unwrap();
    let (status, out) = run(&["trace", path_s]);
    assert_eq!(status, 0);
    assert_eq!(
        out,
        std::fs::read_to_string(path.with_extension("trace")).unwrap()
    );
    let port = tmp.join("port.trace");
    let port_s = port.to_str().unwrap();
    assert_eq!(run(&["trace", path_s, "--out", port_s]).0, 0);
    assert_eq!(run(&["diff", path_s, port_s]).0, 0);
    let text = std::fs::read_to_string(&port).unwrap();
    std::fs::write(&port, text.replacen("L 0 0 0 0", "L 0 1 0 0", 1)).unwrap();
    let (status, out) = run(&["diff", path_s, port_s]);
    assert_eq!(status, 1);
    assert!(out.contains("line 3"), "{out}");
    let missing = tmp.join("missing.json");
    assert_eq!(run(&["trace", missing.to_str().unwrap()]).0, 2);
    assert_eq!(run(&["check", examples().to_str().unwrap()]).0, 0);
}
