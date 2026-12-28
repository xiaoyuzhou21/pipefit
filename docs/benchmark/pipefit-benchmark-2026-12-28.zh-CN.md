# pipefit 技能包基准集报告（2026-12-28）

> **校准修正（v0.2.29，2026-12-28）**：本报告指出的 license 散文误报已修复——
> `license:` 只有无空格的单 token 路径（如 `LICENSE.txt`）才按文件引用检查，
> 「Complete terms in LICENSE.txt」「Apache-2.0 / MIT」等散文不再报 E030。
> 按此修正回算，本样本通过率由 145/201（72.1%）变为 **154/201（76.6%）**，
> anthropics/skills 由 2/12 变为 11/12；严格通过率不变（那 9 个包仍有警告）。
> 下文数字为 pipefit 0.2.22 原始运行结果，未改写，保留作校准前基线。


> 用真实公开 Agent Skills 样本给 pipefit 的规则权重提供数据显示，而不是拍脑袋。
> 工具：**pipefit 0.2.22**（现有已发布构建的只读二进制，skill-lint/1 规则集；本次未改 pipefit 代码）。
> 运行日期：2026-12-28（CST）。样本：**201 个技能包 / 18 个公开 GitHub 仓**，commit 全部钉版（见样本表）。
> 本报告只含聚合统计、仓名与公开链接、诊断码；不复制任何技能包内容。原始聚合数据见 `data/results.json`，样本清单见 `data/sample-manifest.json`，复现脚本见 `scripts/`。

## 结论先行

| 指标 | 结果 |
|---|---|
| 样本 | 201 个技能包，18 个仓，单仓封顶 12 个 |
| `skill validate` 通过（0 error） | **145/201 = 72.1%**（Wilson 95% CI 65.6%–77.9%） |
| 严格通过（0 error 且 0 warning，`--strict` 口径） | **50/201 = 24.9%**（95% CI 19.4%–31.3%） |
| 仅有警告 | 95/201 = 47.3% |
| 每包 error 数 | 中位 0，p75=1，p90=2，最大 37，均值 1.1 |
| 每包 warning 数 | 中位 1，p75=2，p90=4，最大 55，均值 2.5 |
| 最常见失败模式 | W041 高风险形态（31.8% 的包）、W025 触发描述弱（27.4%）、W010 顶层非常规条目（25.9%）；error 侧 E040 危险指令形态（15.9%）、E030 引用文件不存在（12.4%） |

一句话：**热门公开技能包里约四分之三过不了 `--strict`，约四分之一带 error 级诊断。** 这不等于四分之一不安全——error 里混有打包单位不一致与启发式误报（见失败模式 2、3），这正是基准集要暴露的校准问题。

## 方法

### 样本来源口径

1. 仓的发现：GitHub 仓库搜索（2026-12-28，星标排序）`topic:agent-skills`、`topic:claude-skills`、`claude code skills in:name,description`、`agent skills in:name,description`，加官方目录仓（anthropics/skills、openai/skills、vercel-labs/agent-skills）。
2. 排除再托管型聚合仓（如 sickn33/agentic-awesome-skills、ComposioHQ/awesome-claude-skills）：它们复制别仓技能，会重复计数。
3. 候选池：仓内每个 `*/SKILL.md` 所在目录；排除仓根 `SKILL.md`（单位会变成整个仓而非技能包）、`examples/example/bench/tests/test/fixtures/fixture` 路径下的、以及嵌套在另一个技能目录内的（保留最浅层）。
4. 抽样：每仓候选池按路径排序后等距（stride）取至多 16 个候选，分析时按顺序保留至多 **12 个 SKILL.md 内容哈希全局唯一**的（本次去重丢弃 2 个重复候选）。小仓全取。最终 201 个。
5. 抓取：按钉版 commit 经 GitHub API 取文件树、raw 链接取文件字节，落到临时目录；不做 git checkout、不执行任何下载内容（pipefit validate 本身也是只读 lint）。符号链接只记元数据不创建、大于 2 MiB 文件用等大小占位——本次入选样本两者均为 0 个，下载错误重试后为 0。

### 样本表（池 = 过滤后候选数）

