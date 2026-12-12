# 与 Python 的能力差距（库级，自动生成）

本文件由 `工具/行为对拍.py` 机械生成，请勿手改。

`工具/对拍账本.py` 管的是**语言级**（内建函数、内建类型的方法）；
本文件管**库级**：每个标准包的模块级函数/类/常量，以及包里自定义类型的方法。

- ✅ = CPython 有这个能力，我们也有（英文名对得上）；
- ❌ = CPython 有，我们没有；
- 「我们多」= 我们的导出里，CPython 对应模块没有同英文名的（自研或改名的部分）。

## 总览

| 包 | CPython 模块 | 覆盖 | CPython 有 | 覆盖率 | 缺 | 我们多 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `网络套接字` | `socket` | 2 | 219 | 0.9% | 217 | 10 |
| `数据库` | `sqlite3` | 1 | 199 | 0.5% | 198 | 2 |
| `系统` | `os`、`sys` | 9 | 143 | 6.3% | 134 | 10 |
| `词法` | `tokenize` | 0 | 118 | 0.0% | 118 | 3 |
| `检查` | `inspect` | 9 | 106 | 8.5% | 97 | 1 |
| `类型注解` | `typing` | 18 | 109 | 16.5% | 91 | 2 |
| `序列化` | `pickle` | 4 | 90 | 4.4% | 86 | 0 |
| `动态库` | `ctypes` | 0 | 82 | 0.0% | 82 | 4 |
| `日志` | `logging` | 37 | 110 | 33.6% | 73 | 3 |
| `归档` | `tarfile` | 0 | 71 | 0.0% | 71 | 3 |
| `反汇编` | `dis` | 1 | 56 | 1.8% | 55 | 1 |
| `日历` | `calendar` | 1 | 54 | 1.9% | 53 | 5 |
| `网络请求` | `urllib.request` | 1 | 48 | 2.1% | 47 | 7 |
| `压缩包` | `zipfile` | 0 | 40 | 0.0% | 40 | 4 |
| `子进程` | `subprocess` | 3 | 38 | 7.9% | 35 | 3 |
| `日期时间` | `datetime` | 12 | 40 | 30.0% | 28 | 7 |
| `压缩` | `zlib` | 2 | 29 | 6.9% | 27 | 4 |
| `标记语言` | `xml.etree.ElementTree` | 1 | 26 | 3.8% | 25 | 3 |
| `运算符` | `operator` | 30 | 55 | 54.5% | 25 | 0 |
| `标记` | `xml.etree.ElementTree` | 2 | 26 | 7.7% | 24 | 8 |
| `正则` | `re` | 9 | 33 | 27.3% | 24 | 5 |
| `文件工具` | `shutil` | 7 | 30 | 23.3% | 23 | 4 |
| `表格` | `csv` | 0 | 21 | 0.0% | 21 | 4 |
| `路径` | `os.path` | 6 | 27 | 22.2% | 21 | 3 |
| `配置` | `configparser` | 1 | 22 | 4.5% | 21 | 9 |
| `文件` | `io` | 1 | 21 | 4.8% | 20 | 18 |
| `线程` | `threading` | 2 | 22 | 9.1% | 20 | 15 |
| `平台` | `platform` | 10 | 29 | 34.5% | 19 | 3 |
| `输入输出` | `io` | 2 | 21 | 9.5% | 19 | 15 |
| `命令行参数` | `argparse` | 1 | 18 | 5.6% | 17 | 3 |
| `垃圾回收` | `gc` | 8 | 25 | 32.0% | 17 | 1 |
| `调试` | `pdb` | 0 | 17 | 0.0% | 17 | 5 |
| `回溯` | `traceback` | 5 | 21 | 23.8% | 16 | 0 |
| `编码` | `base64` | 10 | 26 | 38.5% | 16 | 4 |
| `哈希` | `hashlib` | 3 | 18 | 16.7% | 15 | 2 |
| `唯一标识` | `uuid` | 1 | 16 | 6.2% | 15 | 0 |
| `日期` | `datetime` | 5 | 20 | 25.0% | 15 | 17 |
| `标识` | `uuid` | 3 | 16 | 18.8% | 13 | 0 |
| `随机` | `random` | 21 | 33 | 63.6% | 12 | 2 |
| `临时文件` | `tempfile` | 3 | 14 | 21.4% | 11 | 0 |
| `文本模板` | `string` | 1 | 12 | 8.3% | 11 | 2 |
| `网络服务` | `http.server` | 0 | 11 | 0.0% | 11 | 2 |
| `翻译` | `gettext` | 6 | 17 | 35.3% | 11 | 1 |
| `数据类` | `dataclasses` | 3 | 13 | 23.1% | 10 | 0 |
| `时间` | `time` | 14 | 24 | 58.3% | 10 | 0 |
| `统计` | `statistics` | 16 | 25 | 64.0% | 9 | 1 |
| `警告` | `warnings` | 4 | 13 | 30.8% | 9 | 4 |
| `差异比较` | `difflib` | 4 | 12 | 33.3% | 8 | 2 |
| `打包序列化` | `struct` | 0 | 8 | 0.0% | 8 | 2 |
| `异步工具` | `asyncio` | 0 | 7 | 0.0% | 7 | 4 |
| `选项解析` | `getopt` | 1 | 8 | 12.5% | 7 | 0 |
| `通配符` | `glob` | 2 | 9 | 22.2% | 7 | 3 |
| `数组` | `array` | 15 | 21 | 71.4% | 6 | 0 |
| `上下文` | `contextlib` | 3 | 8 | 37.5% | 5 | 0 |
| `二进制打包` | `struct` | 3 | 8 | 37.5% | 5 | 0 |
| `函数工具` | `functools` | 9 | 14 | 64.3% | 5 | 1 |
| `性能分析` | `cProfile` | 0 | 5 | 0.0% | 5 | 6 |
| `签名` | `hmac` | 1 | 6 | 16.7% | 5 | 2 |
| `结构化` | `struct` | 3 | 8 | 37.5% | 5 | 0 |
| `美化打印` | `pprint` | 2 | 7 | 28.6% | 5 | 0 |
| `选择器` | `selectors` | 1 | 6 | 16.7% | 5 | 3 |
| `集合工具` | `collections` | 4 | 9 | 44.4% | 5 | 21 |
| `复制` | `copy` | 2 | 6 | 33.3% | 4 | 0 |
| `持久字典` | `dbm` | 0 | 4 | 0.0% | 4 | 7 |
| `货架` | `shelve` | 1 | 5 | 20.0% | 4 | 0 |
| `密钥` | `secrets` | 2 | 5 | 40.0% | 3 | 1 |
| `数据交换` | `json` | 2 | 5 | 40.0% | 3 | 1 |
| `时间跨度` | `datetime` | 4 | 7 | 57.1% | 3 | 6 |
| `行缓存` | `linecache` | 4 | 7 | 57.1% | 3 | 0 |
| `队列` | `queue` | 4 | 7 | 57.1% | 3 | 8 |
| `二分` | `bisect` | 4 | 6 | 66.7% | 2 | 0 |
| `字符串常量` | `string` | 10 | 12 | 83.3% | 2 | 0 |
| `单元测试` | `unittest` | 0 | 1 | 0.0% | 1 | 9 |
| `堆` | `heapq` | 7 | 8 | 87.5% | 1 | 0 |
| `排版` | `textwrap` | 5 | 6 | 83.3% | 1 | 0 |
| `数学` | `math` | 61 | 62 | 98.4% | 1 | 1 |
| `文本包装` | `textwrap` | 5 | 6 | 83.3% | 1 | 0 |
| `调度` | `sched` | 1 | 2 | 50.0% | 1 | 3 |
| `迭代工具` | `itertools` | 19 | 20 | 95.0% | 1 | 0 |
| `退出处理` | `atexit` | 2 | 2 | 100.0% | 0 | 1 |

## 明细（按缺口从大到小）

### `网络套接字`（CPython：`socket`）—— 缺 217 项

我们多出来的：`发送`、`发送全部`、`取地址`、`取对端地址`、`接受`、`接收`、`监听`、`绑定`、`设置超时`、`连接`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `close` | 函数 | `关闭` | ✅ |
| `socket` | 类 | `套接字` | ✅ |
| `AF_APPLETALK` | 常量 | — | ❌ |
| `AF_BLUETOOTH` | 常量 | — | ❌ |
| `AF_DECnet` | 常量 | — | ❌ |
| `AF_HYPERV` | 常量 | — | ❌ |
| `AF_INET` | 常量 | — | ❌ |
| `AF_INET6` | 常量 | — | ❌ |
| `AF_IPX` | 常量 | — | ❌ |
| `AF_IRDA` | 常量 | — | ❌ |
| `AF_LINK` | 常量 | — | ❌ |
| `AF_SNA` | 常量 | — | ❌ |
| `AF_UNSPEC` | 常量 | — | ❌ |
| `AI_ADDRCONFIG` | 常量 | — | ❌ |
| `AI_ALL` | 常量 | — | ❌ |
| `AI_CANONNAME` | 常量 | — | ❌ |
| `AI_NUMERICHOST` | 常量 | — | ❌ |
| `AI_NUMERICSERV` | 常量 | — | ❌ |
| `AI_PASSIVE` | 常量 | — | ❌ |
| `AI_V4MAPPED` | 常量 | — | ❌ |
| `AddressFamily` | 类 | — | ❌ |
| `AddressInfo` | 类 | — | ❌ |
| `BDADDR_ANY` | 常量 | — | ❌ |
| `BDADDR_LOCAL` | 常量 | — | ❌ |
| `BTPROTO_RFCOMM` | 常量 | — | ❌ |
| `CAPI` | 常量 | — | ❌ |
| `EAGAIN` | 常量 | — | ❌ |
| `EAI_AGAIN` | 常量 | — | ❌ |
| `EAI_BADFLAGS` | 常量 | — | ❌ |
| `EAI_FAIL` | 常量 | — | ❌ |
| `EAI_FAMILY` | 常量 | — | ❌ |
| `EAI_MEMORY` | 常量 | — | ❌ |
| `EAI_NODATA` | 常量 | — | ❌ |
| `EAI_NONAME` | 常量 | — | ❌ |
| `EAI_SERVICE` | 常量 | — | ❌ |
| `EAI_SOCKTYPE` | 常量 | — | ❌ |
| `EBADF` | 常量 | — | ❌ |
| `EWOULDBLOCK` | 常量 | — | ❌ |
| `HVSOCKET_ADDRESS_FLAG_PASSTHRU` | 常量 | — | ❌ |
| `HVSOCKET_CONNECTED_SUSPEND` | 常量 | — | ❌ |
| `HVSOCKET_CONNECT_TIMEOUT` | 常量 | — | ❌ |
| `HVSOCKET_CONNECT_TIMEOUT_MAX` | 常量 | — | ❌ |
| `HV_GUID_BROADCAST` | 常量 | — | ❌ |
| `HV_GUID_CHILDREN` | 常量 | — | ❌ |
| `HV_GUID_LOOPBACK` | 常量 | — | ❌ |
| `HV_GUID_PARENT` | 常量 | — | ❌ |
| `HV_GUID_WILDCARD` | 常量 | — | ❌ |
| `HV_GUID_ZERO` | 常量 | — | ❌ |
| `HV_PROTOCOL_RAW` | 常量 | — | ❌ |
| `INADDR_ALLHOSTS_GROUP` | 常量 | — | ❌ |
| `INADDR_ANY` | 常量 | — | ❌ |
| `INADDR_BROADCAST` | 常量 | — | ❌ |
| `INADDR_LOOPBACK` | 常量 | — | ❌ |
| `INADDR_MAX_LOCAL_GROUP` | 常量 | — | ❌ |
| `INADDR_NONE` | 常量 | — | ❌ |
| `INADDR_UNSPEC_GROUP` | 常量 | — | ❌ |
| `IPPORT_RESERVED` | 常量 | — | ❌ |
| `IPPORT_USERRESERVED` | 常量 | — | ❌ |
| `IPPROTO_AH` | 常量 | — | ❌ |
| `IPPROTO_CBT` | 常量 | — | ❌ |
| `IPPROTO_DSTOPTS` | 常量 | — | ❌ |
| `IPPROTO_EGP` | 常量 | — | ❌ |
| `IPPROTO_ESP` | 常量 | — | ❌ |
| `IPPROTO_FRAGMENT` | 常量 | — | ❌ |
| `IPPROTO_GGP` | 常量 | — | ❌ |
| `IPPROTO_HOPOPTS` | 常量 | — | ❌ |
| `IPPROTO_ICLFXBM` | 常量 | — | ❌ |
| `IPPROTO_ICMP` | 常量 | — | ❌ |
| `IPPROTO_ICMPV6` | 常量 | — | ❌ |
| `IPPROTO_IDP` | 常量 | — | ❌ |
| `IPPROTO_IGMP` | 常量 | — | ❌ |
| `IPPROTO_IGP` | 常量 | — | ❌ |
| `IPPROTO_IP` | 常量 | — | ❌ |
| `IPPROTO_IPV4` | 常量 | — | ❌ |
| `IPPROTO_IPV6` | 常量 | — | ❌ |
| `IPPROTO_L2TP` | 常量 | — | ❌ |
| `IPPROTO_MAX` | 常量 | — | ❌ |
| `IPPROTO_ND` | 常量 | — | ❌ |
| `IPPROTO_NONE` | 常量 | — | ❌ |
| `IPPROTO_PGM` | 常量 | — | ❌ |
| `IPPROTO_PIM` | 常量 | — | ❌ |
| `IPPROTO_PUP` | 常量 | — | ❌ |
| `IPPROTO_RAW` | 常量 | — | ❌ |
| `IPPROTO_RDP` | 常量 | — | ❌ |
| `IPPROTO_ROUTING` | 常量 | — | ❌ |
| `IPPROTO_SCTP` | 常量 | — | ❌ |
| `IPPROTO_ST` | 常量 | — | ❌ |
| `IPPROTO_TCP` | 常量 | — | ❌ |
| `IPPROTO_UDP` | 常量 | — | ❌ |
| `IPV6_CHECKSUM` | 常量 | — | ❌ |
| `IPV6_DONTFRAG` | 常量 | — | ❌ |
| `IPV6_HOPLIMIT` | 常量 | — | ❌ |
| `IPV6_HOPOPTS` | 常量 | — | ❌ |
| `IPV6_JOIN_GROUP` | 常量 | — | ❌ |
| `IPV6_LEAVE_GROUP` | 常量 | — | ❌ |
| `IPV6_MULTICAST_HOPS` | 常量 | — | ❌ |
| `IPV6_MULTICAST_IF` | 常量 | — | ❌ |
| `IPV6_MULTICAST_LOOP` | 常量 | — | ❌ |
| `IPV6_PKTINFO` | 常量 | — | ❌ |
| `IPV6_RECVRTHDR` | 常量 | — | ❌ |
| `IPV6_RECVTCLASS` | 常量 | — | ❌ |
| `IPV6_RTHDR` | 常量 | — | ❌ |
| `IPV6_TCLASS` | 常量 | — | ❌ |
| `IPV6_UNICAST_HOPS` | 常量 | — | ❌ |
| `IPV6_V6ONLY` | 常量 | — | ❌ |
| `IP_ADD_MEMBERSHIP` | 常量 | — | ❌ |
| `IP_ADD_SOURCE_MEMBERSHIP` | 常量 | — | ❌ |
| `IP_BLOCK_SOURCE` | 常量 | — | ❌ |
| `IP_DROP_MEMBERSHIP` | 常量 | — | ❌ |
| `IP_DROP_SOURCE_MEMBERSHIP` | 常量 | — | ❌ |
| `IP_HDRINCL` | 常量 | — | ❌ |
| `IP_MULTICAST_IF` | 常量 | — | ❌ |
| `IP_MULTICAST_LOOP` | 常量 | — | ❌ |
| `IP_MULTICAST_TTL` | 常量 | — | ❌ |
| `IP_OPTIONS` | 常量 | — | ❌ |
| `IP_PKTINFO` | 常量 | — | ❌ |
| `IP_RECVDSTADDR` | 常量 | — | ❌ |
| `IP_RECVTOS` | 常量 | — | ❌ |
| `IP_TOS` | 常量 | — | ❌ |
| `IP_TTL` | 常量 | — | ❌ |
| `IP_UNBLOCK_SOURCE` | 常量 | — | ❌ |
| `MSG_BCAST` | 常量 | — | ❌ |
| `MSG_CTRUNC` | 常量 | — | ❌ |
| `MSG_DONTROUTE` | 常量 | — | ❌ |
| `MSG_ERRQUEUE` | 常量 | — | ❌ |
| `MSG_MCAST` | 常量 | — | ❌ |
| `MSG_OOB` | 常量 | — | ❌ |
| `MSG_PEEK` | 常量 | — | ❌ |
| `MSG_TRUNC` | 常量 | — | ❌ |
| `MSG_WAITALL` | 常量 | — | ❌ |
| `MsgFlag` | 类 | — | ❌ |
| `NI_DGRAM` | 常量 | — | ❌ |
| `NI_MAXHOST` | 常量 | — | ❌ |
| `NI_MAXSERV` | 常量 | — | ❌ |
| `NI_NAMEREQD` | 常量 | — | ❌ |
| `NI_NOFQDN` | 常量 | — | ❌ |
| `NI_NUMERICHOST` | 常量 | — | ❌ |
| `NI_NUMERICSERV` | 常量 | — | ❌ |
| `RCVALL_MAX` | 常量 | — | ❌ |
| `RCVALL_OFF` | 常量 | — | ❌ |
| `RCVALL_ON` | 常量 | — | ❌ |
| `RCVALL_SOCKETLEVELONLY` | 常量 | — | ❌ |
| `SHUT_RD` | 常量 | — | ❌ |
| `SHUT_RDWR` | 常量 | — | ❌ |
| `SHUT_WR` | 常量 | — | ❌ |
| `SIO_KEEPALIVE_VALS` | 常量 | — | ❌ |
| `SIO_LOOPBACK_FAST_PATH` | 常量 | — | ❌ |
| `SIO_RCVALL` | 常量 | — | ❌ |
| `SOCK_DGRAM` | 常量 | — | ❌ |
| `SOCK_RAW` | 常量 | — | ❌ |
| `SOCK_RDM` | 常量 | — | ❌ |
| `SOCK_SEQPACKET` | 常量 | — | ❌ |
| `SOCK_STREAM` | 常量 | — | ❌ |
| `SOL_IP` | 常量 | — | ❌ |
| `SOL_SOCKET` | 常量 | — | ❌ |
| `SOL_TCP` | 常量 | — | ❌ |
| `SOL_UDP` | 常量 | — | ❌ |
| `SOMAXCONN` | 常量 | — | ❌ |
| `SO_ACCEPTCONN` | 常量 | — | ❌ |
| `SO_BROADCAST` | 常量 | — | ❌ |
| `SO_DEBUG` | 常量 | — | ❌ |
| `SO_DONTROUTE` | 常量 | — | ❌ |
| `SO_ERROR` | 常量 | — | ❌ |
| `SO_EXCLUSIVEADDRUSE` | 常量 | — | ❌ |
| `SO_KEEPALIVE` | 常量 | — | ❌ |
| `SO_LINGER` | 常量 | — | ❌ |
| `SO_OOBINLINE` | 常量 | — | ❌ |
| `SO_RCVBUF` | 常量 | — | ❌ |
| `SO_RCVLOWAT` | 常量 | — | ❌ |
| `SO_RCVTIMEO` | 常量 | — | ❌ |
| `SO_REUSEADDR` | 常量 | — | ❌ |
| `SO_SNDBUF` | 常量 | — | ❌ |
| `SO_SNDLOWAT` | 常量 | — | ❌ |
| `SO_SNDTIMEO` | 常量 | — | ❌ |
| `SO_TYPE` | 常量 | — | ❌ |
| `SO_USELOOPBACK` | 常量 | — | ❌ |
| `SocketIO` | 类 | — | ❌ |
| `SocketKind` | 类 | — | ❌ |
| `SocketType` | 类 | — | ❌ |
| `TCP_FASTOPEN` | 常量 | — | ❌ |
| `TCP_KEEPCNT` | 常量 | — | ❌ |
| `TCP_KEEPIDLE` | 常量 | — | ❌ |
| `TCP_KEEPINTVL` | 常量 | — | ❌ |
| `TCP_MAXSEG` | 常量 | — | ❌ |
| `TCP_NODELAY` | 常量 | — | ❌ |
| `create_connection` | 函数 | — | ❌ |
| `create_server` | 函数 | — | ❌ |
| `dup` | 函数 | — | ❌ |
| `errorTab` | 常量 | — | ❌ |
| `fromfd` | 函数 | — | ❌ |
| `fromshare` | 函数 | — | ❌ |
| `gaierror` | 类 | — | ❌ |
| `getaddrinfo` | 函数 | — | ❌ |
| `getdefaulttimeout` | 函数 | — | ❌ |
| `getfqdn` | 函数 | — | ❌ |
| `gethostbyaddr` | 函数 | — | ❌ |
| `gethostbyname` | 函数 | — | ❌ |
| `gethostbyname_ex` | 函数 | — | ❌ |
| `gethostname` | 函数 | — | ❌ |
| `getnameinfo` | 函数 | — | ❌ |
| `getprotobyname` | 函数 | — | ❌ |
| `getservbyname` | 函数 | — | ❌ |
| `getservbyport` | 函数 | — | ❌ |
| `has_dualstack_ipv6` | 函数 | — | ❌ |
| `has_ipv6` | 常量 | — | ❌ |
| `herror` | 类 | — | ❌ |
| `htonl` | 函数 | — | ❌ |
| `htons` | 函数 | — | ❌ |
| `if_indextoname` | 函数 | — | ❌ |
| `if_nameindex` | 函数 | — | ❌ |
| `if_nametoindex` | 函数 | — | ❌ |
| `inet_aton` | 函数 | — | ❌ |
| `inet_ntoa` | 函数 | — | ❌ |
| `inet_ntop` | 函数 | — | ❌ |
| `inet_pton` | 函数 | — | ❌ |
| `ntohl` | 函数 | — | ❌ |
| `ntohs` | 函数 | — | ❌ |
| `setdefaulttimeout` | 函数 | — | ❌ |
| `socketpair` | 函数 | — | ❌ |

