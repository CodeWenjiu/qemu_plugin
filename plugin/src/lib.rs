use std::{process::exit, sync::Mutex, sync::atomic::AtomicBool, ptr::addr_of_mut};
use qemu_plugin::{HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register};
use ipc_channel::ipc::{IpcReceiver, IpcSender, IpcOneShotServer};
use serde::{Deserialize, Serialize};

// 定义消息类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RunnerCommand {
    Step,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationBlockInfo {
    /// 翻译块包含的指令数量
    pub instruction_count: usize,
    /// 翻译块的起始地址
    pub pc: u64,
    /// 执行序号
    pub sequence: u64,
}

static mut IPC_CMD_RECEIVER: Option<Mutex<IpcReceiver<RunnerCommand>>> = None;
static mut IPC_TB_SENDER: Option<Mutex<IpcSender<TranslationBlockInfo>>> = None;
static FREE_RUNNING: AtomicBool = AtomicBool::new(false);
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
            
            println!("QEMU Plugin: VCPU {} initializing, creating IPC server...", vcpu_id);
            
            // 创建 oneshot server 用于接收 runner 发送的 channel endpoints
            // runner 会发送: (cmd_receiver, tb_sender)
            // plugin 使用 cmd_receiver 接收命令, 使用 tb_sender 发送 TB 信息
            let (server, server_token) = IpcOneShotServer::<(IpcReceiver<RunnerCommand>, IpcSender<TranslationBlockInfo>)>::new()
                .expect("Failed to create IPC server");
            
            // 将 server token 写入文件
            std::fs::write(TOKEN_FILE, server_token).expect("Failed to write token file");
            println!("QEMU Plugin: IPC server token written to {}", TOKEN_FILE);
            
            // Accept connection from runner (blocking)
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
            // 如果已经进入自由运行模式,直接执行
            if FREE_RUNNING.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(());
            }
        
            let sequence = SEQUENCE;
            SEQUENCE += 1;
            
            // 创建翻译块信息
            let tb_info = TranslationBlockInfo {
                instruction_count: tb.instructions().count(),
                pc: 0, // TranslationBlock 没有 pc() 方法,先用 0
                sequence,
            };
            
            // 发送翻译块信息到 runner
            if let Some(ref sender_mutex) = IPC_TB_SENDER {
                let sender = sender_mutex.lock().unwrap();
                println!("QEMU Plugin: [TB #{}] Sending TB info to runner...", sequence);
                if sender.send(tb_info.clone()).is_err() {
                    println!("QEMU Plugin: Failed to send TB info, entering free-running mode");
                    FREE_RUNNING.store(true, std::sync::atomic::Ordering::Relaxed);
                    return Ok(());
                }
                println!("QEMU Plugin: [TB #{}] TB info sent successfully", sequence);
            } else {
                println!("QEMU Plugin: [TB #{}] IPC_TB_SENDER not initialized!", sequence);
            }
            
            // 等待 runner 的控制命令
            println!("QEMU Plugin: [TB #{}] Waiting for command from runner...", sequence);
            if let Some(ref receiver_mutex) = IPC_CMD_RECEIVER {
                let receiver = receiver_mutex.lock().unwrap();
                match receiver.recv() {
                    Ok(cmd) => {
                        println!("QEMU Plugin: [TB #{}] Received command: {:?}", sequence, cmd);
                        match cmd {
                            RunnerCommand::Step => {
                                println!("QEMU Plugin: [TB #{}] Step command, {} instructions", 
                                    sequence, tb_info.instruction_count);
                            },
                        }
                    },
                    Err(_) => {
                        println!("QEMU Plugin: Runner disconnected, exit");
                        exit(0);
                    }
                }
            }
        }

        Ok(())
    }
}

register!(QemuPlugin);
