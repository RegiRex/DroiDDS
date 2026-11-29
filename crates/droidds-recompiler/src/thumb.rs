//! FableOne: Lowering Thumb instructions, following 3dsrecomp's C generator the same
//! way the ARM side does. r15 reads as the address plus 4.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I16, I32, I8};
use cranelift_codegen::ir::{InstBuilder, Value};

use crate::arm::{shift_by_register, swap_halves, swap_signed_half};
use crate::translate::{Slot, Tx, VAR_C, VAR_N, VAR_V, VAR_Z};

fn sign_extend(value: u32, bits: u32) -> u32 {
    (((value << (32 - bits)) as i32) >> (32 - bits)) as u32
}

/// FableOne: Writes the instruction at address, second being the halfword after it,
/// returning whether execution can carry on to the next one.
pub(crate) fn lower(tx: &mut Tx, a: u32, op: u32, second: u32) -> bool {
    match op >> 13 {
        0b000 if (op >> 11) & 3 == 0b11 => add_subtract(tx, op),
        0b000 => shift_immediate(tx, op),
        0b001 => immediate(tx, op),
        0b010 if op & (1 << 12) != 0 => register_offset(tx, op),
        0b010 if op & (1 << 11) != 0 => {
            let literal = tx.c32(((a + 4) & !3) + (op & 0xFF) * 4);
            let value = tx.read32(literal);
            tx.set((op >> 8) & 7, value);
            true
        }
        0b010 if op & (1 << 10) != 0 => high_register(tx, a, op),
        0b010 => alu(tx, op),
        0b011 => immediate_offset(tx, op),
        0b100 if op & (1 << 12) != 0 => {
            let rd = (op >> 8) & 7;
            let sp = tx.r(13);
            let address = tx.b.ins().iadd_imm(sp, ((op & 0xFF) * 4) as i64);
            if op & (1 << 11) != 0 {
                let value = tx.read32(address);
                tx.set(rd, value);
            } else {
                let value = tx.r(rd);
                tx.write32(address, value);
            }
            true
        }
        0b100 => {
            let (rd, rb) = (op & 7, (op >> 3) & 7);
            let base = tx.r(rb);
            let address = tx.b.ins().iadd_imm(base, (((op >> 6) & 0x1F) * 2) as i64);
            if op & (1 << 11) != 0 {
                let value = tx.read(address, 2);
                tx.set(rd, value);
            } else {
                let value = tx.r(rd);
                tx.write(address, value, 2);
            }
            true
        }
        0b101 if op & (1 << 12) != 0 => miscellaneous(tx, a, op),
        0b101 => {
            // add rd, pc or sp, imm
            let offset = (op & 0xFF) * 4;
            let rd = (op >> 8) & 7;
            let value = if op & (1 << 11) != 0 {
                let sp = tx.r(13);
                tx.b.ins().iadd_imm(sp, offset as i64)
            } else {
                tx.c32(((a + 4) & !3) + offset)
            };
            tx.set(rd, value);
            true
        }
        0b110 if op & (1 << 12) != 0 => conditional_branch(tx, a, op),
        0b110 => block_transfer(tx, op),
        _ => match op >> 11 {
            0b11100 => tx.jump((a + 4).wrapping_add(sign_extend(op & 0x7FF, 11) << 1), true),
            0b11110 if matches!(second >> 11, 0b11111 | 0b11101) => {
                let high = sign_extend(op & 0x7FF, 11) << 12;
                let target = (a + 4).wrapping_add(high).wrapping_add((second & 0x7FF) << 1);
                if second >> 11 == 0b11111 {
                    tx.call((a + 4) | 1, target, true)
                } else {
                    tx.call((a + 4) | 1, target & !3, false)
                }
            }
            // a half of bl on its own
            _ => tx.interpret(a, op),
        },
    }
}

