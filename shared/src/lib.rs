use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::collections::HashMap;

// Maximum number of registers we will transmit (architecture dependent upper bound)
pub const MAX_REGS: usize = 128;
// Maximum size in bytes for a single register value
// x86_64: GPR=8, XMM=16, ST(x87)=10, AVX256=32, AVX512=64
// Set to 16 to fit x86_64 standard registers (covers GPR+XMM)
pub const MAX_REG_VALUE_SIZE: usize = 16;

/// Unified CPU register enumeration covering all architectures
/// Uses enum wrapping for extensibility and code reuse
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CpuRegister {
    X86(X86Register),
    Rv(RiscvRegister),
}

impl CpuRegister {
    /// Try to parse register name from string (case-insensitive)
    /// Attempts to match against all supported architectures
    pub fn from_name(name: &str) -> Option<Self> {
        // Try x86_64 first
        if let Some(reg) = X86Register::from_name(name) {
            return Some(Self::X86(reg));
        }
        // Try RISC-V
        if let Some(reg) = RiscvRegister::from_name(name) {
            return Some(Self::Rv(reg));
        }
        None
    }

    /// Get canonical register name
    pub fn name(&self) -> &'static str {
        match self {
            Self::X86(reg) => reg.name(),
            Self::Rv(reg) => reg.name(),
        }
    }
}

/// x86_64 register enumeration (generated from typical QEMU order)
/// Provides type-safe register access with O(1) integer hashing
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum X86Register {
    // General purpose registers
    Rax, Rbx, Rcx, Rdx,
    Rsi, Rdi, Rbp, Rsp,
    R8, R9, R10, R11,
    R12, R13, R14, R15,
    // Segment registers
    Es, Cs, Ss, Ds, Fs, Gs,
    // Control/status registers
    Cr0, Cr2, Cr3, Cr4, Cr8,
    Efer,
    // FPU control
    FpMmxcsr, FpFcw, FpFsw, FpFtw,
    // FPU/MMX registers (ST0-ST7)
    St0, St1, St2, St3,
    St4, St5, St6, St7,
    // SSE registers (XMM0-XMM15)
    Xmm0, Xmm1, Xmm2, Xmm3,
    Xmm4, Xmm5, Xmm6, Xmm7,
    Xmm8, Xmm9, Xmm10, Xmm11,
    Xmm12, Xmm13, Xmm14, Xmm15,
}

