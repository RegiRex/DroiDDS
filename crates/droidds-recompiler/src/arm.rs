//! FableOne: Lowering ARM instructions. The decoding and every pipeline offset follow
//! 3dsrecomp's C generator, which follows zakuro-cpu's interpreter, so all
//! three agree on each instruction. Anything uncommon goes to the interpreter.

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I16, I32, I64, I8};
use cranelift_codegen::ir::{InstBuilder, Value};

use crate::translate::{layout, Slot, Tx, VAR_C, VAR_N, VAR_V, VAR_Z};
use crate::vfp;

fn sign_extend_24(value: u32) -> u32 {
    (((value << 8) as i32) >> 8) as u32
}

/// FableOne: Writes the instruction at address, returning whether execution can carry
/// on to the next one.
pub(crate) fn lower(tx: &mut Tx, address: u32, op: u32) -> bool {
    match op >> 28 {
        0xF => unconditional(tx, address, op),
        0xE => body(tx, address, op),
        condition => {
            tx.when(condition, |tx| body(tx, address, op));
            true
        }
    }
}

fn body(tx: &mut Tx, a: u32, op: u32) -> bool {
    match (op >> 25) & 7 {
        0b000 => register_space(tx, a, op),
        // msr with an immediate lives in the compare opcodes without s, and
        // with no fields to write it is nop and the other hints
        0b001 if (op >> 23) & 3 == 0b10 && op & (1 << 20) == 0 => {
            if op & (1 << 21) != 0 && (op >> 16) & 0xF == 0 {
                true
            } else {
                status_register(tx, a, op)
            }
        }
        0b001 => data_processing(tx, a, op),
        0b010 => single_transfer(tx, a, op),
        0b011 if op & 0x10 != 0 => media(tx, a, op),
        0b011 => single_transfer(tx, a, op),
        0b100 => block_transfer(tx, a, op),
        0b101 => {
            let target = (a + 8).wrapping_add(sign_extend_24(op & 0x00FF_FFFF) << 2);
            if op & (1 << 24) != 0 {
                tx.call(a + 4, target, false)
            } else {
                tx.jump(target, false)
            }
        }
        0b110 => vfp::load_store(tx, a, op),
        0b111 if op & (1 << 24) != 0 => {
            tx.svc(a + 4, op & 0x00FF_FFFF);
            false
        }
        0b111 if op & 0x10 != 0 && matches!((op >> 8) & 0xF, 10 | 11) => vfp::register_transfer(tx, a, op),
        // cp15, where reading the TLS address is common enough to do here,
        // and so are the barriers and data cache maintenance, which change
        // nothing for code that sees memory as it is
        0b111 if op & 0x10 != 0 => {
            let rd = (op >> 12) & 0xF;
            let data_cache = op & 0x0FFF_0F10 == 0x0E07_0F10 && !matches!(op & 0xF, 5 | 7 | 13);
            if op & 0x0FFF_0FFF == 0x0E1D_0F70 && rd != 15 {
                let tls = tx.load_field(I32, layout::TLS);
                tx.set(rd, tls);
                true
            } else if data_cache {
                true
            } else {
                tx.interpret(a, op)
            }
        }
        _ => vfp::data_processing(tx, a, op),
    }
}

/// FableOne: The register data processing space, with the multiplies, extra loads
/// and stores and miscellaneous instructions in its holes.
fn register_space(tx: &mut Tx, a: u32, op: u32) -> bool {
    if op & 0x90 == 0x90 {
        if (op >> 5) & 3 != 0 {
            return extra_transfer(tx, a, op);
        }
        if op & (1 << 24) != 0 {
            return if op & (1 << 23) != 0 { exclusive(tx, a, op) } else { swap(tx, a, op) };
        }
        return match (op >> 21) & 7 {
            0b000 | 0b001 => multiply(tx, a, op),
            0b010 | 0b100..=0b111 => multiply_long(tx, a, op),
            _ => tx.interpret(a, op),
        };
    }
    if (op >> 23) & 3 == 0b10 && op & (1 << 20) == 0 {
        return match (op >> 4) & 0xF {
            0b0000 => status_register(tx, a, op),
            0b0001 if (op >> 21) & 3 == 0b11 => clz(tx, a, op),
            0b0001 | 0b0011 => branch_exchange(tx, a, op),
            0b0101 => saturating(tx, a, op),
            kind if kind & 0b1001 == 0b1000 => halfword_multiply(tx, a, op),
            _ => tx.interpret(a, op),
        };
    }
    data_processing(tx, a, op)
}

/// FableOne: One bit of a word, as a word.
fn bit(tx: &mut Tx, value: Value, index: u32) -> Value {
    let shifted = if index == 0 { value } else { tx.b.ins().ushr_imm(value, index as i64) };
    if index == 31 {
        shifted
    } else {
        tx.b.ins().band_imm(shifted, 1)
    }
}

