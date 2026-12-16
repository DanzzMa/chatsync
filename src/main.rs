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
                        match Command::new("chatsync.exe").arg("--server").spawn() {
                            Ok(c3) => Some(c3),
                            Err(e3) => {
                                status = format!("Gagal start server: {} / {} / {}", e, e2, e3);
                                None
                            }
                        }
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
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.heading("⚡ ChatSync Control Panel");
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.label("Status Server:");
                ui.colored_label(egui::Color32::from_rgb(37, 244, 238), &self.status_msg);
            });
            ui.add_space(14.0);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 10.0;
                
                if ui.add_sized([ui.available_width(), 36.0], egui::Button::new("🌐  Buka Studio Chat Dashboard")).clicked() {
                    let _ = opener::open(format!("http://127.0.0.1:{}/studio", self.server_port));
                }

                if ui.add_sized([ui.available_width(), 36.0], egui::Button::new("⚙️  Buka Pengaturan (Settings)")).clicked() {
                    let _ = opener::open(format!("http://127.0.0.1:{}/settings", self.server_port));
                }

                if ui.add_sized([ui.available_width(), 36.0], egui::Button::new("💬  Buka Popout Chat Window")).clicked() {
                    let _ = opener::open(format!("http://127.0.0.1:{}/popout", self.server_port));
                }

                if ui.add_sized([ui.available_width(), 36.0], egui::Button::new("📺  Buka OBS Overlay")).clicked() {
                    let _ = opener::open(format!("http://127.0.0.1:{}", self.server_port));
                }
            });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                if ui.button("📁  Buka Folder").clicked() {
                    let _ = opener::open(".");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.colored_label(egui::Color32::from_rgb(140, 140, 160), "v0.1.0 • Modern OBS");
                });
            });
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
            Box::new(|cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals.dark_mode = true;
            style.visuals.window_fill = egui::Color32::from_rgb(18, 18, 24);
            style.visuals.panel_fill = egui::Color32::from_rgb(24, 24, 32);
            style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(32, 32, 44);
            style.visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(220, 220, 240));
            style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(45, 45, 65);
            style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(65, 65, 95);
            style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(85, 85, 125);
            style.visuals.selection.bg_fill = egui::Color32::from_rgb(37, 244, 238);
            style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::BLACK);
            cc.egui_ctx.set_style(style);
            Ok(Box::new(ChatSyncGui::default()))
        }),
        )?;
    }
    Ok(())
}
