# 版本与兼容策略 / Versioning and compatibility policy

- 只有真正影响用户的功能或修复才增加版本号；不刷版本、不空提交。
- 源码标签、GitHub Release、Action 默认版本、README 示例、server.json、
  桌面 App 版本必须同版发布，发布前逐项核对。
- 退出码冻结：0 通过 / 1 有问题或门禁未过 / 2 用法错误 /
  3 内部或环境失败。改语义视为破坏性变更，须在 CHANGELOG 明说。
- JSON 字段只增不改名、不删；新字段为可选，旧消费者可忽略。
  记录格式（`pipefit-host-run/1`、`pipefit-skill-tests/1`、skill.lock）
  加可选键不升大版本，但旧版严格解析可能拒绝新键——用同版或更新版读取；
  删键或改语义才升格式版本并双读一个周期。
- 命令与参数只增不改；废弃先在帮助与 CHANGELOG 标注，至少保留一个小版本周期。
- 每个 Release：macOS / Windows / Linux 预编译包 + 桌面安装包同页，
  `SHA256SUMS.txt` 覆盖全部资产，SBOM（CLI 范围，零依赖，如实标注），
  GitHub 构建证明（attestation）。每个平台包在 CI 里解压安装冒烟
  （`--version` 与真实子命令）后才上传。
- 静态分数不是安全认证；模拟触发率不是实测触发率。文档与报告永远分开标注。

---

English: versions bump only for user-visible changes; tag, Release,
Action default, README examples, server.json and desktop app ship in
lockstep. Exit codes are frozen (0/1/2/3). JSON fields are additive only.
Record formats add optional keys without a major bump (older strict
parsers may reject new keys; read with the same or newer version);
removing keys or changing semantics bumps the format version with dual-read.
Commands/flags are additive; deprecations are announced and kept for at
least one minor cycle. Every release ships macOS/Windows/Linux packages
plus desktop installers on one page with SHA256SUMS, an honestly-scoped
SBOM, and build attestations; each archive is extract-and-smoke-tested in
CI before upload. A static score is not a security certification, and a
simulated trigger rate is not a measured one.
