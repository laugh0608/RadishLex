# macOS InputMethodKit 平台边界

本文档定义 RadishLex 第一真实平台的稳定实现边界，读者是实现 `platforms/macos-imk/`、Rust input runtime、C ABI 和 macOS 平台验证的开发者。本文不包含系统输入法安装命令、签名与公证步骤、视觉稿、Apple 私钥 backend、远端同步或逐日开发状态；安装与移除另写 runbook，实时批次见 `docs/status/current.md`。

## 产品范围

macOS InputMethodKit 是 M1 离线输入 Alpha 的第一真实平台。M1 必须在真实应用输入框中闭合：

```text
system key event
  -> platform normalization
  -> Rust key result
  -> composition and candidates
  -> candidate selection or engine commit
  -> text commit
```

M1 不要求远端同步、设备授权、恢复码、完整 manager 产品包、最终签名安装包或第二平台。R01B 在 M1 内完成真实学习纵向证据，M2 再接本地 manager 产品能力，M4 再闭合普通用户分发。

## 职责分工

InputMethodKit 薄壳负责：

- 在创建 `IMKServer`、Rime runtime、userdb 和业务对象前依次执行外层 install 与数据 upgrade startup gate；
- 系统输入法生命周期和输入 client 切换；
- macOS key event 到 `RadishLexKeyEvent` 的规范化；
- 调用 Rust FFI 并处理 status、`consumed`、commit 和 snapshot；
- marked text、候选展示、候选选择和文本提交；
- 把平台可判断的 secure input、隐私模式和应用类别传给 Rust runtime；
- 将结构化错误送入脱敏诊断，不吞错、不伪装成功。

薄壳不负责：

- 拼音切分、候选生成或候选重排；
- userdb schema、学习事务、删除语义或同步合并；
- 加密、设备授权、恢复码或远端 transport；
- 把平台对象、窗口句柄或 InputMethodKit 生命周期注入 `ime-core`；
- 在按键热路径读取 manager 状态或发起网络请求。

## 产品启动与升级门禁

正常 InputMethod executable 必须先从用户域解析固定 `Application Support/RadishLex` 和 effective uid，依次调用 ABI v9 `radishlex_product_install_startup_gate` 与数据 `radishlex_product_upgrade_startup_gate`。外层运行身份只能由当前 executable 的固定 bundle 形成，不能由调用方自报。任一 gate 阻断、失败或返回未知结果时都不得创建 `IMKServer`；检查不得创建目录、修改权限、删除 receipt/sidecar 或打开 userdb。

升级验证由 bundle 内的 `Contents/Helpers/RadishLexUpgradeValidationHost` 承担，不进入 controller 或普通输入热路径。[验证助手](../platforms/macos-product/UpgradeValidationHosts/Sources/RLXUpgradeValidationSupport.m)无参数时读取迁移候选，`--post-switch` 时读取最终路径的数据库，不接受其他参数。两种模式都从本 bundle 加载 RimeData/schema，用隐私模式读取合成候选信号，不选择、不提交、不学习。退出前须证明受检数据库字节不变、sidecar 零残留且临时 Rime 数据已清理。summary 只能交给持有 guard 的升级协调器，不能由平台壳直接推进 receipt。

## Runtime 与 session 生命周期

`librime` setup、initialize、notification 和 finalize 必须由 Rust 进程级 runtime 统一管理：

- 同一输入法进程只初始化一次；多个输入 session 复用同一 runtime。
- 单个 Rust input session 只拥有对应 engine session、composition 与候选状态。
- 每个活动输入 context 使用独立 session；不得让两个输入 client 共享可变 composition。
- 所有 Rime session 创建、按键、候选选择、reset、释放和 runtime shutdown 使用同一个串行 owner thread；不能让不同 client 各自在任意线程直接调用 librime。
- client 切换、输入法停用、异常取消和进程退出必须有明确 reset/drop 路径。
- 任意 session drop 只释放自己的 engine session，不触发 finalize；进程 teardown 时先释放全部 session，再调用 `radishlex_rime_runtime_shutdown`，由 runtime 复核零活动 session 后执行 finalize。

runtime 初始化失败必须返回结构化错误。平台不得静默切换 demo engine，也不得把未初始化状态显示为可用输入法。

## 按键处理契约

平台主入口使用 `docs/ffi-boundary.md` 定义的版本化 key result。处理顺序固定为：

1. 只把当前支持的 key、modifier 和 phase 规范化为稳定 ABI；未知组合明确交还宿主或返回可诊断错误。Control、Option 或 Command 修饰的字符不得退化成无修饰字母送入 Rime，必须保持未消费并交还宿主；Shift 仍可参与普通字母输入。
2. 在 session owner thread 调用 Rust 按键入口。
3. status 失败时不读取部分结果，并按错误类别执行安全 reset、保留原按键或提示诊断。
4. `consumed = 0` 时返回未处理，让宿主应用继续接收按键。
5. 有即时 commit 时提交对应文本，不从 composition 或下一次 snapshot 猜测。
6. 使用同一 key result 的 snapshot 更新 marked text 与候选。
7. 复制所有 borrowed view 后及时释放 key result；平台状态不得持有 Rust 裸指针。

