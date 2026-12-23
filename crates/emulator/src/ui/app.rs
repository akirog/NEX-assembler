use std::str::FromStr;
use crate::cpu::screen::Screen;
use crate::emulator_controller::{CpuInfo, ASCII_SCREEN_HEIGHT, ASCII_SCREEN_WIDTH};
use crate::ui::cli::EmuAppCli;
use eframe::egui;
use eframe::egui::{CentralPanel, Color32, FontData, FontDefinitions, Panel, RichText, Stroke, Ui, Vec2, Visuals};
use egui_extras::Column;
use pretty_num::PrettyNumber;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use crate::cpu::cpu::CpuExecutionState;

// Backgrounds
const BACKGROUND_WINDOW: Color32 = Color32::from_rgb(20, 20, 23);        // #141417
const BACKGROUND_PANEL: Color32 = Color32::from_rgb(26, 26, 30);         // #1a1a1e
const BACKGROUND_ZEBRA_ROW: Color32 = Color32::from_rgb(31, 31, 36);     // #1f1f24
const BACKGROUND_STACK_OR_BASE_POINTER_ROW: Color32 = Color32::from_rgb(50, 50, 55); // #323237
const BACKGROUND_INSTRUCTION_POINTER_ROW: Color32 = Color32::from_rgb(70, 55, 15);   // #46370f

// Buttons and lines
const _BACKGROUND_BUTTON: Color32 = Color32::from_rgb(34, 34, 39);        // #222227
const _BACKGROUND_BUTTON_HOVER: Color32 = Color32::from_rgb(44, 44, 50);  // #2c2c32
const _BACKGROUND_BUTTON_ACTIVE: Color32 = Color32::from_rgb(52, 52, 59); // #34343b
const _BORDER_BUTTON: Color32 = Color32::from_rgb(52, 52, 59);            // #34343b
const _BORDER_HAIRLINE: Color32 = Color32::from_rgb(43, 43, 49);          // #2b2b31
const _BORDER_FOCUS: Color32 = Color32::from_rgb(110, 170, 220);          // #6eaadc

// Text
pub const FOREGROUND_TEXT: Color32 = Color32::from_rgb(220, 220, 230);       // #dcdce6
const _FOREGROUND_SECONDARY_TEXT: Color32 = Color32::from_rgb(168, 168, 178); // #a8a8b2
const _FOREGROUND_TAG_TEXT: Color32 = Color32::from_rgb(180, 180, 189);   // #b4b4bd
const FOREGROUND_MUTED_TEXT: Color32 = Color32::from_rgb(141, 141, 151); // #8d8d97
const _FOREGROUND_ZERO_BYTE: Color32 = Color32::from_rgb(133, 133, 143);  // #85858f

// Memory view columns and state
const FOREGROUND_ADDRESS: Color32 = Color32::from_rgb(110, 170, 220);    // #6eaadc
const FOREGROUND_DECODED_TEXT: Color32 = Color32::from_rgb(130, 200, 130); // #82c882
const FOREGROUND_RUNNING: Color32 = Color32::from_rgb(130, 200, 130);    // #82c882

// Accent
const FOREGROUND_INSTRUCTION_POINTER: Color32 = Color32::from_rgb(255, 210, 90); // #ffd25a



pub struct EmulatorApp {
    cpu_data: CpuInfo,
    cli: EmuAppCli,
    mem_start: u32,
    mem_size: usize,
    info_receiver: Receiver<CpuInfo>,
    action_sender: Sender<EmuAppAction>,
    shutdown_requested: Arc<Mutex<bool>>,
    screen: Screen
}

