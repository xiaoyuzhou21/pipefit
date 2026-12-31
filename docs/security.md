# 安全与信任 / Safety & trust

## Safety & trust

Probing someone else's binary should be boring. pipefit is deliberately
conservative — here is exactly what it does and does not do.

**Network, uploads, telemetry: none by default.** pipefit itself makes
no network connections, uploads nothing, and has no telemetry,
analytics, or crash reporting. The one exception is explicit
`skill test --host-exec`, which runs your locally installed,
logged-in Claude Code/Codex host per test case — the host itself may
use the network and spend model quota; pipefit adds no traffic of
its own. It is a single binary with zero external dependencies, so
there is no HTTP client in it to phone home with. The only network
traffic in the whole install story is you (or `install.sh` /
`install.ps1`) downloading the release from GitHub; reports, `--json`
output, and badges are local files/stdout under your control.

**Execution: allowlisted probes only.** Probing runs `--help`
(fallback `-h`), `--version` (fallback `-V`), and one deliberately
invalid flag (`--pipefit-invalid-flag-xyz`) — never your tool's real
subcommands, never file paths or user data as arguments. Probes run
with stdin closed, stdout/stderr piped, a hard 3-second timeout per
probe (overruns are killed and reported as evidence), captured output
capped (default 256 KiB per stream), an isolated scratch working
directory, and a pager-neutral environment (`PAGER`/`GIT_PAGER`/
`MANPAGER` set to `cat`, `EDITOR`/`VISUAL` to `false`) so a tool that
pages its help can't hang the probe. Color settings are deliberately
left alone: whether a tool emits ANSI codes into a pipe is exactly
what the `no-ansi` check measures.

Two explicit exceptions: `skill test --host-exec <host>` drives your
local host CLI per case in a fresh isolated temp workspace per
case/attempt (project-local
skill install, closed stdin, per-case timeout with process-tree
kill (process group on Unix, `taskkill /T` on Windows), capped output; Codex read-only sandbox, Claude Code with no
permission bypass). It never runs without the flag. And
`pipefit describe mcp --probe` spawns the MCP
server command *from your own config* and sends it `initialize` +
`tools/list` to measure the real tool-definition bill. That only ever
happens behind the explicit `--probe` flag — by default `describe`
never executes configured commands, and remote (URL) servers are
never probed. The probed server runs in its own process group and
the whole tree is killed when the probe ends (a launcher such as
`npx` must not leave the real server running as an orphan), and
one JSON-RPC line is capped at 8 MiB so a server streaming an
endless line cannot grow pipefit's memory without bound.

**File modification: read-only unless you ask for a write.**
`probe`, `skill validate`, `skill verify`, and `describe` do not
modify your files (probe scratch directories under the system temp
dir are created and removed). Writes happen only where you name them:
`skill fix` is a dry-run diff by default and writes `SKILL.md` only
with `--apply` (via a same-directory temp file + rename, refusing a
symlinked `SKILL.md`); `skill pack --out`, `badge --out`, `--badge`,
and `--endpoint` write exactly the output file you specified.

**Threat model.** pipefit assumes the probed binary, the skill
folder, and MCP configs may be untrusted — but a probe is still real
code running with your privileges. A malicious binary can do anything
in its `--help`; pipefit limits *what it asks for*, it does not
sandbox what the target does. Only probe binaries you trust, ideally
in CI, a container, or a VM. Likewise, skill validation is a lint over
known dangerous patterns, not a safety proof, and a pack's
`MANIFEST.sha256` proves integrity, not trustworthiness. Probe
evidence quotes whatever the target printed — glance at a report
before sharing it publicly.

**Known limitations.** On Unix each probe runs in its own process
group and pipefit kills that group on timeout, but a grandchild that
calls `setsid` (or otherwise leaves the group) escapes that kill:
pipefit still returns within its bounded timeout instead of hanging,
but such a detached process may keep running afterwards. On Windows
the timeout kill is `taskkill /T`, which needs the leader alive to
enumerate descendants, so grandchildren orphaned by an already-exited
leader can likewise escape it. `--host-isolated-home` redirects
`HOME`, Windows `USERPROFILE`/`APPDATA`/`LOCALAPPDATA`, and the
`XDG_*_HOME` directories into the temp home, but it cannot
isolate credential stores outside the environment (e.g. the
macOS Keychain). Scores and
lint findings are heuristics with evidence attached, not verdicts.