impl X86Register {
    /// Try to parse register name from string (case-insensitive)
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            "rax" => Some(Self::Rax), "rbx" => Some(Self::Rbx),
            "rcx" => Some(Self::Rcx), "rdx" => Some(Self::Rdx),
            "rsi" => Some(Self::Rsi), "rdi" => Some(Self::Rdi),
            "rbp" => Some(Self::Rbp), "rsp" => Some(Self::Rsp),
            "r8" => Some(Self::R8), "r9" => Some(Self::R9),
            "r10" => Some(Self::R10), "r11" => Some(Self::R11),
            "r12" => Some(Self::R12), "r13" => Some(Self::R13),
            "r14" => Some(Self::R14), "r15" => Some(Self::R15),
            "es" => Some(Self::Es), "cs" => Some(Self::Cs),
            "ss" => Some(Self::Ss), "ds" => Some(Self::Ds),
            "fs" => Some(Self::Fs), "gs" => Some(Self::Gs),
            "cr0" => Some(Self::Cr0), "cr2" => Some(Self::Cr2),
            "cr3" => Some(Self::Cr3), "cr4" => Some(Self::Cr4),
            "cr8" => Some(Self::Cr8), "efer" => Some(Self::Efer),
            "fp_mmxcsr" => Some(Self::FpMmxcsr), "fp_fcw" => Some(Self::FpFcw),
            "fp_fsw" => Some(Self::FpFsw), "fp_ftw" => Some(Self::FpFtw),
            "st0" => Some(Self::St0), "st1" => Some(Self::St1),
            "st2" => Some(Self::St2), "st3" => Some(Self::St3),
            "st4" => Some(Self::St4), "st5" => Some(Self::St5),
            "st6" => Some(Self::St6), "st7" => Some(Self::St7),
            "xmm0" => Some(Self::Xmm0), "xmm1" => Some(Self::Xmm1),
            "xmm2" => Some(Self::Xmm2), "xmm3" => Some(Self::Xmm3),
            "xmm4" => Some(Self::Xmm4), "xmm5" => Some(Self::Xmm5),
            "xmm6" => Some(Self::Xmm6), "xmm7" => Some(Self::Xmm7),
            "xmm8" => Some(Self::Xmm8), "xmm9" => Some(Self::Xmm9),
            "xmm10" => Some(Self::Xmm10), "xmm11" => Some(Self::Xmm11),
            "xmm12" => Some(Self::Xmm12), "xmm13" => Some(Self::Xmm13),
            "xmm14" => Some(Self::Xmm14), "xmm15" => Some(Self::Xmm15),
            _ => None,
        }
    }

    /// Get canonical register name
    pub fn name(&self) -> &'static str {
        match self {
            Self::Rax => "rax", Self::Rbx => "rbx",
            Self::Rcx => "rcx", Self::Rdx => "rdx",
            Self::Rsi => "rsi", Self::Rdi => "rdi",
            Self::Rbp => "rbp", Self::Rsp => "rsp",
            Self::R8 => "r8", Self::R9 => "r9",
            Self::R10 => "r10", Self::R11 => "r11",
            Self::R12 => "r12", Self::R13 => "r13",
            Self::R14 => "r14", Self::R15 => "r15",
            Self::Es => "es", Self::Cs => "cs",
            Self::Ss => "ss", Self::Ds => "ds",
            Self::Fs => "fs", Self::Gs => "gs",
            Self::Cr0 => "cr0", Self::Cr2 => "cr2",
            Self::Cr3 => "cr3", Self::Cr4 => "cr4",
            Self::Cr8 => "cr8", Self::Efer => "efer",
            Self::FpMmxcsr => "fp_mmxcsr", Self::FpFcw => "fp_fcw",
            Self::FpFsw => "fp_fsw", Self::FpFtw => "fp_ftw",
            Self::St0 => "st0", Self::St1 => "st1",
            Self::St2 => "st2", Self::St3 => "st3",
            Self::St4 => "st4", Self::St5 => "st5",
            Self::St6 => "st6", Self::St7 => "st7",
            Self::Xmm0 => "xmm0", Self::Xmm1 => "xmm1",
            Self::Xmm2 => "xmm2", Self::Xmm3 => "xmm3",
            Self::Xmm4 => "xmm4", Self::Xmm5 => "xmm5",
            Self::Xmm6 => "xmm6", Self::Xmm7 => "xmm7",
            Self::Xmm8 => "xmm8", Self::Xmm9 => "xmm9",
            Self::Xmm10 => "xmm10", Self::Xmm11 => "xmm11",
            Self::Xmm12 => "xmm12", Self::Xmm13 => "xmm13",
            Self::Xmm14 => "xmm14", Self::Xmm15 => "xmm15",
        }
    }
}