/// FableOne: mrs and msr on the cpsr. Titles run in system mode and only ever change
/// the flags and ge this way, so reading gives those over that mode, and a
/// write to anything else, or the spsr, is the interpreter's.
fn status_register(tx: &mut Tx, a: u32, op: u32) -> bool {
    if op & (1 << 22) != 0 {
        return tx.interpret(a, op);
    }
    if op & (1 << 21) == 0 {
        let rd = (op >> 12) & 0xF;
        if rd == 15 {
            return tx.interpret(a, op);
        }
        let mut value = tx.c32(0x1F);
        for (var, shift) in [(VAR_N, 31), (VAR_Z, 30), (VAR_C, 29), (VAR_V, 28)] {
            let flag = tx.flag(var);
            let flag = tx.b.ins().uextend(I32, flag);
            let flag = tx.b.ins().ishl_imm(flag, shift);
            value = tx.b.ins().bor(value, flag);
        }
        let q = tx.load_byte(layout::Q);
        let q = tx.b.ins().ishl_imm(q, 27);
        value = tx.b.ins().bor(value, q);
        let ge = tx.load_byte(layout::GE);
        let ge = tx.b.ins().band_imm(ge, 0xF);
        let ge = tx.b.ins().ishl_imm(ge, 16);
        value = tx.b.ins().bor(value, ge);
        tx.set(rd, value);
        return true;
    }
    let mask = (op >> 16) & 0xF;
    if mask & 0b0011 != 0 {
        return tx.interpret(a, op);
    }
    let value = if op & (1 << 25) != 0 {
        tx.c32((op & 0xFF).rotate_right(((op >> 8) & 0xF) * 2))
    } else {
        tx.reg(op & 0xF, a + 8)
    };
    if mask & 0b1000 != 0 {
        for (var, index) in [(VAR_N, 31), (VAR_Z, 30), (VAR_C, 29), (VAR_V, 28)] {
            let flag = bit(tx, value, index);
            tx.set_flag(var, flag);
        }
        let q = bit(tx, value, 27);
        tx.store_byte(q, layout::Q);
    }
    if mask & 0b0100 != 0 {
        let ge = tx.b.ins().ushr_imm(value, 16);
        let ge = tx.b.ins().band_imm(ge, 0xF);
        tx.store_byte(ge, layout::GE);
    }
    true
}

/// FableOne: A shift by a register, whose amount is its bottom byte, and the carry it
/// leaves, which an amount of zero keeps as it was.
pub(crate) fn shift_by_register(tx: &mut Tx, kind: u32, value: Value, amount: Value) -> (Value, Value) {
    let old = tx.flag(VAR_C);
    let amount = tx.b.ins().band_imm(amount, 0xFF);
    let none = tx.b.ins().icmp_imm(IntCC::Equal, amount, 0);
    let under = tx.b.ins().icmp_imm(IntCC::UnsignedLessThan, amount, 32);
    let upto = tx.b.ins().icmp_imm(IntCC::UnsignedLessThanOrEqual, amount, 32);
    let zero = tx.c32(0);
    // shifts take their amount modulo 32, which the cases below lean on
    let before = tx.b.ins().iadd_imm(amount, -1);
    let (result, carry) = match kind {
        0 => {
            let shifted = tx.b.ins().ishl(value, amount);
            let result = tx.b.ins().select(under, shifted, zero);
            let width = tx.c32(32);
            let back = tx.b.ins().isub(width, amount);
            let out = tx.b.ins().ushr(value, back);
            let out = tx.b.ins().band_imm(out, 1);
            (result, tx.b.ins().select(upto, out, zero))
        }
        1 => {
            let shifted = tx.b.ins().ushr(value, amount);
            let result = tx.b.ins().select(under, shifted, zero);
            let out = tx.b.ins().ushr(value, before);
            let out = tx.b.ins().band_imm(out, 1);
            (result, tx.b.ins().select(upto, out, zero))
        }
        2 => {
            let most = tx.c32(31);
            let clamped = tx.b.ins().select(under, amount, most);
            let result = tx.b.ins().sshr(value, clamped);
            let out = tx.b.ins().ushr(value, before);
            let out = tx.b.ins().band_imm(out, 1);
            let sign = tx.b.ins().ushr_imm(value, 31);
            (result, tx.b.ins().select(under, out, sign))
        }
        _ => {
            let result = tx.b.ins().rotr(value, amount);
            // a multiple of 32 leaves the value, whose top bit is the carry
            let out = tx.b.ins().ushr(value, before);
            (result, tx.b.ins().band_imm(out, 1))
        }
    };
    let carry = tx.b.ins().ireduce(I8, carry);
    (result, tx.b.ins().select(none, old, carry))
}

/// FableOne: A shift by an immediate as the addressing modes and the data processing
/// instructions share it, and the carry it leaves, as a word.
fn shift_by_immediate(tx: &mut Tx, kind: u32, amount: u32, m: Value, carry: bool) -> (Value, Option<Value>) {
    let (value, out) = match (kind, amount) {
        (0, 0) => (m, None),
        (0, n) => (tx.b.ins().ishl_imm(m, n as i64), Some(32 - n)),
        (1, 0) => (tx.c32(0), Some(31)),
        (1, n) => (tx.b.ins().ushr_imm(m, n as i64), Some(n - 1)),
        (2, 0) => (tx.b.ins().sshr_imm(m, 31), Some(31)),
        (2, n) => (tx.b.ins().sshr_imm(m, n as i64), Some(n - 1)),
        // ror 0 is rrx
        (_, 0) => {
            let old = tx.flag(VAR_C);
            let old = tx.b.ins().uextend(I32, old);
            let top = tx.b.ins().ishl_imm(old, 31);
            let rest = tx.b.ins().ushr_imm(m, 1);
            (tx.b.ins().bor(top, rest), Some(0))
        }
        (_, n) => (tx.b.ins().rotr_imm(m, n as i64), Some(n - 1)),
    };
    if !carry {
        return (value, None);
    }
    let carry = match out {
        Some(index) => {
            let out = bit(tx, m, index);
            tx.b.ins().ireduce(I8, out)
        }
        None => tx.flag(VAR_C),
    };
    (value, Some(carry))
}

