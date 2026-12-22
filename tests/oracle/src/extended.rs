// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! The reference controls acceptance, input consumption and error timing.
use super::*;
use wasmparser::{
    BlockType, Export, ExternalKind, FuncType, Import, OperatorsReader, TypeRef, ValType,
};
const HEADER: &[u8] = b"\0asm\x01\0\0\0";

pub fn integer(signed: bool, xs: &[u8]) {
    let mut reader = BinaryReader::new(xs, 0);
    let parsed = if signed {
        reader.read_var_i32().map(|x| x as u32)
    } else {
        reader.read_var_u32()
    };
    let (status, value, end) = match parsed {
        Ok(n) => (2, n, reader.original_position()),
        Err(e) if e.message() == "unexpected end-of-file" => {
            assert_eq!(e.offset(), xs.len() as u64);
            (0, 0, 0)
        }
        Err(e) => {
            assert_eq!(e.offset(), 4);
            assert!(e.message().starts_with("invalid var_"));
            (1, 0, 0)
        }
    };
    println!("i {} {} {status} {value} {end}", signed as u8, hex(xs));
}

fn trace_prefix(input: &[u8], eof: bool) {
    let mut p = Parser::new(0);
    let mut i = 0;
    let mut s = String::new();
    loop {
        let (tag, id, begin, used, count, size) = match p.parse(&input[i..], eof) {
            Err(_) => (1, 0, 0, 0, 0, 0),
            Ok(Chunk::NeedMoreData(_)) => (0, 0, 0, 0, 0, 0),
            Ok(Chunk::Parsed { consumed, payload }) => match payload {
                Payload::Version { .. } => (2, 0, 0, consumed, 0, 0),
                Payload::CodeSectionStart {
                    count,
                    unchecked_range,
                    size,
                } => (
                    4,
                    10,
                    unchecked_range.start as usize - i,
                    consumed,
                    count,
                    size,
                ),
                Payload::CodeSectionEntry(b) => {
                    (5, 10, b.range().start as usize - i, consumed, 0, 0)
                }
                Payload::End(_) => (6, 0, 0, consumed, 0, 0),
                other => {
                    let (id, r) = other.as_section().unwrap();
                    (3, id, r.start as usize - i, consumed, 0, 0)
                }
            },
        };
        write!(s, " {tag},{id},{begin},{used},{count},{size}").unwrap();
        i += used;
        if tag < 2 || tag == 6 {
            break;
        }
        assert_ne!(used, 0);
    }
    // A fixed byte before input keeps the empty case representable.
    println!("t {} ff{}{s}", eof as u8, hex(input));
}

fn cuts(data: &[u8]) {
    for cut in 0..=data.len() {
        trace_prefix(&data[..cut], false);
        trace_prefix(&data[..cut], true);
    }
}

fn operator(bytes: &[u8]) {
    let mut r = OperatorsReader::new(BinaryReader::new(bytes, 3));
    let encoded = match r.read() {
        Err(_) => "-".to_owned(),
        Ok(op) => {
            let imm = match op {
                Operator::Block { blockty }
                | Operator::Loop { blockty }
                | Operator::If { blockty } => match blockty {
                    BlockType::Empty => 64,
                    BlockType::Type(ValType::I32) => 127,
                    _ => panic!(),
                },
                Operator::Br { relative_depth } | Operator::BrIf { relative_depth } => {
                    relative_depth
                }
                Operator::Call { function_index } => function_index,
                Operator::LocalGet { local_index }
                | Operator::LocalSet { local_index }
                | Operator::LocalTee { local_index } => local_index,
                Operator::GlobalGet { global_index } | Operator::GlobalSet { global_index } => {
                    global_index
                }
                Operator::TableGet { table } | Operator::TableSet { table } => table,
                Operator::I32Const { value } => value as u32,
                _ => 0,
            };
            format!("{} {imm} {}", bytes[0], r.original_position())
        }
    };
    println!("r 3 987654{} {encoded}", hex(bytes));
}

fn number_for(t: ValType) -> u8 {
    match t {
        ValType::I32 => 127,
        ValType::I64 => 126,
        ValType::F32 => 125,
        ValType::F64 => 124,
        ValType::V128 => 123,
        _ => panic!(),
    }
}

