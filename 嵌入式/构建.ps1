# 嵌入式构建 —— 导出 .y 为 C，再按目标平台编译（M6）。
#
# 用法：
#   pwsh -File 嵌入式/构建.ps1 -程序 测试/嵌入式/050_串口打印.y            # 宿主跑（gcc）
#   pwsh -File 嵌入式/构建.ps1 -程序 测试/嵌入式/050_串口打印.y -目标 qemu   # Cortex-M3 ELF（半主机）
#   pwsh -File 嵌入式/构建.ps1 -程序 ... -目标 qemu -运行                  # 再交给 qemu 跑
#   pwsh -File 嵌入式/构建.ps1 -程序 ... -目标 stm32f4                    # Cortex-M4F ELF（UART1）
#   pwsh -File 嵌入式/构建.ps1 -程序 ... -目标 esp32                      # ESP32（IDF 形态，只编译/语法检查）
#   pwsh -File 嵌入式/构建.ps1 -程序 ... -目标 qemu -只检查                # 无交叉工具链时仅编译检查
param(
    [string]$程序 = "测试/嵌入式/050_串口打印.y",
    [ValidateSet("主机", "qemu", "stm32f4", "esp32")] [string]$目标 = "主机",
    [string]$输出目录 = "构建/嵌入式",
    [switch]$运行,
    [switch]$只检查,
    [switch]$内存报告,
    [switch]$烧录
)

$ErrorActionPreference = "Stop"
$根 = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $根

$后缀 = if ($IsWindows) { ".exe" } else { "" }
$导出器 = "嵌入式/导出器/target/debug/导出器$后缀"
if (-not (Test-Path $导出器)) {
    cargo build --manifest-path 嵌入式/导出器/Cargo.toml
    if ($LASTEXITCODE -ne 0) { throw "导出器编译失败" }
}
if ($内存报告) {
    & $导出器 $程序 --内存报告
    exit $LASTEXITCODE
}
New-Item -ItemType Directory -Force $输出目录 | Out-Null
$C文件 = Join-Path $输出目录 "程序.c"
& $导出器 $程序 --输出 $C文件
if ($LASTEXITCODE -ne 0) { throw "导出失败" }

$运行时 = "嵌入式/运行时"

if ($目标 -eq "主机") {
    $gcc = (Get-Command gcc -ErrorAction SilentlyContinue).Source
    if (-not $gcc) { throw "找不到 gcc（宿主目标）" }
    $exe = Join-Path $输出目录 "程序$后缀"
    & $gcc -std=c99 -O1 -Wall -Wextra -I $运行时 $C文件 "$运行时/sy_vm.c" "$运行时/sy_主.c" "$运行时/sy_平台_主机.c" -o $exe
    if ($LASTEXITCODE -ne 0) { throw "gcc 编译失败" }
    if ($运行) { & $exe; Write-Host "退出码：$LASTEXITCODE" }
    Write-Host "已生成：$exe"
    exit 0
}

if ($目标 -eq "esp32") {
    $板级 = "嵌入式/板级/esp32"
    $xtensa = (Get-Command xtensa-esp32-elf-gcc -ErrorAction SilentlyContinue).Source
    if ($xtensa) {
        & $xtensa -std=c99 -O2 -mlongcalls -ffreestanding -c -I $运行时 -I $板级 $C文件 -o (Join-Path $输出目录 "程序.o")
        if ($LASTEXITCODE -ne 0) { throw "xtensa 编译失败：程序.c" }
        & $xtensa -std=c99 -O2 -mlongcalls -ffreestanding -c -I $运行时 -I $板级 "$板级/平台.c" -o (Join-Path $输出目录 "平台.o")
        if ($LASTEXITCODE -ne 0) { throw "xtensa 编译失败：平台.c" }
        if ($烧录) {
            $esptool = (Get-Command esptool.py -ErrorAction SilentlyContinue).Source
            if (-not $esptool) { $esptool = (Get-Command esptool -ErrorAction SilentlyContinue).Source }
            if ($esptool) {
                & $esptool --chip esp32 write_flash 0x10000 (Join-Path $输出目录 "程序.o")
                Write-Host "已调用 esptool 烧录程序.o（完整固件请用 idf.py flash）"
            } else {
                Write-Warning "找不到 esptool：请用 idf.py flash 烧录。"
            }
        }
        Write-Host "已生成目标文件：$输出目录（链接与烧录见 嵌入式/板级/esp32/README.md）"
        exit 0
    }
    Write-Warning "找不到 xtensa-esp32-elf-gcc：只做语法检查（未链接、未烧录）。"
    $gcc = (Get-Command gcc -ErrorAction SilentlyContinue).Source
    if (-not $gcc) { throw "也没有 gcc，无法做编译检查" }
    & $gcc -std=c99 -fsyntax-only -I $运行时 -I $板级 $C文件
    if ($LASTEXITCODE -ne 0) { throw "语法检查失败：$C文件" }
    & $gcc -std=c99 -fsyntax-only -I $运行时 -I $板级 "$板级/平台.c" "$板级/启动.c"
    if ($LASTEXITCODE -ne 0) { throw "语法检查失败：esp32 板级" }
    Write-Host "程序.c 与 esp32 板级语法检查通过（未链接、未烧录）。"
    exit 0
}

