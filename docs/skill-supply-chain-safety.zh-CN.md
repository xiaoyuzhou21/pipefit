# Skill 投毒与供应链安全：安装前怎么审计 Agent 技能包

🌐 简体中文 | [English](skill-supply-chain-safety.md)

技能包不只是文档。一份 `SKILL.md` 可以指示 Agent 执行命令、读取
文件、调用工具；昨天过审的技能，明天也可能被换芯或改动。排行榜
名次、安装量、安全绿标，都不能证明你即将安装的这一份就是被审过
的那一份。

这篇是给 Claude Code / Codex / Agent Skills 技能包的安装前安全
审计流程，用 pipefit 的离线检查完成。它是纵深防御，不是保证：
pipefit 不是杀毒软件，也无法证明某个技能绝对安全。

## 1. 锁定你审过的那一份

- 从具体仓库**和具体 commit** 安装，不要装浮动分支或形近仿冒名。
  逐字核对作者与仓库名——仿冒技能名是真实存在的分发手法。
- 安装前先记录来源：

```sh
pipefit skill lock ./my-skill
pipefit skill lock --check ./my-skill   # 之后复查：有漂移就报错
```

`skill.lock` 钉住来源仓库、commit、每个文件的 SHA-256、允许工具
与规则版本。技能在审后被改动、替换或新增文件时，`--check` 会报
漂移，而不是默默接受新内容。

## 2. 在 Agent 看到它之前先审计

```sh
pipefit skill audit ./my-skill
```

`skill audit` 是安装前门禁：严格体检（警告也失败）加
`skill.lock` 钉检查——没有 lock（W049）、偏离锁定的文件哈希/
来源/allowed-tools（E048）、lock 只钉文件没钉来源仓库/commit
（W046）。体检规则还覆盖权限与正文不一致（E044）、加载即执行
或静默执行（E045）、仿冒/来源异常（W046）、隐藏或伪装的可执行
文件与不透明编码块（W047）。这些是启发式规则，用无害合成样本
测试，不是安全证明：混淆能绕过，审计干净也不等于技能安全。

离线、只读、不联网、无遥测。检查内容包括：

- frontmatter 形状、name/description 规则与触发语；
- 缺失的引用文件、逃出技能目录的引用；
- `SKILL.md` 里的危险指令与内嵌密钥；
- 指向包外的符号链接与路径把戏；
- 上下文预算体积，避免臃肿技能悄悄挤掉你的指令。

诊断带稳定的 `PF-SKILL-*` 代码与修复建议，`--format sarif` /
`--format github` 可把同一份审计送进 CI 与 PR 注释。

## 3. 可执行部分自己读一遍

静态检查抓的是形状，不是意图。安装第三方技能前，手动读：

- 技能让 Agent 运行的每一个脚本；
- 要求 Agent 静默执行、跳过确认、向你隐藏输出的指令；
- 任何触碰凭据、浏览器数据、钱包或联网上传的内容——一个排版
  技能没有任何理由做这些。

如果声明的权限（`allowed-tools`）与正文不一致，按更宽的那个
当真；在作者解释清楚之前不要安装。

## 4. 把门禁留在 CI 里

维护技能仓库时，每次变更都跑同一份审计，让被攻陷或粗心的改动
无法未经审查落地：

```yaml
- uses: actions/checkout@v4
- uses: xiaoyuzhou21/pipefit@v0.2.48   # 严格供应链请固定完整 commit SHA
  with:
    skill-dir: ./my-skill
```

`pipefit init` 一步生成这个 workflow 以及 `skill-tests.yaml`、
pre-commit 与 `skill.lock`。

## pipefit 不做什么

- 不像杀毒软件那样扫描二进制，干净报告不是安全认证。
- 不执行技能；`--host-exec` 真实宿主回归是显式 opt-in，可能消耗
  模型额度，也不是沙箱。
- 判断不了貌似合理的指令是否怀有恶意——所以锁定来源、漂移检测
  和自己读脚本仍然重要。

另见：[安全模型](security.md)、[技能包格式](skill-pack.md)、
[宿主回归](host-regression.md)。
