//! FableOne: Turns one discovered guest function into Cranelift IR.
//!
//! The shape of the result follows what 3dsrecomp's C generator writes, so the
//! two can be run against the same host: a function takes the `Context`, can
//! be entered at any of its labels through `r[15]`, charges the budget one
//! block at a time, calls other guest functions directly, and hands anything
//! it cannot follow back to the host.
//!
//! Registers, flags and the budget live in SSA variables while the function
//! runs. They are written back to the context before anything else can look
//! at it (a call, the interpreter, leaving) and read again afterwards.

use std::collections::{BTreeMap, HashMap};

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{F32, F64, I16, I32, I64, I8};
use cranelift_codegen::ir::{
    self, AbiParam, Block, BlockArg, ExtFuncData, ExternalName, FuncRef, Inst, InstBuilder, MemFlagsData, SigRef,
    Signature, Type, UserExternalName, UserFuncName, Value,
};
use cranelift_codegen::isa::{CallConv, TargetFrontendConfig};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Switch, Variable};
use recomp3ds::discover::{Function, Mode, Program};

/// FableOne: Where the fields of `recomp_abi::Context` and `Host` are. A test holds
/// these to the Rust definitions.
pub(crate) mod layout {
    pub const R: i32 = 0;
    pub const N: i32 = 64;
    pub const Q: i32 = 68;
    pub const THUMB: i32 = 69;
    pub const GE: i32 = 70;
    pub const EXCLUSIVE: i32 = 71;
    pub const BUDGET: i32 = 72;
    pub const EXIT: i32 = 76;
    pub const SVC: i32 = 80;
    pub const DEPTH: i32 = 84;
    pub const EXCLUSIVE_ADDRESS: i32 = 88;
    pub const TLS: i32 = 92;
    pub const READ_PAGES: i32 = 96;
    pub const WRITE_PAGES: i32 = 104;
    pub const VFP: i32 = 112;
    pub const FPSCR: i32 = 120;
    pub const HOST: i32 = 128;

    pub const HOST_READ: [i32; 3] = [0, 8, 16];
    pub const HOST_WRITE: [i32; 3] = [24, 32, 40];
    pub const HOST_INTERPRET: i32 = 48;
    pub const HOST_LOOKUP: i32 = 56;
}

pub(crate) const EXIT_SVC: u32 = 1;
pub(crate) const EXIT_BUDGET: u32 = 2;
pub(crate) const EXIT_UNWIND: u32 = 3;
const DEPTH_LIMIT: u32 = 2048;

/// FableOne: The image's first function, which runs whatever the host has for `r[15]`.
pub(crate) const LOOKUP_CALL: u32 = 0;

/// FableOne: The variables a function keeps: r0 to r14, the four flags, the budget.
const VARS: usize = 20;
pub(crate) const VAR_N: usize = 15;
pub(crate) const VAR_Z: usize = 16;
pub(crate) const VAR_C: usize = 17;
pub(crate) const VAR_V: usize = 18;
const VAR_BUDGET: usize = 19;

/// FableOne: What a function is translated against.
pub(crate) struct Env<'a> {
    pub program: &'a Program,
    /// FableOne: The image function that runs each guest function, by entry with bit 0
    /// set for Thumb.
    pub functions: &'a BTreeMap<u32, u32>,
    pub call_conv: CallConv,
    pub frontend: TargetFrontendConfig,
}

pub(crate) struct Translated {
    pub func: ir::Function,
    /// FableOne: The instructions left to the interpreter, which can end the code's
    /// run, so the host has to be able to come back in right after them.
    pub interpreted: Vec<u32>,
}

/// FableOne: Which variables hold something the context does not have yet.
#[derive(Clone, Copy)]
pub(crate) struct Dirty {
    known: bool,
    mask: u32,
}

impl Dirty {
    const UNKNOWN: Dirty = Dirty { known: false, mask: 0 };
    const CLEAN: Dirty = Dirty { known: true, mask: 0 };

    pub(crate) fn merge(self, other: Dirty) -> Dirty {
        Dirty { known: self.known && other.known, mask: self.mask | other.mask }
    }
}

/// FableOne: Where a load of several words puts each of them.
#[derive(Clone, Copy)]
pub(crate) enum Slot {
    Reg(u32),
    Tmp(Variable),
    /// FableOne: A word of the VFP registers.
    Vfp(u32),
}

pub(crate) enum Callee {
    Function(u32),
    Lookup,
}

pub(crate) struct Tx<'a, 'b> {
    pub b: FunctionBuilder<'b>,
    pub env: &'a Env<'a>,
    pub thumb: bool,
    pub labels: BTreeMap<u32, Block>,
    pub ctx: Value,
    vars: [Variable; VARS],
    read_pages: Variable,
    write_pages: Variable,
    vfp: Variable,
    fpscr: Variable,
    target: Variable,
    resume: Variable,
    dispatch: Block,
    out_of_budget: Block,
    plain_return: Option<Block>,
    /// FableOne: Whether the block being written still takes instructions.
    pub open: bool,
    written: u32,
    pub dirty: Dirty,
    stores: Vec<(Inst, usize)>,
    code_sig: SigRef,
    read_sigs: [Option<SigRef>; 3],
    write_sigs: [Option<SigRef>; 3],
    interpret_sig: Option<SigRef>,
    callees: HashMap<u32, FuncRef>,
    pub interpreted: Vec<u32>,
}

fn flags() -> MemFlagsData {
    MemFlagsData::trusted()
}