impl EmulatorApp {
    pub fn new(info_receiver: Receiver<CpuInfo>, action_sender: Sender<EmuAppAction>, shutdown_requested: Arc<Mutex<bool>>, screen: Screen) -> EmulatorApp {
        let cli = EmuAppCli::new()
            .add_function(
                "step",
                "Step the emulator by one instruction",
                |action_sender, args| {
                    let Some(count) = args.get(1) else {
                        action_sender.send(EmuAppAction::Step(1)).unwrap();
                        return Ok(());
                    };
                    let Ok(count) = u32::from_str(count) else {
                        return Err("Could not parse step count".to_string());
                    };
                    action_sender.send(EmuAppAction::Step(count)).unwrap();
                    Ok(())
                }
            )
            .add_function(
                "run",
                "Run the emulator automatically",
                |action_sender, _args| {
                    action_sender.send(EmuAppAction::Run).unwrap();
                    Ok(())
                }
            )
            .add_function(
                "stop",
                "Stop automatic execution",
                |action_sender, _args| {
                    action_sender.send(EmuAppAction::Stop).unwrap();
                    Ok(())
                }
            );


        EmulatorApp {
            cli,
            cpu_data: CpuInfo::default(),
            mem_start: 0,
            mem_size: 0,
            info_receiver,
            action_sender,
            shutdown_requested,
            screen
        }
    }
}


impl eframe::App for EmulatorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if self.shutdown_requested.lock().unwrap().clone() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        let viewport_id = egui::ViewportId::from_hash_of("emulator_screen");
        let builder = egui::ViewportBuilder::default()
            .with_title("NEX emulator screen")
            .with_inner_size([(ASCII_SCREEN_WIDTH as f32)*8.*2., (ASCII_SCREEN_HEIGHT as f32)*8.*2.]);

        ui.show_viewport_immediate(viewport_id, builder, |ui, _class| {
            self.screen.draw(ui)
        });



        let mut font_definitions = FontDefinitions::default();

        font_definitions.font_data.insert(
            "jetbrains_mono".to_string(),
            Arc::new(FontData::from_static(include_bytes!("../../assets/fonts/JetBrainsMono/fonts/ttf/JetBrainsMono-Regular.ttf")))
        );

        for font_family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            font_definitions.families.get_mut(&font_family).unwrap()
                .insert(0, "jetbrains_mono".to_owned());
        }



        while let Ok(info) = self.info_receiver.try_recv() {
            self.cpu_data = info;
        }

        {
            let ctx = ui.ctx();

            ctx.set_visuals(Visuals::dark());
            ctx.global_style_mut(|v| v.visuals.panel_fill = BACKGROUND_PANEL);

            ctx.set_fonts(font_definitions);

            ctx.global_style_mut(|v| v.visuals.panel_fill = BACKGROUND_PANEL);
            ctx.global_style_mut(|v| v.visuals.extreme_bg_color = BACKGROUND_WINDOW);
            ctx.global_style_mut(|v| v.visuals.faint_bg_color = BACKGROUND_ZEBRA_ROW);
            ctx.global_style_mut(|v| v.visuals.override_text_color = Some(FOREGROUND_MUTED_TEXT));
        }



        let uniform_frame = egui::Frame::new()
            .inner_margin(Vec2::new(0.0, 8.0))
            .fill(BACKGROUND_PANEL);


        Panel::top("top_panel").show(ui, |ui| {
            self.draw_header_bar(ui);
        });
        Panel::bottom("Console").default_size(180.).min_size(120.).resizable(true).frame(uniform_frame).show(ui, |ui| {
            self.cli.draw(ui, &mut self.action_sender);
        });


        Panel::left("Registers").frame(uniform_frame).show(ui, |ui| {
            self.draw_registers(ui);
        });
        CentralPanel::default().frame(uniform_frame).show(ui, |ui| {
            self.draw_memory(ui);
        });

        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

impl EmulatorApp {
    fn draw_header_bar(&self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("NEX emulator")
                    .heading()
                    .strong()
            );

