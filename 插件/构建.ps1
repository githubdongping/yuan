# 第一方插件构建 —— 把 插件/示例/*.c 编成 插件/构建/*.dll（插件 ABI v1）。
#
# 用法：
#   pwsh -File 插件/构建.ps1                 # 编全部示例插件
#   pwsh -File 插件/构建.ps1 -清理           # 清掉 插件/构建
#   pwsh -File 插件/构建.ps1 -输出 D:\x\插件  # 指定输出目录
param(
    [string]$输出 = "插件/构建",
    [switch]$清理
)

$ErrorActionPreference = "Stop"
$根 = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Set-Location $根

if ($清理) {
    Remove-Item $输出 -Recurse -Force -ErrorAction SilentlyContinue
    Write-Host "已清理：$输出"
    exit 0
}

$gcc = (Get-Command gcc -ErrorAction SilentlyContinue).Source
if (-not $gcc -and (Test-Path "D:\msys64\ucrt64\bin\gcc.exe")) { $gcc = "D:\msys64\ucrt64\bin\gcc.exe" }
if (-not $gcc) {
    Write-Warning "找不到 gcc，无法构建插件（需要 MinGW-w64 / MSYS2 gcc）。"
    exit 2
}

New-Item -ItemType Directory -Force $输出 | Out-Null
$源文件 = Get-ChildItem "插件/示例" -Filter *.c
if (-not $源文件) { throw "插件/示例 下没有 .c" }

$失败 = 0
foreach ($f in $源文件) {
    $dll = Join-Path $输出 ($f.BaseName + ".dll")
    & $gcc -shared -std=c99 -O2 -Wall -Wextra -I "扩展/示例" $f.FullName -o $dll
    if ($LASTEXITCODE -ne 0) {
        Write-Host "[失败] $($f.Name)"
        $失败++
    } else {
        Write-Host "[通过] $dll（$([math]::Round((Get-Item $dll).Length / 1024.0, 1)) KB）"
    }
}
if ($失败 -gt 0) { throw "$失败 个插件构建失败" }
Write-Host "插件输出目录：$输出（用 源语言插件路径 指向它，或放到 <exe目录>\插件）"