/// FableOne: Guest memory reached through a page pointer, which is mapped but can sit
/// at any alignment.
fn guest() -> MemFlagsData {
    MemFlagsData::new().with_notrap()
}

pub(crate) fn code_signature(call_conv: CallConv) -> Signature {
    let mut signature = Signature::new(call_conv);
    signature.params.push(AbiParam::new(I64));
    // FableOne: recomp-abi's Code returns a u32 since ABI 8: the pc it wrote,
    // or STOPPED. Hosts go by `exit` and the context, never by this value,
    // but the type has to match what they call.
    signature.returns.push(AbiParam::new(I32));
    signature
}

/// FableOne: recomp_abi::STOPPED, what code returns when it did not return
/// to a caller with a pc.
pub(crate) const STOPPED: u32 = u32::MAX;

/// FableOne: The function every image starts with: runs the code the host finds for
/// `r[15]`, or leaves for the host to carry on when there is none.
pub(crate) fn lookup_call(env: &Env, fctx: &mut FunctionBuilderContext) -> ir::Function {
    let mut func = ir::Function::with_name_signature(UserFuncName::user(0, LOOKUP_CALL), code_signature(env.call_conv));
    let mut b = FunctionBuilder::new(&mut func, fctx);
    let entry = b.create_block();
    b.append_block_params_for_function_params(entry);
    b.switch_to_block(entry);
    let ctx = b.block_params(entry)[0];
    let mut lookup_sig = Signature::new(env.call_conv);
    lookup_sig.params.extend([AbiParam::new(I64), AbiParam::new(I32)]);
    lookup_sig.returns.push(AbiParam::new(I64));
    let lookup_sig = b.import_signature(lookup_sig);
    let code_sig = b.import_signature(code_signature(env.call_conv));
    let host = b.ins().load(I64, flags(), ctx, layout::HOST);
    let lookup = b.ins().load(I64, flags(), host, layout::HOST_LOOKUP);
    let pc = b.ins().load(I32, flags(), ctx, layout::R + 60);
    let thumb = b.ins().uload8(I32, flags(), ctx, layout::THUMB);
    let key = b.ins().bor(pc, thumb);
    let call = b.ins().call_indirect(lookup_sig, lookup, &[ctx, key]);
    let code = b.inst_results(call)[0];
    let (found, missing) = (b.create_block(), b.create_block());
    b.ins().brif(code, found, &[], missing, &[]);
    b.switch_to_block(found);
    let call = b.ins().call_indirect(code_sig, code, &[ctx]);
    let result = b.inst_results(call)[0];
    b.ins().return_(&[result]);
    b.switch_to_block(missing);
    b.set_cold_block(missing);
    let unwind = b.ins().iconst(I32, EXIT_UNWIND as i64);
    b.ins().store(flags(), unwind, ctx, layout::EXIT);
    let stopped = b.ins().iconst(I32, STOPPED as i64);
    b.ins().return_(&[stopped]);
    b.seal_all_blocks();
    b.finalize(env.frontend);
    func
}

/// FableOne: Translates the function at `entry`, which the image runs as its function
/// `index`. `function` carries the labels to make enterable.
pub(crate) fn translate(
    env: &Env,
    index: u32,
    entry: u32,
    function: &Function,
    fctx: &mut FunctionBuilderContext,
) -> Translated {
    let mut func = ir::Function::with_name_signature(UserFuncName::user(0, index), code_signature(env.call_conv));
    let thumb = function.mode == Mode::Thumb;
    let (interpreted, stores, written) = {
        let mut b = FunctionBuilder::new(&mut func, fctx);
        let start = b.create_block();
        b.append_block_params_for_function_params(start);
        b.switch_to_block(start);
        let ctx = b.block_params(start)[0];
        let vars: [Variable; VARS] =
            std::array::from_fn(|i| b.declare_var(if (VAR_N..=VAR_V).contains(&i) { I8 } else { I32 }));
        let pointer = [(); 4].map(|_| b.declare_var(I64));
        let (target, resume) = (b.declare_var(I32), b.declare_var(I32));
        let labels: BTreeMap<u32, Block> = function.labels.iter().map(|&label| (label, b.create_block())).collect();
        let (dispatch, out_of_budget) = (b.create_block(), b.create_block());
        let code_sig = b.import_signature(code_signature(env.call_conv));
        let mut tx = Tx {
            b,
            env,
            thumb,
            labels,
            ctx,
            vars,
            read_pages: pointer[0],
            write_pages: pointer[1],
            vfp: pointer[2],
            fpscr: pointer[3],
            target,
            resume,
            dispatch,
            out_of_budget,
            plain_return: None,
            open: true,
            written: 0,
            dirty: Dirty::CLEAN,
            stores: Vec::new(),
            code_sig,
            read_sigs: [None; 3],
            write_sigs: [None; 3],
            interpret_sig: None,
            callees: HashMap::new(),
            interpreted: Vec::new(),
        };
        tx.function(entry, function);
        tx.b.seal_all_blocks();
        tx.b.finalize(env.frontend);
        (tx.interpreted, tx.stores, tx.written)
    };
    // a variable the function never writes still holds what the context
    // does, so putting it back is a store of the same value
    for (inst, var) in stores {
        if written & (1 << var) == 0 {
            func.layout.remove_inst(inst);
        }
    }
    Translated { func, interpreted }
}

