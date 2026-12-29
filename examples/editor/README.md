# 编辑器集成 Editor integration

中文在前，English below.

在编辑器里跑技能包 lint，不用切终端。三种编辑器都只是调用
本机 `pipefit` 命令行（先装好并放进 PATH），团队配置
`pipefit.toml` 自动生效，抑制与过期提醒照常出现。

| 编辑器 | 文件 | 诊断去向 |
|---|---|---|
| VS Code | [`vscode-tasks.json`](vscode-tasks.json) 复制为 `.vscode/tasks.json` | 「问题」面板，点跳文件行 |
| Neovim ≥ 0.7 | [`neovim.lua`](neovim.lua) 放进配置并 require | `vim.diagnostic`，`:PipefitLint` |
| JetBrains | [`jetbrains.md`](jetbrains.md) 外部工具 | 运行窗口，控制台链接跳转 |

这是「一键检查」，不是打字实时诊断：技能包 lint 看的是整个
文件夹（引用文件、孤儿文件、打包面），保存单文件时增量重跑
的收益小、误报面大；保存即拦请用 pre-commit
（[`../pre-commit-config.yaml`](../pre-commit-config.yaml)），
合并前拦请用 CI（[`../skill-ci.yml`](../skill-ci.yml)）。
VS Code 任务的 problemMatcher 解析的是
`--format github` 输出，所以编辑器、PR 注释、SARIF 三处
看到的是同一批诊断。

---

Run skill-pack lint from your editor without switching to a
terminal. All three setups just call the local `pipefit` CLI
(install it on PATH first); team config `pipefit.toml` applies
automatically, including suppression and expiry notices.

| Editor | File | Where findings land |
|---|---|---|
| VS Code | [`vscode-tasks.json`](vscode-tasks.json) as `.vscode/tasks.json` | Problems panel, click to jump |
| Neovim >= 0.7 | [`neovim.lua`](neovim.lua) in your config | `vim.diagnostic`, `:PipefitLint` |
| JetBrains | [`jetbrains.md`](jetbrains.md) External Tool | Run window, console links |

This is one-keystroke checking, not as-you-type diagnostics:
skill lint judges the whole folder (references, orphans, pack
surface), so re-running on every keystroke buys little and
noises a lot. For save-time blocking use pre-commit
([`../pre-commit-config.yaml`](../pre-commit-config.yaml));
for merge-time blocking use CI
([`../skill-ci.yml`](../skill-ci.yml)). The VS Code
problemMatcher parses `--format github` output, so editor,
PR annotations and SARIF all show the same findings.
