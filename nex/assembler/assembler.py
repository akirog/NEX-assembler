import math
import operator
import re
import struct
import argparse
from dataclasses import dataclass
from pathlib import Path
from typing import Any, List, Dict
from ..errors import AssembleError


INSTR_LENGTHS = {
    "R_ALU":    1,
    "I_ALU":    1,
    "MOV":      2,
    "R_JUMP":   1,
    "IO":       1,
    "INT":      1,
    "MEM":      1,
    "BRANCH":   1,
    "JUMP":     1,
}


REG_OPS = {
    "alu":  0b000000,
    "jr":   0b000001,
    "jrl":  0b000010,
    "io":   0b000011,
    "int":  0b011001,
}

IMM_OPS = {
    "storeb":   0b111,
    "store":    0b101,
    "loadb":    0b110,
    "load":     0b100,
}

JMP_OPS = {
    "j":    0b010111,
    "jal":  0b011000,
}


INT_OPS = {
    "trigint": 0b000,
    "getint": 0b001,
    "setvec":  0b010,
    "iret":    0b011,
    "getra":   0b100,
    "setra":   0b101,
}


"""
b
bl
blt
bg
bgt
ble
bge
be
beq
bne
blu
bltu
bgu
bgtu
bleu
bgeu
"""

BRANCH_OPS = {
    "b":    0b010000,
    "bg":   0b010001,
    "bgt":  0b010001,
    "bl":   0b010001,
    "blt":  0b010001,
    "ble":  0b010010,
    "bge":  0b010010,
    "be":   0b010011,
    "beq":  0b010011,
    "bne":  0b010100,
    "bgu":  0b010101,
    "bgtu": 0b010101,
    "blu":  0b010101,
    "bltu": 0b010101,
    "bleu": 0b010110,
    "bgeu": 0b010110
}

BRANCH_SWAPS = {
    "bl": "bg",
    "blt": "bg",
    "ble": "bge",
    "blte": "bge",
    "blu": "bgu",
    "bltu": "bgu",
    "bleu": "bgeu"
}

REG_ALU_OPS = {
    "add":  0b0000,
    "sub":  0b0001,
    "and":  0b0010,
    "or":   0b0011,
    "xor":  0b0100,
    "neg":  0b0101,
    "shl":  0b0110,
    "shr":  0b0111,
    "mul":  0b1000,
    "div":  0b1001,
    "mod":  0b1010,
    "lt":   0b1011,
    "gt":   0b1011,
    "lte":  0b1100,
    "gte":  0b1100,
    "le":   0b1100,
    "ge":   0b1100,
    "eq":   0b1101,
    "ne":   0b1110,
}

REG_ALU_OP_SWAPS = {
    "gt": "lt",
    "ge": "le",
}

IMM_ALU_OPS = {
    "addi":  0b1000,
    "addhi": 0b1001,
    "ori":   0b1010,
    "subi":  0b1011,
    "shli":  0b1100,
    "shri":  0b1101,
    "muli":  0b1110,
    "divi":  0b1111,
}

# Registers aliases
REGISTER_ALIASES = {
    "zero": 0,
    "at":   1,
    "v0":   2,
    "v1":   3,
    "a0":   4,
    "a1":   5,
    "a2":   6,
    "a3":   7,
    "t0":   8,
    "t1":   9,
    "t2":   10,
    "t3":   11,
    "t4":   12,
    "t5":   13,
    "t6":   14,
    "t7":   15,
    "t8":   16,
    "t9":   17,
    "t10":  18,
    "t11":  19,
    "t12":  20,
    "t13":  21,
    "t14":  22,
    "t15":  23,
    "t16":  24,
    "t17":  25,
    "k0":   26,
    "k1":   27,
    "gp":   28,
    "sp":   29,
    "bp":   30,
    "ra":   31,
}


IO_ALIASES = {
    "HALT": 0,
    "KEYBOARD": 1,
    "SCREEN": 2,
    "TIME": 3,
    "ROM": 4,
    "SSDR": 5,
    "SSDW": 6,
}

class Instruction:
    def __init__(self):
        self.instr_text = ""

    def to_bytes(self) -> int:
        raise NotImplementedError("To bytes not implemented on base class")


