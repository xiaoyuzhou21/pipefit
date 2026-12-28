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

格式规范见 [docs/skill-compat.md](../../docs/skill-compat.md)。
