# kiro-wave in a cloud session

Read this when `[ "$CLAUDE_CODE_REMOTE" = "true" ]`. It replaces only the parts of `SKILL.md` that do not work there: `gh pr` is refused (only REST through `gh api` is served), and sessions are started with `mcp__claude-code-remote__create_session`. Everything else in `SKILL.md` (approval dialog, Fable rule, checks, report) stays as written.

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

Sessions on the developer's PC are not visible from here; the "in flight" specs in the roadmap's wave table are never started.

## Step 3 — replacements
Load `mcp__claude-code-remote__create_session`, `get_session` and `list_events` with one `ToolSearch` call if they are deferred. Per Opus spec:
- `prompt`: exactly `/kiro-start <name>`
- `title`: `<short>`
- `model`: `opus`. Always pass it: the default is this session's model, which may be Fable.
- `source_url`: `https://github.com/<owner>/<repo>` (no credentials in it)
- `outcome_branch`: `claude/kiro-start-<short>`
- `append_system_prompt`: the background text of `SKILL.md` Step 3
- `tags`: `["kiro-wave"]`
- leave out `environment_id` and `permission_mode` (inherited; never `plan`, it would wait for an approval nobody sees)

After the **first** session, wait until its first turn has really begun and check with `get_session` and `list_events` (kinds `user`, `assistant`, `result`): `/kiro-start` was run as the skill, on a branch that is not the default branch. If it answered in some other way, stopped, or failed → STOP, report the cause, and give the remaining specs as commands. Then start the rest, several calls per message. If a start is refused for a limit, stop there and report which specs did not start.

## Step 4 — replacements
**Never detach a started session in the cloud** (developer 2026-12-23: 「/kiro-waveのクラウド実行の場合は、セッションの切り離しを行わないようにしてほしい」): skip the whole detach step of `SKILL.md` Step 4, do not call `detach_session`, and leave out its sentence that a detached session no longer reports back. The sessions stay linked to this one as its children (`list_sessions` with `children: true` shows them). Link each session as `[<short>](https://claude.ai/code/<session_id>)` with the id from the tool result. When a linked session wakes this one later (a failure, or one waiting for the developer), report it in a line or two and start nothing new.
