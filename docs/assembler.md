# ASSEMBLER

## Assembly instructions

### R-type — `op dst, src1, src2`

**Arithmetic** — opcode `0b000000`, selected by `fn`

| mnemonic | fn       | operands        |
|----------|----------|-----------------|
| add      | `0b0000` | dst, src1, src2 |
| sub      | `0b0001` | dst, src1, src2 |
| and      | `0b0010` | dst, src1, src2 |
| or       | `0b0011` | dst, src1, src2 |
| xor      | `0b0100` | dst, src1, src2 |
| neg      | `0b0101` | dst, src1       |
| shl      | `0b0110` | dst, src1, src2 |
| shr      | `0b0111` | dst, src1, src2 |
| mul      | `0b1000` | dst, src1, src2 |
| div      | `0b1001` | dst, src1, src2 |
| mod      | `0b1010` | dst, src1, src2 |
| lt       | `0b1011` | dst, src1, src2 |
| lte      | `0b1100` | dst, src1, src2 |
| eq       | `0b1101` | dst, src1, src2 |
| ne       | `0b1110` | dst, src1, src2 |

`mov dst, src` → pseudo → `add dst, src, r0`
`nop` → pseudo → all-zero word

**Jump register** — `jr src1` opcode `0b000001` · `jrl src1` opcode `0b000010` (link addr → `r31`/`ra`)

**IO** — opcode `0b000011`, operand `io dst, src1, src2, port` — `port` may be a literal or a named device (`halt`, `keyboard`, `screen`, `time`, `rom`, `ssdread`, `ssdwrite`) resolved by the assembler to its `fn` value

**Interrupt** — opcode `0b011001`, selected by `fn`

| mnemonic | fn      | operands |
|----------|---------|----------|
| trigint  | `0b000` | src1     |
| getint   | `0b001` | dst      |
| setvec   | `0b010` | src1     |
| iret     | `0b011` | (none)   |
| getra    | `0b100` | dst      |
| setra    | `0b101` | src1     |

### I-type

**Arithmetic** — `op dst, src1, imm`

| mnemonic | opcode     | 
|----------|------------|
| addi     | `0b001000` |
| addhi    | `0b001001` |
| ori      | `0b001010` |
| subi     | `0b001011` |
| shli     | `0b001100` |
| shri     | `0b001101` |
| muli     | `0b001110` |
| divi     | `0b001111` |

`mov dst, imm` → pseudo →
```
addhi dst, r0, imm.upper16
addi  dst, dst, imm.lower16
```

**Memory** — `load[b] dst, [src1 + imm]` / `store[b] [src1 + imm], src`

| mnemonic | opcode     |
|----------|------------|
| load     | `0b000100` |
| store    | `0b000101` |
| loadb    | `0b000110` |
| storeb   | `0b000111` |

**Branch** — `b<cond> src1, src2, offset`

offset can be a label or imm

| mnemonic | opcode     |
|----------|------------|
| b        | `0b010000` |
| blt      | `0b010001` |
| ble      | `0b010010` |
| beq      | `0b010011` |
| bne      | `0b010100` |
| bltu     | `0b010101` |
| bleu     | `0b010110` |

### J-type — `op addr`

| mnemonic | opcode                              |
|----------|-------------------------------------|
| j        | `0b010111`                          |
| jal      | `0b011000` (link addr → `r31`/`ra`) |


## Sections

```
section .text
section .data
```

- `section <name>` switches the assembler's current section. Name may be written with or without a leading dot (`.data` / `data` both fine — matches old assembler's `lstrip(".")`).
- `.text` holds instructions, `.data` holds raw bytes (from `db`).
- Only `.text` and `.data` exist for now — no `.bss`/`.rodata` etc. unless you want them.
- Sections can repeat (`section .text` / `.data` / `.text` again) and just keep appending to whichever buffer is active, in file order.

## Labels

```
label_name:
loop:
    add t0, t0, 1
    b loop, ...
```

- A label is any identifier followed by `:` on its own line.
- Its address depends on which section it's declared in:
    - In `.text` → absolute instruction address (byte offset from `base_addr`).
    - In `.data` → offset from the start of the data section, resolved to a real address only after the final instruction address is known (data section is placed right after code, same as v1).
- Labels are collected in a first pass so forward references work in both branches/jumps and `db`.
- Referencing a label as an operand gives you its address as an immediate — usage differs by context: raw address for `mov`/`load`/`store`, or `(target - current_addr) >> 2` for branch/jump offsets, matching the encoding's shifted-offset scheme.

## `db`/`dw` — define bytes / words

```
db 1, 2, 3
db "hello", 0
db 0 times 64
msg: db "NEX OS", 0
dw 0, -1 ; 32 bit value
```

- Only valid inside `.data`.
- Comma-separated list of items, each one of:
    - **String literal** (`"..."`) → each character emitted as one byte.
    - **Immediate/expression** → evaluated and emitted as a single byte.
    - **`<value> times <count>`** → emits `value` repeated `count` times (both must be resolvable immediate values).