/// FableOne: The shifter operand, and its carry when the flags need it.
fn shifter_operand(tx: &mut Tx, a: u32, op: u32, carry: bool) -> (Value, Option<Value>) {
    if op & (1 << 25) != 0 {
        let rotate = ((op >> 8) & 0xF) * 2;
        let value = (op & 0xFF).rotate_right(rotate);
        let carry = carry.then(|| if rotate == 0 { tx.flag(VAR_C) } else { tx.c8((value >> 31) as u8) });
        return (tx.c32(value), carry);
    }
    let rm = op & 0xF;
    let kind = (op >> 5) & 3;
    if op & (1 << 4) != 0 {
        let value = tx.reg(rm, a + 12);
        let amount = tx.reg((op >> 8) & 0xF, a + 12);
        let (value, carry) = shift_by_register(tx, kind, value, amount);
        return (value, Some(carry));
    }
    let m = tx.reg(rm, a + 8);
    shift_by_immediate(tx, kind, (op >> 7) & 0x1F, m, carry)
}

fn data_processing(tx: &mut Tx, a: u32, op: u32) -> bool {
    let opcode = (op >> 21) & 0xF;
    let set_flags = op & (1 << 20) != 0;
    let rn = (op >> 16) & 0xF;
    let rd = (op >> 12) & 0xF;
    let compare = (8..=11).contains(&opcode);
    if set_flags && rd == 15 && !compare {
        // an exception return, which also restores cpsr
        return tx.interpret(a, op);
    }
    let register_shift = op & (1 << 25) == 0 && op & (1 << 4) != 0;
    let logical = matches!(opcode, 0 | 1 | 8 | 9 | 12..=15);

    let (b, shifter_carry) = shifter_operand(tx, a, op, set_flags && logical);
    let x = if matches!(opcode, 13 | 15) { b } else { tx.reg(rn, if register_shift { a + 12 } else { a + 8 }) };
    let r = match opcode {
        0 | 8 => tx.b.ins().band(x, b),
        1 | 9 => tx.b.ins().bxor(x, b),
        2 | 10 => tx.b.ins().isub(x, b),
        3 => tx.b.ins().isub(b, x),
        4 | 11 => tx.b.ins().iadd(x, b),
        5 => tx.add_with_carry(x, b, set_flags),
        6 => tx.subtract_with_carry(x, b, set_flags),
        7 => tx.subtract_with_carry(b, x, set_flags),
        12 => tx.b.ins().bor(x, b),
        13 => b,
        14 => tx.b.ins().band_not(x, b),
        _ => tx.b.ins().bnot(b),
    };
    if set_flags {
        match opcode {
            2 | 10 => tx.sub_flags(x, b, r),
            3 => tx.sub_flags(b, x, r),
            4 | 11 => tx.add_flags(x, b, r),
            5..=7 => {}
            _ => {
                tx.set_nz(r);
                tx.set_flag(VAR_C, shifter_carry.unwrap());
            }
        }
    }
    if compare {
        true
    } else if rd == 15 {
        let pc = tx.b.ins().band_imm(r, !3);
        // mov pc, lr returns, any other write to pc jumps
        if opcode == 13 && op & 0x0200_0FFF == 14 {
            tx.ret(pc)
        } else {
            tx.goto_value(pc)
        }
        false
    } else {
        tx.set(rd, r);
        true
    }
}

/// FableOne: The address a load or store works on and the one its base is left with.
fn transfer_address(tx: &mut Tx, pre: bool, up: bool, base: Value, offset: Value) -> (Value, Value) {
    let moved = if up { tx.b.ins().iadd(base, offset) } else { tx.b.ins().isub(base, offset) };
    (if pre { moved } else { base }, moved)
}

