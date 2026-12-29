# Skill 兼容性测试示例 / Skill compatibility example

两个示例 skill（`csv-review`、`image-compress`）+ 一份中英触发
用例（`skill-tests.yaml`，含一个期望不触发的用例）+ 一个已生成
的 `csv-review/skill.lock`。

Two example skills, bilingual trigger cases (including one
expect-no-trigger case), and a generated `skill.lock`.

```sh
# 触发回归模拟（离线词法模拟，非实测宿主触发率）
# Simulated trigger regression (offline lexical sim, not a
# measured host trigger rate)
pipefit skill test examples/skill-compat/csv-review \
  examples/skill-compat/image-compress \
  --cases examples/skill-compat/skill-tests.yaml

# 锁定与漂移校验 / Lock and drift check
pipefit skill lock examples/skill-compat/csv-review \
  --cases examples/skill-compat/skill-tests.yaml
pipefit skill lock --check examples/skill-compat/csv-review \
  --cases examples/skill-compat/skill-tests.yaml
```

真实宿主实测记录模板（采集规程 + `pipefit-host-run/1` 格式，
模板本身不是数据）：[host-run.template.yaml](host-run.template.yaml)。
填好真实观测后用 `--host-run host-run.yaml` 与模拟对比偏差。

Host-run record template (collection protocol +
`pipefit-host-run/1` format; the template itself is not data):
[host-run.template.yaml](host-run.template.yaml). Fill in real
observations and compare with `--host-run host-run.yaml`.

格式规范见 [docs/skill-compat.md](../../docs/skill-compat.md)。