fn typed(kind: &str, xs: &[u8]) {
    let mut r = BinaryReader::new(xs, 1);
    let result = (|| -> Option<String> {
        Some(match kind {
            "n" => {
                let name = r.read_string().ok()?;
                let end = r.original_position() as usize;
                format!("{} {end}", end - name.len())
            }
            "e" => {
                let exp = r.read::<Export>().ok()?;
                let kind = match exp.kind {
                    ExternalKind::Func => 0,
                    ExternalKind::Table => 1,
                    ExternalKind::Memory => 2,
                    ExternalKind::Global => 3,
                    ExternalKind::Tag => 4,
                    _ => panic!(),
                };
                let mut scan = BinaryReader::new(xs, 1);
                scan.read_string().unwrap();
                let end = scan.original_position() as usize;
                format!(
                    "{} {end} {kind} {} {}",
                    end - exp.name.len(),
                    exp.index,
                    r.original_position()
                )
            }
            "f" => {
                let imp = r.read::<Import>().ok()?;
                let TypeRef::Func(index) = imp.ty else {
                    return None;
                };
                let mut scan = BinaryReader::new(xs, 1);
                scan.read_string().unwrap();
                let b = scan.original_position() as usize;
                scan.read_string().unwrap();
                let d = scan.original_position() as usize;
                format!(
                    "{} {b} {} {d} {index} {}",
                    b - imp.module.len(),
                    d - imp.name.len(),
                    r.original_position()
                )
            }
            "s" => {
                if r.read_u8().ok()? != 96 {
                    return None;
                }
                let ty = r.read::<FuncType>().ok()?;
                let mut scan = BinaryReader::new(&xs[1..], 2);
                scan.read_var_u32().unwrap();
                let a = scan.original_position() as usize;
                let b = a + ty.params().len();
                let d = r.original_position() as usize;
                let c = d - ty.results().len();
                let only = ty
                    .params()
                    .iter()
                    .chain(ty.results())
                    .all(|t| *t == ValType::I32);
                format!("{a} {b} {c} {d} {}", only as u8)
            }
            "l" => {
                let count = r.read_var_u32().ok()?;
                let t = r.read::<ValType>().ok()?;
                format!("{count} {} {}", number_for(t), r.original_position())
            }
            _ => panic!(),
        })
    })();
    println!(
        "q {kind} 99{} {}",
        hex(xs),
        result.unwrap_or_else(|| "-".to_owned())
    );
}

fn readers() {
    for signed in [false, true] {
        for last in 0..=255 {
            for len in 0..5 {
                let mut xs = vec![143, 129, 172, 254][..len].to_vec();
                xs.extend([last, 0x7f, 0xaa, 0xbb]);
                integer(signed, &xs);
            }
        }
    }
    for op in [0, 1, 11, 15, 26, 27].into_iter().chain(69..=196) {
        operator(&[op, 42]);
    }
    for op in [2, 3, 4] {
        operator(&[op]);
        for t in [64, 127] {
            operator(&[op, t, 11]);
        }
    }
    for op in [12, 13, 16, 32, 33, 34, 35, 36, 37, 38, 65] {
        for bytes in [
            vec![],
            vec![1, 8],
            vec![127],
            vec![128],
            vec![128, 0, 1],
            vec![255, 255, 255, 255, 15],
            vec![255, 255, 255, 255, 127],
            vec![128, 128, 128, 128, 128, 0],
        ] {
            let mut buf = vec![op];
            buf.extend(bytes);
            operator(&buf);
        }
    }
    for name in ["", "name", "éß", "東京", "🦀", "\u{0}x"] {
        let mut ns = unsigned(name.len());
        ns.extend(name.as_bytes());
        for i in 0..=ns.len() {
            typed("n", &ns[..i]);
        }
        for kind in 0..=5 {
            let mut e = ns.clone();
            e.extend([kind, 255, 1, 23]);
            typed("e", &e);
        }
        let mut f = vec![1, b'm'];
        f.extend(ns);
        f.extend([0, 128, 0, 42]);
        for i in 0..=f.len() {
            typed("f", &f[..i]);
        }
    }
    for lead in 0..=255 {
        for tail in [0x80, 0x90, 0x9f, 0xa0, 0xbf, 0xc0] {
            for size in 1..=4 {
                let mut name = vec![size, lead];
                if size != 1 {
                    name.push(tail);
                    name.resize(1 + size as usize, 0xbf);
                }
                typed("n", &name);
            }
        }
    }
    for n in [0, 1, 127, 128, 1000, 1001] {
        for t in 123..=127 {
            let mut s = vec![96];
            s.extend(unsigned(n));
            s.extend(vec![t; n]);
            s.extend([129, 0, 127, 42]);
            typed("s", &s);
            typed("s", &s[..s.len() - 2]);
            let mut l = unsigned(n);
            l.extend([t, 42]);
            typed("l", &l);
        }
    }
}