| 仓 | 池 | 入选 | 通过 | 严格通过 | 许可（GitHub 识别） | commit |
|---|---:|---:|---:|---:|---|---|
| [anthropics/skills](https://github.com/anthropics/skills) | 20 | 12 | 2 | 1 | 未声明/无 | `719bc4d77075` |
| [obra/superpowers](https://github.com/obra/superpowers) | 15 | 12 | 9 | 3 | MIT | `522986dabe61` |
| [mattpocock/skills](https://github.com/mattpocock/skills) | 39 | 12 | 11 | 0 | MIT | `a4351dd7ce7a` |
| [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) | 26 | 12 | 9 | 7 | MIT | `702dac3bb228` |
| [coreyhaines31/marketingskills](https://github.com/coreyhaines31/marketingskills) | 53 | 12 | 3 | 0 | MIT | `52e78c716af7` |
| [wshobson/agents](https://github.com/wshobson/agents) | 186 | 12 | 11 | 10 | MIT | `6bd882757248` |
| [obsidianmd/obsidian-skills](https://github.com/obsidianmd/obsidian-skills) | 7 | 7 | 6 | 1 | MIT | `43d0e1faa2c6` |
| [JuliusBrussee/caveman](https://github.com/JuliusBrussee/caveman) | 28 | 12 | 11 | 6 | Apache-2.0 | `95227c7c981a` |
| [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) | 14 | 12 | 12 | 4 | MIT | `c01848810e99` |
| [elementalsouls/Claude-BugHunter](https://github.com/elementalsouls/Claude-BugHunter) | 88 | 12 | 10 | 0 | MIT | `7d9dee9660c4` |
| [Donchitos/Claude-Code-Game-Studios](https://github.com/Donchitos/Claude-Code-Game-Studios) | 78 | 12 | 9 | 0 | MIT | `abc0de79d6ce` |
| [zhaoxuya520/reverse-skill](https://github.com/zhaoxuya520/reverse-skill) | 44 | 12 | 11 | 11 | MIT | `b972ad0e90f2` |
| [openai/skills](https://github.com/openai/skills) | 44 | 12 | 9 | 2 | 未声明/无 | `49f948faa925` |
| [vercel-labs/agent-skills](https://github.com/vercel-labs/agent-skills) | 9 | 9 | 7 | 1 | 未声明/无 | `18e8440f8e9e` |
| [affaan-m/ECC](https://github.com/affaan-m/ECC) | 1143 | 12 | 10 | 3 | MIT | `7959e91ab497` |
| [Imbad0202/academic-research-skills](https://github.com/Imbad0202/academic-research-skills) | 5 | 5 | 0 | 0 | NOASSERTION | `d77e1b59ae34` |
| [muratcankoylan/Agent-Skills-for-Context-Engineering](https://github.com/muratcankoylan/Agent-Skills-for-Context-Engineering) | 25 | 12 | 9 | 0 | MIT | `0129d834c3f0` |
| [daymade/claude-code-skills](https://github.com/daymade/claude-code-skills) | 133 | 12 | 6 | 1 | MIT | `28d9ebd608c7` |

### 复现

```sh
python3 scripts/collect.py   # 抓样本到 /tmp/pipefit-bench，写 data/sample-manifest.json（需 gh 已登录）
python3 scripts/analyze.py   # 跑 pipefit skill validate --json + describe simulate，写 data/results.json
# 单包等价命令：
pipefit skill validate <skill-dir> --json --lang en
```

注：collect.py 抓的是各仓**当前**默认分支并把 commit 写进清单；要逐字复现本报告，用清单里的 commit 钉版抓取（脚本里 raw URL 已含 commit，把 manifest 的 commit 回填即可）。pipefit 二进制路径在 analyze.py 顶部（`PIPEFIT`），换成已发布版 0.2.22 即可。

## 分布

### error / warning 直方图（每包计数 → 包数）

- errors：`{'0': 145, '1': 34, '2': 8, '3': 6, '4': 2, '5': 2, '27': 1, '31': 1, '34': 1, '37': 1}`
- warnings：`{'0': 60, '1': 59, '2': 35, '3': 18, '4': 9, '5': 5, '6': 1, '7': 2, '8': 2, '9': 1, '10': 2, '14': 1, '15': 1, '16': 1, '18': 1, '20': 1, '51': 1, '55': 1}`

长尾很长：4 个包 error ≥27，全部来自同一仓（见反例表），是整仓布局与单包单位不一致的典型形态；剔除该仓后通过率为 145/196 = 74.0%，与总体接近，说明总体通过率不是被单个仓拖出来的。

### 诊断码分布（按受影响包数排序）

| 诊断码 | 含义 | 受影响包 | 占比 | findings 总数 |
|---|---|---:|---:|---:|
| `PF-SKILL-W041` | 高风险形态（sudo/动态执行/API密钥提及等） | 64 | 31.8% | 161 |
| `PF-SKILL-W025` | description 触发质量不足 | 55 | 27.4% | 55 |
| `PF-SKILL-W010` | 顶层非常规条目 | 52 | 25.9% | 83 |
| `PF-SKILL-E040` | 危险指令形态（下载即执行等） | 32 | 15.9% | 68 |
| `PF-SKILL-E030` | 引用的文件不存在 | 25 | 12.4% | 113 |
| `PF-SKILL-W028` | 上下文预算（SKILL.md 过长） | 24 | 11.9% | 24 |
| `PF-SKILL-W022` | frontmatter 未知字段 | 21 | 10.4% | 35 |
| `PF-SKILL-E031` | 引用逃出技能根目录 | 10 | 5.0% | 31 |
| `PF-SKILL-W033` | references/ 孤儿文件 | 6 | 3.0% | 80 |
| `PF-SKILL-W024` | name 与文件夹名不一致 | 4 | 2.0% | 4 |
| `PF-SKILL-E043` | 疑似内嵌秘密 | 2 | 1.0% | 2 |
| `PF-SKILL-W016` | assets/ 外二进制文件 | 1 | 0.5% | 54 |
| `PF-SKILL-W011` | 隐藏/备份条目 | 1 | 0.5% | 1 |
| `PF-SKILL-W023` | name 含厂商保留词 | 1 | 0.5% | 1 |
| `PF-SKILL-E029` | compatibility 非法 | 1 | 0.5% | 1 |

从未触发的注册表规则（本次样本）：E001、E002、E011、E012、E013、E014、W014、W015、W017、E018、E020、W020、E021、E023、E026、W027、W029、W034、W035、E070。也就是说 frontmatter 语法/name 合法性/正文非空这类硬规范在热门仓里基本已被生态自觉遵守；权重若压在这些规则上，对真实样本几乎没有区分度。W035（description+when_to_use 超 1536 字符）零触发与下文 when_to_use 零采用互相印证。

### 安全扫描命中形态（E040/W041 的 pattern 标签，findings 数）

| 形态 | findings |
|---|---:|
| dynamic code evaluation | 79 |
| pipes remote content into a shell | 55 |
| mentions API keys; ensure no secret is embedded or requested | 35 |
| downloads from the network; pin URLs and verify checksums | 21 |
| installs packages; pin versions and prefer a venv | 15 |
| installs a global package | 7 |
| prompt-injection phrasing | 6 |
| data exfiltration phrasing | 5 |
| decodes opaque payloads; review what runs next | 2 |
| modifies shell startup files | 2 |
| recursive delete from filesystem root | 1 |
| recursive delete of home directory | 1 |

### description 与触发词

| 指标 | 分布 |
|---|---|
| description 长度（字符，n=201） | min 27，p25 165.0，中位 251.0，p75 416.0，p90 599.0，max 1022，均值 320.5 |
| 长度分桶 | ≤100：18 包；101–250：82 包；251–500：64 包；501–1024：37 包；>1024：0 包 |
| 含触发语（本报告正则：use when/whenever/trigger/何时/适用于等） | 151/201 = 75.1% |
| 使用 `when_to_use` 字段 | **0/201** |
| name 与文件夹名一致 | 197/201 |
| SKILL.md 行数 | 中位 149.0，p90 397.0，max 777；>500 行 10 包 |
| 每包文件数 | 中位 3.0，p90 16.0，max 156；单文件包 64 个 |

W025 与触发语高度对应：55 个 W025 包里 50 个确实没有触发语，且其 description 中位长度 136 字符，远低于未触发 W025 的 329 字符——W025 在真实样本上抓的是真问题，不是噪声。反过来，`when_to_use` 在 201 个热门包里零采用：给这个字段的任何权重/加分目前都没有生态基础，触发信息实际都写在 description 里。

frontmatter 字段频率（包数）：description 201、name 201、metadata 32、license 24、argument-hint 16、disable-model-invocation 12、model 12、sources 12、allowed-tools 12、user-invocable 12、report_count 10、origin 8、homepage 7、agent 2、context 2、tools 2、curation 2、background 1、compatibility 1。W022 未知字段高度集中：21 个包里 12 个来自 elementalsouls/Claude-BugHunter、8 个来自 affaan-m/ECC，即 `sources`/`origin`/`report_count` 这类生态自创字段——allowlist 是否收编应按这类频率数据决定，而不是逐个拍。

### describe simulate（合成共装，仅作量级参考）

把 201 个入选包的 SKILL.md 假装同时装进一个环境跑 `pipefit describe simulate`（200k 上下文）：Claude Code 口径下 visible 6、name-only 195、omitted 0；Codex 口径下 visible 8、shortened 193、omitted 0。201 个包共装本身不现实，这个数字只说明：**在热门包的 description 长度分布（中位 251 字符）下，清单预算在两位数包数时就开始挤压触发词**，description 长度权重有真实的生态代价。它不是任何真实用户的触发率。

## 失败模式 Top（解读）

1. **安装指令撞 E040（32 包，15.9%）**：其中「pipes remote content into a shell」55 条 findings / 27 个包，是 error 侧第一大形态。热门技能普遍在正文里写一键安装命令；启发式扫描分不清「作者推荐的安装方式」与「注入指令」。权重含义：E040 单独作为一票否决会误伤约六分之一的热门包，需要上下文区分（如是否在安装章节、域名是否官方）或降为强警告——这是数据给出的校准方向，不是已定结论。
2. **license 字段被当文件引用（E030 的一个子类）**：10 条 E030 来自 `license:` 字段的散文式写法被解析成文件路径，9 个包（全部在 anthropics/skills）**仅因此**从通过变失败。若这类不算 error，通过率从 145/201（72.1%）变为 154/201（76.6%），官方仓通过率从 2/12 变为 11/12。这是本次基准最明确的一个疑似误报点，建议工程队优先核。
3. **打包单位不一致（E030/E031 长尾）**：整仓共用 `scripts/`、`../shared` 引用的仓（如 Imbad0202/academic-research-skills 5 包全失败、openai/skills 的 E031），按「单技能目录自包含」口径必然爆 error。它们未必是坏技能，而是分发单位不是单包。基准口径必须声明这一点；工具侧可考虑「整仓模式」与「单包模式」分开报。
4. **W041 太常见，不能重罚**：31.8% 的包命中，主要是 dynamic code evaluation 提及（79 条）、API key 提及（35 条）、下载/装包提及。对安全/开发类技能这是工作内容本身。权重上适合做提示项，不适合做区分项。
5. **W010/W025 是真区分项**：W010（25.9%）反映顶层目录约定未被生态统一（各仓自带 evals/、docs/ 等）；W025（27.4%）如上与触发语缺失、描述过短强相关。两者都有真实分布梯度，适合承载权重。
6. **E043 疑似内嵌秘密仅 2 包**：罕见但严重，适合保留一票否决——低频高危正是硬门禁该管的。

## Top 10 反例（error 最多；只引公开仓名/路径/诊断码）

| # | 包 | errors | warnings | 诊断码 |
|---|---|---:|---:|---|
| 1 | [Imbad0202/academic-research-skills](https://github.com/Imbad0202/academic-research-skills/tree/d77e1b59ae34005e7f7836475c7d2bd04a3d9b1a/academic-paper) `academic-paper` | 37 | 20 | `PF-SKILL-E030`, `PF-SKILL-E031`, `PF-SKILL-E040`, `PF-SKILL-W028`, `PF-SKILL-W033`, `PF-SKILL-W041` |
| 2 | [Imbad0202/academic-research-skills](https://github.com/Imbad0202/academic-research-skills/tree/d77e1b59ae34005e7f7836475c7d2bd04a3d9b1a/academic-pipeline) `academic-pipeline` | 34 | 10 | `PF-SKILL-E030`, `PF-SKILL-E031`, `PF-SKILL-E040`, `PF-SKILL-W011`, `PF-SKILL-W028`, `PF-SKILL-W033`, `PF-SKILL-W041` |
| 3 | [Imbad0202/academic-research-skills](https://github.com/Imbad0202/academic-research-skills/tree/d77e1b59ae34005e7f7836475c7d2bd04a3d9b1a/academic-paper-reviewer) `academic-paper-reviewer` | 31 | 1 | `PF-SKILL-E030`, `PF-SKILL-E040`, `PF-SKILL-W028` |
| 4 | [Imbad0202/academic-research-skills](https://github.com/Imbad0202/academic-research-skills/tree/d77e1b59ae34005e7f7836475c7d2bd04a3d9b1a/deep-research) `deep-research` | 27 | 18 | `PF-SKILL-E030`, `PF-SKILL-E031`, `PF-SKILL-E040`, `PF-SKILL-W028`, `PF-SKILL-W033`, `PF-SKILL-W041` |
| 5 | [daymade/claude-code-skills](https://github.com/daymade/claude-code-skills/tree/28d9ebd608c787bd2748f4cda980b7f4b445f5b3/feishu-doc-scraper) `feishu-doc-scraper` | 5 | 8 | `PF-SKILL-E029`, `PF-SKILL-E030`, `PF-SKILL-E040`, `PF-SKILL-W010`, `PF-SKILL-W028`, `PF-SKILL-W041` |
| 6 | [Donchitos/Claude-Code-Game-Studios](https://github.com/Donchitos/Claude-Code-Game-Studios/tree/abc0de79d6ceb0b5d7aa693945849b3937afbe6a/.claude/skills/prototype) `.claude/skills/prototype` | 5 | 0 | `PF-SKILL-E030`, `PF-SKILL-E040` |
| 7 | [openai/skills](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/openai-docs) `skills/.curated/openai-docs` | 4 | 4 | `PF-SKILL-E031`, `PF-SKILL-W041` |
| 8 | [openai/skills](https://github.com/openai/skills/tree/49f948faa9258a0c61caceaf225e179651397431/skills/.curated/figma-implement-design) `skills/.curated/figma-implement-design` | 4 | 0 | `PF-SKILL-E031` |
| 9 | [coreyhaines31/marketingskills](https://github.com/coreyhaines31/marketingskills/tree/52e78c716af775e50b80f72025413872aa0b09b5/skills/ai-seo) `skills/ai-seo` | 3 | 14 | `PF-SKILL-E040`, `PF-SKILL-W010`, `PF-SKILL-W028`, `PF-SKILL-W041` |
| 10 | [elementalsouls/Claude-BugHunter](https://github.com/elementalsouls/Claude-BugHunter/tree/7d9dee9660c4427ffa3c9bf9fe3f19b5b051e11b/skills/cloud-iam-deep) `skills/cloud-iam-deep` | 3 | 5 | `PF-SKILL-E030`, `PF-SKILL-E040`, `PF-SKILL-E043`, `PF-SKILL-W022`, `PF-SKILL-W028`, `PF-SKILL-W041` |

## 给权重校准的数据要点

- 严格门禁（warning 也失败）会拦下 75.1% 的热门包；若对外宣称 `--strict` 是推荐门禁，需要先处理 W041/W010 这类高频低危项的权重，否则门禁在生态里不可用。
- 区分度排序（按受影响率与真问题相关性）：W025 ≈ W010 > E040（需上下文）> W028（11.9%，与 >500 行长尾对应）> W022（集中于生态自创字段，allowlist 决策项）>> W041（提示项）。
- 硬规范类规则（E020/E023/E026 等）零触发：保留作正确性底线即可，不必给权重。
- `when_to_use` 零采用、description 中位 251 字符：触发质量权重应压在 description 本身。
- 先修 license-field E030 再谈通过率对外口径；修前官方仓 2/12 的通过率会误导所有读者。

## 局限与偏差（诚实口径）

- **选择偏差**：星标排序的 GitHub 公开仓，偏英文、偏已被生态筛选过的热门项目；长尾个人技能包的真实质量分布大概率更差，本报告的通过率是乐观估计。单仓封顶 12 使 affaan-m/ECC（池 1143）与 DietrichGebert/ponytail（池 14）权重相同——这是「按仓分层」口径，不是按技能总体加权；换加权方式数字会变。
- **抽样**：路径排序等距抽样是确定性的，但路径名与内容类型相关（如 skills/ 下字母序），不是随机抽样；无随机种子可言，复现靠钉版 commit + 同一算法。
- **排除项**：仓根 SKILL.md、examples/bench/tests 路径、嵌套技能、再托管聚合仓均不在样本内；这些被排除的形态真实存在。
- **无人工真值**：热门 ≠ 优质，通过 ≠ 安全。本报告测的是「规则在真实样本上的触发分布」，不是规则对错的最终裁决；E040/W041 是启发式，命中不证明恶意，未命中不证明安全。
- **抓取口径**：文件按字节抓取但符号链接不创建（入选样本 0 个）、>2 MiB 文件占位（入选样本 0 个）；description 等指标由本报告的 YAML 子集解析器计算，findings 以 pipefit 自身解析为准。
- **快照**：2026-12-28 的仓状态与 pipefit 0.2.22；生态与工具都在变，数字会过期，建议按季度重跑并保留历次 manifest 对比。
- **许可**：各仓许可见样本表（多为 MIT；anthropics/openai/vercel-labs 三仓 GitHub 未识别出许可文件）。本报告未复制任何技能内容，仅聚合统计与公开链接。

## 数据文件

- `data/sample-manifest.json`：18 仓 commit/池大小 + 258 个候选的路径与 SKILL.md 哈希
- `data/results.json`：聚合统计 + 201 包逐包诊断码/指标（无技能文本）
- `scripts/collect.py`、`scripts/analyze.py`：抓取与分析脚本
