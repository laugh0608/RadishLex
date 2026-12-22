---
maintenance: frozen
authority: reference
---

# WowType 日常拼音输入与词库管理对标研究

一句话打到一半出错，用户要重打多少？添加一个词后，用户能否知道它何时出现？本文面向输入引擎、平台壳和 Manager 维护者，记录外部观察和本仓差距，供[产品审阅的后续计划](../remediation/product-review-2026-09.md#日常输入与管理体验的后续计划)取舍。执行顺位只看[当前状态](../status/current.md#接下来的事项)。

**最值得借鉴的是保留用户已经打对的部分。** 纠错要保留原读法，选前段要保留余码，添加词条时要保留用户手改的编码，保存失败要保留输入。这四件事都能用操作结果检验。

## 调研范围与结论

2026-12-22 阅读[微信原帖的八张图](https://mp.weixin.qq.com/s/ydthM-dJiC0szdsgUABvhg)，按 [WowType `de0aa926`](https://github.com/Gloridust/WowType/commit/de0aa92619f48c1554c863f4f54fbba7308b5b28) 核对公开文档、源码和 CI，按 RadishLex `e0d2304f` 核对仓库。帖子没有标出截图对应的构建。下文的外部行为限于所引版本的静态判断，未安装 WowType、运行引擎、加载模型或重现实机表现。上游自报指标不用于两款产品排名。

| 问题 | 判断 | 后续归属 |
| --- | --- | --- |
| 目标词总要翻页 | 分开定位词表、引擎候选、重排、显式用户词召回及面板可达性 | [REV-04 对照设计](#怎样量出收益和误伤) |
| 长句后半句错了 | 对照整句与句首候选，验证前段可撤回、后段可编辑 | [分段选择](#长句分段与撤回) |
| 错字母、少打几个韵母 | 用正拼、错拼和合法简拼相互作对照，保护原输入意图 | [候选竞争](#纠错和简拼怎样竞争) |
| 只想加一个词 | 从导入预览和出错恢复延伸到单词添加，写入、可用和首选分别反馈 | [REV-09 交互研究](#词库管理与输入偏好) |
| 大候选面板、语音、翻译 | 提取可读性与离线降级需求，暂缓扩展和模型接入 | [取舍与来源](#哪些能力留待以后) |

## 先判断目标词在哪里消失

帖子用 `weixni` 得到「微信」。一次截图同时受词表、分词、拼写容错和排序影响。例如原串也能拆作 `wei / x / ni`，提示混拼与换位纠错存在竞争。不能据此归因给某一个算法。

本次按[产品来源锁](../../packaging/rime/product-rime-data.json)逐项核对默认配置、拼音方案和词典 SHA-256，均一致。以下为定向挑选的 12 个词，仅查[基础词典](../../packaging/rime/data/pinyin_simp.dict.yaml)中制表符前的首列是否与整词完全相等。词典摘要前缀为 `e341598343a0`。

| 场景 | 整词已收录 | 未见整词 |
| --- | --- | --- |
| 日常通信 | 二维码、小程序 | 微信、朋友圈 |
| 办公 | 视频会议、日程 | 共享屏幕、在线文档 |
| 软件开发 | 浏览器、数据库 | 代码审查、拉取请求 |

样本按问题选取，不能据此估算覆盖率。「微」「信」单字均在表中，`wei xin` 的直接词条是「违心」「威信」。[方案](../../packaging/rime/data/radishlex_pinyin.schema.yaml)启用了组句、声母简拼和部分错序变体，未见针对 `xin → xni` 的专门规则。组句仍可能给出未收录的词，存在词条也无法保证首选。

图中另两个例子有助于隔离变量。「中国」有整词，`zhong` 末尾的 `ng → gn` 已有变体规则，可以对照正拼与换位。「完全可以」也有整词，可用全拼与图中的 `wanqky` 区分词条缺失和混拼可达性。两组都需要实际读取候选才能判断名次。

后续按下面的顺序归因，保留失败发生的第一层。

1. 用正确全拼检查锁定词表、原生 Rime 首屏和后续页。未找到时注明已查范围。仅在错拼下消失才进一步查容错和切分。
2. 对照同一页的引擎输出与[重排结果](../../crates/ime-ranker/src/ranker.rs)。重排只能调整已有候选，不能凭空补词。用同码竞争词检查谁被挤到了后面。
3. 单独比较启用和未启用[显式召回](../../crates/ime-runtime/src/session.rs)的会话。核对完整输入码、词条状态、上下文、光标和分段条件。已在当前页出现的同文不会再追加。
4. 最后看真实应用能否看到、选中并且只提交一次。首屏截图、原生快照和应用正文分别记录。

## 长句分段与撤回

[上游用法](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/docs/USAGE.md)把选前段描述成分段上屏。[会话选择](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/session.rs#L3745-L3806)和 [Fcitx5 显示](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/fcitx5-addon/src/wowtype_engine.cpp#L2479-L2519)表明，普通拼音选择未用尽输入时，已选文字与剩余拼音仍共同显示在预编辑区。后段可继续选，最后再向应用提交。不能用画面里的汉字推断宿主已经收到了正文。

- **让可用的前段容易找到。** [候选组织](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/lib.rs#L3796-L3929)在长输入满足整句靠前、句首候选未经纠错等条件时，优先展示一个前段。相同文字可能消耗不同长度的拼音。只按文字判重可能吞掉用户还想编辑的尾字母。可比较完成任务所需的选词和退格次数，无需预定第二位。
- **区分改字母、退一步和放弃。** [退格处理](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/session.rs#L2599-L2619)在末尾优先退回上次选词，在余码中间先删光标前的字母。[取消处理](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/session.rs#L3324-L3344)撤销对应学习。RadishLex 的[运行时](../../crates/ime-runtime/src/session.rs)在分段阶段延后学习，最终提交与意图匹配且策略允许才记录。保留这一做法，多段完成后的记录数应按实际匹配核对。
- **确认本仓能观察什么。** [候选模型](../../crates/ime-core/src/model.rs)和 [Rime 适配](../../crates/ime-engine-rime/src/session.rs)没有给每条候选提供可靠的纠错次数或所消耗的原始码长度。先在隔离会话实际选择，再比较预编辑、余码与提交。不能靠汉字数反推音节或要求平台自行切分。

[原生用例](../../crates/ime-ffi/tests/native_rime_behavior/recall_quality.rs)已有只确认「兰」与直接提交「兰铝轴」的对照。[TextEdit 分段与取消](../runbooks/macos-inputmethodkit-development.md#rev-03-与-rev-04-实机复验)仍按原计划执行。后续可另用自拟长句「今天下午去书店」分别观察整句提交、前段确认后改尾、退格改选和 Esc 放弃。若前段根本不在首屏，先记录可达性，不假设某个数字必然对应前段。

## 纠错和简拼怎样竞争

[拼写处理](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/graph.rs#L393-L505)区分邻键替换、相邻字母换位、重复或邻近多按、音节内部漏键。末尾还没打完另算补全。[混拼选择](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/lib.rs#L2216-L2258)会考虑完整读法能否匹配已知词，存在有效全拼时通常避免额外扩大搜索。声母混拼、英文原串和错拼都可能解释同一组按键。

[排序保护](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/lib.rs#L3126-L3179)在候选形成后还会检查纠错项是否抢在原读法之前，首项为正常读法时限制前排纠错项数量。纠错后音节更少、首项本身来自纠错等情况另有处理。[自定义词提升](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/lib.rs#L3272-L3286)也限制了误纠出来的词。值得借鉴的是检查最终结果，具体名额和权重依赖其候选规模，不能直接套到 Rime 五项页。

[上游混拼实验](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/docs/ENGINE.md#L354-L379)报告两组各 500 例。混拼首选率从 17.6% 升到 60.6%，邻键错拼首选率从 63.6% 降到 58.8%。这是特定词库下的历史对照，说明合并统计会掩盖一类用户的退步。[逐键检查记录](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/docs/ENGINE-INVARIANTS.md#L258-L271)也记载了切分变化让原先句首词消失的反例。

可据此提出以下独立问题。示例为本仓评测设计草案，尚无实测名次。

| 自拟对照 | 想分辨什么 | 同时看哪个反例 |
| --- | --- | --- |
| `lantian` 与 `latnian`、`lanyian`、`lantiian`、`latian` | 「蓝天」的换位、邻键、多按、漏按分别能否恢复 | `la / tian` 可能是合法原意，不能把纠错升首一律计作收益 |
| `liulanqi`、`liulq`、`llq` | 「浏览器」全拼、混拼、简拼的首屏与翻页成本 | 单打 `liulan` 时，「浏览」应作为独立目标观察 |
| 完整码手加合成词「青瓦桥」后，分别输入 `qingwaqiao` 和 `qingwa` | 精确召回与前段输入是否互相干扰 | 删除、抑制、旧快照选择和同码其他词分别检查 |
| 在中文中间输入项目名及标点 | 字母原串能否按现有平台约定提交或透传 | 大小写丢失、标点重复、误学习单列，不能归入中文首选率 |

## 怎样量出收益和误伤

上游将[分组评测](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/tools/eval/README.md#L32-L84)、[逐键检查](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/scripts/invariants.sh#L1-L22)和[可选的学习模拟](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/core/src/bin/eval.rs#L774-L824)分开。截断后已构成独立词的输入单列。已知答案的模拟可以挑出正确前缀，却无法测量用户花多久找到它。[CI 配置](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/.github/workflows/ci.yml#L496-L522)按基线匹配词库来源，常规评测未加载整句神经模型。不能将这组结果外推到所有配置。

本仓[原生 14 例对照](../remediation/product-review-2026-09.md#2026-12-13-首屏追加与分页对照)里，原入口与追加召回的首选均为 7/14，前三均为 10/14，首屏可见从 10/14 增至 14/14。改进来自首屏容量，前五未提高。原先替换第五项曾使四个原候选失去正常翻页路径。一个样本就影响约 7.14 个百分点，宜报告逐例变化，保留旧样本和所有断言。

| 对照维度 | 建议记录 | 判读方法 |
| --- | --- | --- |
| 可比性 | 代码版本、librime、RimeData 锁、页容量、入口、策略、合成库起点、样本版本和目标 | 除待测变量外保持一致。词表和规则同时变化时另立基线 |
| 最终命中 | 各组分母、首选、前三、前五、首屏、MRR@5、改善与误伤清单 | 固定目标与允许的多解。前五外倒数排名记零，第六项只计入首屏 |
| 逐键可达 | 在两组的同一输入前缀对比原候选、编号、选后剩余输入和翻页返回 | 追踪首次差异。允许新增字母自然改变候选，区分降位、后移一页和遍历未见 |
| 操作结果 | 选择、翻页、退格、重打次数，文稿变化、提交次数、学习处置与计数差 | 区分前段确认与已提交，取消、过期选择、受限输入分别核对。未找到的词不折算为节省次数 |
| 耗时 | 相同设备与构建下逐键候选耗时、选词到应用上屏耗时，标明冷暖、锁竞争和样本量 | 引擎耗时与端到端观察分列。使用既有 REV-03 范围，不从上游数字推导性能目标 |

保留独立的合成留出组，调参前固定答案，不随结果换题。先查既有行为是否被破坏，再观察新场景的得失。仅记录用例编号和必要结果，禁用真实打字日志。新观察未获评审前不进入 CI 断言。

## 词库管理与输入偏好

### 导入预览与单词添加

[上游设置界面](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/settings/wowtype-config#L8225-L8342)把词和编码放在一起，允许手改建议读音，随后提示试打。写文件出错时保存函数显示错误并返回，外层仍可能清空输入并显示成功。这里只判断控制流，未复现界面故障。

RadishLex 的[导入弹窗](../../apps/radishlex-manager/lib/src/screens/dictionary/dictionary_dialogs.dart)与[操作流程](../../apps/radishlex-manager/lib/src/screens/manager/manager_home_actions.dart)已能检查文件、确认和试运行，结果把两类跳过合并显示。建议先把这条路径讲清楚，再考虑新增入口。

1. **导入前能判断后果。** 区分文件信息、试运行与正式写入。按[现有摘要](../ffi-dictionary-reference.md)分别说明新增、更新、已删除跳过和重复跳过。文件无效或读失败给出修正办法。试运行不创建批次，正式写入以当次事务结果为准。
2. **加一个词无需准备文件。** 评估「词语＋输入码」表单，读音单独处理。手填优先，多音字可校对。预览仅说明将保存的词条和试打编码。Manager 不生成候选，也不保证首位。
3. **区分保存失败和回读失败。** 写失败保留编辑内容。写成功后若刷新失败，说明已写入但状态待确认，允许重读，避免重复提交。相同文字不同编码或读音不能互相覆盖。
4. **明确何时可用。** [添加接口](../../crates/ime-ffi/src/abi/user_terms.rs)已存在。[存储实现](../../crates/ime-userdb/src/store/learning.rs)按输入码、文字、读音区分身份，已删除拒绝普通添加，已抑制可保持抑制。只有[独立确认恢复](../manager-ui-boundary.md)才能解除限制。保存成功不能推断已可召回。

[精确召回](../../crates/ime-userdb/src/store/ranking.rs)最多取一条合格的显式词。每个平台内 Manager 和输入法可共用本地库。[macOS](../../platforms/macos-imk/Sources/RadishLexBridge.m)启用了召回会话，满足条件时可在五项满页后追加第六项。[Linux](../../platforms/linux-fcitx5/src/linked_ffi_api.cpp)沿用普通个人化入口，不能承诺同样效果。

### 只展示能生效的偏好

[上游输入设置](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/settings/wowtype-config#L6645-L6702)分别说明模糊音与按错键纠正，[快捷键提示](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/settings/wowtype-config#L7208-L7247)区分框架占用和临时生效。设计开关前先确认谁处理按键、如何回读实际值、哪些应用里可能收不到按键。

- [默认配置](../../packaging/rime/data/default.yaml)有左右 Shift 声明，但 [Linux 映射](../../platforms/linux-fcitx5/src/fcitx_addon.cpp)合并两侧，[Rime 按键分类](../../crates/ime-engine-rime/src/keymap.rs)忽略独立 Shift 和释放事件。只保存 Manager 草案无法打通此功能。可参考冲突说明，不自动改系统或 Fcitx 全局配置。
- [上游展开面板](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/fcitx5-addon/src/wowtype_engine.cpp#L2553-L2611)在不同桌面有不同绘制条件。本仓 [macOS](../../platforms/macos-imk/Sources/RadishLexCandidatePanel.m)用横排和系统选中色，[Linux](../linux-fcitx5-boundary.md)交给原生 input panel。优先看已选段、余码、选中项和数字能否分清，翻页后键盘与鼠标能否选到同一目标。保留 Wayland 原生展示边界。

## 哪些能力留待以后

- **先定位缺口再谈模型。** 上游[整句重排说明](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/docs/ENGINE.md#L454-L465)区分可受益的长句和噪声输入。仅在本仓证据显示目标已生成却持续排错时讨论本地重排，另评离线回退、内存、功耗、延迟与可解释性。缺词先审数据来源。自研引擎沿用[原进入条件](../roadmap.md#future-topic自研-rust-engine)。
- **隐私和扩展分别评估。** [上游调试记录](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/docs/DEVLOG.md#L1-L23)说明了未标注敏感输入的风险。沿用[本仓隐私分级](../privacy-sync.md)，P0 永不学习或同步，P1 原始事件留在本机，P2 仅允许端到端加密对象。语音、整句互译、剪贴板、计算器、表情及自动安装均不列入这轮计划。候选双语释义仍按[独立构想](../roadmap.md#future-topic候选词双语释义与输入中学习辅助)处理。
- **逐项核对来源。** [上游许可说明](https://github.com/Gloridust/WowType/blob/de0aa92619f48c1554c863f4f54fbba7308b5b28/README.md#L650-L663)分别列出代码双许可、雾凇词库 GPL-3.0、五笔码表 LGPL-3.0 等来源。[本仓锁定词典](../../packaging/rime/README.md)来自 Apache-2.0 的 rime-pinyin-simp。遵守 [clean-room 约束](../engine-boundary.md#clean-room-约束)，仅提取公开行为与问题，自拟样本，不移植实现结构、词表、模型、测试集或截图。任何新增资产都须独立审查来源、许可与完整性。
