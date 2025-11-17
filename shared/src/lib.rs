use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

// Maximum number of registers we will transmit (architecture dependent upper bound)
pub const MAX_REGS: usize = 128;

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
    // General purpose register snapshot after execution (fixed order)
    // Order: RIP, RAX, RBX, RCX, RDX, RSI, RDI, RSP, RBP
    pub regs: [u64; 9],
    // Version stamp for register + PC snapshot coherence (even = stable, odd = being written)
    pub version: AtomicU32,
    // Dynamic register metadata & values
    // reg_count: number of valid entries in reg_names/reg_sizes/reg_values
    pub reg_count: u16,
    // Each name truncated/padded to 16 bytes (ASCII/UTF-8 prefix)
    pub reg_names: [[u8; 16]; MAX_REGS],
    // Size in bytes of each captured value (<=32, truncated if hardware value larger)
    pub reg_sizes: [u8; MAX_REGS],
    // Raw value bytes (truncated/padded) per register, fixed 32 bytes per slot
    pub reg_values: [[u8; 32]; MAX_REGS],
    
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
            regs: [0; 9],
            command: Command::None,
            state: AtomicU8::new(0),
            version: AtomicU32::new(0),
            reg_count: 0,
            reg_names: [[0u8; 16]; MAX_REGS],
            reg_sizes: [0u8; MAX_REGS],
            reg_values: [[0u8; 32]; MAX_REGS],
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

    /// Reader (runner): obtain a coherent copy of regs & pc using double-read
    pub fn read_coherent(&self) -> (u64, [u64; 9], usize, u64) {
        loop {
            let v1 = self.version.load(Ordering::Acquire);
            if v1 & 1 == 1 { // in-progress
                std::hint::spin_loop();
                continue;
            }
            // Copy snapshot
            let pc = self.pc;
            let regs = self.regs;
            let icount = self.instruction_count;
            let seq = self.sequence;
            let v2 = self.version.load(Ordering::Acquire);
            if v1 == v2 { return (pc, regs, icount, seq); }
            std::hint::spin_loop();
        }
    }

    /// Coherent read of dynamic register block (caller already ensured stable via version or uses after read_coherent())
    pub fn copy_dynamic_regs(&self) -> (u16, [[u8;16]; MAX_REGS], [u8; MAX_REGS], [[u8;32]; MAX_REGS]) {
        let count = self.reg_count;
        (count, self.reg_names, self.reg_sizes, self.reg_values)
    }
}

pub const SHMEM_PATH: &str = "/tmp/qemu_runner_shmem";
pub const SHMEM_SIZE: usize = std::mem::size_of::<SharedMemory>();

// Truncation policy:
// - Names longer than 16 bytes are cut; shorter names are null-padded.
// - Register value bytes longer than 32 are truncated (lower 32 bytes retained).
// Future: upgrade to variable-length table (header + entries + names pool) if larger registers needed.
