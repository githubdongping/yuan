/* 链接.ld —— QEMU mps2-an385：4MB FLASH（0x0 起）+ 4MB RAM（0x20000000 起）。 */
ENTRY(sy_reset)

MEMORY
{
    FLASH (rx)  : ORIGIN = 0x00000000, LENGTH = 4M
    RAM   (rwx) : ORIGIN = 0x20000000, LENGTH = 4M
}

SECTIONS
{
    .isr_vector : {
        KEEP(*(.isr_vector))
    } > FLASH

    .text : {
        *(.text*)
        *(.rodata*)
    } > FLASH

    .data : {
        __数据起 = .;
        *(.data*)
        __数据止 = .;
    } > RAM AT > FLASH

    __数据载入 = LOADADDR(.data);

    .bss : {
        __bss起 = .;
        *(.bss*)
        *(COMMON)
        __bss止 = .;
    } > RAM

    __栈顶 = ORIGIN(RAM) + LENGTH(RAM);
}