`Backspace`、`Escape`、`Enter`、`Space`、方向键、翻页键、数字选择、modifier-only、key release 和未知键必须有明确行为表与黑盒测试。未消费按键不能被候选窗或错误处理意外吞掉。

## Composition、候选与提交

- composition 为空时清除 marked text；非空时更新 marked text 与 cursor。
- 候选展示使用 macOS 原生 AppKit 机制或 InputMethodKit 兼容机制，不自造跨平台统一浮窗协议。进程级、非激活的 AppKit candidate panel 只属于 macOS 平台壳。它以单行横排展示完整 snapshot，按实际项数处理数字键、方向键、Space、按钮和辅助功能选择。
- bundle 从仓库模板生成 `default.yaml`，固定 Rime 的 `menu.page_size: 5`。满页时保留重排后的五项及数字键 1–5，符合条件的首屏显式用户词排在第六项，用数字键 6 可直接选择。未满页时紧接末项，后续页保持原分页。面板不得截断、补位或自行重排。六项场景也须保持编号可见、长词可辨、定位正确且不抢焦点。
- 平台回传所见 display index 与该次快照代号。Rust 选择目标可以是原引擎页内索引，也可以是本地召回词条；文本提交来自 Rust 返回的同次 key result。
- selection result 必须携带 consumed、optional commit 与选择后的 snapshot。分段拼音候选可能只确定当前音节并继续 composition；只有 commit 存在时平台才向宿主插入文本，否则更新 marked text 与候选。
- engine 即时 commit 与候选选择产生的 commit 使用同一文本提交边界，并清理相应 marked text。
- 全拼有候选时，Space 选择当前高亮候选。Rust 根据快照里的选择目标执行引擎选择或本地词条确认，并通过同次 key result 返回。
- 同一输入法进程只创建一个 candidate panel。panel 以弱引用记录当前 owner controller；新 session 展示候选时接管 owner，旧 session 的 deactivate/close 只能隐藏自己仍拥有的 panel，不能破坏后来激活的 session。空 snapshot、取消、错误恢复、失焦和 owner close 必须隐藏 panel。
- 方向事件由当前 `IMKInputController` 接收并更新唯一的 display selection index，panel 依据该 index 高亮，Space 也读取该 index。数字键使用当时所见快照，鼠标与辅助功能 press 由 panel delegate 回传该按钮的代号和 index。Rust 拒绝过期选择时，controller 应用刷新快照并保留预编辑。
- key release、modifier-only 或其他未改变 schema、preedit、cursor 与完整候选内容的 snapshot 必须保留当前 display selection；只有候选 presentation 确实变化时才重置到首项。否则方向 keyDown 后紧随的 keyUp 会把视觉和 Space 选择错误地拉回 index 0。
- candidate panel 使用 `NSPanel` + 标准 AppKit view/control，必须是 `NSWindowStyleMaskNonactivatingPanel`，不能成为 key/main window，不能抢走宿主输入焦点。panel level 使用当前 `IMKTextInput.windowLevel + 1`；锚点优先使用 `attributesForCharacterIndex:lineHeightRectangle:` 的全局行矩形。该 API 的 index 相对 inline session 且必须指向现存字符：marked range 非空时使用 `min(cursor, length - 1)`，无 inline session 时固定使用 `0`，不能把允许等于 composition length 的插入 cursor 原样传入。屏幕原点 `(0,0)` 本身可能合法，不以坐标拒绝启发式判断返回值。`firstRectForCharacterRange:actualRange:` fallback 继续使用文档绝对插入位置，允许 range 落在 marked text 末尾；两套 range 语义不得混淆。最终 frame 按实际 `NSScreen.visibleFrame` 选择下方或上方、限制在目标屏幕内；contract 或异常环境若没有有效 screen frame，只能围绕有效行矩形构造可计算区域，不能回退到屏幕原点。Spaces、全屏辅助窗口、窗口循环和多屏行为必须使用公开 `NSWindowCollectionBehavior` 表达。
- panel 的候选项必须进入 AppKit accessibility hierarchy，暴露稳定 label、index 与 selected value；选择变化发送公开 accessibility notification。候选 control 显式实现公开 accessibility press，并复用与鼠标相同的 target-action、owner 和 index 检查，不能另建提交路径。宿主焦点、多屏、全屏 Space 和 client 切换仍属于 R01A 经授权实机 smoke，不可由自动 contract 替代；VoiceOver 与全键盘访问保留为后续辅助功能专项，不阻塞 M1 Alpha。
- 输入源只声明唯一可选择的全拼 mode 及其 `TISInputSourceID`。SDK `TextInputSources.h` 把 bundle input method 与 `ComponentInputModeDict` 中的 input mode 定义为两个层级，因此系统枚举不可选择 parent source 与可选择 mode 是平台模型，不是 `menu` 返回值生成的第二个产品 mode。
- `IMKInputController.menu` 只返回 input-method-specific commands。M1 当前没有这类命令，正式实现固定返回 `nil`；macOS 26 因此渲染的图标空白 command 行记录为系统呈现限制。不得用空 `NSMenu`、菜单标题、重复身份项、disabled placeholder 或 plist fallback 填充该区域。以后只有在真实设置/命令能力存在时才能加入可执行 `NSMenuItem`，且必须通过 `doCommandBySelector:commandDictionary:` 进入明确动作与生命周期。
- 分页、Escape、带 Command 等修饰键和普通未消费按键继续沿既有 key result 边界处理。
- 取消、失焦、client 切换和 schema 切换不能把旧 composition 提交到新 client。

