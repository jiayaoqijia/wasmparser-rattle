// Copyright 2026 The wasmparser-rattle Authors
// SPDX-License-Identifier: GPL-3.0-only
//! Core modules with memories, globals, data segments and mixed imports.
use super::*;
use wasmparser::{Data, DataKind, Global, MemArgTarget, OperatorsReader, ValType};
const HEADER: &[u8] = b"\0asm\x01\0\0\0";

fn operator(xs: &[u8]) {
    use Operator::*;
    let mut r = OperatorsReader::new(BinaryReader::new(xs, 1));
    let Ok(inst) = r.read() else {
        println!("z 1 ff{} -", hex(xs));
        return;
    };
    let (tag, imm, a, b, align) = match inst {
        I32Load { memarg }
        | I64Load { memarg }
        | F32Load { memarg }
        | F64Load { memarg }
        | I32Load8S { memarg }
        | I32Load8U { memarg }
        | I32Load16S { memarg }
        | I32Load16U { memarg }
        | I64Load8S { memarg }
        | I64Load8U { memarg }
        | I64Load16S { memarg }
        | I64Load16U { memarg }
        | I64Load32S { memarg }
        | I64Load32U { memarg }
        | I32Store { memarg }
        | I64Store { memarg }
        | F32Store { memarg }
        | F64Store { memarg }
        | I32Store8 { memarg }
        | I32Store16 { memarg }
        | I64Store8 { memarg }
        | I64Store16 { memarg }
        | I64Store32 { memarg } => {
            let (idx, tag) = match memarg.target {
                MemArgTarget::Memory(k) => (k, 0),
                MemArgTarget::Array(k) => (k, 32),
            };
            (
                xs[0] as u16,
                memarg.offset,
                tag + memarg.align as u32,
                idx,
                memarg.max_align.to_string(),
            )
        }
        MemorySize { mem } | MemoryGrow { mem } => (xs[0] as u16, 0, mem, 0, "-".into()),
        GlobalGet { global_index } | GlobalSet { global_index } => {
            (xs[0] as u16, global_index as u64, 0, 0, "-".into())
        }
        MemoryInit { data_index, mem } => (264, 0, data_index, mem, "-".into()),
        DataDrop { data_index } => (265, 0, data_index, 0, "-".into()),
        MemoryCopy { dst_mem, src_mem } => (266, 0, dst_mem, src_mem, "-".into()),
        MemoryFill { mem } => (267, 0, mem, 0, "-".into()),
        I32TruncSatF32S => (256, 0, 0, 0, "-".into()),
        I32TruncSatF32U => (257, 0, 0, 0, "-".into()),
        I32TruncSatF64S => (258, 0, 0, 0, "-".into()),
        I32TruncSatF64U => (259, 0, 0, 0, "-".into()),
        I64TruncSatF32S => (260, 0, 0, 0, "-".into()),
        I64TruncSatF32U => (261, 0, 0, 0, "-".into()),
        I64TruncSatF64S => (262, 0, 0, 0, "-".into()),
        I64TruncSatF64U => (263, 0, 0, 0, "-".into()),
        _ => panic!("unexpected instruction {inst:?}"),
    };
    println!(
        "z 1 ff{} {tag} {imm} {a} {b} {} {align}",
        hex(xs),
        r.original_position()
    );
}

fn operators() {
    for byte in 40..=62 {
        for flags in 0..=130 {
            let mut v = vec![byte];
            v.extend(unsigned(flags));
            v.extend([129, 0, 255, 1, 11]);
            operator(&v);
        }
        let mut v = vec![byte, 194, 0, 255, 255, 255, 255, 15];
        v.extend(unsigned(usize::MAX));
        for i in 0..=v.len() {
            operator(&v[..i]);
        }
    }
    for op in [35, 36, 63, 64] {
        let xs = [op, 255, 255, 255, 255, 15, 11];
        for i in 1..=xs.len() {
            operator(&xs[..i]);
        }
        operator(&[op, 128, 128, 128, 128, 16]);
    }
    for sub in 0..=11 {
        let xs = [252, 128 + sub, 0, 129, 1, 255, 255, 255, 255, 15, 11];
        for i in 1..=xs.len() {
            operator(&xs[..i]);
        }
    }
}

fn decide(xs: &[u8]) -> bool {
    let ok = Validator::new().validate_all(xs).is_ok();
    println!("x {} {}", ok as u8, hex(xs));
    ok
}

