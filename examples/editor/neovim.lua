-- pipefit 技能包 lint（Neovim ≥ 0.7）
-- 用法：把本文件放进你的配置（如 lua/pipefit.lua 并 require），
-- 然后 :PipefitLint skills/my-skill（可多个目录，空格分隔；
-- 不带参数时 lint 当前文件所在的技能目录，即向上找 SKILL.md）。
-- 诊断进 vim.diagnostic（:lua vim.diagnostic.open_float() 看详情）；
-- 被团队配置抑制的诊断以 HINT 显示并带理由；配置过期/失效提醒
-- 通过 vim.notify 弹出。前提：pipefit 在 PATH 上。
--
-- pipefit skill lint for Neovim >= 0.7.
-- Drop this into your config (e.g. lua/pipefit.lua + require),
-- then :PipefitLint skills/my-skill (several dirs allowed;
-- no argument lints the skill folder containing the current
-- file). Findings go to vim.diagnostic; team-config-suppressed
-- findings show as HINT with the reason; config expiry/stale
-- notices pop up via vim.notify. Requires pipefit on PATH.

local M = {}

local ns = vim.api.nvim_create_namespace("pipefit")

local severity = {
  error = vim.diagnostic.severity.ERROR,
  warning = vim.diagnostic.severity.WARN,
  info = vim.diagnostic.severity.INFO,
}

local function skill_dir_of_current_file()
  local dir = vim.fn.expand("%:p:h")
  while dir ~= "/" and dir ~= "" do
    if vim.fn.filereadable(dir .. "/SKILL.md") == 1 then
      return dir
    end
    dir = vim.fn.fnamemodify(dir, ":h")
  end
  return nil
end

local function apply_report(report)
  -- 单目录是对象，多目录是 results[] 信封 / single dir is an
  -- object, many dirs wrap in a results[] envelope.
  local results = report.results or { report }
  local by_buf = {}
  local function add(bufnr, diag)
    by_buf[bufnr] = by_buf[bufnr] or {}
    table.insert(by_buf[bufnr], diag)
  end
  for _, result in ipairs(results) do
    for _, f in ipairs(result.findings or {}) do
      local path = result.skill_dir .. "/" .. f.file
      local bufnr = vim.fn.bufadd(path)
      -- 行号尽力从消息里取（line N / 第 N 行），取不到记第 1 行。
      -- Best-effort line from the message; 1 when file-level.
      local lnum = tonumber(f.message:match("line (%d+)"))
        or tonumber(f.message_zh:match("第 (%d+) 行"))
        or 1
      local text = string.format("[%s] %s", f.code, f.message)
      local sev = severity[f.severity] or vim.diagnostic.severity.INFO
      if f.suppressed then
        sev = vim.diagnostic.severity.HINT
        text = text .. " (suppressed by team config: " .. (f.config_reason or "") .. ")"
      end
      add(bufnr, {
        lnum = lnum - 1,
        col = 0,
        severity = sev,
        source = "pipefit",
        code = f.code,
        message = text,
      })
    end
    local notices = (result.config and result.config.notices) or {}
    for _, n in ipairs(notices) do
      vim.notify(n.message, vim.log.levels.WARN, { title = "pipefit team config" })
    end
  end
  for _, n in ipairs(report.notices or {}) do
    vim.notify(n.message, vim.log.levels.WARN, { title = "pipefit team config" })
  end
  -- 先清掉旧诊断再写入，避免已修好的问题残留。
  -- Clear stale diagnostics before writing the fresh set.
  for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
    vim.diagnostic.reset(ns, bufnr)
  end
  for bufnr, diags in pairs(by_buf) do
    vim.diagnostic.set(ns, bufnr, diags)
  end
end

function M.lint(dirs)
  if not dirs or #dirs == 0 then
    local dir = skill_dir_of_current_file()
    if not dir then
      vim.notify("pipefit: no SKILL.md above the current file", vim.log.levels.ERROR)
      return
    end
    dirs = { dir }
  end
  local cmd = { "pipefit", "skill", "validate" }
  vim.list_extend(cmd, dirs)
  table.insert(cmd, "--json")
  local chunks = {}
  vim.fn.jobstart(cmd, {
    stdout_buffered = true,
    on_stdout = function(_, data)
      chunks = data
    end,
    on_exit = function(_, code)
      -- 退出码 0 通过 / 1 有错误级诊断，两种都有 JSON 报告；
      -- 2 是用法或配置错误，报告在 stderr。
      -- Exit 0 pass / 1 error findings, both carry a JSON
      -- report; 2 is usage/config error (see stderr).
      if code ~= 0 and code ~= 1 then
        vim.notify("pipefit exited " .. code .. " (usage/config error)", vim.log.levels.ERROR)
        return
      end
      local ok, report = pcall(vim.json.decode, table.concat(chunks, "\n"))
      if not ok then
        vim.notify("pipefit: could not parse JSON report", vim.log.levels.ERROR)
        return
      end
      apply_report(report)
    end,
  })
end

vim.api.nvim_create_user_command("PipefitLint", function(opts)
  M.lint(opts.fargs)
end, { nargs = "*", complete = "dir", desc = "Lint skill folder(s) with pipefit" })

return M