/// RISC-V register enumeration (order matches QEMU TCG dynamic enumeration)
/// Covers RV32/RV64 with F, D, V extensions + CSR
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RiscvRegister {
    // General Purpose Registers (32)
    Zero, Ra, Sp, Gp, Tp,
    T0, T1, T2,
    Fp, S1,
    A0, A1, A2, A3, A4, A5, A6, A7,
    S2, S3, S4, S5, S6, S7, S8, S9, S10, S11,
    T3, T4, T5, T6,
    // Program Counter
    Pc,
    // Floating Point Registers (32) - F/D extensions
    Ft0, Ft1, Ft2, Ft3, Ft4, Ft5, Ft6, Ft7,
    Fs0, Fs1,
    Fa0, Fa1, Fa2, Fa3, Fa4, Fa5, Fa6, Fa7,
    Fs2, Fs3, Fs4, Fs5, Fs6, Fs7, Fs8, Fs9, Fs10, Fs11,
    Ft8, Ft9, Ft10, Ft11,
    // Vector Registers (32) - V extension
    V0, V1, V2, V3, V4, V5, V6, V7,
    V8, V9, V10, V11, V12, V13, V14, V15,
    V16, V17, V18, V19, V20, V21, V22, V23,
    V24, V25, V26, V27, V28, V29, V30, V31,
    // Control and Status Registers (32)
    Priv, Fflags, Frm, Fcsr,
    Vstart, Vxsat, Vxrm, Vcsr,
    Sstatus, Sie, Stvec, Scounteren, Senvcfg, Sscratch, Sepc, Scause, Stval, Sip, Satp,
    Vsstatus, Vsie, Vstvec, Vsscratch, Vsepc, Vscause, Vstval, Vsip, Vsatp,
    Mstatus, Misa, Medeleg,
}

