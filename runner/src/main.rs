use ipc_channel::ipc::IpcSender;
use std::{fs, time::Duration, thread, process::{Command, Stdio}};

const TOKEN_FILE: &str = "/tmp/qemu_ipc_token";

fn main() {
    let _ = fs::remove_file(TOKEN_FILE);
    
    println!("Runner: Starting QEMU process...");
    let mut qemu = Command::new("qemu-x86_64")
        .arg("--plugin")
        .arg("./target/release/libplugin.so")
        .arg("/bin/ls")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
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
    
    println!("Runner: Read token {}", token);
    let sender = IpcSender::<()>::connect(token).expect("Failed to connect to plugin IPC server");
    println!("Runner: Connected to plugin, starting execution control...");
    
    let mut block_count = 0;
    loop {
        println!("Runner: Sending execution permission for block #{}", block_count + 1);
        if sender.send(()).is_err() {
            println!("Runner: Plugin disconnected, exiting");
            break;
        }
        block_count += 1;
        
        thread::sleep(Duration::from_millis(100));
        
        if block_count >= 10 {
            println!("Runner: Executed {} blocks, stopping control", block_count);
            break;
        }
    }
    
    drop(sender);
    println!("Runner: Released control, waiting for QEMU to exit...");
    let output = qemu.wait_with_output().expect("Failed to wait for QEMU");
    println!("Runner: QEMU exited with status: {}", output.status);
    println!("\n--- QEMU stdout ---\n{}", String::from_utf8_lossy(&output.stdout));
    println!("--- QEMU stderr ---\n{}", String::from_utf8_lossy(&output.stderr));
}
