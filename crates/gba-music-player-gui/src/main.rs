//! # GBA Music Player
//!
//! A GUI application for playing `.gbasong` files with a visual pattern
//! display and a moving playhead. Audio is synthesized by the engine
//! on a background thread.
//!
//! ## Usage
//!
//! ```sh
//! cargo run --bin gba-music-player-gui
//! cargo run --bin gba-music-player-gui -- song.gbasong
//! ```
//!
//! Press Space to play/pause, Escape to stop.

use eframe::egui;
use gba_music_core::{PatternCell, Song};
use gba_music_engine::AudioEngine;

const CELL_W: f32 = 110.0;
const CELL_H: f32 = 20.0;
const HEADER_W: f32 = 40.0;
const HEADER_H: f32 = 22.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let initial_path = args.get(1).cloned();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 600.0])
            .with_title("GBA Music Player"),
        ..Default::default()
    };

    eframe::run_native(
        "GBA Music Player",
        options,
        Box::new(move |_cc| Ok(Box::new(PlayerApp::new(initial_path)))),
    )?;

    Ok(())
}

struct PlayerApp {
    song: Option<Song>,
    engine: Option<AudioEngine>,
    file_path: String,
    status: String,
    playing: bool,
    current_row: usize,
    current_order: usize,
}

impl PlayerApp {
    fn new(initial_path: Option<String>) -> Self {
        let song = initial_path
            .as_ref()
            .and_then(|p| Song::load_from_file(p).ok());

        let status = match &song {
            Some(s) => format!(
                "Loaded: {} ch, {} patterns, {} instruments, BPM {}",
                s.header.num_channels, s.patterns.len(), s.instruments.len(), s.header.bpm
            ),
            None => if initial_path.is_some() {
                "Failed to load file".into()
            } else {
                "Enter a .gbasong file path and click Load".into()
            },
        };

        PlayerApp {
            song,
            engine: None,
            file_path: initial_path.unwrap_or_default(),
            status,
            playing: false,
            current_row: 0,
            current_order: 0,
        }
    }

    fn load(&mut self) {
        self.engine = None;
        self.playing = false;
        self.current_row = 0;
        self.current_order = 0;

        match Song::load_from_file(&self.file_path) {
            Ok(s) => {
                self.status = format!(
                    "Loaded: {} ch, {} patterns, {} instruments, BPM {}",
                    s.header.num_channels, s.patterns.len(), s.instruments.len(), s.header.bpm
                );
                self.song = Some(s);
            }
            Err(e) => {
                self.status = format!("Load error: {}", e);
                self.song = None;
            }
        }
    }

    fn play(&mut self) {
        if self.engine.is_none() {
            if let Some(ref song) = self.song {
                match AudioEngine::spawn(song.clone()) {
                    Ok(engine) => {
                        engine.play();
                        self.engine = Some(engine);
                        self.playing = true;
                        self.status = "Playing...".into();
                    }
                    Err(e) => {
                        self.status = format!("Audio error: {}", e);
                    }
                }
            }
        } else if let Some(ref engine) = self.engine {
            if self.playing {
                engine.pause();
                self.playing = false;
                self.status = "Paused".into();
            } else {
                engine.play();
                self.playing = true;
                self.status = "Playing...".into();
            }
        }
    }

    fn stop(&mut self) {
        if let Some(ref engine) = self.engine {
            engine.stop();
        }
        self.engine = None;
        self.playing = false;
        self.current_row = 0;
        self.current_order = 0;
        self.status = "Stopped".into();
    }

    fn cell_text(cell: Option<PatternCell>) -> (String, egui::Color32) {
        match cell {
            Some(c) => {
                let text = format!("{} {:02X} {:02X} {:01X}{:02X}",
                    c.note.name(), c.instrument, c.volume, c.effect as u8, c.effect_param);
                let color = match c.effect as u8 {
                    0 => egui::Color32::from_rgb(180, 220, 180),
                    1 => egui::Color32::from_rgb(220, 180, 180),
                    5 => egui::Color32::from_rgb(180, 180, 220),
                    6 => egui::Color32::from_rgb(220, 220, 180),
                    _ => egui::Color32::from_rgb(200, 180, 220),
                };
                (text, color)
            }
            None => ("... .. .. 000".into(), egui::Color32::from_rgb(80, 80, 90)),
        }
    }
}

