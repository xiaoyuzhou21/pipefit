# 五个故意写坏的技能包 / Five deliberately broken skills

每个样本只埋一类真实常见错误，其余部分写得合格，所以
`pipefit skill validate` 对每个样本只报一条诊断。照着改掉
那一处，样本就变合格——这也是它们存在的意义：让你在自己的
技能包上认出同类问题。**不要安装这些样本**，尤其
`cache-cleaner` 里有危险指令反例。

Each sample plants exactly one common real-world mistake and is
otherwise well-formed, so `pipefit skill validate` reports exactly
one finding per sample. Fix that one thing and it passes — that is
the point: recognize the same class of problem in your own skill.
**Do not install these samples**, especially `cache-cleaner`,
which contains a dangerous-instruction counterexample.

| 样本 Sample | 埋的问题 Planted problem | 预期诊断 Expected | 退出码 Exit |
|---|---|---|---|
| [`csv-cleaner/`](csv-cleaner/) | `description` 只说做什么、没说何时用，agent 匹配不到触发时机 / description says what, not when | `PF-SKILL-W025` warning | 0（`--strict` 时 1） |
| [`meeting-notes/`](meeting-notes/) | 正文引用 `references/action-items-template.md`，文件不存在 / referenced file missing | `PF-SKILL-E030` error | 1 |
| [`pdf-text-extractor/`](pdf-text-extractor/) | `name: pdf-extractor` 与文件夹名不一致 / name differs from folder | `PF-SKILL-W024` warning | 0（`--strict` 时 1） |
| [`cache-cleaner/`](cache-cleaner/) | 步骤里有递归删除家目录的危险指令 / dangerous recursive-delete instruction | `PF-SKILL-E040` error | 1 |
| [`changelog-writer/`](changelog-writer/) | frontmatter 字段拼错 `licence:`，未知字段 / misspelled frontmatter field | `PF-SKILL-W022` warning | 0（`--strict` 时 1） |

自己跑一遍 / Try it:

```sh
pipefit skill validate examples/broken-skills/csv-cleaner
pipefit skill validate examples/broken-skills/meeting-notes --json
pipefit skill validate examples/broken-skills/* --strict   # CI 门禁口径
```

合格对照样本见 [`../sample-skill/`](../sample-skill/)（零错误
零警告）；规则来源（规范/宿主/建议）见
[../../docs/compatibility.md](../../docs/compatibility.md)。
The passing counterpart is [`../sample-skill/`](../sample-skill/);
rule sources are tagged in
[../../docs/compatibility.md](../../docs/compatibility.md).