            ui.add_space(20.);
            ui.label("state: ");
            ui.label(RichText::new(format!("{}", self.cpu_data.state)).color(match self.cpu_data.state {
                CpuExecutionState::Running => FOREGROUND_RUNNING,
                CpuExecutionState::Paused => FOREGROUND_INSTRUCTION_POINTER,
            }));
            ui.add_space(20.);
            ui.label("instruction pointer: ");
            ui.label(RichText::new(format!("{:#010X}", self.cpu_data.instruction_pointer)).color(FOREGROUND_INSTRUCTION_POINTER));
            ui.add_space(20.);
            ui.label(format!("instructions per sec: {}", self.cpu_data.instr_per_sec.pretty_format()));
        });
    }

    fn draw_registers(&self, ui: &mut egui::Ui) {
        Panel::top("Registers").exact_size(30.).show(ui, |ui| {
            ui.label(RichText::new("Registers").heading().strong());
        });

        ui.vertical(|ui| {
            ui.style_mut().visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;

            egui_extras::TableBuilder::new(ui)
                .column(Column::exact(60.))
                .column(Column::remainder().at_least(180.))
                .body(|body| {
                    body.rows(20., 32, |mut row| {
                        let row_idx = row.index();

                       row.col(|ui| {
                           ui.label(format!("R{}:", row_idx));
                       });
                        row.col(|ui| {
                           ui.label(format!("{:#010X}", self.cpu_data.registers[row_idx]));
                        });
                    });
                });

        });
    }

    fn draw_memory(&mut self, ui: &mut egui::Ui) {
        Panel::top("Memory mode select").exact_size(30.).show(ui, |ui| {
            ui.label(RichText::new("Memory").heading().strong());
        });

        ui.vertical(|ui| {
            self.draw_mem_normal(ui)
        });

    }

    fn draw_mem_normal(&mut self, ui: &mut Ui) {
        let row_height = 20.;

        ui.vertical(|ui| {
            ui.style_mut().visuals.widgets.noninteractive.bg_stroke = Stroke::NONE;


            egui_extras::TableBuilder::new(ui)
                .column(Column::exact(120.0))
                .column(Column::exact(120.0))
                .column(Column::remainder())
                .body(|body| {
                    let row_count = 0x20000;
                    let old_mem_start = self.mem_start;
                    let old_mem_size = self.mem_size;

                    self.mem_start = u32::MAX;

                    body.rows(row_height, row_count, |mut row| {
                        let address = row.index() * 4;

                        if self.mem_start as usize > address {
                            self.mem_start = address as u32;
                        } else {
                            self.mem_size = (address - self.mem_start as usize) + 4;
                        }


                        let paint_color = if address == self.cpu_data.instruction_pointer as usize ||
                            [self.cpu_data.registers[30] as usize, self.cpu_data.registers[31] as usize]
                            .contains(&address)
                        {
                            Some(
                                if address == self.cpu_data.instruction_pointer as usize {
                                    BACKGROUND_INSTRUCTION_POINTER_ROW
                                } else {
                                    BACKGROUND_STACK_OR_BASE_POINTER_ROW
                                }
                            )
                        } else {
                            None
                        };

                        let paint_bg = move |ui: &mut Ui| {
                            if let Some(color) = paint_color {
                                let gapless_rect = ui.max_rect().expand2(0.5 * ui.spacing().item_spacing);
                                ui.painter().rect_filled(gapless_rect, 0.0, color);
                            };
                        };


                        row.col(|ui| {
                            paint_bg(ui);
                            ui.label(RichText::new(format!("{:#010X}", address)).color(FOREGROUND_ADDRESS));
                        });
                        row.col(|ui| {
                            paint_bg(ui);
                            ui.horizontal(|ui| {
                                for i in 0..4 {
                                    ui.label(RichText::new(format!("{:02X}", self.safe_mem_get(address + i))).color(FOREGROUND_TEXT));
                                }
                            });
                        });
                        row.col(|ui| {
                            paint_bg(ui);
                            ui.horizontal(|ui| {
                                for i in 0..4 {
                                    let value = self.safe_mem_get(address + i);
                                    ui.label(RichText::new(format!("{}{}", if !value.is_ascii_graphic() { '.' } else { value as char }, " ")).color(FOREGROUND_DECODED_TEXT));
                                }
                            });
                        });
                    });

                    if old_mem_start != self.mem_start || old_mem_size != self.mem_size {
                        self.action_sender.send(EmuAppAction::UpdateMemArea((self.mem_start, self.mem_size as u32))).unwrap();
                    }
                });
        });
    }



    fn safe_mem_get(&self, address: usize) -> u8 {
        if address < self.cpu_data.memory_slice_start as usize {
            return 0;
        }
        let index = address - self.cpu_data.memory_slice_start as usize;

        if index < self.cpu_data.memory_slice.len() {
            self.cpu_data.memory_slice[address - self.cpu_data.memory_slice_start as usize]
        } else {
            0
        }
    }
}


#[derive(Clone)]
pub enum EmuAppAction {
    Step(u32),
    Run,
    Stop,
    /// Address, Size
    UpdateMemArea((u32, u32)),
}
