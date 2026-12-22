// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Generate comparison records from the pinned upstream crate.
use std::fmt::Write;
use wasmparser::{BinaryReader, Chunk, FunctionBody, Operator, Parser, Payload, Validator};

fn hex(xs: &[u8]) -> String {
    let mut s = String::new();
    for b in xs {
        write!(s, "{b:02x}").unwrap();
    }
    s
}

fn unsigned(mut x: usize) -> Vec<u8> {
    let mut v = Vec::new();
    while x >= 128 {
        v.push((x as u8) | 128);
        x >>= 7;
    }
    v.push(x as u8);
    v
}

fn section(xs: &mut Vec<u8>, id: u8, payload: &[u8]) {
    xs.push(id);
    xs.extend(unsigned(payload.len()));
    xs.extend(payload);
}

fn module(arity: usize, bodies: &[Vec<u8>]) -> Vec<u8> {
    let mut m = b"\0asm\x01\0\0\0".to_vec();
    let mut ty = vec![1, 96, arity as u8];
    ty.extend(vec![127; arity]);
    ty.extend([1, 127]);
    section(&mut m, 1, &ty);
    let mut funcs = unsigned(bodies.len());
    funcs.extend(vec![0; bodies.len()]);
    section(&mut m, 3, &funcs);
    let mut code = unsigned(bodies.len());
    for body in bodies {
        code.extend(unsigned(body.len()));
        code.extend(body);
    }
    section(&mut m, 10, &code);
    m
}

fn trace(data: &[u8], step: usize) {
    Validator::new().validate_all(data).unwrap();
    let mut p = Parser::new(0);
    let mut i = 0;
    let mut limit = 0;
    let mut s = String::new();
    loop {
        let (tag, id, begin, used, count, size) =
            match p.parse(&data[i..limit], limit == data.len()).unwrap() {
                Chunk::NeedMoreData(_) => (0, 0, 0, 0, 0, 0),
                Chunk::Parsed { consumed, payload } => match payload {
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
        if tag == 6 {
            break;
        }
        if tag == 0 {
            assert!(limit < data.len());
            limit = (limit + step).min(data.len());
        }
    }
    assert_eq!(i, data.len());
    println!("p {step} {}{s}", hex(data));
}

fn function(arity: usize, body: Vec<u8>) {
    let m = module(arity, std::slice::from_ref(&body));
    let ok = Validator::new().validate_all(&m).is_ok();
    println!("v {arity} {} {} {}", hex(&body), hex(&m), ok as u8);
    if !ok {
        return;
    }
    let b = FunctionBody::new(BinaryReader::new(&body, 0));
    let mut reader = b.get_operators_reader().unwrap();
    while !reader.eof() {
        let start = reader.original_position() as usize;
        let op = reader.read().unwrap();
        let imm = match op {
            Operator::I32Const { value } => value as u32,
            Operator::LocalGet { local_index }
            | Operator::LocalSet { local_index }
            | Operator::LocalTee { local_index } => local_index,
            _ => 0,
        };
        let end = reader.original_position();
        println!("o {start} {} {} {imm} {end}", hex(&body), body[start]);
    }
}

fn main() {
    for signed in [false, true] {
        for width in 1..=5 {
            for last in 0..=255u8 {
                for pad in [128, 171, 255] {
                    let mut xs = vec![pad; width - 1];
                    xs.push(last);
                    let mut r = BinaryReader::new(&xs, 0);
                    let value = if signed {
                        r.read_var_i32().map(|x| x as u32)
                    } else {
                        r.read_var_u32()
                    };
                    let (status, value, end) = match value {
                        Ok(n) => (2, n, r.original_position()),
                        Err(_) => (if width < 5 { 0 } else { 1 }, 0, 0),
                    };
                    println!("i {} {} {status} {value} {end}", signed as u8, hex(&xs));
                }
            }
        }
    }
    for arity in 0..=4 {
        let mut ops: Vec<Vec<u8>> = vec![
            vec![1],
            vec![26],
            vec![27],
            vec![65, 0],
            vec![65, 127],
            vec![65, 128, 1],
            vec![65, 255, 255, 255, 255, 7],
            vec![65, 128, 128, 128, 128, 120],
        ];
        for op in [32, 33, 34] {
            for id in [0, 1, 4] {
                ops.push(vec![op, id]);
            }
        }
        for op in (69..=79).chain(103..=120) {
            ops.push(vec![op]);
        }
        for op in &ops {
            for depth in 0..=4 {
                let mut xs = vec![0];
                for i in 0..depth {
                    xs.extend([65, i]);
                }
                xs.extend(op);
                xs.push(11);
                function(arity, xs);
            }
        }
        for xs in [
            vec![0],
            vec![0, 11],
            vec![0, 65],
            vec![0, 65, 0, 11, 1],
            vec![0, 65, 128, 128, 128, 128, 8, 11],
        ] {
            function(arity, xs);
        }
    }
    for count in [0, 1, 2, 17, 128] {
        let body = vec![0, 32, 0, 65, 1, 106, 11];
        let m = module(1, &vec![body; count]);
        for step in [1, 2, 3, 7, 16, 128, 4096] {
            trace(&m, step);
        }
    }
    let mut body = vec![0];
    body.extend(vec![1; 140]);
    body.extend([65, 1, 11]);
    let mut m = module(0, &[body]);
    section(&mut m, 0, &[1, b'x', 5]);
    for step in [1, 5, 8, 130, 4096] {
        trace(&m, step);
    }
}