/// FableOne: ldr, str, ldrb and strb.
fn single_transfer(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rn = (op >> 16) & 0xF;
    let rd = (op >> 12) & 0xF;
    let pre = op & (1 << 24) != 0;
    let up = op & (1 << 23) != 0;
    let bytes = if op & (1 << 22) != 0 { 1 } else { 4 };
    let load = op & (1 << 20) != 0;
    let writeback = !pre || op & (1 << 21) != 0;
    if writeback && rn == 15 {
        return tx.interpret(a, op);
    }
    let offset = if op & (1 << 25) != 0 {
        let m = tx.reg(op & 0xF, a + 8);
        shift_by_immediate(tx, (op >> 5) & 3, (op >> 7) & 0x1F, m, false).0
    } else {
        tx.c32(op & 0xFFF)
    };
    let base = tx.reg(rn, a + 8);
    let (address, moved) = transfer_address(tx, pre, up, base, offset);
    if load {
        let value = tx.read(address, bytes);
        if writeback && rn != rd {
            tx.set(rn, moved);
        }
        if rd == 15 {
            // ldr pc, [sp], 4 is a pop
            let pop = rn == 13 && !pre && up && op & (1 << 25) == 0 && op & 0xFFF == 4;
            if pop {
                tx.ret_exchange(value)
            } else {
                tx.jump_exchange(value)
            }
            return false;
        }
        tx.set(rd, value);
    } else {
        // storing r15 stores the address plus 12
        let value = tx.reg(rd, a + 12);
        tx.write(address, value, bytes);
        if writeback {
            tx.set(rn, moved);
        }
    }
    true
}

/// FableOne: ldrh, strh, ldrsb, ldrsh, ldrd and strd.
fn extra_transfer(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rn = (op >> 16) & 0xF;
    let rd = (op >> 12) & 0xF;
    let pre = op & (1 << 24) != 0;
    let up = op & (1 << 23) != 0;
    let load = op & (1 << 20) != 0;
    let writeback = !pre || op & (1 << 21) != 0;
    let kind = (op >> 5) & 3;
    let pair = kind >= 2 && !load;
    if (writeback && rn == 15) || (load && rd == 15) || (pair && (rd & 1 != 0 || rd == 14)) {
        return tx.interpret(a, op);
    }
    let offset = if op & (1 << 22) != 0 { tx.c32(((op >> 4) & 0xF0) | (op & 0xF)) } else { tx.reg(op & 0xF, a + 8) };
    let base = tx.reg(rn, a + 8);
    let (address, moved) = transfer_address(tx, pre, up, base, offset);
    match (kind, load) {
        (1, false) => {
            let value = tx.reg(rd, a + 8);
            tx.write(address, value, 2);
            if writeback {
                tx.set(rn, moved);
            }
        }
        (2, false) => {
            // ldrd
            let low = tx.read32(address);
            let second = tx.b.ins().iadd_imm(address, 4);
            let high = tx.read32(second);
            if writeback {
                tx.set(rn, moved);
            }
            tx.set(rd, low);
            tx.set(rd + 1, high);
        }
        (_, false) => {
            // strd
            let (low, high) = (tx.r(rd), tx.r(rd + 1));
            tx.write32(address, low);
            let second = tx.b.ins().iadd_imm(address, 4);
            tx.write32(second, high);
            if writeback {
                tx.set(rn, moved);
            }
        }
        (kind, true) => {
            let value = match kind {
                1 => tx.read(address, 2),
                2 => {
                    let byte = tx.read(address, 1);
                    let byte = tx.b.ins().ireduce(I8, byte);
                    tx.b.ins().sextend(I32, byte)
                }
                _ => {
                    let half = tx.read(address, 2);
                    let half = tx.b.ins().ireduce(I16, half);
                    tx.b.ins().sextend(I32, half)
                }
            };
            if writeback {
                tx.set(rn, moved);
            }
            tx.set(rd, value);
        }
    }
    true
}

/// FableOne: ldm and stm.
fn block_transfer(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rn = (op >> 16) & 0xF;
    let pre = op & (1 << 24) != 0;
    let up = op & (1 << 23) != 0;
    let writeback = op & (1 << 21) != 0;
    let load = op & (1 << 20) != 0;
    let list = op & 0xFFFF;
    // the user bank forms, empty lists and r15 as the base are rare enough
    // to leave alone
    if op & (1 << 22) != 0 || list == 0 || rn == 15 {
        return tx.interpret(a, op);
    }
    let span = (list.count_ones() * 4) as i64;
    let base = tx.r(rn);
    let (lowest, last) = match (up, pre) {
        (true, false) => (0, span),
        (true, true) => (4, span),
        (false, false) => (4 - span, -span),
        (false, true) => (-span, -span),
    };
    let p = if lowest == 0 { base } else { tx.b.ins().iadd_imm(base, lowest) };
    let fin = tx.b.ins().iadd_imm(base, last);
    let registers: Vec<u32> = (0..16).filter(|i| list & (1 << i) != 0).collect();
    if load {
        if writeback && list & (1 << rn) == 0 {
            tx.set(rn, fin);
        }
        // r15 comes last, and where it leads is taken once the rest is in
        let next = tx.temporary();
        let slots: Vec<Slot> = registers
            .iter()
            .map(|&register| if register == 15 { Slot::Tmp(next) } else { Slot::Reg(register) })
            .collect();
        tx.load_words(p, &slots);
        if list & (1 << 15) != 0 {
            let next = tx.temporary_value(next);
            if rn == 13 {
                tx.ret_exchange(next)
            } else {
                tx.jump_exchange(next)
            }
            return false;
        }
    } else {
        let values: Vec<Value> = registers
            .iter()
            .map(|&register| {
                if register == 15 {
                    tx.c32(a + 12)
                } else if register == rn && writeback && list & ((1 << rn) - 1) != 0 {
                    // the base when it is not the lowest register stores its new value
                    fin
                } else {
                    tx.r(register)
                }
            })
            .collect();
        tx.store_words(p, &values);
        if writeback {
            tx.set(rn, fin);
        }
    }
    true
}

