//! # GBA Music Tracker Editor
//!
//! A tracker-style GUI for composing GBA music. Edit patterns on a grid
//! where time runs horizontally (left → right) and channels run vertically
//! (top → bottom).
//!
//! ## Controls
//!
//! | Action           | Mouse              | Keyboard        |
//! |------------------|--------------------|-----------------|
//! | Select cell      | Left click         | Arrow keys      |
//! | Insert note      | Double click       | Enter           |
//! | Delete note      | Right click        | Delete/Backspace|
//! | Paint (drag)     | Click and drag     | —               |
//!
//! Save your song as `.gbasong`, then play it with the player GUI or CLI.

use eframe::egui;
use gba_music_core::{Effect, Note, PatternCell, Sample, Song};

const CELL_W: f32 = 110.0;
const CELL_H: f32 = 20.0;
const HEADER_W: f32 = 40.0;
const HEADER_H: f32 = 22.0;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 700.0])
            .with_title("GBA Music Tracker"),
        ..Default::default()
    };

    eframe::run_native(
        "GBA Music Tracker",
        options,
        Box::new(|_cc| Ok(Box::new(TrackerApp::new()))),
    )?;

    Ok(())
}

struct TrackerApp {
    song: Song,
    current_pattern: usize,
    selected_channel: usize,
    selected_row: usize,
    edit_note: String,
    edit_instrument: String,
    edit_volume: String,
    edit_effect: String,
    edit_effect_param: String,
    status_message: String,
    show_instrument_editor: bool,
    show_sample_editor: bool,
    current_file: Option<String>,
}

impl TrackerApp {
    fn new() -> Self {
        let mut song = Song::new(4);

        for i in 0..4 {
            song.add_sample(Sample::sine(&format!("Sine {}", i), 440.0 * (1.0 + i as f32 * 0.5), 2048));
            song.add_instrument(i, &format!("Instrument {}", i + 1));
        }
        song.add_sample(Sample::square("Square", 220.0, 2048));
        song.add_sample(Sample::sawtooth("Saw", 220.0, 2048));
        song.add_sample(Sample::noise("Noise", 2048));

        for i in 4..8 {
            song.add_instrument(i, &format!("Instrument {}", i + 1));
        }

        let pat = song.patterns.get_mut(0).unwrap();
        let notes = [48, 50, 52, 53, 55, 57, 59, 60];
        for (i, &note) in notes.iter().enumerate() {
            let row = i * 8;
            if row < 64 {
                pat.channels[0].rows[row] = Some(PatternCell {
                    note: Note::On(note), instrument: 0, volume: 48,
                    effect: Effect::None, effect_param: 0,
                });
                if i == 0 || i == 4 {
                    pat.channels[2].rows[row] = Some(PatternCell {
                        note: Note::On(note - 12), instrument: 1, volume: 32,
                        effect: Effect::None, effect_param: 0,
                    });
                }
            }
        }

        TrackerApp {
            song,
            current_pattern: 0,
            selected_channel: 0,
            selected_row: 0,
            edit_note: "C-4".into(),
            edit_instrument: "01".into(),
            edit_volume: "30".into(),
            edit_effect: "00".into(),
            edit_effect_param: "00".into(),
            status_message: "Ready. Click=Select  DblClick=Insert  RClick=Delete  Arrows=navigate  Enter=insert  Del=delete".into(),
            show_instrument_editor: false,
            show_sample_editor: false,
            current_file: None,
        }
    }

    fn parse_note(s: &str) -> Option<Note> {
        let s = s.trim().to_uppercase();
        if s == "..." || s == "OFF" || s.is_empty() {
            return Some(Note::Off);
        }
        if s == "===" || s == "CUT" {
            return Some(Note::Cut);
        }
        let notes = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
        for (i, name) in notes.iter().enumerate() {
            if s.starts_with(name) {
                let rest = &s[name.len()..];
                let octave: i32 = if !rest.is_empty() {
                    let mut oct_str = rest.to_string();
                    if oct_str.starts_with('-') {
                        oct_str = oct_str[1..].to_string();
                        let o: i32 = oct_str.parse().ok()?;
                        -o
                    } else {
                        oct_str.parse().ok()?
                    }
                } else {
                    4
                };
                let midi = (octave + 1) * 12 + i as i32;
                if midi >= 0 && midi <= 95 {
                    return Some(Note::On(midi as u8));
                }
            }
        }
        None
    }

    fn hex_to_u8(s: &str) -> Option<u8> {
        u8::from_str_radix(s.trim(), 16).ok()
    }

