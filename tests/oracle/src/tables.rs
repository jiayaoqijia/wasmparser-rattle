// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Tables, active and passive element vectors, indirect calls and branch tables.
use super::*;
use wasmparser::{Element, ElementItems, ElementKind, OperatorsReader, RefType, TableType};
const HEADER: &[u8] = b"\0asm\x01\0\0\0";
const TABLES: &[u8] = &[4, 112, 0, 2, 112, 4, 3, 111, 1, 2, 4, 111, 5, 3, 4];
const ELEMS: &[u8] = &[2, 1, 0, 1, 0, 5, 111, 1, 208, 111, 11];

fn decide(xs: &[u8]) -> bool {
    let ok = Validator::new().validate_all(xs).is_ok();
    println!("h {} {}", ok as u8, hex(xs));
    ok
}

fn lit(ty: u8) -> &'static [u8] {
    match ty {
        127 => &[65, 0],
        126 => &[66, 0],
        125 => &[67, 0, 0, 0, 0],
        112 => &[208, 112],
        111 => &[208, 111],
        0 => &[],
        _ => panic!(),
    }
}

fn expr(tables: &[u8], elems: &[u8], results: &[u8], code: &[u8]) -> bool {
    let mut m = HEADER.to_vec();
    let mut types = vec![4, 96, 0, results.len() as u8];
    types.extend(results);
    types.extend([96, 0, 0, 96, 1, 126, 1, 127, 96, 2, 127, 126, 2, 126, 127]);
    section(&mut m, 1, &types);
    section(&mut m, 3, &[1, 0]);
    if !tables.is_empty() {
        section(&mut m, 4, tables);
    }
    if !elems.is_empty() {
        section(&mut m, 9, elems);
    }
    let mut payload = vec![1];
    payload.extend(unsigned(code.len() + 2));
    payload.push(0);
    payload.extend(code);
    payload.push(11);
    section(&mut m, 10, &payload);
    decide(&m)
}

fn table_types() {
    for ty in [112, 111, 127] {
        for f in 0..=8 {
            for min in [0, 1, u32::MAX as usize, 1 << 32, usize::MAX] {
                for max in [0, 1, u32::MAX as usize, 1 << 32, usize::MAX] {
                    if f % 2 == 0 && max != 0 {
                        continue;
                    }
                    let mut p = vec![1, ty, f];
                    p.extend(unsigned(min));
                    if f % 2 == 1 {
                        p.extend(unsigned(max));
                    }
                    let mut module = HEADER.to_vec();
                    section(&mut module, 4, &p);
                    if decide(&module) {
                        let mut reader = BinaryReader::new(&p[1..], 1);
                        let t = reader.read::<TableType>().unwrap();
                        let addr = if t.table64 { 126 } else { 127 };
                        let kind = ref_byte(t.element_type);
                        let high = t.maximum.map(|k| k.to_string()).unwrap_or("-".into());
                        println!(
                            "a 1 {} {addr} {kind} {} {high} {}",
                            hex(&p),
                            t.initial,
                            reader.original_position()
                        );
                    }
                }
            }
        }
    }
    let mut long = vec![1, 112, 1];
    long.extend([128; 9]);
    long.push(0);
    long.extend([129, 0]);
    for i in 0..=long.len() {
        let mut m = HEADER.to_vec();
        section(&mut m, 4, &long[..i]);
        decide(&m);
    }
}

fn ref_byte(t: RefType) -> u8 {
    if t == RefType::FUNCREF {
        112
    } else {
        assert_eq!(t, RefType::EXTERNREF);
        111
    }
}

fn element_record(v: &[u8]) {
    let mut r = BinaryReader::new(&v[1..], 1);
    let e = r.read::<Element>().unwrap();
    let index = match e.kind {
        ElementKind::Active { table_index, .. } => table_index.unwrap_or(0).to_string(),
        _ => "-".into(),
    };
    let (ty, count, start) = match e.items {
        ElementItems::Functions(x) => (112, x.count(), x.original_position()),
        ElementItems::Expressions(t, x) => (ref_byte(t), x.count(), x.original_position()),
    };
    let flags = BinaryReader::new(&v[1..], 1).read_var_u32().unwrap();
    println!(
        "l 1 {} {flags} {index} {ty} {count} {start} {}",
        hex(v),
        r.original_position()
    );
}

