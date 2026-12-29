# JetBrains IDE：外部工具 / External Tool

中文在前，English below.

## 中文

IntelliJ IDEA / WebStorm / PyCharm 等 JetBrains IDE 用「外部
工具」跑 pipefit，输出进运行窗口，`file:line` 可点击跳转
（靠 IDE 内置的控制台链接识别）。前提：pipefit 在 PATH 上。

### 方式一：界面里加（推荐，一次配置）

1. Settings → Tools → External Tools → `+`
2. Name：`pipefit skill lint`
3. Program：`pipefit`
4. Arguments：`skill validate $FileDir$ --lang zh`
   （`$FileDir$` 是当前文件所在目录；在 SKILL.md 上右键运行
   即 lint 该技能。想固定目录就写死路径，如
   `skill validate $ProjectFileDir$/skills/my-skill --lang zh`）
5. Working directory：`$ProjectFileDir$`
6. 勾选 "Synchronize files after execution" 可选；OK。

之后在 SKILL.md 上右键 → External Tools → pipefit skill lint，
或给它绑快捷键（Settings → Keymap 搜 pipefit）。

### 方式二：配置文件片段

把下面存为项目 `.idea/tools/External Tools.xml`（已有该文件
时只合并 `<tool>` 节点），重启 IDE 后同上可用。团队共享时把
它提交进仓库，全组人免配置。

```xml
<toolSet name="External Tools">
  <tool name="pipefit skill lint" showInMainMenu="true" showInEditor="true"
        showInProject="true" showInSearchPopup="true" disabled="false"
        useConsole="true" showConsoleOnStdOut="true" showConsoleOnStdErr="true"
        synchronizeAfterRun="true">
    <exec>
      <option name="COMMAND" value="pipefit" />
      <option name="PARAMETERS" value="skill validate $FileDir$ --lang zh" />
      <option name="WORKING_DIRECTORY" value="$ProjectFileDir$" />
    </exec>
  </tool>
</toolSet>
```

说明：这是手动触发的检查，不做保存时实时诊断；保存即查请
配合 pre-commit（`examples/pre-commit-config.yaml`）或 CI
门禁。团队配置 `pipefit.toml` 会被自动发现，抑制/过期提醒
同样出现在输出里。

## English

JetBrains IDEs (IntelliJ IDEA, WebStorm, PyCharm, ...) run
pipefit as an External Tool; output lands in the Run window
with clickable `file:line` console links. Requires pipefit on
PATH.

### Option 1: add it in the UI (recommended, once)

1. Settings -> Tools -> External Tools -> `+`
2. Name: `pipefit skill lint`
3. Program: `pipefit`
4. Arguments: `skill validate $FileDir$`
   (`$FileDir$` is the current file's folder; run it from
   SKILL.md to lint that skill. Pin a folder instead with
   `skill validate $ProjectFileDir$/skills/my-skill`.)
5. Working directory: `$ProjectFileDir$`
6. OK. Then right-click SKILL.md -> External Tools ->
   pipefit skill lint, or bind a shortcut (Settings -> Keymap,
   search "pipefit").

### Option 2: config file snippet

Save as `.idea/tools/External Tools.xml` in the project
(merge just the `<tool>` node if the file exists) and restart
the IDE. Commit it to share the setup with the whole team.

```xml
<toolSet name="External Tools">
  <tool name="pipefit skill lint" showInMainMenu="true" showInEditor="true"
        showInProject="true" showInSearchPopup="true" disabled="false"
        useConsole="true" showConsoleOnStdOut="true" showConsoleOnStdErr="true"
        synchronizeAfterRun="true">
    <exec>
      <option name="COMMAND" value="pipefit" />
      <option name="PARAMETERS" value="skill validate $FileDir$" />
      <option name="WORKING_DIRECTORY" value="$ProjectFileDir$" />
    </exec>
  </tool>
</toolSet>
```

Note: this is an on-demand check, not live on-save
diagnostics; pair it with pre-commit
(`examples/pre-commit-config.yaml`) or the CI gate for
save-time coverage. Team config `pipefit.toml` is discovered
automatically, including suppression and expiry notices.
