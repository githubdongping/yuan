@echo off
rem 构建源语言 C 扩展示例（窄 ABI v1）。
rem 产物：硬件.dll（放在 <可执行文件目录>\扩展\ 下即可被自动加载）。
setlocal
set GCC=D:\msys64\ucrt64\bin\gcc.exe
"%GCC%" -shared -O2 -o 硬件.dll 硬件.c || goto :err
echo 已生成 硬件.dll
exit /b 0
:err
echo 构建失败
exit /b 1
