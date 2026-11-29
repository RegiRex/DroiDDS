//! FableOne: Lowering VFPv2, following 3dsrecomp's C generator and through it
//! zakuro-cpu's VFP: singles are computed as f32 and doubles as f64, rounding
//! once, and results are flushed to zero when fpscr asks.
//!
//! An instruction that fpscr turns into a short vector operation is handed
//! to the interpreter when it runs, which does the loop.

use cranelift_codegen::ir::condcodes::FloatCC;
use cranelift_codegen::ir::types::{F32, F64, I32};
use cranelift_codegen::ir::{InstBuilder, Value};

use crate::translate::{Slot, Tx, VAR_C, VAR_N, VAR_V, VAR_Z};

const FPSCR_LEN: i64 = 7 << 16;

fn sreg(vd: u32, extra: bool) -> u32 {
    ((vd << 1) | extra as u32) & 31
}

fn dreg(vd: u32, extra: bool) -> u32 {
    ((extra as u32) << 4) | vd
}

/// FableOne: Runs `body`, or when fpscr has the instruction working on a short vector,
/// which only a destination past the first bank can, the interpreter.
fn scalar(tx: &mut Tx, a: u32, op: u32, double: bool, destination: u32, body: impl FnOnce(&mut Tx)) -> bool {
    let bank = if double { 4 } else { 8 };
    if destination < bank {
        body(tx);
        return true;
    }
    let fpscr = tx.fpscr_value();
    let length = tx.b.ins().band_imm(fpscr, FPSCR_LEN);
    let (vector, single, done) = (tx.b.create_block(), tx.b.create_block(), tx.b.create_block());
    tx.b.ins().brif(length, vector, &[], single, &[]);
    tx.b.switch_to_block(vector);
    tx.b.set_cold_block(vector);
    let before = tx.dirty;
    tx.interpret_quietly(a, op);
    tx.b.ins().jump(done, &[]);
    let after = tx.dirty;
    tx.b.switch_to_block(single);
    tx.dirty = before;
    body(tx);
    tx.b.ins().jump(done, &[]);
    tx.dirty = tx.dirty.merge(after);
    tx.b.switch_to_block(done);
    true
}

/// FableOne: The cdp space of coprocessors 10 and 11, the arithmetic, the unary
/// operations, comparisons and conversions.
pub(crate) fn data_processing(tx: &mut Tx, a: u32, op: u32) -> bool {
    let coprocessor = (op >> 8) & 0xF;
    if coprocessor != 10 && coprocessor != 11 {
        return tx.interpret(a, op);
    }
    let double = coprocessor == 11;
    let (vd, vn, vm) = ((op >> 12) & 0xF, (op >> 16) & 0xF, op & 0xF);
    let (d_bit, n_bit, m_bit) = (op & (1 << 22) != 0, op & (1 << 7) != 0, op & (1 << 5) != 0);
    let (rd, rn, rm) = if double {
        (dreg(vd, d_bit), dreg(vn, n_bit), dreg(vm, m_bit))
    } else {
        (sreg(vd, d_bit), sreg(vn, n_bit), sreg(vm, m_bit))
    };
    let negate = op & (1 << 6) != 0;
    let operation = match ((op >> 20) & 0b1011, negate) {
        (0b0000, false) => 0,
        (0b0000, true) => 1,
        (0b0001, false) => 2,
        (0b0001, true) => 3,
        (0b0010, false) => 4,
        (0b0010, true) => 5,
        (0b0011, false) => 6,
        (0b0011, true) => 7,
        (0b1000, false) => 8,
        (0b1011, true) => return extension(tx, a, op, double, rd, rm),
        _ => return tx.interpret(a, op),
    };
    scalar(tx, a, op, double, rd, |tx| {
        let (x, y) = (tx.vfp_get(double, rn), tx.vfp_get(double, rm));
        // the multiply and the add each round, as the guest's do
        let value = match operation {
            0..=3 => {
                let accumulator = tx.vfp_get(double, rd);
                let product = tx.b.ins().fmul(x, y);
                let accumulator = if operation >= 2 { tx.b.ins().fneg(accumulator) } else { accumulator };
                if operation & 1 == 0 {
                    tx.b.ins().fadd(accumulator, product)
                } else {
                    tx.b.ins().fsub(accumulator, product)
                }
            }
            4 => tx.b.ins().fmul(x, y),
            5 => {
                let product = tx.b.ins().fmul(x, y);
                tx.b.ins().fneg(product)
            }
            6 => tx.b.ins().fadd(x, y),
            7 => tx.b.ins().fsub(x, y),
            _ => tx.b.ins().fdiv(x, y),
        };
        tx.vfp_set(double, rd, value);
    })
}

