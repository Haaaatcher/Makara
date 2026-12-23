---
name: makara
description: Manage the user's AI API credentials (base_url + api_key) with the Makara CLI (`makara`) — an encrypted local vault that syncs through the user's own GitHub secret gist. Use whenever the user asks to store, look up, check, copy, add, edit, or delete API keys or provider credentials, sync credentials across devices, or asks things like "which keys do I have", "is my OpenAI key still valid", or "put my Anthropic key into this config" — even when Makara is not mentioned by name.
---

# Makara — AI API credential vault CLI

`makara` stores AI API credentials as *records* (name, protocol label, base URL, API key, models, notes) in an encrypted vault (Argon2id + AES-256-GCM), optionally synced through the user's own GitHub **secret gist**. After a one-time `makara init`, the passphrase is remembered in the system credential store, so day-to-day commands run without prompting.

Protocol is a user-chosen label (OpenAI / Anthropic / any custom text) — never infer or normalize it; base URLs are stored as-is.

## Safety rules (read first)

- **Full keys are never printed.** Every output masks keys (`sk-t...f456`) by design — terminal buffers, screenshots, and scrollback leak. Do not try to unmask, parse vault files, or grep the data directory to recover a key.
- **Keys leave the vault through three channels only.** `makara key <target>` — the full key goes to the clipboard and is never printed (the CLI cannot auto-clear it; remind the user to clear clipboard history after pasting). `makara use` — writes a record into an AI tool's config at the user's explicit request (see "Apply credentials to a tool config"). `makara export` — plaintext file, explicit request only. Never read the clipboard and write a key into a file by hand: use `makara use` instead.
- Passing `-k <key>` on the command line exposes the key in shell history and process lists. Fine on the user's own machine; flag it if history is shared or logged.
- `makara export` writes **plaintext JSON** and asks twice before writing. Run it only on explicit request, never commit or sync the exported file, and delete it once used.
- Never place keys or the passphrase into logs, commit messages, issue text, or error output.

## Find records

```bash
makara list              # table: #, name, protocol, base URL, masked key, models, check
makara show <target>     # full details of one record, key still masked
makara search openai     # fuzzy: name, base URL, notes, protocol label
```

`<target>` = name (preferred), full id or id prefix, or `#index` from the **latest `makara list`**. `#` indexes in `search` results are display order and differ from `list` — never reuse them for `show`/`edit`/`delete`; target by name or id instead.

## Copy a key

```bash
makara key <target>      # full key to clipboard, never printed
```

## Apply credentials to a tool config

```bash
makara use <target> [--into claude|codex|opencode] [--models <a,b>] [--model <id>] [--model-map <spec>] [--no-model] [--project] [--shared] [--yes] [--dry-run]
```

