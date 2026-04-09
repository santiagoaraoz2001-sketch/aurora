# aurora

> Color-code and animate terminal command output without breaking TUIs.

`aurora` wraps shell commands in a PTY and applies pattern-based ANSI colorization to errors, warnings, file paths, URLs, numbers, hashes, stack frames, build progress, HTTP statuses, IPs, and UUIDs. When the wrapped command enters an alternate-screen TUI (vim, htop, btop, k9s, lazygit, less, claude code), aurora gets out of the way and forwards bytes verbatim — including sixel/Kitty graphics, OSC 52 clipboard, and bracketed paste.

**Colors adapt to your terminal theme automatically.** Aurora uses the 16-color ANSI palette, not hardcoded RGB, so the actual hues come from whatever theme your terminal is currently using — TokyoNight, Catppuccin, Dracula, Solarized, Gruvbox, or the plain default. Change your terminal theme and aurora's output updates with it. High contrast on the default palette thanks to bright variants + bold on critical roles.

It is **purely additive**: aurora colors output from commands you have not already replaced with a modern alternative. Use it alongside `eza`, `bat`, `fd`, `fzf`, `delta`, `btop`, and friends — no conflicts.

## Why

Modern Unix gives you beautiful replacements for `ls`, `cat`, `find`, `top`, `du`, `df`, `ps`, `ping`, and a handful of other commands. But the long tail — `gcc`, `make`, `npm`, `pip`, `python`, build systems, system tools, your own scripts — still spits out plain monochrome text. `aurora` fills that gap with one binary that wraps anything.

## Highlights

