// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Replay tests/oracle output against linked Rattle libraries.
use binary_reader::BinaryReader;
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
    let mut checked = module_reader::Parser::new();
    let mut limit = 0;
    let mut i = 0;
    let mut done = false;
    for word in &fields[3..] {
        assert!(!done);
        let want: Vec<usize> = word.split(',').map(|s| s.parse().unwrap()).collect();
        let c = parser.parse(&xs[i..limit], limit == xs.len());
        assert_eq!(checked.parse(&xs[i..limit], limit == xs.len()), c);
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

fn scalar_boundaries() {
    assert_eq!(scalar_ops::read(&[], usize::MAX), None);
    assert_eq!(scalar_ops::block_type(&[64], 0), Some((64, 1)));
    assert_eq!(scalar_ops::block_type(&[192, 0], 0), Some((320, 2)));
    assert_eq!(scalar_ops::block_type(&[255, 127], 0), None);
    assert_eq!(
        scalar_ops::block_type(&[255, 255, 255, 255, 15], 0),
        Some((256 + u32::MAX as u64, 5))
    );
    assert_eq!(scalar_ops::block_type(&[], usize::MAX), None);
    assert_eq!(
        scalar_stack::block(vec![], true, 126, true),
        Some(vec![126])
    );
    assert_eq!(scalar_stack::block(vec![127], false, 126, false), None);
    assert_eq!(
        scalar_stack::block(vec![127], false, 64, true),
        Some(vec![127])
    );
    assert_eq!(scalar_ops::read(&[28, 0], 0), None);
    assert_eq!(scalar_ops::read(&[28, 2, 127, 126], 0), None);
    assert_eq!(scalar_ops::read(&[28, 1, 123], 0), None);
    assert_eq!(scalar_ops::shape(64), None);
    assert_eq!(scalar_ops::shape(197), None);
    assert_eq!(scalar_stack::remove(vec![], true, 126), Some(vec![]));
    assert_eq!(scalar_stack::remove(vec![], false, 126), None);
    assert_eq!(scalar_stack::remove(vec![127], true, 126), None);
    assert_eq!(
        scalar_stack::effect(vec![126, 0, 127], true, &[], 27, 0),
        Some(vec![126])
    );
    assert_eq!(
        scalar_stack::effect(vec![0, 0, 127], true, &[], 28, 125),
        Some(vec![125])
    );
    assert_eq!(
        scalar_stack::effect(vec![126, 127, 127], true, &[], 27, 0),
        None
    );
    assert_eq!(
        scalar_stack::effect(vec![127, 127, 126], false, &[], 27, 0),
        None
    );
    assert_eq!(scalar_stack::effect(vec![], true, &[], 32, u64::MAX), None);
    assert_eq!(scalar_tables::types(&[1, 96, 0, 1, 123]), None);
    assert_eq!(scalar_tables::locals(&[1, 0, 123, 11], &[]), None);
    assert_eq!(
        scalar_tables::locals(&[1, 0, 126, 11], &[127]),
        Some((vec![127], 3))
    );
    assert_eq!(
        scalar_tables::locals(&[1, 1, 125], &[126]),
        Some((vec![126, 125], 3))
    );
    assert_eq!(scalar_tables::sizes(&[usize::MAX], &[]), None);
    assert!(!scalar_control::validate(&[0, 11], &[], &[0], 0));
    assert!(!scalar_control::validate(&[0, 11], &[], &[0], usize::MAX));
    let ty = scalar_tables::types(&[1, 96, 2, 126, 127, 1, 126]).unwrap();
    assert_eq!(ty, vec![(vec![126, 127], vec![126])]);
    let id = scalar_tables::funcs(&[1, 0], ty.len(), false, vec![]).unwrap();
    assert_eq!(id, vec![0]);
    let valid = &[0, 32, 0, 66, 42, 32, 1, 27, 11];
    let wrong = &[0, 32, 0, 65, 42, 32, 1, 27, 11];
    assert!(scalar_control::validate(valid, &ty, &id, 0));
    assert!(!scalar_control::validate(wrong, &ty, &id, 0));

    // Target the original i32 control checker independently.
    for (body, results, expected) in [
        (&[0, 0, 2, 64, 26, 11, 11][..], 0, false),
        (&[0, 3, 127, 65, 0, 13, 0, 65, 3, 11, 11], 1, true),
        (&[0, 65, 1, 65, 2, 65, 0, 13, 0, 11], 2, true),
        (&[0, 0, 16, 1, 11], 0, false),
        (&[1, 0, 126, 11], 0, false),
        (&[1, 0, 123, 11], 0, false),
        (&[1, 207, 134, 3, 127, 11], 0, true),
        (&[1, 208, 134, 3, 127, 11], 0, false),
    ] {
        assert_eq!(
            control::validate(body, &[(1, results)], 1, results),
            expected,
            "{body:?}"
        );
    }
}

fn table_boundaries() {
    // This profile uses the shorthand spelling only.
    for ty in [112, 111] {
        assert_eq!(fun_tables::tables(&[1, 99, ty, 0, 0], vec![]), None);
        assert_eq!(elements::segments(&[1, 5, 99, ty, 0], &[], &[], 0), None);
    }
    assert_eq!(fun_tables::read(&[112, 0, 1], usize::MAX), None);
    assert_eq!(fun_tables::limits(5, u64::MAX, Some(u64::MAX)), Some(126));
    assert_eq!(fun_tables::limits(1, u32::MAX as u64, Some(1 << 32)), None);
    let full = vec![(127, 112); 100000];
    assert_eq!(fun_tables::tables(&[1, 112, 0, 0], full.clone()), None);
    assert_eq!(fun_tables::tables(&[0], full).unwrap().len(), 100000);
    assert_eq!(elements::item(&[210, 0, 11], 0, true, 112, 1), Some(3));
    assert_eq!(elements::item(&[210, 0, 11], 0, true, 111, 1), None);
    assert_eq!(
        elements::item(&[210, 0, 11], usize::MAX, true, 112, 1),
        None
    );
    assert_eq!(elements::item(&[0], 0, false, 112, 0), None);
    assert_eq!(elements::read(&[0], usize::MAX, &[], &[], 1), None);
    assert_eq!(table_ops::branches(&[1, 0], 0), None);
    assert_eq!(
        table_ops::branches(&[0, 129, 0, 255], 0),
        Some((vec![], 1, 3))
    );
    assert_eq!(table_ops::read(&[17, 0, 0], usize::MAX), None);
    assert_eq!(
        table_externals::exports(&[1, 0, 1, 0], &[], 0, 0, 1, 999998),
        Some(999999)
    );
    assert_eq!(
        table_externals::exports(&[1, 0, 1, 0], &[], 0, 0, 1, 999999),
        None
    );
    assert!(branch_table::accepts(&[0, 126], false, &[127, 126]));
    assert!(branch_table::accepts(&[126], true, &[127, 126]));
    assert!(!branch_table::accepts(&[127], true, &[127, 126]));
    assert!(!branch_table::accepts(&[126], false, &[127, 126]));
    assert_eq!(
        table_stack::indirect(
            vec![126, 127],
            false,
            &[(127, 112)],
            &[(vec![126], vec![125])],
            0,
            0
        ),
        Some(vec![125])
    );
    assert_eq!(
        table_stack::indirect(
            vec![126, 127],
            false,
            &[(127, 111)],
            &[(vec![126], vec![125])],
            0,
            0
        ),
        None
    );
    assert_eq!(
        table_stack::indirect(vec![], true, &[(127, 112)], &[(vec![126], vec![125])], 1, 0),
        None
    );
    assert!(table_control::validate(
        &[0, 65, 1, 14, 0, 0, 11],
        &[(vec![], vec![])],
        &[0],
        0,
        &[],
        &[],
        0,
        &[],
        &[]
    ));
    assert!(!table_validation::validate(
        b"\0asm\x01\0\0\0\x04\x04\x01\x70\x02\x00"
    ));
}

fn core_boundaries() {
    table_boundaries();
    // Prefixes supplied to standalone section readers must be trusted.
    assert_eq!(storage_sections::memories(&[0], vec![0]), Some(vec![0]));
    assert_eq!(
        storage_sections::globals(&[0], vec![(0, false)]),
        Some(vec![(0, false)])
    );
    // New globals require a scalar type. Default memory declarations produce i32.
    assert_eq!(
        storage_sections::globals(&[1, 0, 0, 65, 1, 11], vec![]),
        None
    );
    assert_eq!(
        storage_sections::memories(&[1, 0, 0], vec![]),
        Some(vec![127])
    );
    for op in [80, 123, 69] {
        let tys = [(vec![], vec![126])];
        let body = [0, 0, 13, 0, op, 11];
        assert_eq!(scalar_control::validate(&body, &tys, &[0], 0), op == 123);
    }
    // The body and append helpers assume validated caller-supplied tables.
    let example = [0, 65, 0, 11];
    let fabricated = [(vec![], vec![0])];
    assert!(scalar_control::validate(&example, &fabricated, &[0], 0));
    assert_eq!(scalar_tables::types(&[1, 96, 0, 1, 0]), None);
    let invalid = scalar_tables::funcs(&[0], 1, false, vec![1]).unwrap();
    assert_eq!(invalid, vec![1]);
    assert_eq!(scalar_tables::sizes(&invalid, &fabricated), None);
    assert_eq!(core_ops::read(&[40, 0, 0], usize::MAX), None);
    assert_eq!(
        core_ops::read(&[28, 129, 0, 127], 0),
        Some((28, 127, 0, 0, 4))
    );
    assert_eq!(core_ops::read(&[28, 1], 0), None);
    assert_eq!(core_ops::read(&[252, 12, 0, 0], 0), None);
    assert_eq!(storage::global_type(&[127, 1], usize::MAX), None);
    assert_eq!(storage::initializer(&[0, 11], 0, &[], 127), None);
    assert_eq!(
        storage::initializer(&[35, 0, 11], 0, &[(127, true)], 127),
        None
    );
    assert_eq!(
        storage::initializer(&[35, 0, 11], 0, &[(127, false)], 127),
        Some(3)
    );
    assert_eq!(storage::memory_type(0, 65536, None), Some(127));
    assert_eq!(storage::memory_type(4, 1 << 48, None), Some(126));
    assert_eq!(storage::memory_type(4, u64::MAX, None), None);
    assert_eq!(storage::memory_type(3, 1, None), None);
    assert_eq!(storage::memory_type(2, 1, Some(10)), None);
    assert_eq!(storage::memory_type(7, 1, Some(1)), Some(126));
    assert_eq!(
        storage_sections::memories(&[1, 0, 0], vec![126]),
        Some(vec![126, 127])
    );
    assert_eq!(
        storage_sections::globals(&[1, 126, 1, 35, 0, 11], vec![(126, false)]),
        Some(vec![(126, false), (126, true)])
    );
    assert_eq!(
        storage_sections::globals(&[1, 126, 1, 35, 0, 11], vec![(126, true)]),
        None
    );
    assert!(!storage_sections::segments(
        &[1, 0, 65, 0, 11, 1],
        &[127],
        &[]
    ));
    assert!(storage_sections::segments(
        &[1, 0, 65, 0, 11, 1, 42],
        &[127],
        &[]
    ));
    assert_eq!(core_externals::unit_charge(999998), Some(999999));
    assert_eq!(core_externals::unit_charge(999999), None);
    assert_eq!(core_externals::unit_charge(usize::MAX), None);
    assert_eq!(
        core_externals::imports(
            &[3, 0, 0, 2, 0, 0, 0, 0, 3, 127, 0, 0, 0, 0, 0],
            &[(vec![127], vec![126])]
        ),
        Some((vec![0], vec![127], vec![(127, false)], 7))
    );
    assert_eq!(
        core_externals::exports(&[2, 1, 65, 0, 0, 1, 65, 2, 0], &[(1, 1)], 1, 0, 7),
        None
    );
    assert_eq!(
        core_externals::exports(&[2, 1, 65, 0, 0, 1, 66, 2, 0], &[(1, 1)], 1, 0, 7),
        Some(12)
    );
    assert_eq!(
        core_effects::effect(
            vec![126, 127, 127],
            false,
            &[126, 127],
            &[],
            0,
            (266, 0, 0, 1, 0)
        ),
        Some(vec![])
    );
    assert_eq!(
        core_effects::effect(
            vec![126, 127, 126],
            false,
            &[126, 127],
            &[],
            0,
            (266, 0, 0, 1, 0)
        ),
        None
    );
}

fn boundaries() {
    core_boundaries();
    scalar_boundaries();
    assert_eq!(type_budget::charge(998999, (998, 0)), Some(999999));
    assert_eq!(type_budget::charge(998999, (999, 0)), None);
    assert_eq!(type_budget::charge(998999, (998, 1)), None);
    assert_eq!(type_budget::charge(usize::MAX, (0, 0)), None);
    assert_eq!(type_budget::charge(0, (usize::MAX, 0)), None);
    assert_eq!(type_budget::charge(0, (0, usize::MAX)), None);
    let mut cursor = BinaryReader::new(&[2, 97, 98, 128, 0, 65, 127, 11]);
    assert_eq!(cursor.read_bytes(usize::MAX), None);
    assert_eq!(cursor.read_name(), Some(b"ab".as_slice()));
    assert_eq!(cursor.read32(false), Some(0));
    assert_eq!(cursor.read_operator(), Some((65, u32::MAX)));
    assert_eq!(cursor.read_operator(), Some((11, 0)));
    assert!(cursor.eof());
    assert_eq!(cursor.read_operator(), None);
    assert_eq!(cursor.read_bytes(0), Some(&[][..]));
    assert_eq!(wide::read64(&[], usize::MAX, false), (0, 0, 0));
    assert_eq!(binary_reader::memory(&[], usize::MAX), None);
    assert_eq!(control::read(&[], usize::MAX), None);
    assert_eq!(section_reader::signature(&[], usize::MAX, false), None);
    assert_eq!(names::read(&[], usize::MAX), None);
    assert!(names::utf8(&[0xf4, 0x8f, 0xbf, 0xbf]));
    assert!(!names::utf8(&[0xf4, 0x90, 0x80, 0x80]));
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

// Local resource measurement for scalar calls and shallow indexed branches.
// The input modules exercise validation only. No WebAssembly code executes.
fn measure(kind: &str, arity: usize) {
    assert!(matches!(arity, 1 | 16 | 128));
    fn leb(mut n: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while n >= 128 {
            out.push(n as u8 | 128);
            n >>= 7;
        }
        out.push(n as u8);
        out
    }
    fn section(m: &mut Vec<u8>, id: u8, payload: &[u8]) {
        m.push(id);
        m.extend(leb(payload.len()));
        m.extend(payload);
    }
    let mut m = b"\0asm\x01\0\0\0".to_vec();
    let mut tys = vec![2, 96, 0];
    tys.extend(leb(arity));
    tys.extend(vec![126; arity]);
    tys.extend([96, 0, 0]);
    section(&mut m, 1, &tys);
    section(&mut m, 3, &[2, 0, 1]);
    let mut body = vec![0];
    for _ in 0..512 {
        match kind {
            "calls" => body.extend([16, 0, 0]),
            "branches" => body.extend([2, 0, 0, 13, 0, 11, 0]),
            _ => panic!("expected calls or branches"),
        }
    }
    body.push(11);
    let mut code = vec![2, 3, 0, 0, 11];
    code.extend(leb(body.len()));
    code.extend(body);
    section(&mut m, 10, &code);
    assert!(core_validation::validate(&m));
    assert!(scalar_validation::validate(&m));
    let mut samples = Vec::new();
    for _ in 0..17 {
        let start = std::time::Instant::now();
        for _ in 0..5 {
            assert!(scalar_validation::validate(std::hint::black_box(&m)));
        }
        samples.push(start.elapsed().as_nanos() / 5);
    }
    samples.sort_unstable();
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let hwm = status.lines().find(|s| s.starts_with("VmHWM:")).unwrap();
    println!(
        "{kind} arity={arity} bytes={} median_ns={} {hwm}",
        m.len(),
        samples[8]
    );
}

fn main() {
    let path = std::env::args_os().nth(1).expect("vector path");
    if path == "--measure" {
        let mut args = std::env::args().skip(2);
        measure(&args.next().unwrap(), args.next().unwrap().parse().unwrap());
        return;
    }
    let file = std::fs::read_to_string(path).unwrap();
    let mut counts = [0usize; 21];
    let mut accepted_tables = 0;
    let mut accepted_scalar = 0;
    let mut accepted_core = 0;
    let mut short_calls = 0;
    let mut valid = 0;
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
                let mut shifted_result = expected;
                if expected.0 == 2 {
                    shifted_result.2 += 3;
                }
                assert_eq!(wasm_binary::read32(&shifted, 3, signed), shifted_result);
                assert_eq!(
                    wasm_binary::number(&shifted, 3, signed),
                    (expected.0 == 2).then_some((expected.1, expected.2 + 3))
                );
                let mut r = BinaryReader::new(&shifted);
                assert_eq!(r.read_bytes(3), Some(&shifted[..3]));
                assert_eq!(r.read32(signed), (expected.0 == 2).then_some(expected.1));
                assert_eq!(r.position(), 3 + expected.2);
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
                assert_eq!(module_validation::validate(&bytes(f[3])), ok, "{line}");
                assert_eq!(scalar_validation::validate(&bytes(f[3])), ok, "{line}");
                assert_eq!(core_validation::validate(&bytes(f[3])), ok, "{line}");
                assert_eq!(table_validation::validate(&bytes(f[3])), ok, "{line}");
                counts[2] += 1;
            }
            "p" => {
                steps += trace(&f);
                counts[3] += 1;
            }
            "r" => {
                let pos = f[1].parse().unwrap();
                let expected = if f[3] == "-" {
                    None
                } else {
                    Some((
                        f[3].parse().unwrap(),
                        f[4].parse().unwrap(),
                        f[5].parse().unwrap(),
                    ))
                };
                assert_eq!(control::read(&xs, pos), expected, "{line}");
                if !(2..=4).contains(&xs[pos]) {
                    assert_eq!(operators::read(&xs, pos), expected, "{line}");
                }
                let mut r = BinaryReader::new(&xs);
                assert_eq!(r.read_bytes(pos), Some(&xs[..pos]));
                assert_eq!(r.read_operator(), expected.map(|(op, imm, _)| (op, imm)));
                assert_eq!(r.position(), expected.map_or(pos, |p| p.2));
                let bits = expected.map(|(op, imm, end)| (op, imm as u64, end));
                assert_eq!(scalar_ops::read(&xs, pos), bits, "{line}");
                counts[4] += 1;
            }
            "q" => {
                typed(&f, &xs);
                if f[1] == "n" {
                    let mut r = BinaryReader::new(&xs);
                    assert_eq!(r.read_bytes(1), Some(&xs[..1]));
                    if f[3] == "-" {
                        assert_eq!(r.read_name(), None);
                        assert_eq!(r.position(), 1);
                    } else {
                        let a: usize = f[3].parse().unwrap();
                        let b: usize = f[4].parse().unwrap();
                        assert_eq!(r.read_name(), Some(&xs[a..b]));
                        assert_eq!(r.position(), b);
                        assert_eq!(r.eof(), xs.len() == b);
                    }
                }
                counts[5] += 1;
            }
            "t" => {
                short_calls += trace_prefix(&f, &xs[1..], line);
                counts[6] += 1;
            }
            "m" => {
                let ok = f[1] == "1";
                assert_eq!(module_validation::validate(&xs), ok, "{line}");
                valid += ok as usize;
                assert_eq!(scalar_validation::validate(&xs), ok, "{line}");
                assert_eq!(core_validation::validate(&xs), ok, "{line}");
                assert_eq!(table_validation::validate(&xs), ok, "{line}");
                counts[7] += 1;
            }
            "w" => {
                let signed = f[1] == "1";
                let expected = (
                    f[3].parse().unwrap(),
                    f[4].parse().unwrap(),
                    f[5].parse().unwrap(),
                );
                assert_eq!(wide::read64(&xs, 0, signed), expected, "{line}");
                let mut buf = vec![0xff];
                buf.extend(&xs);
                let mut r = BinaryReader::new(&buf);
                assert_eq!(r.read_bytes(1), Some(&buf[..1]));
                assert_eq!(r.read64(signed), (expected.0 == 2).then_some(expected.1));
                assert_eq!(r.position(), 1 + expected.2);
                counts[8] += 1;
            }
            "b" => {
                let expected = if f[3] == "-" {
                    None
                } else {
                    Some((
                        (
                            f[3].parse().unwrap(),
                            f[4].parse().unwrap(),
                            if f[5] == "-" {
                                None
                            } else {
                                Some(f[5].parse().unwrap())
                            },
                            if f[6] == "-" {
                                None
                            } else {
                                Some(f[6].parse().unwrap())
                            },
                        ),
                        f[7].parse().unwrap(),
                    ))
                };
                assert_eq!(binary_reader::memory(&xs, 1), expected, "{line}");
                let mut r = BinaryReader::new(&xs);
                assert!(r.read_bytes(1).is_some());
                assert_eq!(r.read_memory(), expected.map(|v| v.0));
                assert_eq!(r.position(), expected.map_or(1, |v| v.1));
                counts[9] += 1;
            }
            "s" => {
                let ok = f[1] == "1";
                assert_eq!(scalar_validation::validate(&xs), ok, "{line}");
                accepted_scalar += ok as usize;
                assert_eq!(core_validation::validate(&xs), ok, "{line}");
                assert_eq!(table_validation::validate(&xs), ok, "{line}");
                counts[10] += 1;
            }
            "y" => {
                let pos = f[1].parse().unwrap();
                let expected = if f[3] == "-" {
                    None
                } else {
                    Some((
                        f[3].parse().unwrap(),
                        f[4].parse().unwrap(),
                        f[5].parse().unwrap(),
                    ))
                };
                assert_eq!(scalar_ops::read(&xs, pos), expected, "{line}");
                let mut r = BinaryReader::new(&xs);
                assert!(r.read_bytes(pos).is_some());
                assert_eq!(
                    r.read_scalar_operator(),
                    expected.map(|(op, imm, _)| (op, imm))
                );
                assert_eq!(r.position(), expected.map_or(pos, |p| p.2));
                counts[11] += 1;
            }
            "x" => {
                let ok = f[1] == "1";
                assert_eq!(core_validation::validate(&xs), ok, "{line}");
                assert_eq!(table_validation::validate(&xs), ok, "{line}");
                accepted_core += ok as usize;
                counts[12] += 1;
            }
            "z" => {
                let i = f[1].parse().unwrap();
                let want = if f[3] == "-" {
                    None
                } else {
                    Some((
                        f[3].parse().unwrap(),
                        f[4].parse().unwrap(),
                        f[5].parse().unwrap(),
                        f[6].parse().unwrap(),
                        f[7].parse().unwrap(),
                    ))
                };
                assert_eq!(core_ops::read(&xs, i), want, "{line}");
                if let Some((op, _, _, _, _)) = want {
                    let align = if f[8] == "-" {
                        None
                    } else {
                        Some(f[8].parse().unwrap())
                    };
                    assert_eq!(core_ops::access(op).map(|p| p.1), align, "{line}");
                }
                let mut cursor = BinaryReader::new(&xs);
                assert!(cursor.read_bytes(i).is_some());
                assert_eq!(
                    cursor.read_core_operator(),
                    want.map(|(tag, imm, a, b, _)| (tag, imm, a, b))
                );
                assert_eq!(cursor.position(), want.map_or(i, |p| p.4));
                counts[13] += 1;
            }
            "g" => {
                let want = (
                    f[3].parse().unwrap(),
                    f[4] == "1",
                    f[5].parse().unwrap(),
                    f[6].parse().unwrap(),
                );
                assert_eq!(storage::global(&xs, 1, &[]), Some(want), "{line}");
                counts[14] += 1;
            }
            "d" => {
                let mem = if f[3] == "-" {
                    None
                } else {
                    Some(f[3].parse().unwrap())
                };
                let want = (
                    mem,
                    f[4].parse().unwrap(),
                    f[5].parse().unwrap(),
                    f[6].parse().unwrap(),
                );
                assert_eq!(
                    storage::segment(&xs, 1, &[127, 126], &[]),
                    Some(want),
                    "{line}"
                );
                counts[15] += 1;
            }
            "j" => {
                // Rust decoded TypedSelectMulti. The profile excludes these arities.
                let mut r = BinaryReader::new(&xs);
                assert!(r.read_bytes(1).is_some());
                assert_eq!(r.read_scalar_operator(), None);
                assert_eq!(r.read_core_operator(), None);
                assert_eq!(r.position(), 1);
                counts[16] += 1;
            }
            "h" => {
                let ok = f[1] == "1";
                assert_eq!(table_validation::validate(&xs), ok, "{line}");
                accepted_tables += ok as usize;
                counts[17] += 1;
            }
            "a" => {
                let high = if f[6] == "-" {
                    None
                } else {
                    Some(f[6].parse().unwrap())
                };
                let want = (
                    (f[3].parse().unwrap(), f[4].parse().unwrap()),
                    f[5].parse().unwrap(),
                    high,
                    f[7].parse().unwrap(),
                );
                assert_eq!(fun_tables::read(&xs, 1), Some(want), "{line}");
                assert_eq!(
                    fun_tables::tables(&xs, vec![]),
                    Some(vec![want.0]),
                    "{line}"
                );
                counts[18] += 1;
            }
            "l" => {
                let tables = [(127, 112), (126, 112), (127, 111), (126, 111)];
                let table = if f[4] == "-" {
                    None
                } else {
                    Some(f[4].parse().unwrap())
                };
                let want = (
                    f[3].parse().unwrap(),
                    table,
                    f[5].parse().unwrap(),
                    f[6].parse().unwrap(),
                    f[7].parse().unwrap(),
                    f[8].parse().unwrap(),
                );
                assert_eq!(
                    elements::read(&xs, 1, &tables, &[], 1),
                    Some(want),
                    "{line}"
                );
                assert_eq!(
                    elements::segments(&xs, &tables, &[], 1),
                    Some(vec![want.2]),
                    "{line}"
                );
                counts[19] += 1;
            }
            "u" => {
                let want = if f[3] == "-" {
                    None
                } else {
                    let r = (
                        f[3].parse().unwrap(),
                        f[4].parse().unwrap(),
                        f[5].parse().unwrap(),
                        f[6].parse().unwrap(),
                        f[7].parse().unwrap(),
                    );
                    Some((r, f[8..].iter().map(|x| x.parse().unwrap()).collect()))
                };
                assert_eq!(table_ops::read(&xs, 1), want, "{line}");
                counts[20] += 1;
            }
            _ => panic!("bad record"),
        }
    }
    assert_eq!(
        counts,
        [
            9216, 733, 1175, 40, 231, 6370, 1764, 1950, 14336, 656, 14827, 986, 10594, 3614, 8, 24,
            2, 5683, 58, 36, 129
        ]
    );
    assert_eq!((steps, short_calls, valid), (4458, 4658, 379));
    assert_eq!(accepted_scalar, 633);
    assert_eq!(accepted_core, 657);
    assert_eq!(accepted_tables, 516);
    boundaries();
    println!(
        "vector_test: {} passed, 0 failed",
        counts.iter().sum::<usize>()
    );
    println!(
        "{counts:?} integers, operators, validations, traces, extra instructions, typed reads, prefix traces, module checks, wide integers, memory types, scalar modules, scalar operators, core modules, memory operators, globals, data segments, expected profile exclusions, table modules, table types, element segments, table and branch instructions. {accepted_tables} accepted table modules. {accepted_core} accepted core modules. {accepted_scalar} accepted scalar modules. {steps} incremental calls, {short_calls} prefix calls and {valid} accepted extended modules."
    );
}