fn field(id: u8, payload: &[u8]) -> bool {
    let mut m = HEADER.to_vec();
    section(&mut m, id, payload);
    decide(&m)
}

fn lit(ty: u8) -> &'static [u8] {
    match ty {
        127 => &[65, 0],
        126 => &[66, 0],
        125 => &[67, 1, 2, 3, 4],
        124 => &[68, 1, 2, 3, 4, 5, 6, 7, 8],
        _ => panic!(),
    }
}

fn program(
    mem: &[u8],
    globals: &[u8],
    results: &[u8],
    expr: &[u8],
    count: Option<u8>,
    data: &[u8],
) -> bool {
    let mut m = HEADER.to_vec();
    let mut ty = vec![1, 96, 0];
    ty.extend(unsigned(results.len()));
    ty.extend(results);
    section(&mut m, 1, &ty);
    section(&mut m, 3, &[1, 0]);
    if !mem.is_empty() {
        section(&mut m, 5, mem);
    }
    if !globals.is_empty() {
        section(&mut m, 6, globals);
    }
    if let Some(n) = count {
        section(&mut m, 12, &[n]);
    }
    let mut code = vec![1];
    code.extend(unsigned(expr.len() + 2));
    code.push(0);
    code.extend(expr);
    code.push(11);
    section(&mut m, 10, &code);
    if !data.is_empty() {
        section(&mut m, 11, data);
    }
    decide(&m)
}

fn memories() {
    for flags in 0..16 {
        for n in [
            0,
            1,
            65535,
            65536,
            65537,
            1usize << 32,
            1 << 48,
            (1 << 48) + 1,
            usize::MAX,
        ] {
            for max in [0, 1, 65536, 65537, 1usize << 48, (1 << 48) + 1, usize::MAX] {
                if flags & 1 == 0 && max != 0 {
                    continue;
                }
                let mut mem = vec![1, flags];
                mem.extend(unsigned(n));
                if flags & 1 != 0 {
                    mem.extend(unsigned(max));
                }
                if flags & 8 != 0 {
                    mem.push(16);
                }
                field(5, &mem);
            }
        }
    }
    for n in [0, 1, 99, 100, 101] {
        let mut mem = unsigned(n);
        mem.extend([0, 0].repeat(n));
        field(5, &mem);
        mem.push(0);
        field(5, &mem);
    }
    for bad in [
        &[1, 3, 0][..],
        &[1, 8, 0, 64],
        &[1, 16, 0],
        &[1, 128, 0, 0],
        &[1, 64, 0],
        &[2, 1, 1, 0],
        &[1, 1, 128],
        &[128],
    ] {
        field(5, bad);
    }
}

const MEM: &[u8] = &[2, 0, 0, 4, 0];

fn memory_instructions() {
    for op in 40..=62 {
        let mut accepted = 0;
        for mem in 0..=1 {
            for addr in [127, 126] {
                for val in 124..=127 {
                    for align in 0..=4 {
                        for offset in [0, u32::MAX as usize, 1usize << 32, usize::MAX] {
                            let mut v = lit(addr).to_vec();
                            if op >= 54 {
                                v.extend(lit(val));
                            }
                            v.extend([op, 64 + align, mem]);
                            v.extend(unsigned(offset));
                            let ret = [val];
                            accepted +=
                                program(MEM, &[], if op >= 54 { &[] } else { &ret }, &v, None, &[])
                                    as usize;
                        }
                    }
                }
            }
        }
        assert!(accepted > 0, "opcode {op}");
        for mem in [&[][..], MEM] {
            program(mem, &[], &[], &[0, op, 0, 0, 26], None, &[]);
            program(mem, &[], &[], &[0, op, 64, 2, 0, 26], None, &[]);
        }
    }
    for k in 0..=2 {
        for ret in 124..=127 {
            program(MEM, &[], &[ret], &[63, k + 128, 0], None, &[]);
            for t in 124..=127 {
                let mut grow = lit(t).to_vec();
                grow.extend([64, k]);
                program(MEM, &[], &[ret], &grow, None, &[]);
            }
        }
    }
    for sub in 0..=7 {
        for t in 124..=127 {
            for ret in 124..=127 {
                let mut expr = lit(t).to_vec();
                expr.extend([252, sub]);
                program(&[], &[], &[ret], &expr, None, &[]);
            }
        }
    }
}