The sanctioned way to put a key into a config file — prefer it over clipboard + manual editing. It shows a plan first (paths and fields, key masked) and backs up the original file once as `.bak`. **Claude Code** (`--into claude`, default): writes the record's base URL and key into `~/.claude/settings.json` env block; model mapping is per-alias (`opus`/`sonnet`/`haiku` → `ANTHROPIC_DEFAULT_*_MODEL` keys) via three interactive menus or `--model-map opus=X,sonnet=Y,haiku=Z` (subset ok). **Codex CLI** (`--into codex`, baselined against Codex 0.170.0): writes `~/.codex/config.toml` (`model_provider` + `[model_providers.makara]` with base_url, `wire_api = "responses"` — chat support was removed from Codex, so `openai-chat` records are refused — and the key in `experimental_bearer_token`); single main-model key — interactive menu or `--model <id>` (`--model` is rejected for Claude). A `CODEX_HOME` env var redirects the config path for both apply and detection. If Codex still warns after applying, the user is likely logged into ChatGPT (`auth.json` has tokens) which shadows the gateway key — the CLI prints this warning; the fix on the user's side is `codex logout`. **OpenCode CLI** (`--into opencode`, baselined against OpenCode 2.6.7): choose which models to write with `--models a,b` (comma-separated, must be on the record; interactive shells get a multi-select checklist defaulting to none) and optionally the default model with `--model <id>` (must be among the selected models) or `--no-model` (leave the existing default untouched); writes only the selected models under `providers.makara.models` (unselected existing entries are removed, selected existing entries keep custom fields) and the top-level `model` (the provider display name is the record's name — trimmed, whitespace collapsed, capped at 48 chars with an ellipsis, falling back to `Makara` if empty; the provider id stays `makara`), into `~/.config/opencode/opencode.json(c)` — `package` is selected from the record's protocol label (`openai` → `openai-compatible/responses`, `openai-chat` → `openai-compatible`, `anthropic` → `anthropic-compatible`; legacy Anthropic complete and custom labels are refused). Records with no models cannot be applied to OpenCode (add models via `makara edit` first). Files are edited as JSONC with comments and formatting preserved. Global writes prefer an existing `opencode.jsonc`, then `opencode.json`, else create `opencode.json`; project scope is shared-only (`--project --shared`, preferring configs under `.opencode/`). A stored OpenCode account named `makara` (from `/connect` or `opencode auth login`) takes precedence over the config key — remove it with `opencode auth logout makara <label>`. `--no-model` skips mapping for any target. Default scope is the user config; `--project` without `--shared` is Claude only and writes the gitignored `.claude/settings.local.json`; `--project --shared` writes the committed file for Claude Code and OpenCode CLI — warn the user about the git-leak risk. Anthropic-family records go to Claude, OpenAI-family to Codex, and OpenCode accepts OpenAI-family plus Anthropic Messages records; mismatches are refused. Non-interactive shells (your usual case) keep pure-parameter semantics: pass the record id/name, `--yes`, and the target's model flag. Omitted pieces only prompt in a human's interactive terminal — never pipe input expecting menus.

## Add a record

Non-interactive (agent-friendly):

```bash
makara add -n "OpenAI primary" -p openai -b "https://api.openai.com/v1" -k "sk-..." -m "gpt-4o" --notes "prod"
```

`-p` is a free label (`openai`, `anthropic`, or custom text). `-m` is repeatable or comma-separated. Without `-m`/`--notes` the CLI prompts for them; in a non-interactive shell EOF skips them safely.

Interactive fallback: `makara add` prompts field by field; feed answers one per line via stdin if needed. A save auto-runs a key check against `GET /models` (a failing check never blocks the save).

## Edit, delete, check

```bash
makara edit <target>     # interactive, field by field; Enter keeps current value; blank + Enter clears a field
makara delete <target>   # asks [y/N]; in non-interactive shells pipe `y` (printf 'y\n' | makara delete <target>), EOF = safe default N
makara check [target]    # GET /models probe, no target = all records
```

Deletion is tombstone-based: the record stays deleted on every device after sync and is purged after a 30-day grace period. This is intentional — do not try to hard-delete records from the data directory.

`check` verdicts: `valid` / `invalid` / `no permission` (valid but lacks access) / `rate limited` (valid but quota exhausted) / `unverifiable` (endpoint not probeable).

## Sync, status, remote

```bash
makara sync              # pull + merge + push
makara status            # remote, unpushed changes, last sync, tombstone window, record count
makara remote set <gist-url>     # bind or rebind (gist id or gist.github.com URL); prompts for the token, or reads it with --token-stdin
makara remote unset      # unbind (local vault untouched)
```

Sync merges by `updated_at` (newest wins) and applies tombstones, so records deleted on one device do not resurrect from another. Devices can diverge offline; `makara sync` reconciles.

### Network proxy (when GitHub is unreachable)

```bash
makara remote proxy <URL>     # route ALL outbound traffic through a proxy; runs a connectivity test right after
makara remote proxy           # show the current proxy (credentials masked)
makara remote proxy --unset   # clear, back to direct
```

`<URL>` is `http` / `https` / `socks5` / `socks5h`, e.g. `http://127.0.0.1:7897` (Clash mixed port) or `socks5://127.0.0.1:10808`. It works **before `init`** — the machine that cannot reach GitHub is exactly the one that needs it set first. Authenticated proxies: append `--user <name>` and feed the password on stdin (`echo 'pw' | makara remote proxy <URL> --user <name> --password-stdin`); in an interactive terminal a hidden prompt appears instead — never pass the password as a command-line argument. Precedence: explicit setting > `HTTP(S)_PROXY` env vars > direct. The GUI shares the same setting.

## Passphrase and lock

- The passphrase is remembered in the system credential store for the auto-lock window (default 10 minutes, rolling renewal while in use); `makara lock` forgets it immediately.
- `makara passwd set` re-encrypts everything and pushes; other devices unlock with the new passphrase after their next sync.
- A forgotten passphrase is unrecoverable — all data is lost. Never guess or brute-force.

## First-time setup on a new machine

```bash
makara init                       # interactive: choose sync or standalone; for sync, paste the gist URL and a GitHub token
makara init <gist-url> --token-stdin   # non-interactive: gist via argument, token from the first stdin line
```

Sync needs two things the user creates on GitHub: a personal access token with the `gist` scope and a secret gist. Guides: token — https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens (quick create: https://github.com/settings/tokens/new?scopes=gist&description=Makara); gist — https://docs.github.com/en/get-started/writing-on-github/editing-and-sharing-content-with-gists/creating-gists (create: https://gist.github.com/). Never pass the token as a command-line argument or echo it to the terminal.

Re-running `init` on an initialized machine is refused; to re-bind an initialized machine use `makara remote set <gist-url>` (the vault is untouched), then `makara sync`. All devices must use the same passphrase.

## Import / export

```bash
makara export [path]     # PLAINTEXT JSON — see safety rules; directory arg auto-names makara-export.json without overwriting
makara import <path>     # merge records from a previously exported JSON
```

## Environment notes

- Data directory: `~/.config/myapikey` (macOS: `~/Library/Application Support/myapikey`, Windows: `%APPDATA%\myapikey`).
- Set `MYAPIKEY_HOME=/tmp/...` to sandbox all data before experimenting or testing commands — never probe against the user's real vault.
- In SSH sessions on macOS, the remembered passphrase is skipped automatically (the keychain prompt can't be shown over SSH); the CLI says so and asks for the passphrase manually. Set the `MYAPIKEY_PASSPHRASE` env var to keep scripts unattended.
- Interactive prompts read stdin line by line; on EOF they take the safe default (confirmations default to N), so pipelines work without a TTY.

## Troubleshooting

- `not initialized` → run `makara init` first.
- `push failed` during sync → another device pushed new data; run `makara sync` once (auto-merge, then push).
- `GitHub rejected the token (HTTP 401)` → the token was revoked or mistyped: create a new token with the `gist` scope and re-bind with `makara remote set <gist-url>`. `the token has no gist access` → the token lacks the `gist` scope.
- Network timeouts / connection errors to GitHub (sync, auth, or update) → the machine likely needs a proxy for GitHub; set one with `makara remote proxy <URL>` (see above, works before `init`) and retry the failed command.
- `403 rate limit exceeded` from an anonymous GitHub endpoint → the shared exit IP's hourly quota is spent; retry later, switch the proxy exit node, or `--unset` the proxy on networks that connect directly.
- Unbound after working before (standalone mode) → the GitHub token was lost or revoked; data is intact. `makara remote set <gist-url>` with a fresh token restores the binding, sync reconciles.
- First sync after upgrading fails with "not a sync gist address" → sync storage is now a secret gist (D74) and old repository bindings are not migrated. Data is safe in the local vault: re-bind with `makara remote set <gist-url>`, pasting a token, then `makara sync` — the local vault is uploaded as the new gist baseline.
- Update check → `makara update` compares GitHub releases. **In an interactive terminal it upgrades in place automatically** (download → checksum → replace binary, effective next launch); in a non-interactive shell it only prints the direct download URL. On shared networks the anonymous rate limit may return 403 — retry later or download from the Releases page.