class RegInstruction(Instruction):
    def __init__(self, opcode: int = 0, src1: int = 0, src2: int = 0, dst: int = 0, fn: int = 0):
        self.opcode = opcode
        self.src1 = src1
        self.src2 = src2
        self.dst = dst
        self.fn = fn

    def to_bytes(self):
        value = 0
        value |= self.opcode << 26
        value |= self.src1 << 21
        value |= self.src2 << 16
        value |= self.dst << 11
        value |= self.fn

        return value

    def __repr__(self):
        return f"reg instruction: {self.opcode} {self.src1} {self.src2} {self.dst} {self.fn}"


class ImmInstruction(Instruction):
    def __init__(self, opcode: int = 0, src1: int = 0, dst: int = 0, imm: int = 0):
        self.opcode = opcode
        self.src1 = src1
        self.dst = dst
        self.imm = imm

    def to_bytes(self):
        value = 0
        value |= (self.opcode & 0b111111) << 26
        value |= (self.dst & 0b11111) << 21
        value |= (self.src1 & 0b11111) << 16
        assert(abs(self.imm) & 0xFFFF == abs(self.imm))
        value |= (self.imm & 0xFFFF)

        return value


    def __repr__(self):
        return f"imm instr: {self.opcode} {self.src1} {self.dst} {self.imm}"


class JumpInstruction(Instruction):
    def __init__(self, opcode: int = 0, offset: int = 0):
        self.opcode = opcode
        self.offset = offset

    def to_bytes(self):
        value = 0
        value |= (self.opcode & 0b111111) << 26
        value |= (self.offset & 0x3FF_FFFF)

        return value

    def __repr__(self):
        return f"jump instruction: {self.opcode} {self.offset}"


class Lexer:
    def __init__(self):
        self.input = ""
        self.output: List[(str, Any)] = []

        self.patterns = {
            "LABEL": r'[a-zA-Z_][a-zA-Z_0-9]*:',

            "SECTION": r'section \.?[a-zA-Z_][a-zA-Z0-9_]*',
            "TIMES": r'times',

            "I_ALU": r'addhi|addi|subi|ori|shli|shri|muli|divi',
            "R_ALU": r'add|sub|and|or|xor|neg|shl|shr|mul|div|mod|lte|gte|le|ge|lt|gt|eq|ne',
            "MOV": r'\bmov\b',
            "R_JUMP": r'jrl|jr',
            "IO": r'io',
            "INT": r'trigint|getint|setvec|iret|getra|setra',

            "REG": r'\b(zero|at|r\d+|a\d+|t\d+|sp|bp|ra|gp|v[01]|k[01])\b',  # r0, a0, t0

            "MEM": r'\b(loadb|load|storeb|store)\b',
            "BRANCH": r'\b(?:bgtu|bgeu|bgu|bleu|bltu|blu|bgt|bge|bg|ble|blt|bl|beq|be|bne|b)\b',

            "JUMP": r'jal|j',

            "IO_OP": r'halt|keyboard|screen|rom|ssdr|ssdw|time',

            "NUM": r'-?(?:0x[0-9a-fA-F]+|0b[01]+|\d+)',

            "DB": r'db',
            "DW": r'dw',

            "LBRACKET": r'\[',
            "RBRACKET": r'\]',
            "PLUS": r'\+',
            "MINUS": r'\-',

            "DOLLAR": r'\$',

            "IDENTIFIER": r'[a-zA-Z_][a-zA-Z_0-9]*',

            "STRING": r'\"[a-zA-Z0-9_\s\!:]*\"',

            "COMMENT": r';[^\n]*',

            "COMMA": r'\,',
            "WHITESPACE": r'\s',
        }

    def compile(self):
        pattern = re.compile("|".join(f'(?P<{g}>{p})' for g, p in self.patterns.items()))

        position = 0
        while position < len(self.input):
            match = pattern.match(self.input[position:])
            if match is None:
                raise AssembleError(f"Lexer error: Unable to match input with regex expression {self.input[position:].split()[0]}")

            position += match.end()

            skippers = ["WHITESPACE", "COMMA", "COMMENT"]
            if match.lastgroup in skippers:
                continue

            token = (match.lastgroup, match.string[:match.end()])

            if token[0] == "LABEL":
                token = (token[0], token[1].rstrip(":"))
            elif token[0] == "STRING":
                token = (token[0], token[1].strip('"'))

            self.output.append(token)


