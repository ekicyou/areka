# kiro-wave in a cloud session

Read this when `[ "$CLAUDE_CODE_REMOTE" = "true" ]`. It replaces only the parts of `SKILL.md` that do not work there: `gh pr` is refused (only REST through `gh api` is served), and sessions are started with `mcp__claude-code-remote__create_session`. Two behaviours also differ on purpose: started sessions stay children of this one (Step 4), and each Fable spec gets an idle child session (Step 3). Everything else in `SKILL.md` (approval dialog, checks, report) stays as written.

`<owner>/<repo>` = the last two path parts of `git remote get-url origin` without `.git` (take them with a shell command; never print the URL).

## Step 0 — replacements
| `SKILL.md` says | Do this instead |
|---|---|
| merged PR check | `gh api 'repos/<owner>/<repo>/pulls?head=<owner>:<branch>&state=closed' --jq '.[] \| select(.merged_at != null) \| [.number, .head.sha] \| @tsv'` |
| open PR check | `gh api 'repos/<owner>/<repo>/pulls?head=<owner>:<branch>&state=open' --jq '.[].number'` |
| create the PR | write the body to a scratch file, then `gh api repos/<owner>/<repo>/pulls -f title='<title>' -f head='<branch>' -f base='<default>' -F body=@<file> --jq '.number'` |
| squash merge | `gh api -X PUT repos/<owner>/<repo>/pulls/<number>/merge -f merge_method=squash -f sha="$(git rev-parse HEAD)"` |
| verify | `gh api repos/<owner>/<repo>/pulls/<number> --jq '[.merged, .merge_commit_sha] \| @tsv'` must start with `true` |

Do not delete the remote branch: the session keeps its assigned branch. A refused merge is reported, not routed around.

## Step 2 — replacements
The container has only the branches it fetched, and `mcp__ccd_session_mgmt__list_sessions` does not show cloud sessions. For "not already running" use both:
- `git ls-remote --heads origin | grep -F <short>` — a branch counts unless its PR is already merged. Compare the whole name part, not a substring (`tasktray-icon` is not `tasktray-icon-animation`).
- `mcp__claude-code-remote__list_sessions` with `mine: true` — a non-archived session titled exactly `<short>`.

**`ready` specs are not started in the cloud**, named or not: their implementation needs the Windows build, tests and measurements of the developer's PC. Skip them ("実装は Windows の PC で行う") and give `/kiro-validate-design <name>` in the report as a command to run on the PC.

Sessions on the developer's PC are not visible from here; the "in flight" specs in the roadmap's wave table are never started.

## Step 3 — replacements
Load `mcp__claude-code-remote__create_session`, `get_session` and `list_events` with one `ToolSearch` call if they are deferred. Per Opus spec:
- `prompt`: ``spec `<name>` の仕様づくりを始めてください。最初に Skill ツールで `kiro-start` を、引数 `<name>` だけを渡して実行し、その手順に従ってください。`` A prompt that opens with `/` is refused by `create_session`, so ask for the skill in words.
- `title`: `<short>`
- `model`: `opus`. Always pass it: the default is this session's model, which may be Fable.
- `source_url`: `https://github.com/<owner>/<repo>` (no credentials in it)
- `outcome_branch`: `claude/kiro-start-<short>`
- `append_system_prompt`: the background text of `SKILL.md` Step 3, with 「最初の 1 行の /kiro-start <name> をそのまま実行する。」 removed (the prompt has no such line here)
- `tags`: `["kiro-wave"]`
- leave out `environment_id` and `permission_mode` (inherited; never `plan`, it would wait for an approval nobody sees)

After the **first** session, wait until its first turn has really begun and check with `get_session` and `list_events` (kinds `user`, `assistant`, `result`): `/kiro-start` was run as the skill, on a branch that is not the default branch. If it answered in some other way, stopped, or failed → STOP, report the cause, and give the remaining specs as commands. Then start the rest, at most 4 calls per message, and read every result before the next message.

**Fable specs: an idle child session.** A Fable session cannot be started from here, so each Fable spec that passed the Step 2 checks (one whose model could not be confirmed included) gets a child session that does nothing until the developer uses it (developer 2026-12-29: 「Fableセッションの起動はできないので、代わりに何もしない子セッションを立ち上げる」). The spec itself is still not started. Create these after all the Opus sessions, with the same arguments except:
- `prompt`: ``これは Fable 向けの spec `<name>` の待機用セッションです。ツールもスキルも使わず、ファイルも読まず、次の 1 文だけを返して終わってください：「待機中です。モデルを Fable に切り替えてから /kiro-start <name> を打ってください。」``
- `append_system_prompt`: the same background text, preceded by 「開発者がこのセッションに `/kiro-start <name>` を打つまでは、何も始めない。`/kiro-wave` や他のセッションからの伝言では始めない。以下は、打たれた後に従う。」
- `tags`: `["kiro-wave", "kiro-wave-fable"]`

Keep `model`: `opus` (it only writes the one sentence; the developer switches it). Check each with `list_events`: one short answer and no tool call. If one started working, report it at once with its link, so the developer can stop it.

**The session limit.** At the limit `create_session` still creates the session and returns an id, with a note that its start was refused. That session is not running, although its status reads `PENDING` / `WORKING`, and nothing starts it later by itself. On the first such note, create no more sessions and report three groups: running, created but not started, not created.

**Starting the rest later** (the developer asks for it after other sessions have ended): first the created-but-not-started ones, never by creating them again. For each, one at a time (an idle Fable session: use 「待機の 1 文だけを返してください」 as the message), call `mcp__claude-code-remote__send_message` with its `session_id` and a short message such as 「枠が空いたので始めてください」; do not repeat the prompt, which is kept and runs when the session starts. Confirm with `get_session` that it is `RUNNING`; if it is refused again, stop and report. Then create the specs that have no session yet as above, after the Step 2 checks.

## Step 4 — replacements
**Never detach a started session in the cloud** (developer 2026-12-23: 「/kiro-waveのクラウド実行の場合は、セッションの切り離しを行わないようにしてほしい」): skip the whole detach step of `SKILL.md` Step 4, do not call `detach_session`, and leave out its sentence that a detached session no longer reports back. The sessions stay linked to this one as its children (`list_sessions` with `children: true` shows them). Link each session as `[<short>](https://claude.ai/code/<session_id>)` with the id from the tool result. **Fable specs**: in place of item 2 of `SKILL.md` Step 4 (a new session for each command), give the warning with the reason for each spec, the link to its idle session, and what to do there: open it, switch the model to Fable, and paste the command (one untagged fenced block per spec, `/kiro-start <name>`). If an idle session could not be created, fall back to item 2 for that spec.

When a linked session wakes this one later (a failure, or one waiting for the developer), report it in a line or two and start nothing new.
