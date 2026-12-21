use crate::emulator_controller::{ASCII_SCREEN_HEIGHT, ASCII_SCREEN_WIDTH, SCREEN_HEIGHT, SCREEN_WIDTH};
use eframe::egui;
use eframe::egui::{Key, TextureOptions, Vec2};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

pub struct Screen {
    data_receiver: Receiver<ScreenData>,
    frame_buffer: Vec<u8>,
    texture: Option<egui::TextureHandle>,

    shutdown_requested: Arc<Mutex<bool>>,
    key_sender: Sender<u8>,

    screen_data: Vec<u8>,
    current_mode: ScreenMode,
    settings: [u32; 4],
}


impl Screen {
    pub fn new(
        data_receiver: Receiver<ScreenData>,
        shutdown_requested: Arc<Mutex<bool>>,
        key_sender: Sender<u8>,
    ) -> Self {
        Screen {
            frame_buffer: vec![0; (ASCII_SCREEN_WIDTH * 8 * ASCII_SCREEN_HEIGHT * 8 * 4) as usize],
            data_receiver,
            texture: None,

            shutdown_requested,
            key_sender,

            screen_data: vec![],
            current_mode: ScreenMode::Ascii8,
            settings: [0, 0xFFFFFFFF, 0xFF000000, 0]
        }
    }
}

impl Screen {
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *self.shutdown_requested.lock().as_deref_mut().unwrap() = true;
            return;
        }

        let should_redraw = self.get_data_from_cpu();
        self.check_keyboard_input(ui);
        if should_redraw {
            self.redraw_frame_buffer();
        }

        let (width, height) = self.get_curr_dimensions();

        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [width as usize, height as usize],
            &self.frame_buffer,
        );

        match &mut self.texture {
            Some(texture) => { texture.set(color_image, TextureOptions::NEAREST); }
            None => {
                self.texture = Some(ui.ctx().load_texture(
                    "emulator_screen",
                    color_image,
                    TextureOptions::NEAREST
                ));
            }
        }

        let choose_width = ui.available_height() / 9. > ui.available_width() / 16.;
        let scale_factor = (
            if choose_width { ui.available_width() } else { ui.available_height() } as u32 / if choose_width { width } else { height }
        ) as f32;

        let image = egui::Image::new(self.texture.as_ref().unwrap())
            .fit_to_exact_size(Vec2::new(width as f32 * scale_factor, height as f32 * scale_factor));
        ui.add(image);
    }


    fn check_keyboard_input(&mut self, ui: &mut egui::Ui) {

        for event in ui.input(|i| i.events.clone()) {
            match event {
                egui::Event::Text(text) => {
                    for char in text.chars() {
                        if char == '\n' {
                            self.key_sender.send(13).expect("Couldnt send character");
                        } else {
                            self.key_sender.send(char as u8).expect("Couldnt send character");
                        }
                    }
                },
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => {
                    if let Some(key) = match &key {
                        Key::ArrowLeft => Some(37),
                        Key::ArrowUp => Some(38),
                        Key::ArrowRight => Some(39),
                        Key::ArrowDown => Some(40),
                        Key::Backspace => Some(8),
                        _ => None,
                    } {
                        self.key_sender.send(key).expect("Couldnt send character");
                    };
                },
                _ => {},
            }
        }

    }


    fn get_data_from_cpu(&mut self) -> bool {
        let mut should_redraw = false;

        while let Ok(setting) = self.data_receiver.try_recv() {
            match setting {
                ScreenData::Setting { option, value } => {
                    if option == 0 {
                        // Change mode
                        let old_mode = self.current_mode.clone();

                        match value {
                            0 => {
                                self.current_mode = ScreenMode::Ascii8;
                                self.frame_buffer.resize((ASCII_SCREEN_WIDTH * 8 * ASCII_SCREEN_HEIGHT * 8 * 4) as usize, 0);
                            },
                            1 => {
                                self.current_mode = ScreenMode::Ascii32;
                                self.frame_buffer.resize((ASCII_SCREEN_WIDTH * 8 * ASCII_SCREEN_HEIGHT * 8 * 4) as usize, 0);
                            }
                            3 => {
                                self.current_mode = ScreenMode::Pixel32;
                                self.frame_buffer.resize((SCREEN_WIDTH * SCREEN_HEIGHT * 4) as usize, 0);
                            },
                            _ => panic!("Invalid screen mode received.")
                        }

                        if std::mem::discriminant(&old_mode) != std::mem::discriminant(&self.current_mode) {
                            should_redraw = true;
                        }
                    } else {
                        self.settings[option as usize - 1] = value;
                        should_redraw = true;
                    }
                }
                ScreenData::Data(data) => {
                    self.screen_data = data.to_vec();
                    should_redraw = true;
                }
            }
        }

        should_redraw
    }

    fn redraw_frame_buffer(&mut self) {
        match self.current_mode {
            ScreenMode::Pixel32 => {
                let frame_len = self.frame_buffer.len();
                if self.screen_data.len() >= frame_len {
                    let start = self.settings[0] as usize;
                    self.frame_buffer.copy_from_slice(&self.screen_data.as_slice()[start..start+frame_len]);
                }
            }
            ScreenMode::Ascii8 => {
                render_ascii8(&mut self.frame_buffer, self.settings[1], self.settings[2], self.screen_data.as_slice());
            }
            ScreenMode::Ascii32 => {
                render_ascii_32(&mut self.frame_buffer, self.screen_data.as_slice());
            }
        }
    }

    fn get_curr_dimensions(&self) -> (u32, u32) {
        match self.current_mode {
            ScreenMode::Pixel32 => (SCREEN_WIDTH, SCREEN_HEIGHT),
            ScreenMode::Ascii8 => (ASCII_SCREEN_WIDTH * 8, ASCII_SCREEN_HEIGHT * 8),
            ScreenMode::Ascii32 => (ASCII_SCREEN_WIDTH * 8, ASCII_SCREEN_HEIGHT * 8),
        }
    }
}


