# ime-exclusive-rename

本地文件操作包，供程序切换和升级准备发布固定目录项。只依赖当前锁定的 `libc`。

调用方先核验源对象并传入源与目标父目录的设备号和 inode。函数打开父目录，拒绝末级符号链接，核对描述符身份，再以单个文件名做目录相对的独占改名。macOS 使用 `renameatx_np(RENAME_EXCL)`，Linux 使用 `renameat2(RENAME_NOREPLACE)`。其他 Unix 平台或不支持该操作的文件系统返回错误。目标已存在时保留双方，禁止退回普通覆盖改名。

独占性只适用于目标目录项。源身份、访问权限、同卷条件、事务授权、改名后两侧目录同步和重试复验由调用方负责。见[程序切换](../../docs/macos-installation-transaction.md)及[准备恢复设计](../../docs/remediation/macos-wal-source-preparation-design.md#本机连续升级的准备与恢复)。