fn elements() {
    for flags in 0..=7u8 {
        for table in 0..=4 {
            if flags % 4 != 2 && table != 0 {
                continue;
            }
            for addr in [127, 126, 125] {
                if flags % 2 == 1 && addr != 127 {
                    continue;
                }
                for decl in [112, 111, 127] {
                    if flags % 4 == 0 && decl != 112 {
                        continue;
                    }
                    for item in 0..=6 {
                        let mut v = vec![1, flags];
                        if flags % 4 == 2 {
                            v.push(table);
                        }
                        if flags % 2 == 0 {
                            v.extend(lit(addr));
                            v.push(11);
                        }
                        if flags % 4 != 0 {
                            v.push(if flags < 4 && decl == 112 { 0 } else { decl });
                        }
                        if item == 0 {
                            v.push(0);
                        } else if flags < 4 {
                            v.extend([2, 0, item - 1]);
                        } else {
                            v.push(1);
                            v.extend(match item {
                                1 => &[208, 112, 11][..],
                                2 => &[208, 111, 11],
                                3 => &[210, 0, 11],
                                4 => &[210, 1, 11],
                                5 => &[65, 0, 11],
                                _ => &[208, 112],
                            });
                        }
                        if expr(TABLES, &v, &[], &[]) {
                            element_record(&v);
                        }
                    }
                }
            }
        }
    }
    for x in [
        &[1, 128, 0, 65, 0, 11, 1, 0][..],
        &[1, 8],
        &[1, 1, 0, 128, 173, 226, 4],
        &[1, 3, 0, 0],
        &[1, 4, 65, 0, 11, 1, 210, 0, 11],
    ] {
        if expr(TABLES, x, &[], &[]) {
            element_record(x);
        }
        expr(&[], x, &[], &[]);
    }
    for i in 0..=ELEMS.len() {
        expr(TABLES, &ELEMS[..i], &[], &[]);
    }
}

fn calls() {
    for table in 0..=4 {
        for ty in 0..=4 {
            for args in [&[][..], &[126], &[127], &[127, 126], &[126, 127]] {
                for index in [0, 127, 126, 125] {
                    let mut stack = vec![];
                    for &a in args {
                        stack.extend(lit(a));
                    }
                    stack.extend(lit(index));
                    stack.extend([17, ty, table]);
                    for results in [&[][..], &[127], &[126], &[126, 127], &[127, 126]] {
                        expr(TABLES, &[], results, &stack);
                    }
                }
            }
            expr(TABLES, &[], &[], &[0, 17, ty, table]);
        }
    }
    assert!(expr(TABLES, &[], &[], &[65, 0, 17, 129, 0, 128, 0]));
    assert!(!expr(&[], &[], &[], &[65, 0, 17, 1, 0]));
}

fn table_ops() {
    for a in 0..=4 {
        for addr in [127, 126] {
            for val in [111, 112, 127] {
                for count in [127, 126] {
                    for sub in [17, 15] {
                        let mut x = vec![];
                        if sub == 17 {
                            x.extend(lit(addr));
                        }
                        x.extend(lit(val));
                        x.extend(lit(count));
                        x.extend([252, sub, a]);
                        if sub == 15 {
                            x.push(26);
                        }
                        expr(TABLES, ELEMS, &[], &x);
                    }
                    let mut x = lit(addr).to_vec();
                    x.extend(lit(val));
                    x.extend([38, a]);
                    expr(TABLES, ELEMS, &[], &x);
                    let mut x = lit(addr).to_vec();
                    x.extend([37, a, 209]);
                    expr(TABLES, ELEMS, &[127], &x);
                }
            }
            expr(TABLES, ELEMS, &[addr], &[252, 16, a]);
            for b in 0..=4 {
                for src in [127, 126] {
                    for count in [127, 126] {
                        let mut x = lit(addr).to_vec();
                        x.extend(lit(src));
                        x.extend(lit(count));
                        for sub in [12, 14] {
                            let mut line = x.clone();
                            line.extend([252, sub, a, b]);
                            expr(TABLES, ELEMS, &[], &line);
                        }
                    }
                }
            }
        }
        expr(TABLES, ELEMS, &[], &[252, 13, a]);
        for sub in 12..=17 {
            let mut x = vec![0, 252, sub, a];
            if sub == 12 || sub == 14 {
                x.push(0);
            }
            x.push(0);
            expr(TABLES, ELEMS, &[], &x);
        }
    }
    for a in [111, 112, 127, 126] {
        for b in [111, 112, 127, 126] {
            let mut x = lit(a).to_vec();
            x.extend(lit(b));
            x.extend([65, 1, 27, 26]);
            expr(TABLES, &[], &[], &x);
            let mut x = lit(a).to_vec();
            x.extend([209, 26]);
            expr(TABLES, &[], &[], &x);
            let mut x = vec![0];
            x.extend(lit(b));
            x.extend([65, 0, 27, 26]);
            expr(TABLES, &[], &[], &x);
        }
    }
    for x in [
        &[0, 209, 26][..],
        &[0, 37, 0, 26],
        &[0, 38, 1],
        &[0, 38, 9],
        &[65, 1, 37, 0, 37, 1],
        &[65, 0, 37, 0, 209],
    ] {
        expr(TABLES, &[], &[], x);
    }
}

