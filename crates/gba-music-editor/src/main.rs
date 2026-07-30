use eframe::egui;
use gba_music_core::{
    Effect, Note, PatternCell, Sample, Song,
};
use gba_music_engine::AudioEngine;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 768.0])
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
    engine: Option<AudioEngine>,
    current_pattern: usize,
    current_row: usize,
    edit_note: String,
    edit_instrument: String,
    edit_volume: String,
    edit_effect: String,
    edit_effect_param: String,
    status_message: String,
    show_instrument_editor: bool,
    show_sample_editor: bool,
}

impl Default for TrackerApp {
    fn default() -> Self {
        let mut song = Song::new(4);
        song.add_instrument(0, "Instrument 1");
        song.add_sample(Sample::sine("Sine", 440.0, 2048));
        song.add_sample(Sample::square("Square", 440.0, 2048));
        song.add_sample(Sample::sawtooth("Saw", 440.0, 2048));
        song.add_sample(Sample::noise("Noise", 2048));
        song.add_instrument(1, "Instrument 2");
        song.add_instrument(2, "Instrument 3");
        song.add_instrument(3, "Instrument 4");

        let pat = song.patterns.get_mut(0).unwrap();
        let notes = [48, 50, 52, 53, 55, 57, 59, 60];
        for (i, &note) in notes.iter().enumerate() {
            let row = i * 8;
            if row < 64 {
                pat.channels[0].rows[row] = Some(PatternCell {
                    note: Note::On(note),
                    instrument: 0,
                    volume: 48,
                    effect: Effect::None,
                    effect_param: 0,
                });
                if i == 0 || i == 4 {
                    pat.channels[2].rows[row] = Some(PatternCell {
                        note: Note::On(note - 12),
                        instrument: 1,
                        volume: 32,
                        effect: Effect::None,
                        effect_param: 0,
                    });
                }
            }
        }

        TrackerApp {
            song,
            engine: None,
            current_pattern: 0,
            current_row: 0,
            edit_note: "C-4".into(),
            edit_instrument: "01".into(),
            edit_volume: "30".into(),
            edit_effect: "00".into(),
            edit_effect_param: "00".into(),
            status_message: String::new(),
            show_instrument_editor: false,
            show_sample_editor: false,
        }
    }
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

        let pat = song.patterns.get_mut(0).unwrap();
        let notes = [48, 50, 52, 53, 55, 57, 59, 60];
        for (i, &note) in notes.iter().enumerate() {
            let row = i * 8;
            if row < 64 {
                pat.channels[0].rows[row] = Some(PatternCell {
                    note: Note::On(note),
                    instrument: 0,
                    volume: 48,
                    effect: Effect::None,
                    effect_param: 0,
                });
                if i == 0 || i == 4 {
                    pat.channels[2].rows[row] = Some(PatternCell {
                        note: Note::On(note - 12),
                        instrument: 1,
                        volume: 32,
                        effect: Effect::None,
                        effect_param: 0,
                    });
                }
            }
        }

        TrackerApp {
            song,
            engine: None,
            current_pattern: 0,
            current_row: 0,
            edit_note: "C-4".into(),
            edit_instrument: "01".into(),
            edit_volume: "30".into(),
            edit_effect: "00".into(),
            edit_effect_param: "00".into(),
            status_message: String::new(),
            show_instrument_editor: false,
            show_sample_editor: false,
        }
    }

    fn start_engine(&mut self) {
        if self.engine.is_none() {
            let song = self.song.clone();
            match AudioEngine::new(song) {
                Ok(engine) => {
                    engine.play();
                    self.engine = Some(engine);
                    self.status_message = "Playing...".into();
                }
                Err(e) => {
                    self.status_message = format!("Audio error: {}", e);
                }
            }
        } else if let Some(ref engine) = self.engine {
            if let Ok(mut player) = engine.player().lock() {
                let state = player.state;
                if state == gba_music_engine::PlayState::Playing {
                    player.pause();
                    self.status_message = "Paused".into();
                } else {
                    player.current_order = 0;
                    player.current_row = 0;
                    player.current_tick = 0;
                    for ch in &mut player.channels {
                        ch.reset();
                    }
                    player.state = gba_music_engine::PlayState::Playing;
                    self.status_message = "Playing...".into();
                }
            }
        }
    }

    fn stop_engine(&mut self) {
        if let Some(ref engine) = self.engine {
            engine.stop();
            self.status_message = "Stopped".into();
        }
    }

    fn parse_note(s: &str) -> Option<Note> {
        let s = s.trim().to_uppercase();
        if s == "..." || s == "OFF" {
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
                        -(o)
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

        let cell = PatternCell {
            note,
            instrument,
            volume,
            effect,
            effect_param,
        };

        if let Some(ref engine) = self.engine {
            engine.set_cell(pattern, channel, row, Some(cell));
        } else if let Some(pat) = self.song.patterns.get_mut(pattern) {
            if let Some(ch) = pat.channels.get_mut(channel) {
                if row < ch.rows.len() {
                    ch.rows[row] = Some(cell);
                }
            }
        }
    }

    fn delete_cell(&mut self, pattern: usize, channel: usize, row: usize) {
        if let Some(ref engine) = self.engine {
            engine.set_cell(pattern, channel, row, None);
        } else if let Some(pat) = self.song.patterns.get_mut(pattern) {
            if let Some(ch) = pat.channels.get_mut(channel) {
                if row < ch.rows.len() {
                    ch.rows[row] = None;
                }
            }
        }
    }

    fn get_cell_at(&self, pattern: usize, channel: usize, row: usize) -> Option<PatternCell> {
        self.song
            .patterns
            .get(pattern)
            .and_then(|p| p.channels.get(channel))
            .and_then(|ch| ch.rows.get(row))
            .and_then(|c| *c)
    }
}

