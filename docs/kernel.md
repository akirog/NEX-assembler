# KERNEL

## Interrupts
On an interrupt, the interrupt handler puts its stack and base pointer into k0 and k1,\
then it uses k0 and k1 to push all registers to the stack, then it puts bp and sp to k0 and k1.\
k0 is used as bp\
k1 is used as sp\
On an iret the interrupt handler puts bp and sp into k0 and k1, then use k0 and k1 to load\
back all registers from the stack, before returning with iret.

### Interrupt codes
0x00 - 0x0F is hardware reserved\
keyboard: 0x01\
pushbutton: 0x02\
syscall: 0x80