fn globals() {
    for ty in 124..=127 {
        for flags in 0..=4 {
            for arg in 124..=127 {
                let mut gs = vec![1, ty, flags];
                gs.extend(lit(arg));
                gs.push(11);
                if field(6, &gs) {
                    let mut r = BinaryReader::new(&gs[1..], 1);
                    let g = r.read::<Global>().unwrap();
                    let t = match g.ty.content_type {
                        ValType::I32 => 127,
                        ValType::I64 => 126,
                        ValType::F32 => 125,
                        ValType::F64 => 124,
                        _ => panic!(),
                    };
                    let range = g.init_expr.get_binary_reader().range();
                    println!(
                        "g 1 {} {t} {} {} {}",
                        hex(&gs),
                        g.ty.mutable as u8,
                        range.start,
                        range.end
                    );
                }
            }
        }
        for mutable in [0, 1] {
            let mut gs = vec![1, ty, mutable];
            gs.extend(lit(ty));
            gs.push(11);
            for t in 124..=127 {
                for k in 0..=1 {
                    let mut set = lit(t).to_vec();
                    set.extend([36, k]);
                    program(&[], &gs, &[], &set, None, &[]);
                    program(&[], &gs, &[t], &[35, k], None, &[]);
                    program(&[], &gs, &[], &[0, 36, k], None, &[]);
                    let mut nested = gs.clone();
                    nested[0] = 2;
                    nested.extend([t, 0, 35, k, 11]);
                    field(6, &nested);
                }
            }
        }
        for k in 0..=1 {
            let mut expr = vec![1, ty, 0, 35, k, 11];
            field(6, &expr);
            expr.pop();
            field(6, &expr);
        }
        for op in [105, 106, 107, 108, 109, 123, 124, 125, 126, 127, 146, 160] {
            for arg in 124..=127 {
                let mut gs = vec![1, ty, 0];
                gs.extend(lit(arg));
                gs.extend(lit(arg));
                gs.extend([op, 11]);
                field(6, &gs);
            }
        }
    }
    for xs in [
        &[1, 127, 0, 11][..],
        &[1, 127, 0, 65, 0],
        &[1, 127, 0, 65, 0, 65, 0, 11],
        &[1, 127, 0, 65, 0, 11, 0],
        &[2, 126, 1, 66, 0, 11],
        &[1, 127, 0, 0, 11],
    ] {
        field(6, xs);
    }
}

fn segments() {
    for flags in [&[0][..], &[128, 0], &[1], &[2, 0], &[2, 1], &[2, 2], &[3]] {
        for t in 124..=127 {
            for n in [0, 1, 128] {
                let mut d = vec![1];
                d.extend(flags);
                if flags[0] != 1 {
                    d.extend(lit(t));
                    d.push(11);
                }
                d.extend(unsigned(n));
                d.extend(vec![0xaa; n]);
                if program(MEM, &[], &[], &[], Some(1), &d) {
                    let mut r = BinaryReader::new(&d[1..], 1);
                    let data = r.read::<Data>().unwrap();
                    let (mem, expr) = match data.kind {
                        DataKind::Passive => ("-".to_owned(), 2),
                        DataKind::Active {
                            memory_index,
                            offset_expr,
                        } => (
                            memory_index.to_string(),
                            offset_expr.get_binary_reader().range().start,
                        ),
                    };
                    println!(
                        "d 1 {} {mem} {expr} {} {}",
                        hex(&d),
                        data.range.end - data.data.len() as u64,
                        data.range.end
                    );
                }
                program(MEM, &[], &[], &[], None, &d);
                program(MEM, &[], &[], &[], Some(0), &d);
                program(MEM, &[], &[], &[], Some(1), &d[..d.len() - 1]);
                program(&[], &[], &[], &[], Some(1), &d);
            }
        }
    }
    for t in [127, 126] {
        for mutable in [0, 1] {
            let mut gs = vec![1, t, mutable];
            gs.extend(lit(t));
            gs.push(11);
            for k in [0, 1] {
                program(MEM, &gs, &[], &[], Some(1), &[1, 2, k, 35, 0, 11, 0]);
            }
        }
    }
    for n in [0, 1, 2] {
        program(MEM, &[], &[], &[], Some(n), &[]);
    }
}

