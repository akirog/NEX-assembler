use crate::cpu::instruction_decoder::{CpuInstruction, CpuInstructionKind, ImmArithKind, ImmBranchKind, ImmOp, InstructionDecoder, JmpKind, RegArithKind, RegJumpKind, RegOp};
use crate::cpu::io_manager::{IoAction, IoManager};
use crate::cpu::mem_manager::MemoryManager;
use crate::emulator_controller::{CpuInfo, GpuMemUpdate};
use crate::ui::app::EmuAppAction;
use std::cmp::max;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use crate::cpu::screen::ScreenData;

pub const REGISTER_COUNT: usize = 32;


pub struct Cpu {
    instruction_decoder: InstructionDecoder,
    pub memory_manager: MemoryManager,
    pub io_manager: IoManager,
    registers: [u32; REGISTER_COUNT],
    pub instruction_pointer: u32,
    state: CpuExecutionState,
    info_sender: Sender<CpuInfo>,
    action_receiver: Receiver<EmuAppAction>,
    shutdown_requested: Arc<Mutex<bool>>
}



impl Cpu {
    pub fn new(
        info_sender: Sender<CpuInfo>,
        action_receiver: Receiver<EmuAppAction>,
        shutdown_requested: Arc<Mutex<bool>>,
        key_receiver: Receiver<u8>,
        screen_setting_sender: Sender<ScreenData>,
        state: CpuExecutionState,
    ) -> Cpu {
        Cpu {
            instruction_decoder: InstructionDecoder::new(),
            io_manager: IoManager::new(key_receiver, screen_setting_sender),
            memory_manager: MemoryManager::new(),
            registers: [0; REGISTER_COUNT],
            instruction_pointer: 0,
            state,
            info_sender,
            action_receiver,
            shutdown_requested,
        }
    }

    pub fn start(&mut self, mem_update_sender: Sender<GpuMemUpdate>) {
        self.memory_manager.gpu_mem_update_sender = Some(mem_update_sender);

        let mut last_data_send = Instant::now();
        let mut run_time = Duration::new(0, 0);
        let mut instructions = 0;

        let mut requested_mem_area = (0, 400);

        loop {
            if self.shutdown_requested.lock().unwrap().clone() {
                break
            }

            while let Ok(action) = self.action_receiver.try_recv() {
                match action {
                    EmuAppAction::Step(count) => {
                        for _ in 0..count {
                            let instruction = self.instruction_decoder.get_instruction(self.instruction_pointer, &self.memory_manager);
                            if self.execute_instruction(instruction) { break };
                        }
                    },
                    EmuAppAction::Run => {
                        run_time = Duration::new(0, 0);
                        instructions = 0;
                        self.state = CpuExecutionState::Running
                    },
                    EmuAppAction::Stop => {
                        self.state = CpuExecutionState::Paused
                    },
                    EmuAppAction::UpdateMemArea(area) => {
                        requested_mem_area = area;
                    },
                }
            }

            match self.state {
                CpuExecutionState::Paused => { std::thread::sleep(Duration::from_millis(20)); },
                CpuExecutionState::Running => {
                    let start_time = Instant::now();
                    const COUNT: usize = 500_000;
                    for _ in 0..COUNT {
                        let instruction = self.instruction_decoder.get_instruction(self.instruction_pointer, &self.memory_manager);
                        if self.execute_instruction(instruction) { break };
                    }
                    instructions += COUNT;
                    run_time += start_time.elapsed();
                }
            }

            if last_data_send.elapsed() > Duration::from_millis(33) {
                if self.memory_manager.ram().len() < (requested_mem_area.0 + requested_mem_area.1) as usize {
                    self.memory_manager.store_8(requested_mem_area.0 + requested_mem_area.1, 0);
                }

                let Ok(_) = self.info_sender.send(CpuInfo {
                    instruction_pointer: self.instruction_pointer,
                    registers: self.registers,
                    memory_slice: Box::from(self.memory_manager.ram().split_at(requested_mem_area.0 as usize).1.split_at(requested_mem_area.1 as usize).0),
                    memory_slice_start: requested_mem_area.0,
                    state: self.state.clone(),
                    instr_per_sec: (instructions as u128 / max(run_time.as_millis() / 1000, 1)) as u32,
                }) else {
                    *self.shutdown_requested.lock().unwrap() = true;
                    return;
                };
                last_data_send = Instant::now();
            }
        }
    }

    fn execute_instruction(&mut self, instruction: CpuInstruction) -> bool {
        let mut did_jump = false;

        let result = match instruction.kind {
            CpuInstructionKind::Imm { op, dst, src1, imm } => {
                self.run_imm_instr(op, dst, src1, imm, &mut did_jump);
                false
            },
            CpuInstructionKind::Reg { op, src1, src2, dst, flags } => {
                self.run_reg_instr(op, src1, src2, dst, flags, &mut did_jump)
            },
            CpuInstructionKind::Jmp { kind, addr } => {
                self.run_jmp_instr(kind, addr, &mut did_jump);
                false
            }
        };

        if !did_jump {
            self.instruction_pointer = self.instruction_pointer.wrapping_add(4);
        }

        result
    }