/// FableOne: swp and swpb.
fn swap(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op >> 12) & 0xF;
    if rd == 15 {
        return tx.interpret(a, op);
    }
    let bytes = if op & (1 << 22) != 0 { 1 } else { 4 };
    let address = tx.reg((op >> 16) & 0xF, a + 8);
    let source = tx.reg(op & 0xF, a + 8);
    let old = tx.read(address, bytes);
    tx.write(address, source, bytes);
    tx.set(rd, old);
    true
}

/// FableOne: ldrex and strex in all their sizes. A store only goes through while
/// the monitor still has its address, and a successful one clears it.
fn exclusive(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op >> 12) & 0xF;
    let rm = op & 0xF;
    let size = (op >> 21) & 3;
    let load = op & (1 << 20) != 0;
    // r15 as a destination, or a pair that runs into it
    if rd == 15 || (size == 0b01 && (if load { rd } else { rm }) >= 14) {
        return tx.interpret(a, op);
    }
    let address = tx.reg((op >> 16) & 0xF, a + 8);
    let bytes = match size {
        0b00 | 0b01 => 4,
        0b10 => 1,
        _ => 2,
    };
    if load {
        let one = tx.c32(1);
        tx.store_byte(one, layout::EXCLUSIVE);
        tx.store_field(address, layout::EXCLUSIVE_ADDRESS);
        let value = tx.read(address, bytes);
        tx.set(rd, value);
        if size == 0b01 {
            let second = tx.b.ins().iadd_imm(address, 4);
            let high = tx.read32(second);
            tx.set(rd + 1, high);
        }
        return true;
    }
    // the values first, rd can be one of them
    let low = tx.reg(rm, a + 8);
    let high = (size == 0b01).then(|| tx.r(rm + 1));
    let marked = tx.load_byte(layout::EXCLUSIVE);
    let marked = tx.b.ins().icmp_imm(IntCC::NotEqual, marked, 0);
    let monitored = tx.load_field(I32, layout::EXCLUSIVE_ADDRESS);
    let same = tx.b.ins().icmp(IntCC::Equal, monitored, address);
    let held = tx.b.ins().band(marked, same);
    let (store, done) = (tx.b.create_block(), tx.b.create_block());
    tx.b.ins().brif(held, store, &[], done, &[]);
    tx.b.switch_to_block(store);
    tx.write(address, low, bytes);
    if let Some(high) = high {
        let second = tx.b.ins().iadd_imm(address, 4);
        tx.write32(second, high);
    }
    let zero = tx.c32(0);
    tx.store_byte(zero, layout::EXCLUSIVE);
    tx.b.ins().jump(done, &[]);
    tx.b.switch_to_block(done);
    let failed = tx.b.ins().bxor_imm(held, 1);
    let failed = tx.b.ins().uextend(I32, failed);
    tx.set(rd, failed);
    true
}

/// FableOne: mul and mla.
fn multiply(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op >> 16) & 0xF;
    if rd == 15 {
        return tx.interpret(a, op);
    }
    let (m, s) = (tx.reg(op & 0xF, a + 8), tx.reg((op >> 8) & 0xF, a + 8));
    let mut r = tx.b.ins().imul(m, s);
    if op & (1 << 21) != 0 {
        let addend = tx.reg((op >> 12) & 0xF, a + 8);
        r = tx.b.ins().iadd(r, addend);
    }
    tx.set(rd, r);
    if op & (1 << 20) != 0 {
        tx.set_nz(r);
    }
    true
}

fn pair(tx: &mut Tx, high: Value, low: Value) -> Value {
    let (high, low) = (tx.b.ins().uextend(I64, high), tx.b.ins().uextend(I64, low));
    let high = tx.b.ins().ishl_imm(high, 32);
    tx.b.ins().bor(high, low)
}

fn split(tx: &mut Tx, value: Value) -> (Value, Value) {
    let low = tx.b.ins().ireduce(I32, value);
    let high = tx.b.ins().ushr_imm(value, 32);
    (low, tx.b.ins().ireduce(I32, high))
}

/// FableOne: umull, umlal, smull, smlal and umaal.
fn multiply_long(tx: &mut Tx, a: u32, op: u32) -> bool {
    let hi = (op >> 16) & 0xF;
    let lo = (op >> 12) & 0xF;
    if hi == 15 || lo == 15 {
        return tx.interpret(a, op);
    }
    let (m, s) = (tx.reg(op & 0xF, a + 8), tx.reg((op >> 8) & 0xF, a + 8));
    let kind = (op >> 21) & 7;
    let signed = kind >= 0b110;
    let (m, s) = if signed {
        (tx.b.ins().sextend(I64, m), tx.b.ins().sextend(I64, s))
    } else {
        (tx.b.ins().uextend(I64, m), tx.b.ins().uextend(I64, s))
    };
    let product = tx.b.ins().imul(m, s);
    let (old_hi, old_lo) = (tx.r(hi), tx.r(lo));
    let r = match kind {
        0b010 => {
            let (x, y) = (tx.b.ins().uextend(I64, old_lo), tx.b.ins().uextend(I64, old_hi));
            let sum = tx.b.ins().iadd(product, x);
            tx.b.ins().iadd(sum, y)
        }
        0b101 | 0b111 => {
            let accumulator = pair(tx, old_hi, old_lo);
            tx.b.ins().iadd(product, accumulator)
        }
        _ => product,
    };
    let (low, high) = split(tx, r);
    tx.set(lo, low);
    tx.set(hi, high);
    if kind != 0b010 && op & (1 << 20) != 0 {
        let n = tx.b.ins().ushr_imm(r, 63);
        tx.set_flag(VAR_N, n);
        let z = tx.b.ins().icmp_imm(IntCC::Equal, r, 0);
        tx.set_flag(VAR_Z, z);
    }
    true
}