/// FableOne: lsl, lsr and asr by an immediate.
fn shift_immediate(tx: &mut Tx, op: u32) -> bool {
    let amount = (op >> 6) & 0x1F;
    let m = tx.r((op >> 3) & 7);
    let (r, carry) = match ((op >> 11) & 3, amount) {
        (0, 0) => (m, None),
        (0, n) => (tx.b.ins().ishl_imm(m, n as i64), Some(32 - n)),
        (1, 0) => (tx.c32(0), Some(31)),
        (1, n) => (tx.b.ins().ushr_imm(m, n as i64), Some(n - 1)),
        (_, 0) => (tx.b.ins().sshr_imm(m, 31), Some(31)),
        (_, n) => (tx.b.ins().sshr_imm(m, n as i64), Some(n - 1)),
    };
    if let Some(index) = carry {
        let out = tx.b.ins().ushr_imm(m, index as i64);
        let out = tx.b.ins().band_imm(out, 1);
        tx.set_flag(VAR_C, out);
    }
    tx.set(op & 7, r);
    tx.set_nz(r);
    true
}

/// FableOne: add and sub with a register or a 3 bit immediate.
fn add_subtract(tx: &mut Tx, op: u32) -> bool {
    let field = (op >> 6) & 7;
    let x = tx.r((op >> 3) & 7);
    let y = if op & (1 << 10) != 0 { tx.c32(field) } else { tx.r(field) };
    if op & (1 << 9) != 0 {
        let r = tx.b.ins().isub(x, y);
        tx.set(op & 7, r);
        tx.sub_flags(x, y, r);
    } else {
        let r = tx.b.ins().iadd(x, y);
        tx.set(op & 7, r);
        tx.add_flags(x, y, r);
    }
    true
}

/// FableOne: mov, cmp, add and sub with an 8 bit immediate.
fn immediate(tx: &mut Tx, op: u32) -> bool {
    let rd = (op >> 8) & 7;
    let imm = op & 0xFF;
    let y = tx.c32(imm);
    match (op >> 11) & 3 {
        0 => {
            tx.set(rd, y);
            let (n, z) = (tx.c8(0), tx.c8((imm == 0) as u8));
            tx.set_flag(VAR_N, n);
            tx.set_flag(VAR_Z, z);
        }
        1 => {
            let x = tx.r(rd);
            let r = tx.b.ins().isub(x, y);
            tx.sub_flags(x, y, r);
        }
        2 => {
            let x = tx.r(rd);
            let r = tx.b.ins().iadd(x, y);
            tx.set(rd, r);
            tx.add_flags(x, y, r);
        }
        _ => {
            let x = tx.r(rd);
            let r = tx.b.ins().isub(x, y);
            tx.set(rd, r);
            tx.sub_flags(x, y, r);
        }
    }
    true
}

/// FableOne: The register to register ALU operations.
fn alu(tx: &mut Tx, op: u32) -> bool {
    let rd = op & 7;
    let (x, y) = (tx.r(rd), tx.r((op >> 3) & 7));
    let kind = (op >> 6) & 0xF;
    let r = match kind {
        0x0 | 0x8 => tx.b.ins().band(x, y),
        0x1 => tx.b.ins().bxor(x, y),
        0x2 | 0x3 | 0x4 | 0x7 => {
            let shift = match kind {
                0x2 => 0,
                0x3 => 1,
                0x4 => 2,
                _ => 3,
            };
            let (r, carry) = shift_by_register(tx, shift, x, y);
            tx.set_flag(VAR_C, carry);
            r
        }
        0x5 => tx.add_with_carry(x, y, true),
        0x6 => tx.subtract_with_carry(x, y, true),
        0x9 => {
            // neg is rsb 0
            let r = tx.b.ins().ineg(y);
            let c = tx.b.ins().icmp_imm(IntCC::Equal, y, 0);
            tx.set_flag(VAR_C, c);
            let both = tx.b.ins().band(y, r);
            let v = tx.top(both);
            tx.set_flag(VAR_V, v);
            r
        }
        0xA => {
            let r = tx.b.ins().isub(x, y);
            tx.sub_flags(x, y, r);
            return true;
        }
        0xB => {
            let r = tx.b.ins().iadd(x, y);
            tx.add_flags(x, y, r);
            return true;
        }
        0xC => tx.b.ins().bor(x, y),
        0xD => tx.b.ins().imul(x, y),
        0xE => tx.b.ins().band_not(x, y),
        _ => tx.b.ins().bnot(y),
    };
    if kind != 0x8 {
        tx.set(rd, r);
    }
    if !matches!(kind, 0x5 | 0x6) {
        tx.set_nz(r);
    }
    true
}

