# Security policy

pipefit executes the CLI you ask it to probe (only `--help`/`-h`,
`--version`/`-V`, and one deliberately invalid flag, each with a
3-second timeout, closed stdin, capped output, and an isolated scratch
directory). It is a measuring tool, not a sandbox: only probe binaries
you trust, ideally in CI or a container.

One known limitation: on Unix each probe runs in its own process group
and pipefit kills that group on timeout, but a grandchild process that
calls `setsid` (or otherwise leaves the group) escapes that kill.
pipefit still returns within its bounded timeout instead of hanging,
but such a detached process may keep running afterwards.

Skill validation is a lint over known dangerous patterns, not a safety
proof. A pack hash proves integrity, not trustworthiness.

pipefit itself makes no network connections and has no telemetry.
The one other execution path is `pipefit describe mcp --probe`, which
spawns the MCP server command from your own config (only behind that
explicit flag; remote URL servers are never probed). Release builds
are not code-signed; verify downloads against the release's
`SHA256SUMS.txt`. See "Safety & trust" in the README for the full
picture.

## Supported versions

| Version | Supported |
|---------|-----------|
| 0.2.x   | Yes       |
| < 0.2   | No        |

## Reporting a vulnerability

Please report security issues privately through GitHub Private
Vulnerability Reporting instead of opening a public issue:

1. Go to the repository's **Security** tab:
   <https://github.com/xiaoyuzhou21/pipefit/security>
2. Choose **Report a vulnerability** (this opens a private advisory
   draft only visible to you and the maintainers):
   <https://github.com/xiaoyuzhou21/pipefit/security/advisories/new>

Include the pipefit version, the exact command, and a minimal
reproduction. We aim to acknowledge within a few days and to credit
reporters in the release notes unless they prefer otherwise.