impl RiscvRegister {
    /// Try to parse register name from string (case-insensitive)
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_lowercase().as_str() {
            // GPR
            "zero" => Some(Self::Zero), "ra" => Some(Self::Ra),
            "sp" => Some(Self::Sp), "gp" => Some(Self::Gp), "tp" => Some(Self::Tp),
            "t0" => Some(Self::T0), "t1" => Some(Self::T1), "t2" => Some(Self::T2),
            "fp" | "s0" => Some(Self::Fp), "s1" => Some(Self::S1),
            "a0" => Some(Self::A0), "a1" => Some(Self::A1), "a2" => Some(Self::A2),
            "a3" => Some(Self::A3), "a4" => Some(Self::A4), "a5" => Some(Self::A5),
            "a6" => Some(Self::A6), "a7" => Some(Self::A7),
            "s2" => Some(Self::S2), "s3" => Some(Self::S3), "s4" => Some(Self::S4),
            "s5" => Some(Self::S5), "s6" => Some(Self::S6), "s7" => Some(Self::S7),
            "s8" => Some(Self::S8), "s9" => Some(Self::S9), "s10" => Some(Self::S10),
            "s11" => Some(Self::S11),
            "t3" => Some(Self::T3), "t4" => Some(Self::T4), "t5" => Some(Self::T5),
            "t6" => Some(Self::T6),
            // PC
            "pc" => Some(Self::Pc),
            // FPR
            "ft0" => Some(Self::Ft0), "ft1" => Some(Self::Ft1), "ft2" => Some(Self::Ft2),
            "ft3" => Some(Self::Ft3), "ft4" => Some(Self::Ft4), "ft5" => Some(Self::Ft5),
            "ft6" => Some(Self::Ft6), "ft7" => Some(Self::Ft7),
            "fs0" => Some(Self::Fs0), "fs1" => Some(Self::Fs1),
            "fa0" => Some(Self::Fa0), "fa1" => Some(Self::Fa1), "fa2" => Some(Self::Fa2),
            "fa3" => Some(Self::Fa3), "fa4" => Some(Self::Fa4), "fa5" => Some(Self::Fa5),
            "fa6" => Some(Self::Fa6), "fa7" => Some(Self::Fa7),
            "fs2" => Some(Self::Fs2), "fs3" => Some(Self::Fs3), "fs4" => Some(Self::Fs4),
            "fs5" => Some(Self::Fs5), "fs6" => Some(Self::Fs6), "fs7" => Some(Self::Fs7),
            "fs8" => Some(Self::Fs8), "fs9" => Some(Self::Fs9), "fs10" => Some(Self::Fs10),
            "fs11" => Some(Self::Fs11),
            "ft8" => Some(Self::Ft8), "ft9" => Some(Self::Ft9), "ft10" => Some(Self::Ft10),
            "ft11" => Some(Self::Ft11),
            // VR
            "v0" => Some(Self::V0), "v1" => Some(Self::V1), "v2" => Some(Self::V2),
            "v3" => Some(Self::V3), "v4" => Some(Self::V4), "v5" => Some(Self::V5),
            "v6" => Some(Self::V6), "v7" => Some(Self::V7), "v8" => Some(Self::V8),
            "v9" => Some(Self::V9), "v10" => Some(Self::V10), "v11" => Some(Self::V11),
            "v12" => Some(Self::V12), "v13" => Some(Self::V13), "v14" => Some(Self::V14),
            "v15" => Some(Self::V15), "v16" => Some(Self::V16), "v17" => Some(Self::V17),
            "v18" => Some(Self::V18), "v19" => Some(Self::V19), "v20" => Some(Self::V20),
            "v21" => Some(Self::V21), "v22" => Some(Self::V22), "v23" => Some(Self::V23),
            "v24" => Some(Self::V24), "v25" => Some(Self::V25), "v26" => Some(Self::V26),
            "v27" => Some(Self::V27), "v28" => Some(Self::V28), "v29" => Some(Self::V29),
            "v30" => Some(Self::V30), "v31" => Some(Self::V31),
            // CSR
            "priv" => Some(Self::Priv),
            "fflags" => Some(Self::Fflags), "frm" => Some(Self::Frm), "fcsr" => Some(Self::Fcsr),
            "vstart" => Some(Self::Vstart), "vxsat" => Some(Self::Vxsat),
            "vxrm" => Some(Self::Vxrm), "vcsr" => Some(Self::Vcsr),
            "sstatus" => Some(Self::Sstatus), "sie" => Some(Self::Sie),
            "stvec" => Some(Self::Stvec), "scounteren" => Some(Self::Scounteren),
            "senvcfg" => Some(Self::Senvcfg), "sscratch" => Some(Self::Sscratch),
            "sepc" => Some(Self::Sepc), "scause" => Some(Self::Scause),
            "stval" => Some(Self::Stval), "sip" => Some(Self::Sip), "satp" => Some(Self::Satp),
            "vsstatus" => Some(Self::Vsstatus), "vsie" => Some(Self::Vsie),
            "vstvec" => Some(Self::Vstvec), "vsscratch" => Some(Self::Vsscratch),
            "vsepc" => Some(Self::Vsepc), "vscause" => Some(Self::Vscause),
            "vstval" => Some(Self::Vstval), "vsip" => Some(Self::Vsip),
            "vsatp" => Some(Self::Vsatp),
            "mstatus" => Some(Self::Mstatus), "misa" => Some(Self::Misa),
            "medeleg" => Some(Self::Medeleg),
            _ => None,
        }
    }

    /// Get canonical register name
    pub fn name(&self) -> &'static str {
        match self {
            // GPR
            Self::Zero => "zero", Self::Ra => "ra", Self::Sp => "sp",
            Self::Gp => "gp", Self::Tp => "tp",
            Self::T0 => "t0", Self::T1 => "t1", Self::T2 => "t2",
            Self::Fp => "fp", Self::S1 => "s1",
            Self::A0 => "a0", Self::A1 => "a1", Self::A2 => "a2",
            Self::A3 => "a3", Self::A4 => "a4", Self::A5 => "a5",
            Self::A6 => "a6", Self::A7 => "a7",
            Self::S2 => "s2", Self::S3 => "s3", Self::S4 => "s4",
            Self::S5 => "s5", Self::S6 => "s6", Self::S7 => "s7",
            Self::S8 => "s8", Self::S9 => "s9", Self::S10 => "s10",
            Self::S11 => "s11",
            Self::T3 => "t3", Self::T4 => "t4", Self::T5 => "t5",
            Self::T6 => "t6",
            // PC
            Self::Pc => "pc",
            // FPR
            Self::Ft0 => "ft0", Self::Ft1 => "ft1", Self::Ft2 => "ft2",
            Self::Ft3 => "ft3", Self::Ft4 => "ft4", Self::Ft5 => "ft5",
            Self::Ft6 => "ft6", Self::Ft7 => "ft7",
            Self::Fs0 => "fs0", Self::Fs1 => "fs1",
            Self::Fa0 => "fa0", Self::Fa1 => "fa1", Self::Fa2 => "fa2",
            Self::Fa3 => "fa3", Self::Fa4 => "fa4", Self::Fa5 => "fa5",
            Self::Fa6 => "fa6", Self::Fa7 => "fa7",
            Self::Fs2 => "fs2", Self::Fs3 => "fs3", Self::Fs4 => "fs4",
            Self::Fs5 => "fs5", Self::Fs6 => "fs6", Self::Fs7 => "fs7",
            Self::Fs8 => "fs8", Self::Fs9 => "fs9", Self::Fs10 => "fs10",
            Self::Fs11 => "fs11",
            Self::Ft8 => "ft8", Self::Ft9 => "ft9", Self::Ft10 => "ft10",
            Self::Ft11 => "ft11",
            // VR
            Self::V0 => "v0", Self::V1 => "v1", Self::V2 => "v2",
            Self::V3 => "v3", Self::V4 => "v4", Self::V5 => "v5",
            Self::V6 => "v6", Self::V7 => "v7", Self::V8 => "v8",
            Self::V9 => "v9", Self::V10 => "v10", Self::V11 => "v11",
            Self::V12 => "v12", Self::V13 => "v13", Self::V14 => "v14",
            Self::V15 => "v15", Self::V16 => "v16", Self::V17 => "v17",
            Self::V18 => "v18", Self::V19 => "v19", Self::V20 => "v20",
            Self::V21 => "v21", Self::V22 => "v22", Self::V23 => "v23",
            Self::V24 => "v24", Self::V25 => "v25", Self::V26 => "v26",
            Self::V27 => "v27", Self::V28 => "v28", Self::V29 => "v29",
            Self::V30 => "v30", Self::V31 => "v31",
            // CSR
            Self::Priv => "priv",
            Self::Fflags => "fflags", Self::Frm => "frm", Self::Fcsr => "fcsr",
            Self::Vstart => "vstart", Self::Vxsat => "vxsat",
            Self::Vxrm => "vxrm", Self::Vcsr => "vcsr",
            Self::Sstatus => "sstatus", Self::Sie => "sie",
            Self::Stvec => "stvec", Self::Scounteren => "scounteren",
            Self::Senvcfg => "senvcfg", Self::Sscratch => "sscratch",
            Self::Sepc => "sepc", Self::Scause => "scause",
            Self::Stval => "stval", Self::Sip => "sip", Self::Satp => "satp",
            Self::Vsstatus => "vsstatus", Self::Vsie => "vsie",
            Self::Vstvec => "vstvec", Self::Vsscratch => "vsscratch",
            Self::Vsepc => "vsepc", Self::Vscause => "vscause",
            Self::Vstval => "vstval", Self::Vsip => "vsip",
            Self::Vsatp => "vsatp",
            Self::Mstatus => "mstatus", Self::Misa => "misa",
            Self::Medeleg => "medeleg",
        }
    }
}