**Release integrity — checksums yes, signatures no.** Every release
ships `SHA256SUMS.txt` covering all assets on the page; verify before
installing (`sha256sum -c SHA256SUMS.txt`, macOS:
`shasum -a 256 -c SHA256SUMS.txt`). `install.sh` / `install.ps1`
verify the checksum automatically and refuse to install on mismatch.
Plainly stated: builds are **not code-signed** — no Apple Developer
ID signature or notarization for the macOS app (ad-hoc signature
only), no Windows Authenticode signature, and `SHA256SUMS.txt` itself
carries no GPG/cosign signature. A checksum proves the file you got
matches the release page; it does not independently prove who
published it. If that bar is too low, build from source
(`cargo install pipefit` or clone and `cargo build --release`).

**Reporting a security issue.** Please report privately via GitHub
Private Vulnerability Reporting — see [SECURITY.md](../SECURITY.md) —
instead of opening a public issue.

If even the allowlisted probes are too much for a particular binary,
don't probe it — pipefit is a measuring tool, not a sandbox, and it
makes no claims about what a binary does outside the probes above.


---

## 安全边界与信任

探测别人的二进制应该无聊且可预期。pipefit 刻意保守——下面说清它
到底做什么、不做什么。

**联网、上报、遥测：默认都没有。** pipefit 本身不发起任何网络
连接、不上传任何东西，没有遥测、统计或崩溃上报。唯一例外是显式
`skill test --host-exec` 调用你本机已登录的 Claude Code/Codex
逐条跑用例——宿主自身可能联网并消耗模型额度，pipefit 不另加流量。它是零外部依赖的单
二进制，里面根本没有能「打电话回家」的 HTTP 客户端。整个安装过程
里唯一的网络流量，是你（或 `install.sh` / `install.ps1`）从 GitHub
下载 Release；报告、`--json` 输出和徽章都是你自己掌控的本地文件/
stdout。

**执行：只跑白名单探测。** 探测只运行 `--help`（回退 `-h`）、
`--version`（回退 `-V`）和一个故意写错的开关
（`--pipefit-invalid-flag-xyz`）——绝不运行被测工具的真实子命令，
绝不把文件路径或用户数据当参数传进去。探测时 stdin 关闭、stdout/
stderr 走管道、每个探针 3 秒硬超时（超时的进程会被杀掉，超时本身
作为判定依据报告）、捕获输出有上限（默认每流 256 KiB）、工作目录
是隔离的临时目录、分页器环境被中和（`PAGER`/`GIT_PAGER`/`MANPAGER`
设为 `cat`，`EDITOR`/`VISUAL` 设为 `false`），给帮助走分页器的工具
不会挂住探测。颜色设置刻意不动：工具往管道里打不打 ANSI 码，正是
`no-ansi` 检查要测的。

两个明说的例外：`skill test --host-exec <宿主>` 在每条用例/每次
重复全新的隔离临时工作区调用本机宿主逐条跑用例（skill 项目本地安装、stdin 关闭、单条超时
杀进程树（Unix 杀进程组、Windows 用 `taskkill /T`）、输出有上限；Codex 只读沙箱、Claude Code 无权限绕过），
不加该参数绝不运行；以及 `pipefit describe mcp --probe` 会启动*你自己配置里*
的 MCP server 命令，向它发送 `initialize` + `tools/list` 来实测工具
定义账单。这只在你显式加 `--probe` 时发生——默认情况下 `describe`
绝不执行配置里的命令，远程（URL）server 也从不探测。被探测的
server 在自己的进程组里运行，探测结束时整棵进程树被杀掉（`npx`
这类启动器不许把真正的 server 留成孤儿继续跑），单行 JSON-RPC
上限 8 MiB，server 无限刷一行也撑不爆 pipefit 的内存。

**改文件：不点名就不写。** `probe`、`skill validate`、
`skill verify`、`describe` 都不修改你的文件（探测用的系统临时目录
会创建并清理）。写盘只发生在你点名的地方：`skill fix` 默认是
dry-run diff，加 `--apply` 才写 `SKILL.md`（同目录临时文件 + rename，
且拒绝符号链接的 `SKILL.md`）；`skill pack --out`、`badge --out`、
`--badge`、`--endpoint` 只写你指定的那个输出文件。