### `数据库`（CPython：`sqlite3`）—— 缺 198 项

我们多出来的：`执行`、`表名`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `connect` | 函数 | `连接` | ✅ |
| `Blob` | 类 | — | ❌ |
| `Connection` | 类 | — | ❌ |
| `Cursor` | 类 | — | ❌ |
| `DataError` | 类 | — | ❌ |
| `DatabaseError` | 类 | — | ❌ |
| `Error` | 类 | — | ❌ |
| `IntegrityError` | 类 | — | ❌ |
| `InterfaceError` | 类 | — | ❌ |
| `InternalError` | 类 | — | ❌ |
| `LEGACY_TRANSACTION_CONTROL` | 常量 | — | ❌ |
| `NotSupportedError` | 类 | — | ❌ |
| `OperationalError` | 类 | — | ❌ |
| `PARSE_COLNAMES` | 常量 | — | ❌ |
| `PARSE_DECLTYPES` | 常量 | — | ❌ |
| `PrepareProtocol` | 类 | — | ❌ |
| `ProgrammingError` | 类 | — | ❌ |
| `Row` | 类 | — | ❌ |
| `SQLITE_ABORT` | 常量 | — | ❌ |
| `SQLITE_ABORT_ROLLBACK` | 常量 | — | ❌ |
| `SQLITE_ALTER_TABLE` | 常量 | — | ❌ |
| `SQLITE_ANALYZE` | 常量 | — | ❌ |
| `SQLITE_ATTACH` | 常量 | — | ❌ |
| `SQLITE_AUTH` | 常量 | — | ❌ |
| `SQLITE_AUTH_USER` | 常量 | — | ❌ |
| `SQLITE_BUSY` | 常量 | — | ❌ |
| `SQLITE_BUSY_RECOVERY` | 常量 | — | ❌ |
| `SQLITE_BUSY_SNAPSHOT` | 常量 | — | ❌ |
| `SQLITE_BUSY_TIMEOUT` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN_CONVPATH` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN_DIRTYWAL` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN_FULLPATH` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN_ISDIR` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN_NOTEMPDIR` | 常量 | — | ❌ |
| `SQLITE_CANTOPEN_SYMLINK` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_CHECK` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_COMMITHOOK` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_FOREIGNKEY` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_FUNCTION` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_NOTNULL` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_PINNED` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_PRIMARYKEY` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_ROWID` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_TRIGGER` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_UNIQUE` | 常量 | — | ❌ |
| `SQLITE_CONSTRAINT_VTAB` | 常量 | — | ❌ |
| `SQLITE_CORRUPT` | 常量 | — | ❌ |
| `SQLITE_CORRUPT_INDEX` | 常量 | — | ❌ |
| `SQLITE_CORRUPT_SEQUENCE` | 常量 | — | ❌ |
| `SQLITE_CORRUPT_VTAB` | 常量 | — | ❌ |
| `SQLITE_CREATE_INDEX` | 常量 | — | ❌ |
| `SQLITE_CREATE_TABLE` | 常量 | — | ❌ |
| `SQLITE_CREATE_TEMP_INDEX` | 常量 | — | ❌ |
| `SQLITE_CREATE_TEMP_TABLE` | 常量 | — | ❌ |
| `SQLITE_CREATE_TEMP_TRIGGER` | 常量 | — | ❌ |
| `SQLITE_CREATE_TEMP_VIEW` | 常量 | — | ❌ |
| `SQLITE_CREATE_TRIGGER` | 常量 | — | ❌ |
| `SQLITE_CREATE_VIEW` | 常量 | — | ❌ |
| `SQLITE_CREATE_VTABLE` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_DEFENSIVE` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_DQS_DDL` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_DQS_DML` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_ENABLE_FKEY` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_ENABLE_FTS3_TOKENIZER` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_ENABLE_LOAD_EXTENSION` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_ENABLE_QPSG` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_ENABLE_TRIGGER` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_ENABLE_VIEW` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_LEGACY_ALTER_TABLE` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_LEGACY_FILE_FORMAT` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_RESET_DATABASE` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_TRIGGER_EQP` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_TRUSTED_SCHEMA` | 常量 | — | ❌ |
| `SQLITE_DBCONFIG_WRITABLE_SCHEMA` | 常量 | — | ❌ |
| `SQLITE_DELETE` | 常量 | — | ❌ |
| `SQLITE_DENY` | 常量 | — | ❌ |
| `SQLITE_DETACH` | 常量 | — | ❌ |
| `SQLITE_DONE` | 常量 | — | ❌ |
| `SQLITE_DROP_INDEX` | 常量 | — | ❌ |
| `SQLITE_DROP_TABLE` | 常量 | — | ❌ |
| `SQLITE_DROP_TEMP_INDEX` | 常量 | — | ❌ |
| `SQLITE_DROP_TEMP_TABLE` | 常量 | — | ❌ |
| `SQLITE_DROP_TEMP_TRIGGER` | 常量 | — | ❌ |
| `SQLITE_DROP_TEMP_VIEW` | 常量 | — | ❌ |
| `SQLITE_DROP_TRIGGER` | 常量 | — | ❌ |
| `SQLITE_DROP_VIEW` | 常量 | — | ❌ |
| `SQLITE_DROP_VTABLE` | 常量 | — | ❌ |
| `SQLITE_EMPTY` | 常量 | — | ❌ |
| `SQLITE_ERROR` | 常量 | — | ❌ |
| `SQLITE_ERROR_MISSING_COLLSEQ` | 常量 | — | ❌ |
| `SQLITE_ERROR_RETRY` | 常量 | — | ❌ |
| `SQLITE_ERROR_SNAPSHOT` | 常量 | — | ❌ |
| `SQLITE_FORMAT` | 常量 | — | ❌ |
| `SQLITE_FULL` | 常量 | — | ❌ |
| `SQLITE_FUNCTION` | 常量 | — | ❌ |
| `SQLITE_IGNORE` | 常量 | — | ❌ |
| `SQLITE_INSERT` | 常量 | — | ❌ |
| `SQLITE_INTERNAL` | 常量 | — | ❌ |
| `SQLITE_INTERRUPT` | 常量 | — | ❌ |
| `SQLITE_IOERR` | 常量 | — | ❌ |
| `SQLITE_IOERR_ACCESS` | 常量 | — | ❌ |
| `SQLITE_IOERR_AUTH` | 常量 | — | ❌ |
| `SQLITE_IOERR_BEGIN_ATOMIC` | 常量 | — | ❌ |
| `SQLITE_IOERR_BLOCKED` | 常量 | — | ❌ |
| `SQLITE_IOERR_CHECKRESERVEDLOCK` | 常量 | — | ❌ |
| `SQLITE_IOERR_CLOSE` | 常量 | — | ❌ |
| `SQLITE_IOERR_COMMIT_ATOMIC` | 常量 | — | ❌ |
| `SQLITE_IOERR_CONVPATH` | 常量 | — | ❌ |
| `SQLITE_IOERR_CORRUPTFS` | 常量 | — | ❌ |
| `SQLITE_IOERR_DATA` | 常量 | — | ❌ |
| `SQLITE_IOERR_DELETE` | 常量 | — | ❌ |
| `SQLITE_IOERR_DELETE_NOENT` | 常量 | — | ❌ |
| `SQLITE_IOERR_DIR_CLOSE` | 常量 | — | ❌ |
| `SQLITE_IOERR_DIR_FSYNC` | 常量 | — | ❌ |
| `SQLITE_IOERR_FSTAT` | 常量 | — | ❌ |
| `SQLITE_IOERR_FSYNC` | 常量 | — | ❌ |
| `SQLITE_IOERR_GETTEMPPATH` | 常量 | — | ❌ |
| `SQLITE_IOERR_LOCK` | 常量 | — | ❌ |
| `SQLITE_IOERR_MMAP` | 常量 | — | ❌ |
| `SQLITE_IOERR_NOMEM` | 常量 | — | ❌ |
| `SQLITE_IOERR_RDLOCK` | 常量 | — | ❌ |
| `SQLITE_IOERR_READ` | 常量 | — | ❌ |
| `SQLITE_IOERR_ROLLBACK_ATOMIC` | 常量 | — | ❌ |
| `SQLITE_IOERR_SEEK` | 常量 | — | ❌ |
| `SQLITE_IOERR_SHMLOCK` | 常量 | — | ❌ |
| `SQLITE_IOERR_SHMMAP` | 常量 | — | ❌ |
| `SQLITE_IOERR_SHMOPEN` | 常量 | — | ❌ |
| `SQLITE_IOERR_SHMSIZE` | 常量 | — | ❌ |
| `SQLITE_IOERR_SHORT_READ` | 常量 | — | ❌ |
| `SQLITE_IOERR_TRUNCATE` | 常量 | — | ❌ |
| `SQLITE_IOERR_UNLOCK` | 常量 | — | ❌ |
| `SQLITE_IOERR_VNODE` | 常量 | — | ❌ |
| `SQLITE_IOERR_WRITE` | 常量 | — | ❌ |
| `SQLITE_LIMIT_ATTACHED` | 常量 | — | ❌ |
| `SQLITE_LIMIT_COLUMN` | 常量 | — | ❌ |
| `SQLITE_LIMIT_COMPOUND_SELECT` | 常量 | — | ❌ |
| `SQLITE_LIMIT_EXPR_DEPTH` | 常量 | — | ❌ |
| `SQLITE_LIMIT_FUNCTION_ARG` | 常量 | — | ❌ |
| `SQLITE_LIMIT_LENGTH` | 常量 | — | ❌ |
| `SQLITE_LIMIT_LIKE_PATTERN_LENGTH` | 常量 | — | ❌ |
| `SQLITE_LIMIT_SQL_LENGTH` | 常量 | — | ❌ |
| `SQLITE_LIMIT_TRIGGER_DEPTH` | 常量 | — | ❌ |
| `SQLITE_LIMIT_VARIABLE_NUMBER` | 常量 | — | ❌ |
| `SQLITE_LIMIT_VDBE_OP` | 常量 | — | ❌ |
| `SQLITE_LIMIT_WORKER_THREADS` | 常量 | — | ❌ |
| `SQLITE_LOCKED` | 常量 | — | ❌ |
| `SQLITE_LOCKED_SHAREDCACHE` | 常量 | — | ❌ |
| `SQLITE_LOCKED_VTAB` | 常量 | — | ❌ |
| `SQLITE_MISMATCH` | 常量 | — | ❌ |
| `SQLITE_MISUSE` | 常量 | — | ❌ |
| `SQLITE_NOLFS` | 常量 | — | ❌ |
| `SQLITE_NOMEM` | 常量 | — | ❌ |
| `SQLITE_NOTADB` | 常量 | — | ❌ |
| `SQLITE_NOTFOUND` | 常量 | — | ❌ |
| `SQLITE_NOTICE` | 常量 | — | ❌ |
| `SQLITE_NOTICE_RECOVER_ROLLBACK` | 常量 | — | ❌ |
| `SQLITE_NOTICE_RECOVER_WAL` | 常量 | — | ❌ |
| `SQLITE_OK` | 常量 | — | ❌ |
| `SQLITE_OK_LOAD_PERMANENTLY` | 常量 | — | ❌ |
| `SQLITE_OK_SYMLINK` | 常量 | — | ❌ |
| `SQLITE_PERM` | 常量 | — | ❌ |
| `SQLITE_PRAGMA` | 常量 | — | ❌ |
| `SQLITE_PROTOCOL` | 常量 | — | ❌ |
| `SQLITE_RANGE` | 常量 | — | ❌ |
| `SQLITE_READ` | 常量 | — | ❌ |
| `SQLITE_READONLY` | 常量 | — | ❌ |
| `SQLITE_READONLY_CANTINIT` | 常量 | — | ❌ |
| `SQLITE_READONLY_CANTLOCK` | 常量 | — | ❌ |
| `SQLITE_READONLY_DBMOVED` | 常量 | — | ❌ |
| `SQLITE_READONLY_DIRECTORY` | 常量 | — | ❌ |
| `SQLITE_READONLY_RECOVERY` | 常量 | — | ❌ |
| `SQLITE_READONLY_ROLLBACK` | 常量 | — | ❌ |
| `SQLITE_RECURSIVE` | 常量 | — | ❌ |
| `SQLITE_REINDEX` | 常量 | — | ❌ |
| `SQLITE_ROW` | 常量 | — | ❌ |
| `SQLITE_SAVEPOINT` | 常量 | — | ❌ |
| `SQLITE_SCHEMA` | 常量 | — | ❌ |
| `SQLITE_SELECT` | 常量 | — | ❌ |
| `SQLITE_TOOBIG` | 常量 | — | ❌ |
| `SQLITE_TRANSACTION` | 常量 | — | ❌ |
| `SQLITE_UPDATE` | 常量 | — | ❌ |
| `SQLITE_WARNING` | 常量 | — | ❌ |
| `SQLITE_WARNING_AUTOINDEX` | 常量 | — | ❌ |
| `Warning` | 类 | — | ❌ |
| `adapt` | 函数 | — | ❌ |
| `adapters` | 常量 | — | ❌ |
| `apilevel` | 常量 | — | ❌ |
| `complete_statement` | 函数 | — | ❌ |
| `converters` | 常量 | — | ❌ |
| `enable_callback_tracebacks` | 函数 | — | ❌ |
| `paramstyle` | 常量 | — | ❌ |
| `register_adapter` | 函数 | — | ❌ |
| `register_converter` | 函数 | — | ❌ |
| `sqlite_version` | 常量 | — | ❌ |
| `sqlite_version_info` | 常量 | — | ❌ |
| `threadsafety` | 常量 | — | ❌ |

### `系统`（CPython：`os`、`sys`）—— 缺 134 项

我们多出来的：`列表目录`、`删除环境变量`、`处理器数`、`当前目录`、`当前进程号`、`架构`、`系统名`、`统计文件`、`设置当前目录`、`设置环境变量`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `argv` | 常量 | `命令行参数` | ✅ |
| `exit` | 函数 | `退出` | ✅ |
| `getenv` | 函数 | `环境变量` | ✅ |
| `getrecursionlimit` | 函数 | `递归限制` | ✅ |
| `maxsize` | 常量 | `最大整数` | ✅ |
| `meta_path` | 常量 | `导入查找器` | ✅ |
| `path` | 常量 | `路径列表` | ✅ |
| `platform` | 常量 | `平台` | ✅ |
| `setrecursionlimit` | 函数 | `设置递归限制` | ✅ |
| `EX_OK` | 常量 | — | ❌ |
| `F_OK` | 常量 | — | ❌ |
| `O_APPEND` | 常量 | — | ❌ |
| `O_BINARY` | 常量 | — | ❌ |
| `O_CREAT` | 常量 | — | ❌ |
| `O_EXCL` | 常量 | — | ❌ |
| `O_NOINHERIT` | 常量 | — | ❌ |
| `O_RANDOM` | 常量 | — | ❌ |
| `O_RDONLY` | 常量 | — | ❌ |
| `O_RDWR` | 常量 | — | ❌ |
| `O_SEQUENTIAL` | 常量 | — | ❌ |
| `O_SHORT_LIVED` | 常量 | — | ❌ |
| `O_TEMPORARY` | 常量 | — | ❌ |
| `O_TEXT` | 常量 | — | ❌ |
| `O_TRUNC` | 常量 | — | ❌ |
| `O_WRONLY` | 常量 | — | ❌ |
| `P_DETACH` | 常量 | — | ❌ |
| `P_NOWAIT` | 常量 | — | ❌ |
| `P_NOWAITO` | 常量 | — | ❌ |
| `P_OVERLAY` | 常量 | — | ❌ |
| `P_WAIT` | 常量 | — | ❌ |
| `PathLike` | 类 | — | ❌ |
| `R_OK` | 常量 | — | ❌ |
| `SEEK_CUR` | 常量 | — | ❌ |
| `SEEK_END` | 常量 | — | ❌ |
| `SEEK_SET` | 常量 | — | ❌ |
| `TMP_MAX` | 常量 | — | ❌ |
| `W_OK` | 常量 | — | ❌ |
| `X_OK` | 常量 | — | ❌ |
| `activate_stack_trampoline` | 函数 | — | ❌ |
| `add_dll_directory` | 函数 | — | ❌ |
| `addaudithook` | 函数 | — | ❌ |
| `altsep` | 常量 | — | ❌ |
| `api_version` | 常量 | — | ❌ |
| `audit` | 函数 | — | ❌ |
| `base_exec_prefix` | 常量 | — | ❌ |
| `base_prefix` | 常量 | — | ❌ |
| `breakpointhook` | 函数 | — | ❌ |
| `builtin_module_names` | 常量 | — | ❌ |
| `byteorder` | 常量 | — | ❌ |
| `call_tracing` | 函数 | — | ❌ |
| `copyright` | 常量 | — | ❌ |
| `curdir` | 常量 | — | ❌ |
| `deactivate_stack_trampoline` | 函数 | — | ❌ |
| `defpath` | 常量 | — | ❌ |
| `devnull` | 常量 | — | ❌ |
| `displayhook` | 函数 | — | ❌ |
| `dllhandle` | 常量 | — | ❌ |
| `dont_write_bytecode` | 常量 | — | ❌ |
| `environ` | 常量 | — | ❌ |
| `exc_info` | 函数 | — | ❌ |
| `excepthook` | 函数 | — | ❌ |
| `exception` | 函数 | — | ❌ |
| `exec_prefix` | 常量 | — | ❌ |
| `execl` | 函数 | — | ❌ |
| `execle` | 函数 | — | ❌ |
| `execlp` | 函数 | — | ❌ |
| `execlpe` | 函数 | — | ❌ |
| `executable` | 常量 | — | ❌ |
| `execvp` | 函数 | — | ❌ |
| `execvpe` | 函数 | — | ❌ |
| `extsep` | 常量 | — | ❌ |
| `fdopen` | 函数 | — | ❌ |
| `flags` | 常量 | — | ❌ |
| `float_info` | 常量 | — | ❌ |
| `float_repr_style` | 常量 | — | ❌ |
| `fsdecode` | 函数 | — | ❌ |
| `fsencode` | 函数 | — | ❌ |
| `get_asyncgen_hooks` | 函数 | — | ❌ |
| `get_coroutine_origin_tracking_depth` | 函数 | — | ❌ |
| `get_exec_path` | 函数 | — | ❌ |
| `get_int_max_str_digits` | 函数 | — | ❌ |
| `getallocatedblocks` | 函数 | — | ❌ |
| `getdefaultencoding` | 函数 | — | ❌ |
| `getfilesystemencodeerrors` | 函数 | — | ❌ |
| `getfilesystemencoding` | 函数 | — | ❌ |
| `getprofile` | 函数 | — | ❌ |
| `getrefcount` | 函数 | — | ❌ |
| `getsizeof` | 函数 | — | ❌ |
| `getswitchinterval` | 函数 | — | ❌ |
| `gettrace` | 函数 | — | ❌ |
| `getunicodeinternedsize` | 函数 | — | ❌ |
| `getwindowsversion` | 函数 | — | ❌ |
| `hash_info` | 常量 | — | ❌ |
| `hexversion` | 常量 | — | ❌ |
| `implementation` | 常量 | — | ❌ |
| `int_info` | 常量 | — | ❌ |
| `intern` | 函数 | — | ❌ |
| `is_finalizing` | 函数 | — | ❌ |
| `is_stack_trampoline_active` | 函数 | — | ❌ |
| `linesep` | 常量 | — | ❌ |
| `makedirs` | 函数 | — | ❌ |
| `maxunicode` | 常量 | — | ❌ |
| `modules` | 常量 | — | ❌ |
| `name` | 常量 | — | ❌ |
| `orig_argv` | 常量 | — | ❌ |
| `pardir` | 常量 | — | ❌ |
| `path_hooks` | 常量 | — | ❌ |
| `path_importer_cache` | 常量 | — | ❌ |
| `pathsep` | 常量 | — | ❌ |
| `platlibdir` | 常量 | — | ❌ |
| `popen` | 函数 | — | ❌ |
| `prefix` | 常量 | — | ❌ |
| `pycache_prefix` | 常量 | — | ❌ |
| `removedirs` | 函数 | — | ❌ |
| `renames` | 函数 | — | ❌ |
| `sep` | 常量 | — | ❌ |
| `set_asyncgen_hooks` | 函数 | — | ❌ |
| `set_coroutine_origin_tracking_depth` | 函数 | — | ❌ |
| `set_int_max_str_digits` | 函数 | — | ❌ |
| `setprofile` | 函数 | — | ❌ |
| `setswitchinterval` | 函数 | — | ❌ |
| `settrace` | 函数 | — | ❌ |
| `spawnl` | 函数 | — | ❌ |
| `spawnle` | 函数 | — | ❌ |
| `stat_result` | 类 | — | ❌ |
| `statvfs_result` | 类 | — | ❌ |
| `stderr` | 常量 | — | ❌ |
| `stdin` | 常量 | — | ❌ |
| `stdlib_module_names` | 常量 | — | ❌ |
| `stdout` | 常量 | — | ❌ |
| `supports_bytes_environ` | 常量 | — | ❌ |
| `supports_dir_fd` | 常量 | — | ❌ |
| `supports_effective_ids` | 常量 | — | ❌ |
| `supports_fd` | 常量 | — | ❌ |
| `supports_follow_symlinks` | 常量 | — | ❌ |
| `terminal_size` | 类 | — | ❌ |
| `thread_info` | 常量 | — | ❌ |
| `unraisablehook` | 函数 | — | ❌ |
| `version` | 常量 | — | ❌ |
| `version_info` | 常量 | — | ❌ |
| `walk` | 函数 | — | ❌ |
| `warnoptions` | 常量 | — | ❌ |
| `winver` | 常量 | — | ❌ |

### `词法`（CPython：`tokenize`）—— 缺 118 项

我们多出来的：`分割`、`引号`、`拼接`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `AMPER` | 常量 | — | ❌ |
| `AMPEREQUAL` | 常量 | — | ❌ |
| `AT` | 常量 | — | ❌ |
| `ATEQUAL` | 常量 | — | ❌ |
| `BOM_UTF8` | 常量 | — | ❌ |
| `Binnumber` | 常量 | — | ❌ |
| `CIRCUMFLEX` | 常量 | — | ❌ |
| `CIRCUMFLEXEQUAL` | 常量 | — | ❌ |
| `COLON` | 常量 | — | ❌ |
| `COLONEQUAL` | 常量 | — | ❌ |
| `COMMA` | 常量 | — | ❌ |
| `COMMENT` | 常量 | — | ❌ |
| `Comment` | 常量 | — | ❌ |
| `ContStr` | 常量 | — | ❌ |
| `DEDENT` | 常量 | — | ❌ |
| `DOT` | 常量 | — | ❌ |
| `DOUBLESLASH` | 常量 | — | ❌ |
| `DOUBLESLASHEQUAL` | 常量 | — | ❌ |
| `DOUBLESTAR` | 常量 | — | ❌ |
| `DOUBLESTAREQUAL` | 常量 | — | ❌ |
| `Decnumber` | 常量 | — | ❌ |
| `Double` | 常量 | — | ❌ |
| `Double3` | 常量 | — | ❌ |
| `ELLIPSIS` | 常量 | — | ❌ |
| `ENCODING` | 常量 | — | ❌ |
| `ENDMARKER` | 常量 | — | ❌ |
| `EQEQUAL` | 常量 | — | ❌ |
| `EQUAL` | 常量 | — | ❌ |
| `ERRORTOKEN` | 常量 | — | ❌ |
| `EXACT_TOKEN_TYPES` | 常量 | — | ❌ |
| `EXCLAMATION` | 常量 | — | ❌ |
| `Expfloat` | 常量 | — | ❌ |
| `Exponent` | 常量 | — | ❌ |
| `FSTRING_END` | 常量 | — | ❌ |
| `FSTRING_MIDDLE` | 常量 | — | ❌ |
| `FSTRING_START` | 常量 | — | ❌ |
| `Floatnumber` | 常量 | — | ❌ |
| `Funny` | 常量 | — | ❌ |
| `GREATER` | 常量 | — | ❌ |
| `GREATEREQUAL` | 常量 | — | ❌ |
| `Hexnumber` | 常量 | — | ❌ |
| `INDENT` | 常量 | — | ❌ |
| `Ignore` | 常量 | — | ❌ |
| `Imagnumber` | 常量 | — | ❌ |
| `Intnumber` | 常量 | — | ❌ |
| `LBRACE` | 常量 | — | ❌ |
| `LEFTSHIFT` | 常量 | — | ❌ |
| `LEFTSHIFTEQUAL` | 常量 | — | ❌ |
| `LESS` | 常量 | — | ❌ |
| `LESSEQUAL` | 常量 | — | ❌ |
| `LPAR` | 常量 | — | ❌ |
| `LSQB` | 常量 | — | ❌ |
| `MINEQUAL` | 常量 | — | ❌ |
| `MINUS` | 常量 | — | ❌ |
| `NAME` | 常量 | — | ❌ |
| `NEWLINE` | 常量 | — | ❌ |
| `NL` | 常量 | — | ❌ |
| `NOTEQUAL` | 常量 | — | ❌ |
| `NT_OFFSET` | 常量 | — | ❌ |
| `NUMBER` | 常量 | — | ❌ |
| `N_TOKENS` | 常量 | — | ❌ |
| `Name` | 常量 | — | ❌ |
| `Number` | 常量 | — | ❌ |
| `OP` | 常量 | — | ❌ |
| `Octnumber` | 常量 | — | ❌ |
| `PERCENT` | 常量 | — | ❌ |
| `PERCENTEQUAL` | 常量 | — | ❌ |
| `PLUS` | 常量 | — | ❌ |
| `PLUSEQUAL` | 常量 | — | ❌ |
| `PlainToken` | 常量 | — | ❌ |
| `Pointfloat` | 常量 | — | ❌ |
| `PseudoExtras` | 常量 | — | ❌ |
| `PseudoToken` | 常量 | — | ❌ |
| `RARROW` | 常量 | — | ❌ |
| `RBRACE` | 常量 | — | ❌ |
| `RIGHTSHIFT` | 常量 | — | ❌ |
| `RIGHTSHIFTEQUAL` | 常量 | — | ❌ |
| `RPAR` | 常量 | — | ❌ |
| `RSQB` | 常量 | — | ❌ |
| `SEMI` | 常量 | — | ❌ |
| `SLASH` | 常量 | — | ❌ |
| `SLASHEQUAL` | 常量 | — | ❌ |
| `SOFT_KEYWORD` | 常量 | — | ❌ |
| `STAR` | 常量 | — | ❌ |
| `STAREQUAL` | 常量 | — | ❌ |
| `STRING` | 常量 | — | ❌ |
| `Single` | 常量 | — | ❌ |
| `Single3` | 常量 | — | ❌ |
| `Special` | 常量 | — | ❌ |
| `String` | 常量 | — | ❌ |
| `StringPrefix` | 常量 | — | ❌ |
| `TILDE` | 常量 | — | ❌ |
| `TYPE_COMMENT` | 常量 | — | ❌ |
| `TYPE_IGNORE` | 常量 | — | ❌ |
| `Token` | 常量 | — | ❌ |
| `TokenError` | 类 | — | ❌ |
| `TokenInfo` | 类 | — | ❌ |
| `Triple` | 常量 | — | ❌ |
| `Untokenizer` | 类 | — | ❌ |
| `VBAR` | 常量 | — | ❌ |
| `VBAREQUAL` | 常量 | — | ❌ |
| `Whitespace` | 常量 | — | ❌ |
| `any` | 函数 | — | ❌ |
| `blank_re` | 常量 | — | ❌ |
| `cookie_re` | 常量 | — | ❌ |
| `detect_encoding` | 函数 | — | ❌ |
| `endpats` | 常量 | — | ❌ |
| `generate_tokens` | 函数 | — | ❌ |
| `group` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `maybe` | 函数 | — | ❌ |
| `open` | 函数 | — | ❌ |
| `single_quoted` | 常量 | — | ❌ |
| `tabsize` | 常量 | — | ❌ |
| `tok_name` | 常量 | — | ❌ |
| `tokenize` | 函数 | — | ❌ |
| `triple_quoted` | 常量 | — | ❌ |
| `untokenize` | 函数 | — | ❌ |

### `检查`（CPython：`inspect`）—— 缺 97 项

我们多出来的：`取限定名`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `getdoc` | 函数 | `取文档` | ✅ |
| `getmembers` | 函数 | `取成员` | ✅ |
| `getsourcefile` | 函数 | `取源文件` | ✅ |
| `isclass` | 函数 | `是类` | ✅ |
| `isfunction` | 函数 | `是函数` | ✅ |
| `isgenerator` | 函数 | `是生成器` | ✅ |
| `ismethod` | 函数 | `是方法` | ✅ |
| `ismodule` | 函数 | `是模块` | ✅ |
| `signature` | 函数 | `签名` | ✅ |
| `AGEN_CLOSED` | 常量 | — | ❌ |
| `AGEN_CREATED` | 常量 | — | ❌ |
| `AGEN_RUNNING` | 常量 | — | ❌ |
| `AGEN_SUSPENDED` | 常量 | — | ❌ |
| `ArgInfo` | 类 | — | ❌ |
| `Arguments` | 类 | — | ❌ |
| `Attribute` | 类 | — | ❌ |
| `BlockFinder` | 类 | — | ❌ |
| `BoundArguments` | 类 | — | ❌ |
| `BufferFlags` | 类 | — | ❌ |
| `CORO_CLOSED` | 常量 | — | ❌ |
| `CORO_CREATED` | 常量 | — | ❌ |
| `CORO_RUNNING` | 常量 | — | ❌ |
| `CORO_SUSPENDED` | 常量 | — | ❌ |
| `CO_ASYNC_GENERATOR` | 常量 | — | ❌ |
| `CO_COROUTINE` | 常量 | — | ❌ |
| `CO_GENERATOR` | 常量 | — | ❌ |
| `CO_ITERABLE_COROUTINE` | 常量 | — | ❌ |
| `CO_NESTED` | 常量 | — | ❌ |
| `CO_NEWLOCALS` | 常量 | — | ❌ |
| `CO_NOFREE` | 常量 | — | ❌ |
| `CO_OPTIMIZED` | 常量 | — | ❌ |
| `CO_VARARGS` | 常量 | — | ❌ |
| `CO_VARKEYWORDS` | 常量 | — | ❌ |
| `ClassFoundException` | 类 | — | ❌ |
| `ClosureVars` | 类 | — | ❌ |
| `EndOfBlock` | 类 | — | ❌ |
| `FrameInfo` | 类 | — | ❌ |
| `FullArgSpec` | 类 | — | ❌ |
| `GEN_CLOSED` | 常量 | — | ❌ |
| `GEN_CREATED` | 常量 | — | ❌ |
| `GEN_RUNNING` | 常量 | — | ❌ |
| `GEN_SUSPENDED` | 常量 | — | ❌ |
| `Parameter` | 类 | — | ❌ |
| `Signature` | 类 | — | ❌ |
| `TPFLAGS_IS_ABSTRACT` | 常量 | — | ❌ |
| `Traceback` | 类 | — | ❌ |
| `classify_class_attrs` | 函数 | — | ❌ |
| `cleandoc` | 函数 | — | ❌ |
| `currentframe` | 函数 | — | ❌ |
| `findsource` | 函数 | — | ❌ |
| `formatannotation` | 函数 | — | ❌ |
| `formatannotationrelativeto` | 函数 | — | ❌ |
| `formatargvalues` | 函数 | — | ❌ |
| `get_annotations` | 函数 | — | ❌ |
| `getabsfile` | 函数 | — | ❌ |
| `getargs` | 函数 | — | ❌ |
| `getargvalues` | 函数 | — | ❌ |
| `getasyncgenlocals` | 函数 | — | ❌ |
| `getasyncgenstate` | 函数 | — | ❌ |
| `getattr_static` | 函数 | — | ❌ |
| `getblock` | 函数 | — | ❌ |
| `getcallargs` | 函数 | — | ❌ |
| `getclasstree` | 函数 | — | ❌ |
| `getclosurevars` | 函数 | — | ❌ |
| `getcomments` | 函数 | — | ❌ |
| `getcoroutinelocals` | 函数 | — | ❌ |
| `getcoroutinestate` | 函数 | — | ❌ |
| `getfile` | 函数 | — | ❌ |
| `getframeinfo` | 函数 | — | ❌ |
| `getfullargspec` | 函数 | — | ❌ |
| `getgeneratorlocals` | 函数 | — | ❌ |
| `getgeneratorstate` | 函数 | — | ❌ |
| `getinnerframes` | 函数 | — | ❌ |
| `getlineno` | 函数 | — | ❌ |
| `getmembers_static` | 函数 | — | ❌ |
| `getmodule` | 函数 | — | ❌ |
| `getmodulename` | 函数 | — | ❌ |
| `getmro` | 函数 | — | ❌ |
| `getouterframes` | 函数 | — | ❌ |
| `getsource` | 函数 | — | ❌ |
| `getsourcelines` | 函数 | — | ❌ |
| `indentsize` | 函数 | — | ❌ |
| `isabstract` | 函数 | — | ❌ |
| `isasyncgen` | 函数 | — | ❌ |
| `isasyncgenfunction` | 函数 | — | ❌ |
| `isawaitable` | 函数 | — | ❌ |
| `isbuiltin` | 函数 | — | ❌ |
| `iscode` | 函数 | — | ❌ |
| `iscoroutine` | 函数 | — | ❌ |
| `iscoroutinefunction` | 函数 | — | ❌ |
| `isdatadescriptor` | 函数 | — | ❌ |
| `isframe` | 函数 | — | ❌ |
| `isgeneratorfunction` | 函数 | — | ❌ |
| `isgetsetdescriptor` | 函数 | — | ❌ |
| `iskeyword` | 函数 | — | ❌ |
| `ismemberdescriptor` | 函数 | — | ❌ |
| `ismethoddescriptor` | 函数 | — | ❌ |
| `ismethodwrapper` | 函数 | — | ❌ |
| `isroutine` | 函数 | — | ❌ |
| `istraceback` | 函数 | — | ❌ |
| `markcoroutinefunction` | 函数 | — | ❌ |
| `modulesbyfile` | 常量 | — | ❌ |
| `stack` | 函数 | — | ❌ |
| `trace` | 函数 | — | ❌ |
| `unwrap` | 函数 | — | ❌ |
| `walktree` | 函数 | — | ❌ |

### `类型注解`（CPython：`typing`）—— 缺 91 项

我们多出来的：`文本型`、`无类型`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Any` | 类 | `任意` | ✅ |
| `Callable` | 函数 | `可调用` | ✅ |
| `Dict` | 函数 | `字典型` | ✅ |
| `FrozenSet` | 函数 | `冻结集合型` | ✅ |
| `Generic` | 类 | `泛型` | ✅ |
| `Iterable` | 函数 | `可迭代` | ✅ |
| `Iterator` | 函数 | `迭代器` | ✅ |
| `List` | 函数 | `列表型` | ✅ |
| `Mapping` | 函数 | `映射` | ✅ |
| `Optional` | 函数 | `可选` | ✅ |
| `Sequence` | 函数 | `序列` | ✅ |
| `Set` | 函数 | `集合型` | ✅ |
| `SupportsFloat` | 类 | `浮点型` | ✅ |
| `SupportsInt` | 类 | `整数型` | ✅ |
| `Tuple` | 函数 | `元组型` | ✅ |
| `Type` | 函数 | `类型` | ✅ |
| `TypeVar` | 类 | `类型变量` | ✅ |
| `Union` | 函数 | `联合` | ✅ |
| `AbstractSet` | 函数 | — | ❌ |
| `Annotated` | 函数 | — | ❌ |
| `AnyStr` | 常量 | — | ❌ |
| `AsyncGenerator` | 函数 | — | ❌ |
| `AsyncIterable` | 函数 | — | ❌ |
| `AsyncIterator` | 函数 | — | ❌ |
| `Awaitable` | 函数 | — | ❌ |
| `BinaryIO` | 类 | — | ❌ |
| `ByteString` | 函数 | — | ❌ |
| `CT_co` | 常量 | — | ❌ |
| `ChainMap` | 函数 | — | ❌ |
| `ClassVar` | 函数 | — | ❌ |
| `Collection` | 函数 | — | ❌ |
| `Concatenate` | 函数 | — | ❌ |
| `Container` | 函数 | — | ❌ |
| `Coroutine` | 函数 | — | ❌ |
| `Counter` | 函数 | — | ❌ |
| `DefaultDict` | 函数 | — | ❌ |
| `Deque` | 函数 | — | ❌ |
| `EXCLUDED_ATTRIBUTES` | 常量 | — | ❌ |
| `Final` | 函数 | — | ❌ |
| `ForwardRef` | 类 | — | ❌ |
| `Generator` | 函数 | — | ❌ |
| `Hashable` | 函数 | — | ❌ |
| `IO` | 类 | — | ❌ |
| `ItemsView` | 函数 | — | ❌ |
| `KT` | 常量 | — | ❌ |
| `KeysView` | 函数 | — | ❌ |
| `Literal` | 函数 | — | ❌ |
| `LiteralString` | 函数 | — | ❌ |
| `MappingView` | 函数 | — | ❌ |
| `MutableMapping` | 函数 | — | ❌ |
| `MutableSequence` | 函数 | — | ❌ |
| `MutableSet` | 函数 | — | ❌ |
| `NamedTuple` | 函数 | — | ❌ |
| `NamedTupleMeta` | 类 | — | ❌ |
| `Never` | 函数 | — | ❌ |
| `NewType` | 类 | — | ❌ |
| `NoDefault` | 常量 | — | ❌ |
| `NoReturn` | 函数 | — | ❌ |
| `NotRequired` | 函数 | — | ❌ |
| `OrderedDict` | 函数 | — | ❌ |
| `ParamSpec` | 类 | — | ❌ |
| `ParamSpecArgs` | 类 | — | ❌ |
| `ParamSpecKwargs` | 类 | — | ❌ |
| `Protocol` | 类 | — | ❌ |
| `ReadOnly` | 函数 | — | ❌ |
| `Required` | 函数 | — | ❌ |
| `Reversible` | 函数 | — | ❌ |
| `Self` | 函数 | — | ❌ |
| `Sized` | 函数 | — | ❌ |
| `SupportsAbs` | 类 | — | ❌ |
| `SupportsBytes` | 类 | — | ❌ |
| `SupportsComplex` | 类 | — | ❌ |
| `SupportsIndex` | 类 | — | ❌ |
| `SupportsRound` | 类 | — | ❌ |
| `T` | 常量 | — | ❌ |
| `TYPE_CHECKING` | 常量 | — | ❌ |
| `T_co` | 常量 | — | ❌ |
| `T_contra` | 常量 | — | ❌ |
| `TextIO` | 类 | — | ❌ |
| `TypeAlias` | 函数 | — | ❌ |
| `TypeAliasType` | 类 | — | ❌ |
| `TypeGuard` | 函数 | — | ❌ |
| `TypeIs` | 函数 | — | ❌ |
| `TypeVarTuple` | 类 | — | ❌ |
| `TypedDict` | 函数 | — | ❌ |
| `Unpack` | 函数 | — | ❌ |
| `VT` | 常量 | — | ❌ |
| `VT_co` | 常量 | — | ❌ |
| `V_co` | 常量 | — | ❌ |
| `ValuesView` | 函数 | — | ❌ |
| `assert_never` | 函数 | — | ❌ |
| `assert_type` | 函数 | — | ❌ |
| `cast` | 函数 | — | ❌ |
| `clear_overloads` | 函数 | — | ❌ |
| `dataclass_transform` | 函数 | — | ❌ |
| `final` | 函数 | — | ❌ |
| `get_args` | 函数 | — | ❌ |
| `get_origin` | 函数 | — | ❌ |
| `get_overloads` | 函数 | — | ❌ |
| `get_protocol_members` | 函数 | — | ❌ |
| `get_type_hints` | 函数 | — | ❌ |
| `is_protocol` | 函数 | — | ❌ |
| `is_typeddict` | 函数 | — | ❌ |
| `no_type_check` | 函数 | — | ❌ |
| `no_type_check_decorator` | 函数 | — | ❌ |
| `overload` | 函数 | — | ❌ |
| `override` | 函数 | — | ❌ |
| `reveal_type` | 函数 | — | ❌ |
| `runtime_checkable` | 函数 | — | ❌ |

