use std::process::exit;
use qemu_plugin::{HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register};
use shared::{SharedMemory, SHMEM_PATH};
use memmap2::MmapMut;
use std::fs::OpenOptions;

static mut SHMEM: Option<*mut SharedMemory> = None;
static mut SEQUENCE: u64 = 0;
static mut INITIALIZED: bool = false;

struct QemuPlugin;
impl Register for QemuPlugin {}

impl HasCallbacks for QemuPlugin {
    fn on_vcpu_init(&mut self, _id: PluginId, vcpu_id: qemu_plugin::VCPUIndex) -> QemuResult<()> {
        unsafe {
            if INITIALIZED {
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
            SHMEM = Some(shmem_ptr);
            std::mem::forget(mmap);
            
            INITIALIZED = true;
            println!("QEMU Plugin: Shared memory initialized at {:?}", shmem_ptr);
        }
        
        Ok(())
    }

    fn on_translation_block_translate(&mut self, _id: PluginId, tb: TranslationBlock) -> QemuResult<()> {
        unsafe {
            let sequence = SEQUENCE;
            SEQUENCE += 1;
            
            let instruction_count = tb.instructions().count();
            
            if let Some(shmem_ptr) = SHMEM {
                let shmem = &mut *shmem_ptr;
                shmem.tb_info.write(instruction_count, 0, sequence);
                
                shmem.tb_info.wait_for_read();
                
                shmem.command.wait_for_command();
                
                match shmem.command.receive() {
                    Some(shared::Command::Step) => {},
                    Some(shared::Command::Exit) => {
                        exit(0);
                    },
                    None => {
                    }
                }
                
                shmem.tb_info.reset();
                shmem.command.reset();
            }
        }

        Ok(())
    }
}

register!(QemuPlugin);