候选窗口视觉、分页快捷键和无障碍细节可以迭代，但不能改变索引映射、所有权或提交语义。

## 候选事件与输入菜单证据矩阵

Apple 的公开 [InputMethodKit 概览](https://developer.apple.com/documentation/inputmethodkit) 明确 `IMKCandidates` 是可选能力；[IMKCandidates](https://developer.apple.com/documentation/inputmethodkit/imkcandidates?language=objc) 负责呈现候选并在用户活动时通知 controller；[candidateSelectionChanged:](https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller/candidateselectionchanged(_:)) 只描述用户在候选窗中的移动通知。macOS 26.5 SDK `IMKCandidates.h` 进一步定义事件优先顺序、identifier 与选择 API，但没有承诺直接调用继承的 `keyDown:` 会驱动内部状态，也没有承诺 `selectCandidateWithIdentifier:` 成功后同步完成视觉重绘。

| 路径 | 事件接收方 | panel 状态 | callback | 视觉 | Space/提交 | 结论 |
| --- | --- | --- | --- | --- | --- | --- |
| 正式 build 28：controller 调用 `selectCandidateWithIdentifier:` | controller | 平台 display index 已移动，API 返回成功 | 不作为提交真相源 | 高亮停在 index 0 | engine/FFI 与目标 index 一致 | 语义正确但视觉失败，退出正式模型 |
| 单 mode probe：`SendServerKeyEventFirst=YES`，controller 返回未处理 | controller 后按 header 转交 `IMKCandidates` | 未观察到迁移 | 未观察到非首项 | 高亮停在 index 0 | 提交 index 0 | 已证伪，不再依赖隐式 fallback |
| 单 mode probe：controller 显式调用 panel `keyDown:` | controller；直接调用继承的 responder 方法 | `selectedCandidate` 前后均为 index 0 | callback index 0 | 高亮停在 index 0 | 提交 index 0 | 已证伪；且公开契约不承诺直接调用等价于系统路由 |
| `SendServerKeyEventFirst=NO` / 默认 candidate-first | `IMKCandidates` 优先 | 未经实机验证 | 未经实机验证 | 未经实机验证 | 未经实机验证 | 顺序虽有公开契约，但仍依赖同一不透明 panel；不生成第三个签名 probe，也不作为正式闭环 |
| macOS AppKit candidate panel | controller 更新唯一 display index | owner-scoped 状态由动态 contract 直接断言 | 鼠标/辅助功能 delegate 回传 index；键盘不依赖 IMK callback | 同一 index 驱动真实 `NSButton` 样式与 accessibility state | Right keyDown、keyUp/modifier 保持、Space 与点击已动态贯通 Rust selection | 正式方向；键盘、鼠标与宿主焦点已有实机证据，仍缺平台边缘与生命周期矩阵 |

[menu](https://developer.apple.com/documentation/inputmethodkit/imkinputcontroller/menu()) 的公开职责是“输入法专用命令”，并允许每次绘制前按当前状态更新。它与系统从 bundle/mode metadata 自动形成的 source 身份区域不是同一层：

| 对象或返回值 | 公开职责 / 实机事实 | 正式处理 |
| --- | --- | --- |
| bundle parent source | SDK 定义的 input method 层；实机为不可选择 parent | 保留稳定 bundle 身份，不伪装成第二个 mode 或命令 |
| Pinyin mode | `ComponentInputModeDict` 定义的可选择 input mode | 唯一产品输入源，稳定 ID、名称和图标 |
| `menu = nil` | 表达没有 input-method-specific command；macOS 26 仍显示空白 command 行 | 保留；将空白行记录为系统限制 |
| 新建空 `NSMenu` | 没有用户能力；实机触发多余 menu/deactivate 生命周期 | 禁止 |
| 稳定标题 `NSMenu` | 标题与系统身份项重复；不是可执行命令 | 禁止 |

SDK `IMKInputSession.h` 明确给自建候选窗提供 `windowLevel`，并说明使用 client level 加一；同一协议还区分用于 inline 字符属性/全局行矩形的 character index，以及接收文档绝对 range 的 `firstRectForCharacterRange:actualRange:`。AppKit 的 [`NSWindowStyleMaskNonactivatingPanel`](https://developer.apple.com/documentation/appkit/nswindow/stylemask-swift.struct/nonactivatingpanel?language=objc)、[`NSWindowCollectionBehavior`](https://developer.apple.com/documentation/appkit/nswindow/collectionbehavior-swift.struct?language=objc) 与 [Accessibility for AppKit](https://developer.apple.com/documentation/appkit/accessibility-for-appkit) 构成自建 panel 的公开平台依据。这里的“自建”只表示不使用 `IMKCandidates` 的不透明选择状态，仍必须使用原生 AppKit 窗口、控件、外观和辅助功能接口。

不安装动态 contract 必须创建真实 `NSApplication`、`NSPanel`、`NSButton` 和正式 controller，不只验证 helper 或源码字符串。组件 contract 覆盖非激活窗口、level、Spaces behavior、五候选、视觉/accessibility selection、appearance 重解析、长候选压缩、character index 与 insertion range 分离、anchor fallback、owner 接管、旧 control 拒绝和完整隐藏；fake client 必须记录收到的 character index，并在越界时返回有限高度的 `(0,0)` 矩形，使末尾 cursor、中间 cursor、无 inline session 与最终有效行锚点成为可判伪动态证据。controller contract 覆盖 composition、方向 keyDown 后 keyUp/modifier 保持、候选变化重置、Space、鼠标、accessibility press、Enter、Escape、宿主快捷键与双 client 生命周期。原生复验还需通过合成 client 和 bundle 内 FFI 对照第 5、6 项、前后翻页及隐私刷新后的失效选择。contract-only initializer 和 inspection API 只在 `RADISHLEX_CONTRACT_SMOKE=1` 编译，native 产品门禁必须证明这些 selector 不存在。

正式 `build 30` 的一次实体键盘观察发生在系统开启“自动切换到文稿的输入法”的环境中；事后 TIS 显示 TextEdit 已切回系统拼音，所以候选高亮迁移与 Space 提交不能归属为 RadishLex 通过证据。该轮同时观察到候选窗固定在屏幕左下角，仓库审计确认末尾插入 cursor 被错误当成 inline character index。修正后的产品构建号为 `31`；2026-07-14 已使用 Apple Development identity 重建、通过严格签名和安装副本哈希复核，并在不注销的当前会话完成正式人工复验。

本轮曾用公开 `TISSelectInputSource` 精确选择正式 mode，同会话返回 `property_selected=1` 且 current source ID 精确匹配，但菜单栏仍显示系统拼音；该诊断不计作候选功能通过。停止自动选择后，系统设置一度“已添加但菜单未发布 source”，经真实移除并重新添加后菜单项可由开发者手动选择。最终只读监视先以 U.S. 与系统拼音切换自证通知链有效，再记录正式 RadishLex mode 为测试期间 current source；实体键盘确认候选跟随文字光标、右方向视觉高亮迁移到第二项、Space 提交同一项且无异常。该结果正式关闭 build 31 光标锚点与本组视觉/提交一致性。

同一冻结 `build 31` 随后在精确 RadishLex source 下通过鼠标选择第二候选与宿主焦点保持；但 VoiceOver 导航到第二候选后，旁白焦点、视觉高亮和 accessibility press 提交发生分叉：旁白位于第二项，视觉仍为第一项，press 也没有提交第二项。该实机结果否定“现有 accessibility 动态 contract 足以证明生产语义”的推断，但不改变单一 display index、公开 selected state 与统一提交路径的设计边界。本轮按停止线结束并完整清理；当时的阶段复核将该问题降为 M1 Alpha 已知限制，未因该问题单独升级构建号。边缘定位、外观、长候选、多屏/全屏、输入菜单与生命周期/离线矩阵仍未执行；build 31 的后续候选状态由下一段实机结果更新。

2026-07-15 再次冻结 `build 31` 后，公开 TIS 通知确认正式 source 覆盖各测试组；候选窗在屏幕上下左右边缘的上下放置与左右限制通过，浅色/深色选中态通过并恢复原始自动外观。长输入组随即发现真实 panel 展示 9 项候选，而正式 boundary 固定 5×1；根因是临时 product-authored `default.yaml` 配置 `menu.page_size: 9`，controller/panel 又忠实展示完整 snapshot，恰好五项的 component contract 未覆盖该配置分叉。本轮按停止线停止多屏/全屏、输入菜单和生命周期/离线矩阵，完成公开系统设置/TIS 双路径零残留清理。修复不在 UI 层截断，而是把产品 `default.yaml` 模板收进仓库并固定五项页，同时由 native bundle 门禁运行真实 FFI snapshot 断言；用户可见配置变化使下一候选升为 `build 32`。

随后冻结提交 `e44d92f` 的 Apple Development `build 32` 在精确 source 归属下通过真实 5×1、长候选压缩/tooltip、全屏 Space、单一产品输入菜单项、TextEdit/Codex owner 接管、精确进程重启和离线一致性；build 31 已通过的四向边缘、浅色/深色、鼠标与主要按键证据继续有效。当前实机只有单显示器，副屏不进入 M1 Alpha 保证；VoiceOver 仍是进入受支持范围前必须修复的已知限制。清理最终同时满足系统设置现有列表/可添加目录、TIS、用户级 bundle、运行数据、生成 app 和进程零残留，R01A 据此完成。

## 隐私与本地数据

- 输入热路径完全离线；Go server、manager 和网络不参与按键处理。
- secure text entry、P0 应用、用户隐私模式或无法安全判断的敏感场景不得产生学习事件。
- 日志、崩溃报告、截图和人工 smoke 记录不得包含真实输入历史、联系人、密码、证件或支付信息。
- R01B 只有在明确允许的普通上下文中写学习事件，并必须通过稳定 privacy context 在记录前决定读写策略。
- M2 输入法与 manager 若共享 userdb，必须固定 App Group 或等价目录、文件权限、WAL/busy 策略、migration 所有权和并发测试。
- 平台壳不得直接打开 SQLite；目录只作为受控配置传给 Rust runtime 或 manager bridge。

R01B 将正式 InputMethodKit session 切换到 `ime-runtime` 产品构造入口。每个 controller/session 使用独立 engine session 和独立 userdb connection，数据库固定在 `~/Library/Application Support/RadishLex/userdb.sqlite3`；Objective-C 只创建权限为 `0700` 的父目录并传 UTF-8 路径，Rust 负责 migration、WAL、busy timeout、数据库与 sidecar 的 `0600` 权限以及损坏错误。平台不得静默删除或重建数据库。

userdb 是用户数据，默认输入法移除和开发 bundle 清理必须保留；普通清理只删除用户级 bundle 与 `RadishLex/Rime`，不删除父目录或 SQLite 文件。`--status` 只读报告固定路径、`cleanup_path_ancestors=safe|unsafe`、父目录 kind/mode、已知 sidecar 聚合和四态进程身份，不打开数据库。悬空 symlink 视为存在或不安全；精确 stop 只处理命令行匹配固定 bundle executable 的进程，并在删除前再次确认进程停止和路径祖先安全。

R01B 使用两个相互独立的授权边界。授权 A 覆盖 Apple Development 重建/签名、复制前原子基线、用户级安装、系统设置与人工交互、隐私设置临时变更和恢复、进程重启、delete/explicit restore，以及保留 userdb/父目录的普通清理。授权 B 只在授权 A 已完成回滚且数据归属可证明后，允许专用入口删除本轮固定 SQLite family；不能把 A 的普通清理扩张成数据删除。

两个 receipt 工具都是固定参数、固定路径的失败关闭状态机：

- 隐私 receipt 绑定 `org.radishlex.inputmethod.macos` / `RadishLexPrivacyMode` 的 CurrentUser/AnyHost CFPreferences 层，精确保留 absent 与布尔 false。baseline 只接受这两种初态；receipt 以当前用户 `0600` regular file 排他创建并绑定设备号/inode，先 `fsync` receipt 与状态目录，再写 true。恢复时必须从 true 回到原状态并读回确认，随后复核 receipt 身份、持久删除；设置漂移、非布尔值、路径/身份不安全或恢复失败均保留 receipt 供重试。
- userdb receipt 只绑定安装前已存在的空 `~/Library/Application Support/RadishLex` 父目录及其设备号/inode/owner/mode。baseline 必须在一次完整检查中证明 TIS zero、bundle absent、祖先 safe、父目录 empty/`0755`、Rime 和四个 SQLite 文件 absent、进程 stopped。授权 B 前还必须证明固定文件没有打开句柄；helper 只通过 no-follow 目录句柄删除 `userdb.sqlite3`、`-wal`、`-shm`、`-journal`，拒绝未知条目、symlink、sidecar-only、身份或权限漂移。成功后恢复空父目录为 `0755`、持久删除 receipt；中途失败只能凭同一 receipt 继续恢复，父目录永不删除。

命令、可重试状态和人工停止条件见 [macOS 平台说明](../platforms/macos-imk/README.md) 与 [macOS R01B 个人化验收 runbook](runbooks/macos-r01b-personalization-acceptance.md)。

产品会话显式启用首屏召回。平台每次事件前传入 secure input、敏感应用、隐私模式、上下文可信度和受控 context kind。禁止学习场景不会写入，secure/敏感/未知场景也不读取个人化信号；隐私模式可继续使用已有的只读重排。刷新上下文时，已发起的选择保留原快照代号，避免把旧 index 用于新列表。分段选择的待确认意图、selection 事务和失败语义全部留在 Rust。平台日志只允许记录阶段、个人化状态与学习结果枚举，不记录输入码、候选、App ID 或数据库路径。[快照选择 ABI](ffi-boundary.md#key-result-与候选选择)

生产分类已抽取为 `RadishLexLearningContext`，正式 controller 使用该实现，分类 contract 也直接编译同一生产源码。TextEdit 映射为已知 `editor`，Codex 映射为已知 `code`；Passwords、Keychain Access、1Password 8 和旧版 1Password 7 的固定 Bundle ID 标记为 P0 敏感应用；其他应用一律为未知 `other`，只使用 engine 顺序。unknown/P0 `ValidationHost` 本体只提供固定 Bundle ID、普通输入框和 `NSSecureTextField`，分类 contract 以这两个身份覆盖生产判断；host 不读取、记录或持久化内容，仓库门禁只构建、不启动 GUI。secure input 只通过公开 `IsSecureEventInputEnabled()` 观察，验证宿主不得调用 enable/disable API。若 macOS 在 secure field 中直接旁路第三方输入法，实机记录必须写“系统 secure 路由旁路，controller secure 分支未由本组实机执行”，不能误记为 `policy_blocked`。

应用身份必须来自当前 IMK 输入客户端的公开 `bundleIdentifier`，即接收该输入会话的进程；不得使用 `NSWorkspace.frontmostApplication` 代替。每次事件、候选选择和 `commitComposition` 都重新读取客户端身份，候选点击使用 controller 所属 client。客户端缺失身份接口、返回 nil/空值/非字符串、标识不在允许表中或查询抛出异常时，均按 unknown 禁读禁学；不得回退到最前台普通应用放宽策略。查询异常只记录固定错误类别，不记录异常正文或 App ID；系统 secure input 与显式隐私开关继续独立生效。上下文回归直接调用控制器事件和提交入口，以合成客户端及桥接调用观察验证身份来源、策略传递和更新失败时停止提交；它不替代真实 IMK 路由或 Rust 持久化回归。

隐私模式读取固定输入法 domain 的 `RadishLexPrivacyMode` 布尔设置，缺省为关闭；开启后只读既有本地摘要且不写当前选择。任一信号变化都会先更新 Rust learning context；已有 composition 时必须刷新 snapshot，使旧 display/engine mapping 失效后再处理选择。

R01B 固定合成 case 为 `r01b-shi-time-v1`：`pinyin_simp` / `shi` / `时` / reading absent / `editor`；隔离初始页为 `是、时、事、使、市`，目标 display/engine index 为 `1/1`。一次真实选择后，fresh isolated non-selection snapshot 可得到 `0/1`。删除与显式恢复必须同时使用精确 `case-status` DTO 的目标 term/ranker/tombstone、聚合增减量和 fresh isolated Rime user-data snapshot 取证；librime 自身 user data 也会影响顺序，不能只凭候选 UI 宣称 RadishLex ranker 生效。

2026-07-17，R01B 使用同一 Apple Development `build 34` 完成退出：完整序列覆盖真实选择重排、第二次选择、精确进程重启、delete 防复活、explicit restore 后重新学习和隐私模式零写入；同产物补验以全新 userdb 建立一次固定 TextEdit 学习种子后，unknown 与固定 P0 host 均保持全库聚合零增量。secure field 启用 Secure Event Input 后，顶部输入法菜单不能切换到 RadishLex 或系统拼音，快捷键可以退回系统拼音但不能进入 RadishLex，解除聚焦后保持系统拼音；来源监视未记录 RadishLex，数据库零增量。该证据只记为“macOS secure 路由旁路，controller secure 分支未由本组实机执行”，controller 分支继续由生产分类 contract 与 native FFI policy 测试约束。授权 A/B 后最终基线为 TIS zero、bundle/Rime/userdb/sidecar/receipts absent、进程 stopped、隐私键 absent、父目录 empty/`0755`。

## Native 依赖与目录

M1 开发版必须明确并隔离：

- RadishLex native library；
- `librime` 动态库及其加载路径；
- 合法来源的 schema/shared data；
- 输入法专用 user data；
- 可选诊断目录。

开发 smoke 不得读取用户现有 Rime 配置或词库目录，也不得把本机绝对路径写入 committed 文档或 fixture。M1 已使用固定上游 commit、保留 Apache-2.0 许可证和来源记录的 `rime-pinyin-simp` 临时隔离数据复验 native bundle 与真实 FFI 输入链。native bundle 必须递归封装全部非系统 dylib、把加载路径改写到 bundle 内、保存逐库许可证与签名后哈希清单，并拒绝任何外部绝对依赖。该开发期封装不替代 M4 的版本化 distribution identity、升级/移除、DMG evidence 和发布级供应链门禁。

TIS input source/mode id 与 bundle 文件名属于平台稳定身份，不等同于允许下划线的 Rime schema id。当前正式 Bundle ID 为 `org.radishlex.inputmethod.macos`，单一全拼 mode 为 `org.radishlex.inputmethod.macos.Pinyin`，bundle 文件名为 `RadishLexInputMethod.app`，产品 Rime schema 由 `packaging/rime/product-rime-data.json` 固定为 `radishlex_pinyin`。mode metadata 必须同时固定 `LSUIElement`、简体中文 language、script、repertoire、图标、本地化标签和可见顺序。输入法列表 TIFF 使用 16pt 逻辑尺寸，当前 Retina 资产固定为 `32×32 @144dpi` 并保留安全边距，避免系统设置按 64pt 放大后覆盖名称。macOS 26.5.1 已观察到失败身份与安装路径的 TIS 负缓存，开发过程不得复用旧 `org.radishlex.inputmethod` 或 `RadishLex.app`，也不得通过修改 TIS 私有数据库清缓存。

## TIS 只读状态与来源监视

`Tools/tis_source_status.m` 只有两种只读调用：

- `<bundle-id>` 通过 `TISCreateInputSourceList` 同时匹配精确 bundle ID 与 source family，逐项输出 enabled、selected、select-capable、category、type 和 languages，最后输出 `matches/enabled/selected` 汇总。原状态与清理入口依赖该格式，新增能力不得改变它。
- `--monitor` 先通过 `TISCopyCurrentKeyboardInputSource` 输出 `event=initial`，再订阅 `kTISNotifySelectedKeyboardInputSourceChanged`、运行 CFRunLoop，并在每次通知到达后重读 current source。输出只包含 event、source ID、bundle ID 与 `is_radishlex_pinyin`；该标记只在 source ID 精确等于正式 Pinyin mode 时为 `1`。

一次系统切换可能产生多条相同 source 的通知，记录方按事件顺序和精确 ID 判断来源，不把通知条数当作切换次数。工具不得选择、启用、停用、注册或反注册 source，不得写 `CFPreferences`、`NSUserDefaults`、`com.apple.HIToolbox` 或 TIS 私有数据，也不读取输入正文。来源监视只服务授权实机归属，不能成为输入热路径或产品运行依赖。

[来源验收工具](runbooks/macos-inputmethodkit-development.md#核对实际启动的输入法)独立核对冻结清单、开发签名、实际进程路径与精确拼音模式。前后采样结果仅用于 TextEdit 合成输入验收，不改变 TIS 工具输出、清理条件或产品启动检查。产品装配与来源检查均拒绝合同包身份。

清理必须先在系统设置中真实移除，必要时对重启后回流项再次移除；删除后打开现有列表与可添加目录触发公开扫描，再复核精确零残留，不能用 `TISDisableInputSource` 或私有配置替代。

## Header、线程与错误

- Swift / Objective-C 只依赖仓库生成或维护并受编译测试约束的 C header/module map。
- ABI version、结构大小、常量值、bool 表达、UTF-8 view、handle 释放和 panic boundary 必须由 host test 固定。
- 平台对象停留在 Swift / Objective-C 层；Rust 不保存 `IMKInputController`、client、event 或 UI object 指针。
- session owner thread 外的调用必须通过明确调度返回 owner thread，不能靠锁绕过未声明的线程约束。
- engine、FFI 或目录错误必须转成结构化、脱敏、可测试的错误；不能 fallback 到 demo engine、空候选或默认成功。

## 开发安装边界

新增、启用或移除系统输入法会修改本机状态，必须在独立 runbook 中说明影响、路径、回滚和合成 smoke 数据要求，并在执行前获得对应授权。自动测试默认只构建 bundle、验证宿主和 contract，不自动安装、启动 GUI host、启用或重启系统输入法服务。授权实机采用固定分工。执行者负责部署、系统设置添加、只读 TIS 监视和最终移除清理。开发者负责聚焦目标文稿、手动切换输入源及实体键盘、鼠标和辅助功能交互。自动化不得调用 `TISSelectInputSource` 或注入按键代替验收。菜单栏名称仅作辅助观察。用只读 TIS 记录确认实际输入源，指定构建的 TextEdit 验收还须核对[运行来源](runbooks/macos-inputmethodkit-development.md#核对实际启动的输入法)。用户主动关闭的“自动切换到文稿的输入法”保持关闭，执行者不得修改。注销或重启登录会话必须由开发者另行安排，不能作为自动刷新步骤。

合同包固定为 `RadishLexIMKContract.app`，主程序为 `RadishLexIMKContract`，只接受 ad-hoc 签名。生成器先核对产品模板，在内存中替换 Bundle ID、连接名、可见模式、输入源和双语名称，再写入合同包。ID 为 `org.radishlex.contract.imk`，连接名为 `org.radishlex.contract.imk_Connection`，唯一模式为 `org.radishlex.contract.imk.Pinyin`。`contract.demo` 与正式产品共用版本号，不共用启动入口。

合同构建把输入法和升级验证助手各自的生产入口改名为 `RLXContractLinkedMain`，保留编译和链接检查。两个程序的 `main` 均直接返回 `EX_UNAVAILABLE`，不进入生产启动流程。native 保留正式入口，门禁拒绝合同入口标记。身份隔离仅约束新合同产物，旧包和其他正式载体的登记仍须按[开发手册](runbooks/macos-inputmethodkit-development.md#安装准备与会话刷新)独立核对。

[合同专项](../scripts/check-macos-imk.sh)构建合同包、unknown/P0 验证宿主和升级验证助手。它检查 ABI v9 启动与验证符号，运行 wrapper、生产分类、AppKit 面板与控制器、CFPreferences、精确停止及 R01B 清理合同，并用合成样本检验[来源核对、登记比对和新数据根回滚](repository-layout.md#平台目录)。不启动包内程序或验证宿主。

[原生专项](../scripts/check-macos-imk-native.sh)需要 `RIME_INCLUDE_DIR`、`RIME_LIB_DIR` 和隔离的 `RADISHLEX_RIME_SHARED_DATA`。schema 默认取产品锁，显式传入时必须相同。[动态库装配工具](../scripts/macos-imk/bundle_dylibs.py)从依赖库附近收集许可证，找不到时失败。专项检查模式与连接名、架构、依赖闭包、符号、逐库许可、完整签名、数据哈希和合同专用 API 缺失，再核对真实 Rime 分页和包内 FFI 的合成客户端选词。默认 ad-hoc 签名仅供不安装验证，真实安装需当前用户有效的 Apple Development 身份。

两条入口都不查找用户已有 Rime 目录，不安装、主动注册、启动输入法包或重启服务。系统仍可能自动发现构建目录中的应用。[开发手册](runbooks/macos-inputmethodkit-development.md)规定登记冲突处理与实机授权。历史 [R01B](runbooks/macos-r01b-personalization-acceptance.md) 的 `build 33` 因生产分类与工具变化仅保留历史意义，`build 34` 完成 clean-HEAD 冻结、Apple Development 实机退出与零残留。

`platforms/macos-imk/Tools/ReferenceProbe/` 是 R01A 的隔离诊断资产，不是第二套产品输入法。它只使用合成候选和独立身份，证明静态事件路由、metadata 与清理停止线；probe 的 TIS 枚举、安装或失败不能单独修改正式输入源身份、Rust/Rime 边界或 M1 退出结论。

## M1 验收证据

自动证据至少覆盖：

- key result 的 `consumed`、即时 commit、snapshot、错误和释放契约；
- C header/module map 与 Swift/Objective-C 最小调用方编译；
- 进程级 runtime 的单次初始化、多 session、异常释放和最终 finalize；
- key normalization、候选索引映射、取消、reset、schema 切换和未消费按键；
- 真实 AppKit panel 的视觉/accessibility selection、appearance、owner 和 focus contract，以及 controller 到 Rust selection/commit 的键盘、鼠标和辅助功能动态链；
- bundle 结构、native library 加载和缺失依赖的明确失败。

经授权的人工 smoke 至少覆盖：

- 在两个真实 macOS 应用输入框中连续输入合成中文；
- composition、首候选、非首候选、翻页、取消、Backspace、Enter 和中英文混输；
- 未消费快捷键或普通按键仍由宿主接收；
- 断网后输入能力不变；
- 切换输入 client、停用再启用和进程重启后状态正确；
- smoke 只使用合成词，不记录真实敏感输入。

M1 只有在开发者可按 runbook 重复构建、安装、输入和移除后退出。CLI、fixture、host smoke 或 manager 页面不能替代真实 InputMethodKit 证据。

## 停止线

- key result、进程级 runtime 和 header 未闭合前，不开始堆叠复杂候选 UI。
- M1 基础输入可在 M2 学习语义完成前推进，但不得用假学习或平台侧词库绕过 Rust runtime。
- 不为 macOS 壳引入远端同步、平台私钥、设备授权或 manager 依赖。
- 第一平台达到可重复日常输入前，不启动第二平台实现。
- 未经授权不执行安装、启用、系统目录写入、服务重启、签名或发布操作。
