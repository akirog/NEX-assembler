use crate::ui::app::{EmuAppAction, FOREGROUND_TEXT};
use eframe::egui;
use eframe::egui::{CentralPanel, Color32, Panel, RichText, ScrollArea, Stroke, TextEdit, Vec2};
use std::cmp::{max, min};
use std::collections::HashMap;
use std::sync::mpsc::Sender;

pub type CommandCallback = fn(&mut Sender<EmuAppAction>, &[&str]) -> Result<(), String>;

struct Command {
    help_message: String,
    execute: CommandCallback
}


pub struct EmuAppCli {
    command_history: Vec<String>,
    command_pointer: Option<usize>,
    console_lines: Vec<String>,
    console_input: String,
    pub cursor_pos: usize,
    commands: HashMap<String, Command>
}

impl EmuAppCli {
    pub fn new() -> Self {
        Self {
            command_history: Vec::new(),
            command_pointer: None,
            console_lines: vec!["NEX emulator. type help for commands.".to_string()],
            console_input: String::new(),
            cursor_pos: 0,
            commands: HashMap::new()
        }
    }

    pub fn add_function(
        mut self,
        name: &str,
        help_message: &str,
        execute: CommandCallback
    ) -> Self {
        self.commands.insert(
            name.to_string(),
            Command {
                help_message: help_message.to_string(),
                execute
            }
        );

        self
    }

    pub fn draw(&mut self, ui: &mut egui::Ui, action_sender: &mut Sender<EmuAppAction>) {
        Panel::top("Console title").show(ui, |ui| {
            ui.label(RichText::new("Console").strong());
        });


        Panel::bottom("Console input").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.visuals_mut().selection.stroke = Stroke::NONE;
                ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
                let response = ui.add(TextEdit::singleline(&mut self.console_input)
                    .prefix("> ")
                    .text_color(FOREGROUND_TEXT)
                    .background_color(Color32::TRANSPARENT)
                    .margin(Vec2::new(0.0, 0.0))
                );

                if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.handle_enter(action_sender).unwrap();
                    response.request_focus();
                } else {
                    if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        self.select_prev();
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        self.select_next();
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
                        self.move_cursor_left();
                    } else if ui.input(|i| i.key_pressed(egui::Key::ArrowRight)) {
                        self.move_cursor_right();
                    };
                }
            });
        });

        CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink(false)
                .show(ui, |ui| {
                    for console_line in &self.console_lines {
                        ui.label(console_line);
                    }
                });
        });
    }

    pub fn print_line(&mut self, text: &str) {
        self.console_lines.push(text.to_string());
    }

    fn select_prev(&mut self) {
        if let Some(old_idx) = self.command_pointer {
            self.command_pointer = Some(old_idx.saturating_sub(1));
        } else {
            let curr_len = self.command_history.len();
            self.command_pointer = if curr_len == 0 { None } else {
                Some(curr_len - 1)
            };
        }

        if let Some(i) = self.command_pointer {
            self.console_input = self.command_history.get(i).unwrap_or(&"".to_string()).to_string();
        }
    }

    fn select_next(&mut self) {
        if let Some(old_idx) = self.command_pointer {
            let i = old_idx + 1;
            self.command_pointer = Some(i);

            if i >= self.command_history.len() {
                self.command_pointer = None;
                self.console_input = "".to_string();
                return;
            }

            self.console_input = self.command_history[i].to_string();
        }
    }

    fn move_cursor_left(&mut self) {
        let pos = self.clamp_cursor(self.cursor_pos.saturating_sub(1));
        self.cursor_pos = pos;
    }

    fn move_cursor_right(&mut self) {
        let pos = self.clamp_cursor(self.cursor_pos.saturating_add(1));
        self.cursor_pos = pos;
    }

    fn clamp_cursor(&self, pos: usize) -> usize {
        min(max(0, pos), self.console_input.len())
    }

    fn handle_enter(&mut self, action_sender: &mut Sender<EmuAppAction>) -> Result<Option<EmuAppAction>, String> {
        let input = self.console_input.clone();
        self.console_input = String::new();
        self.cursor_pos = 0;

        self.command_pointer = None;

        self.command_history.push(input.clone());
        self.console_lines.push(format!("> {}", input));

        let parts = input.split_whitespace().collect::<Vec<_>>();
        if parts.len() < 1 { return Ok(None); }

        let command_name = parts[0];
        if command_name == "help" {
            self.print_line("Available commands:");
            let keys = self.commands.keys().map(|k| k.clone()).collect::<Vec<String>>();
            for name in keys {
                let command = self.commands.get(&name).unwrap();
                self.print_line(format!("{} - {}", name, command.help_message).as_str());
            }
            return Ok(None);
        }

        if let Some(command) = self.commands.get(command_name) {
            if let Err(e) = (command.execute)(action_sender, parts.as_slice()) {
                return Err(e);
            }
        } else {
            self.print_line(format!("unknown command: {}", command_name).as_str());
        };

        Ok(None)
    }
}