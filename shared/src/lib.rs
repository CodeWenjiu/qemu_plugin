use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::collections::HashMap;

// Maximum number of registers we will transmit (architecture dependent upper bound)
pub const MAX_REGS: usize = 128;
// Maximum size in bytes for a single register value
// x86_64: GPR=8, XMM=16, ST(x87)=10, AVX256=32, AVX512=64
// Set to 16 to fit x86_64 standard registers (covers GPR+XMM)
pub const MAX_REG_VALUE_SIZE: usize = 16;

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
    #[inline]
    pub fn get_reg_by_enum(&self, reg: X86Register, enum_map: &HashMap<X86Register, usize>) -> Option<&[u8]> {
        let index = *enum_map.get(&reg)?;
        self.get_reg_by_index(index)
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

/// Build X86Register enum -> index HashMap for O(1) lookup
/// More efficient than string-based map: uses integer hashing
pub fn build_reg_enum_map(names: &[[u8; 16]], count: u16) -> HashMap<X86Register, usize> {
    let mut map = HashMap::with_capacity(count as usize);
    for i in 0..count as usize {
        let raw = &names[i];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        if let Ok(name_str) = std::str::from_utf8(&raw[..end]) {
            if let Some(reg) = X86Register::from_name(name_str) {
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