impl eframe::App for TrackerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint();

        // Update row tracking from engine
        if let Some(ref engine) = self.engine {
            if let Ok(player) = engine.player().lock() {
                self.current_row = player.current_row as usize;
            }
        }

        // Keyboard shortcuts
        ctx.input(|i| {
            if i.key_pressed(egui::Key::Space) {
                self.start_engine();
            }
            if i.key_pressed(egui::Key::Escape) {
                self.stop_engine();
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                let max_row = self.song.header.rows_per_pattern as usize - 1;
                self.current_row = (self.current_row + 1).min(max_row);
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                self.current_row = self.current_row.saturating_sub(1);
            }
        });

        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("▶ Play/Pause").clicked() {
                    self.start_engine();
                }
                if ui.button("■ Stop").clicked() {
                    self.stop_engine();
                }

                ui.separator();

                ui.label(format!("Pattern: {}/{}", self.current_pattern, self.song.patterns.len()));
                if ui.button("+").clicked() {
                    let idx = self.song.add_pattern();
                    self.current_pattern = idx as usize;
                }

                ui.separator();

                ui.label("BPM:");
                ui.add(egui::DragValue::new(&mut self.song.header.bpm).range(40..=300));

                ui.label("Speed:");
                ui.add(egui::DragValue::new(&mut self.song.header.ticks_per_row).range(1..=32));

                ui.separator();

                if ui.button("Inst. Editor").clicked() {
                    self.show_instrument_editor = !self.show_instrument_editor;
                }
                if ui.button("Save").clicked() {
                    if let Err(e) = self.song.save_to_file("song.gbasong") {
                        self.status_message = format!("Save error: {}", e);
                    } else {
                        self.status_message = "Saved to song.gbasong".into();
                    }
                }
                if ui.button("Load").clicked() {
                    match Song::load_from_file("song.gbasong") {
                        Ok(song) => {
                            self.song = song;
                            self.current_row = 0;
                            self.status_message = "Loaded song.gbasong".into();
                        }
                        Err(e) => {
                            self.status_message = format!("Load error: {}", e);
                        }
                    }
                }

                ui.separator();
                ui.label(&self.status_message);
            });
        });

        egui::SidePanel::left("pattern_nav").resizable(false).show(ctx, |ui| {
            ui.label("Order");
            ui.separator();
            for (i, &pat_idx) in self.song.song_order.iter().enumerate() {
                let selected = i == self.current_pattern;
                let text = format!("{:02X}: {:02X}", i, pat_idx);
                if ui.selectable_label(selected, text).clicked() {
                    self.current_pattern = pat_idx as usize;
                }
            }
        });

        egui::TopBottomPanel::bottom("input_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Note:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_note).desired_width(40.0));
                ui.label("Inst:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_instrument).desired_width(30.0));
                ui.label("Vol:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_volume).desired_width(30.0));
                ui.label("Eff:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_effect).desired_width(30.0));
                ui.label("Param:");
                ui.add(egui::TextEdit::singleline(&mut self.edit_effect_param).desired_width(30.0));

                if ui.button("Insert").clicked() {
                    self.insert_cell(self.current_pattern, 0, self.current_row);
                }
                if ui.button("Delete").clicked() {
                    self.delete_cell(self.current_pattern, 0, self.current_row);
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let num_channels = self.song.header.num_channels as usize;
            let rows_per_pattern = self.song.header.rows_per_pattern as usize;

            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Row");
                    for ch in 0..num_channels {
                        ui.label(format!("  Ch{}  ", ch));
                    }
                });
                ui.separator();

                for row in 0..rows_per_pattern {
                    let is_current = row == self.current_row;
                    let bg = if is_current {
                        Some(egui::Color32::from_rgb(40, 40, 60))
                    } else if row % 16 < 8 {
                        Some(egui::Color32::from_rgb(30, 30, 35))
                    } else {
                        Some(egui::Color32::from_rgb(35, 35, 40))
                    };

                    let frame = egui::Frame::default()
                        .fill(bg.unwrap_or(egui::Color32::BLACK))
                        .inner_margin(egui::vec2(2.0, 0.0));

                    frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_height(16.0);
                            ui.label(format!("{:02X} ", row));

                            if ui.interact(
                                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(400.0, 16.0)),
                                ui.next_auto_id(),
                                egui::Sense::click(),
                            ).clicked() {
                                self.current_row = row;
                            }

                            for ch in 0..num_channels {
                                let cell = self.get_cell_at(self.current_pattern, ch, row);
                                let text = match cell {
                                    Some(c) => format!(
                                        "{} {:02X} {:02X} {:01X}{:02X}",
                                        c.note.name(),
                                        c.instrument,
                                        c.volume,
                                        c.effect as u8,
                                        c.effect_param
                                    ),
                                    None => "... .. .. 000".to_string(),
                                };

                                let (_, resp) = ui.allocate_exact_size(
                                    egui::vec2(130.0, 16.0),
                                    egui::Sense::click(),
                                );
                                if resp.clicked() {
                                    // Select this channel for editing
                                    if let Some(cell) = cell {
                                        self.edit_note = cell.note.name();
                                        self.edit_instrument = format!("{:02X}", cell.instrument);
                                        self.edit_volume = format!("{:02X}", cell.volume);
                                        self.edit_effect = format!("{:01X}", cell.effect as u8);
                                        self.edit_effect_param = format!("{:02X}", cell.effect_param);
                                    }
                                    self.current_row = row;
                                }

                                if is_current {
                                    ui.colored_label(egui::Color32::YELLOW, &text);
                                } else {
                                    ui.colored_label(egui::Color32::LIGHT_GRAY, &text);
                                }
                            }
                        });
                    });
                }
            });
        });

        // Instrument editor window
        if self.show_instrument_editor {
            egui::Window::new("Instrument Editor")
                .default_size([400.0, 300.0])
                .show(ctx, |ui| {
                    for (i, inst) in self.song.instruments.clone().iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{:02X}: {}", i, inst.name));
                            ui.label(format!("Vol: {}", inst.volume));
                            ui.label(format!("Note: {}", inst.base_note));
                            if ui.button("Edit").clicked() {
                                self.edit_instrument = format!("{:02X}", i);
                            }
                        });
                    }
                });
        }

        // Sample editor window
        if self.show_sample_editor {
            egui::Window::new("Sample Editor")
                .default_size([400.0, 300.0])
                .show(ctx, |ui| {
                    for (i, sample) in self.song.samples.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{:02X}: {} ({} samples)", i, sample.name, sample.data.len()));
                        });
                    }

                    ui.separator();

                    if ui.button("Add Sine Wave").clicked() {
                        let s = Sample::sine(&format!("Sine {}", self.song.samples.len()), 440.0, 2048);
                        self.song.add_sample(s);
                    }
                    if ui.button("Add Square Wave").clicked() {
                        let s = Sample::square(&format!("Square {}", self.song.samples.len()), 440.0, 2048);
                        self.song.add_sample(s);
                    }
                    if ui.button("Add Saw Wave").clicked() {
                        let s = Sample::sawtooth(&format!("Saw {}", self.song.samples.len()), 440.0, 2048);
                        self.song.add_sample(s);
                    }
                    if ui.button("Add Noise").clicked() {
                        let s = Sample::noise(&format!("Noise {}", self.song.samples.len()), 2048);
                        self.song.add_sample(s);
                    }
                });
        }
    }
}
