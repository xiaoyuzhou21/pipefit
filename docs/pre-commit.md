# pre-commit：技能包 lint / Skill lint as a pre-commit hook

中文在前，English below.

## 中文

提交前自动体检变更的技能包：`SKILL.md` 一改，pipefit 就校验
frontmatter、引用文件与触发描述，错误级诊断让提交失败——不用等 CI，
更不用等宿主静默失效。

前提：PATH 上有 pipefit（`cargo install pipefit`，或从
[Releases](https://github.com/xiaoyuzhou21/pipefit/releases) 下载预构建包）。
钩子本身只是一个小 shell 脚本，不会替你下载或安装任何东西；
pipefit 不在 PATH 时它会明确报错（退出码 2），不会假装通过。

把下面这段加进你仓库的 `.pre-commit-config.yaml`（`rev` 换成最新 tag）：

```yaml
repos:
  - repo: https://github.com/xiaoyuzhou21/pipefit
    rev: v0.2.66
    hooks:
      - id: pipefit-skill-lint
        # args: [--strict, --lang, zh]  # 可选：警告也失败 / 中文报告
```

然后 `pre-commit install`。之后每次提交只要动了任何 `SKILL.md`，
钩子就把文件映射回它所在的技能目录、去重后逐个
`pipefit skill validate <目录>`；退出码透传（0 通过 / 1 有错误级诊断 / 2 用法或环境问题）。

注意：钩子只盯 `SKILL.md` 的变更；只改 `references/` 不会触发。
想全量检查时手动跑 `pre-commit run --all-files` 或
`pipefit skill validate skills/*`。

CI 里同款门禁见 [`examples/skill-ci.yml`](../examples/skill-ci.yml)
（GitHub Action 的 `skill-dir` 模式）；GitLab 等模板在
[guardvet 守验的 CI 模板包](https://github.com/xiaoyuzhou21/guardvet/tree/main/examples/ci)。

## English

Lint changed skill packs before they are committed: whenever a
`SKILL.md` changes, pipefit validates frontmatter, referenced files
and trigger wording, and error-level findings fail the commit — no
waiting for CI, and no silent host-side failure later.

Requires `pipefit` on PATH (`cargo install pipefit`, or a prebuilt
binary from [Releases](https://github.com/xiaoyuzhou21/pipefit/releases)).
The hook is a small shell script; it downloads and installs nothing.
If pipefit is missing it fails loudly with exit code 2 instead of
pretending to pass.

Add this to your `.pre-commit-config.yaml` (use the latest tag for `rev`):

```yaml
repos:
  - repo: https://github.com/xiaoyuzhou21/pipefit
    rev: v0.2.66
    hooks:
      - id: pipefit-skill-lint
        # args: [--strict, --lang, en]  # optional: warnings fail too
```

Then `pre-commit install`. On each commit touching a `SKILL.md`, the
hook maps files back to their skill folders, de-duplicates, and runs
`pipefit skill validate <folder>` per folder, passing the exit code
through (0 pass / 1 error-level findings / 2 usage or environment).

Note: only `SKILL.md` changes trigger the hook; editing only
`references/` does not. For a full sweep run
`pre-commit run --all-files` or `pipefit skill validate skills/*`.

Same gate in CI: [`examples/skill-ci.yml`](../examples/skill-ci.yml)
(GitHub Action `skill-dir` mode); GitLab and combined templates live
in [guardvet's CI template pack](https://github.com/xiaoyuzhou21/guardvet/tree/main/examples/ci).