/// FableOne: The bottom or top halfword of a word, signed, as 64 bits.
fn half(tx: &mut Tx, value: Value, top: bool) -> Value {
    let value = if top { tx.b.ins().ushr_imm(value, 16) } else { value };
    let value = tx.b.ins().ireduce(I16, value);
    tx.b.ins().sextend(I64, value)
}

/// FableOne: Keeps the low 32 bits of a sum, setting q when that loses some.
fn accumulate(tx: &mut Tx, value: Value) -> Value {
    let low = tx.b.ins().ireduce(I32, value);
    let back = tx.b.ins().sextend(I64, low);
    let lost = tx.b.ins().icmp(IntCC::NotEqual, back, value);
    tx.accumulate_q(lost);
    low
}

/// FableOne: Saturates to 32 bits, setting q when it has to.
fn saturate(tx: &mut Tx, value: Value) -> Value {
    let (most, least) = (tx.b.ins().iconst(I64, i32::MAX as i64), tx.b.ins().iconst(I64, i32::MIN as i64));
    let over = tx.b.ins().icmp(IntCC::SignedGreaterThan, value, most);
    let under = tx.b.ins().icmp(IntCC::SignedLessThan, value, least);
    let clamped = tx.b.ins().select(over, most, value);
    let clamped = tx.b.ins().select(under, least, clamped);
    let saturated = tx.b.ins().bor(over, under);
    tx.accumulate_q(saturated);
    tx.b.ins().ireduce(I32, clamped)
}

/// FableOne: smlaxy, smlawy, smulwy, smlalxy and smulxy. The 32 bit accumulates
/// wrap and set q when they overflow.
fn halfword_multiply(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op >> 16) & 0xF;
    let rn = (op >> 12) & 0xF;
    let kind = (op >> 21) & 3;
    if rd == 15 || (kind == 0b10 && rn == 15) {
        return tx.interpret(a, op);
    }
    let (x, y) = (op & (1 << 5) != 0, op & (1 << 6) != 0);
    let m = tx.reg(op & 0xF, a + 8);
    let s = tx.reg((op >> 8) & 0xF, a + 8);
    match kind {
        0b00 => {
            let (left, right) = (half(tx, m, x), half(tx, s, y));
            let product = tx.b.ins().imul(left, right);
            let n = tx.reg(rn, a + 8);
            let n = tx.b.ins().sextend(I64, n);
            let sum = tx.b.ins().iadd(product, n);
            let value = accumulate(tx, sum);
            tx.set(rd, value);
        }
        0b01 => {
            let wide = tx.b.ins().sextend(I64, m);
            let right = half(tx, s, y);
            let product = tx.b.ins().imul(wide, right);
            let product = tx.b.ins().sshr_imm(product, 16);
            let value = if x {
                tx.b.ins().ireduce(I32, product)
            } else {
                let n = tx.reg(rn, a + 8);
                let n = tx.b.ins().sextend(I64, n);
                let sum = tx.b.ins().iadd(product, n);
                accumulate(tx, sum)
            };
            tx.set(rd, value);
        }
        0b10 => {
            let (left, right) = (half(tx, m, x), half(tx, s, y));
            let product = tx.b.ins().imul(left, right);
            let (high, low) = (tx.r(rd), tx.r(rn));
            let accumulator = pair(tx, high, low);
            let sum = tx.b.ins().iadd(accumulator, product);
            let (low, high) = split(tx, sum);
            tx.set(rn, low);
            tx.set(rd, high);
        }
        _ => {
            let (left, right) = (half(tx, m, x), half(tx, s, y));
            let product = tx.b.ins().imul(left, right);
            let value = tx.b.ins().ireduce(I32, product);
            tx.set(rd, value);
        }
    }
    true
}

/// FableOne: qadd, qsub, qdadd and qdsub.
fn saturating(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op >> 12) & 0xF;
    if rd == 15 {
        return tx.interpret(a, op);
    }
    let m = tx.reg(op & 0xF, a + 8);
    let n = tx.reg((op >> 16) & 0xF, a + 8);
    let (m, n) = (tx.b.ins().sextend(I64, m), tx.b.ins().sextend(I64, n));
    let kind = (op >> 21) & 3;
    let n = if kind & 0b10 != 0 {
        let doubled = tx.b.ins().ishl_imm(n, 1);
        let doubled = saturate(tx, doubled);
        tx.b.ins().sextend(I64, doubled)
    } else {
        n
    };
    let value = if kind & 1 != 0 { tx.b.ins().isub(m, n) } else { tx.b.ins().iadd(m, n) };
    let value = saturate(tx, value);
    tx.set(rd, value);
    true
}