impl Tx<'_, '_> {
    fn function(&mut self, entry: u32, function: &Function) {
        // the way in: everything from the context, then straight to the
        // start, which is where callers nearly always want to go
        for pointer in [
            (self.read_pages, layout::READ_PAGES),
            (self.write_pages, layout::WRITE_PAGES),
            (self.vfp, layout::VFP),
            (self.fpscr, layout::FPSCR),
        ] {
            let value = self.b.ins().load(I64, flags(), self.ctx, pointer.1);
            self.b.def_var(pointer.0, value);
        }
        self.sync_in();
        let zero = self.c32(0);
        self.b.def_var(self.resume, zero);
        let target = self.b.ins().load(I32, flags(), self.ctx, layout::R + 60);
        self.b.def_var(self.target, target);
        let at_start = self.b.ins().icmp_imm(IntCC::Equal, target, entry as i64);
        match self.labels.get(&entry) {
            Some(&start) => self.b.ins().brif(at_start, start, &[], self.dispatch, &[]),
            None => self.b.ins().jump(self.dispatch, &[]),
        };

        // somewhere else in the function, or somewhere the host knows
        self.b.switch_to_block(self.dispatch);
        self.dirty = Dirty::UNKNOWN;
        let (own_state, elsewhere) = (self.b.create_block(), self.b.create_block());
        let state = self.b.ins().uload8(I32, flags(), self.ctx, layout::THUMB);
        let same = self.b.ins().icmp_imm(IntCC::Equal, state, self.thumb as i64);
        self.b.ins().brif(same, own_state, &[], elsewhere, &[]);
        self.b.switch_to_block(own_state);
        let mut switch = Switch::new();
        for (&label, &block) in &self.labels {
            switch.set_entry(label as u128, block);
        }
        let target = self.b.use_var(self.target);
        switch.emit(&mut self.b, target, elsewhere);
        self.b.switch_to_block(elsewhere);
        let target = self.b.use_var(self.target);
        self.b.ins().store(flags(), target, self.ctx, layout::R + 60);
        self.open = true;
        self.tail(Callee::Lookup);

        // the budget ran out before a block, the host comes back at resume
        self.b.switch_to_block(self.out_of_budget);
        self.b.set_cold_block(self.out_of_budget);
        self.dirty = Dirty::UNKNOWN;
        self.open = true;
        self.sync_out();
        let resume = self.b.use_var(self.resume);
        self.b.ins().store(flags(), resume, self.ctx, layout::R + 60);
        self.leave(EXIT_BUDGET);

        let instructions = &function.instructions;
        for (i, &address) in instructions.iter().enumerate() {
            if let Some(&block) = self.labels.get(&address) {
                if self.open {
                    self.b.ins().jump(block, &[]);
                }
                self.b.switch_to_block(block);
                self.open = true;
                self.dirty = Dirty::UNKNOWN;
                // the interpreter takes the two halves of a Thumb bl as two
                // steps, and the budget counts what it would
                let run: u32 = std::iter::once(&address)
                    .chain(instructions[i + 1..].iter().take_while(|a| !self.labels.contains_key(a)))
                    .map(|&a| if self.is_pair(a) { 2 } else { 1 })
                    .sum();
                self.charge(address, run);
            } else if !self.open {
                // nothing leads here, it is written all the same
                let dead = self.b.create_block();
                self.b.switch_to_block(dead);
                self.open = true;
                self.dirty = Dirty::UNKNOWN;
            }
            let text = &self.env.program.text;
            let (continues, size) = if self.thumb {
                let op = text.read16(address).unwrap_or(0) as u32;
                let second = text.read16(address + 2).unwrap_or(0) as u32;
                let size = if self.is_pair(address) { 4 } else { 2 };
                (crate::thumb::lower(self, address, op, second), size)
            } else {
                (crate::arm::lower(self, address, text.read32(address).unwrap_or(0)), 4)
            };
            debug_assert_eq!(continues, self.open);
            let next = address + size;
            if continues && instructions.get(i + 1) != Some(&next) {
                self.goto(next);
            }
        }
        if self.open {
            // discovery ends every function on something that leaves it
            let resume = self.c32(entry);
            self.b.def_var(self.resume, resume);
            self.b.ins().jump(self.out_of_budget, &[]);
            self.open = false;
        }
        // the way out every call that stopped shares
        if let Some(block) = self.plain_return.take() {
            self.b.switch_to_block(block);
            let stopped = self.c32(STOPPED);
            self.b.ins().return_(&[stopped]);
        }
    }

    /// FableOne: Whether the instruction at an address is a Thumb bl or blx, which
    /// takes two halfwords.
    fn is_pair(&self, address: u32) -> bool {
        let text = &self.env.program.text;
        let (op, second) = (text.read16(address).unwrap_or(0), text.read16(address + 2).unwrap_or(0));
        self.thumb && op >> 11 == 0b11110 && matches!(second >> 11, 0b11111 | 0b11101)
    }

    /// FableOne: Charges a block's instructions, leaving before the block when they do
    /// not fit in what is left.
    fn charge(&mut self, address: u32, run: u32) {
        let left = self.b.use_var(self.vars[VAR_BUDGET]);
        let after = self.b.ins().iadd_imm(left, -(run as i64));
        let (short, fits) = (self.b.create_block(), self.b.create_block());
        let negative = self.b.ins().icmp_imm(IntCC::SignedLessThan, after, 0);
        self.b.ins().brif(negative, short, &[], fits, &[]);
        self.b.switch_to_block(short);
        self.b.set_cold_block(short);
        let resume = self.c32(address);
        self.b.def_var(self.resume, resume);
        self.b.ins().jump(self.out_of_budget, &[]);
        self.b.switch_to_block(fits);
        self.b.def_var(self.vars[VAR_BUDGET], after);
        self.written |= 1 << VAR_BUDGET;
        self.dirty.mask |= 1 << VAR_BUDGET;
    }