### `序列化`（CPython：`pickle`）—— 缺 86 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `dump` | 函数 | `写文件` | ✅ |
| `dumps` | 函数 | `转文本` | ✅ |
| `load` | 函数 | `读文件` | ✅ |
| `loads` | 函数 | `从文本` | ✅ |
| `ADDITEMS` | 常量 | — | ❌ |
| `APPEND` | 常量 | — | ❌ |
| `APPENDS` | 常量 | — | ❌ |
| `BINBYTES` | 常量 | — | ❌ |
| `BINBYTES8` | 常量 | — | ❌ |
| `BINFLOAT` | 常量 | — | ❌ |
| `BINGET` | 常量 | — | ❌ |
| `BININT` | 常量 | — | ❌ |
| `BININT1` | 常量 | — | ❌ |
| `BININT2` | 常量 | — | ❌ |
| `BINPERSID` | 常量 | — | ❌ |
| `BINPUT` | 常量 | — | ❌ |
| `BINSTRING` | 常量 | — | ❌ |
| `BINUNICODE` | 常量 | — | ❌ |
| `BINUNICODE8` | 常量 | — | ❌ |
| `BUILD` | 常量 | — | ❌ |
| `BYTEARRAY8` | 常量 | — | ❌ |
| `DEFAULT_PROTOCOL` | 常量 | — | ❌ |
| `DICT` | 常量 | — | ❌ |
| `DUP` | 常量 | — | ❌ |
| `EMPTY_DICT` | 常量 | — | ❌ |
| `EMPTY_LIST` | 常量 | — | ❌ |
| `EMPTY_SET` | 常量 | — | ❌ |
| `EMPTY_TUPLE` | 常量 | — | ❌ |
| `EXT1` | 常量 | — | ❌ |
| `EXT2` | 常量 | — | ❌ |
| `EXT4` | 常量 | — | ❌ |
| `FALSE` | 常量 | — | ❌ |
| `FLOAT` | 常量 | — | ❌ |
| `FRAME` | 常量 | — | ❌ |
| `FROZENSET` | 常量 | — | ❌ |
| `GET` | 常量 | — | ❌ |
| `GLOBAL` | 常量 | — | ❌ |
| `HIGHEST_PROTOCOL` | 常量 | — | ❌ |
| `INST` | 常量 | — | ❌ |
| `INT` | 常量 | — | ❌ |
| `LIST` | 常量 | — | ❌ |
| `LONG` | 常量 | — | ❌ |
| `LONG1` | 常量 | — | ❌ |
| `LONG4` | 常量 | — | ❌ |
| `LONG_BINGET` | 常量 | — | ❌ |
| `LONG_BINPUT` | 常量 | — | ❌ |
| `MARK` | 常量 | — | ❌ |
| `MEMOIZE` | 常量 | — | ❌ |
| `NEWFALSE` | 常量 | — | ❌ |
| `NEWOBJ` | 常量 | — | ❌ |
| `NEWOBJ_EX` | 常量 | — | ❌ |
| `NEWTRUE` | 常量 | — | ❌ |
| `NEXT_BUFFER` | 常量 | — | ❌ |
| `NONE` | 常量 | — | ❌ |
| `OBJ` | 常量 | — | ❌ |
| `PERSID` | 常量 | — | ❌ |
| `POP` | 常量 | — | ❌ |
| `POP_MARK` | 常量 | — | ❌ |
| `PROTO` | 常量 | — | ❌ |
| `PUT` | 常量 | — | ❌ |
| `PickleBuffer` | 类 | — | ❌ |
| `PickleError` | 类 | — | ❌ |
| `Pickler` | 类 | — | ❌ |
| `PicklingError` | 类 | — | ❌ |
| `READONLY_BUFFER` | 常量 | — | ❌ |
| `REDUCE` | 常量 | — | ❌ |
| `SETITEM` | 常量 | — | ❌ |
| `SETITEMS` | 常量 | — | ❌ |
| `SHORT_BINBYTES` | 常量 | — | ❌ |
| `SHORT_BINSTRING` | 常量 | — | ❌ |
| `SHORT_BINUNICODE` | 常量 | — | ❌ |
| `STACK_GLOBAL` | 常量 | — | ❌ |
| `STOP` | 常量 | — | ❌ |
| `STRING` | 常量 | — | ❌ |
| `TRUE` | 常量 | — | ❌ |
| `TUPLE` | 常量 | — | ❌ |
| `TUPLE1` | 常量 | — | ❌ |
| `TUPLE2` | 常量 | — | ❌ |
| `TUPLE3` | 常量 | — | ❌ |
| `UNICODE` | 常量 | — | ❌ |
| `Unpickler` | 类 | — | ❌ |
| `UnpicklingError` | 类 | — | ❌ |
| `bytes_types` | 常量 | — | ❌ |
| `compatible_formats` | 常量 | — | ❌ |
| `decode_long` | 函数 | — | ❌ |
| `dispatch_table` | 常量 | — | ❌ |
| `encode_long` | 函数 | — | ❌ |
| `format_version` | 常量 | — | ❌ |
| `maxsize` | 常量 | — | ❌ |
| `whichmodule` | 函数 | — | ❌ |