    fn insert_cell(&mut self, pattern: usize, channel: usize, row: usize) {
        let note = Self::parse_note(&self.edit_note).unwrap_or(Note::Off);
        let instrument = Self::hex_to_u8(&self.edit_instrument).unwrap_or(0);
        let volume = Self::hex_to_u8(&self.edit_volume).unwrap_or(0).min(64);
        let effect_u8 = Self::hex_to_u8(&self.edit_effect).unwrap_or(0);
        let effect_param = Self::hex_to_u8(&self.edit_effect_param).unwrap_or(0);
        let effect = Effect::from_u8(effect_u8);

        let cell = PatternCell { note, instrument, volume, effect, effect_param };

        if let Some(pat) = self.song.patterns.get_mut(pattern) {
            if let Some(ch) = pat.channels.get_mut(channel) {
                if row < ch.rows.len() {
                    ch.rows[row] = Some(cell);
                }
            }
        }
    }

    fn delete_cell(&mut self, pattern: usize, channel: usize, row: usize) {
        if let Some(pat) = self.song.patterns.get_mut(pattern) {
            if let Some(ch) = pat.channels.get_mut(channel) {
                if row < ch.rows.len() {
                    ch.rows[row] = None;
                }
            }
        }
    }

    fn get_cell_at(&self, pattern: usize, channel: usize, row: usize) -> Option<PatternCell> {
        self.song.patterns.get(pattern)
            .and_then(|p| p.channels.get(channel))
            .and_then(|ch| ch.rows.get(row))
            .and_then(|c| *c)
    }

    fn select_cell(&mut self, channel: usize, row: usize) {
        self.selected_channel = channel;
        self.selected_row = row;
        if let Some(cell) = self.get_cell_at(self.current_pattern, channel, row) {
            self.edit_note = cell.note.name();
            self.edit_instrument = format!("{:02X}", cell.instrument);
            self.edit_volume = format!("{:02X}", cell.volume);
            self.edit_effect = format!("{:01X}", cell.effect as u8);
            self.edit_effect_param = format!("{:02X}", cell.effect_param);
        }
    }

    fn cell_display(cell: Option<PatternCell>) -> (String, egui::Color32) {
        match cell {
            Some(c) => {
                let text = format!("{} {:02X} {:02X} {:01X}{:02X}",
                    c.note.name(), c.instrument, c.volume, c.effect as u8, c.effect_param);
                let color = match c.effect {
                    Effect::None => egui::Color32::from_rgb(180, 220, 180),
                    Effect::Arpeggio => egui::Color32::from_rgb(220, 180, 180),
                    Effect::Vibrato => egui::Color32::from_rgb(180, 180, 220),
                    Effect::Tremolo => egui::Color32::from_rgb(220, 220, 180),
                    _ => egui::Color32::from_rgb(200, 180, 220),
                };
                (text, color)
            }
            None => ("... .. .. 000".into(), egui::Color32::from_rgb(80, 80, 90)),
        }
    }
}

