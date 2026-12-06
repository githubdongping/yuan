/* sy 语言 —— STM32F407 链接脚本
 *
 * FLASH 0x08000000 1MB，RAM 0x20000000 128KB（F407VG/ZE 常见配置）。
 * 栈 4KB 放 RAM 末尾；符号名与 启动.c 对应。
 */
ENTRY(复位处理)

MEMORY
{
    FLASH (rx)  : ORIGIN = 0x08000000, LENGTH = 1024K
    RAM   (rwx) : ORIGIN = 0x20000000, LENGTH = 128K
}

_栈大小 = 4096;

SECTIONS
{
    .isr_vector :
    {
        KEEP(*(.isr_vector))
    } > FLASH

    .text :
    {
        *(.text*)
        *(.rodata*)
        KEEP(*(.init))
        KEEP(*(.fini))
    } > FLASH

    .ARM.extab : { *(.ARM.extab* .gnu.linkonce.armextab.*) } > FLASH
    .ARM.exidx : { *(.ARM.exidx* .gnu.linkonce.armexidx.*) } > FLASH

    _数据装载 = LOADADDR(.data);

    .data :
    {
        _数据开始 = .;
        *(.data*)
        _数据结束 = .;
    } > RAM AT > FLASH

    .bss (NOLOAD) :
    {
        _BSS开始 = .;
        *(.bss*)
        *(COMMON)
        _BSS结束 = .;
    } > RAM

    .栈 (NOLOAD) :
    {
        . = ALIGN(8);
        _栈底 = .;
        . = . + _栈大小;
        _栈顶 = .;
    } > RAM
}