class Assembler:
    def __init__(self):
        self.verbose = False
        self.base_addr: int = 0
        self.input: str = ""

        # Type : value
        self.tokens: List[(str, Any)] = []
        self.data_tokens: List[(str, Any)] = []

        self.token_idx: int = 0
        self.data_token_idx: int = 0

        self.curr_token_list = "text"

        self.text_section_size: int = 0

        self.data_labels: Dict[(str, int)] = {}
        self.labels: Dict[str, int] = {}
        self.instructions: List[Instruction] = []

        # Instruction bytes
        self.instr_bytes: List[int] = []
        # Bytes for the .data section
        self.data_bytes: List[int] = []


    def peek(self, idx: int = 0):
        if self.curr_token_list == "text":
            if self.token_idx + idx >= len(self.tokens):
                return ("", "")
            return self.tokens[self.token_idx + idx]
        else:
            if self.data_token_idx + idx >= len(self.data_tokens):
                return ("", "")
            return self.data_tokens[self.data_token_idx + idx]


    def consume(self, match: str = None):
        token = self.peek()
        if match and token[0] != match:
            raise RuntimeError(f"{token} did not match {match}")

        if self.curr_token_list == "text":
            self.token_idx += 1
        else:
            self.data_token_idx += 1

        return token


    def expect(self, token_type: str):
        assert(self.consume()[0] == token_type)

    def assemble(self):
        lexer = Lexer()
        lexer.input = self.input
        lexer.compile()

        self.tokens = lexer.output
        if self.verbose and False:
            print(f"lexer done:")
            for token in self.tokens:
                padding = " "*(20-len(token[0]))
                print(f"{token[0]}{padding}: {token[1]}")
            print('\n')


        self.parse_numbers()

        self.separate_sections()

        self.collect_data_labels()
        self.collect_labels()
        if self.verbose and False:
            print(f"label collection done")
            print(f"text labels:")
            for label in self.labels:
                padding = " "*(20-len(label[0]))
                print(f"{label}{padding}: {self.labels[label]}")
            print()

            print(f"data labels:")
            for label in self.data_labels:
                padding = " " * (20 - len(label[0]))
                print(f"{label}{padding}: {self.data_labels[label]}")
            print('\n')


        self.resolve_labels()
        self.parse_registers()
        if self.verbose and False:
            print(f"token re-evaluation done")
            for token in self.tokens:
                padding = " "*(20-len(token[0]))
                print(f"{token[0]}{padding}: {token[1]}")
            print('\n')


        self.parse_data_section()
        self.parse_instructions()

        self.to_bytes()
        if self.verbose and False:
            print(f"assembly complete\ninstructions:")
            addr = self.base_addr
            for instruction in self.instructions:
                print(f"addr: {addr:08X} | binary: {instruction.to_bytes():08X}")
                addr += 4


    def to_bytes(self):
        for instr in self.instructions:
            self.instr_bytes.append(instr.to_bytes())


    def parse_instructions(self):
        curr_addr = 0

        while self.token_idx < len(self.tokens):
            addr_add = 0
            if self.peek()[0] in INSTR_LENGTHS:
                addr_add = INSTR_LENGTHS[self.peek()[0]] * 4


            if self.peek()[0] == "I_ALU":
                self.parse_i_alu(curr_addr)

            elif self.peek()[0] == "R_ALU":
                self.parse_r_alu()

            elif self.peek()[0] == "MOV":
                self.parse_mov(curr_addr)

            elif self.peek()[0] == "R_JUMP":
                self.parse_reg_jump()

            elif self.peek()[0] == "IO":
                self.parse_io()

            elif self.peek()[0] == "INT":
                self.parse_int()

            elif self.peek()[0] == "MEM":
                self.parse_mem(curr_addr)

            elif self.peek()[0] == "BRANCH":
                self.parse_branch(curr_addr)

            elif self.peek()[0] == "JUMP":
                self.parse_jump(curr_addr)

            else:
                raise NotImplementedError(f"{self.peek(), self.peek(1)} not implemented yet")




            curr_addr += addr_add



    def parse_jump(self, curr_addr):
        instr = JumpInstruction()
        instr.opcode = JMP_OPS[self.consume("JUMP")[1]]
        instr.offset = (self.parse_imm(curr_addr) - (curr_addr + self.base_addr)) >> 2
        ensure_size(instr.offset, 26)

        self.instructions.append(instr)


    def parse_branch(self, curr_addr):
        instr = ImmInstruction()

        branch_op = self.consume("BRANCH")[1]
        if branch_op in BRANCH_SWAPS:
            instr.opcode = BRANCH_OPS[BRANCH_SWAPS[branch_op]]
            instr.src1 = self.consume("REG")[1]
            instr.dst = self.consume("REG")[1]
        else:
            instr.opcode = BRANCH_OPS[branch_op]
            instr.dst = self.consume("REG")[1]
            instr.src1 = self.consume("REG")[1]

        instr.imm = (self.parse_imm(curr_addr) - (curr_addr + self.base_addr)) >> 2
        ensure_size(instr.imm, 16)

        self.instructions.append(instr)


    def parse_mem(self, curr_addr):
        instr = ImmInstruction()
        opcode = self.consume("MEM")[1]
        instr.opcode = IMM_OPS[opcode]

        if opcode.startswith("store"):
            assert(self.peek()[0] == "LBRACKET")

        if self.peek()[0] == "LBRACKET":
            self.expect("LBRACKET")
            instr.src1 = self.consume("REG")[1]
            instr.imm = self.parse_imm(curr_addr, skip_first=True)
            self.expect("RBRACKET")
            instr.dst = self.consume("REG")[1]
        else:
            instr.dst = self.consume("REG")[1]
            self.expect("LBRACKET")
            instr.src1 = self.consume("REG")[1]
            instr.imm = self.parse_imm(curr_addr, skip_first=True)
            self.expect("RBRACKET")

        ensure_size(instr.imm, 16)

        self.instructions.append(instr)


    def parse_int(self):
        instr = RegInstruction()
        instr.opcode = REG_OPS["int"]
        int_op = self.consume("INT")[1].upper()
        instr.fn = INT_OPS[int_op.lower()]

        if int_op == "TRIGINT":
            instr.src1 = self.consume("REG")[1]
        elif int_op == "GETINT":
            instr.dst = self.consume("REG")[1]
        elif int_op == "SETVEC":
            instr.src1 = self.consume("REG")[1]
        elif int_op == "IRET":
            pass
        elif int_op == "GETRA":
            instr.dst = self.consume("REG")[1]
        elif int_op == "SETRA":
            instr.src1 = self.consume("REG")[1]
        else:
            raise NotImplementedError(f"{int_op} not implemented yet")

        self.instructions.append(instr)


    def parse_io(self):
        instr = RegInstruction()
        instr.opcode = REG_OPS[self.consume("IO")[1]]
        instr.dst = self.consume("REG")[1]
        instr.src1 = self.consume("REG")[1]
        instr.src2 = self.consume("REG")[1]

        if self.peek()[0] == "NUM":
            instr.fn = self.consume("NUM")[1]
        else:
            instr.fn = IO_ALIASES[self.consume("IO_OP")[1].upper()]

        self.instructions.append(instr)


    def parse_reg_jump(self):
        instr = RegInstruction()
        instr.opcode = REG_OPS[self.consume("R_JUMP")[1]]
        instr.src1 = self.consume("REG")[1]

        self.instructions.append(instr)


    def parse_mov(self, curr_addr):
        self.consume("MOV")
        instr = ImmInstruction()
        instr.opcode = IMM_ALU_OPS["addi"]
        dst = self.consume("REG")[1]
        instr.dst = dst

        if self.peek()[0] == "REG":
            # actually movi
            instr = RegInstruction()
            instr.opcode = REG_ALU_OPS["add"]
            instr.dst = dst
            instr.src1 = 0
            instr.src2 = self.consume("REG")[1]

            # Add 2 times to account for addr collections guess of mov being 2 instructions, lowk bad way of handling this but idc
            self.instructions.append(instr)
            self.instructions.append(instr)
            return


        value = self.parse_imm(curr_addr)
        instr.imm = value & 0xFFFF

        self.instructions.append(instr)
        instr2 = ImmInstruction()

        instr2.opcode = IMM_ALU_OPS["addhi"]
        instr2.dst = instr.dst
        instr2.src1 = instr2.dst
        instr2.imm = value >> 16

        self.instructions.append(instr2)


    def parse_r_alu(self):
        instr = RegInstruction()
        instr.opcode = REG_OPS["alu"]
        opcode = self.consume("R_ALU")[1]
        instr.fn = REG_ALU_OPS[opcode]
        instr.dst = self.consume("REG")[1]
        instr.src1 = self.consume("REG")[1]

        if opcode != "neg":
            instr.src2 = self.consume("REG")[1]

        if opcode in REG_ALU_OP_SWAPS:
            tmp = instr.src1
            instr.src1 = instr.src2
            instr.src2 = tmp

        self.instructions.append(instr)


    def parse_i_alu(self, curr_addr):
        instr = ImmInstruction()
        instr.opcode = IMM_ALU_OPS[self.consume("I_ALU")[1]]
        instr.dst = self.consume("REG")[1]
        instr.src1 = self.consume("REG")[1]
        instr.imm = self.parse_imm(curr_addr)
        ensure_size(instr.imm, 16)

        self.instructions.append(instr)


    def parse_data_section(self):
        self.curr_token_list = "data"
        addr = 0

        while self.data_token_idx < len(self.data_tokens):
            if self.peek()[0] in ["DB", "DW"]:
                token = self.consume()

                while self.peek()[0] in ["NUM", "DOLLAR"]:
                    value = self.parse_imm(addr)

                    times = 1
                    if self.peek()[0] == "TIMES":
                        self.expect("TIMES")
                        times = self.parse_imm(addr)

                    for i in range(times):
                        if token[0] == "DB":
                            if value & 0xFF != value:
                                raise AssembleError(f"db value exceeds one byte {value}")

                            addr += 1

                            self.data_bytes.append(value)

                        else:
                            addr += 4
                            for j in range(4):
                                self.data_bytes.append((value >> 8*j)&0xFF)

            else:
                raise AssembleError(f"unexpected token in data section: {token}")

        self.curr_token_list = "text"


    def parse_imm(self, curr_addr, skip_first=False, data_section=False):
        # 10 - $ + label
        if not skip_first:
            left = self.parse_primary_imm(curr_addr, data_section)
        else:
            left = 0

        while self.peek()[0] in ["PLUS", "MINUS"]:
            operation = self.consume()[0]
            right = self.parse_primary_imm(curr_addr, data_section)
            if operation == "PLUS":
                left = left + right
            else:
                left = left - right
        return left


    def parse_primary_imm(self, curr_addr, data_section=False):
        if self.peek()[0] == "NUM":
            return self.consume("NUM")[1]
        elif self.peek()[0] == "DOLLAR":
            self.expect("DOLLAR")
            return curr_addr + (self.base_addr if data_section else 0)
        else:
            raise AssembleError(f"Could not parse primary imm: {self.peek()}")


    def parse_numbers(self):
        new_tokens: List[(str, Any)] = []

        for i in range(len(self.tokens)):
            token = self.tokens[i]

            if token[0] == "NUM":
                value = str(token[1])
                negative = value.startswith("-")

                if negative:
                    value = value[1:]

                if value.isdigit():
                    token = ("NUM", int(value) * (-1 if negative else 1))
                elif value.startswith("0x"):
                    token = ("NUM", int(value, 16) * (-1 if negative else 1))
                elif value.startswith("0b"):
                    token = ("NUM", int(value, 2) * (-1 if negative else 1))

                new_tokens.append(token)
            elif token[0] == "STRING":
                string = token[1]
                for c in string:
                    value = ord(c)
                    new_tokens.append(("NUM", value))
            else:
                new_tokens.append(token)
        self.tokens = new_tokens

        new_data_tokens: List[(str, Any)] = []

        for i in range(len(self.data_tokens)):
            token = self.data_tokens[i]

            if token[0] == "NUM":
                value = str(token[1])
                if value.isdigit():
                    token = ("NUM", int(value))
                elif value.startswith("0x"):
                    token = ("NUM", int(value, 16))
                elif value.startswith("0b"):
                    token = ("NUM", int(value, 2))

                new_data_tokens.append(token)
            elif token[0] == "STRING":
                string = token[1]
                for c in string:
                    value = ord(c)
                    new_data_tokens.append(("NUM", value))
            else:
                new_data_tokens.append(token)
        self.data_tokens = new_data_tokens


    def parse_registers(self):
        new_tokens = []

        for token in self.tokens:
            if token[0] == "REG":
                value = str(token[1])
                if value in REGISTER_ALIASES:
                    token = ("REG", REGISTER_ALIASES[value])
                elif value.startswith("r"):
                    token = ("REG", int(value.lstrip("r")))
                else:
                    raise AssembleError(f"Could not parse register {value}")

            new_tokens.append(token)


        self.tokens = new_tokens

    def resolve_labels(self):
        new_tokens: List[(str, Any)] = []

        for token in self.tokens:
            if token[0] == "IDENTIFIER":
                if token[1] in self.labels:
                    token = ("NUM", self.labels[token[1]] + self.base_addr)
                elif token[1] in self.data_labels:
                    token = ("NUM", self.data_labels[token[1]])
                else:
                    raise AssembleError(f"Label '{token[1]}' is not defined")
            new_tokens.append(token)

        self.tokens = new_tokens
        new_data_tokens = []
        for token in self.data_tokens:
            if token[0] == "IDENTIFIER":
                if token[1] in self.labels:
                    token = ("NUM", self.labels[token[1]] + self.base_addr)
                elif token[1] in self.data_labels:
                    token = ("NUM", self.data_labels[token[1]])
                else:
                    raise AssembleError(f"Label '{token[1]}' is not defined")

            new_data_tokens.append(token)

        self.data_tokens = new_data_tokens


    def collect_labels(self):
        addr = 0
        new_tokens = []

        for token in self.tokens:
            new_tokens.append(token)
            if token[0] in INSTR_LENGTHS:
                addr += INSTR_LENGTHS[token[0]] * 4

            elif token[0] == "LABEL":
                if token[1] in self.labels:
                    raise AssembleError(f"Label '{token[1]}' is already defined")
                new_tokens.pop()
                self.labels[token[1]] = addr

        self.labels["__data_section"] = addr

        self.text_section_size = addr
        self.tokens = new_tokens


    def collect_data_labels(self):
        addr = 0

        self.curr_token_list = "data"

        while self.data_token_idx < len(self.data_tokens):
            if self.peek()[0] == "LABEL":
                token = self.consume("LABEL")
                if token[1] in self.data_labels:
                    raise AssembleError(f"Label '{token[1]}' already defined")

                self.data_labels[token[1]] = addr
                # Skip adding label token
                self.data_token_idx -= 1
                self.data_tokens.pop(self.data_token_idx)
                continue

            elif self.peek()[0] == "DB":
                self.expect("DB")
                while self.peek()[0] in ["NUM", "IDENTIFIER", "DOLLAR"]:
                    self.consume()

                    # Make sure not to increment / stop on operations
                    while self.peek()[0] in ["PLUS", "MINUS"]:
                        self.consume()
                        self.consume()

                    if self.peek()[0] == "TIMES":
                        self.expect("TIMES")
                        times = self.parse_imm(addr)
                        addr += times
                    else:
                        addr += 1

            elif self.peek()[0] == "DW":
                self.expect("DW")
                while self.peek()[0] in ["NUM", "IDENTIFIER", "DOLLAR"]:
                    self.consume()

                    # Make sure not to increment / stop on operations
                    while self.peek()[0] in ["PLUS", "MINUS"]:
                        self.consume()
                        self.consume()

                    if self.peek()[0] == "TIMES":
                        self.expect("TIMES")
                        times = self.parse_imm(addr)
                        addr += times * 4
                    else:
                        addr += 4

        self.curr_token_list = "text"
        self.data_token_idx = 0


    def separate_sections(self):
        new_tokens = []

        section = "text"
        for token in self.tokens:
            if token[0] == "SECTION":
                section = token[1].split()[-1].lstrip(".")
                continue

            if section == "text":
                new_tokens.append(token)
            elif section == "data":
                self.data_tokens.append(token)
            else:
                raise AssembleError(f"Could not parse section {section}")

        self.tokens = new_tokens


def ensure_size(value: int, width: int):
    if abs(value) - (1 if value < 0 else 0) > math.pow(2, (width-1)):
        raise AssembleError(f"Value {value} is too big for width {width}")


def assemble(source: str, base_address: int = 0, verbose: bool = False) -> bytes:
    assembler = Assembler()
    assembler.input = source
    assembler.base_addr = base_address

    assembler.verbose = verbose

    assembler.assemble()

    return b"".join(struct.pack("<I", w) for w in assembler.instr_bytes) + bytes(assembler.data_bytes)


def assemble_file(input_path: str, output_path=None, base_address=0, verbose=False) -> str:
    if output_path is None:
        output_path = input_path
        output_path = output_path.removesuffix(".nesm")
        output_path = "build/" + output_path.split("/")[-1] + ".bin"

    data = assemble(Path(input_path).read_text(), base_address=base_address, verbose=verbose)
    out = Path(output_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(data)
    return output_path