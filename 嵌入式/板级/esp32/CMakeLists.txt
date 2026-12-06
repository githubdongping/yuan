# ESP32 板级组件（ESP-IDF 形态）
#
# 用法：把本目录整个复制/软链到某个 ESP-IDF 工程的 components/源语言/ 下，
# 并让 导出器 生成 program.c 放到本目录（构建前）：
#   .\嵌入式\导出器\target\debug\导出器.exe 应用.y --输出 嵌入式\板级\esp32\program.c
# 然后 idf.py build flash monitor。
idf_component_register(
    SRCS
        "${CMAKE_CURRENT_LIST_DIR}/平台.c"
        "${CMAKE_CURRENT_LIST_DIR}/启动.c"
        "${CMAKE_CURRENT_LIST_DIR}/../../运行时/sy_vm.c"
        "${CMAKE_CURRENT_LIST_DIR}/program.c"
    INCLUDE_DIRS
        "${CMAKE_CURRENT_LIST_DIR}"
        "${CMAKE_CURRENT_LIST_DIR}/../../运行时"
    REQUIRES driver esp_timer
)