### `动态库`（CPython：`ctypes`）—— 缺 82 项

我们多出来的：`关闭`、`取函数`、`打开`、`调用`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ARRAY` | 函数 | — | ❌ |
| `ArgumentError` | 类 | — | ❌ |
| `Array` | 类 | — | ❌ |
| `CDLL` | 类 | — | ❌ |
| `CFUNCTYPE` | 函数 | — | ❌ |
| `DEFAULT_MODE` | 常量 | — | ❌ |
| `DllCanUnloadNow` | 函数 | — | ❌ |
| `DllGetClassObject` | 函数 | — | ❌ |
| `FormatError` | 函数 | — | ❌ |
| `GetLastError` | 函数 | — | ❌ |
| `HRESULT` | 类 | — | ❌ |
| `LibraryLoader` | 类 | — | ❌ |
| `LittleEndianStructure` | 类 | — | ❌ |
| `LittleEndianUnion` | 类 | — | ❌ |
| `OleDLL` | 类 | — | ❌ |
| `POINTER` | 函数 | — | ❌ |
| `PYFUNCTYPE` | 函数 | — | ❌ |
| `PyDLL` | 类 | — | ❌ |
| `RTLD_GLOBAL` | 常量 | — | ❌ |
| `RTLD_LOCAL` | 常量 | — | ❌ |
| `SIZEOF_TIME_T` | 常量 | — | ❌ |
| `SetPointerType` | 函数 | — | ❌ |
| `Structure` | 类 | — | ❌ |
| `Union` | 类 | — | ❌ |
| `WINFUNCTYPE` | 函数 | — | ❌ |
| `WinDLL` | 类 | — | ❌ |
| `WinError` | 函数 | — | ❌ |
| `addressof` | 函数 | — | ❌ |
| `alignment` | 函数 | — | ❌ |
| `byref` | 函数 | — | ❌ |
| `c_bool` | 类 | — | ❌ |
| `c_buffer` | 函数 | — | ❌ |
| `c_byte` | 类 | — | ❌ |
| `c_char` | 类 | — | ❌ |
| `c_char_p` | 类 | — | ❌ |
| `c_double` | 类 | — | ❌ |
| `c_float` | 类 | — | ❌ |
| `c_int` | 类 | — | ❌ |
| `c_int16` | 类 | — | ❌ |
| `c_int32` | 类 | — | ❌ |
| `c_int64` | 类 | — | ❌ |
| `c_int8` | 类 | — | ❌ |
| `c_long` | 类 | — | ❌ |
| `c_longdouble` | 类 | — | ❌ |
| `c_longlong` | 类 | — | ❌ |
| `c_short` | 类 | — | ❌ |
| `c_size_t` | 类 | — | ❌ |
| `c_ssize_t` | 类 | — | ❌ |
| `c_time_t` | 类 | — | ❌ |
| `c_ubyte` | 类 | — | ❌ |
| `c_uint` | 类 | — | ❌ |
| `c_uint16` | 类 | — | ❌ |
| `c_uint32` | 类 | — | ❌ |
| `c_uint64` | 类 | — | ❌ |
| `c_uint8` | 类 | — | ❌ |
| `c_ulong` | 类 | — | ❌ |
| `c_ulonglong` | 类 | — | ❌ |
| `c_ushort` | 类 | — | ❌ |
| `c_void_p` | 类 | — | ❌ |
| `c_voidp` | 类 | — | ❌ |
| `c_wchar` | 类 | — | ❌ |
| `c_wchar_p` | 类 | — | ❌ |
| `cast` | 函数 | — | ❌ |
| `cdll` | 常量 | — | ❌ |
| `create_string_buffer` | 函数 | — | ❌ |
| `create_unicode_buffer` | 函数 | — | ❌ |
| `get_errno` | 函数 | — | ❌ |
| `get_last_error` | 函数 | — | ❌ |
| `memmove` | 函数 | — | ❌ |
| `memset` | 函数 | — | ❌ |
| `oledll` | 常量 | — | ❌ |
| `pointer` | 函数 | — | ❌ |
| `py_object` | 类 | — | ❌ |
| `pydll` | 常量 | — | ❌ |
| `pythonapi` | 常量 | — | ❌ |
| `resize` | 函数 | — | ❌ |
| `set_errno` | 函数 | — | ❌ |
| `set_last_error` | 函数 | — | ❌ |
| `sizeof` | 函数 | — | ❌ |
| `string_at` | 函数 | — | ❌ |
| `windll` | 常量 | — | ❌ |
| `wstring_at` | 函数 | — | ❌ |

### `日志`（CPython：`logging`）—— 缺 73 项

我们多出来的：`取记录列表`、`根记录器`、`级别数`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `CRITICAL` | 常量 | `严重` | ✅ |
| `DEBUG` | 常量 | `调试` | ✅ |
| `ERROR` | 常量 | `错误` | ✅ |
| `FileHandler` | 类 | `新建文件处理器` | ✅ |
| `Formatter` | 类 | `新建格式化器` | ✅ |
| `INFO` | 常量 | `信息` | ✅ |
| `NOTSET` | 常量 | `未设置` | ✅ |
| `NullHandler` | 类 | `新建空处理器` | ✅ |
| `StreamHandler` | 类 | `新建流处理器` | ✅ |
| `WARNING` | 常量 | `警告` | ✅ |
| `addLevelName` | 函数 | `新增级别名` | ✅ |
| `basicConfig` | 函数 | `配置` | ✅ |
| `critical` | 函数 | `记严重` | ✅ |
| `debug` | 函数 | `记调试` | ✅ |
| `disable` | 函数 | `禁用` | ✅ |
| `error` | 函数 | `记错误` | ✅ |
| `exception` | 函数 | `记异常` | ✅ |
| `getLevelName` | 函数 | `级别名` | ✅ |
| `getLogger` | 函数 | `取记录器` | ✅ |
| `info` | 函数 | `记信息` | ✅ |
| `shutdown` | 函数 | `关闭` | ✅ |
| `warning` | 函数 | `记警告` | ✅ |
| `BASIC_FORMAT` | 常量 | — | ❌ |
| `BufferingFormatter` | 类 | — | ❌ |
| `FATAL` | 常量 | — | ❌ |
| `Filter` | 类 | — | ❌ |
| `Filterer` | 类 | — | ❌ |
| `Handler` | 类 | — | ❌ |
| `LogRecord` | 类 | — | ❌ |
| `Logger` | 类 | — | ❌ |
| `LoggerAdapter` | 类 | — | ❌ |
| `Manager` | 类 | — | ❌ |
| `PercentStyle` | 类 | — | ❌ |
| `PlaceHolder` | 类 | — | ❌ |
| `RootLogger` | 类 | — | ❌ |
| `StrFormatStyle` | 类 | — | ❌ |
| `StringTemplateStyle` | 类 | — | ❌ |
| `WARN` | 常量 | — | ❌ |
| `captureWarnings` | 函数 | — | ❌ |
| `currentframe` | 函数 | — | ❌ |
| `fatal` | 函数 | — | ❌ |
| `getHandlerByName` | 函数 | — | ❌ |
| `getHandlerNames` | 函数 | — | ❌ |
| `getLevelNamesMapping` | 函数 | — | ❌ |
| `getLogRecordFactory` | 函数 | — | ❌ |
| `getLoggerClass` | 函数 | — | ❌ |
| `lastResort` | 常量 | — | ❌ |
| `log` | 函数 | — | ❌ |
| `logAsyncioTasks` | 常量 | — | ❌ |
| `logMultiprocessing` | 常量 | — | ❌ |
| `logProcesses` | 常量 | — | ❌ |
| `logThreads` | 常量 | — | ❌ |
| `makeLogRecord` | 函数 | — | ❌ |
| `raiseExceptions` | 常量 | — | ❌ |
| `root` | 常量 | — | ❌ |
| `setLogRecordFactory` | 函数 | — | ❌ |
| `setLoggerClass` | 函数 | — | ❌ |
| `warn` | 函数 | — | ❌ |

**类 `logging.Logger`**（对应我们的 `记录器`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `addHandler` | `加处理器` | ✅ |
| `critical` | `严重` | ✅ |
| `debug` | `调试` | ✅ |
| `error` | `错误` | ✅ |
| `exception` | `异常` | ✅ |
| `getEffectiveLevel` | `取有效级别` | ✅ |
| `info` | `信息` | ✅ |
| `log` | `记录` | ✅ |
| `setLevel` | `设级别` | ✅ |
| `warning` | `警告` | ✅ |
| `addFilter` | — | ❌ |
| `callHandlers` | — | ❌ |
| `fatal` | — | ❌ |
| `filter` | — | ❌ |
| `findCaller` | — | ❌ |
| `getChild` | — | ❌ |
| `getChildren` | — | ❌ |
| `handle` | — | ❌ |
| `hasHandlers` | — | ❌ |
| `isEnabledFor` | — | ❌ |
| `makeRecord` | — | ❌ |
| `manager` | — | ❌ |
| `removeFilter` | — | ❌ |
| `removeHandler` | — | ❌ |
| `root` | — | ❌ |
| `warn` | — | ❌ |

**类 `logging.Handler`**（对应我们的 `处理器`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `close` | `关闭` | ✅ |
| `handle` | `处理` | ✅ |
| `setFormatter` | `设格式` | ✅ |
| `setLevel` | `设级别` | ✅ |
| `acquire` | — | ❌ |
| `addFilter` | — | ❌ |
| `createLock` | — | ❌ |
| `emit` | — | ❌ |
| `filter` | — | ❌ |
| `flush` | — | ❌ |
| `format` | — | ❌ |
| `get_name` | — | ❌ |
| `handleError` | — | ❌ |
| `name` | — | ❌ |
| `release` | — | ❌ |
| `removeFilter` | — | ❌ |
| `set_name` | — | ❌ |

**类 `logging.Formatter`**（对应我们的 `格式化器`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `format` | `格式化` | ✅ |
| `converter` | — | ❌ |
| `default_msec_format` | — | ❌ |
| `default_time_format` | — | ❌ |
| `formatException` | — | ❌ |
| `formatMessage` | — | ❌ |
| `formatStack` | — | ❌ |
| `formatTime` | — | ❌ |
| `usesTime` | — | ❌ |

### `归档`（CPython：`tarfile`）—— 缺 71 项

我们多出来的：`列出`、`打包`、`解包`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `AREGTYPE` | 常量 | — | ❌ |
| `AbsoluteLinkError` | 类 | — | ❌ |
| `AbsolutePathError` | 类 | — | ❌ |
| `BLKTYPE` | 常量 | — | ❌ |
| `BLOCKSIZE` | 常量 | — | ❌ |
| `CHRTYPE` | 常量 | — | ❌ |
| `CONTTYPE` | 常量 | — | ❌ |
| `CompressionError` | 类 | — | ❌ |
| `DEFAULT_FORMAT` | 常量 | — | ❌ |
| `DIRTYPE` | 常量 | — | ❌ |
| `ENCODING` | 常量 | — | ❌ |
| `EOFHeaderError` | 类 | — | ❌ |
| `EmptyHeaderError` | 类 | — | ❌ |
| `ExFileObject` | 类 | — | ❌ |
| `ExtractError` | 类 | — | ❌ |
| `FIFOTYPE` | 常量 | — | ❌ |
| `FilterError` | 类 | — | ❌ |
| `GNUTYPE_LONGLINK` | 常量 | — | ❌ |
| `GNUTYPE_LONGNAME` | 常量 | — | ❌ |
| `GNUTYPE_SPARSE` | 常量 | — | ❌ |
| `GNU_FORMAT` | 常量 | — | ❌ |
| `GNU_MAGIC` | 常量 | — | ❌ |
| `GNU_TYPES` | 常量 | — | ❌ |
| `HeaderError` | 类 | — | ❌ |
| `InvalidHeaderError` | 类 | — | ❌ |
| `LENGTH_LINK` | 常量 | — | ❌ |
| `LENGTH_NAME` | 常量 | — | ❌ |
| `LENGTH_PREFIX` | 常量 | — | ❌ |
| `LNKTYPE` | 常量 | — | ❌ |
| `LinkFallbackError` | 类 | — | ❌ |
| `LinkOutsideDestinationError` | 类 | — | ❌ |
| `NUL` | 常量 | — | ❌ |
| `OutsideDestinationError` | 类 | — | ❌ |
| `PAX_FIELDS` | 常量 | — | ❌ |
| `PAX_FORMAT` | 常量 | — | ❌ |
| `PAX_NAME_FIELDS` | 常量 | — | ❌ |
| `PAX_NUMBER_FIELDS` | 常量 | — | ❌ |
| `POSIX_MAGIC` | 常量 | — | ❌ |
| `RECORDSIZE` | 常量 | — | ❌ |
| `REGTYPE` | 常量 | — | ❌ |
| `REGULAR_TYPES` | 常量 | — | ❌ |
| `ReadError` | 类 | — | ❌ |
| `SOLARIS_XHDTYPE` | 常量 | — | ❌ |
| `SUPPORTED_TYPES` | 常量 | — | ❌ |
| `SYMTYPE` | 常量 | — | ❌ |
| `SpecialFileError` | 类 | — | ❌ |
| `StreamError` | 类 | — | ❌ |
| `SubsequentHeaderError` | 类 | — | ❌ |
| `TarError` | 类 | — | ❌ |
| `TarFile` | 类 | — | ❌ |
| `TarInfo` | 类 | — | ❌ |
| `TruncatedHeaderError` | 类 | — | ❌ |
| `USTAR_FORMAT` | 常量 | — | ❌ |
| `XGLTYPE` | 常量 | — | ❌ |
| `XHDTYPE` | 常量 | — | ❌ |
| `calc_chksums` | 函数 | — | ❌ |
| `copyfileobj` | 函数 | — | ❌ |
| `data_filter` | 函数 | — | ❌ |
| `fully_trusted_filter` | 函数 | — | ❌ |
| `grp` | 常量 | — | ❌ |
| `is_tarfile` | 函数 | — | ❌ |
| `itn` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `nti` | 函数 | — | ❌ |
| `nts` | 函数 | — | ❌ |
| `open` | 函数 | — | ❌ |
| `pwd` | 常量 | — | ❌ |
| `stn` | 函数 | — | ❌ |
| `symlink_exception` | 常量 | — | ❌ |
| `tar_filter` | 函数 | — | ❌ |
| `version` | 常量 | — | ❌ |

### `反汇编`（CPython：`dis`）—— 缺 55 项

我们多出来的：`文本`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `disassemble` | 函数 | `反汇编` | ✅ |
| `ArgResolver` | 类 | — | ❌ |
| `BINARY_OP` | 常量 | — | ❌ |
| `Bytecode` | 类 | — | ❌ |
| `CACHE` | 常量 | — | ❌ |
| `CALL_INTRINSIC_1` | 常量 | — | ❌ |
| `CALL_INTRINSIC_2` | 常量 | — | ❌ |
| `COMPILER_FLAG_NAMES` | 常量 | — | ❌ |
| `CONVERT_VALUE` | 常量 | — | ❌ |
| `ENTER_EXECUTOR` | 常量 | — | ❌ |
| `EXTENDED_ARG` | 常量 | — | ❌ |
| `FOR_ITER` | 常量 | — | ❌ |
| `FUNCTION_ATTR_FLAGS` | 常量 | — | ❌ |
| `Formatter` | 类 | — | ❌ |
| `HAVE_ARGUMENT` | 常量 | — | ❌ |
| `Instruction` | 类 | — | ❌ |
| `JUMP_BACKWARD` | 常量 | — | ❌ |
| `LOAD_ATTR` | 常量 | — | ❌ |
| `LOAD_CONST` | 常量 | — | ❌ |
| `LOAD_FAST_LOAD_FAST` | 常量 | — | ❌ |
| `LOAD_GLOBAL` | 常量 | — | ❌ |
| `LOAD_SUPER_ATTR` | 常量 | — | ❌ |
| `Positions` | 类 | — | ❌ |
| `RETURN_CONST` | 常量 | — | ❌ |
| `SEND` | 常量 | — | ❌ |
| `SET_FUNCTION_ATTRIBUTE` | 常量 | — | ❌ |
| `STORE_FAST_LOAD_FAST` | 常量 | — | ❌ |
| `STORE_FAST_STORE_FAST` | 常量 | — | ❌ |
| `UNKNOWN` | 常量 | — | ❌ |
| `cmp_op` | 常量 | — | ❌ |
| `code_info` | 函数 | — | ❌ |
| `deoptmap` | 常量 | — | ❌ |
| `dis` | 函数 | — | ❌ |
| `disco` | 函数 | — | ❌ |
| `distb` | 函数 | — | ❌ |
| `findlabels` | 函数 | — | ❌ |
| `findlinestarts` | 函数 | — | ❌ |
| `get_instructions` | 函数 | — | ❌ |
| `hasarg` | 常量 | — | ❌ |
| `hascompare` | 常量 | — | ❌ |
| `hasconst` | 常量 | — | ❌ |
| `hasexc` | 常量 | — | ❌ |
| `hasfree` | 常量 | — | ❌ |
| `hasjabs` | 常量 | — | ❌ |
| `hasjrel` | 常量 | — | ❌ |
| `hasjump` | 常量 | — | ❌ |
| `haslocal` | 常量 | — | ❌ |
| `hasname` | 常量 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `name` | 常量 | — | ❌ |
| `op` | 常量 | — | ❌ |
| `opmap` | 常量 | — | ❌ |
| `opname` | 常量 | — | ❌ |
| `pretty_flags` | 函数 | — | ❌ |
| `print_instructions` | 函数 | — | ❌ |
| `show_code` | 函数 | — | ❌ |

### `日历`（CPython：`calendar`）—— 缺 53 项

我们多出来的：`一年天数`、`年历文本`、`月历文本`、`月天数`、`月首星期`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `weekday` | 函数 | `星期几` | ✅ |
| `APRIL` | 常量 | — | ❌ |
| `AUGUST` | 常量 | — | ❌ |
| `Calendar` | 类 | — | ❌ |
| `DECEMBER` | 常量 | — | ❌ |
| `Day` | 类 | — | ❌ |
| `EPOCH` | 常量 | — | ❌ |
| `FEBRUARY` | 常量 | — | ❌ |
| `FRIDAY` | 常量 | — | ❌ |
| `HTMLCalendar` | 类 | — | ❌ |
| `IllegalMonthError` | 类 | — | ❌ |
| `IllegalWeekdayError` | 类 | — | ❌ |
| `JANUARY` | 常量 | — | ❌ |
| `JULY` | 常量 | — | ❌ |
| `JUNE` | 常量 | — | ❌ |
| `LocaleHTMLCalendar` | 类 | — | ❌ |
| `LocaleTextCalendar` | 类 | — | ❌ |
| `MARCH` | 常量 | — | ❌ |
| `MAY` | 常量 | — | ❌ |
| `MONDAY` | 常量 | — | ❌ |
| `Month` | 类 | — | ❌ |
| `NOVEMBER` | 常量 | — | ❌ |
| `OCTOBER` | 常量 | — | ❌ |
| `SATURDAY` | 常量 | — | ❌ |
| `SEPTEMBER` | 常量 | — | ❌ |
| `SUNDAY` | 常量 | — | ❌ |
| `THURSDAY` | 常量 | — | ❌ |
| `TUESDAY` | 常量 | — | ❌ |
| `TextCalendar` | 类 | — | ❌ |
| `WEDNESDAY` | 常量 | — | ❌ |
| `c` | 常量 | — | ❌ |
| `calendar` | 函数 | — | ❌ |
| `day_abbr` | 常量 | — | ❌ |
| `day_name` | 常量 | — | ❌ |
| `different_locale` | 类 | — | ❌ |
| `firstweekday` | 函数 | — | ❌ |
| `format` | 函数 | — | ❌ |
| `formatstring` | 函数 | — | ❌ |
| `isleap` | 函数 | — | ❌ |
| `leapdays` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `mdays` | 常量 | — | ❌ |
| `month` | 函数 | — | ❌ |
| `month_abbr` | 常量 | — | ❌ |
| `month_name` | 常量 | — | ❌ |
| `monthcalendar` | 函数 | — | ❌ |
| `monthrange` | 函数 | — | ❌ |
| `prcal` | 函数 | — | ❌ |
| `prmonth` | 函数 | — | ❌ |
| `prweek` | 函数 | — | ❌ |
| `setfirstweekday` | 函数 | — | ❌ |
| `timegm` | 函数 | — | ❌ |
| `week` | 函数 | — | ❌ |
| `weekheader` | 函数 | — | ❌ |

### `网络请求`（CPython：`urllib.request`）—— 缺 47 项

我们多出来的：`取Cookie`、`清空Cookie`、`编码网址`、`编码表单`、`获取`、`解析网址`、`解码网址`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `urlopen` | 函数 | `打开` | ✅ |
| `AbstractBasicAuthHandler` | 类 | — | ❌ |
| `AbstractDigestAuthHandler` | 类 | — | ❌ |
| `AbstractHTTPHandler` | 类 | — | ❌ |
| `BaseHandler` | 类 | — | ❌ |
| `CacheFTPHandler` | 类 | — | ❌ |
| `DataHandler` | 类 | — | ❌ |
| `FTPHandler` | 类 | — | ❌ |
| `FancyURLopener` | 类 | — | ❌ |
| `FileHandler` | 类 | — | ❌ |
| `HTTPBasicAuthHandler` | 类 | — | ❌ |
| `HTTPCookieProcessor` | 类 | — | ❌ |
| `HTTPDefaultErrorHandler` | 类 | — | ❌ |
| `HTTPDigestAuthHandler` | 类 | — | ❌ |
| `HTTPErrorProcessor` | 类 | — | ❌ |
| `HTTPHandler` | 类 | — | ❌ |
| `HTTPPasswordMgr` | 类 | — | ❌ |
| `HTTPPasswordMgrWithDefaultRealm` | 类 | — | ❌ |
| `HTTPPasswordMgrWithPriorAuth` | 类 | — | ❌ |
| `HTTPRedirectHandler` | 类 | — | ❌ |
| `HTTPSHandler` | 类 | — | ❌ |
| `MAXFTPCACHE` | 常量 | — | ❌ |
| `OpenerDirector` | 类 | — | ❌ |
| `ProxyBasicAuthHandler` | 类 | — | ❌ |
| `ProxyDigestAuthHandler` | 类 | — | ❌ |
| `ProxyHandler` | 类 | — | ❌ |
| `Request` | 类 | — | ❌ |
| `URLopener` | 类 | — | ❌ |
| `UnknownHandler` | 类 | — | ❌ |
| `build_opener` | 函数 | — | ❌ |
| `ftpcache` | 常量 | — | ❌ |
| `ftperrors` | 函数 | — | ❌ |
| `ftpwrapper` | 类 | — | ❌ |
| `getproxies` | 函数 | — | ❌ |
| `getproxies_environment` | 函数 | — | ❌ |
| `getproxies_registry` | 函数 | — | ❌ |
| `install_opener` | 函数 | — | ❌ |
| `localhost` | 函数 | — | ❌ |
| `noheaders` | 函数 | — | ❌ |
| `parse_http_list` | 函数 | — | ❌ |
| `parse_keqv_list` | 函数 | — | ❌ |
| `proxy_bypass` | 函数 | — | ❌ |
| `proxy_bypass_environment` | 函数 | — | ❌ |
| `proxy_bypass_registry` | 函数 | — | ❌ |
| `request_host` | 函数 | — | ❌ |
| `thishost` | 函数 | — | ❌ |
| `urlcleanup` | 函数 | — | ❌ |
| `urlretrieve` | 函数 | — | ❌ |

### `压缩包`（CPython：`zipfile`）—— 缺 40 项

我们多出来的：`写入文件`、`打包`、`条目`、`读条目`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `BZIP2_VERSION` | 常量 | — | ❌ |
| `BadZipFile` | 类 | — | ❌ |
| `BadZipfile` | 类 | — | ❌ |
| `DEFAULT_VERSION` | 常量 | — | ❌ |
| `LZMACompressor` | 类 | — | ❌ |
| `LZMADecompressor` | 类 | — | ❌ |
| `LZMA_VERSION` | 常量 | — | ❌ |
| `LargeZipFile` | 类 | — | ❌ |
| `MAX_EXTRACT_VERSION` | 常量 | — | ❌ |
| `PyZipFile` | 类 | — | ❌ |
| `ZIP64_LIMIT` | 常量 | — | ❌ |
| `ZIP64_VERSION` | 常量 | — | ❌ |
| `ZIP_BZIP2` | 常量 | — | ❌ |
| `ZIP_DEFLATED` | 常量 | — | ❌ |
| `ZIP_FILECOUNT_LIMIT` | 常量 | — | ❌ |
| `ZIP_LZMA` | 常量 | — | ❌ |
| `ZIP_MAX_COMMENT` | 常量 | — | ❌ |
| `ZIP_STORED` | 常量 | — | ❌ |
| `ZipExtFile` | 类 | — | ❌ |
| `ZipFile` | 类 | — | ❌ |
| `ZipInfo` | 类 | — | ❌ |
| `compressor_names` | 常量 | — | ❌ |
| `error` | 类 | — | ❌ |
| `is_zipfile` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `sizeCentralDir` | 常量 | — | ❌ |
| `sizeEndCentDir` | 常量 | — | ❌ |
| `sizeEndCentDir64` | 常量 | — | ❌ |
| `sizeEndCentDir64Locator` | 常量 | — | ❌ |
| `sizeFileHeader` | 常量 | — | ❌ |
| `stringCentralDir` | 常量 | — | ❌ |
| `stringEndArchive` | 常量 | — | ❌ |
| `stringEndArchive64` | 常量 | — | ❌ |
| `stringEndArchive64Locator` | 常量 | — | ❌ |
| `stringFileHeader` | 常量 | — | ❌ |
| `structCentralDir` | 常量 | — | ❌ |
| `structEndArchive` | 常量 | — | ❌ |
| `structEndArchive64` | 常量 | — | ❌ |
| `structEndArchive64Locator` | 常量 | — | ❌ |
| `structFileHeader` | 常量 | — | ❌ |

### `子进程`（CPython：`subprocess`）—— 缺 35 项

我们多出来的：`是否运行`、`杀死`、`等待`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Popen` | 类 | `启动` | ✅ |
| `call` | 函数 | `调用` | ✅ |
| `run` | 函数 | `运行` | ✅ |
| `ABOVE_NORMAL_PRIORITY_CLASS` | 常量 | — | ❌ |
| `BELOW_NORMAL_PRIORITY_CLASS` | 常量 | — | ❌ |
| `CREATE_BREAKAWAY_FROM_JOB` | 常量 | — | ❌ |
| `CREATE_DEFAULT_ERROR_MODE` | 常量 | — | ❌ |
| `CREATE_NEW_CONSOLE` | 常量 | — | ❌ |
| `CREATE_NEW_PROCESS_GROUP` | 常量 | — | ❌ |
| `CREATE_NO_WINDOW` | 常量 | — | ❌ |
| `CalledProcessError` | 类 | — | ❌ |
| `CompletedProcess` | 类 | — | ❌ |
| `DETACHED_PROCESS` | 常量 | — | ❌ |
| `DEVNULL` | 常量 | — | ❌ |
| `HIGH_PRIORITY_CLASS` | 常量 | — | ❌ |
| `Handle` | 类 | — | ❌ |
| `IDLE_PRIORITY_CLASS` | 常量 | — | ❌ |
| `NORMAL_PRIORITY_CLASS` | 常量 | — | ❌ |
| `PIPE` | 常量 | — | ❌ |
| `REALTIME_PRIORITY_CLASS` | 常量 | — | ❌ |
| `STARTF_FORCEOFFFEEDBACK` | 常量 | — | ❌ |
| `STARTF_FORCEONFEEDBACK` | 常量 | — | ❌ |
| `STARTF_USESHOWWINDOW` | 常量 | — | ❌ |
| `STARTF_USESTDHANDLES` | 常量 | — | ❌ |
| `STARTUPINFO` | 类 | — | ❌ |
| `STDOUT` | 常量 | — | ❌ |
| `STD_ERROR_HANDLE` | 常量 | — | ❌ |
| `STD_INPUT_HANDLE` | 常量 | — | ❌ |
| `STD_OUTPUT_HANDLE` | 常量 | — | ❌ |
| `SW_HIDE` | 常量 | — | ❌ |
| `SubprocessError` | 类 | — | ❌ |
| `TimeoutExpired` | 类 | — | ❌ |
| `check_call` | 函数 | — | ❌ |
| `check_output` | 函数 | — | ❌ |
| `fcntl` | 常量 | — | ❌ |
| `getoutput` | 函数 | — | ❌ |
| `getstatusoutput` | 函数 | — | ❌ |
| `list2cmdline` | 函数 | — | ❌ |