/// FableOne: fpscr with a comparison's result in its top bits, the nzcv encoding.
fn compare(tx: &mut Tx, x: Value, y: Value) {
    let unordered = tx.b.ins().fcmp(FloatCC::Unordered, x, y);
    let equal = tx.b.ins().fcmp(FloatCC::Equal, x, y);
    let less = tx.b.ins().fcmp(FloatCC::LessThan, x, y);
    let (greater, lower) = (tx.c32(0x2), tx.c32(0x8));
    let flags = tx.b.ins().select(less, lower, greater);
    let same = tx.c32(0x6);
    let flags = tx.b.ins().select(equal, same, flags);
    let neither = tx.c32(0x3);
    let flags = tx.b.ins().select(unordered, neither, flags);
    let flags = tx.b.ins().ishl_imm(flags, 28);
    let fpscr = tx.fpscr_value();
    let rest = tx.b.ins().band_imm(fpscr, 0x0FFF_FFFF);
    let fpscr = tx.b.ins().bor(rest, flags);
    tx.set_fpscr(fpscr);
}

fn extension(tx: &mut Tx, a: u32, op: u32, double: bool, rd: u32, rm: u32) -> bool {
    let top = op & (1 << 7) != 0;
    match ((op >> 16) & 0xF, top) {
        // vmov, vabs, vneg and vsqrt. Moves and signs change bits untouched,
        // a double's too, which can be two singles reading as a subnormal
        (0b0000 | 0b0001, _) => {
            let second = (op >> 16) & 1 != 0;
            scalar(tx, a, op, double, rd, |tx| {
                if second && top {
                    let value = tx.vfp_get(double, rm);
                    let root = tx.b.ins().sqrt(value);
                    tx.vfp_set(double, rd, root);
                    return;
                }
                // the word with the sign, which for a double is the high one
                let (source, destination) = if double { (2 * (rm & 15) + 1, 2 * (rd & 15) + 1) } else { (rm, rd) };
                let bits = tx.vfp_word(source);
                let bits = match (second, top) {
                    (false, false) => bits,
                    (false, true) => tx.b.ins().band_imm(bits, 0x7FFF_FFFF),
                    _ => tx.b.ins().bxor_imm(bits, 0x8000_0000u32 as i64),
                };
                if double {
                    let low = tx.vfp_word(source - 1);
                    tx.set_vfp_word(destination - 1, low);
                }
                tx.set_vfp_word(destination, bits);
            })
        }
        // vcmp against a register or zero
        (0b0100, _) => {
            let (x, y) = (tx.vfp_get(double, rd), tx.vfp_get(double, rm));
            compare(tx, x, y);
            true
        }
        (0b0101, _) => {
            let x = tx.vfp_get(double, rd);
            let zero = if double { tx.b.ins().f64const(0.0) } else { tx.b.ins().f32const(0.0) };
            compare(tx, x, zero);
            true
        }
        // vcvt between single and double
        (0b0111, true) => {
            let (vd, d_bit) = ((op >> 12) & 0xF, op & (1 << 22) != 0);
            let value = tx.vfp_get(double, rm);
            if double {
                let narrow = tx.b.ins().fdemote(F32, value);
                tx.vfp_set(false, sreg(vd, d_bit), narrow);
            } else {
                let wide = tx.b.ins().fpromote(F64, value);
                tx.vfp_set(true, dreg(vd, d_bit), wide);
            }
            true
        }
        // vcvt from an integer, bit 7 set for signed
        (0b1000, _) => {
            let source = tx.vfp_word(sreg(op & 0xF, op & (1 << 5) != 0));
            let wide =
                if top { tx.b.ins().fcvt_from_sint(F64, source) } else { tx.b.ins().fcvt_from_uint(F64, source) };
            let value = if double { wide } else { tx.b.ins().fdemote(F32, wide) };
            tx.vfp_set(double, rd, value);
            true
        }
        // vcvt to an integer rounding toward zero, the other rounding modes
        // are rare enough for the interpreter
        (0b1100 | 0b1101, true) => {
            let value = tx.vfp_get(double, rm);
            let wide = if double { value } else { tx.b.ins().fpromote(F64, value) };
            let integer = if (op >> 16) & 1 != 0 {
                tx.b.ins().fcvt_to_sint_sat(I32, wide)
            } else {
                tx.b.ins().fcvt_to_uint_sat(I32, wide)
            };
            tx.set_vfp_word(sreg((op >> 12) & 0xF, op & (1 << 22) != 0), integer);
            true
        }
        _ => tx.interpret(a, op),
    }
}