/// Command enum with explicit discriminant values
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    None = 0,
    Step = 1,
    Exit = 2,
}

/// Shared memory layout optimized for cache line alignment
#[repr(C, align(64))]
pub struct SharedMemory {
    // Data fields (written by plugin, read by runner)
    pub instruction_count: usize,
    pub pc: u64,
    pub sequence: u64,
    // Version stamp for register + PC snapshot coherence (even = stable, odd = being written)
    pub version: AtomicU32,
    // Dynamic register metadata & values
    // reg_count: number of valid entries in reg_names/reg_sizes/reg_values
    pub reg_count: u16,
    // Each name truncated/padded to 16 bytes (ASCII/UTF-8 prefix)
    pub reg_names: [[u8; 16]; MAX_REGS],
    // Size in bytes of each captured value (<=MAX_REG_VALUE_SIZE, truncated if hardware value larger)
    pub reg_sizes: [u8; MAX_REGS],
    // Raw value bytes (truncated/padded) per register, MAX_REG_VALUE_SIZE bytes per slot
    pub reg_values: [[u8; MAX_REG_VALUE_SIZE]; MAX_REGS],
    
    // Command field (written by runner, read by plugin)
    pub command: Command,
    
    // Single atomic state for synchronization
    // State meanings (simplified):
    // 0 = idle / execution finished, registers now hold last executed TB result
    // 1 = translation block metadata ready (regs correspond to previous TB execution)
    // 2 = command ready (runner wrote command; plugin will execute current TB)
    state: AtomicU8,
}

