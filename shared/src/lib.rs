/// 共享内存结构定义
/// 使用 #[repr(C)] 保证内存布局在不同编译单元中一致

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// 翻译块信息 - 存储在共享内存中
/// 使用 #[repr(C)] 确保内存布局与C语言一致,保证跨进程兼容性
#[repr(C)]
#[derive(Debug)]
pub struct SharedTranslationBlockInfo {
    pub instruction_count: AtomicUsize,
    
    pub pc: AtomicU64,
    
    pub sequence: AtomicU64,
    
    pub state: AtomicUsize,
}

impl SharedTranslationBlockInfo {
    pub fn new() -> Self {
        Self {
            instruction_count: AtomicUsize::new(0),
            pc: AtomicU64::new(0),
            sequence: AtomicU64::new(0),
            state: AtomicUsize::new(0),
        }
    }
    
    pub fn write(&self, instruction_count: usize, pc: u64, sequence: u64) {
        self.instruction_count.store(instruction_count, Ordering::Release);
        self.pc.store(pc, Ordering::Release);
        self.sequence.store(sequence, Ordering::Release);
        self.state.store(1, Ordering::Release);
    }
    
    pub fn read(&self) -> (usize, u64, u64) {
        let instruction_count = self.instruction_count.load(Ordering::Acquire);
        let pc = self.pc.load(Ordering::Acquire);
        let sequence = self.sequence.load(Ordering::Acquire);
        self.state.store(2, Ordering::Release);
        (instruction_count, pc, sequence)
    }
    
    pub fn wait_for_write(&self) {
        while self.state.load(Ordering::Acquire) != 1 {
            std::hint::spin_loop();
        }
    }
    
    pub fn wait_for_read(&self) {
        while self.state.load(Ordering::Acquire) != 2 {
            std::hint::spin_loop();
        }
    }
    
    pub fn reset(&self) {
        self.state.store(0, Ordering::Release);
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct SharedCommand {
    pub command_type: AtomicUsize,
    
    pub state: AtomicUsize,
}

impl SharedCommand {
    pub fn new() -> Self {
        Self {
            command_type: AtomicUsize::new(0),
            state: AtomicUsize::new(0),
        }
    }
    
    pub fn send_step(&self) {
        self.command_type.store(1, Ordering::Release);
        self.state.store(1, Ordering::Release);
    }
    
    pub fn send_exit(&self) {
        self.command_type.store(2, Ordering::Release);
        self.state.store(1, Ordering::Release);
    }
    
    pub fn receive(&self) -> Option<Command> {
        if self.state.load(Ordering::Acquire) != 1 {
            return None;
        }
        
        let cmd_type = self.command_type.load(Ordering::Acquire);
        self.state.store(2, Ordering::Release);
        
        match cmd_type {
            1 => Some(Command::Step),
            2 => Some(Command::Exit),
            _ => None,
        }
    }
    
    pub fn wait_for_command(&self) {
        while self.state.load(Ordering::Acquire) != 1 {
            std::hint::spin_loop();
        }
    }
    
    pub fn reset(&self) {
        self.state.store(0, Ordering::Release);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Step,
    Exit,
}

#[repr(C)]
pub struct SharedMemory {
    pub tb_info: SharedTranslationBlockInfo,
    pub command: SharedCommand,
}

impl SharedMemory {
    pub fn new() -> Self {
        Self {
            tb_info: SharedTranslationBlockInfo::new(),
            command: SharedCommand::new(),
        }
    }
}

pub const SHMEM_PATH: &str = "/tmp/qemu_runner_shmem";
pub const SHMEM_SIZE: usize = std::mem::size_of::<SharedMemory>();
