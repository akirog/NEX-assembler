# CPU

## ISA

### Instruction types

| Type   | Layout (bits)                                                                   |
|--------|---------------------------------------------------------------------------------|
| R-type | `opcode[31:26]` \| `src1[25:21]` \| `src2[20:16]` \| `dst[15:11]` \| `fn[10:0]` |
| I-type | `opcode[31:26]` \| `dst[25:21]` \| `src1[20:16]` \| `imm[15:0]`                 |
| J-type | `opcode[31:26]` \| `addr[25:0]`                                                 |

### R-type
Register instructions.

**Arithmetic**

- `opcode`: 0
- `dst`: destination register
- `src1`: source register 1
- `src2`: source register 2
- `fn`: arithmetic op

| fn       | op  |
|----------|-----|
| `0b0000` | ADD |
| `0b0001` | SUB |
| `0b0010` | AND |
| `0b0011` | OR  |
| `0b0100` | XOR |
| `0b0101` | NEG |
| `0b0110` | SHL |
| `0b0111` | SHR |
| `0b1000` | MUL |
| `0b1001` | DIV |
| `0b1010` | MOD |
| `0b1011` | LT  |
| `0b1100` | LTE |
| `0b1101` | EQ  |
| `0b1110` | NE  |

mov instructions can be emulated with add det, src, $zero

**Jump register**
jr and jrl
- `opcode`: `0x01-0x02`
- `src1`: jump destination register


**IO**
- `opcode`: `0x03`
- `fn`: io port

| io port | device    |
|---------|-----------|
| `0b000` | Halt      |
| `0b001` | Keyboard  |
| `0b010` | Screen    |
| `0b011` | Time      |
| `0b100` | ROM       |
| `0b101` | SSD read  |
| `0b110` | SSD write |

For use of these io devices refer to turing complete manuals\
device output is always sent to dst\
device input 1 is always src1\
device input 2 is always src2

halt has 5 halt codes, with value in src1 a halt is chosen\
0: halt\
1: pause\
2: err code 1\
3: err code 2\
4: err code 3


**interrupt**

- `opcode`: `0x19`
- `src2`: null

| `fn`    | `instr`   | Use                                   |
|---------|-----------|---------------------------------------|
| `0b000` | `trigint` | Trigger interrupt with code in `src1` |
| `0b001` | `getint`  | Get current interrupt code in `dst`   |
| `0b010` | `setvec`  | Set interrupt vector to `src1`        |
| `0b011` | `iret`    | Interrupt return                      |
| `0b100` | `getra`   | Get return address in `dst`           |
| `0b101` | `setra`   | Set return address to `src1`          |

### Internals

The interrupt handler has 3 internal registers:

- **`vec`** - address the handler jumps to on interrupt
- **`code`** - interrupt code for the current interrupt
- **`addr`** - return address for `iret`

**On interrupt (`int`):**
1. Store `ip + 4` into `addr`
2. Store the interrupt code into `code`
3. Jump to `vec`

**On `iret`:**
- Jump to `addr`


### Hardware interrupts
**Keyboard**\
int code: 0x10

### Queueing

- Interrupts auto-queue while a handler is running — **no nesting**; the next queued interrupt only fires after `iret`.
- Queue depth is **4** — any interrupts fired beyond that are dropped.
- The return address is stored internally in the interrupt handler and can be mutated via **Set return address** (`0b101`).
---

### I-type
Immediate instructions.


**Memory**

- `opcode`: 0b01_0 (load) / 0b01_1 (store)
- `dst`: load → destination register, store → source value reg
- `src1`: load/store → address register
- `imm`: offset

0b0_0_ = word load
0b0_1_ = byte load

Offset is a 16-bit signed offset from `addr`: ±2¹⁵ (±32768 bytes).


**Arithmetic**

- `dst`: destination register
- `src1`: source register 1
- `imm`: immediate value (also acts as operand 2, e.g. for SUB)

| opcode   | op    |
|----------|-------|
| `0b1000` | ADD   |
| `0b1001` | ADDHI |
| `0b1010` | OR    |
| `0b1011` | SUB   |
| `0b1100` | SHL   |
| `0b1101` | SHR   |
| `0b1110` | MUL   |
| `0b1111` | DIV   |

**Branch**

- `dst`: src1
- `src1`: src2
- `imm`: jump offset

