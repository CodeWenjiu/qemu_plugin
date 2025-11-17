use std::sync::atomic::{AtomicUsize, Ordering};

#[repr(C)]
#[derive(Debug)]
pub struct SharedTranslationBlockInfo {
    pub instruction_count: usize,
    pub pc: u64,
    pub sequence: u64,
    pub state: AtomicUsize,
}

impl SharedTranslationBlockInfo {
    pub fn new() -> Self {
        Self {
            instruction_count: 0,
            pc: 0,
            sequence: 0,
            state: AtomicUsize::new(0),
        }
    }
    
    pub fn write(&mut self, instruction_count: usize, pc: u64, sequence: u64) {
        self.instruction_count = instruction_count;
        self.pc = pc;
        self.sequence = sequence;
        
        self.state.store(1, Ordering::Release);
    }
    
    pub fn read(&self) -> (usize, u64, u64) {
        while self.state.load(Ordering::Acquire) != 1 {
            std::hint::spin_loop();
        }
        
        let instruction_count = self.instruction_count;
        let pc = self.pc;
        let sequence = self.sequence;
        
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
    pub command_type: usize,
    pub state: AtomicUsize,
}

impl SharedCommand {
    pub fn new() -> Self {
        Self {
            command_type: 0,
            state: AtomicUsize::new(0),
        }
    }
    
    pub fn send_step(&mut self) {
        self.command_type = 1;
        self.state.store(1, Ordering::Release);
    }
    
    pub fn send_exit(&mut self) {
        self.command_type = 2;
        self.state.store(1, Ordering::Release);
    }
    
    pub fn receive(&self) -> Option<Command> {
        if self.state.load(Ordering::Acquire) != 1 {
            return None;
        }
        
        let cmd_type = self.command_type;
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
