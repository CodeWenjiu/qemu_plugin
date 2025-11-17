use qemu_plugin::{
    HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register,
};
use std::{sync::Once, thread, time::Duration};
use shared_memory::{Shmem, ShmemConf, ShmemError};

// 共享内存配置
const SHMEM_NAME: &str = "qemu_control_shmem";
const SHMEM_SIZE: usize = 1024; // 1KB共享内存

// 使用Once确保线程安全的初始化
static INIT: Once = Once::new();
static mut SHARED_MEM: Option<Shmem> = None;

struct QemuPlugin;

impl Register for QemuPlugin {}

impl HasCallbacks for QemuPlugin {
    fn on_vcpu_init(&mut self, id: PluginId, vcpu_id: qemu_plugin::VCPUIndex) -> QemuResult<()> {
        // 线程安全地初始化共享内存（只执行一次）
        INIT.call_once(|| {
            unsafe {
                println!("QEMU Plugin: Initializing shared memory for id: {} VCPU: {}", id, vcpu_id);

                let shmem = match ShmemConf::new().size(SHMEM_SIZE).flink(SHMEM_NAME).create() {
                    Ok(m) => m,
                    Err(ShmemError::LinkExists) => ShmemConf::new().flink(SHMEM_NAME).open().unwrap(),
                    _ => unreachable!("WTF")
                };

                SHARED_MEM = Some(shmem);

                println!("QEMU Plugin: Shared memory initialized with name: {}", SHMEM_NAME);
            }
        });

        Ok(())
    }

    fn on_translation_block_translate(
        &mut self,
        _id: PluginId,
        tb: TranslationBlock,
    ) -> QemuResult<()> {
        // 等待runner的许可
        unsafe {
            if let Some(ref mut shmem) = SHARED_MEM {
                loop {
                    let slice = shmem.as_slice_mut();
                    
                    if slice[0] == 1 {
                        // 消费信号并重置
                        println!("test");
                        slice[0] = 0;
                        break;
                    }

                    thread::sleep(Duration::from_nanos(10));
                }
            }
        }
        
        println!("QEMU Plugin: Translation block executed with {} instructions", 
                tb.instructions().count());
        
        Ok(())
    }
}

register!(QemuPlugin);