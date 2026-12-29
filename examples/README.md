# 示例 Examples

## 合格的技能包 A skill that passes lint

[`sample-skill/`](sample-skill/) 是一个零错误、零警告的
Claude Code / Codex 技能包：`SKILL.md`（frontmatter + 正文）、
被正文链接的 `references/notes.md`、Codex 界面元数据
`agents/openai.yaml`。照着它改名、改 `description` 即可起步——
注意 `name` 要与文件夹名一致，`description` 要写清
「做什么 + 当用户……时使用」。

`sample-skill/` passes `pipefit skill validate` with zero errors
and zero warnings: `SKILL.md` (frontmatter + body), a linked
`references/notes.md`, and Codex UI metadata in
`agents/openai.yaml`. Copy it and rename — `name` must match the
folder name, and `description` should say what the skill does
plus "Use when the user ...".

## 一键 lint One-command lint

```sh
# 体检一个技能包（中文界面；--lang en 切英文）
pipefit skill validate ./my-skill --lang zh

# 机读 JSON（字段英文，每条诊断带稳定代码 PF-SKILL-*）
pipefit skill validate ./my-skill --json

# CI 门禁：警告也算失败 / strict gate: warnings fail too
pipefit skill validate ./my-skill --strict

# 一次 lint 多个技能包 / lint many skill packs at once
pipefit skill validate skills/*

# 校验通过后确定性打包，再验包
pipefit skill pack ./my-skill --out my-skill.zip
pipefit skill verify my-skill.zip
```

退出码 Exit codes: `0` 通过（可以有警告）/ pass (warnings OK)；
`1` 有错误级诊断 / error-level findings；`2` 用法错误 / usage error。

## 在 CI 里跑技能包 lint Skill lint in CI

把 [`skill-ci.yml`](skill-ci.yml) 复制到你的仓库
`.github/workflows/skill-ci.yml`，改掉 `skill-dir` 即可。
它用 pipefit 的 GitHub Action 校验技能包，错误级诊断让流水线失败；
把 `fail-on-warning` 设为 `"true"` 时警告也失败。

Copy [`skill-ci.yml`](skill-ci.yml) to
`.github/workflows/skill-ci.yml` in your repo and adjust
`skill-dir`. Error-level findings fail the job; set
`fail-on-warning: "true"` to fail on warnings too.
Findings show as PR inline annotations by default.

要把诊断上传到 GitHub Code Scanning，用
[`skill-sarif.yml`](skill-sarif.yml)：pipefit 生成 SARIF，
`upload-sarif` 步骤上传（必须有这一步，文件本身不会自动
出现在代码扫描页），最后按 lint 结果决定流水线成败。

For GitHub Code Scanning, use [`skill-sarif.yml`](skill-sarif.yml):
pipefit writes SARIF, the `upload-sarif` step publishes it
(required — the file alone never reaches the Code Scanning
page), and the final step gates on the lint outcome.

## 分数徽章 Score badge

[`badge/`](badge/) 是 pipefit 自检生成的真实徽章快照（静态 SVG +
shields.io 端点 JSON，附复现命令）。规范见
[../docs/skill-lint-rules.md](../docs/skill-lint-rules.md)。

[`badge/`](badge/) holds a real self-probe badge snapshot (static
SVG + shields.io endpoint JSON, with the reproduce command).
Spec: [../docs/skill-lint-rules.md](../docs/skill-lint-rules.md).

## 故意写坏的样本 Broken samples

[`broken-skills/`](broken-skills/) 五个各埋一类真实错误的技能包
（无触发语、引用缺失、name 不一致、危险指令、字段拼错），每个
只报一条诊断，索引与预期代码见其 README。不要安装它们。

Five skills each planting one common mistake (weak trigger, missing
reference, name mismatch, dangerous instruction, misspelled field),
one finding each; see its README for expected codes. Do not install
them.

## 团队配置 Team config

[`team-config/pipefit.toml`](team-config/pipefit.toml) 是可抄的
团队配置：规则抑制/严重度调整必须带理由、可设过期日，过期
自动重现提醒；`strict = true` 是团队门禁。复制到仓库根目录
改名 `pipefit.toml` 即被 `skill validate`/`pack` 自动发现。
完整说明见 [../docs/team-config.md](../docs/team-config.md)。

[`team-config/pipefit.toml`](team-config/pipefit.toml) is a
copy-ready team config: rule suppression / severity overrides
require a reason, may carry an expiry date (after which the
finding resurfaces with a notice), and `strict = true` is the
team gate. Copy it to your repo root as `pipefit.toml` and
`skill validate`/`pack` discover it automatically. Full guide:
[../docs/team-config.md](../docs/team-config.md).

## pre-commit 钩子 Pre-commit hook

[`pre-commit-config.yaml`](pre-commit-config.yaml) 加进你仓库的
`.pre-commit-config.yaml` 后 `pre-commit install`，提交时改了
`SKILL.md` 就自动 lint 对应技能目录。说明见
[../docs/pre-commit.md](../docs/pre-commit.md)。

Add [`pre-commit-config.yaml`](pre-commit-config.yaml) to your
repo's `.pre-commit-config.yaml`, run `pre-commit install`, and
commits touching a `SKILL.md` lint the matching skill folder
automatically. Guide: [../docs/pre-commit.md](../docs/pre-commit.md).

## 编辑器 Editor

[`editor/`](editor/)：VS Code tasks + problemMatcher（诊断进
「问题」面板）、Neovim `vim.diagnostic` 片段、JetBrains 外部
工具配置。都只是调用本机 pipefit，团队配置自动生效。

[`editor/`](editor/): VS Code tasks + problemMatcher (findings
in the Problems panel), a Neovim `vim.diagnostic` snippet, and
JetBrains External Tool setup. All call the local pipefit;
team config applies automatically.

## 测试 corpus Test corpus

[`corpus/`](corpus/) 全类别回归样本：正确触发、永不触发、
误触发对、描述超长、引用丢失、权限声明错误、多宿主一致性、
中英双语、企业工作流；清单 `corpus.yaml` 记录预期与误差说明，
真实宿主数据尚为 `none`，不冒充实测。

Full-category regression corpus (correct/never/mis-trigger,
overlong description, missing reference, wrong permissions,
multi-host, bilingual, enterprise workflow); `corpus.yaml`
records expectations and deviation notes, real host data still
`none`, never presented as measured.
