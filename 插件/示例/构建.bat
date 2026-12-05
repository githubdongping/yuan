@echo off
rem 构建源语言插件示例（插件 ABI v1 子集）。
rem 产物：问候.dll —— 放到 <可执行文件目录>\插件\ 下即可被自动加载。
setlocal
set GCC=D:\msys64\ucrt64\bin\gcc.exe
"%GCC%" -shared -O2 -o 问候.dll 问候.c || goto :err
echo 已生成 问候.dll
exit /b 0
:err
echo 构建失败
exit /b 1