fn bulk() {
    let data = &[1, 1, 1, 42];
    for sub in [8, 9, 10, 11] {
        for a in 0..=2 {
            for b in 0..=2 {
                if (sub == 9 || sub == 11) && b > 0 {
                    continue;
                }
                for mask in 0..8 {
                    if sub == 9 && mask > 0 {
                        continue;
                    }
                    let mut expr = vec![];
                    if sub != 9 {
                        for j in 0..3 {
                            expr.extend(lit(if mask & (1 << j) == 0 { 127 } else { 126 }));
                        }
                    }
                    expr.extend([252, sub, a]);
                    if sub == 8 || sub == 10 {
                        expr.push(b);
                    }
                    program(MEM, &[], &[], &expr, Some(1), data);
                    program(MEM, &[], &[], &expr, None, data);
                    program(MEM, &[], &[], &expr, Some(0), &[0]);
                }
            }
        }
    }
}

fn mixed() {
    // Imported and defined functions, memories and globals occupy separate
    // index spaces. Each space has a pair with different types.
    let mut m = HEADER.to_vec();
    section(&mut m, 1, &[2, 96, 1, 127, 1, 126, 96, 0, 0]);
    section(&mut m, 2, &[3, 0, 0, 2, 0, 0, 0, 0, 3, 127, 0, 0, 0, 0, 0]);
    section(&mut m, 3, &[1, 1]);
    section(&mut m, 5, &[1, 4, 0]);
    section(&mut m, 6, &[1, 126, 1, 66, 0, 11]);
    for kind in [0, 2, 3] {
        for k in 0..=2 {
            for name in [b'a', b'b'] {
                let mut trial = m.clone();
                section(&mut trial, 7, &[2, 1, b'a', 0, 0, 1, name, kind, k]);
                section(&mut trial, 8, &[1]);
                section(&mut trial, 12, &[1]);
                let body = [
                    0, 35, 0, 16, 0, 36, 1, 35, 1, 40, 66, 1, 0, 26, 65, 0, 35, 0, 54, 2, 0, 65, 0,
                    65, 0, 65, 0, 252, 8, 0, 0, 11,
                ];
                let mut code = vec![1, body.len() as u8];
                code.extend(body);
                section(&mut trial, 10, &code);
                section(&mut trial, 11, &[1, 0, 35, 0, 11, 1, 42]);
                assert_eq!(decide(&trial), k < 2 && name == b'b');
                if k == 0 && name == b'b' {
                    for cut in 1..trial.len() {
                        decide(&trial[..cut]);
                    }
                    for index in 0..trial.len() {
                        let mut broken = trial.clone();
                        broken[index] ^= 128;
                        decide(&broken);
                    }
                }
            }
        }
    }
    for bad in [
        &[1, 0, 0, 2, 0][..],
        &[1, 0, 0, 2, 2, 0],
        &[1, 0, 0, 3, 127, 2],
        &[1, 0, 0, 3, 127],
        &[1, 0, 0, 3, 127, 0, 0],
        &[1, 1, 255, 0, 3, 127, 0],
    ] {
        field(2, bad);
    }
    for n in [99, 100] {
        let mut m = HEADER.to_vec();
        let mut imports = unsigned(n);
        imports.extend([0, 0, 2, 0, 0].repeat(n));
        section(&mut m, 2, &imports);
        section(&mut m, 5, &[1, 0, 0]);
        decide(&m);
    }
    // Baseline cost 998,999. The final function costs 999 or 1,000.
    // A memory or global import/export adds one additional unit.
    for n in [997, 998] {
        for kind in [2, 3] {
            let mut m = HEADER.to_vec();
            let mut types = vec![2];
            for len in [999, n] {
                types.push(96);
                types.extend(unsigned(len));
                types.extend(vec![126; len]);
                types.push(0);
            }
            section(&mut m, 1, &types);
            let mut entries = unsigned(1000);
            entries.extend([0, 0, 0, 0].repeat(998));
            entries.extend([0, 0, 0, 1, 0, 0, kind]);
            entries.extend(if kind == 2 { [0, 0] } else { [127, 0] });
            section(&mut m, 2, &entries);
            assert_eq!(decide(&m), n == 997);
            section(&mut m, 7, &[1, 0, kind, 0]);
            assert!(!decide(&m));
        }
    }
}

