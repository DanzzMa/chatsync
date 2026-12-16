mod backend;
use eframe::egui;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};

struct ChatSyncGui {
    server_process: Arc<Mutex<Option<Child>>>,
    server_port: u16,
    status_msg: String,
}

impl Default for ChatSyncGui {
    fn default() -> Self {
        let port = 6975;
        let mut status = "Server berjalan di port 6975".to_string();
        
        let child = match Command::new(std::env::current_exe().unwrap_or_else(|_| "chatsync".into()))
            .arg("--server")
            .spawn()
        {
            Ok(c) => Some(c),
            Err(e) => {
                match Command::new("./target/release/chatsync").arg("--server").spawn() {
                    Ok(c2) => Some(c2),
                    Err(e2) => {
                        status = format!("Gagal start server: {} / {}", e, e2);
                        None
                    }
                }
            }
        };

        Self {
            server_process: Arc::new(Mutex::new(child)),
            server_port: port,
            status_msg: status,
        }
    }
}

impl eframe::App for ChatSyncGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("ChatSync Control Panel");
            ui.separator();

            ui.label(format!("Status: {}", self.status_msg));
            ui.add_space(10.0);

            if ui.button("🌐 Buka Overlay OBS di Browser").clicked() {
                let _ = opener::open(format!("http://127.0.0.1:{}", self.server_port));
            }

            if ui.button("⚙️ Buka Pengaturan (Settings)").clicked() {
                let _ = opener::open(format!("http://127.0.0.1:{}/settings", self.server_port));
            }

            if ui.button("💬 Buka Popout Chat Window").clicked() {
                let _ = opener::open(format!("http://127.0.0.1:{}/popout", self.server_port));
            }

            ui.add_space(20.0);
            ui.horizontal(|ui| {
                if ui.button("📁 Buka Folder Repo").clicked() {
                    let _ = opener::open(".");
                }
            });

            ui.add_space(30.0);
            ui.colored_label(egui::Color32::GRAY, "ChatSync v0.1.0 - Single Binary GUI + OBS Chat Merger");
        });
    }
}

impl Drop for ChatSyncGui {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.server_process.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--server") {
        backend::run_server().await?;
    } else {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([420.0, 320.0])
                .with_resizable(false),
            ..Default::default()
        };
        eframe::run_native(
            "ChatSync Control Panel",
            options,
            Box::new(|_| Ok(Box::new(ChatSyncGui::default()))),
        )?;
    }
    Ok(())
}