| opcode     | branch           |
|------------|------------------|
| `0b010000` | uncond           |
| `0b010001` | greater          |
| `0b010010` | greater or equal |
| `0b010011` | equal            |
| `0b010100` | not equal        |
| `0b010101` | above (unsigned) |
| `0b010110` | above or equal   |

The jumps offset of 16 bits signed shifted left by 2 gives 2^15 << 2 gives around 131KB jump range.\
Branches always put current address in ra reg.

---

### J-type
Jump instructions.

**Jump**\
j and jal
- `opcode`: `0x17-0x18`
- `addr`: jump offset

The jump offset of 16 bits signed shifted left by 2

---

### Other

**NO-OP**

- `opcode`: 0
- `dst`: 0
- `fn`: 0

functionally just an add into ZERO reg so it is ignored functioning as a no op

---

## Registers

| Register  | Use                 |
|-----------|---------------------|
| `r0`      | Zero register       |
| `r1`      | Assembler temporary |
| `r2-r3`   | Return values       |
| `r4-r7`   | Function args       |
| `r8-r25`  | Temporaries         |
| `r26-r27` | Kernel              |
| `r28`     | Global pointer      |
| `r29`     | Stack pointer       |
| `r30`     | Base pointer        |
| `r31`     | Return address      |


### Aliases

| Register  | Alias    |
|-----------|----------|
| `r0`      | `zero`   |
| `r1`      | `at`     |
| `r2-r3`   | `v0-v1`  |
| `r4-r7`   | `a0-a3`  |
| `r8-r25`  | `t0-t17` |
| `r26-r27` | `k0-k1`  |
| `r28`     | `gp`     |
| `r29`     | `sp`     |
| `r30`     | `bp`     |
| `r31`     | `ra`     |


# GPU

The NEX CPU includes a dedicated graphics accelerator designed to handle graphics operations in hardware instead of requiring the CPU to draw every pixel individually.

The GPU has its own instruction memory, control registers, and VRAM. The CPU communicates with the GPU by writing GPU instructions into GPU instruction memory and then starting the GPU.

## Memory Map

The GPU is mapped into the CPU's address space:

| CPU Address               |    Size | Description             |
|---------------------------|--------:|-------------------------|
| `0x80000000 - 0x8000FFFF` |  64 KiB | GPU instruction memory  |
| `0x80100000`              | 4 bytes | GPU status              |
| `0x80100004`              | 4 bytes | GPU start               |
| `0x80100008`              | 4 bytes | GPU instruction pointer |
| `0x8010000b`              | 4 bytes | Screen resolution reg   |
| `0x81000000 - 0x815FFFFF` |   6 MiB | GPU VRAM                |

The GPU instruction memory contains the commands that the GPU executes. The VRAM is general-purpose graphics memory and can contain the framebuffer, images, sprites, or other graphics data.

The screen resolution is set by using the io instruction on the cpu.\
To update the gpus knowladge of the screen resolution, update the screen resolution reg.

This gives a 4:3 aspect ratio.

## GPU Instructions

Each GPU instruction is 8 words long. Each word is 32 bits, making each complete instruction 32 bytes.

```text
Word 0   Opcode
Word 1   Argument
Word 2   Argument
Word 3   Argument
Word 4   Argument
Word 5   Argument
Word 6   Argument
Word 7   Argument
```

All arguments are 32-bit values. This allows instructions to directly represent full VRAM memory addresses, coordinates, sizes, and 32-bit RGBA colors.\
When the gpu accesses vram, addresses start at 0x00, meaning that since the cpu sees vram addr 0x00 as 0x81000000.\
Making the gpu say clear vram address 0x00, means giving 0x00 as the address, not 0x81000000.

The currently defined instructions are:

| Opcode | Instruction | Description              |
|--------|-------------|--------------------------|
| `0x00` | `HALT`      | Stops GPU execution      |
| `0x01` | `LINE`      | Draws a line             |
| `0x02` | `COPY_RECT` | Copies graphical data    |
| `0x03` | `CLEAR`     | Clears a section of vram |

### HALT

```text
0x00
```

`HALT` stops GPU execution.

When the GPU reaches a `HALT` instruction, the GPU sets its status to stopped and resets the instruction pointer to `0`.

Because the instruction pointer is reset rather than permanently terminating the GPU, the CPU can set the instruction pointer to another location before starting the GPU again. This allows sections of GPU instructions to be reused similarly to functions.

