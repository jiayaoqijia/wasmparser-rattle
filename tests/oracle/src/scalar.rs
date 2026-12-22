// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Compare raw immediates and scalar module decisions against the pinned crate.
use super::*;
use wasmparser::{BlockType, OperatorsReader, ValType};

const HEADER: &[u8] = b"\0asm\x01\0\0\0";

fn number(ty: ValType) -> u64 {
    match ty {
        ValType::I32 => 127,
        ValType::I64 => 126,
        ValType::F32 => 125,
        ValType::F64 => 124,
        _ => panic!(),
    }
}

fn operator(xs: &[u8]) {
    let mut r = OperatorsReader::new(BinaryReader::new(xs, 1));
    let result = match r.read() {
        Err(_) => "-".to_owned(),
        Ok(op) => {
            let bits = match op {
                Operator::I32Const { value } => value as u32 as u64,
                Operator::I64Const { value } => value as u64,
                Operator::F32Const { value } => value.bits() as u64,
                Operator::F64Const { value } => value.bits(),
                Operator::TypedSelect { ty } => number(ty),
                Operator::Block { blockty }
                | Operator::Loop { blockty }
                | Operator::If { blockty } => match blockty {
                    BlockType::Empty => 64,
                    BlockType::Type(ty) => number(ty),
                    BlockType::FuncType(k) => 256 + u64::from(k),
                },
                _ => panic!(),
            };
            format!("{} {bits} {}", xs[0], r.original_position())
        }
    };
    println!("y 1 ff{} {result}", hex(xs));
}

fn cuts(xs: &[u8]) {
    for n in 0..=xs.len() {
        operator(&xs[..n]);
    }
}

fn immediates() {
    for ty in 124..=127 {
        for op in 2..=4 {
            cuts(&[op, ty, 11]);
        }
        cuts(&[28, 1, ty, 11]);
        cuts(&[28, 129, 128, 128, 128, 0, ty, 11]);
    }
    for op in [65, 66] {
        for seq in [
            &[0][..],
            &[127],
            &[126],
            &[64],
            &[255, 0],
            &[128, 127],
            &[128, 128, 0],
        ] {
            let mut bytes = vec![op];
            bytes.extend(seq);
            bytes.push(11);
            cuts(&bytes);
        }
    }
    for last in 0..=255 {
        let mut xs = vec![66];
        xs.extend([128; 9]);
        xs.push(last);
        operator(&xs);
    }
    for bits in [
        0u64,
        1,
        0x8000_0000_8000_0000,
        0x7ff8_1234_7fc0_4321,
        0xfff0_0001_ff80_0001,
        0xfff0_0000_7f80_0000,
        0x0123_4567_89ab_cdef,
        u64::MAX,
    ] {
        for op in [67, 68] {
            let mut v = vec![op];
            v.extend(&bits.to_le_bytes()[..if op == 67 { 4 } else { 8 }]);
            v.push(11);
            cuts(&v);
        }
    }
}

fn decide(module: &[u8]) -> bool {
    let ok = Validator::new().validate_all(module).is_ok();
    println!("s {} {}", ok as u8, hex(module));
    ok
}

fn body(params: &[u8], results: &[u8], bytes: &[u8]) -> bool {
    let mut m = HEADER.to_vec();
    let mut ty = vec![1, 96];
    ty.extend(unsigned(params.len()));
    ty.extend(params);
    ty.extend(unsigned(results.len()));
    ty.extend(results);
    section(&mut m, 1, &ty);
    section(&mut m, 3, &[1, 0]);
    let mut code = vec![1];
    code.extend(unsigned(bytes.len()));
    code.extend(bytes);
    section(&mut m, 10, &code);
    decide(&m)
}

fn constant(ty: u8) -> &'static [u8] {
    match ty {
        127 => &[65, 127],
        126 => &[66, 127],
        125 => &[67, 0, 0, 0, 128],
        124 => &[68, 0, 0, 0, 0, 0, 0, 0, 128],
        _ => panic!(),
    }
}