fn render_ascii8(frame: &mut [u8], foreground_color: u32, background_color: u32, data: &[u8]) {
    const CHAR_WIDTH: usize = 8;
    const CHAR_HEIGHT: usize = 8;

    let mut curr_x = 0;
    let mut curr_y = 0;

    for d in data {
        let c = *d as char;
        let bitmap = get_char_bitmap(c);

        for (y, row) in bitmap.iter().enumerate() {
            for x in 0..CHAR_WIDTH {
                let active = row >> x & 1 == 1;

                let color = if active { foreground_color } else { background_color };

                let index =
                    (
                        (curr_x + x) +
                        (curr_y + y) * ASCII_SCREEN_WIDTH as usize * 8
                    ) * 4;

                if index + 4 > frame.len() {
                    return;
                }

                frame[index + 0] = (color >> 0) as u8;
                frame[index + 1] = (color >> 8) as u8;
                frame[index + 2] = (color >> 16) as u8;
                frame[index + 3] = (color >> 24) as u8;
            }
        }

        curr_x += CHAR_WIDTH;
        if curr_x + CHAR_WIDTH > ASCII_SCREEN_WIDTH as usize * CHAR_WIDTH {
            curr_x = 0;
            curr_y += CHAR_HEIGHT;
        }
    }
}

fn render_ascii_32(frame: &mut [u8], data: &[u8]) {
    const CHAR_WIDTH: usize = 8;
    const CHAR_HEIGHT: usize = 8;
    const BYTES_PER_CHAR: usize = 4;

    let mut curr_x = 0;
    let mut curr_y = 0;

    for i in 0..data.len()/BYTES_PER_CHAR {
        let idx = i*BYTES_PER_CHAR;
        if data.len() < idx { return; }

        let foreground_rg = data[idx+2];
        let split_br = data[idx+1];
        let background_gb = data[idx];

        // Now foreground rg has 0xRG
        // Split br has 0xBR
        // background gb has 0xGB

        let small_foreground_color: u32 =
                (((foreground_rg as u32) & 0xF) << 4) |
                ((foreground_rg as u32) >> 4) |
                (((split_br as u32) & 0xF0) << 4);

        let small_background_color: u32 =
            (((background_gb as u32) & 0xF) << 8) |
            ((background_gb as u32) & 0xF0) |
            ((split_br as u32) & 0xF);

        // Now foreground color has 0xBGR and needs 0xAABBGGRR, alpha as 0xFF, same for background
        let mut foreground_color: u32 = 0;
        let mut background_color: u32 = 0;

        for n in 0..12 {
            let foreground_bit = ((small_foreground_color >> n) & 0b1) * 0b11;
            foreground_color |= foreground_bit << 2*n;

            let background_bit = ((small_background_color >> n) & 0b1) * 0b11;
            background_color |= background_bit << 2*n;
        }

        foreground_color = foreground_color | 0xFF << 24;
        background_color = background_color | 0xFF << 24;


        let c = data[idx+3] as char;
        let bitmap = get_char_bitmap(c);

        for (y, row) in bitmap.iter().enumerate() {
            for x in 0..CHAR_WIDTH {
                let active = row >> x & 1 == 1;

                let color = if active { foreground_color } else { background_color };

                let index = ((curr_x + x) +
                            (curr_y + y) * ASCII_SCREEN_WIDTH as usize * 8
                    ) * 4;

                if index + 4 > frame.len() {
                    return;
                }

                frame[index + 0] = (color >> 0) as u8;
                frame[index + 1] = (color >> 8) as u8;
                frame[index + 2] = (color >> 16) as u8;
                frame[index + 3] = (color >> 24) as u8;
            }
        }

        curr_x += CHAR_WIDTH;
        if curr_x + CHAR_WIDTH > ASCII_SCREEN_WIDTH as usize * CHAR_WIDTH {
            curr_x = 0;
            curr_y += CHAR_HEIGHT;
        }
    }
}


fn get_char_bitmap(c: char) -> [u8; 8] {
    let val = c as u8;
    match val {
        0 => [0; 8],
        1..32 => font8x8::legacy::BLOCK_LEGACY[val as usize - 1],
        32..127 => font8x8::legacy::BASIC_LEGACY[val as usize],
        127 => font8x8::legacy::BLOCK_LEGACY[31],
        128..=u8::MAX => font8x8::legacy::BOX_LEGACY[val as usize - 128],
    }
}


#[derive(Clone)]
enum ScreenMode {
    Ascii8,
    Ascii32,
    Pixel32,
}



pub enum ScreenData {
    Data(Box<[u8]>),
    Setting {
        option: u8,
        value: u32,
    }
}