### LINE

```text
0x01
```

The `LINE` instruction draws a line between two coordinates using a 32-bit RGBA color.

```text
Word 0   0x01       ; LINE
Word 1   x0
Word 2   y0
Word 3   x1
Word 4   y1
Word 5   RGBA
Word 6   unused
Word 7   unused
```

The line drawing is performed entirely in GPU hardware, so the CPU does not need to calculate and write each individual pixel.

### COPY_RECT

```text
0x02
```

`COPY_RECT` copies graphical data from one location to another.

```text
Word 0   0x02       ; COPY_RECT
Word 1   source address
Word 2   source size
Word 3   destination address
Word 4   rectangle width
Word 5   unused
Word 6   unused
Word 7   unused
```

`source size` specifies the size of the source data in bytes.

The source data is treated as a linear sequence. When determining where pixels belong on the screen, the GPU uses the current screen width to determine when a row ends. This allows graphical data to be copied into the framebuffer without requiring the instruction to explicitly store the height of the rectangle.

The copy operation is performed entirely in hardware.

### Clear

```text
0x03
```

`CLEAR` clears a section of vram to a specified color.

```text
Word 0   0x03       ; CLEAR
Word 1   address
Word 2   size
Word 3   color
Word 4   unused
Word 5   unused
Word 6   unused
Word 7   unused
```


Fills vram from address to address + size with the given color.



## GPU Execution

The CPU controls GPU execution through the GPU control registers.

The GPU status register is located at `0x80100000`. A nonzero value indicates that the GPU is currently executing instructions. `0` indicates that the GPU has stopped.

The GPU start register is located at `0x80100004`. Writing `1` to this register starts GPU execution. Other nonzero values also start execution, although `1` is the intended value.

The GPU instruction pointer is located at `0x80100008`.

Unlike the CPU, the GPU instruction pointer uses addresses relative to the GPU's instruction memory. The memory controller maps the GPU instruction memory into the CPU address space beginning at `0x80000000`.

Therefore:

```text
GPU IP          CPU address

0x00000000  ->  0x80000000
0x00000020  ->  0x80000020
0x00000040  ->  0x80000040
...
```

The first GPU instruction is therefore at GPU IP `0x00`, corresponding to CPU address `0x80000000`.

Each instruction is 32 bytes, so the GPU advances its instruction pointer by `0x20` after completing an instruction.

The GPU begins execution at the address currently stored in the instruction pointer. This allows the CPU to select which section of GPU instruction memory should be executed.

When `HALT` is executed, the GPU stops and resets the instruction pointer to `0`.

## CPU/GPU Synchronization

The CPU must ensure that the GPU has stopped before modifying or reusing GPU instruction memory.

A typical sequence is:

```text
1. Wait for GPU status to become 0.
2. Write GPU instructions to instruction memory.
3. Set the instruction pointer to the desired starting address.
4. Write 1 to the GPU start register.
5. GPU executes the instructions.
6. GPU reaches HALT.
7. GPU sets its status to 0 and resets its instruction pointer to 0.
```

This allows the CPU and GPU to operate independently while preventing the CPU from modifying instructions that the GPU is currently executing.

## VRAM

GPU VRAM occupies 6 MiB of the CPU address space:

```text
0x81000000 - 0x815FFFFF
```

VRAM uses 32-bit RGBA pixels, with each pixel occupying four bytes.

The color value is represented as:

```text
0xAABBGGRR
```

where:

```text
AA = Alpha
BB = Blue
GG = Green
RR = Red
```

NEX uses little-endian memory ordering, so the bytes of a color value are stored in memory as:

```text
Address + 0   RR
Address + 1   GG
Address + 2   BB
Address + 3   AA
```

For example, fully opaque red is represented by:

```text
0xAA0000FF
```

and is stored in memory as:

```text
FF 00 00 FF
```

VRAM is not restricted to framebuffer data. Programs can use it for graphical data such as images and sprites as well as framebuffer storage.

The maximum supported screen resolution is **1024×768**. At this resolution, a single framebuffer requires:

```text
1024 × 768 × 4 = 3,145,728 bytes
```

which is approximately 3 MiB.

The full 6 MiB VRAM region can therefore hold two full-resolution RGBA framebuffers, although programs can instead use lower resolutions to leave VRAM available for other graphical data.