fn branches() {
    for outer in [64, 127, 126, 125] {
        for inner in [64, 127, 126, 125] {
            for dead in [false, true] {
                for arg in [0, 127, 126, 125] {
                    for targets in [
                        &[0, 0][..],
                        &[0, 1],
                        &[1, 0, 1],
                        &[1, 1, 0],
                        &[2, 1, 2, 0],
                        &[1, 3, 0],
                        &[1, 0, 3],
                    ] {
                        let mut x = vec![2, outer, 2, inner];
                        if dead {
                            x.push(0);
                        }
                        x.extend(lit(arg));
                        x.extend([65, 1, 14]);
                        x.extend(targets);
                        x.extend([11, 0, 11, 0]);
                        expr(&[], &[], &[], &x);
                    }
                }
            }
        }
    }
    for prefix in [&[][..], &[0], &[65, 0], &[66, 0], &[0, 65, 0], &[0, 66, 0]] {
        for immediate in [
            &[0, 0][..],
            &[1, 0, 0],
            &[129, 0, 128, 0, 0],
            &[2, 0, 0],
            &[1, 0, 1],
            &[128, 128, 128, 128, 16],
        ] {
            let mut body = prefix.to_vec();
            body.push(14);
            body.extend(immediate);
            expr(&[], &[], &[], &body);
        }
    }
    for operand in [127, 126] {
        for label in [0, 1] {
            // The indexed loop takes an i64 and returns i32. Its label expects i64.
            let mut v = vec![66, 0, 3, 2, 26];
            v.extend(lit(operand));
            v.extend([65, 0, 14, 1, label, label, 11, 26]);
            expr(&[], &[], &[], &v);
        }
    }
}

fn mixed() {
    for imported in 0..=3 {
        let mut prefix = HEADER.to_vec();
        section(&mut prefix, 1, &[2, 96, 1, 126, 1, 127, 96, 0, 0]);
        let mut imports = vec![3 + imported, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 0, 3, 127, 0];
        for k in 0..imported {
            imports.extend([0, 0, 1, 112, 4 * (k % 2), 1]);
        }
        section(&mut prefix, 2, &imports);
        section(&mut prefix, 3, &[1, 1]);
        section(&mut prefix, 4, &[1, 112, 0, 1]);
        for id in [0, 1, 2, 3] {
            for k in 0..=5 {
                let mut m = prefix.clone();
                section(&mut m, 7, &[1, 1, b'x', id, k]);
                section(&mut m, 8, &[1]);
                section(&mut m, 9, &[1, 0, 35, 0, 11, 2, 0, 1]);
                section(&mut m, 10, &[1, 7, 0, 65, 0, 17, 1, 0, 11]);
                decide(&m);
            }
        }
        for (kind, name) in [(0, b'x'), (1, b'x'), (2, b'y'), (3, b'x')] {
            let mut m = prefix.clone();
            section(&mut m, 7, &[2, 1, b'x', 1, 0, 1, name, kind, 0]);
            section(&mut m, 10, &[1, 2, 0, 11]);
            assert_eq!(decide(&m), name == b'y');
        }
        for k in 0..=4 {
            for addr in [65, 66] {
                let mut m = prefix.clone();
                section(&mut m, 10, &[1, 10, 0, 66, 0, addr, 1, 17, 0, k, 26, 11]);
                decide(&m);
            }
        }
    }
}