**威胁模型。** pipefit 假设被测二进制、skill 文件夹和 MCP 配置都
可能不可信——但探测终究是真代码以你的权限运行。恶意二进制在
`--help` 里什么都能做；pipefit 限制的是*它要求对方做什么*，不沙箱
对方实际做什么。只探测你信任的二进制，最好在 CI、容器或虚拟机里。
同理，skill 校验是对已知危险模式的 lint，不是安全证明；打包的
`MANIFEST.sha256` 证明完整性，不证明可信。探测证据会引用被测工具
打印的原文——公开分享报告前先扫一眼。

**已知限制。** Unix 上每个探针在独立进程组中运行，超时时 pipefit
会杀掉整个进程组；但孙进程若调用 `setsid`（或以其他方式脱离进程
组），就能逃过这次清理：pipefit 仍会在有界超时内返回、不会挂死，
但脱组进程可能在 pipefit 返回后继续残留运行。Windows 上超时清理用
`taskkill /T`，需要 leader 还活着才能枚举子孙进程；leader 已退出后
被孤儿化的孙进程同样可能逃过清理。分数和 lint 结论都是
附判定依据的启发式判断，不是终审裁决。

**发布完整性——有校验和，没有签名。** 每个 Release 都附
`SHA256SUMS.txt`，覆盖该页全部文件；安装前先校验
（`sha256sum -c SHA256SUMS.txt`，macOS 用
`shasum -a 256 -c SHA256SUMS.txt`）。`install.sh` / `install.ps1`
会自动校验、对不上就拒绝安装。明说：构建**没有代码签名**——macOS
App 没有 Apple Developer ID 签名与公证（只有 ad-hoc 签名），Windows
没有 Authenticode 签名，`SHA256SUMS.txt` 本身也没有 GPG/cosign
签名。校验和证明你拿到的文件与 Release 页一致，不独立证明发布者
身份。觉得这个门槛不够，就从源码构建（`cargo install pipefit`，
或克隆后 `cargo build --release`）。

**报告安全问题。** 请通过 GitHub 私有漏洞报告私下提交，见
[SECURITY.md](../SECURITY.md)，不要开公开 issue。

如果某个二进制连白名单探测都嫌多，那就别测它——pipefit 是测量
工具，不是沙箱，它不对二进制在上述探测之外的行为做任何保证。


## Release 信任链 / Release trust chain

自 v0.2.33 起，每个 Release 资产带三层可校验信息（此前版本只有
第一层）：

1. **`SHA256SUMS.txt`**：覆盖 Release 页全部文件。下载后
   `sha256sum -c SHA256SUMS.txt`（macOS `shasum -a 256 -c`）。
   校验和与程序同渠道，证明文件与发布页一致，不独立证明发布者。
2. **GitHub Artifact Attestations（构建证明）**：Release workflow
   用 `actions/attest-build-provenance` 为每个资产生成 SLSA
   provenance，绑定到本仓的 workflow 运行。下载资产后验：
   `gh attestation verify <文件> --repo xiaoyuzhou21/pipefit`。
3. **`sbom.spdx.json`**：SPDX 2.3 SBOM。范围如实限定为 pipefit
   CLI crate（零外部依赖，单包）；桌面 App 安装包内含
   Tauri/WebKit 组件，其完整依赖闭包未在此 SBOM 枚举，文件内
   comment 已明说，不冒充全覆盖。

仍未做：macOS/Windows 代码签名（无证书），App 首次打开需右键
打开 / SmartScreen 放行。GitHub Action 使用者若供应链要求严，
把 `uses:` 固定到完整 commit SHA 而非版本标签；Action 本身
下载二进制时已校验 SHA256。

From v0.2.33, each release asset carries three verifiable layers
(earlier releases have only the first):

1. **`SHA256SUMS.txt`** covering every file on the release page.
   It proves the file matches the release page, not independently
   who published it.
2. **GitHub Artifact Attestations**: the release workflow attests
   SLSA provenance for every asset, bound to this repo's workflow
   run. Verify a download with
   `gh attestation verify <file> --repo xiaoyuzhou21/pipefit`.
3. **`sbom.spdx.json`**: SPDX 2.3 SBOM, honestly scoped to the
   pipefit CLI crate (zero external dependencies, one package).
   Desktop installers bundle Tauri/WebKit components whose full
   closure is not enumerated; the SBOM comment says so.

Still not done: macOS/Windows code signing (no certificate).
Strict Action users should pin `uses:` to a full commit SHA
instead of a version tag; the Action itself verifies the binary's
SHA256 on download.