    fn run_imm_instr(&mut self, op: ImmOp, dst: u8, src1: u8, imm: u16, did_jump: &mut bool) {
        match op {
            ImmOp::Arith(kind) => {
                let imm = imm as i16 as i32;
                let val1 = self.get_reg(src1) as i32;

                let result = match kind {
                    ImmArithKind::ADD => val1.wrapping_add(imm),
                    ImmArithKind::ADDHI => (val1&0xFFFF).wrapping_add(imm<<16),
                    ImmArithKind::SUB => val1.wrapping_sub(imm),
                    ImmArithKind::MUL => val1.wrapping_mul(imm),
                    ImmArithKind::DIV => val1.wrapping_div(imm),
                    ImmArithKind::OR => val1 | imm,
                    ImmArithKind::SHL => val1.wrapping_shl(imm as u32),
                    ImmArithKind::SHR => val1.wrapping_shr(imm as u32),
                } as u32;

                self.set_reg(dst, result);
            },
            ImmOp::Branch(kind) => {
                let val1 = self.get_reg(dst);
                let val2 = self.get_reg(src1);

                let jump: bool = match kind {
                    ImmBranchKind::Unconditional => true,
                    ImmBranchKind::Greater => (val1 as i32) > (val2 as i32),
                    ImmBranchKind::GreaterOrEqual => (val1 as i32) >= (val2 as i32),
                    ImmBranchKind::Equal => val1 == val2,
                    ImmBranchKind::NotEqual => val1 != val2,
                    ImmBranchKind::Above => val1 > val2,
                    ImmBranchKind::AboveOrEqual => val1 >= val2,
                };

                if jump {
                    let jmp_addr = self.instruction_pointer as i32 + ((imm as i16 as i32) << 2);
                    self.instruction_pointer = jmp_addr as u32;
                    *did_jump = true;
                }
            },
            ImmOp::Mem(mem_fields) => {
                let addr = ((self.get_reg(src1) as i32) + (imm as i16 as i32)) as u32;

                if mem_fields.store {
                    let val = self.get_reg(dst);

                    if mem_fields.byte {
                        self.memory_manager.store_8(addr, (val&0xFF) as u8);
                    } else {
                        self.memory_manager.store_32(addr, val);
                    }
                } else {
                    let val = if mem_fields.byte {
                        self.memory_manager.load_8(addr) as u32
                    } else {
                        self.memory_manager.load_32(addr)
                    };

                    self.set_reg(dst, val);
                }
            }
        }
    }

    fn run_reg_instr(&mut self, op: RegOp, src1: u8, src2: u8, dst: u8, _flags: u16, did_jump: &mut bool) -> bool {
        match op {
            RegOp::Arith(kind) => {
                let val1 = self.get_reg(src1);
                let val2 = self.get_reg(src2);

                let result = match kind {
                    RegArithKind::ADD => (val1 as i32).wrapping_add(val2 as i32) as u32,
                    RegArithKind::SUB => (val1 as i32).wrapping_sub(val2 as i32) as u32,
                    RegArithKind::MUL => ((val1 as i32) * (val2 as i32)) as u32,
                    RegArithKind::DIV => ((val1 as i32) / (val2 as i32)) as u32,
                    RegArithKind::AND => val1 & val2,
                    RegArithKind::OR => val1 | val2,
                    RegArithKind::XOR => val1 ^ val2,
                    RegArithKind::SHL => val1 << val2,
                    RegArithKind::SHR => val1 >> val2,
                    RegArithKind::EQ => (val1 == val2) as u32,
                    RegArithKind::NE => (val1 != val2) as u32,
                    RegArithKind::LT => ((val1 as i32) < (val2 as i32)) as u32,
                    RegArithKind::LTE => ((val1 as i32) <= (val2 as i32)) as u32,
                    RegArithKind::NEG => -(val1 as i32) as u32,
                    RegArithKind::MOD => val1 % val2,
                };

                self.set_reg(dst, result);
            },
            RegOp::Jump(kind) => {
                let dst = self.get_reg(src1);

                match kind {
                    RegJumpKind::Jump => {},
                    RegJumpKind::JumpLink => { self.set_reg(31, self.instruction_pointer+4) }
                };

                self.instruction_pointer = dst;
                *did_jump = true;
            },
            RegOp::Io(kind) => {
                match self.io_manager.execute(kind, self.get_reg(src1), self.get_reg(src2)) {
                    IoAction::Halt => {
                        self.state = CpuExecutionState::Paused;
                        return true;
                    },
                    IoAction::StoreReg(val) => { self.set_reg(dst, val); },
                }
            },
            RegOp::Int => {

            }
        };

        false
    }

    fn run_jmp_instr(&mut self, kind: JmpKind, addr: u32, did_jump: &mut bool) {
        match kind {
            JmpKind::Jump => {},
            JmpKind::JumpLink => {
                self.set_reg(31, self.instruction_pointer + 4);
            }
        }

        let jmp_addr = self.instruction_pointer as i32 + ((addr as i32) << 2);
        self.instruction_pointer = jmp_addr as u32;
        *did_jump = true;
    }


    pub fn load_init_ram(&mut self, ram: String) {
        let data = std::fs::read(ram).unwrap();

        self.memory_manager.load_init_buff(data);
    }

    pub fn load_init_rom(&mut self, rom_path: String) {
        let data = std::fs::read(rom_path).unwrap();

        self.io_manager.load_rom(data);
    }

    fn get_reg(&self, reg: u8) -> u32 {
        match reg {
            0 => 0,
            _ => self.registers[reg as usize],
        }
    }

    fn set_reg(&mut self, reg: u8, val: u32) {
        match reg {
            0 => {},
            _ => self.registers[reg as usize] = val,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub enum CpuExecutionState {
    #[default]
    Paused,
    Running,
}

impl std::fmt::Display for CpuExecutionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CpuExecutionState::Paused => write!(f, "Paused"),
            CpuExecutionState::Running => write!(f, "Running"),
        }
    }
}