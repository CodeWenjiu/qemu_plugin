use std::{process::exit, sync::Mutex};
use qemu_plugin::{HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register};
use ipc_channel::ipc::{IpcReceiver, IpcSender, IpcOneShotServer};
use serde::{Deserialize, Serialize};
use shared::{SharedMemory, SHMEM_PATH};
use memmap2::MmapMut;
use std::fs::OpenOptions;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RunnerCommand {
    Step,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationBlockInfo {
    pub instruction_count: usize,
    pub pc: u64,
    pub sequence: u64,
}

static mut IPC_CMD_RECEIVER: Option<Mutex<IpcReceiver<RunnerCommand>>> = None;
static mut IPC_TB_SENDER: Option<Mutex<IpcSender<TranslationBlockInfo>>> = None;
static mut SHMEM: Option<&'static SharedMemory> = None;
static mut SEQUENCE: u64 = 0;
static mut IPC_INITIALIZED: bool = false;
const TOKEN_FILE: &str = "/tmp/qemu_ipc_token";

struct QemuPlugin;
impl Register for QemuPlugin {}

impl HasCallbacks for QemuPlugin {
    fn on_vcpu_init(&mut self, _id: PluginId, vcpu_id: qemu_plugin::VCPUIndex) -> QemuResult<()> {
        unsafe {
            if IPC_INITIALIZED {
                return Ok(());
            }
            
            println!("QEMU Plugin: VCPU {} initializing...", vcpu_id);
            
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(SHMEM_PATH)
                .expect("Failed to open shared memory file");
            
            let mmap = MmapMut::map_mut(&file).expect("Failed to map shared memory");
            let shmem_ptr = mmap.as_ptr() as *mut SharedMemory;
            SHMEM = Some(&*shmem_ptr);
            std::mem::forget(mmap);
            
            println!("QEMU Plugin: Shared memory mapped at {:?}", shmem_ptr);
            
            let (server, server_token) = IpcOneShotServer::<(IpcReceiver<RunnerCommand>, IpcSender<TranslationBlockInfo>)>::new()
                .expect("Failed to create IPC server");
            
            std::fs::write(TOKEN_FILE, server_token).expect("Failed to write token file");
            println!("QEMU Plugin: IPC server token written to {}", TOKEN_FILE);
            
            println!("QEMU Plugin: Waiting for runner to connect...");
            let (_, (cmd_receiver, tb_sender)) = server.accept()
                .expect("Failed to accept connection");
            
            println!("QEMU Plugin: Received channel endpoints from runner");
            
            IPC_CMD_RECEIVER = Some(Mutex::new(cmd_receiver));
            IPC_TB_SENDER = Some(Mutex::new(tb_sender));
            IPC_INITIALIZED = true;
            
            println!("QEMU Plugin: IPC channels ready");
        }
        
        Ok(())
    }

    fn on_translation_block_translate(&mut self, _id: PluginId, tb: TranslationBlock) -> QemuResult<()> {
        unsafe {
            let sequence = SEQUENCE;
            SEQUENCE += 1;
            
            let instruction_count = tb.instructions().count();
            
            if let Some(shmem) = SHMEM {
                shmem.tb_info.write(instruction_count, 0, sequence);
                
                shmem.tb_info.wait_for_read();
                
                shmem.command.wait_for_command();
                
                if let Some(cmd) = shmem.command.receive() {
                    match cmd {
                        shared::Command::Step => {
                        },
                        shared::Command::Exit => {
                            exit(0);
                        }
                    }
                }
                
                // 重置状态
                shmem.tb_info.reset();
                shmem.command.reset();
            }
        }

        Ok(())
    }
}

register!(QemuPlugin);