// Ask the reference which input and output types work. Each operator has
// precisely one successful tuple over all scalar unary and binary signatures.
fn arithmetic() {
    for op in 69..=196 {
        let mut accepted = 0;
        for a in 124..=127 {
            for b in 123..=127 {
                let mut bytes = vec![0];
                bytes.extend(constant(a));
                if b != 123 {
                    bytes.extend(constant(b));
                }
                bytes.extend([op, 11]);
                for ret in 124..=127 {
                    accepted += body(&[], &[ret], &bytes) as usize;
                }
            }
        }
        assert_eq!(accepted, 1, "opcode {op}");
    }
}

fn selects() {
    for a in 124..=127 {
        for b in 124..=127 {
            for cond in 124..=127 {
                for ty in 123..=127 {
                    let mut v = vec![0];
                    v.extend(constant(a));
                    v.extend(constant(b));
                    v.extend(constant(cond));
                    if ty == 123 {
                        v.push(27);
                    } else {
                        v.extend([28, 129, 0, ty]);
                    }
                    v.push(11);
                    for r in 124..=127 {
                        body(&[], &[r], &v);
                    }
                }
            }
        }
    }
    for b in [
        &[0, 0, 28, 0, 11][..],
        &[0, 0, 28, 2, 127, 127, 11],
        &[0, 0, 28, 1, 126, 11],
        &[0, 0, 27, 11],
        &[0, 0, 66, 1, 65, 0, 27, 11],
        &[0, 0, 27, 65, 1, 27, 11],
        &[0, 0, 27, 66, 1, 65, 0, 27, 11],
    ] {
        for r in 124..=127 {
            body(&[], &[r], b);
        }
    }
}

fn control() {
    for result in 124..=127 {
        for ty in 124..=127 {
            for actual in 124..=127 {
                let val = constant(actual);
                for op in [2, 3] {
                    for jump in [
                        &[][..],
                        &[12, 0],
                        &[12, 1],
                        &[65, 0, 13, 0],
                        &[65, 0, 13, 1],
                    ] {
                        let mut v = vec![0, op, ty];
                        v.extend(val);
                        v.extend(jump);
                        v.extend([11, 11]);
                        body(&[], &[result], &v);
                    }
                }
                for otherwise in [None, Some(ty), Some(actual)] {
                    let mut v = vec![0, 65, 1, 4, ty];
                    v.extend(val);
                    if let Some(other) = otherwise {
                        v.push(5);
                        v.extend(constant(other));
                    }
                    v.extend([11, 11]);
                    body(&[], &[result], &v);
                }
                for tail in [
                    &[33, 1, 32, 1][..],
                    &[34, 1],
                    &[33, 0, 32, 0],
                    &[15],
                    &[0, 34, 1],
                ] {
                    let mut v = vec![2, 0, 125, 1, ty];
                    v.extend(val);
                    v.extend(tail);
                    v.push(11);
                    body(&[127], &[result], &v);
                }
            }
        }
    }
    for result in [
        &[][..],
        &[127],
        &[126],
        &[127, 127],
        &[127, 126],
        &[126, 127],
    ] {
        for xs in [
            &[0, 0, 2, 64, 26, 11, 11][..],
            &[0, 0, 2, 64, 0, 26, 11, 11],
            &[0, 3, 127, 65, 0, 13, 0, 65, 3, 11, 11],
            &[0, 2, 127, 65, 0, 13, 0, 65, 3, 11, 11],
            &[0, 65, 1, 65, 2, 65, 0, 13, 0, 11],
            &[0, 65, 1, 66, 2, 65, 0, 13, 0, 11],
            &[0, 0, 16, 1, 11],
            &[0, 0, 12, 1, 11],
            &[0, 0, 32, 0, 11],
            &[0, 0, 13, 0, 11],
            &[0, 2, 64, 0, 13, 1, 11, 11],
            &[0, 65, 1, 2, 64, 26, 11, 11],
            &[0, 0, 65, 0, 66, 0, 11],
        ] {
            body(&[], result, xs);
        }
    }
    for n in [0, 1, 49_998, 49_999, 50_000, 50_001] {
        for params in [&[][..], &[126], &[127, 126]] {
            let mut xs = vec![1];
            xs.extend(unsigned(n));
            xs.extend([126, 11]);
            body(params, &[], &xs);
        }
    }
}