impl eframe::App for PlayerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.playing {
            if let Some(ref engine) = self.engine {
                self.current_row = engine.current_row() as usize;
                self.current_order = engine.current_order() as usize;
            }
            ctx.request_repaint();
        }

        ctx.input(|i| {
            if i.key_pressed(egui::Key::Space) {
                self.play();
            }
            if i.key_pressed(egui::Key::Escape) {
                self.stop();
            }
        });

        // ---- TOP ----
        egui::TopBottomPanel::top("controls").min_height(40.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("File:");
                ui.add(egui::TextEdit::singleline(&mut self.file_path)
                    .desired_width(200.0).font(egui::TextStyle::Monospace));
                if ui.button("Browse").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("GBA Song", &["gbasong"])
                        .pick_file()
                    {
                        self.file_path = path.display().to_string();
                        self.load();
                    }
                }
                if ui.button("Load").clicked() {
                    self.load();
                }

                ui.separator();

                let play_label = if self.playing { "⏸ Pause" } else { "▶ Play" };
                if ui.button(play_label).clicked() {
                    self.play();
                }
                if ui.button("⏹ Stop").clicked() {
                    self.stop();
                }

                if let Some(ref song) = self.song {
                    ui.label(format!("| BPM:{} Ch:{} Pat:{}/{}",
                        song.header.bpm, song.header.num_channels,
                        song.song_order.get(self.current_order).copied().unwrap_or(0),
                        song.patterns.len()));
                    if self.playing {
                        ui.label(egui::RichText::new(format!(
                            "| Row:{:02X}", self.current_row))
                            .color(egui::Color32::YELLOW));
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(&self.status).small()
                        .color(egui::Color32::from_rgb(180, 180, 200)));
                });
            });
        });

        // ---- MAIN ----
        egui::CentralPanel::default().show(ctx, |ui| {
            let song = match &self.song {
                Some(s) => s,
                None => {
                    ui.centered_and_justified(|ui| {
                        ui.label(egui::RichText::new("No song loaded")
                            .size(24.0).color(egui::Color32::from_rgb(100, 100, 120)));
                    });
                    return;
                }
            };

            let active_pattern = song.song_order
                .get(self.current_order)
                .and_then(|&idx| song.patterns.get(idx as usize));
            let pattern = match active_pattern {
                Some(p) => p,
                None => { return; }
            };
            let num_channels = pattern.channels.len();
            let rows_per_pattern = song.header.rows_per_pattern as usize;

            let total_w = HEADER_W + rows_per_pattern as f32 * CELL_W;
            let total_h = HEADER_H + num_channels as f32 * CELL_H;

            egui::ScrollArea::both()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    let origin = ui.min_rect().min;
                    let canvas = ui.painter().clone();
                    let mut cursor = origin;
                    cursor.y += HEADER_H;

                    // Column headers
                    {
                        let mut x = origin.x + HEADER_W;
                        for col in 0..rows_per_pattern {
                            let is_playing = self.playing && col == self.current_row;
                            let hr = egui::Rect::from_min_size(egui::pos2(x, origin.y), egui::vec2(CELL_W, HEADER_H));
                            canvas.rect_filled(hr, 0.0,
                                if is_playing { egui::Color32::from_rgb(60, 80, 60) }
                                else if col % 16 < 8 { egui::Color32::from_rgb(35, 35, 42) }
                                else { egui::Color32::from_rgb(42, 42, 50) });
                            canvas.text(hr.center(), egui::Align2::CENTER_CENTER,
                                format!("{:02X}", col), egui::FontId::monospace(11.0),
                                if is_playing { egui::Color32::YELLOW }
                                else { egui::Color32::from_rgb(150, 150, 160) });
                            x += CELL_W;
                        }
                    }

                    canvas.line_segment(
                        [egui::pos2(origin.x, cursor.y), egui::pos2(origin.x + total_w, cursor.y)],
                        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(80, 80, 90)),
                    );

                    // Channel rows
                    for ch in 0..num_channels {
                        let row_y = cursor.y;

                        let lbl = egui::Rect::from_min_size(egui::pos2(origin.x, row_y), egui::vec2(HEADER_W, CELL_H));
                        canvas.rect_filled(lbl, 0.0, egui::Color32::from_rgb(25, 25, 33));
                        canvas.text(lbl.center(), egui::Align2::CENTER_CENTER,
                            format!("Ch{}", ch), egui::FontId::monospace(11.0),
                            egui::Color32::from_rgb(130, 180, 220));

                        for row in 0..rows_per_pattern {
                            let cell_x = origin.x + HEADER_W + row as f32 * CELL_W;
                            let cell_rect = egui::Rect::from_min_size(egui::pos2(cell_x, row_y), egui::vec2(CELL_W, CELL_H));

                            let is_playing = self.playing && row == self.current_row;
                            let cell = pattern.channels.get(ch)
                                .and_then(|ch_data| ch_data.rows.get(row))
                                .and_then(|c| *c);

                            let (cell_text, cell_color) = Self::cell_text(cell);

                            let bg = if is_playing {
                                egui::Color32::from_rgb(50, 70, 50)
                            } else if row % 16 < 8 {
                                egui::Color32::from_rgb(28, 28, 35)
                            } else {
                                egui::Color32::from_rgb(33, 33, 40)
                            };
                            canvas.rect_filled(cell_rect, 0.0, bg);

                            let txt = if is_playing { egui::Color32::YELLOW } else { cell_color };
                            canvas.text(egui::pos2(cell_x + 4.0, row_y + CELL_H * 0.5),
                                egui::Align2::LEFT_CENTER, &cell_text, egui::FontId::monospace(10.0), txt);

                            if row > 0 && row % 4 == 0 {
                                canvas.line_segment(
                                    [egui::pos2(cell_x, row_y), egui::pos2(cell_x, row_y + CELL_H)],
                                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(50, 50, 60)),
                                );
                            }
                        }

                        cursor.y += CELL_H;
                    }

                    // Auto-scroll to playhead
                    if self.playing {
                        let play_x = origin.x + HEADER_W + self.current_row as f32 * CELL_W + CELL_W / 2.0;
                        let mr = egui::Rect::from_min_size(egui::pos2(play_x, cursor.y), egui::vec2(1.0, CELL_H));
                        let mid = ui.make_persistent_id("playhead_marker");
                        ui.interact(mr, mid, egui::Sense::hover()).scroll_to_me(Some(egui::Align::Center));
                    }

                    ui.allocate_rect(egui::Rect::from_min_size(origin, egui::vec2(total_w, total_h)), egui::Sense::hover());
                });
        });
    }
}