/// FableOne: add, cmp and mov on the high registers, and bx and blx.
fn high_register(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op & 7) | ((op >> 4) & 8);
    let rs = (op >> 3) & 0xF;
    let source = tx.reg(rs, a + 4);
    match (op >> 8) & 3 {
        0 => {
            let x = tx.reg(rd, a + 4);
            let sum = tx.b.ins().iadd(x, source);
            if rd == 15 {
                // writing pc keeps Thumb
                let target = tx.b.ins().band_imm(sum, !1i64);
                tx.goto_value(target);
                return false;
            }
            tx.set(rd, sum);
            true
        }
        1 => {
            let x = tx.reg(rd, a + 4);
            let r = tx.b.ins().isub(x, source);
            tx.sub_flags(x, source, r);
            true
        }
        2 if rd == 15 => {
            let target = tx.b.ins().band_imm(source, !1i64);
            if rs == 14 {
                tx.ret(target)
            } else {
                tx.goto_value(target)
            }
            false
        }
        2 => {
            tx.set(rd, source);
            true
        }
        _ if op & (1 << 7) != 0 => tx.call_register(source, (a + 2) | 1),
        _ if rs == 14 => {
            tx.ret_exchange(source);
            false
        }
        _ => {
            tx.jump_exchange(source);
            false
        }
    }
}

fn signed(tx: &mut Tx, value: Value, bytes: u32) -> Value {
    let narrow = tx.b.ins().ireduce(if bytes == 1 { I8 } else { I16 }, value);
    tx.b.ins().sextend(I32, narrow)
}

/// FableOne: Loads and stores with a register offset.
fn register_offset(tx: &mut Tx, op: u32) -> bool {
    let rd = op & 7;
    let (base, index) = (tx.r((op >> 3) & 7), tx.r((op >> 6) & 7));
    let address = tx.b.ins().iadd(base, index);
    let signed_forms = op & (1 << 9) != 0;
    match ((op >> 10) & 3, signed_forms) {
        (0, true) => {
            let value = tx.r(rd);
            tx.write(address, value, 2);
        }
        (1, true) => {
            let value = tx.read(address, 1);
            let value = signed(tx, value, 1);
            tx.set(rd, value);
        }
        (2, true) => {
            let value = tx.read(address, 2);
            tx.set(rd, value);
        }
        (_, true) => {
            let value = tx.read(address, 2);
            let value = signed(tx, value, 2);
            tx.set(rd, value);
        }
        (0, false) => {
            let value = tx.r(rd);
            tx.write32(address, value);
        }
        (1, false) => {
            let value = tx.r(rd);
            tx.write(address, value, 1);
        }
        (2, false) => {
            let value = tx.read32(address);
            tx.set(rd, value);
        }
        (_, false) => {
            let value = tx.read(address, 1);
            tx.set(rd, value);
        }
    }
    true
}

/// FableOne: ldr, str, ldrb and strb with an immediate offset.
fn immediate_offset(tx: &mut Tx, op: u32) -> bool {
    let rd = op & 7;
    let bytes = if op & (1 << 12) != 0 { 1 } else { 4 };
    let base = tx.r((op >> 3) & 7);
    let address = tx.b.ins().iadd_imm(base, (((op >> 6) & 0x1F) * bytes) as i64);
    if op & (1 << 11) != 0 {
        let value = tx.read(address, bytes);
        tx.set(rd, value);
    } else {
        let value = tx.r(rd);
        tx.write(address, value, bytes);
    }
    true
}

