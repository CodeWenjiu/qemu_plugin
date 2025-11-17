use ipc_channel::ipc::{IpcSender, IpcReceiver};
use std::{fs, time::Duration, thread, process::{Command, Stdio}};
use serde::{Deserialize, Serialize};

// 定义消息类型(与 plugin 中一致)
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

const TOKEN_FILE: &str = "/tmp/qemu_ipc_token";

fn main() {
    let _ = fs::remove_file(TOKEN_FILE);
    
    println!("Runner: Starting QEMU process...");
    let mut qemu = Command::new("qemu-x86_64")
        .arg("--plugin")
        .arg("./target/release/libplugin.so")
        .arg("/bin/ls")
        .stdout(Stdio::inherit())  // 让 QEMU 的标准输出直接显示
        .stderr(Stdio::inherit())  // 让 QEMU 的标准错误直接显示
        .spawn()
        .expect("Failed to start QEMU");
    
    println!("Runner: QEMU started (PID: {}), waiting for IPC token file {}", qemu.id(), TOKEN_FILE);
    
    let token = loop {
        match fs::read_to_string(TOKEN_FILE) {
            Ok(t) => break t.trim().to_string(),
            Err(_) => {
                if let Ok(Some(status)) = qemu.try_wait() {
                    eprintln!("Runner: QEMU exited early with status: {}", status);
                    std::process::exit(1);
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    };
    
    println!("Runner: Got IPC token, creating channels...");
    
    // 创建两个 channel:
    // 1. 命令 channel: runner 发送 -> plugin 接收
    let (cmd_sender, cmd_receiver): (IpcSender<RunnerCommand>, IpcReceiver<RunnerCommand>) = 
        ipc_channel::ipc::channel().expect("Failed to create command channel");
    
    // 2. TB 信息 channel: plugin 发送 -> runner 接收
    let (tb_sender, tb_receiver): (IpcSender<TranslationBlockInfo>, IpcReceiver<TranslationBlockInfo>) = 
        ipc_channel::ipc::channel().expect("Failed to create TB info channel");
    
    println!("Runner: Connecting to plugin and sending channel endpoints...");
    // 连接到 plugin 的 IpcOneShotServer 并发送 (cmd_receiver, tb_sender)
    let tx = IpcSender::<(IpcReceiver<RunnerCommand>, IpcSender<TranslationBlockInfo>)>::connect(token)
        .expect("Failed to connect to plugin");
    
    tx.send((cmd_receiver, tb_sender))
        .expect("Failed to send channel endpoints");
    
    println!("Runner: Connected to plugin, starting execution control...");
    println!("Runner: Waiting for first TB info from plugin...");

    let mut block_count = 0;
    loop {
        // 等待 plugin 发送翻译块信息
        match tb_receiver.recv() {
            Ok(tb_info) => {
                println!("\n=== Translation Block #{} ===", tb_info.sequence);
                println!("PC: 0x{:016x}", tb_info.pc);
                println!("Instructions: {}", tb_info.instruction_count);

                block_count += 1;
                println!("Total blocks translated: {}", block_count);

                // 根据块数发送不同的控制命令
                let command = {
                    println!("Sending: Step (execute one block)");
                    RunnerCommand::Step
                };

                if cmd_sender.send(command).is_err() {
                    println!("Plugin disconnected");
                    break;
                }
            }
            Err(e) => {
                println!("Plugin disconnected: {}", e);
                break;
            }
        }
    }
    
    drop(cmd_sender);
    println!("Runner: Released control, waiting for QEMU to exit...");
    let status = qemu.wait().expect("Failed to wait for QEMU");
    println!("Runner: QEMU exited with status: {}", status);
}