fn trace_prefix(fields: &[&str], xs: &[u8], line: &str) -> usize {
    let mut parser = module_reader::Parser::new();
    let mut i = 0;
    let mut done = false;
    let eof = fields[1] == "1";
    for expected in &fields[3..] {
        assert!(!done);
        let want: Vec<usize> = expected.split(',').map(|s| s.parse().unwrap()).collect();
        let c = parser.parse(&xs[i..], eof);
        assert_eq!(
            [c.0 as usize, c.1 as usize, c.2, c.3, c.4 as usize, c.5].as_slice(),
            want,
            "offset {i}, {line}"
        );
        assert!(c.2 <= c.3 && c.3 <= xs.len() - i);
        if c.0 < 2 {
            assert_eq!(parser.parse(&xs[i..], eof), c, "{line}");
        }
        i += c.3;
        done = c.0 < 2 || c.0 == 6;
    }
    assert!(done);
    fields.len() - 3
}

fn typed(f: &[&str], xs: &[u8]) {
    let want = if f[3] == "-" {
        None
    } else {
        Some(
            f[3..]
                .iter()
                .map(|x| x.parse::<usize>().unwrap())
                .collect::<Vec<_>>(),
        )
    };
    let read = match f[1] {
        "n" => names::read(xs, 1).map(|(a, b)| vec![a, b]),
        "e" => section_reader::export(xs, 1)
            .map(|(a, b, kind, index, end)| vec![a, b, kind as usize, index as usize, end]),
        "f" => section_reader::function_import(xs, 1)
            .map(|(a, b, c, d, index, end)| vec![a, b, c, d, index as usize, end]),
        "s" => {
            let only = section_reader::signature(xs, 1, true);
            section_reader::signature(xs, 1, false).map(|(a, b, c, d)| {
                if let Some(r) = only {
                    assert_eq!(r, (a, b, c, d));
                }
                vec![a, b, c, d, only.is_some() as usize]
            })
        }
        "l" => section_reader::local_group(xs, 1)
            .map(|(count, ty, end)| vec![count as usize, ty as usize, end]),
        _ => panic!(),
    };
    assert_eq!(read, want, "{f:?}");
}
