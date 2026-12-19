# ime-exclusive-rename

本地文件操作包，供程序切换和升级准备发布固定目录项，供两层事务维护跨进程互斥。只依赖当前锁定的 `libc`。

## 独占改名

调用方先核验源对象并传入源与目标父目录的设备号和 inode。函数打开父目录，拒绝末级符号链接，核对描述符身份，再以单个文件名做目录相对的独占改名。macOS 使用 `renameatx_np(RENAME_EXCL)`，Linux 使用 `renameat2(RENAME_NOREPLACE)`。其他 Unix 平台或不支持该操作的文件系统返回错误。目标已存在时保留双方，禁止退回普通覆盖改名。

独占性只适用于目标目录项。源身份、访问权限、同卷条件、事务授权、改名后两侧目录同步和重试复验由调用方负责。见[程序切换](../../docs/macos-installation-transaction.md)及[准备恢复设计](../../docs/remediation/macos-wal-source-preparation-design.md#本机连续升级的准备与恢复)。

## 事务互斥

[guard](src/guard.rs) 在已核对的私有状态目录上保持描述符。macOS 写入用非阻塞独占锁，只读观察用非阻塞共享锁，其他 Unix 仍靠原 socket 互斥。守卫同时持有目录和旧版可见的监听 socket，释放时先按身份核对并移除本次 socket，再关闭监听和目录。探测失效 socket 不授予删除权，只有写入方可在复验后回收。

调用方负责固定根、命名、外层先于内层的顺序、回执与授权。目录锁不能证明跨启动连续性，也不能约束未遵守协议的旧进程。详见[生产身份与互斥设计](../../docs/remediation/macos-restart-identity.md#生产身份与互斥设计)。