fn clz(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rd = (op >> 12) & 0xF;
    if rd == 15 {
        return tx.interpret(a, op);
    }
    let m = tx.reg(op & 0xF, a + 8);
    let count = tx.b.ins().clz(m);
    tx.set(rd, count);
    true
}

/// FableOne: bx and blx through a register.
fn branch_exchange(tx: &mut Tx, a: u32, op: u32) -> bool {
    let rm = op & 0xF;
    if (op >> 4) & 0xF == 0b0011 {
        let target = tx.reg(rm, a + 8);
        return tx.call_register(target, a + 4);
    }
    if rm == 14 {
        let lr = tx.r(14);
        tx.ret_exchange(lr);
    } else {
        let target = tx.reg(rm, a + 8);
        tx.jump_exchange(target);
    }
    false
}

/// FableOne: The ARMv6 media instructions, decoded in zakuro-cpu's order.
fn media(tx: &mut Tx, a: u32, op: u32) -> bool {
    let op1 = (op >> 20) & 0x1F;
    let op2 = (op >> 5) & 7;
    match op1 >> 3 {
        0b01 => pack_extend(tx, a, op, op1, op2),
        0b10 => dual_multiply(tx, a, op, op1),
        // the parallel adds, usad8 and the rest are rare in titles
        _ => tx.interpret(a, op),
    }
}

fn sign_extend_byte(tx: &mut Tx, value: Value) -> Value {
    let byte = tx.b.ins().ireduce(I8, value);
    tx.b.ins().sextend(I32, byte)
}

fn sign_extend_half(tx: &mut Tx, value: Value) -> Value {
    let half = tx.b.ins().ireduce(I16, value);
    tx.b.ins().sextend(I32, half)
}

/// FableOne: Swaps the bytes of each half of a word.
pub(crate) fn swap_halves(tx: &mut Tx, m: Value) -> Value {
    let low = tx.b.ins().band_imm(m, 0x00FF_00FF);
    let low = tx.b.ins().ishl_imm(low, 8);
    let high = tx.b.ins().band_imm(m, 0xFF00_FF00u32 as i64);
    let high = tx.b.ins().ushr_imm(high, 8);
    tx.b.ins().bor(low, high)
}

/// FableOne: The bottom two bytes swapped and sign extended.
pub(crate) fn swap_signed_half(tx: &mut Tx, m: Value) -> Value {
    let low = tx.b.ins().band_imm(m, 0xFF);
    let low = tx.b.ins().ishl_imm(low, 8);
    let high = tx.b.ins().ushr_imm(m, 8);
    let high = tx.b.ins().band_imm(high, 0xFF);
    let swapped = tx.b.ins().bor(low, high);
    sign_extend_half(tx, swapped)
}

/// FableOne: Packing, the extensions and the reversals. sel and the saturations go to
/// the interpreter.
fn pack_extend(tx: &mut Tx, a: u32, op: u32, op1: u32, op2: u32) -> bool {
    let rd = (op >> 12) & 0xF;
    if rd == 15 {
        return tx.interpret(a, op);
    }
    let rn = (op >> 16) & 0xF;
    let shift = (op >> 7) & 0x1F;
    let value = match (op1 & 7, op2) {
        // pkhbt and pkhtb
        (0b000, 0 | 2 | 4 | 6) => {
            let (n, m) = (tx.reg(rn, a + 8), tx.reg(op & 0xF, a + 8));
            if op & (1 << 6) != 0 {
                let low = tx.b.ins().sshr_imm(m, if shift == 0 { 31 } else { shift as i64 });
                let low = tx.b.ins().band_imm(low, 0xFFFF);
                let high = tx.b.ins().band_imm(n, 0xFFFF_0000u32 as i64);
                tx.b.ins().bor(low, high)
            } else {
                let low = tx.b.ins().band_imm(n, 0xFFFF);
                let high = tx.b.ins().ishl_imm(m, shift as i64);
                let high = tx.b.ins().band_imm(high, 0xFFFF_0000u32 as i64);
                tx.b.ins().bor(low, high)
            }
        }
        (kind, 0b011) => {
            if matches!(kind, 0b001 | 0b101) {
                return tx.interpret(a, op);
            }
            let m = tx.reg(op & 0xF, a + 8);
            let rotate = ((op >> 10) & 3) * 8;
            let x = if rotate == 0 { m } else { tx.b.ins().rotr_imm(m, rotate as i64) };
            let (extended, packed) = match kind {
                0b000 => {
                    let low = sign_extend_byte(tx, x);
                    let low = tx.b.ins().band_imm(low, 0xFFFF);
                    let high = tx.b.ins().ushr_imm(x, 16);
                    let high = sign_extend_byte(tx, high);
                    let high = tx.b.ins().ishl_imm(high, 16);
                    (tx.b.ins().bor(low, high), true)
                }
                0b010 => (sign_extend_byte(tx, x), false),
                0b011 => (sign_extend_half(tx, x), false),
                0b100 => (tx.b.ins().band_imm(x, 0x00FF_00FF), true),
                0b110 => (tx.b.ins().band_imm(x, 0xFF), false),
                _ => (tx.b.ins().band_imm(x, 0xFFFF), false),
            };
            if rn == 15 {
                extended
            } else if packed {
                // the halves add apart
                let n = tx.r(rn);
                let low = tx.b.ins().iadd(n, extended);
                let low = tx.b.ins().band_imm(low, 0xFFFF);
                let (x, y) = (tx.b.ins().ushr_imm(n, 16), tx.b.ins().ushr_imm(extended, 16));
                let high = tx.b.ins().iadd(x, y);
                let high = tx.b.ins().ishl_imm(high, 16);
                tx.b.ins().bor(low, high)
            } else {
                let n = tx.r(rn);
                tx.b.ins().iadd(n, extended)
            }
        }
        (0b011, 0b001) => {
            let m = tx.reg(op & 0xF, a + 8);
            tx.b.ins().bswap(m)
        }
        (0b011, 0b101) => {
            let m = tx.reg(op & 0xF, a + 8);
            swap_halves(tx, m)
        }
        (0b111, 0b001) => {
            let m = tx.reg(op & 0xF, a + 8);
            tx.b.ins().bitrev(m)
        }
        (0b111, 0b101) => {
            let m = tx.reg(op & 0xF, a + 8);
            swap_signed_half(tx, m)
        }
        _ => return tx.interpret(a, op),
    };
    tx.set(rd, value);
    true
}