### `日期时间`（CPython：`datetime`）—— 缺 28 项

我们多出来的：`今天`、`从时间戳`、`构造`、`现在`、`解析`、`解析模板`、`跨度间`

**类 `datetime.datetime`**（对应我们的 `日期`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `day` | `字段 日` | ✅ |
| `hour` | `字段 时` | ✅ |
| `microsecond` | `字段 微秒` | ✅ |
| `minute` | `字段 分` | ✅ |
| `month` | `字段 月` | ✅ |
| `replace` | `替换` | ✅ |
| `second` | `字段 秒` | ✅ |
| `strftime` | `格式化` | ✅ |
| `timestamp` | `时间戳` | ✅ |
| `today` | `今天` | ✅ |
| `weekday` | `字段 星期几` | ✅ |
| `year` | `字段 年` | ✅ |
| `astimezone` | — | ❌ |
| `combine` | — | ❌ |
| `ctime` | — | ❌ |
| `date` | — | ❌ |
| `dst` | — | ❌ |
| `fold` | — | ❌ |
| `fromisocalendar` | — | ❌ |
| `fromisoformat` | — | ❌ |
| `fromordinal` | — | ❌ |
| `fromtimestamp` | — | ❌ |
| `isocalendar` | — | ❌ |
| `isoformat` | — | ❌ |
| `isoweekday` | — | ❌ |
| `max` | — | ❌ |
| `min` | — | ❌ |
| `now` | — | ❌ |
| `resolution` | — | ❌ |
| `strptime` | — | ❌ |
| `time` | — | ❌ |
| `timetuple` | — | ❌ |
| `timetz` | — | ❌ |
| `toordinal` | — | ❌ |
| `tzinfo` | — | ❌ |
| `tzname` | — | ❌ |
| `utcfromtimestamp` | — | ❌ |
| `utcnow` | — | ❌ |
| `utcoffset` | — | ❌ |
| `utctimetuple` | — | ❌ |

### `压缩`（CPython：`zlib`）—— 缺 27 项

我们多出来的：`压缩zlib`、`压缩文件`、`解压zlib`、`解压文件`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `compress` | 函数 | `压缩` | ✅ |
| `decompress` | 函数 | `解压` | ✅ |
| `DEFLATED` | 常量 | — | ❌ |
| `DEF_BUF_SIZE` | 常量 | — | ❌ |
| `DEF_MEM_LEVEL` | 常量 | — | ❌ |
| `MAX_WBITS` | 常量 | — | ❌ |
| `ZLIB_RUNTIME_VERSION` | 常量 | — | ❌ |
| `ZLIB_VERSION` | 常量 | — | ❌ |
| `Z_BEST_COMPRESSION` | 常量 | — | ❌ |
| `Z_BEST_SPEED` | 常量 | — | ❌ |
| `Z_BLOCK` | 常量 | — | ❌ |
| `Z_DEFAULT_COMPRESSION` | 常量 | — | ❌ |
| `Z_DEFAULT_STRATEGY` | 常量 | — | ❌ |
| `Z_FILTERED` | 常量 | — | ❌ |
| `Z_FINISH` | 常量 | — | ❌ |
| `Z_FIXED` | 常量 | — | ❌ |
| `Z_FULL_FLUSH` | 常量 | — | ❌ |
| `Z_HUFFMAN_ONLY` | 常量 | — | ❌ |
| `Z_NO_COMPRESSION` | 常量 | — | ❌ |
| `Z_NO_FLUSH` | 常量 | — | ❌ |
| `Z_PARTIAL_FLUSH` | 常量 | — | ❌ |
| `Z_RLE` | 常量 | — | ❌ |
| `Z_SYNC_FLUSH` | 常量 | — | ❌ |
| `Z_TREES` | 常量 | — | ❌ |
| `adler32` | 函数 | — | ❌ |
| `compressobj` | 函数 | — | ❌ |
| `crc32` | 函数 | — | ❌ |
| `decompressobj` | 函数 | — | ❌ |
| `error` | 类 | — | ❌ |

### `标记语言`（CPython：`xml.etree.ElementTree`）—— 缺 25 项

我们多出来的：`元素文本`、`取属性`、`查找`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `parse` | 函数 | `解析` | ✅ |
| `C14NWriterTarget` | 类 | — | ❌ |
| `Comment` | 函数 | — | ❌ |
| `Element` | 类 | — | ❌ |
| `ElementTree` | 类 | — | ❌ |
| `HTML_EMPTY` | 常量 | — | ❌ |
| `PI` | 函数 | — | ❌ |
| `ParseError` | 类 | — | ❌ |
| `ProcessingInstruction` | 函数 | — | ❌ |
| `QName` | 类 | — | ❌ |
| `TreeBuilder` | 类 | — | ❌ |
| `VERSION` | 常量 | — | ❌ |
| `XML` | 函数 | — | ❌ |
| `XMLID` | 函数 | — | ❌ |
| `XMLParser` | 类 | — | ❌ |
| `XMLPullParser` | 类 | — | ❌ |
| `canonicalize` | 函数 | — | ❌ |
| `dump` | 函数 | — | ❌ |
| `fromstring` | 函数 | — | ❌ |
| `fromstringlist` | 函数 | — | ❌ |
| `indent` | 函数 | — | ❌ |
| `iselement` | 函数 | — | ❌ |
| `iterparse` | 函数 | — | ❌ |
| `register_namespace` | 函数 | — | ❌ |
| `tostring` | 函数 | — | ❌ |
| `tostringlist` | 函数 | — | ❌ |

