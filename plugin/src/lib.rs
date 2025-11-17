use std::{process::exit, sync::{Mutex, Once}};
use qemu_plugin::{HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register};
use ipc_channel::ipc::IpcReceiver;

static INIT: Once = Once::new();
static mut IPC_RECEIVER: Option<Mutex<IpcReceiver<()>>> = None;
const TOKEN_FILE: &str = "/tmp/qemu_ipc_token";

struct QemuPlugin;
impl Register for QemuPlugin {}

impl HasCallbacks for QemuPlugin {
    fn on_vcpu_init(&mut self, id: PluginId, vcpu_id: qemu_plugin::VCPUIndex) -> QemuResult<()> {
        use ipc_channel::ipc::IpcOneShotServer;
        println!("QEMU Plugin: Initializing IPC for id: {} VCPU: {}", id, vcpu_id);
        INIT.call_once(|| {
            let (server, token) = IpcOneShotServer::<()>::new().expect("Failed to create one-shot server");
            std::fs::write(TOKEN_FILE, &token).expect("Failed to write token file");
            println!("QEMU Plugin: IPC token written to {}", TOKEN_FILE);
            let (receiver, _sender) = server.accept().expect("IPC accept failed");
            println!("QEMU Plugin: IPC connection established");
            unsafe {
                IPC_RECEIVER = Some(Mutex::new(receiver));
            }
        });
        Ok(())
    }

    fn on_translation_block_translate(&mut self, _id: PluginId, tb: TranslationBlock) -> QemuResult<()> {
        unsafe {
            if let Some(ref receiver_mutex) = IPC_RECEIVER {
                let receiver = receiver_mutex.lock().unwrap();
                if receiver.recv().is_err() {
                    println!("QEMU Plugin: Runner disconnected, exit");
                    exit(0);
                }
            }
        }

        println!("QEMU Plugin: Translation block executed with {} instructions", tb.instructions().count());
        Ok(())
    }
}

register!(QemuPlugin);