fn scalar_review() {
    for tag in [0, 127] {
        let mut m = HEADER.to_vec();
        section(&mut m, 1, &[1, 96, 0, 1, tag]);
        section(&mut m, 3, &[1, 0]);
        section(&mut m, 10, &[1, 4, 0, 65, 0, 11]);
        assert_eq!(decide(&m), tag == 127);
    }
    for xs in [&[28, 0][..], &[28, 2, 127, 126]] {
        let mut r = OperatorsReader::new(BinaryReader::new(xs, 1));
        let Operator::TypedSelectMulti { tys } = r.read().unwrap() else {
            panic!()
        };
        assert_eq!(tys.len(), xs[1] as usize);
        assert!(r.eof());
        println!("j 1 ff{}", hex(xs));
    }
    operator_profiles();
    for op in [80, 123, 69] {
        assert_eq!(
            program(&[], &[], &[126], &[0, 13, 0, op], None, &[]),
            op == 123
        );
        program(&[], &[], &[126], &[2, 126, 0, 13, 1, op, 11], None, &[]);
        program(&[], &[], &[126], &[0, 67, 0, 0, 0, 0, 13, 0, op], None, &[]);
    }
}

fn operator_profiles() {
    for (k, bytes, input, output) in [
        (63, &[63][..], 127, 126),
        (64, &[192, 0], 126, 125),
        (127, &[255, 0], 125, 124),
        (128, &[128, 1], 124, 127),
        (64, &[192, 128, 0], 126, 125),
    ] {
        for arg in [input, output] {
            let mut m = HEADER.to_vec();
            let mut tys = unsigned(129);
            for t in 0..129 {
                if t == k {
                    tys.extend([96, 1, input, 1, output]);
                } else if t == 0 {
                    tys.extend([96, 0, 1, output]);
                } else {
                    tys.extend([96, 0, 0]);
                }
            }
            section(&mut m, 1, &tys);
            section(&mut m, 3, &[1, 0]);
            let mut body = vec![0];
            body.extend(lit(arg));
            body.push(2);
            body.extend(bytes);
            body.push(26);
            body.extend(lit(output));
            body.extend([11, 11]);
            let mut code = vec![1, body.len() as u8];
            code.extend(body);
            section(&mut m, 10, &code);
            assert_eq!(decide(&m), arg == input);
        }
    }
}

// Keep the three index spaces deliberately different. All imports precede
// a single defined function. Exports can address either group.
fn uneven_spaces() {
    for (funcs, mem, gs) in [(0, 1, 2), (2, 2, 1), (3, 1, 5), (1, 4, 0)] {
        let mut prefix = HEADER.to_vec();
        section(&mut prefix, 1, &[2, 96, 1, 126, 1, 127, 96, 0, 0]);
        let mut imports = unsigned(funcs + mem + gs);
        for k in 0..funcs.max(mem).max(gs) {
            if k < gs {
                imports.extend([0, 0, 3, 126, 0]);
            }
            if k < funcs {
                imports.extend([0, 0, 0, 0]);
            }
            if k < mem {
                imports.extend([0, 0, 2, 0, 0]);
            }
        }
        section(&mut prefix, 2, &imports);
        section(&mut prefix, 3, &[1, 1]);
        for (kind, len) in [(0, funcs + 1), (2, mem), (3, gs)] {
            for k in 0..=len {
                let mut m = prefix.clone();
                section(&mut m, 7, &[1, 1, b'x', kind, k as u8]);
                section(&mut m, 8, &[funcs as u8]);
                section(&mut m, 10, &[1, 2, 0, 11]);
                assert_eq!(decide(&m), k < len);
            }
        }
        for k in 0..=funcs + 1 {
            let mut m = prefix.clone();
            section(&mut m, 8, &[k as u8]);
            section(&mut m, 10, &[1, 2, 0, 11]);
            assert_eq!(decide(&m), k == funcs);
        }
    }
}

// Use active and passive segments in both orders. The instruction checks
// the segment index, independently of whether initialization later traps.
fn second_segment() {
    for order in [false, true] {
        let mut data = vec![2];
        let active = &[2, 1, 66, 0, 11, 1, 42][..];
        let passive = &[1, 2, 42, 43][..];
        data.extend(if order { active } else { passive });
        data.extend(if order { passive } else { active });
        for n in [None, Some(1), Some(2), Some(3)] {
            for index in [0, 1, 2] {
                for mem in [0, 1] {
                    let mut v = lit(127 - mem).to_vec();
                    v.extend([65, 0, 65, 0, 252, 8, index, mem]);
                    assert_eq!(
                        program(MEM, &[], &[], &v, n, &data),
                        n == Some(2) && index < 2
                    );
                }
                assert_eq!(
                    program(MEM, &[], &[], &[252, 9, index], n, &data),
                    n == Some(2) && index < 2
                );
            }
        }
    }
}

pub fn run() {
    operators();
    memories();
    memory_instructions();
    globals();
    segments();
    bulk();
    mixed();
    scalar_review();
    uneven_spaces();
    second_segment();
}