### `运算符`（CPython：`operator`）—— 缺 25 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `abs` | 函数 | `绝对值` | ✅ |
| `add` | 函数 | `加` | ✅ |
| `and_` | 函数 | `按位与` | ✅ |
| `concat` | 函数 | `连接` | ✅ |
| `contains` | 函数 | `包含` | ✅ |
| `countOf` | 函数 | `计数` | ✅ |
| `eq` | 函数 | `相等` | ✅ |
| `floordiv` | 函数 | `整除` | ✅ |
| `ge` | 函数 | `大于等于` | ✅ |
| `getitem` | 函数 | `取下标` | ✅ |
| `gt` | 函数 | `大于` | ✅ |
| `indexOf` | 函数 | `查找` | ✅ |
| `invert` | 函数 | `按位取反` | ✅ |
| `is_` | 函数 | `是` | ✅ |
| `is_not` | 函数 | `不是` | ✅ |
| `le` | 函数 | `小于等于` | ✅ |
| `lshift` | 函数 | `左移` | ✅ |
| `lt` | 函数 | `小于` | ✅ |
| `matmul` | 函数 | `矩阵乘` | ✅ |
| `mod` | 函数 | `取模` | ✅ |
| `mul` | 函数 | `乘` | ✅ |
| `ne` | 函数 | `不等` | ✅ |
| `neg` | 函数 | `取负` | ✅ |
| `or_` | 函数 | `按位或` | ✅ |
| `pos` | 函数 | `取正` | ✅ |
| `pow` | 函数 | `幂` | ✅ |
| `rshift` | 函数 | `右移` | ✅ |
| `sub` | 函数 | `减` | ✅ |
| `truediv` | 函数 | `除` | ✅ |
| `xor` | 函数 | `按位异或` | ✅ |
| `attrgetter` | 类 | — | ❌ |
| `call` | 函数 | — | ❌ |
| `delitem` | 函数 | — | ❌ |
| `iadd` | 函数 | — | ❌ |
| `iand` | 函数 | — | ❌ |
| `iconcat` | 函数 | — | ❌ |
| `ifloordiv` | 函数 | — | ❌ |
| `ilshift` | 函数 | — | ❌ |
| `imatmul` | 函数 | — | ❌ |
| `imod` | 函数 | — | ❌ |
| `imul` | 函数 | — | ❌ |
| `index` | 函数 | — | ❌ |
| `inv` | 函数 | — | ❌ |
| `ior` | 函数 | — | ❌ |
| `ipow` | 函数 | — | ❌ |
| `irshift` | 函数 | — | ❌ |
| `isub` | 函数 | — | ❌ |
| `itemgetter` | 类 | — | ❌ |
| `itruediv` | 函数 | — | ❌ |
| `ixor` | 函数 | — | ❌ |
| `length_hint` | 函数 | — | ❌ |
| `methodcaller` | 类 | — | ❌ |
| `not_` | 函数 | — | ❌ |
| `setitem` | 函数 | — | ❌ |
| `truth` | 函数 | — | ❌ |

### `标记`（CPython：`xml.etree.ElementTree`）—— 缺 24 项

我们多出来的：`反转义`、`取属性`、`找文本`、`查找`、`查找全部`、`添加子元素`、`转义`、`遍历文本`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `fromstring` | 函数 | `解析树` | ✅ |
| `tostring` | 函数 | `转文本` | ✅ |
| `C14NWriterTarget` | 类 | — | ❌ |
| `Comment` | 函数 | — | ❌ |
| `Element` | 类 | — | ❌ |
| `ElementTree` | 类 | — | ❌ |
| `HTML_EMPTY` | 常量 | — | ❌ |
| `PI` | 函数 | — | ❌ |
| `ParseError` | 类 | — | ❌ |
| `ProcessingInstruction` | 函数 | — | ❌ |
| `QName` | 类 | — | ❌ |
| `TreeBuilder` | 类 | — | ❌ |
| `VERSION` | 常量 | — | ❌ |
| `XML` | 函数 | — | ❌ |
| `XMLID` | 函数 | — | ❌ |
| `XMLParser` | 类 | — | ❌ |
| `XMLPullParser` | 类 | — | ❌ |
| `canonicalize` | 函数 | — | ❌ |
| `dump` | 函数 | — | ❌ |
| `fromstringlist` | 函数 | — | ❌ |
| `indent` | 函数 | — | ❌ |
| `iselement` | 函数 | — | ❌ |
| `iterparse` | 函数 | — | ❌ |
| `parse` | 函数 | — | ❌ |
| `register_namespace` | 函数 | — | ❌ |
| `tostringlist` | 函数 | — | ❌ |

### `正则`（CPython：`re`）—— 缺 24 项

我们多出来的：`全部匹配组`、`分组字典`、`搜索对象`、`搜索组`、`是否匹配`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `escape` | 函数 | `转义` | ✅ |
| `findall` | 函数 | `全部匹配` | ✅ |
| `finditer` | 函数 | `查找全部` | ✅ |
| `fullmatch` | 函数 | `全匹配` | ✅ |
| `match` | 函数 | `匹配` | ✅ |
| `search` | 函数 | `搜索` | ✅ |
| `split` | 函数 | `分割` | ✅ |
| `sub` | 函数 | `替换` | ✅ |
| `subn` | 函数 | `替换计数` | ✅ |
| `A` | 常量 | — | ❌ |
| `ASCII` | 常量 | — | ❌ |
| `DEBUG` | 常量 | — | ❌ |
| `DOTALL` | 常量 | — | ❌ |
| `I` | 常量 | — | ❌ |
| `IGNORECASE` | 常量 | — | ❌ |
| `L` | 常量 | — | ❌ |
| `LOCALE` | 常量 | — | ❌ |
| `M` | 常量 | — | ❌ |
| `MULTILINE` | 常量 | — | ❌ |
| `Match` | 类 | — | ❌ |
| `NOFLAG` | 常量 | — | ❌ |
| `Pattern` | 类 | — | ❌ |
| `PatternError` | 类 | — | ❌ |
| `RegexFlag` | 类 | — | ❌ |
| `S` | 常量 | — | ❌ |
| `Scanner` | 类 | — | ❌ |
| `U` | 常量 | — | ❌ |
| `UNICODE` | 常量 | — | ❌ |
| `VERBOSE` | 常量 | — | ❌ |
| `X` | 常量 | — | ❌ |
| `compile` | 函数 | — | ❌ |
| `error` | 类 | — | ❌ |
| `purge` | 函数 | — | ❌ |

### `文件工具`（CPython：`shutil`）—— 缺 23 项

我们多出来的：`同一文件`、`存在`、`是文件`、`是目录`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `copy` | 函数 | `复制` | ✅ |
| `copy2` | 函数 | `复制到` | ✅ |
| `copytree` | 函数 | `复制目录` | ✅ |
| `disk_usage` | 函数 | `磁盘占用` | ✅ |
| `move` | 函数 | `移动` | ✅ |
| `rmtree` | 函数 | `删除目录` | ✅ |
| `which` | 函数 | `哪个` | ✅ |
| `COPY_BUFSIZE` | 常量 | — | ❌ |
| `Error` | 类 | — | ❌ |
| `ExecError` | 类 | — | ❌ |
| `ReadError` | 类 | — | ❌ |
| `RegistryError` | 类 | — | ❌ |
| `SameFileError` | 类 | — | ❌ |
| `SpecialFileError` | 类 | — | ❌ |
| `chown` | 函数 | — | ❌ |
| `copyfile` | 函数 | — | ❌ |
| `copyfileobj` | 函数 | — | ❌ |
| `copymode` | 函数 | — | ❌ |
| `copystat` | 函数 | — | ❌ |
| `get_archive_formats` | 函数 | — | ❌ |
| `get_terminal_size` | 函数 | — | ❌ |
| `get_unpack_formats` | 函数 | — | ❌ |
| `ignore_patterns` | 函数 | — | ❌ |
| `make_archive` | 函数 | — | ❌ |
| `posix` | 常量 | — | ❌ |
| `register_archive_format` | 函数 | — | ❌ |
| `register_unpack_format` | 函数 | — | ❌ |
| `unpack_archive` | 函数 | — | ❌ |
| `unregister_archive_format` | 函数 | — | ❌ |
| `unregister_unpack_format` | 函数 | — | ❌ |

### `表格`（CPython：`csv`）—— 缺 21 项

我们多出来的：`写文件`、`生成`、`解析`、`读文件`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Dialect` | 类 | — | ❌ |
| `DictReader` | 类 | — | ❌ |
| `DictWriter` | 类 | — | ❌ |
| `Error` | 类 | — | ❌ |
| `QUOTE_ALL` | 常量 | — | ❌ |
| `QUOTE_MINIMAL` | 常量 | — | ❌ |
| `QUOTE_NONE` | 常量 | — | ❌ |
| `QUOTE_NONNUMERIC` | 常量 | — | ❌ |
| `QUOTE_NOTNULL` | 常量 | — | ❌ |
| `QUOTE_STRINGS` | 常量 | — | ❌ |
| `Sniffer` | 类 | — | ❌ |
| `excel` | 类 | — | ❌ |
| `excel_tab` | 类 | — | ❌ |
| `field_size_limit` | 函数 | — | ❌ |
| `get_dialect` | 函数 | — | ❌ |
| `list_dialects` | 函数 | — | ❌ |
| `reader` | 函数 | — | ❌ |
| `register_dialect` | 函数 | — | ❌ |
| `unix_dialect` | 类 | — | ❌ |
| `unregister_dialect` | 函数 | — | ❌ |
| `writer` | 函数 | — | ❌ |

### `路径`（CPython：`os.path`）—— 缺 21 项

我们多出来的：`主名`、`扩展名`、`规范化`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `abspath` | 函数 | `绝对路径` | ✅ |
| `basename` | 函数 | `基名` | ✅ |
| `dirname` | 函数 | `目录名` | ✅ |
| `isabs` | 函数 | `是绝对` | ✅ |
| `join` | 函数 | `拼接` | ✅ |
| `sep` | 常量 | `分隔符` | ✅ |
| `ALLOW_MISSING` | 常量 | — | ❌ |
| `altsep` | 常量 | — | ❌ |
| `commonpath` | 函数 | — | ❌ |
| `curdir` | 常量 | — | ❌ |
| `defpath` | 常量 | — | ❌ |
| `devnull` | 常量 | — | ❌ |
| `expanduser` | 函数 | — | ❌ |
| `expandvars` | 函数 | — | ❌ |
| `extsep` | 常量 | — | ❌ |
| `isdevdrive` | 函数 | — | ❌ |
| `ismount` | 函数 | — | ❌ |
| `isreserved` | 函数 | — | ❌ |
| `normcase` | 函数 | — | ❌ |
| `pardir` | 常量 | — | ❌ |
| `pathsep` | 常量 | — | ❌ |
| `realpath` | 函数 | — | ❌ |
| `relpath` | 函数 | — | ❌ |
| `split` | 函数 | — | ❌ |
| `splitdrive` | 函数 | — | ❌ |
| `splitext` | 函数 | — | ❌ |
| `supports_unicode_filenames` | 常量 | — | ❌ |

### `配置`（CPython：`configparser`）—— 缺 21 项

我们多出来的：`写`、`取`、`有`、`有段`、`段`、`设`、`读`、`读文本`、`项`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ConfigParser` | 类 | `配置` | ✅ |
| `BasicInterpolation` | 类 | — | ❌ |
| `ConverterMapping` | 类 | — | ❌ |
| `DEFAULTSECT` | 常量 | — | ❌ |
| `DuplicateOptionError` | 类 | — | ❌ |
| `DuplicateSectionError` | 类 | — | ❌ |
| `Error` | 类 | — | ❌ |
| `ExtendedInterpolation` | 类 | — | ❌ |
| `Interpolation` | 类 | — | ❌ |
| `InterpolationDepthError` | 类 | — | ❌ |
| `InterpolationError` | 类 | — | ❌ |
| `InterpolationMissingOptionError` | 类 | — | ❌ |
| `InterpolationSyntaxError` | 类 | — | ❌ |
| `MAX_INTERPOLATION_DEPTH` | 常量 | — | ❌ |
| `MissingSectionHeaderError` | 类 | — | ❌ |
| `MultilineContinuationError` | 类 | — | ❌ |
| `NoOptionError` | 类 | — | ❌ |
| `NoSectionError` | 类 | — | ❌ |
| `ParsingError` | 类 | — | ❌ |
| `RawConfigParser` | 类 | — | ❌ |
| `SectionProxy` | 类 | — | ❌ |
| `UNNAMED_SECTION` | 常量 | — | ❌ |

### `文件`（CPython：`io`）—— 缺 20 项

我们多出来的：`写入字节`、`写文件`、`列表目录`、`删除`、`删除目录`、`复制`、`存在`、`建目录`、`当前目录`、`按行读`、`文件大小`、`是文件`、`是目录`、`读取字节`、`读文件`、`追加文件`、`遍历`、`重命名`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `open` | 函数 | `打开` | ✅ |
| `BufferedIOBase` | 类 | — | ❌ |
| `BufferedRWPair` | 类 | — | ❌ |
| `BufferedRandom` | 类 | — | ❌ |
| `BufferedReader` | 类 | — | ❌ |
| `BufferedWriter` | 类 | — | ❌ |
| `BytesIO` | 类 | — | ❌ |
| `DEFAULT_BUFFER_SIZE` | 常量 | — | ❌ |
| `FileIO` | 类 | — | ❌ |
| `IOBase` | 类 | — | ❌ |
| `IncrementalNewlineDecoder` | 类 | — | ❌ |
| `RawIOBase` | 类 | — | ❌ |
| `SEEK_CUR` | 常量 | — | ❌ |
| `SEEK_END` | 常量 | — | ❌ |
| `SEEK_SET` | 常量 | — | ❌ |
| `StringIO` | 类 | — | ❌ |
| `TextIOBase` | 类 | — | ❌ |
| `TextIOWrapper` | 类 | — | ❌ |
| `UnsupportedOperation` | 类 | — | ❌ |
| `open_code` | 函数 | — | ❌ |
| `text_encoding` | 函数 | — | ❌ |

### `线程`（CPython：`threading`）—— 缺 20 项

我们多出来的：`共享写入`、`共享读取`、`加锁`、`已结束`、`并行执行`、`待运行`、`新建锁`、`是否结束`、`睡眠`、`等待全部`、`等待真线程`、`等待线程`、`解锁`、`起真线程`、`锁是否锁定`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Thread` | 类 | `起线程` | ✅ |
| `active_count` | 函数 | `线程数` | ✅ |
| `Barrier` | 类 | — | ❌ |
| `BoundedSemaphore` | 类 | — | ❌ |
| `BrokenBarrierError` | 类 | — | ❌ |
| `Condition` | 类 | — | ❌ |
| `Event` | 类 | — | ❌ |
| `RLock` | 函数 | — | ❌ |
| `Semaphore` | 类 | — | ❌ |
| `TIMEOUT_MAX` | 常量 | — | ❌ |
| `Timer` | 类 | — | ❌ |
| `activeCount` | 函数 | — | ❌ |
| `currentThread` | 函数 | — | ❌ |
| `current_thread` | 函数 | — | ❌ |
| `enumerate` | 函数 | — | ❌ |
| `getprofile` | 函数 | — | ❌ |
| `gettrace` | 函数 | — | ❌ |
| `main_thread` | 函数 | — | ❌ |
| `setprofile` | 函数 | — | ❌ |
| `setprofile_all_threads` | 函数 | — | ❌ |
| `settrace` | 函数 | — | ❌ |
| `settrace_all_threads` | 函数 | — | ❌ |

### `平台`（CPython：`platform`）—— 缺 19 项

我们多出来的：`位数`、`是否Windows`、`环境变量`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `machine` | 函数 | `机器` | ✅ |
| `node` | 函数 | `节点` | ✅ |
| `platform` | 函数 | `平台` | ✅ |
| `processor` | 函数 | `处理器` | ✅ |
| `python_compiler` | 函数 | `编译器` | ✅ |
| `python_version` | 函数 | `解释器版本` | ✅ |
| `python_version_tuple` | 函数 | `解释器版本元组` | ✅ |
| `release` | 函数 | `版本` | ✅ |
| `system` | 函数 | `系统名` | ✅ |
| `version` | 函数 | `系统版本` | ✅ |
| `AndroidVer` | 类 | — | ❌ |
| `IOSVersionInfo` | 类 | — | ❌ |
| `android_ver` | 函数 | — | ❌ |
| `architecture` | 函数 | — | ❌ |
| `freedesktop_os_release` | 函数 | — | ❌ |
| `ios_ver` | 函数 | — | ❌ |
| `java_ver` | 函数 | — | ❌ |
| `libc_ver` | 函数 | — | ❌ |
| `mac_ver` | 函数 | — | ❌ |
| `python_branch` | 函数 | — | ❌ |
| `python_build` | 函数 | — | ❌ |
| `python_implementation` | 函数 | — | ❌ |
| `python_revision` | 函数 | — | ❌ |
| `system_alias` | 函数 | — | ❌ |
| `uname` | 函数 | — | ❌ |
| `uname_result` | 类 | — | ❌ |
| `win32_edition` | 函数 | — | ❌ |
| `win32_is_iot` | 函数 | — | ❌ |
| `win32_ver` | 函数 | — | ❌ |

### `输入输出`（CPython：`io`）—— 缺 19 项

我们多出来的：`位置`、`关闭`、`写`、`写多行`、`刷新`、`取`、`取全部`、`取全部行`、`取行`、`截断`、`是否关闭`、`是否可写`、`是否可查找`、`是否可读`、`查找`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `BytesIO` | 类 | `字节缓冲` | ✅ |
| `StringIO` | 类 | `字符串缓冲` | ✅ |
| `BufferedIOBase` | 类 | — | ❌ |
| `BufferedRWPair` | 类 | — | ❌ |
| `BufferedRandom` | 类 | — | ❌ |
| `BufferedReader` | 类 | — | ❌ |
| `BufferedWriter` | 类 | — | ❌ |
| `DEFAULT_BUFFER_SIZE` | 常量 | — | ❌ |
| `FileIO` | 类 | — | ❌ |
| `IOBase` | 类 | — | ❌ |
| `IncrementalNewlineDecoder` | 类 | — | ❌ |
| `RawIOBase` | 类 | — | ❌ |
| `SEEK_CUR` | 常量 | — | ❌ |
| `SEEK_END` | 常量 | — | ❌ |
| `SEEK_SET` | 常量 | — | ❌ |
| `TextIOBase` | 类 | — | ❌ |
| `TextIOWrapper` | 类 | — | ❌ |
| `UnsupportedOperation` | 类 | — | ❌ |
| `open` | 函数 | — | ❌ |
| `open_code` | 函数 | — | ❌ |
| `text_encoding` | 函数 | — | ❌ |

### `命令行参数`（CPython：`argparse`）—— 缺 17 项

我们多出来的：`添加参数`、`解析`、`解析全部`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ArgumentParser` | 类 | `解析器` | ✅ |
| `Action` | 类 | — | ❌ |
| `ArgumentDefaultsHelpFormatter` | 类 | — | ❌ |
| `ArgumentError` | 类 | — | ❌ |
| `ArgumentTypeError` | 类 | — | ❌ |
| `BooleanOptionalAction` | 类 | — | ❌ |
| `FileType` | 类 | — | ❌ |
| `HelpFormatter` | 类 | — | ❌ |
| `MetavarTypeHelpFormatter` | 类 | — | ❌ |
| `Namespace` | 类 | — | ❌ |
| `ONE_OR_MORE` | 常量 | — | ❌ |
| `OPTIONAL` | 常量 | — | ❌ |
| `PARSER` | 常量 | — | ❌ |
| `REMAINDER` | 常量 | — | ❌ |
| `RawDescriptionHelpFormatter` | 类 | — | ❌ |
| `RawTextHelpFormatter` | 类 | — | ❌ |
| `SUPPRESS` | 常量 | — | ❌ |
| `ZERO_OR_MORE` | 常量 | — | ❌ |