impl SharedMemory {
    pub const fn new() -> Self {
        Self {
            instruction_count: 0,
            pc: 0,
            sequence: 0,
            command: Command::None,
            state: AtomicU8::new(0),
            version: AtomicU32::new(0),
            reg_count: 0,
            reg_names: [[0u8; 16]; MAX_REGS],
            reg_sizes: [0u8; MAX_REGS],
            reg_values: [[0u8; MAX_REG_VALUE_SIZE]; MAX_REGS],
        }
    }
    
    // Plugin: write TB info and signal
    #[inline]
    pub fn publish_tb(&mut self) {
        self.state.store(1, Ordering::Release);
    }
    
    // Runner: wait for TB info
    #[inline]
    pub fn wait_tb(&self) {
        while self.state.load(Ordering::Acquire) != 1 {
            std::hint::spin_loop();
        }
    }
    
    // Runner: send command and signal
    #[inline]
    pub fn send_command(&mut self, cmd: Command) {
        self.command = cmd;
        self.state.store(2, Ordering::Release);
    }
    
    // Plugin: wait for command
    #[inline]
    pub fn wait_command(&self) {
        while self.state.load(Ordering::Acquire) != 2 {
            std::hint::spin_loop();
        }
    }
    
    pub fn reset(&mut self) {
        self.state.store(0, Ordering::Release);
    }

    /// Writer (plugin) begin snapshot update: make version odd
    #[inline]
    pub fn begin_snapshot(&self) {
        // Increment once: even->odd marks in-progress
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Writer (plugin) finish snapshot update: make version even
    #[inline]
    pub fn end_snapshot(&self) {
        // Increment again: odd->even marks stable
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Reader (runner): obtain a coherent copy of pc & metadata using double-read
    pub fn read_coherent(&self) -> (u64, usize, u64) {
        loop {
            let v1 = self.version.load(Ordering::Acquire);
            if v1 & 1 == 1 { // in-progress
                std::hint::spin_loop();
                continue;
            }
            // Copy snapshot
            let pc = self.pc;
            let icount = self.instruction_count;
            let seq = self.sequence;
            let v2 = self.version.load(Ordering::Acquire);
            if v1 == v2 { return (pc, icount, seq); }
            std::hint::spin_loop();
        }
    }

    /// Coherent read of dynamic register block (caller already ensured stable via version or uses after read_coherent())
    pub fn copy_dynamic_regs(&self) -> (u16, [[u8;16]; MAX_REGS], [u8; MAX_REGS], [[u8;MAX_REG_VALUE_SIZE]; MAX_REGS]) {
        let count = self.reg_count;
        (count, self.reg_names, self.reg_sizes, self.reg_values)
    }

    /// Get register value by index (zero-copy, direct array access)
    /// Returns None if index >= reg_count or size is 0
    #[inline]
    pub fn get_reg_by_index(&self, index: usize) -> Option<&[u8]> {
        if index >= self.reg_count as usize {
            return None;
        }
        let size = self.reg_sizes[index] as usize;
        if size == 0 {
            return None;
        }
        Some(&self.reg_values[index][..size])
    }

    /// Get register value by name using prebuilt HashMap (O(1) lookup)
    /// Returns None if name not found or size is 0
    #[inline]
    pub fn get_reg_by_name<'a>(&'a self, name: &str, name_map: &HashMap<String, usize>) -> Option<&'a [u8]> {
        let index = *name_map.get(name)?;
        self.get_reg_by_index(index)
    }