# 目标 qemu（Cortex-M3 半主机）/ stm32f4（Cortex-M4F + UART1）
$板级 = "嵌入式/板级/qemu"
$链接参数 = @(
    "-std=c99", "-O2", "-mcpu=cortex-m3", "-mthumb", "-ffreestanding", "-nostartfiles",
    "-I", $运行时, "-T", "$板级/链接.ld",
    $C文件, "$运行时/sy_vm.c", "$运行时/sy_主.c", "$板级/平台.c", "$板级/启动.c",
    "--specs=nano.specs", "-Wl,--gc-sections"
)
if ($目标 -eq "stm32f4") {
    $板级 = "嵌入式/板级/stm32f4"
    $链接参数 = @(
        "-std=c99", "-O2", "-mcpu=cortex-m4", "-mthumb", "-mfpu=fpv4-sp-d16", "-mfloat-abi=hard",
        "-ffreestanding", "-nostartfiles",
        "-I", $运行时, "-T", "$板级/链接.ld",
        $C文件, "$运行时/sy_vm.c", "$运行时/sy_主.c", "$板级/平台.c", "$板级/启动.c",
        "--specs=nano.specs", "-Wl,--gc-sections"
    )
}

$交叉gcc = (Get-Command arm-none-eabi-gcc -ErrorAction SilentlyContinue).Source
$Clang = (Get-Command clang -ErrorAction SilentlyContinue).Source

if (-not $交叉gcc) {
    Write-Warning "找不到 arm-none-eabi-gcc：无法链接/运行 Cortex-M 目标。"
    Write-Host "安装建议：https://developer.arm.com/downloads/-/arm-gnu-toolchain-downloads（解压后把 bin 加 PATH）"
    Write-Host "本次只检查生成的程序.c 是否能被 C99 编译器接受（板级文件需要交叉工具链才能验证）。"
    if (-not $Clang) { throw "也没有 clang，无法做编译检查" }
    & $Clang --target=arm-none-eabi -mcpu=cortex-m4 -mthumb -std=c99 -fsyntax-only -I $运行时 $C文件
    if ($LASTEXITCODE -ne 0) { throw "clang 检查失败：$C文件" }
    if ($烧录) { throw "没有 arm-none-eabi-gcc，无法生成 ELF 也就无法烧录" }
    # stm32f4 板级只依赖 stdint.h，可一起做语法检查；qemu 板级用了 newlib 头，需真实交叉工具链
    if ($目标 -eq "stm32f4") {
        & $Clang --target=arm-none-eabi -mcpu=cortex-m4 -mthumb -std=c99 -fsyntax-only -I $运行时 "$板级/平台.c" "$板级/启动.c"
        if ($LASTEXITCODE -ne 0) { throw "clang 检查失败：stm32f4 板级" }
        Write-Host "程序.c 与 stm32f4 板级编译检查通过（未链接、未运行）。"
    } else {
        Write-Host "程序.c 编译检查通过（未链接、未运行）。"
    }
    exit 0
}

$elf = Join-Path $输出目录 "程序.elf"
$链接参数 += @("-o", $elf)
& $交叉gcc @链接参数
if ($LASTEXITCODE -ne 0) { throw "arm-none-eabi-gcc 链接失败" }

$矩阵 = (& arm-none-eabi-size $elf | Select-Object -Last 1) -split "\s+" | Where-Object { $_ }
$字节数 = [int]$矩阵[0] + [int]$矩阵[1]
Write-Host "ELF：$elf（text+data = $字节数 字节，上限 65536）"
if ($字节数 -gt 65536) { throw "超出 64KB 上限：$字节数" }

if ($只检查) { exit 0 }

if ($目标 -eq "stm32f4") {
    $bin = Join-Path $输出目录 "程序.bin"
    & arm-none-eabi-objcopy -O binary $elf $bin
    if ($LASTEXITCODE -ne 0) { throw "objcopy 生成 .bin 失败" }
    Write-Host "已生成：$bin（SPI/DFU 实测路径见 嵌入式/板级/stm32f4）"
    if (-not $烧录) {
        Write-Host "STM32F4 目标没有本地仿真器：加 -烧录 可经 ST-Link 写入（需 st-flash）。"
        exit 0
    }
    $stflash = (Get-Command st-flash -ErrorAction SilentlyContinue).Source
    if (-not $stflash) {
        Write-Warning "找不到 st-flash（stlink-tools）：跳过烧录。"
        exit 0
    }
    & $stflash write $bin 0x08000000
    if ($LASTEXITCODE -ne 0) { throw "st-flash 烧录失败" }
    Write-Host "已烧录：$bin → 0x08000000"
    exit 0
}

$qemu = (Get-Command qemu-system-arm -ErrorAction SilentlyContinue).Source
if (-not $运行) {
    Write-Host "未加 -运行，跳过 QEMU。"
    exit 0
}
if (-not $qemu) { throw "找不到 qemu-system-arm（-运行 需要）" }
& $qemu -machine mps2-an385 -cpu cortex-m3 -kernel $elf -nographic -semihosting -monitor none
Write-Host "QEMU 退出码：$LASTEXITCODE"