fn raw(xs: &[u8]) {
    use Operator::*;
    let mut reader = OperatorsReader::new(BinaryReader::new(xs, 1));
    let Ok(op) = reader.read() else {
        println!("u 1 ff{} -", hex(xs));
        return;
    };
    let mut labels = vec![];
    let mut imm = 0u8;
    let (tag, a, b) = match op {
        CallIndirect {
            type_index,
            table_index,
        } => (17, type_index, table_index),
        TableGet { table } => (37, table, 0),
        TableSet { table } => (38, table, 0),
        TableInit { elem_index, table } => (268, elem_index, table),
        ElemDrop { elem_index } => (269, elem_index, 0),
        TableCopy {
            dst_table,
            src_table,
        } => (270, dst_table, src_table),
        TableGrow { table } => (271, table, 0),
        TableSize { table } => (272, table, 0),
        TableFill { table } => (273, table, 0),
        BrTable { targets } => {
            labels = targets.targets().map(|x| x.unwrap()).collect();
            (14, targets.default(), 0)
        }
        RefNull { hty } => {
            imm = if hty == wasmparser::HeapType::FUNC {
                112
            } else {
                assert_eq!(hty, wasmparser::HeapType::EXTERN);
                111
            };
            (208, 0, 0)
        }
        RefIsNull => (209, 0, 0),
        _ => panic!("unexpected {op:?}"),
    };
    print!(
        "u 1 ff{} {tag} {imm} {a} {b} {}",
        hex(xs),
        reader.original_position()
    );
    for k in labels {
        print!(" {k}");
    }
    println!();
}

// A partial operand suffix survives the selector on an unreachable path.
// Labels can disagree on the missing lower operand while sharing arity.
fn partial_branches() {
    for outer in [127, 126, 125, 124] {
        for suffix in [127, 126, 125, 124] {
            for literal in [65, 66] {
                for order in [[0, 1], [1, 0]] {
                    let body = [
                        65, 0, 66, 0, 2, 3, 0, literal, 0, 65, 1, 14, 1, order[0], order[1], 11, 0,
                    ];
                    assert_eq!(
                        expr(&[], &[], &[outer, suffix], &body),
                        suffix == 127 && literal == 65
                    );
                }
            }
        }
    }
}

// Segment lifetime at execution is independent of its type at validation.
fn segment_modes() {
    for f in 0..=7 {
        let mut segment = vec![1, f];
        if f % 4 == 2 {
            segment.push(0);
        }
        if f % 2 == 0 {
            segment.extend([65, 0, 11]);
        }
        if f % 4 != 0 {
            segment.push(if f < 4 { 0 } else { 112 });
        }
        if f < 4 {
            segment.extend([1, 0]);
        } else {
            segment.extend([1, 210, 0, 11]);
        }
        for dst in 0..=4 {
            for opcode in [65, 66] {
                let code = [opcode, 0, 65, 0, 65, 1, 252, 12, 0, dst];
                assert_eq!(
                    expr(TABLES, &segment, &[], &code),
                    (dst == 0 && opcode == 65) || (dst == 1 && opcode == 66)
                );
            }
        }
        assert!(expr(TABLES, &segment, &[], &[252, 13, 0]));
        assert!(!expr(TABLES, &segment, &[], &[252, 13, 1]));
    }
}

pub fn run() {
    partial_branches();
    segment_modes();
    table_types();
    elements();
    calls();
    table_ops();
    branches();
    mixed();
    for mut op in [vec![17], vec![37], vec![38]]
        .into_iter()
        .chain((12..=17).map(|i| vec![252, 128 + i, 0]))
    {
        op.extend([129, 1, 255, 255, 255, 255, 15, 11]);
        for i in 1..=op.len() {
            raw(&op[..i]);
        }
    }
    for v in [
        &[14, 0, 128, 0, 11][..],
        &[14, 3, 0, 129, 1, 255, 255, 255, 255, 15, 1, 11],
        &[14, 255, 255, 255, 255, 15],
        &[14, 1, 0, 128, 128, 128, 128, 16],
        &[208, 111],
        &[208, 112],
        &[209],
    ] {
        for i in 1..=v.len() {
            raw(&v[..i]);
        }
    }
}
