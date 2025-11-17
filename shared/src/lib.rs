use std::sync::atomic::{AtomicU8, Ordering};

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
    
    // Command field (written by runner, read by plugin)
    pub command: Command,
    
    // Single atomic state for synchronization
    // 0 = idle, 1 = data ready, 2 = command ready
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
    
    // Plugin: reset for next iteration
    #[inline]
    pub fn reset(&mut self) {
        self.state.store(0, Ordering::Release);
    }
}

pub const SHMEM_PATH: &str = "/tmp/qemu_runner_shmem";
pub const SHMEM_SIZE: usize = std::mem::size_of::<SharedMemory>();