    pub fn c32(&mut self, value: u32) -> Value {
        self.b.ins().iconst(I32, value as i64)
    }

    pub fn c8(&mut self, value: u8) -> Value {
        self.b.ins().iconst(I8, value as i64)
    }

    /// FableOne: A register as an instruction reads it, where r15 is the address the
    /// pipeline gives it.
    pub fn reg(&mut self, register: u32, pc: u32) -> Value {
        if register == 15 {
            self.c32(pc)
        } else {
            self.b.use_var(self.vars[register as usize])
        }
    }

    pub fn r(&mut self, register: u32) -> Value {
        debug_assert!(register < 15);
        self.b.use_var(self.vars[register as usize])
    }

    pub fn set(&mut self, register: u32, value: Value) {
        debug_assert!(register < 15);
        self.set_var(register as usize, value);
    }

    fn set_var(&mut self, var: usize, value: Value) {
        self.b.def_var(self.vars[var], value);
        self.written |= 1 << var;
        self.dirty.mask |= 1 << var;
    }

    pub fn flag(&mut self, var: usize) -> Value {
        self.b.use_var(self.vars[var])
    }

    /// FableOne: Sets a flag from a value that is 0 or 1.
    pub fn set_flag(&mut self, var: usize, value: Value) {
        let value = match self.b.func.dfg.value_type(value) {
            I8 => value,
            _ => self.b.ins().ireduce(I8, value),
        };
        self.set_var(var, value);
    }

    pub fn set_nz(&mut self, result: Value) {
        let n = self.b.ins().ushr_imm(result, 31);
        self.set_flag(VAR_N, n);
        let z = self.b.ins().icmp_imm(IntCC::Equal, result, 0);
        self.set_flag(VAR_Z, z);
    }

    /// FableOne: The top bit of a word as a flag.
    pub fn top(&mut self, value: Value) -> Value {
        let bit = self.b.ins().ushr_imm(value, 31);
        self.b.ins().ireduce(I8, bit)
    }

    /// FableOne: n, z, c and v after r = a + b.
    pub fn add_flags(&mut self, a: Value, b: Value, r: Value) {
        self.set_nz(r);
        let c = self.b.ins().icmp(IntCC::UnsignedLessThan, r, a);
        self.set_flag(VAR_C, c);
        let (x, y) = (self.b.ins().bxor(a, r), self.b.ins().bxor(b, r));
        let both = self.b.ins().band(x, y);
        let v = self.top(both);
        self.set_flag(VAR_V, v);
    }