### `垃圾回收`（CPython：`gc`）—— 缺 17 项

我们多出来的：`默认阈值`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `collect` | 函数 | `收集` | ✅ |
| `disable` | 函数 | `禁用` | ✅ |
| `enable` | 函数 | `启用` | ✅ |
| `garbage` | 常量 | `垃圾` | ✅ |
| `get_count` | 函数 | `计数` | ✅ |
| `get_threshold` | 函数 | `阈值` | ✅ |
| `isenabled` | 函数 | `是否启用` | ✅ |
| `set_threshold` | 函数 | `设置阈值` | ✅ |
| `DEBUG_COLLECTABLE` | 常量 | — | ❌ |
| `DEBUG_LEAK` | 常量 | — | ❌ |
| `DEBUG_SAVEALL` | 常量 | — | ❌ |
| `DEBUG_STATS` | 常量 | — | ❌ |
| `DEBUG_UNCOLLECTABLE` | 常量 | — | ❌ |
| `callbacks` | 常量 | — | ❌ |
| `freeze` | 函数 | — | ❌ |
| `get_debug` | 函数 | — | ❌ |
| `get_freeze_count` | 函数 | — | ❌ |
| `get_objects` | 函数 | — | ❌ |
| `get_referents` | 函数 | — | ❌ |
| `get_referrers` | 函数 | — | ❌ |
| `get_stats` | 函数 | — | ❌ |
| `is_finalized` | 函数 | — | ❌ |
| `is_tracked` | 函数 | — | ❌ |
| `set_debug` | 函数 | — | ❌ |
| `unfreeze` | 函数 | — | ❌ |

### `调试`（CPython：`pdb`）—— 缺 17 项

我们多出来的：`加函数断点`、`加断点`、`启用`、`断点`、`清除断点`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Pdb` | 类 | — | ❌ |
| `Restart` | 类 | — | ❌ |
| `TESTCMD` | 常量 | — | ❌ |
| `find_first_executable_line` | 函数 | — | ❌ |
| `find_function` | 函数 | — | ❌ |
| `help` | 函数 | — | ❌ |
| `lasti2lineno` | 函数 | — | ❌ |
| `line_prefix` | 常量 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `pm` | 函数 | — | ❌ |
| `post_mortem` | 函数 | — | ❌ |
| `run` | 函数 | — | ❌ |
| `runcall` | 函数 | — | ❌ |
| `runctx` | 函数 | — | ❌ |
| `runeval` | 函数 | — | ❌ |
| `set_trace` | 函数 | — | ❌ |
| `test` | 函数 | — | ❌ |

### `回溯`（CPython：`traceback`）—— 缺 16 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `extract_tb` | 函数 | `提取回溯` | ✅ |
| `format_exc` | 函数 | `格式化异常` | ✅ |
| `format_exception` | 函数 | `格式化` | ✅ |
| `print_exc` | 函数 | `打印异常` | ✅ |
| `print_exception` | 函数 | `打印` | ✅ |
| `BUILTIN_EXCEPTION_LIMIT` | 常量 | — | ❌ |
| `FrameSummary` | 类 | — | ❌ |
| `StackSummary` | 类 | — | ❌ |
| `TracebackException` | 类 | — | ❌ |
| `clear_frames` | 函数 | — | ❌ |
| `extract_stack` | 函数 | — | ❌ |
| `format_exception_only` | 函数 | — | ❌ |
| `format_list` | 函数 | — | ❌ |
| `format_stack` | 函数 | — | ❌ |
| `format_tb` | 函数 | — | ❌ |
| `print_last` | 函数 | — | ❌ |
| `print_list` | 函数 | — | ❌ |
| `print_stack` | 函数 | — | ❌ |
| `print_tb` | 函数 | — | ❌ |
| `walk_stack` | 函数 | — | ❌ |
| `walk_tb` | 函数 | — | ❌ |

### `编码`（CPython：`base64`）—— 缺 16 项

我们多出来的：`ROT13`、`从十六进制`、`十六进制化`、`校验和`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `a85decode` | 函数 | `ASCII85解码` | ✅ |
| `a85encode` | 函数 | `ASCII85编码` | ✅ |
| `b32decode` | 函数 | `Base32解码` | ✅ |
| `b32encode` | 函数 | `Base32编码` | ✅ |
| `b64decode` | 函数 | `Base64解码` | ✅ |
| `b64encode` | 函数 | `Base64编码` | ✅ |
| `b85decode` | 函数 | `Base85解码` | ✅ |
| `b85encode` | 函数 | `Base85编码` | ✅ |
| `urlsafe_b64decode` | 函数 | `URL安全Base64解码` | ✅ |
| `urlsafe_b64encode` | 函数 | `URL安全Base64编码` | ✅ |
| `MAXBINSIZE` | 常量 | — | ❌ |
| `MAXLINESIZE` | 常量 | — | ❌ |
| `b16decode` | 函数 | — | ❌ |
| `b16encode` | 函数 | — | ❌ |
| `b32hexdecode` | 函数 | — | ❌ |
| `b32hexencode` | 函数 | — | ❌ |
| `bytes_types` | 常量 | — | ❌ |
| `decode` | 函数 | — | ❌ |
| `decodebytes` | 函数 | — | ❌ |
| `encode` | 函数 | — | ❌ |
| `encodebytes` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `standard_b64decode` | 函数 | — | ❌ |
| `standard_b64encode` | 函数 | — | ❌ |
| `z85decode` | 函数 | — | ❌ |
| `z85encode` | 函数 | — | ❌ |

### `哈希`（CPython：`hashlib`）—— 缺 15 项

我们多出来的：`摘要字节`、`比较摘要`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `algorithms_available` | 常量 | `可用算法` | ✅ |
| `file_digest` | 函数 | `文件摘要` | ✅ |
| `sha256` | 函数 | `摘要` | ✅ |
| `algorithms_guaranteed` | 常量 | — | ❌ |
| `md5` | 函数 | — | ❌ |
| `new` | 函数 | — | ❌ |
| `pbkdf2_hmac` | 函数 | — | ❌ |
| `scrypt` | 函数 | — | ❌ |
| `sha1` | 函数 | — | ❌ |
| `sha224` | 函数 | — | ❌ |
| `sha384` | 函数 | — | ❌ |
| `sha3_224` | 函数 | — | ❌ |
| `sha3_256` | 函数 | — | ❌ |
| `sha3_384` | 函数 | — | ❌ |
| `sha3_512` | 函数 | — | ❌ |
| `sha512` | 函数 | — | ❌ |
| `shake_128` | 函数 | — | ❌ |
| `shake_256` | 函数 | — | ❌ |

### `唯一标识`（CPython：`uuid`）—— 缺 15 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `uuid4` | 函数 | `四` | ✅ |
| `NAMESPACE_DNS` | 常量 | — | ❌ |
| `NAMESPACE_OID` | 常量 | — | ❌ |
| `NAMESPACE_URL` | 常量 | — | ❌ |
| `NAMESPACE_X500` | 常量 | — | ❌ |
| `RESERVED_FUTURE` | 常量 | — | ❌ |
| `RESERVED_MICROSOFT` | 常量 | — | ❌ |
| `RESERVED_NCS` | 常量 | — | ❌ |
| `RFC_4122` | 常量 | — | ❌ |
| `SafeUUID` | 类 | — | ❌ |
| `UUID` | 类 | — | ❌ |
| `getnode` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `uuid1` | 函数 | — | ❌ |
| `uuid3` | 函数 | — | ❌ |
| `uuid5` | 函数 | — | ❌ |

### `日期`（CPython：`datetime`）—— 缺 15 项

我们多出来的：`今天`、`分`、`加天`、`加秒`、`年`、`日`、`时`、`星期`、`星期名`、`是闰年`、`月`、`构造`、`格式化`、`现在`、`相差`、`秒`、`解析`

**类 `datetime.date`**（对应我们的 `日期`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `day` | `日` | ✅ |
| `month` | `月` | ✅ |
| `today` | `今天` | ✅ |
| `weekday` | `星期` | ✅ |
| `year` | `年` | ✅ |
| `ctime` | — | ❌ |
| `fromisocalendar` | — | ❌ |
| `fromisoformat` | — | ❌ |
| `fromordinal` | — | ❌ |
| `fromtimestamp` | — | ❌ |
| `isocalendar` | — | ❌ |
| `isoformat` | — | ❌ |
| `isoweekday` | — | ❌ |
| `max` | — | ❌ |
| `min` | — | ❌ |
| `replace` | — | ❌ |
| `resolution` | — | ❌ |
| `strftime` | — | ❌ |
| `timetuple` | — | ❌ |
| `toordinal` | — | ❌ |

### `标识`（CPython：`uuid`）—— 缺 13 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `uuid3` | 函数 | `版本三` | ✅ |
| `uuid4` | 函数 | `版本四` | ✅ |
| `uuid5` | 函数 | `版本五` | ✅ |
| `NAMESPACE_DNS` | 常量 | — | ❌ |
| `NAMESPACE_OID` | 常量 | — | ❌ |
| `NAMESPACE_URL` | 常量 | — | ❌ |
| `NAMESPACE_X500` | 常量 | — | ❌ |
| `RESERVED_FUTURE` | 常量 | — | ❌ |
| `RESERVED_MICROSOFT` | 常量 | — | ❌ |
| `RESERVED_NCS` | 常量 | — | ❌ |
| `RFC_4122` | 常量 | — | ❌ |
| `SafeUUID` | 类 | — | ❌ |
| `UUID` | 类 | — | ❌ |
| `getnode` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `uuid1` | 函数 | — | ❌ |

### `随机`（CPython：`random`）—— 缺 12 项

我们多出来的：`全排列`、`加权选择`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `betavariate` | 函数 | `贝塔分布` | ✅ |
| `choice` | 函数 | `选择` | ✅ |
| `choices` | 函数 | `选择多个` | ✅ |
| `expovariate` | 函数 | `指数分布` | ✅ |
| `gammavariate` | 函数 | `伽马分布` | ✅ |
| `gauss` | 函数 | `高斯` | ✅ |
| `getrandbits` | 函数 | `随机位` | ✅ |
| `lognormvariate` | 函数 | `对数正态` | ✅ |
| `normalvariate` | 函数 | `正态` | ✅ |
| `paretovariate` | 函数 | `帕累托分布` | ✅ |
| `randbytes` | 函数 | `随机字节` | ✅ |
| `randint` | 函数 | `随机整数` | ✅ |
| `random` | 函数 | `随机浮点` | ✅ |
| `randrange` | 函数 | `随机范围` | ✅ |
| `sample` | 函数 | `抽样` | ✅ |
| `seed` | 函数 | `种子` | ✅ |
| `shuffle` | 函数 | `打乱` | ✅ |
| `triangular` | 函数 | `三角分布` | ✅ |
| `uniform` | 函数 | `均匀` | ✅ |
| `vonmisesvariate` | 函数 | `冯米塞斯` | ✅ |
| `weibullvariate` | 函数 | `威布尔分布` | ✅ |
| `BPF` | 常量 | — | ❌ |
| `LOG4` | 常量 | — | ❌ |
| `NV_MAGICCONST` | 常量 | — | ❌ |
| `RECIP_BPF` | 常量 | — | ❌ |
| `Random` | 类 | — | ❌ |
| `SG_MAGICCONST` | 常量 | — | ❌ |
| `SystemRandom` | 类 | — | ❌ |
| `TWOPI` | 常量 | — | ❌ |
| `binomialvariate` | 函数 | — | ❌ |
| `getstate` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `setstate` | 函数 | — | ❌ |

### `临时文件`（CPython：`tempfile`）—— 缺 11 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `NamedTemporaryFile` | 函数 | `建临时文件` | ✅ |
| `gettempdir` | 函数 | `临时目录` | ✅ |
| `mkdtemp` | 函数 | `建临时目录` | ✅ |
| `SpooledTemporaryFile` | 类 | — | ❌ |
| `TMP_MAX` | 常量 | — | ❌ |
| `TemporaryDirectory` | 类 | — | ❌ |
| `TemporaryFile` | 函数 | — | ❌ |
| `gettempdirb` | 函数 | — | ❌ |
| `gettempprefix` | 函数 | — | ❌ |
| `gettempprefixb` | 函数 | — | ❌ |
| `mkstemp` | 函数 | — | ❌ |
| `mktemp` | 函数 | — | ❌ |
| `tempdir` | 常量 | — | ❌ |
| `template` | 常量 | — | ❌ |

### `文本模板`（CPython：`string`）—— 缺 11 项

我们多出来的：`安全替换`、`替换`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Template` | 类 | `模板` | ✅ |
| `Formatter` | 类 | — | ❌ |
| `ascii_letters` | 常量 | — | ❌ |
| `ascii_lowercase` | 常量 | — | ❌ |
| `ascii_uppercase` | 常量 | — | ❌ |
| `capwords` | 函数 | — | ❌ |
| `digits` | 常量 | — | ❌ |
| `hexdigits` | 常量 | — | ❌ |
| `octdigits` | 常量 | — | ❌ |
| `printable` | 常量 | — | ❌ |
| `punctuation` | 常量 | — | ❌ |
| `whitespace` | 常量 | — | ❌ |

### `网络服务`（CPython：`http.server`）—— 缺 11 项

我们多出来的：`停止服务器`、`静态服务器`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `BaseHTTPRequestHandler` | 类 | — | ❌ |
| `CGIHTTPRequestHandler` | 类 | — | ❌ |
| `DEFAULT_ERROR_CONTENT_TYPE` | 常量 | — | ❌ |
| `DEFAULT_ERROR_MESSAGE` | 常量 | — | ❌ |
| `HTTPServer` | 类 | — | ❌ |
| `SimpleHTTPRequestHandler` | 类 | — | ❌ |
| `ThreadingHTTPServer` | 类 | — | ❌ |
| `executable` | 函数 | — | ❌ |
| `nobody` | 常量 | — | ❌ |
| `nobody_uid` | 函数 | — | ❌ |
| `test` | 函数 | — | ❌ |

### `翻译`（CPython：`gettext`）—— 缺 11 项

我们多出来的：`当前`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `bindtextdomain` | 函数 | `绑定文本域` | ✅ |
| `gettext` | 函数 | `取文本` | ✅ |
| `install` | 函数 | `安装` | ✅ |
| `ngettext` | 函数 | `非翻译` | ✅ |
| `textdomain` | 函数 | `文本域` | ✅ |
| `translation` | 函数 | `翻译` | ✅ |
| `Catalog` | 函数 | — | ❌ |
| `GNUTranslations` | 类 | — | ❌ |
| `NullTranslations` | 类 | — | ❌ |
| `c2py` | 函数 | — | ❌ |
| `dgettext` | 函数 | — | ❌ |
| `dngettext` | 函数 | — | ❌ |
| `dnpgettext` | 函数 | — | ❌ |
| `dpgettext` | 函数 | — | ❌ |
| `find` | 函数 | — | ❌ |
| `npgettext` | 函数 | — | ❌ |
| `pgettext` | 函数 | — | ❌ |

### `数据类`（CPython：`dataclasses`）—— 缺 10 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `dataclass` | 函数 | `数据类` | ✅ |
| `fields` | 函数 | `字段` | ✅ |
| `replace` | 函数 | `替换` | ✅ |
| `Field` | 类 | — | ❌ |
| `FrozenInstanceError` | 类 | — | ❌ |
| `InitVar` | 类 | — | ❌ |
| `KW_ONLY` | 常量 | — | ❌ |
| `MISSING` | 常量 | — | ❌ |
| `asdict` | 函数 | — | ❌ |
| `astuple` | 函数 | — | ❌ |
| `field` | 函数 | — | ❌ |
| `is_dataclass` | 函数 | — | ❌ |
| `make_dataclass` | 函数 | — | ❌ |

### `时间`（CPython：`time`）—— 缺 10 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ctime` | 函数 | `时间文本` | ✅ |
| `gmtime` | 函数 | `世界时` | ✅ |
| `localtime` | 函数 | `本地时间` | ✅ |
| `mktime` | 函数 | `构成时间` | ✅ |
| `monotonic` | 函数 | `单调` | ✅ |
| `monotonic_ns` | 函数 | `单调纳秒` | ✅ |
| `perf_counter` | 函数 | `性能计数` | ✅ |
| `perf_counter_ns` | 函数 | `性能计数纳秒` | ✅ |
| `sleep` | 函数 | `睡眠` | ✅ |
| `strftime` | 函数 | `格式化时间` | ✅ |
| `strptime` | 函数 | `解析时间` | ✅ |
| `time` | 函数 | `时间戳` | ✅ |
| `time_ns` | 函数 | `纳秒时间戳` | ✅ |
| `timezone` | 常量 | `时区偏移` | ✅ |
| `altzone` | 常量 | — | ❌ |
| `asctime` | 函数 | — | ❌ |
| `daylight` | 常量 | — | ❌ |
| `get_clock_info` | 函数 | — | ❌ |
| `process_time` | 函数 | — | ❌ |
| `process_time_ns` | 函数 | — | ❌ |
| `struct_time` | 类 | — | ❌ |
| `thread_time` | 函数 | — | ❌ |
| `thread_time_ns` | 函数 | — | ❌ |
| `tzname` | 常量 | — | ❌ |

### `统计`（CPython：`statistics`）—— 缺 9 项

我们多出来的：`分位数`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `correlation` | 函数 | `相关系数` | ✅ |
| `covariance` | 函数 | `协方差` | ✅ |
| `geometric_mean` | 函数 | `几何平均` | ✅ |
| `harmonic_mean` | 函数 | `调和平均` | ✅ |
| `linear_regression` | 函数 | `线性回归` | ✅ |
| `mean` | 函数 | `平均值` | ✅ |
| `median` | 函数 | `中位数` | ✅ |
| `median_grouped` | 函数 | `中位数分组` | ✅ |
| `median_high` | 函数 | `中间偏上` | ✅ |
| `median_low` | 函数 | `中间偏下` | ✅ |
| `mode` | 函数 | `众数` | ✅ |
| `multimode` | 函数 | `多个众数` | ✅ |
| `pstdev` | 函数 | `总体标准差` | ✅ |
| `pvariance` | 函数 | `总体方差` | ✅ |
| `stdev` | 函数 | `标准差` | ✅ |
| `variance` | 函数 | `方差` | ✅ |
| `LinearRegression` | 类 | — | ❌ |
| `NormalDist` | 类 | — | ❌ |
| `StatisticsError` | 类 | — | ❌ |
| `fmean` | 函数 | — | ❌ |
| `kde` | 函数 | — | ❌ |
| `kde_random` | 函数 | — | ❌ |
| `pi` | 常量 | — | ❌ |
| `quantiles` | 函数 | — | ❌ |
| `tau` | 常量 | — | ❌ |

### `警告`（CPython：`warnings`）—— 缺 9 项

我们多出来的：`停止记录`、`开始记录`、`当前动作`、`清空过滤`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `filterwarnings` | 函数 | `过滤警告` | ✅ |
| `resetwarnings` | 函数 | `重置过滤` | ✅ |
| `simplefilter` | 函数 | `简单过滤` | ✅ |
| `warn` | 函数 | `发出` | ✅ |
| `WarningMessage` | 类 | — | ❌ |
| `catch_warnings` | 类 | — | ❌ |
| `defaultaction` | 常量 | — | ❌ |
| `deprecated` | 类 | — | ❌ |
| `filters` | 常量 | — | ❌ |
| `formatwarning` | 函数 | — | ❌ |
| `onceregistry` | 常量 | — | ❌ |
| `showwarning` | 函数 | — | ❌ |
| `warn_explicit` | 函数 | — | ❌ |

### `差异比较`（CPython：`difflib`）—— 缺 8 项

我们多出来的：`是否接近`、`相似度`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `context_diff` | 函数 | `上下文差异` | ✅ |
| `get_close_matches` | 函数 | `最佳匹配` | ✅ |
| `ndiff` | 函数 | `逐行差异` | ✅ |
| `unified_diff` | 函数 | `差异行` | ✅ |
| `Differ` | 类 | — | ❌ |
| `HtmlDiff` | 类 | — | ❌ |
| `IS_CHARACTER_JUNK` | 函数 | — | ❌ |
| `IS_LINE_JUNK` | 函数 | — | ❌ |
| `Match` | 类 | — | ❌ |
| `SequenceMatcher` | 类 | — | ❌ |
| `diff_bytes` | 函数 | — | ❌ |
| `restore` | 函数 | — | ❌ |