- **30+ built-in patterns** covering Python tracebacks, Rust panics, gcc/clang errors, JS stack traces, Go errors, build progress brackets (`[1/4]`, `[BUILD]`, `[ERROR]`), HTTP status codes, ISO timestamps, IPv4 addresses, git SHAs, UUIDs, JSON keys, and more.
- **Terminal-native colors**: uses ANSI color slots (`\e[31m`, `\e[91m`) so hues come from your terminal's active theme. Change your terminal theme → aurora's output matches.
- **Transparent passthrough** for full-screen TUIs via byte-level alternate-screen detection (`vte` parser, the same one Alacritty uses).
- **Zero-overhead bypass** when stdout is piped or `NO_COLOR` is set — aurora `exec`s the child directly without opening a PTY.
- **Per-command rule scopes**: extra rules fire only when the wrapped command matches (e.g., cargo's `Compiling` / `Finished` highlighting).
- **First-error flash** using DECSET 2026 synchronized output — the first error line in a command run gets a brief atomic inverse-video flash.
- **Optional idle spinner** with reserved bottom row (DECSTBM scroll region trick).
- **SIGWINCH propagation** so resizing the terminal mid-build doesn't garble output.
- **Shell hook** for auto-wrapping an opt-in allowlist of commands.

## Install

From source:
```bash
git clone https://github.com/santiagoaraoz2001-sketch/aurora
cd aurora
cargo install --path .
```

Once releases are published:
```bash
brew install santiagoaraoz/tap/aurora
```

## Usage

### Wrap a single command

```bash
aurora wrap -- gcc main.c -o main
aurora wrap -- npm test
aurora wrap -- python3 script.py
aurora wrap -- cargo build
```

The `--` separates aurora's flags from the wrapped command. Without `--`, clap might consume your command's flags.

### Change theme (hint: you don't need to)

Aurora uses your terminal's current palette automatically. To change aurora's appearance, change your terminal's theme. If you want to mimic a specific named theme, set that theme in Ghostty / iTerm / kitty / whatever.

The `--theme` flag is accepted for forward compatibility but currently all names resolve to `auto`:

```bash
aurora wrap --theme auto -- cargo build   # same as default
```

### Disable animations

```bash
aurora wrap --no-anim -- cargo test
```

Or set `AURORA_NO_ANIM=1` in your shell.

### See the demo

```bash
aurora demo
```

Prints sample lines exercising every built-in rule with the active theme.

### Shell integration (auto-wrap)

Add to `~/.bash_profile`:
```bash
eval "$(aurora init bash)"
```

Or `~/.zshrc`:
```bash
eval "$(aurora init zsh)"
```

Then opt commands into auto-wrapping:
```bash
aurora-on cargo
aurora-on npm
aurora-on git
```

Opt out:
```bash
aurora-off cargo
```

The allowlist is re-read on every invocation, so changes take effect immediately without re-evaluating the hook.

## Configuration

Optional config file at `~/.config/aurora/config.toml`:

```toml
theme = "auto"   # currently the only option

[animations]
enabled = true
error_flash = true
spinner = false
```

CLI flags override config; config overrides defaults.

## How it stays out of the way

- **Alternate-screen detection.** When a wrapped command emits `ESC[?1049h` (or 47/1047), aurora flips to raw passthrough. `vim`, `nvim`, `htop`, `btop`, `k9s`, `lazygit`, `less`, `tmux`, claude code all work unmodified.
- **Mouse tracking.** `ESC[?1000h` / `1002h` / `1003h` / `1006h` trigger passthrough.
- **Bracketed paste.** `ESC[?2004h` triggers passthrough.
- **DCS / APC strings.** Sixel (`timg`), Kitty graphics, iTerm2 OSC 1337 images — all forwarded byte-for-byte.
- **OSC 52 clipboard.** Forwarded so neovim / tmux / claude code can write to the system clipboard via the terminal.
- **Idle flush.** Lines without trailing newlines (like `Password:` prompts) flush after 16ms so they appear on time.
- **Pipe detection.** When stdout isn't a TTY, aurora skips the PTY entirely and `exec`s the child directly. Zero overhead.
- **CI / dumb terminal detection.** `NO_COLOR=1`, `CI=1`, `TERM=dumb`, or `AURORA_DISABLE=1` all switch to bypass mode.

## Architecture

Three load-bearing decisions make aurora work:

1. **`portable-pty` for the kernel side.** Spawns the child in a real PTY so output preserves color, layout, line discipline, and signal generation.
2. **`vte` for byte-level escape parsing.** Every byte from the child goes through the same state machine Alacritty uses. Aurora's `Performer` flips a `passthrough` flag inside the parser callback when DECSET 1049/47/1047/1000/1002/1003/1006/2004 is observed — never by raw-byte regex, which would corrupt under partial reads.
3. **Line buffer flushed on (a) `\n`, (b) any CSI/OSC dispatch, (c) 16ms idle.** Pattern-based colorization runs on flushed lines via `regex::RegexSet` for fast multi-pattern matching. Escape sequences are buffered as opaque chunks and emitted verbatim alongside the colorized text.

No async runtime. Three OS threads (child reader, stdin forwarder, master writer) plus the main loop with `mpsc::Receiver::recv_timeout(16ms)` for the free idle timer. Sub-5ms startup, 1.5MB binary.

## Colors

Aurora uses ANSI color slots 0–15 and lets your terminal decide the actual hues. This is the same approach `git`, `ls --color`, and `bat` use, and it means:

- **Your terminal theme wins.** Whatever palette Ghostty / iTerm / kitty is configured with is what aurora uses.
- **No "wrong colors"** that clash with the rest of your terminal chrome.
- **No config needed** — aurora looks native out of the box on every palette.
- **High contrast on the default palette** because critical roles use bright variants + bold.

The default (and only) built-in theme maps 13 semantic roles to ANSI slots:

| Role | ANSI slot | Attributes |
|---|---|---|
| error | bright red | **bold** |
| warning | bright yellow | |
| success | bright green | |
| path | bright blue | <u>underlined</u> |
| url | bright cyan | <u>underlined</u> |
| number | yellow | |
| hash | magenta | dim |
| frame | bright black (grey) | dim |
| info | cyan | |
| dim | bright black (grey) | |
| accent | bright magenta | |
| ip | green | |
| json | terminal default | |

## Built-in patterns

Aurora ships with 30+ patterns. A non-exhaustive list:

- **Errors**: `error:`, `Error:`, `ERROR`, `fatal`, `panic`, `failed`, Python `Exception`/`Error` class names, Rust `thread '...' panicked at`, gcc/clang `file:line:col: error:`, Go `file.go:line:col:`
- **Warnings**: `warning:`, `WARN`, `deprecated`
- **Success**: `passed`, `success`, `OK`, `done`, `built`, `compiled`, `installed`, HTTP 2xx
- **Paths**: `path/to/file.{rs,py,js,ts,go,c,h,cpp,java,rb,...}` with optional `:line:col`
- **URLs**: `http://...`, `https://...`
- **IPs**: IPv4 with optional port
- **Numbers**: durations (`1.23s`, `400ms`, `5m`), sizes (`1.2 MB`, `512KB`, `4GiB`), percentages
- **Hashes**: git SHAs (7-40 hex), UUIDs
- **Build progress**: `[1/4]`, `[INFO]`, `[BUILD]`, `[ERROR]`, `[WARN]`
- **Stack frames**: Python `File "..." line N`, Node `at func (file:line:col)`
- **HTTP statuses**: 2xx green, 3xx info, 4xx warning, 5xx error
- **Timestamps**: ISO 8601
- **JSON keys**: `"key":` in flat JSON output
- **Per-command (cargo)**: `Compiling`, `Running`, `Finished`

## Environment variables

| Variable | Effect |
|---|---|
| `NO_COLOR` | Disable colorization entirely (passthrough `exec`, no PTY). |
| `AURORA_DISABLE` | Same as `NO_COLOR`. |
| `AURORA_NO_ANIM` | Disable animations; keep colorization. |
| `AURORA_SPINNER` | Opt in to the idle spinner (off by default in v0.1). |
| `CI` | Auto-bypass (most CI runners). |
| `TERM=dumb` | Auto-bypass. |
| `TMUX` / `STY` | Spinner auto-disabled (multiplexer scroll-region issues). |

## Performance

- Adds <5ms startup overhead.
- 1.5MB stripped binary.
- Pipe-detected bypass: zero PTY overhead, identical to running the child directly.
- Hot path uses `regex::RegexSet` to skip individual regex evaluation on lines that match nothing. Linear in line length, no backtracking (RE2 algorithm).
- Line buffer capped at 16KB to prevent pathological regex behavior on huge single-line input.

## Status

v0.1 — Phase 1 (PTY wrap + colorization) and Phase 2 (animations + SIGWINCH) ship. Phase 3 (config file, CI/release workflows, Homebrew tap manifest) ships. Spinner is opt-in via `AURORA_SPINNER=1` until tested in more environments.

## License

MIT — see [LICENSE](LICENSE).
