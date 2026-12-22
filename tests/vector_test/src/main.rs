// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Replay tests/oracle output against linked Rattle libraries.
use wasmparser::Parser;

fn bytes(s: &str) -> Vec<u8> {
    assert_eq!(s.len() % 2, 0);
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn trace(fields: &[&str]) -> usize {
    let step: usize = fields[1].parse().unwrap();
    let xs = bytes(fields[2]);
    let mut parser = Parser::new();
    let mut limit = 0;
    let mut i = 0;
    let mut done = false;
    for word in &fields[3..] {
        assert!(!done);
        let want: Vec<usize> = word.split(',').map(|s| s.parse().unwrap()).collect();
        let c = parser.parse(&xs[i..limit], limit == xs.len());
        assert_eq!(
            [c.0 as usize, c.1 as usize, c.2, c.3, c.4 as usize, c.5].as_slice(),
            want,
            "offset {i}, limit {limit}"
        );
        assert!(c.2 <= c.3 && i + c.3 <= limit);
        if c.0 == 0 {
            assert_eq!(parser.parse(&xs[i..limit], false), c);
            limit = (limit + step).min(xs.len());
        }
        i += c.3;
        done = c.0 == 6;
    }
    assert!(done);
    assert_eq!(i, xs.len());
    fields.len() - 3
}

fn boundaries() {
    let header = b"\0asm\x01\0\0\0";
    let mut p = Parser::new();
    for n in 0..8 {
        assert_eq!(p.parse(&header[..n], false).0, 0);
        assert_eq!(p.parse(&header[..n], true).0, 1);
        let mut bad = *header;
        bad[n] ^= 1;
        assert_eq!(p.parse(&bad, true).0, 1);
    }
    assert_eq!(p.parse(header, true).0, 2);
    for bad in [
        &[128u8][..],
        &[10, 0],
        &[10, 1, 128],
        &[1, 128, 128, 128, 128, 16],
    ] {
        assert_eq!(p.parse(bad, false).0, 1);
    }
    assert_eq!(p.parse(&[10, 3, 1], false), (4, 10, 2, 3, 1, 2));
    assert_eq!(p.parse(&[2, 0, 11], false).0, 1);
    assert_eq!(p.parse(&[1], false).0, 0);
    assert_eq!(p.parse(&[1], true).0, 1);
    assert_eq!(p.parse(&[1, 0], true).0, 5);
    assert_eq!(p.parse(&[], true).0, 6);
    assert_eq!(p.parse(&[], true).0, 1);
    assert_eq!(wasm_binary::number(&[], usize::MAX, false), None);
    assert_eq!(operators::read(&[1], usize::MAX), None);
    let m = [
        0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 127, 3, 2, 1, 0, 10, 6, 1, 4, 0, 65, 1, 11,
    ];
    assert!(validation::validate(&m));
    for i in 0..m.len() {
        assert!(!validation::validate(&m[..i]));
    }
    for i in [
        8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 26,
    ] {
        let mut bad = m;
        bad[i] ^= 1;
        assert!(!validation::validate(&bad));
    }
}

fn main() {
    let path = std::env::args_os().nth(1).expect("vector path");
    let file = std::fs::read_to_string(path).unwrap();
    let mut counts = [0usize; 4];
    let mut steps = 0;
    for line in file.lines() {
        let f: Vec<_> = line.split_whitespace().collect();
        let xs = bytes(f[2]);
        match f[0] {
            "i" => {
                let signed = f[1] == "1";
                let expected = (
                    f[3].parse().unwrap(),
                    f[4].parse().unwrap(),
                    f[5].parse().unwrap(),
                );
                assert_eq!(wasm_binary::read32(&xs, 0, signed), expected, "{line}");
                let mut shifted = vec![17; 3];
                shifted.extend(&xs);
                assert_eq!(
                    wasm_binary::number(&shifted, 3, signed),
                    (expected.0 == 2).then_some((expected.1, expected.2 + 3))
                );
                counts[0] += 1;
            }
            "o" => {
                let want = (
                    f[3].parse().unwrap(),
                    f[4].parse().unwrap(),
                    f[5].parse().unwrap(),
                );
                assert_eq!(
                    operators::read(&xs, f[1].parse().unwrap()),
                    Some(want),
                    "{line}"
                );
                counts[1] += 1;
            }
            "v" => {
                let ok = f[4] == "1";
                assert_eq!(
                    operators::validate_i32(&xs, f[1].parse().unwrap()),
                    ok,
                    "{line}"
                );
                assert_eq!(validation::validate(&bytes(f[3])), ok, "{line}");
                counts[2] += 1;
            }
            "p" => {
                steps += trace(&f);
                counts[3] += 1;
            }
            _ => panic!("bad record"),
        }
    }
    assert_eq!(counts, [7680, 733, 1175, 40]);
    boundaries();
    println!(
        "vector_test: {} passed, 0 failed",
        counts.iter().sum::<usize>()
    );
    println!(
        "{counts:?} integers, operators, validations, traces. {steps} incremental parse calls."
    );
}