/// FableOne: smlad, smuad, smlsd, smusd, smlald, smlsld, smmul, smmla and smmls.
fn dual_multiply(tx: &mut Tx, a: u32, op: u32, op1: u32) -> bool {
    let rd = (op >> 16) & 0xF;
    let ra = (op >> 12) & 0xF;
    if rd == 15 || (op1 == 0b10100 && ra == 15) {
        return tx.interpret(a, op);
    }
    let m = tx.reg(op & 0xF, a + 8);
    let s = tx.reg((op >> 8) & 0xF, a + 8);
    let bit5 = op & (1 << 5) != 0;
    let subtract = op & (1 << 6) != 0;
    match op1 {
        0b10000 | 0b10100 => {
            // bit 5 swaps the halves of the second operand
            let b = if bit5 { tx.b.ins().rotr_imm(s, 16) } else { s };
            let (x, y) = (half(tx, m, false), half(tx, b, false));
            let low = tx.b.ins().imul(x, y);
            let (x, y) = (half(tx, m, true), half(tx, b, true));
            let high = tx.b.ins().imul(x, y);
            let dual = if subtract { tx.b.ins().isub(low, high) } else { tx.b.ins().iadd(low, high) };
            if op1 == 0b10000 {
                let sum = if ra == 15 {
                    dual
                } else {
                    let addend = tx.r(ra);
                    let addend = tx.b.ins().sextend(I64, addend);
                    tx.b.ins().iadd(dual, addend)
                };
                let value = accumulate(tx, sum);
                tx.set(rd, value);
            } else {
                let (high, low) = (tx.r(rd), tx.r(ra));
                let accumulator = pair(tx, high, low);
                let sum = tx.b.ins().iadd(accumulator, dual);
                let (low, high) = split(tx, sum);
                tx.set(ra, low);
                tx.set(rd, high);
            }
        }
        // the top of a full 64 bit product, bit 5 rounding it
        0b10101 => {
            let (x, y) = (tx.b.ins().sextend(I64, m), tx.b.ins().sextend(I64, s));
            let product = tx.b.ins().imul(x, y);
            let accumulator = if ra == 15 {
                tx.b.ins().iconst(I64, 0)
            } else {
                let addend = tx.r(ra);
                let addend = tx.b.ins().uextend(I64, addend);
                tx.b.ins().ishl_imm(addend, 32)
            };
            let mut value =
                if subtract { tx.b.ins().isub(accumulator, product) } else { tx.b.ins().iadd(accumulator, product) };
            if bit5 {
                value = tx.b.ins().iadd_imm(value, 0x8000_0000);
            }
            let (_, high) = split(tx, value);
            tx.set(rd, high);
        }
        _ => return tx.interpret(a, op),
    }
    true
}

/// FableOne: The cond 0xF space.
fn unconditional(tx: &mut Tx, a: u32, op: u32) -> bool {
    if op & 0xFE00_0000 == 0xFA00_0000 {
        // blx to Thumb
        let offset = (sign_extend_24(op & 0x00FF_FFFF) << 2) | (((op >> 24) & 1) << 1);
        return tx.call(a + 4, (a + 8).wrapping_add(offset) & !1, true);
    }
    if op & 0xFFF0_00F0 == 0xF570_0010 {
        // clrex
        let zero = tx.c32(0);
        tx.store_byte(zero, layout::EXCLUSIVE);
        return true;
    }
    if matches!((op >> 25) & 7, 0b010 | 0b011) {
        // pld and the barriers do nothing here
        return true;
    }
    tx.interpret(a, op)
}