fn miscellaneous(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = op & 7;
    match (op >> 8) & 0xF {
        0b0000 => {
            let offset = ((op & 0x7F) * 4) as i64;
            let sp = tx.r(13);
            let sp = tx.b.ins().iadd_imm(sp, if op & (1 << 7) != 0 { -offset } else { offset });
            tx.set(13, sp);
            true
        }
        0b0010 => {
            let m = tx.r((op >> 3) & 7);
            let value = match (op >> 6) & 3 {
                0 => signed(tx, m, 2),
                1 => signed(tx, m, 1),
                2 => tx.b.ins().band_imm(m, 0xFFFF),
                _ => tx.b.ins().band_imm(m, 0xFF),
            };
            tx.set(rd, value);
            true
        }
        0b1010 => {
            let m = tx.r((op >> 3) & 7);
            let value = match (op >> 6) & 3 {
                0 => tx.b.ins().bswap(m),
                1 => swap_halves(tx, m),
                3 => swap_signed_half(tx, m),
                _ => return tx.interpret(a, op),
            };
            tx.set(rd, value);
            true
        }
        // cps, setend and the hints do nothing here
        0b0110 | 0b1111 => true,
        0b0100 | 0b0101 | 0b1100 | 0b1101 => push_pop(tx, op),
        _ => tx.interpret(a, op),
    }
}

fn push_pop(tx: &mut Tx, op: u32) -> bool {
    let list = op & 0xFF;
    let extra = op & (1 << 8) != 0;
    let count = (list.count_ones() + extra as u32) as i64;
    let registers = (0..8).filter(|i| list & (1 << i) != 0);
    let sp = tx.r(13);
    if op & (1 << 11) != 0 {
        let mut slots: Vec<Slot> = registers.map(Slot::Reg).collect();
        // where pc leads is taken once the rest is in
        let next = tx.temporary();
        if extra {
            slots.push(Slot::Tmp(next));
        }
        tx.load_words(sp, &slots);
        // the count is never zero here, but a pop of nothing moves nothing
        let after = tx.b.ins().iadd_imm(sp, count * 4);
        tx.set(13, after);
        if extra {
            let next = tx.temporary_value(next);
            tx.ret_exchange(next);
            return false;
        }
    } else {
        let start = tx.b.ins().iadd_imm(sp, -count * 4);
        let mut values: Vec<Value> = registers.map(|register| tx.r(register)).collect();
        if extra {
            values.push(tx.r(14));
        }
        tx.store_words(start, &values);
        tx.set(13, start);
    }
    true
}

/// FableOne: ldmia and stmia.
fn block_transfer(tx: &mut Tx, op: u32) -> bool {
    let rb = (op >> 8) & 7;
    let list = op & 0xFF;
    let base = tx.r(rb);
    if list == 0 {
        let moved = tx.b.ins().iadd_imm(base, 0x40);
        tx.set(rb, moved);
        return true;
    }
    let load = op & (1 << 11) != 0;
    let fin = tx.b.ins().iadd_imm(base, (list.count_ones() * 4) as i64);
    let registers = (0..8).filter(|i| list & (1 << i) != 0);
    if load {
        let slots: Vec<Slot> = registers.map(Slot::Reg).collect();
        tx.load_words(base, &slots);
    } else {
        let values: Vec<Value> = registers.map(|register| tx.r(register)).collect();
        tx.store_words(base, &values);
    }
    if !(load && list & (1 << rb) != 0) {
        tx.set(rb, fin);
    }
    true
}

/// FableOne: Conditional branches, with svc and undefined in the last two conditions.
fn conditional_branch(tx: &mut Tx, a: u32, op: u32) -> bool {
    match (op >> 8) & 0xF {
        0xF => {
            tx.svc(a + 2, op & 0xFF);
            false
        }
        0xE => tx.interpret(a, op),
        condition => {
            let target = (a + 4).wrapping_add(sign_extend(op & 0xFF, 8) << 1);
            tx.when(condition, |tx| tx.jump(target, true));
            true
        }
    }
}