    /// FableOne: n, z, c and v after r = a - b.
    pub fn sub_flags(&mut self, a: Value, b: Value, r: Value) {
        self.set_nz(r);
        let c = self.b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, a, b);
        self.set_flag(VAR_C, c);
        let (x, y) = (self.b.ins().bxor(a, b), self.b.ins().bxor(a, r));
        let both = self.b.ins().band(x, y);
        let v = self.top(both);
        self.set_flag(VAR_V, v);
    }

    /// FableOne: a + b + carry, with the flags when asked.
    pub fn add_with_carry(&mut self, a: Value, b: Value, set_flags: bool) -> Value {
        let carry = self.flag(VAR_C);
        let carry = self.b.ins().uextend(I32, carry);
        let sum = self.b.ins().iadd(a, b);
        let r = self.b.ins().iadd(sum, carry);
        if set_flags {
            self.set_nz(r);
            let (wide_a, wide_b) = (self.b.ins().uextend(I64, a), self.b.ins().uextend(I64, b));
            let wide_c = self.b.ins().uextend(I64, carry);
            let wide = self.b.ins().iadd(wide_a, wide_b);
            let wide = self.b.ins().iadd(wide, wide_c);
            let out = self.b.ins().ushr_imm(wide, 32);
            let out = self.b.ins().ireduce(I8, out);
            self.set_flag(VAR_C, out);
            let (x, y) = (self.b.ins().bxor(a, r), self.b.ins().bxor(b, r));
            let both = self.b.ins().band(x, y);
            let v = self.top(both);
            self.set_flag(VAR_V, v);
        }
        r
    }

    /// FableOne: a - b - !carry, with the flags when asked.
    pub fn subtract_with_carry(&mut self, a: Value, b: Value, set_flags: bool) -> Value {
        let carry = self.flag(VAR_C);
        let borrow = self.b.ins().bxor_imm(carry, 1);
        let borrow = self.b.ins().uextend(I32, borrow);
        let difference = self.b.ins().isub(a, b);
        let r = self.b.ins().isub(difference, borrow);
        if set_flags {
            self.set_nz(r);
            let (wide_a, wide_b) = (self.b.ins().uextend(I64, a), self.b.ins().uextend(I64, b));
            let wide_borrow = self.b.ins().uextend(I64, borrow);
            let taken = self.b.ins().iadd(wide_b, wide_borrow);
            let c = self.b.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, wide_a, taken);
            self.set_flag(VAR_C, c);
            let (x, y) = (self.b.ins().bxor(a, b), self.b.ins().bxor(a, r));
            let both = self.b.ins().band(x, y);
            let v = self.top(both);
            self.set_flag(VAR_V, v);
        }
        r
    }

    /// FableOne: Whether a condition holds, 0 to 13.
    pub fn condition(&mut self, condition: u32) -> Value {
        let (n, z, c, v) = (self.flag(VAR_N), self.flag(VAR_Z), self.flag(VAR_C), self.flag(VAR_V));
        let holds = match condition >> 1 {
            0 => z,
            1 => c,
            2 => n,
            3 => v,
            4 => {
                let clear = self.b.ins().bxor_imm(z, 1);
                self.b.ins().band(c, clear)
            }
            5 => self.b.ins().icmp(IntCC::Equal, n, v),
            _ => {
                let same = self.b.ins().icmp(IntCC::Equal, n, v);
                let clear = self.b.ins().bxor_imm(z, 1);
                self.b.ins().band(clear, same)
            }
        };
        if condition & 1 != 0 {
            self.b.ins().bxor_imm(holds, 1)
        } else {
            holds
        }
    }

    /// FableOne: Runs `body` only when the condition holds. Whatever comes after is
    /// reached either way.
    pub fn when(&mut self, condition: u32, body: impl FnOnce(&mut Self) -> bool) {
        let holds = self.condition(condition);
        let (then, after) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(holds, then, &[], after, &[]);
        self.b.switch_to_block(then);
        let before = self.dirty;
        if body(self) {
            self.b.ins().jump(after, &[]);
            self.dirty = before.merge(self.dirty);
        } else {
            self.dirty = before;
        }
        self.b.switch_to_block(after);
        self.open = true;
    }

    // the context

    pub fn load_field(&mut self, ty: Type, offset: i32) -> Value {
        self.b.ins().load(ty, flags(), self.ctx, offset)
    }

    pub fn load_byte(&mut self, offset: i32) -> Value {
        self.b.ins().uload8(I32, flags(), self.ctx, offset)
    }

    pub fn store_field(&mut self, value: Value, offset: i32) {
        self.b.ins().store(flags(), value, self.ctx, offset);
    }

    pub fn store_byte(&mut self, value: Value, offset: i32) {
        self.b.ins().istore8(flags(), value, self.ctx, offset);
    }

    /// FableOne: Sets q when `overflowed` is not zero.
    pub fn accumulate_q(&mut self, overflowed: Value) {
        let q = self.load_byte(layout::Q);
        let overflowed = match self.b.func.dfg.value_type(overflowed) {
            I32 => overflowed,
            _ => self.b.ins().uextend(I32, overflowed),
        };
        let q = self.b.ins().bor(q, overflowed);
        self.store_byte(q, layout::Q);
    }

    fn sync_out(&mut self) {
        for var in 0..VARS {
            if self.dirty.known && self.dirty.mask & (1 << var) == 0 {
                continue;
            }
            let value = self.b.use_var(self.vars[var]);
            let offset = match var {
                VAR_BUDGET => layout::BUDGET,
                VAR_N..=VAR_V => layout::N + (var - VAR_N) as i32,
                _ => layout::R + 4 * var as i32,
            };
            let inst = self.b.ins().store(flags(), value, self.ctx, offset);
            self.stores.push((inst, var));
        }
        self.dirty = Dirty::CLEAN;
    }

    fn sync_in(&mut self) {
        for var in 0..VARS {
            let value = match var {
                VAR_BUDGET => self.load_field(I32, layout::BUDGET),
                VAR_N..=VAR_V => self.load_field(I8, layout::N + (var - VAR_N) as i32),
                _ => self.load_field(I32, layout::R + 4 * var as i32),
            };
            self.b.def_var(self.vars[var], value);
        }
        self.dirty = Dirty::CLEAN;
    }

    // leaving

    /// FableOne: Leaves with a reason, the context already complete.
    fn leave(&mut self, exit: u32) {
        let exit = self.c32(exit);
        self.store_field(exit, layout::EXIT);
        let stopped = self.c32(STOPPED);
        self.b.ins().return_(&[stopped]);
        self.open = false;
    }

    /// FableOne: Leaves for the caller with `r[15]` set.
    pub fn ret(&mut self, pc: Value) {
        self.sync_out();
        self.store_field(pc, layout::R + 60);
        self.b.ins().return_(&[pc]);
        self.open = false;
    }

    /// FableOne: Splits an address into the state bit 0 asks for and where to go.
    fn exchange(&mut self, value: Value) -> Value {
        let state = self.b.ins().band_imm(value, 1);
        self.store_byte(state, layout::THUMB);
        let (to_thumb, to_arm) = (self.b.ins().band_imm(value, !1), self.b.ins().band_imm(value, !3));
        self.b.ins().select(state, to_thumb, to_arm)
    }

    /// FableOne: A return that may switch state.
    pub fn ret_exchange(&mut self, value: Value) {
        let pc = self.exchange(value);
        self.ret(pc);
    }

    /// FableOne: A jump that may switch state.
    pub fn jump_exchange(&mut self, value: Value) {
        let pc = self.exchange(value);
        self.goto_value(pc);
    }

    /// FableOne: Carries on at an address worked out while running, in the function if
    /// it is one of its labels.
    pub fn goto_value(&mut self, target: Value) {
        self.b.def_var(self.target, target);
        self.b.ins().jump(self.dispatch, &[]);
        self.open = false;
    }

    pub fn goto(&mut self, target: u32) {
        let target = self.c32(target);
        self.goto_value(target);
    }

    pub fn svc(&mut self, next: u32, number: u32) {
        self.sync_out();
        let (next, number) = (self.c32(next), self.c32(number));
        self.store_field(next, layout::R + 60);
        self.store_field(number, layout::SVC);
        self.leave(EXIT_SVC);
    }

    fn plain_return(&mut self) -> Block {
        if let Some(block) = self.plain_return {
            return block;
        }
        // filled in once everything else is written
        let block = self.b.create_block();
        self.b.set_cold_block(block);
        self.plain_return = Some(block);
        block
    }

    fn callee(&mut self, callee: &Callee) -> FuncRef {
        let index = match callee {
            Callee::Function(index) => *index,
            Callee::Lookup => LOOKUP_CALL,
        };
        if let Some(&func) = self.callees.get(&index) {
            return func;
        }
        let name = self.b.func.declare_imported_user_function(UserExternalName { namespace: 0, index });
        let func = self.b.import_function(ExtFuncData {
            name: ExternalName::user(name),
            signature: self.code_sig,
            colocated: true,
            patchable: false,
        });
        self.callees.insert(index, func);
        func
    }

    /// FableOne: Goes one guest call deeper and runs the callee. Past the limit the
    /// host takes over from `r[15]` instead.
    fn enter(&mut self, callee: &Callee) -> Value {
        self.sync_out();
        let depth = self.load_field(I32, layout::DEPTH);
        let deeper = self.b.ins().iadd_imm(depth, 1);
        let (too_deep, fine) = (self.b.create_block(), self.b.create_block());
        let over = self.b.ins().icmp_imm(IntCC::UnsignedGreaterThan, deeper, DEPTH_LIMIT as i64);
        self.b.ins().brif(over, too_deep, &[], fine, &[]);
        self.b.switch_to_block(too_deep);
        self.b.set_cold_block(too_deep);
        self.leave(EXIT_UNWIND);
        self.b.switch_to_block(fine);
        self.open = true;
        self.store_field(deeper, layout::DEPTH);
        let func = self.callee(callee);
        self.b.ins().call(func, &[self.ctx]);
        self.store_field(depth, layout::DEPTH);
        depth
    }

    /// FableOne: A guest call, leaving the caller too when the host has to take over.
    pub fn call_code(&mut self, callee: Callee) {
        self.enter(&callee);
        let exit = self.load_field(I32, layout::EXIT);
        let (out, back) = (self.plain_return(), self.b.create_block());
        self.b.ins().brif(exit, out, &[], back, &[]);
        self.b.switch_to_block(back);
        self.sync_in();
    }

    /// FableOne: Runs the callee and returns to the caller with whatever it left.
    pub fn tail(&mut self, callee: Callee) {
        self.enter(&callee);
        let stopped = self.c32(STOPPED);
        self.b.ins().return_(&[stopped]);
        self.open = false;
    }

    /// FableOne: After a call, anything but a plain return to the next instruction
    /// goes through dispatch.
    pub fn returned(&mut self, address: u32) {
        let pc = self.load_field(I32, layout::R + 60);
        let state = self.load_byte(layout::THUMB);
        let here = self.b.ins().icmp_imm(IntCC::Equal, pc, address as i64);
        let same = self.b.ins().icmp_imm(IntCC::Equal, state, self.thumb as i64);
        let plain = self.b.ins().band(here, same);
        let (carry_on, elsewhere) = (self.b.create_block(), self.b.create_block());
        self.b.ins().brif(plain, carry_on, &[], elsewhere, &[]);
        self.b.switch_to_block(elsewhere);
        self.b.set_cold_block(elsewhere);
        self.goto_value(pc);
        self.b.switch_to_block(carry_on);
        self.open = true;
    }

    /// FableOne: The image function that runs the guest function at target.
    pub fn function_at(&self, target: u32, thumb: bool) -> Option<u32> {
        self.env.functions.get(&(target | thumb as u32)).copied()
    }

    /// FableOne: A call, with link the return address as lr holds it, bit 0 set when
    /// the caller is Thumb.
    pub fn call(&mut self, link: u32, target: u32, thumb: bool) -> bool {
        let lr = self.c32(link);
        self.set(14, lr);
        let pc = self.c32(target);
        self.store_field(pc, layout::R + 60);
        if thumb != self.thumb {
            let state = self.c32(thumb as u32);
            self.store_byte(state, layout::THUMB);
        }
        let callee = self.function_at(target, thumb).map_or(Callee::Lookup, Callee::Function);
        self.call_code(callee);
        self.returned(link & !1);
        true
    }

    /// FableOne: A call through a register, which may switch state.
    pub fn call_register(&mut self, value: Value, link: u32) -> bool {
        let lr = self.c32(link);
        self.set(14, lr);
        let pc = self.exchange(value);
        self.store_field(pc, layout::R + 60);
        self.call_code(Callee::Lookup);
        self.returned(link & !1);
        true
    }

    /// FableOne: A branch without link, to a label of this function if it is one.
    pub fn jump(&mut self, target: u32, thumb: bool) -> bool {
        if let Some(&block) = self.labels.get(&target) {
            self.b.ins().jump(block, &[]);
            self.open = false;
        } else if let Some(function) = self.function_at(target, thumb) {
            let pc = self.c32(target);
            self.store_field(pc, layout::R + 60);
            self.tail(Callee::Function(function));
        } else {
            self.goto(target);
        }
        false
    }

    /// FableOne: Hands one instruction to the host's interpreter.
    pub fn interpret(&mut self, address: u32, opcode: u32) -> bool {
        self.interpreted.push(address);
        self.interpret_quietly(address, opcode);
        true
    }

    /// FableOne: The same for an instruction that only sometimes needs it, which the
    /// host does not have to be able to come back in after.
    pub fn interpret_quietly(&mut self, address: u32, opcode: u32) {
        self.sync_out();
        let sig = match self.interpret_sig {
            Some(sig) => sig,
            None => {
                let mut signature = Signature::new(self.env.call_conv);
                signature.params.extend([AbiParam::new(I64), AbiParam::new(I32), AbiParam::new(I32)]);
                *self.interpret_sig.insert(self.b.import_signature(signature))
            }
        };
        let host = self.load_field(I64, layout::HOST);
        let interpret = self.b.ins().load(I64, flags(), host, layout::HOST_INTERPRET);
        let (address, opcode) = (self.c32(address), self.c32(opcode));
        self.b.ins().call_indirect(sig, interpret, &[self.ctx, address, opcode]);
        let exit = self.load_field(I32, layout::EXIT);
        let (out, back) = (self.plain_return(), self.b.create_block());
        self.b.ins().brif(exit, out, &[], back, &[]);
        self.b.switch_to_block(back);
        self.sync_in();
    }

    // guest memory

    /// FableOne: The page an address is on, null when the host handles it, and the
    /// address's offset in it.
    fn page(&mut self, write: bool, address: Value) -> (Value, Value) {
        let pages = self.b.use_var(if write { self.write_pages } else { self.read_pages });
        let index = self.b.ins().ushr_imm(address, 12);
        let index = self.b.ins().uextend(I64, index);
        let scaled = self.b.ins().ishl_imm(index, 3);
        let slot = self.b.ins().iadd(pages, scaled);
        let page = self.b.ins().load(I64, flags(), slot, 0);
        let offset = self.b.ins().band_imm(address, 0xFFF);
        (page, offset)
    }

    /// FableOne: Whether an access of `bytes` at `offset` of `page` goes straight to
    /// the page, and the host address when it does.
    fn direct(&mut self, page: Value, offset: Value, bytes: u32) -> (Value, Value) {
        let mapped = self.b.ins().icmp_imm(IntCC::NotEqual, page, 0);
        let direct = if bytes == 1 {
            mapped
        } else {
            let inside = self.b.ins().icmp_imm(IntCC::UnsignedLessThanOrEqual, offset, (0x1000 - bytes) as i64);
            self.b.ins().band(mapped, inside)
        };
        let offset = self.b.ins().uextend(I64, offset);
        (direct, self.b.ins().iadd(page, offset))
    }

    fn host_callback(&mut self, write: bool, log2: usize) -> (SigRef, Value) {
        let narrow = [I8, I16, I32][log2];
        let cache = if write { &mut self.write_sigs } else { &mut self.read_sigs };
        let sig = match cache[log2] {
            Some(sig) => sig,
            None => {
                let mut signature = Signature::new(self.env.call_conv);
                signature.params.extend([AbiParam::new(I64), AbiParam::new(I32)]);
                if write {
                    signature.params.push(AbiParam::new(narrow).uext());
                } else {
                    signature.returns.push(AbiParam::new(narrow).uext());
                }
                let sig = self.b.import_signature(signature);
                if write {
                    self.write_sigs[log2] = Some(sig)
                } else {
                    self.read_sigs[log2] = Some(sig)
                };
                sig
            }
        };
        let host = self.load_field(I64, layout::HOST);
        let offset = if write { layout::HOST_WRITE[log2] } else { layout::HOST_READ[log2] };
        (sig, self.b.ins().load(I64, flags(), host, offset))
    }

    /// FableOne: Reads 1, 2 or 4 bytes, zero extended.
    pub fn read(&mut self, address: Value, bytes: u32) -> Value {
        let log2 = bytes.trailing_zeros() as usize;
        let (page, offset) = self.page(false, address);
        let (direct, at) = self.direct(page, offset, bytes);
        let (fast, slow, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.append_block_param(done, I32);
        self.b.ins().brif(direct, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        let value = match bytes {
            1 => self.b.ins().uload8(I32, guest(), at, 0),
            2 => self.b.ins().uload16(I32, guest(), at, 0),
            _ => self.b.ins().load(I32, guest(), at, 0),
        };
        self.b.ins().jump(done, &[BlockArg::Value(value)]);
        self.b.switch_to_block(slow);
        self.b.set_cold_block(slow);
        let (sig, callback) = self.host_callback(false, log2);
        let call = self.b.ins().call_indirect(sig, callback, &[self.ctx, address]);
        let value = self.b.inst_results(call)[0];
        let value = if bytes == 4 { value } else { self.b.ins().uextend(I32, value) };
        self.b.ins().jump(done, &[BlockArg::Value(value)]);
        self.b.switch_to_block(done);
        self.b.block_params(done)[0]
    }

    pub fn read32(&mut self, address: Value) -> Value {
        self.read(address, 4)
    }

    /// FableOne: Writes the low 1, 2 or 4 bytes of a word.
    pub fn write(&mut self, address: Value, value: Value, bytes: u32) {
        let log2 = bytes.trailing_zeros() as usize;
        let (page, offset) = self.page(true, address);
        let (direct, at) = self.direct(page, offset, bytes);
        let (fast, slow, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.ins().brif(direct, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        match bytes {
            1 => self.b.ins().istore8(guest(), value, at, 0),
            2 => self.b.ins().istore16(guest(), value, at, 0),
            _ => self.b.ins().store(guest(), value, at, 0),
        };
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(slow);
        self.b.set_cold_block(slow);
        let (sig, callback) = self.host_callback(true, log2);
        let narrow = match bytes {
            1 => self.b.ins().ireduce(I8, value),
            2 => self.b.ins().ireduce(I16, value),
            _ => value,
        };
        self.b.ins().call_indirect(sig, callback, &[self.ctx, address, narrow]);
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
    }

    pub fn write32(&mut self, address: Value, value: Value) {
        self.write(address, value, 4);
    }

    fn put(&mut self, slot: Slot, value: Value) {
        match slot {
            Slot::Reg(register) => self.set(register, value),
            Slot::Tmp(variable) => self.b.def_var(variable, value),
            Slot::Vfp(word) => self.set_vfp_word(word, value),
        }
    }

    /// FableOne: A fresh word that can be set on several paths.
    pub fn temporary(&mut self) -> Variable {
        let variable = self.b.declare_var(I32);
        let zero = self.c32(0);
        self.b.def_var(variable, zero);
        variable
    }

    pub fn temporary_value(&mut self, variable: Variable) -> Value {
        self.b.use_var(variable)
    }

    /// FableOne: The words a load multiple moves, from p up. They nearly always lie on
    /// one page the code reaches directly, which one check covers.
    pub fn load_words(&mut self, p: Value, slots: &[Slot]) {
        if let [slot] = slots {
            let value = self.read32(p);
            self.put(*slot, value);
            return;
        }
        let (page, offset) = self.page(false, p);
        let (direct, at) = self.direct(page, offset, slots.len() as u32 * 4);
        let (fast, slow, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.ins().brif(direct, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        for (i, &slot) in slots.iter().enumerate() {
            let value = self.b.ins().load(I32, guest(), at, i as i32 * 4);
            self.put(slot, value);
        }
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(slow);
        self.b.set_cold_block(slow);
        for (i, &slot) in slots.iter().enumerate() {
            let address = self.b.ins().iadd_imm(p, i as i64 * 4);
            let value = self.read32(address);
            self.put(slot, value);
        }
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
    }

    /// FableOne: The same for a store multiple.
    pub fn store_words(&mut self, p: Value, values: &[Value]) {
        if let [value] = values {
            self.write32(p, *value);
            return;
        }
        let (page, offset) = self.page(true, p);
        let (direct, at) = self.direct(page, offset, values.len() as u32 * 4);
        let (fast, slow, done) = (self.b.create_block(), self.b.create_block(), self.b.create_block());
        self.b.ins().brif(direct, fast, &[], slow, &[]);
        self.b.switch_to_block(fast);
        for (i, &value) in values.iter().enumerate() {
            self.b.ins().store(guest(), value, at, i as i32 * 4);
        }
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(slow);
        self.b.set_cold_block(slow);
        for (i, &value) in values.iter().enumerate() {
            let address = self.b.ins().iadd_imm(p, i as i64 * 4);
            self.write32(address, value);
        }
        self.b.ins().jump(done, &[]);
        self.b.switch_to_block(done);
    }

    // the VFP registers, which stay in the context

    pub fn vfp_word(&mut self, word: u32) -> Value {
        let registers = self.b.use_var(self.vfp);
        self.b.ins().load(I32, flags(), registers, (word & 31) as i32 * 4)
    }

    pub fn set_vfp_word(&mut self, word: u32, value: Value) {
        let registers = self.b.use_var(self.vfp);
        self.b.ins().store(flags(), value, registers, (word & 31) as i32 * 4);
    }

    /// FableOne: A single, or the double held in the two singles at 2N.
    pub fn vfp_get(&mut self, double: bool, register: u32) -> Value {
        let registers = self.b.use_var(self.vfp);
        if double {
            self.b.ins().load(F64, flags(), registers, (register & 15) as i32 * 8)
        } else {
            self.b.ins().load(F32, flags(), registers, (register & 31) as i32 * 4)
        }
    }

    /// FableOne: Stores a result, a subnormal flushed to zero when the guest asked.
    pub fn vfp_set(&mut self, double: bool, register: u32, value: Value) {
        let registers = self.b.use_var(self.vfp);
        let fpscr = self.fpscr_value();
        let asked = self.b.ins().band_imm(fpscr, 1 << 24);
        let asked = self.b.ins().icmp_imm(IntCC::NotEqual, asked, 0);
        if double {
            let bits = self.b.ins().bitcast(I64, MemFlagsData::new(), value);
            let exponent = self.b.ins().band_imm(bits, 0x7FF0_0000_0000_0000);
            let tiny = self.b.ins().icmp_imm(IntCC::Equal, exponent, 0);
            let flush = self.b.ins().band(asked, tiny);
            let sign = self.b.ins().band_imm(bits, i64::MIN);
            let bits = self.b.ins().select(flush, sign, bits);
            self.b.ins().store(flags(), bits, registers, (register & 15) as i32 * 8);
        } else {
            let bits = self.b.ins().bitcast(I32, MemFlagsData::new(), value);
            let exponent = self.b.ins().band_imm(bits, 0x7F80_0000);
            let tiny = self.b.ins().icmp_imm(IntCC::Equal, exponent, 0);
            let flush = self.b.ins().band(asked, tiny);
            let sign = self.b.ins().band_imm(bits, 0x8000_0000u32 as i64);
            let bits = self.b.ins().select(flush, sign, bits);
            self.b.ins().store(flags(), bits, registers, (register & 31) as i32 * 4);
        }
    }

    pub fn fpscr_value(&mut self) -> Value {
        let fpscr = self.b.use_var(self.fpscr);
        self.b.ins().load(I32, flags(), fpscr, 0)
    }

    pub fn set_fpscr(&mut self, value: Value) {
        let fpscr = self.b.use_var(self.fpscr);
        self.b.ins().store(flags(), value, fpscr, 0);
    }
}
