# Skill 测试 corpus / Skill test corpus

全类别回归样本集：正确触发、永不触发、误触发对、描述超长、
引用丢失、权限声明错误、多宿主一致性、不同语言、企业工作流。
每个用例在 [`corpus.yaml`](corpus.yaml) 里记录提示词、预期
Skill、预期工具、预期退出码、真实宿主记录与误差说明。

A full-category regression corpus: correct trigger, never-trigger,
mis-trigger pair, overlong description, missing reference, wrong
permission declaration, multi-host consistency, different
languages, enterprise workflow. Each case in
[`corpus.yaml`](corpus.yaml) records prompt, expected skill,
expected tools, expected exit code, real host record, and
deviation notes.

> **诚实边界 / Honest boundary**：目前所有用例 `host_run: none`，
> 只有静态校验与离线模拟证据，**不是**真实宿主触发率。真实数据
> 须用 `pipefit skill test --host-exec` 在已登录宿主上实测后回填。
> `permission-mismatch` 当前查不出，是已知缺口，不是合格证明。
>
> Every case is currently `host_run: none`: static + simulated
> evidence only, **not** measured host trigger rates. Backfill
> real data via `--host-exec` on a logged-in host.
> `permission-mismatch` is currently undetected - a known gap.

## 跑一遍 / Run it

```sh
# 触发模拟（7 用例 × 双宿主）/ trigger simulation
pipefit skill test examples/corpus/skills/invoice-review \
  examples/corpus/skills/release-notes \
  examples/corpus/skills/data-export \
  examples/corpus/skills/data-import \
  examples/corpus/skills/manual-deploy \
  --cases examples/corpus/skill-tests.yaml

# 静态校验（含故意写坏的样本，退出码见 corpus.yaml）
# Static validation (planted-broken samples; exits in corpus.yaml)
pipefit skill validate examples/corpus/skills/overlong-guide   # exit 1, PF-SKILL-E025
pipefit skill validate examples/corpus/skills/missing-ref      # exit 1, PF-SKILL-E030
pipefit skill validate examples/corpus/skills/permission-mismatch # exit 0, known gap
```

样本 Skill 在 [`skills/`](skills/)，触发用例在
[`skill-tests.yaml`](skill-tests.yaml)（`pipefit-skill-tests/1`）。
不要安装故意写坏的样本。格式规范见
[docs/skill-compat.md](../../docs/skill-compat.md)，真实宿主
回归见 [docs/host-regression.md](../../docs/host-regression.md)。