/// FableOne: The mrc and mcr space of coprocessors 10 and 11, moves between core and
/// VFP registers and to and from fpscr.
pub(crate) fn register_transfer(tx: &mut Tx, a: u32, op: u32) -> bool {
    let load = op & (1 << 20) != 0;
    let rt = (op >> 12) & 0xF;
    match (op >> 21) & 7 {
        // vmrs and vmsr on fpscr
        7 if (op >> 16) & 0xF == 1 => {
            if !load {
                let value = tx.reg(rt, a + 8);
                tx.set_fpscr(value);
            } else if rt == 15 {
                let fpscr = tx.fpscr_value();
                for (var, index) in [(VAR_N, 31), (VAR_Z, 30), (VAR_C, 29), (VAR_V, 28)] {
                    let flag = tx.b.ins().ushr_imm(fpscr, index);
                    let flag = tx.b.ins().band_imm(flag, 1);
                    tx.set_flag(var, flag);
                }
            } else {
                let fpscr = tx.fpscr_value();
                tx.set(rt, fpscr);
            }
            true
        }
        // vmov between a core register and a single
        0 if rt != 15 => {
            let sn = sreg((op >> 16) & 0xF, op & (1 << 7) != 0);
            if load {
                let value = tx.vfp_word(sn);
                tx.set(rt, value);
            } else {
                let value = tx.r(rt);
                tx.set_vfp_word(sn, value);
            }
            true
        }
        _ => tx.interpret(a, op),
    }
}

/// FableOne: The ldc and stc space of coprocessors 10 and 11, vldr, vstr, vldm and
/// vstm, and the moves between two core registers and a double.
pub(crate) fn load_store(tx: &mut Tx, a: u32, op: u32) -> bool {
    let coprocessor = (op >> 8) & 0xF;
    if coprocessor != 10 && coprocessor != 11 {
        return tx.interpret(a, op);
    }
    let double = coprocessor == 11;
    if (op >> 21) & 0x7F == 0b110_0010 {
        return move_pair(tx, a, op, double);
    }
    let load = op & (1 << 20) != 0;
    let pre = op & (1 << 24) != 0;
    let up = op & (1 << 23) != 0;
    let writeback = op & (1 << 21) != 0;
    let rn = (op >> 16) & 0xF;
    if writeback && rn == 15 {
        return tx.interpret(a, op);
    }
    let offset = ((op & 0xFF) * 4) as i64;
    let (vd, d_bit) = ((op >> 12) & 0xF, op & (1 << 22) != 0);
    let first = if double { dreg(vd, d_bit) } else { sreg(vd, d_bit) };
    let count = if pre && !writeback {
        1
    } else if double {
        (op & 0xFF) / 2
    } else {
        op & 0xFF
    };
    let base = tx.reg(rn, a + 8);
    let start = match (up, pre && !writeback) {
        (true, true) => tx.b.ins().iadd_imm(base, offset),
        (true, false) => base,
        (false, _) => tx.b.ins().iadd_imm(base, -offset),
    };
    // a double is two words, the singles at 2N and 2N + 1
    let words: Vec<u32> = (0..count.max(1))
        .flat_map(|i| if double { vec![(first + i) * 2, (first + i) * 2 + 1] } else { vec![first + i] })
        .map(|word| word & 31)
        .collect();
    if load {
        let slots: Vec<Slot> = words.into_iter().map(Slot::Vfp).collect();
        tx.load_words(start, &slots);
    } else {
        let values: Vec<Value> = words.into_iter().map(|word| tx.vfp_word(word)).collect();
        tx.store_words(start, &values);
    }
    if writeback {
        let moved = tx.b.ins().iadd_imm(base, if up { offset } else { -offset });
        tx.set(rn, moved);
    }
    true
}

/// FableOne: vmov between two core registers and a double or two singles.
fn move_pair(tx: &mut Tx, a: u32, op: u32, double: bool) -> bool {
    let load = op & (1 << 20) != 0;
    let rt = (op >> 12) & 0xF;
    let rt2 = (op >> 16) & 0xF;
    if rt == 15 || rt2 == 15 {
        return tx.interpret(a, op);
    }
    let (vm, m_bit) = (op & 0xF, op & (1 << 5) != 0);
    let (low, high) = if double {
        let dm = dreg(vm, m_bit);
        ((dm * 2) & 31, (dm * 2 + 1) & 31)
    } else {
        let sm = sreg(vm, m_bit);
        (sm, (sm + 1) & 31)
    };
    if load {
        let (x, y) = (tx.vfp_word(low), tx.vfp_word(high));
        tx.set(rt, x);
        tx.set(rt2, y);
    } else {
        let (x, y) = (tx.r(rt), tx.r(rt2));
        tx.set_vfp_word(low, x);
        tx.set_vfp_word(high, y);
    }
    true
}