    /// Get register value by enum (O(1) HashMap with integer hashing)
    /// Works with unified CpuRegister covering all architectures
    #[inline]
    pub fn get_reg_by_enum(&self, reg: CpuRegister, enum_map: &HashMap<CpuRegister, usize>) -> Option<&[u8]> {
        let index = *enum_map.get(&reg)?;
        self.get_reg_by_index(index)
    }
}

/// Helper functions for endianness conversion
pub trait RegisterValueExt {
    /// Parse register bytes as little-endian u32
    fn as_u32_le(&self) -> Option<u32>;
    /// Parse register bytes as big-endian u32
    fn as_u32_be(&self) -> Option<u32>;
    /// Parse register bytes as little-endian u64
    fn as_u64_le(&self) -> Option<u64>;
    /// Parse register bytes as big-endian u64
    fn as_u64_be(&self) -> Option<u64>;
}

impl RegisterValueExt for &[u8] {
    fn as_u32_le(&self) -> Option<u32> {
        if self.len() >= 4 {
            let mut arr = [0u8; 4];
            arr.copy_from_slice(&self[..4]);
            Some(u32::from_le_bytes(arr))
        } else {
            None
        }
    }

    fn as_u32_be(&self) -> Option<u32> {
        if self.len() >= 4 {
            let mut arr = [0u8; 4];
            arr.copy_from_slice(&self[..4]);
            Some(u32::from_be_bytes(arr))
        } else {
            None
        }
    }

    fn as_u64_le(&self) -> Option<u64> {
        if self.len() >= 8 {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(&self[..8]);
            Some(u64::from_le_bytes(arr))
        } else {
            None
        }
    }

    fn as_u64_be(&self) -> Option<u64> {
        if self.len() >= 8 {
            let mut arr = [0u8; 8];
            arr.copy_from_slice(&self[..8]);
            Some(u64::from_be_bytes(arr))
        } else {
            None
        }
    }
}

pub const SHMEM_PATH: &str = "/tmp/qemu_runner_shmem";
pub const SHMEM_SIZE: usize = std::mem::size_of::<SharedMemory>();

/// Build register name -> index HashMap for O(1) lookup
/// Should be called once after register metadata is initialized
pub fn build_reg_name_map(names: &[[u8; 16]], count: u16) -> HashMap<String, usize> {
    let mut map = HashMap::with_capacity(count as usize);
    for i in 0..count as usize {
        let raw = &names[i];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        if let Ok(name) = std::str::from_utf8(&raw[..end]) {
            map.insert(name.to_string(), i);
        }
    }
    map
}

/// Build CpuRegister enum -> index HashMap for O(1) lookup
/// More efficient than string-based map: uses integer hashing
/// Automatically detects architecture based on register names
pub fn build_reg_enum_map(names: &[[u8; 16]], count: u16) -> HashMap<CpuRegister, usize> {
    let mut map = HashMap::with_capacity(count as usize);
    for i in 0..count as usize {
        let raw = &names[i];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        if let Ok(name_str) = std::str::from_utf8(&raw[..end]) {
            if let Some(reg) = CpuRegister::from_name(name_str) {
                map.insert(reg, i);
            }
        }
    }
    map
}

// Truncation policy:
// - Names longer than 16 bytes are cut; shorter names are null-padded.
// - Register value bytes longer than MAX_REG_VALUE_SIZE (16) are truncated (lower bytes retained).
// Current 16-byte limit covers x86_64 GPR (8) and XMM (16) registers.
// Future: For AVX-512 (64 bytes), upgrade to variable-length or increase MAX_REG_VALUE_SIZE.