### `打包序列化`（CPython：`struct`）—— 缺 8 项

我们多出来的：`打包`、`解包`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Struct` | 类 | — | ❌ |
| `calcsize` | 函数 | — | ❌ |
| `error` | 类 | — | ❌ |
| `iter_unpack` | 函数 | — | ❌ |
| `pack` | 函数 | — | ❌ |
| `pack_into` | 函数 | — | ❌ |
| `unpack` | 函数 | — | ❌ |
| `unpack_from` | 函数 | — | ❌ |

### `异步工具`（CPython：`asyncio`）—— 缺 7 项

我们多出来的：`收集`、`是否协程`、`睡眠`、`运行`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ALL_COMPLETED` | 常量 | — | ❌ |
| `FIRST_COMPLETED` | 常量 | — | ❌ |
| `FIRST_EXCEPTION` | 常量 | — | ❌ |
| `Future` | 类 | — | ❌ |
| `Task` | 类 | — | ❌ |
| `get_event_loop` | 函数 | — | ❌ |
| `get_running_loop` | 函数 | — | ❌ |

### `选项解析`（CPython：`getopt`）—— 缺 7 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `getopt` | 函数 | `解析` | ✅ |
| `GetoptError` | 类 | — | ❌ |
| `do_longs` | 函数 | — | ❌ |
| `do_shorts` | 函数 | — | ❌ |
| `error` | 类 | — | ❌ |
| `gnu_getopt` | 函数 | — | ❌ |
| `long_has_args` | 函数 | — | ❌ |
| `short_has_arg` | 函数 | — | ❌ |

### `通配符`（CPython：`glob`）—— 缺 7 项

我们多出来的：`匹配`、`过滤`、`递归通配`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `escape` | 函数 | `转义` | ✅ |
| `glob` | 函数 | `通配` | ✅ |
| `glob0` | 函数 | — | ❌ |
| `glob1` | 函数 | — | ❌ |
| `has_magic` | 函数 | — | ❌ |
| `iglob` | 函数 | — | ❌ |
| `magic_check` | 常量 | — | ❌ |
| `magic_check_bytes` | 常量 | — | ❌ |
| `translate` | 函数 | — | ❌ |

### `数组`（CPython：`array`）—— 缺 6 项

**类 `array.array`**（对应我们的 `数组`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `append` | `添加` | ✅ |
| `byteswap` | `字节交换` | ✅ |
| `count` | `计数` | ✅ |
| `extend` | `扩展` | ✅ |
| `frombytes` | `从字节` | ✅ |
| `fromfile` | `读文件` | ✅ |
| `fromlist` | `从列表` | ✅ |
| `index` | `查找` | ✅ |
| `insert` | `插入` | ✅ |
| `pop` | `弹出` | ✅ |
| `remove` | `删除` | ✅ |
| `reverse` | `反转` | ✅ |
| `tobytes` | `转字节` | ✅ |
| `tofile` | `写文件` | ✅ |
| `tolist` | `转列表` | ✅ |
| `buffer_info` | — | ❌ |
| `clear` | — | ❌ |
| `fromunicode` | — | ❌ |
| `itemsize` | — | ❌ |
| `tounicode` | — | ❌ |
| `typecode` | — | ❌ |

### `上下文`（CPython：`contextlib`）—— 缺 5 项

**类 `contextlib.AsyncExitStack`**（对应我们的 `退出栈`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `callback` | `压入回调` | ✅ |
| `enter_context` | `压入上下文` | ✅ |
| `pop_all` | `弹出全部` | ✅ |
| `aclose` | — | ❌ |
| `enter_async_context` | — | ❌ |
| `push` | — | ❌ |
| `push_async_callback` | — | ❌ |
| `push_async_exit` | — | ❌ |

### `二进制打包`（CPython：`struct`）—— 缺 5 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `calcsize` | 函数 | `计算大小` | ✅ |
| `pack` | 函数 | `打包` | ✅ |
| `unpack` | 函数 | `解包` | ✅ |
| `Struct` | 类 | — | ❌ |
| `error` | 类 | — | ❌ |
| `iter_unpack` | 函数 | — | ❌ |
| `pack_into` | 函数 | — | ❌ |
| `unpack_from` | 函数 | — | ❌ |

### `函数工具`（CPython：`functools`）—— 缺 5 项

我们多出来的：`注册分派`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `cache` | 函数 | `缓存` | ✅ |
| `cached_property` | 类 | `缓存属性` | ✅ |
| `cmp_to_key` | 函数 | `排序键` | ✅ |
| `lru_cache` | 函数 | `最近最少使用` | ✅ |
| `partial` | 类 | `部分` | ✅ |
| `reduce` | 函数 | `归约` | ✅ |
| `singledispatch` | 函数 | `单分派` | ✅ |
| `total_ordering` | 函数 | `大小比较` | ✅ |
| `wraps` | 函数 | `包裹` | ✅ |
| `WRAPPER_ASSIGNMENTS` | 常量 | — | ❌ |
| `WRAPPER_UPDATES` | 常量 | — | ❌ |
| `partialmethod` | 类 | — | ❌ |
| `singledispatchmethod` | 类 | — | ❌ |
| `update_wrapper` | 函数 | — | ❌ |

### `性能分析`（CPython：`cProfile`）—— 缺 5 项

我们多出来的：`停止`、`开始`、`报告`、`是否启用`、`调用次数`、`重置`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `Profile` | 类 | — | ❌ |
| `label` | 函数 | — | ❌ |
| `main` | 函数 | — | ❌ |
| `run` | 函数 | — | ❌ |
| `runctx` | 函数 | — | ❌ |

### `签名`（CPython：`hmac`）—— 缺 5 项

我们多出来的：`摘要字节`、`比较`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `digest` | 函数 | `摘要` | ✅ |
| `HMAC` | 类 | — | ❌ |
| `digest_size` | 常量 | — | ❌ |
| `new` | 函数 | — | ❌ |
| `trans_36` | 常量 | — | ❌ |
| `trans_5C` | 常量 | — | ❌ |

### `结构化`（CPython：`struct`）—— 缺 5 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `calcsize` | 函数 | `大小` | ✅ |
| `pack` | 函数 | `打包` | ✅ |
| `unpack` | 函数 | `解包` | ✅ |
| `Struct` | 类 | — | ❌ |
| `error` | 类 | — | ❌ |
| `iter_unpack` | 函数 | — | ❌ |
| `pack_into` | 函数 | — | ❌ |
| `unpack_from` | 函数 | — | ❌ |

### `美化打印`（CPython：`pprint`）—— 缺 5 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `pformat` | 函数 | `格式` | ✅ |
| `pprint` | 函数 | `美化` | ✅ |
| `PrettyPrinter` | 类 | — | ❌ |
| `isreadable` | 函数 | — | ❌ |
| `isrecursive` | 函数 | — | ❌ |
| `pp` | 函数 | — | ❌ |
| `saferepr` | 函数 | — | ❌ |

### `选择器`（CPython：`selectors`）—— 缺 5 项

我们多出来的：`注册`、`注销`、`选择`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `DefaultSelector` | 类 | `默认` | ✅ |
| `BaseSelector` | 类 | — | ❌ |
| `EVENT_READ` | 常量 | — | ❌ |
| `EVENT_WRITE` | 常量 | — | ❌ |
| `SelectSelector` | 类 | — | ❌ |
| `SelectorKey` | 类 | — | ❌ |

### `集合工具`（CPython：`collections`）—— 缺 5 项

我们多出来的：`左弹出`、`左扩展`、`左添加`、`最常见`、`有序字典`、`计数器`、`轮转`、`队列`、`队列反转`、`队列右扩展`、`队列右端`、`队列左弹出`、`队列左扩展`、`队列左端`、`队列左追加`、`队列弹出`、`队列清空`、`队列移除`、`队列计数`、`队列追加`、`默认字典类型`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ChainMap` | 类 | `链式映射` | ✅ |
| `defaultdict` | 类 | `默认字典` | ✅ |
| `deque` | 类 | `双端队列` | ✅ |
| `namedtuple` | 函数 | `命名元组` | ✅ |
| `Counter` | 类 | — | ❌ |
| `OrderedDict` | 类 | — | ❌ |
| `UserDict` | 类 | — | ❌ |
| `UserList` | 类 | — | ❌ |
| `UserString` | 类 | — | ❌ |

### `复制`（CPython：`copy`）—— 缺 4 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `copy` | 函数 | `浅拷贝` | ✅ |
| `deepcopy` | 函数 | `深拷贝` | ✅ |
| `Error` | 类 | — | ❌ |
| `dispatch_table` | 常量 | — | ❌ |
| `error` | 类 | — | ❌ |
| `replace` | 函数 | — | ❌ |

### `持久字典`（CPython：`dbm`）—— 缺 4 项

我们多出来的：`删`、`取`、`放`、`有`、`清空`、`键表`、`项表`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `error` | 常量 | — | ❌ |
| `ndbm` | 常量 | — | ❌ |
| `open` | 函数 | — | ❌ |
| `whichdb` | 函数 | — | ❌ |

### `货架`（CPython：`shelve`）—— 缺 4 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `open` | 函数 | `打开` | ✅ |
| `BsdDbShelf` | 类 | — | ❌ |
| `DEFAULT_PROTOCOL` | 常量 | — | ❌ |
| `DbfilenameShelf` | 类 | — | ❌ |
| `Shelf` | 类 | — | ❌ |

### `密钥`（CPython：`secrets`）—— 缺 3 项

我们多出来的：`选择元素`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `token_bytes` | 函数 | `令牌字节` | ✅ |
| `token_hex` | 函数 | `令牌十六进制` | ✅ |
| `DEFAULT_ENTROPY` | 常量 | — | ❌ |
| `randbelow` | 函数 | — | ❌ |
| `token_urlsafe` | 函数 | — | ❌ |

### `数据交换`（CPython：`json`）—— 缺 3 项

我们多出来的：`美化`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `dumps` | 函数 | `转文本` | ✅ |
| `loads` | 函数 | `解析` | ✅ |
| `detect_encoding` | 函数 | — | ❌ |
| `dump` | 函数 | — | ❌ |
| `load` | 函数 | — | ❌ |

### `时间跨度`（CPython：`datetime`）—— 缺 3 项

我们多出来的：`从秒`、`减去日期`、`加到日期`、`日期差`、`是零`、`构造`

**类 `datetime.timedelta`**（对应我们的 `时间跨度`）

| 方法 | 源语言 | 状态 |
| --- | --- | --- |
| `days` | `天` | ✅ |
| `microseconds` | `微秒` | ✅ |
| `seconds` | `秒` | ✅ |
| `total_seconds` | `总秒数` | ✅ |
| `max` | — | ❌ |
| `min` | — | ❌ |
| `resolution` | — | ❌ |

### `行缓存`（CPython：`linecache`）—— 缺 3 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `clearcache` | 函数 | `清理缓存` | ✅ |
| `getline` | 函数 | `取行` | ✅ |
| `getlines` | 函数 | `取行列表` | ✅ |
| `updatecache` | 函数 | `更新缓存` | ✅ |
| `cache` | 常量 | — | ❌ |
| `checkcache` | 函数 | — | ❌ |
| `lazycache` | 函数 | — | ❌ |

### `队列`（CPython：`queue`）—— 缺 3 项

我们多出来的：`入队`、`入队不等待`、`出队`、`出队不等待`、`大小`、`清空`、`满`、`空`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `LifoQueue` | 类 | `后进先出` | ✅ |
| `PriorityQueue` | 类 | `优先队列` | ✅ |
| `Queue` | 类 | `队列` | ✅ |
| `SimpleQueue` | 类 | `简单队列` | ✅ |
| `Empty` | 类 | — | ❌ |
| `Full` | 类 | — | ❌ |
| `ShutDown` | 类 | — | ❌ |

### `二分`（CPython：`bisect`）—— 缺 2 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `bisect_left` | 函数 | `左查找` | ✅ |
| `bisect_right` | 函数 | `右查找` | ✅ |
| `insort_left` | 函数 | `左插入` | ✅ |
| `insort_right` | 函数 | `右插入` | ✅ |
| `bisect` | 函数 | — | ❌ |
| `insort` | 函数 | — | ❌ |

### `字符串常量`（CPython：`string`）—— 缺 2 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `ascii_letters` | 常量 | `ascii字母` | ✅ |
| `ascii_lowercase` | 常量 | `ascii小写` | ✅ |
| `ascii_uppercase` | 常量 | `ascii大写` | ✅ |
| `capwords` | 函数 | `首字母大写` | ✅ |
| `digits` | 常量 | `数字` | ✅ |
| `hexdigits` | 常量 | `十六进制数字` | ✅ |
| `octdigits` | 常量 | `八进制数字` | ✅ |
| `printable` | 常量 | `可打印` | ✅ |
| `punctuation` | 常量 | `标点` | ✅ |
| `whitespace` | 常量 | `空白` | ✅ |
| `Formatter` | 类 | — | ❌ |
| `Template` | 类 | — | ❌ |

### `单元测试`（CPython：`unittest`）—— 缺 1 项

我们多出来的：`断言不等`、`断言为假`、`断言为真`、`断言抛出`、`断言相等`、`测试用例`、`测试集`、`统计`、`重置`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `defaultTestLoader` | 常量 | — | ❌ |

### `堆`（CPython：`heapq`）—— 缺 1 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `heapify` | 函数 | `堆化` | ✅ |
| `heappop` | 函数 | `弹出` | ✅ |
| `heappush` | 函数 | `压入` | ✅ |
| `heappushpop` | 函数 | `压入弹出` | ✅ |
| `heapreplace` | 函数 | `替换` | ✅ |
| `nlargest` | 函数 | `最大几项` | ✅ |
| `nsmallest` | 函数 | `最小几项` | ✅ |
| `merge` | 函数 | — | ❌ |

### `排版`（CPython：`textwrap`）—— 缺 1 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `dedent` | 函数 | `去缩进` | ✅ |
| `fill` | 函数 | `填充` | ✅ |
| `indent` | 函数 | `缩进` | ✅ |
| `shorten` | 函数 | `缩短` | ✅ |
| `wrap` | 函数 | `折行` | ✅ |
| `TextWrapper` | 类 | — | ❌ |

### `数学`（CPython：`math`）—— 缺 1 项

我们多出来的：`最大公约数`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `acos` | 函数 | `反余弦` | ✅ |
| `acosh` | 函数 | `反双曲余弦` | ✅ |
| `asin` | 函数 | `反正弦` | ✅ |
| `asinh` | 函数 | `反双曲正弦` | ✅ |
| `atan` | 函数 | `反正切` | ✅ |
| `atan2` | 函数 | `反正切2` | ✅ |
| `atanh` | 函数 | `反双曲正切` | ✅ |
| `cbrt` | 函数 | `立方根` | ✅ |
| `ceil` | 函数 | `向上取整` | ✅ |
| `comb` | 函数 | `组合数` | ✅ |
| `copysign` | 函数 | `复制符号` | ✅ |
| `cos` | 函数 | `余弦` | ✅ |
| `cosh` | 函数 | `双曲余弦` | ✅ |
| `degrees` | 函数 | `弧度转度` | ✅ |
| `dist` | 函数 | `欧几里得距离` | ✅ |
| `e` | 常量 | `自然常数` | ✅ |
| `erf` | 函数 | `误差函数` | ✅ |
| `erfc` | 函数 | `互补误差函数` | ✅ |
| `exp` | 函数 | `指数` | ✅ |
| `exp2` | 函数 | `二的幂` | ✅ |
| `expm1` | 函数 | `自然幂减一` | ✅ |
| `fabs` | 函数 | `绝对值` | ✅ |
| `factorial` | 函数 | `阶乘` | ✅ |
| `floor` | 函数 | `向下取整` | ✅ |
| `fma` | 函数 | `融合乘加` | ✅ |
| `fmod` | 函数 | `浮点余数` | ✅ |
| `frexp` | 函数 | `拆分指数` | ✅ |
| `fsum` | 函数 | `精确求和` | ✅ |
| `gamma` | 函数 | `伽马` | ✅ |
| `hypot` | 函数 | `勾股` | ✅ |
| `inf` | 常量 | `无穷` | ✅ |
| `isclose` | 函数 | `是否近似` | ✅ |
| `isfinite` | 函数 | `是否有限` | ✅ |
| `isinf` | 函数 | `是否无穷` | ✅ |
| `isnan` | 函数 | `是否非数值` | ✅ |
| `isqrt` | 函数 | `整数开方` | ✅ |
| `lcm` | 函数 | `最小公倍数` | ✅ |
| `ldexp` | 函数 | `二进制缩放` | ✅ |
| `lgamma` | 函数 | `对数伽马` | ✅ |
| `log` | 函数 | `对数` | ✅ |
| `log10` | 函数 | `以十为底对数` | ✅ |
| `log1p` | 函数 | `对数1加` | ✅ |
| `log2` | 函数 | `以二为底对数` | ✅ |
| `modf` | 函数 | `模小数` | ✅ |
| `nan` | 常量 | `非数值` | ✅ |
| `nextafter` | 函数 | `相邻浮点` | ✅ |
| `perm` | 函数 | `排列数` | ✅ |
| `pi` | 常量 | `圆周率` | ✅ |
| `pow` | 函数 | `幂` | ✅ |
| `prod` | 函数 | `连乘` | ✅ |
| `radians` | 函数 | `度转弧度` | ✅ |
| `remainder` | 函数 | `余数` | ✅ |
| `sin` | 函数 | `正弦` | ✅ |
| `sinh` | 函数 | `双曲正弦` | ✅ |
| `sqrt` | 函数 | `开方` | ✅ |
| `sumprod` | 函数 | `乘积和` | ✅ |
| `tan` | 函数 | `正切` | ✅ |
| `tanh` | 函数 | `双曲正切` | ✅ |
| `tau` | 常量 | `二倍圆周率` | ✅ |
| `trunc` | 函数 | `截断` | ✅ |
| `ulp` | 函数 | `最小正差` | ✅ |
| `gcd` | 函数 | — | ❌ |

### `文本包装`（CPython：`textwrap`）—— 缺 1 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `dedent` | 函数 | `去缩进` | ✅ |
| `fill` | 函数 | `填充` | ✅ |
| `indent` | 函数 | `缩进` | ✅ |
| `shorten` | 函数 | `截断` | ✅ |
| `wrap` | 函数 | `换行` | ✅ |
| `TextWrapper` | 类 | — | ❌ |

### `调度`（CPython：`sched`）—— 缺 1 项

我们多出来的：`空`、`运行`、`进入`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `scheduler` | 类 | `调度器` | ✅ |
| `Event` | 类 | — | ❌ |

### `迭代工具`（CPython：`itertools`）—— 缺 1 项

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `accumulate` | 类 | `累加` | ✅ |
| `batched` | 类 | `分批` | ✅ |
| `chain` | 类 | `链` | ✅ |
| `combinations` | 类 | `组合` | ✅ |
| `combinations_with_replacement` | 类 | `组合可重复` | ✅ |
| `compress` | 类 | `压缩选择` | ✅ |
| `cycle` | 类 | `循环` | ✅ |
| `dropwhile` | 类 | `丢弃到` | ✅ |
| `filterfalse` | 类 | `过滤假` | ✅ |
| `groupby` | 类 | `分组连续` | ✅ |
| `islice` | 类 | `切片迭代` | ✅ |
| `pairwise` | 类 | `配对` | ✅ |
| `permutations` | 类 | `排列` | ✅ |
| `product` | 类 | `乘积` | ✅ |
| `repeat` | 类 | `重复` | ✅ |
| `starmap` | 类 | `星图` | ✅ |
| `takewhile` | 类 | `取到` | ✅ |
| `tee` | 函数 | `分叉` | ✅ |
| `zip_longest` | 类 | `压缩` | ✅ |
| `count` | 类 | — | ❌ |

### `退出处理`（CPython：`atexit`）—— 缺 0 项

我们多出来的：`数量`

| CPython | 种类 | 源语言 | 状态 |
| --- | --- | --- | --- |
| `register` | 函数 | `注册` | ✅ |
| `unregister` | 函数 | `取消注册` | ✅ |