impl eframe::App for TrackerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) {
                let max = self.song.header.rows_per_pattern as usize - 1;
                self.select_cell(self.selected_channel, (self.selected_row + 1).min(max));
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                self.select_cell(self.selected_channel, self.selected_row.saturating_sub(1));
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                let max = self.song.header.num_channels as usize - 1;
                self.select_cell((self.selected_channel + 1).min(max), self.selected_row);
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                self.select_cell(self.selected_channel.saturating_sub(1), self.selected_row);
            }
            if i.key_pressed(egui::Key::Enter) {
                self.insert_cell(self.current_pattern, self.selected_channel, self.selected_row);
            }
            if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
                self.delete_cell(self.current_pattern, self.selected_channel, self.selected_row);
            }
        });

        // ---- TOP TOOLBAR ----
        egui::TopBottomPanel::top("toolbar").min_height(36.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Pattern: {}/{}", self.current_pattern, self.song.patterns.len()));
                if ui.button("+").clicked() {
                    let idx = self.song.add_pattern();
                    self.current_pattern = idx as usize;
                }

                ui.label("BPM:");
                ui.add(egui::DragValue::new(&mut self.song.header.bpm).range(40..=300));
                ui.label("Spd:");
                ui.add(egui::DragValue::new(&mut self.song.header.ticks_per_row).range(1..=32));
                ui.label("Ch:");
                ui.add(egui::DragValue::new(&mut self.song.header.num_channels).range(1..=8).update_while_editing(false));

                ui.separator();

                if ui.button("Instruments").clicked() {
                    self.show_instrument_editor = !self.show_instrument_editor;
                }
                if ui.button("Samples").clicked() {
                    self.show_sample_editor = !self.show_sample_editor;
                }
                if ui.button("New").clicked() {
                    self.song = Song::new(self.song.header.num_channels);
                    self.current_file = None;
                    self.current_pattern = 0;
                    self.selected_row = 0;
                    self.selected_channel = 0;
                    self.status_message = "New blank song".into();
                }
                if ui.button("Save As").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("GBA Song", &["gbasong"])
                        .set_file_name("song.gbasong")
                        .save_file()
                    {
                        let p = path.display().to_string();
                        match self.song.save_to_file(&p) {
                            Ok(()) => {
                                self.current_file = Some(p.clone());
                                self.status_message = format!("Saved: {}", p);
                            }
                            Err(e) => self.status_message = format!("Save error: {}", e),
                        }
                    }
                }
                if ui.button("Save").clicked() {
                    if let Some(ref path) = self.current_file.clone() {
                        match self.song.save_to_file(path) {
                            Ok(()) => self.status_message = format!("Saved: {}", path),
                            Err(e) => self.status_message = format!("Save error: {}", e),
                        }
                    }
                }
                if ui.button("Load").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("GBA Song", &["gbasong"])
                        .pick_file()
                    {
                        let p = path.display().to_string();
                        match Song::load_from_file(&p) {
                            Ok(s) => {
                                self.song = s;
                                self.current_file = Some(p.clone());
                                self.selected_row = 0;
                                self.status_message = format!("Loaded: {}", p);
                            }
                            Err(e) => self.status_message = format!("Load error: {}", e),
                        }
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(&self.status_message).color(egui::Color32::from_rgb(180, 180, 200)).small());
                });
            });
        });

        // ---- PATTERN ORDER SIDEBAR ----
        egui::SidePanel::left("order_panel")
            .resizable(false)
            .default_width(80.0)
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| { ui.heading("Order"); });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, &pat_idx) in self.song.song_order.iter().enumerate() {
                        let selected = i == self.current_pattern;
                        if ui.selectable_label(selected, format!("{:02X}: {:02X}", i, pat_idx)).clicked() {
                            self.current_pattern = pat_idx as usize;
                        }
                    }
                });
            });

        // ---- BOTTOM INPUT BAR ----
        egui::TopBottomPanel::bottom("input_bar").min_height(32.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Ch{} Row{:02X}:", self.selected_channel, self.selected_row));

                ui.label("Note:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_note)
                    .desired_width(45.0).font(egui::TextStyle::Monospace));
                ui.label("Inst:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_instrument)
                    .desired_width(30.0).font(egui::TextStyle::Monospace));
                ui.label("Vol:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_volume)
                    .desired_width(30.0).font(egui::TextStyle::Monospace));
                ui.label("Eff:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_effect)
                    .desired_width(25.0).font(egui::TextStyle::Monospace));
                ui.label("P:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_effect_param)
                    .desired_width(25.0).font(egui::TextStyle::Monospace));

                if ui.button("Insert").clicked() {
                    self.insert_cell(self.current_pattern, self.selected_channel, self.selected_row);
                }
                if ui.button("Delete").clicked() {
                    self.delete_cell(self.current_pattern, self.selected_channel, self.selected_row);
                }
                if ui.button("Clear All").clicked() {
                    if let Some(pat) = self.song.patterns.get_mut(self.current_pattern) {
                        for ch in &mut pat.channels {
                            for row in &mut ch.rows { *row = None; }
                        }
                    }
                    self.status_message = "Cleared pattern".into();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("Arrows=navigate  Enter=insert  Del=delete  DblClick=place")
                        .small().color(egui::Color32::from_rgb(120, 120, 140)));
                });
            });
        });

        // ---- MAIN PATTERN GRID ----
        egui::CentralPanel::default().show(ctx, |ui| {
            let num_channels = self.song.header.num_channels as usize;
            let rows_per_pattern = self.song.header.rows_per_pattern as usize;
            let pat_idx = self.current_pattern;

            let total_w = HEADER_W + rows_per_pattern as f32 * CELL_W;
            let total_h = HEADER_H + num_channels as f32 * CELL_H;

            egui::ScrollArea::both()
                .auto_shrink([false; 2])
                .show(ui, |ui| {
                    let origin = ui.min_rect().min;
                    let canvas = ui.painter().clone();
                    let mut cursor = origin;
                    cursor.y += HEADER_H;

                    // Draw headers row
                    {
                        let mut x = origin.x + HEADER_W;
                        for col in 0..rows_per_pattern {
                            let is_sel = col == self.selected_row;
                            let hr = egui::Rect::from_min_size(egui::pos2(x, origin.y), egui::vec2(CELL_W, HEADER_H));
                            canvas.rect_filled(hr, 0.0,
                                if is_sel { egui::Color32::from_rgb(50, 50, 70) }
                                else if col % 16 < 8 { egui::Color32::from_rgb(35, 35, 42) }
                                else { egui::Color32::from_rgb(42, 42, 50) });
                            canvas.text(hr.center(), egui::Align2::CENTER_CENTER,
                                format!("{:02X}", col), egui::FontId::monospace(11.0),
                                if is_sel { egui::Color32::YELLOW }
                                else { egui::Color32::from_rgb(150, 150, 160) });
                            x += CELL_W;
                        }
                    }

                    canvas.line_segment(
                        [egui::pos2(origin.x, cursor.y), egui::pos2(origin.x + total_w, cursor.y)],
                        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(80, 80, 90)),
                    );

                    // Channel rows with widget cells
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

                            let is_sel = ch == self.selected_channel && row == self.selected_row;
                            let cell = self.get_cell_at(pat_idx, ch, row);
                            let (cell_text, cell_color) = Self::cell_display(cell);

                            let bg = if is_sel {
                                egui::Color32::from_rgb(60, 60, 90)
                            } else if row % 16 < 8 {
                                egui::Color32::from_rgb(28, 28, 35)
                            } else {
                                egui::Color32::from_rgb(33, 33, 40)
                            };
                            canvas.rect_filled(cell_rect, 0.0, bg);

                            let txt = if is_sel { egui::Color32::WHITE } else { cell_color };
                            canvas.text(egui::pos2(cell_x + 4.0, row_y + CELL_H * 0.5),
                                egui::Align2::LEFT_CENTER, &cell_text, egui::FontId::monospace(10.0), txt);

                            if row > 0 && col_is_beat(row, 4) {
                                canvas.line_segment(
                                    [egui::pos2(cell_x, row_y), egui::pos2(cell_x, row_y + CELL_H)],
                                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(50, 50, 60)),
                                );
                            }

                            let cell_id = ui.make_persistent_id(&format!("cell_{}_{}_{}", pat_idx, ch, row));
                            let cell_resp = ui.interact(cell_rect, cell_id, egui::Sense::click_and_drag());

                            if cell_resp.double_clicked() {
                                self.insert_cell(pat_idx, ch, row);
                                self.selected_channel = ch;
                                self.selected_row = row;
                                self.status_message = format!("Inserted Ch{} Row{:02X}", ch, row);
                            } else if cell_resp.clicked() {
                                self.select_cell(ch, row);
                            }

                            if cell_resp.clicked_by(egui::PointerButton::Secondary) {
                                self.delete_cell(pat_idx, ch, row);
                                self.selected_channel = ch;
                                self.selected_row = row;
                                self.status_message = format!("Deleted Ch{} Row{:02X}", ch, row);
                            }

                            if cell_resp.dragged() {
                                if ch != self.selected_channel || row != self.selected_row {
                                    self.insert_cell(pat_idx, ch, row);
                                    self.selected_channel = ch;
                                    self.selected_row = row;
                                }
                            }
                        }

                        cursor.y += CELL_H;
                    }

                    let total_rect = egui::Rect::from_min_size(origin, egui::vec2(total_w, total_h));
                    ui.allocate_rect(total_rect, egui::Sense::hover());
                });
        });

        // ---- INSTRUMENT EDITOR ----
        if self.show_instrument_editor {
            egui::Window::new("Instrument Editor")
                .default_size([400.0, 350.0])
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (i, inst) in self.song.instruments.clone().iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("{:02X}: {}", i, inst.name));
                                ui.label(format!(" Vol:{} Sam:{}", inst.volume, inst.sample_index));
                                if ui.button("Sel").clicked() {
                                    self.edit_instrument = format!("{:02X}", i);
                                }
                            });
                        }
                    });
                    ui.separator();
                    if ui.button("Add Instrument").clicked() {
                        let n = self.song.instruments.len();
                        self.song.add_instrument((n % 8) as u8, &format!("Inst {}", n));
                    }
                });
        }

        // ---- SAMPLE EDITOR ----
        if self.show_sample_editor {
            egui::Window::new("Sample Editor")
                .default_size([400.0, 350.0])
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (i, s) in self.song.samples.iter().enumerate() {
                            ui.label(format!("{:02X}: {} | {} smp | {}Hz",
                                i, s.name, s.data.len(), s.sample_rate));
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("+Sine").clicked() {
                            self.song.add_sample(Sample::sine(&format!("Sine{}", self.song.samples.len()), 440.0, 2048));
                        }
                        if ui.button("+Square").clicked() {
                            self.song.add_sample(Sample::square(&format!("Sqr{}", self.song.samples.len()), 440.0, 2048));
                        }
                        if ui.button("+Saw").clicked() {
                            self.song.add_sample(Sample::sawtooth(&format!("Saw{}", self.song.samples.len()), 440.0, 2048));
                        }
                        if ui.button("+Noise").clicked() {
                            self.song.add_sample(Sample::noise(&format!("Noise{}", self.song.samples.len()), 2048));
                        }
                    });
                });
        }
    }
}

fn col_is_beat(col: usize, every: usize) -> bool {
    col % every == 0
}