fn validate(xs: &[u8]) {
    let ok = Validator::new().validate_all(xs).is_ok();
    println!("m {} {}", ok as u8, hex(xs));
}

fn assembled(parts: &[(u8, &[u8])]) -> Vec<u8> {
    let mut m = HEADER.to_vec();
    for (id, bytes) in parts {
        section(&mut m, *id, bytes);
    }
    m
}

fn profile() {
    for prefix in [b"BAD!".as_slice(), b"\0asm\x02\0\0\0", HEADER] {
        cuts(prefix);
    }
    validate(HEADER);
    for suffix in [
        &[10, 0][..],
        &[10, 1, 128],
        &[10, 1, 128, 0],
        &[10, 2, 0, 42],
        &[3, 2, 1, 0, 10, 1, 1, 128],
        &[3, 2, 1, 0, 10, 2, 1, 2, 0, 11],
        &[3, 2, 1, 0, 10, 2, 1, 0],
        &[3, 2, 1, 0, 10, 1, 0],
        &[10, 2, 1, 0],
        &[3, 2, 1, 0],
        &[3, 1, 0],
        &[3, 1, 0, 10, 1, 0],
        &[10, 1, 0],
        &[1, 1, 0, 1, 4, 0],
        &[3, 1, 0, 1, 1, 0],
        &[0, 0],
        &[0, 2, 1, 255],
        &[0, 2, 1, 65],
        &[0, 97, 115, 109],
        &[1, 1, 128],
        &[1, 0],
        &[14, 0],
        &[128],
        &[1, 128, 128, 128, 128, 16],
        &[8, 2, 0, 0],
        &[12, 1, 1],
        &[12, 1, 1, 11, 1, 0],
        &[12, 1, 1, 11, 1, 1],
        &[
            5, 1, 0, 13, 1, 0, 6, 1, 0, 9, 1, 0, 12, 1, 0, 10, 1, 0, 11, 1, 0,
        ],
    ] {
        let mut m = HEADER.to_vec();
        m.extend(suffix);
        cuts(&m);
    }
    let padded = assembled(&[
        (1, &[129, 0, 96, 128, 0, 129, 0, 127]),
        (3, &[129, 0, 128, 0]),
        (10, &[129, 0, 133, 0, 128, 0, 65, 0, 11]),
    ]);
    Validator::new().validate_all(&padded).unwrap();
    validate(&padded);
    cuts(&padded);
    let padded_index = assembled(&[
        (1, &[1, 96, 0, 1, 127]),
        (3, &[1, 128, 0]),
        (10, &[1, 4, 0, 65, 1, 11]),
    ]);
    validate(&padded_index);
    for arity in [0, 1, 127, 128, 1000, 1001] {
        let m = module(arity, &[vec![0, 32, 127, 11], vec![0, 65, 1, 11]]);
        validate(&m);
        if arity == 128 {
            cuts(&m);
        }
    }
    for count in [0, 1, 2, 17, 128] {
        let body = vec![0, 32, 0, 65, 1, 106, 11];
        let mut m = module(1, &vec![body; count]);
        validate(&m);
        if count <= 2 {
            cuts(&m);
        }
        if count > 0 {
            let n = m.len();
            m[n - 2] = 26;
            validate(&m);
        }
    }
    let tys = &[3, 96, 1, 127, 1, 127, 96, 0, 0, 96, 0, 2, 127, 127];
    let imports = &[1, 1, b'm', 1, b'f', 0, 0];
    let funcs = &[3, 1, 0, 2];
    let exports = &[2, 1, b'f', 0, 0, 1, b'g', 0, 2];
    let start = &[1];
    let code = &[3, 2, 0, 11, 6, 0, 32, 0, 16, 0, 11, 6, 0, 65, 1, 65, 2, 11];
    let parts = [
        (1, tys.as_slice()),
        (2, imports),
        (3, funcs),
        (7, exports),
        (8, start),
        (10, code),
    ];
    let m = assembled(&parts);
    Validator::new().validate_all(&m).unwrap();
    cuts(&m);
    validate(&m);
    for j in 1..=m.len() {
        validate(&m[..j]);
    }
    for (j, bad) in [
        (1, &[1, 1, b'm', 1, 255, 0, 0][..]),
        (1, &[1, 1, b'm', 1, b'f', 0, 3]),
        (2, &[3, 3, 0, 2]),
        (2, &[3, 1, 0, 2, 0]),
        (2, &[2, 1, 0]),
        (3, &[2, 1, b'f', 0, 0, 1, b'f', 0, 2]),
        (3, &[1, 1, b'f', 0, 4]),
        (3, &[2, 0, 0, 0, 0, 0, 1]),
        (4, &[0]),
        (4, &[2]),
        (4, &[4]),
        (4, &[128]),
        (4, &[129, 0]),
        (
            5,
            &[3, 2, 0, 11, 6, 0, 32, 0, 16, 4, 11, 6, 0, 65, 1, 65, 2, 11],
        ),
    ] {
        let mut broken = parts;
        broken[j].1 = bad;
        validate(&assembled(&broken));
    }
    let mut custom = assembled(&[(0, &[0, 42])]);
    custom.extend(&m[8..]);
    section(&mut custom, 0, &[1, 65]);
    validate(&custom);
    cuts(&custom);
    for r in 0..=2 {
        let mut ty = vec![1, 96, 1, 127, r];
        ty.extend(vec![127; r as usize]);
        let body = |b: &[u8]| {
            let mut code = vec![1];
            code.extend(unsigned(b.len()));
            code.extend(b);
            validate(&assembled(&[(1, &ty), (3, &[1, 0]), (10, &code)]));
        };
        for v in [
            &[0, 11][..],
            &[0, 0, 11],
            &[0, 0, 65, 1, 11],
            &[0, 0, 26, 11],
            &[0, 15, 11],
            &[0, 65, 1, 15, 11],
            &[0, 65, 1, 65, 2, 15, 11],
            &[0, 65, 1, 16, 0, 11],
            &[0, 16, 1, 11],
            &[1, 1, 127, 32, 1, 11],
            &[1, 1, 127, 32, 2, 11],
            &[1, 128, 1, 127, 32, 128, 1, 11],
            &[2, 1, 127, 2, 127, 32, 1, 33, 2, 32, 3, 11],
            &[1, 1, 127, 32, 1, 34, 0, 11],
            &[1, 0, 127, 11],
            &[0, 65, 0, 4, 127, 65, 1, 5, 65, 2, 11, 11],
            &[0, 65, 0, 4, 127, 65, 1, 11, 11],
            &[0, 65, 0, 4, 64, 5, 5, 11, 11],
            &[0, 65, 1, 5, 11],
            &[0, 65, 1, 11, 11],
            &[0, 65, 1, 2, 64, 26, 11, 11],
            &[0, 0, 2, 64, 26, 11, 11],
            &[0, 2, 127, 3, 64, 65, 1, 13, 0, 11, 65, 2, 11, 11],
            &[0, 0, 65, 1, 65, 0, 27, 11],
            &[0, 65, 1, 192, 193, 11],
        ] {
            body(v);
        }
        for n in [49999, 50000, 50001, 4294967295] {
            let mut b = vec![1];
            b.extend(unsigned(n));
            b.extend([127, 11]);
            body(&b);
        }
        for op in [2, 3, 4] {
            for ty in [64, 127] {
                for dead in [false, true] {
                    for depth in 0..=3 {
                        for branch in [12, 13, 15, 1] {
                            for label in 0..=2 {
                                let mut b = vec![0];
                                if op == 4 {
                                    b.extend([65, 1]);
                                }
                                b.extend([op, ty]);
                                if dead {
                                    b.push(0);
                                }
                                for i in 0..depth {
                                    b.extend([65, i]);
                                }
                                b.push(branch);
                                if branch == 12 || branch == 13 {
                                    b.push(label);
                                }
                                if op == 4 {
                                    b.push(5);
                                    if ty == 127 {
                                        b.extend([65, 42]);
                                    }
                                }
                                b.extend([11, 11]);
                                body(&b);
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn run() {
    aggregate_imports_exports();
    wide_and_memory();
    readers();
    profile();
}

fn wide_and_memory() {
    for signed in [false, true] {
        for width in 1..=10 {
            for last in 0..=255 {
                for leading in [
                    &[128; 9][..],
                    &[255; 9],
                    &[254, 129, 128, 227, 176, 189, 216, 170, 143],
                ] {
                    if width == 1 && leading[0] != 128 {
                        continue;
                    }
                    let mut bytes = leading[..width - 1].to_vec();
                    bytes.push(last);
                    let mut r = BinaryReader::new(&bytes, 0);
                    let result = if signed {
                        r.read_var_i64().map(|v| v as u64)
                    } else {
                        r.read_var_u64()
                    };
                    let (s, x, end) = match result {
                        Ok(v) => (2, v, r.original_position()),
                        Err(e) if e.message() == "unexpected end-of-file" => {
                            assert_eq!(e.offset(), bytes.len() as u64);
                            (0, 0, 0)
                        }
                        Err(e) => {
                            assert_eq!(e.offset(), 9);
                            assert!(e.message().starts_with("invalid var_"));
                            (1, 0, 0)
                        }
                    };
                    println!("w {} {} {s} {x} {end}", signed as u8, hex(&bytes));
                }
            }
        }
    }
    for flags in 0..=255 {
        let mut cases = vec![vec![flags, 2, 128, 1, 16, 42]];
        if flags < 16 {
            for n in [0, 1, 127, 128, 1usize << 32, usize::MAX] {
                for page in [0, 16, 63, 64] {
                    let mut m = vec![flags];
                    m.extend(unsigned(n));
                    if flags & 1 != 0 {
                        m.extend(unsigned(n));
                    }
                    if flags & 8 != 0 {
                        m.push(page);
                    }
                    cases.push(m);
                }
            }
            cases.push(vec![flags, 128]);
        }
        for xs in cases {
            let mut r = BinaryReader::new(&xs, 1);
            let out = match r.read::<wasmparser::MemoryType>() {
                Ok(m) => {
                    let flags = (m.maximum.is_some() as u8)
                        | ((m.shared as u8) << 1)
                        | ((m.memory64 as u8) << 2)
                        | ((m.page_size_log2.is_some() as u8) << 3);
                    let maximum = m
                        .maximum
                        .map(|x| x.to_string())
                        .unwrap_or_else(|| "-".to_owned());
                    let page = m
                        .page_size_log2
                        .map(|x| x.to_string())
                        .unwrap_or_else(|| "-".to_owned());
                    format!(
                        "{flags} {} {maximum} {page} {}",
                        m.initial,
                        r.original_position()
                    )
                }
                Err(_) => "-".to_owned(),
            };
            println!("b 1 fe{} {out}", hex(&xs));
        }
    }
}

// Let the pinned validator decide the aggregate type size of repeated
// signatures. Every type here is all i32 with no results. Different
// export names can denote the same function and count separately.
fn aggregate_imports_exports() {
    for (imports, exports) in [
        (998, 0),
        (999, 0),
        (0, 998),
        (0, 999),
        (997, 1),
        (998, 1),
        (1, 998),
    ] {
        // At 999 references and base 999, the first 998 cost 1001 each.
        // The last adds 1000, 1001 or 1002. Include the module's initial 1.
        for (base, last) in [(999, 998), (999, 999), (999, 1000), (1000, 1000)] {
            let mut m = HEADER.to_vec();
            let mut types = vec![2];
            for params in [base, last] {
                types.push(96);
                types.extend(unsigned(params));
                types.extend(vec![127; params]);
                types.push(0);
            }
            section(&mut m, 1, &types);
            if imports > 0 {
                let mut xs = unsigned(imports);
                for i in 0..imports {
                    let final_type = exports == 0 && i + 1 == imports;
                    xs.extend([0, 0, 0, final_type as u8]);
                }
                section(&mut m, 2, &xs);
            }
            if exports > 0 {
                section(&mut m, 3, &[2, 0, 1]);
                let mut xs = unsigned(exports);
                for i in 0..exports {
                    let name = format!("out{i}");
                    xs.extend(unsigned(name.len()));
                    xs.extend(name.as_bytes());
                    xs.push(0);
                    xs.extend(unsigned(imports + usize::from(i + 1 == exports)));
                }
                section(&mut m, 7, &xs);
                section(&mut m, 10, &[2, 2, 0, 11, 2, 0, 11]);
            }
            let expected = 1 + (imports + exports - 1) * (2 + base) + 2 + last;
            match Validator::new().validate_all(&m) {
                Ok(_) => assert!(expected < 1000000),
                Err(e) => {
                    assert!(expected >= 1000000);
                    assert!(e.message().contains("effective type size"));
                }
            }
            validate(&m);
        }
    }
}