fn calls() {
    for arg1 in 124..=127 {
        for arg2 in 124..=127 {
            for ret1 in 124..=127 {
                for ret2 in 124..=127 {
                    for imported in [false, true] {
                        let mut m = HEADER.to_vec();
                        section(
                            &mut m,
                            1,
                            &[2, 96, 2, 127, 126, 2, 125, 124, 96, 0, 2, ret1, ret2],
                        );
                        if imported {
                            section(&mut m, 2, &[1, 0, 0, 0, 0]);
                            section(&mut m, 3, &[1, 1]);
                        } else {
                            section(&mut m, 3, &[2, 0, 1]);
                        }
                        section(&mut m, 7, &[1, 1, b'x', 0, 1]);
                        let mut code = if imported {
                            vec![1]
                        } else {
                            vec![2, 3, 0, 0, 11]
                        };
                        let mut caller = vec![0];
                        caller.extend(constant(arg1));
                        caller.extend(constant(arg2));
                        caller.extend([16, 0, 11]);
                        code.extend(unsigned(caller.len()));
                        code.extend(caller);
                        section(&mut m, 10, &code);
                        decide(&m);
                    }
                }
            }
        }
    }
}

fn indexed_body(params: &[u8], results: &[u8], returned: &[u8], v: &[u8]) {
    let mut m = HEADER.to_vec();
    let mut types = vec![2];
    for (args, rets) in [(params, results), (&[][..], returned)] {
        types.push(96);
        types.extend(unsigned(args.len()));
        types.extend(args);
        types.extend(unsigned(rets.len()));
        types.extend(rets);
    }
    section(&mut m, 1, &types);
    section(&mut m, 3, &[1, 1]);
    let mut code = vec![1];
    code.extend(unsigned(v.len()));
    code.extend(v);
    section(&mut m, 10, &code);
    decide(&m);
}

// Index zero supplies the block's signature. Index one is the function's.
// Include absent and explicit else bodies, branches out and loop backedges.
fn indexed() {
    for op in [2, 3, 4] {
        for index in [
            &[0][..],
            &[1],
            &[63],
            &[192, 0],
            &[255, 0],
            &[128, 128, 0],
            &[255, 127],
            &[192, 127],
            &[255, 255, 255, 255, 15],
            &[128, 128, 128, 128, 0],
        ] {
            let mut bytes = vec![op];
            bytes.extend(index);
            bytes.push(11);
            cuts(&bytes);
        }
    }
    for last in 0..=255 {
        operator(&[2, 128, 128, 128, 128, last]);
    }
    let variants = [
        &[][..],
        &[127],
        &[126],
        &[127, 126],
        &[126, 127],
        &[125, 124],
    ];
    for params in variants {
        for results in variants {
            for op in [2, 3, 4] {
                for inner in [
                    &[][..],
                    &[26],
                    &[26, 26, 66, 0, 65, 0],
                    &[0],
                    &[12, 0],
                    &[65, 0, 13, 0],
                    &[65, 0, 13, 1],
                    &[0, 13, 0],
                    &[5],
                    &[0, 5],
                    &[5, 0],
                    &[0, 5, 0],
                ] {
                    let mut v = vec![0];
                    for &t in params {
                        v.extend(constant(t));
                    }
                    if op == 4 {
                        v.extend([65, 0]);
                    }
                    v.extend([op, 128, 0]);
                    v.extend(inner);
                    v.extend([11, 11]);
                    indexed_body(params, results, results, &v);
                }
            }
            // Give the right number of operands in the wrong order.
            for input in variants {
                let mut v = vec![0];
                for &t in input {
                    v.extend(constant(t));
                }
                v.extend([2, 0, 0, 11, 11]);
                indexed_body(params, results, results, &v);
            }
        }
    }
    for tag in [
        &[0][..],
        &[1],
        &[2],
        &[128, 0],
        &[192, 0],
        &[255, 127],
        &[128, 128, 128, 128, 0],
    ] {
        let mut v = vec![0, 2];
        v.extend(tag);
        v.extend([11, 11]);
        indexed_body(&[], &[], &[], &v);
    }
}

pub fn run() {
    immediates();
    arithmetic();
    selects();
    control();
    calls();
    indexed();
}
