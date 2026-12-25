# 🌸 ELIDE v3.1.0-special

### Easier Life @ IDE

**A lightweight, Rust-powered TUI development environment.**

*Among the falling cherry blossoms, even forgotten things find a second life.*

---

## 🌙 About

ELIDE (Easier Life @ IDE) is a terminal-based development environment built primarily with Rust.

Version **3.1.0-special** is a stability-focused release that builds upon the simplified foundation introduced in v3.0.0-lite.

Rather than pursuing complexity for its own sake, ELIDE focuses on a small set of priorities:

- **Work preservation:** Recovery snapshots protect unsaved edits.
- **Efficient interaction:** Common editing and navigation operations have keyboard shortcuts.
- **Accessible commands:** Built-in help explains commands with examples.
- **Lightweight architecture:** The interface uses raw Crossterm rendering instead of a dedicated TUI framework.

ELIDE aims to make terminal-based development more approachable without sacrificing control or simplicity.

> Less complexity. More purpose. Less fear of losing work.

---

## ✨ Features

### Editor and buffer management
- Terminal User Interface built with Crossterm.
- Buffer switching with cursor-position preservation.
- Undo and redo with coalesced typing.
- Automatic saving when switching files.
- Preservation of CRLF/LF line endings and trailing-newline state.
- Line-range editing operations.
- Token-level syntax highlighting.

### Recovery and reliability
- Recovery snapshots for unsaved buffers.
- Snapshot updates on every keystroke, according to the project's documented behavior.
- Recovery across application restarts.
- Explicit discard commands.
- Recovery cleanup after successful saves.

### Navigation and workspace
- File explorer with parent-directory navigation.
- Fuzzy file finder through `Ctrl+P`.
- Function finder through `:funcs`.
- Buffer information through `info`.
- Search and direct line navigation.

### Developer tools
- Integrated shell command execution.
- Interactive terminal command execution.
- Language Server Protocol integration.
- Severity-colored LSP diagnostics.
- Clipboard integration through arboard with OSC 52 fallback.
- Scrollable terminal output history.

### Customization
- Hakugyokurou theme.
- Stillness theme.
- Runtime colorscheme switching.

### Supported syntax-highlighting languages

Rust, Ada, Python, Go, Lua, Ruby, Kotlin, Scala, Bash, and C-family languages.

---

## 📦 Installation

### Requirements

- Git
- Rust toolchain
- Cargo
- A terminal emulator with Crossterm support

Additional dependencies may be required by your platform or enabled features.

### Build from source

```bash
git clone https://github.com/tunglamtrannguyen3-cmd/ELIDE.git

cd ELIDE

cargo build --release
```

### Run

```bash
cargo run --release
```

The commands above build and launch the development version from the repository.

---

## 🚀 Getting Started

Once ELIDE is running:

1. Open or create a file using `new <file>` or `code <file>`.
2. Edit the file using the arrow keys and standard editing keys.
3. Press `Ctrl+S` to save.
4. Press `Alt+T` to access the command palette.
5. Type `help` to browse available commands.
6. Use `Ctrl+P` to find files quickly.
7. Use `Alt+E` to navigate the workspace.

For detailed command explanations, use:

```text
help <command>
```

For example:

```text
help save
```

---

## ⌨️ Keyboard Shortcuts

### Global shortcuts

| Key | Action |
|---|---|
| `Alt+T` | Toggle command palette / terminal |
| `Alt+E` | Toggle file tree |
| `Alt+L` | Toggle LSP diagnostics pane |
| `Ctrl+P` | Open fuzzy file finder |
| `Ctrl+S` | Save current buffer |
| `Ctrl+Z` | Undo |
| `Ctrl+Y` | Redo |
| `Esc` | Close active overlay |

### Editor

| Key | Action |
|---|---|
| Arrow keys | Move cursor |
| `Tab` | Insert four spaces |
| `Enter` | Insert newline |
| `Backspace` | Delete character before cursor |
| `Delete` | Delete character after cursor |

### Command palette

| Key | Action |
|---|---|
| `Enter` | Execute command |
| `Shift+Up` | Browse older commands |
| `Shift+Down` | Browse newer commands |
| `End` | Jump to newest command |
| `PageUp` | Scroll terminal output upward |
| `PageDown` | Scroll terminal output downward |
| `Backspace` | Edit command input |

### File tree

| Key | Action |
|---|---|
| `Up` / `Down` | Move selection |
| `Enter` | Open file or expand/collapse directory |
| `Backspace` | Navigate to parent directory |

### File finder (`Ctrl+P`)

| Key | Action |
|---|---|
| Type | Filter files |
| `Up` / `Down` | Move selection |
| `Enter` | Open selected file |
| `Esc` | Cancel finder |

### Help modal

| Key | Action |
|---|---|
| `PageUp` / `PageDown` | Scroll help content |
| `Esc` | Close help |

---

## 💻 Command Reference

Open the command palette using `Alt+T`.

Use `help` to display the command list or `help <command>` to learn about an individual command.

### File and buffer management

| Command | Description |
|---|---|
| `new <file>` | Create or open a file |
| `code <file>` | Open a file |
| `switch <file>` | Switch to a file |
| `tree` / `:tree` / `workspace` | Toggle file tree |
| `:w` / `save` / `-s [file]` | Save current buffer |
| `wa` / `:wa` / `-sa` | Save all dirty buffers |
| `q` / `:q` / `:q!` / `q!` / `-l` | Quit while preserving recovery |
| `:discard` / `discard` / `q!!` / `:q!!` | Quit and discard unsaved work |

### Navigation and search

| Command | Description |
|---|---|
| `:42` / `goto 42` / `g 42` | Jump to line 42 |
| `search <term>` / `/ <term>` | Find next occurrence |
| `:funcs` | List functions in current buffer |

### Clipboard and range editing

| Command | Description |
|---|---|
| `copy` | Copy entire buffer |
| `copy a-b` | Copy lines a–b |
| `cut a-b` | Cut lines a–b |
| `cut all` | Cut entire buffer |
| `del a-b` | Delete lines a–b |
| `del all` | Delete entire buffer |
| `paste` | Paste clipboard at cursor |
| `paste a-b` | Replace lines a–b with clipboard content |
| `paste a-b <code>` | Replace lines a–b with supplied code |
| `copy term` / `copy log` | Copy terminal history |
| `copy lsp` | Copy active LSP diagnostics |

### Shell and LSP

| Command | Description |
|---|---|
| `sh <cmd>` / `!# <cmd>` | Execute shell command and capture output |
| `acel <cmd>` / `/! <cmd>` | Execute interactive command, suspending the TUI |
| `lsp <cmd>` | Start an LSP server |

Example:

```text
lsp rust-analyzer
```

### Themes

| Command | Description |
|---|---|
| `colorscheme` / `theme` | List available themes |
| `colorscheme stillness` | Switch to Stillness |
| `colorscheme hakugyokurou` | Switch to Hakugyokurou |

### Help and miscellaneous

| Command | Description |
|---|---|
| `help` / `?` / `-h` | Open help modal |
| `help <command>` | Explain a command with examples |
| `info` / `-i` | Display buffer information |
| `bro` / `-bro!` | Open recovery station |
| `--im-*` | Display supportive messages |
| `--im-hungry` | Display food ideas |
| `--vi` / `--en` / `--ja` / `--in` | Display recipes by cuisine |

---

## 🛟 Recovery System

**Your work deserves a second chance.**

One of ELIDE's defining features is its recovery system, designed to preserve unsaved edits across application sessions.

The documented recovery behavior consists of three main operations.

### 1. Automatic saving on file switch

When leaving a file by switching to another file or opening a new one, ELIDE writes the current buffer to disk if it contains unsaved changes.

The corresponding recovery snapshot is cleared.

### 2. Recovery-preserving quit

The following commands exit while preserving unsaved edits:

```text
q
:q
:q!
q!
-l
```

On quit, the current dirty buffer is snapshotted.

When the file is opened again, ELIDE restores the recovered content and displays:

```text
♻ Recovered: <path>
```

This allows users to continue where they left off.

### 3. Explicit discard

Sometimes users intentionally want to abandon their unsaved changes.

The following commands provide that behavior:

```text
:discard
discard
q!!
:q!!
```

These commands clear recovery snapshots for dirty buffers before exiting.

The next time the file is opened, its on-disk version is used.

### Snapshot storage locations

| Platform | Recovery directory |
|---|---|
| Linux | `$XDG_CACHE_HOME/elide/recovery/` or `~/.cache/elide/recovery/` |
| macOS | `~/Library/Caches/elide/recovery/` |
| Windows | `%LOCALAPPDATA%\elide\recovery\` |

### File permissions

The documented permission settings are:

- Directories: `0700` on Unix-like systems.
- Cache files: `0600` on Unix-like systems.

These settings restrict access to the current user under normal Unix permission handling.

Snapshots are stored in cache directories rather than `/tmp`, allowing them to survive ordinary reboots.

### Saving clears recovery

When a file is successfully saved through:

```text
:w
wa
Ctrl+S
```

Its recovery snapshot is cleared.

The saved disk version becomes authoritative.

> **Important:** Recovery snapshots are a safeguard, not a replacement for regular backups or version control. For important projects, keep independent copies of your work.

---

## 🎨 Themes

ELIDE currently provides two visual themes.

### Hakugyokurou — Default

Inspired by the Netherworld residence of Yuyuko Saigyouji: quiet cherry blossoms beneath an eternal night.

| Color | HEX |
|---|---|
| Phantom Silver | `#C5C2D6` |
| Ghost Lavender | `#B9A5D5` |
| Cherry Blossom | `#D9AFC9` |
| Moonlit Blue | `#A9C4D8` |
| Pale Jade | `#B8D6BE` |
| Antique Gold | `#D9C59F` |
| Phantom Shadow | `#252631` |
| Night Garden | `#171820` |

*A world where cherry blossoms never cease to fall, and the night never truly ends.*

### Stillness

A minimalist dark palette built around muted sage and warm sand.

Designed for quiet, distraction-free development sessions.

| Element | HEX |
|---|---|
| Background | `#202124` |
| Panel | `#292B2F` |
| Text | `#D4D6D2` |
| Keyword | `#A8B7A5` |
| Function | `#D0C1A8` |
| String | `#B7C3AE` |
| Number | `#C2B0A0` |

Switch themes using:

```text
colorscheme stillness
```

Or return to the default:

```text
colorscheme hakugyokurou
```

---

## 🌸 The Saigyouji

### Beneath the Eternal Blossoms

*An elegy for Hakugyokurou.*

> Where silver petals touch the ground,  
> And silent winds make not a sound,  
> There stands a tree of ancient grace,  
> A timeless soul, a sacred place.
>
> The moonlight rests upon the leaves,  
> While spring refuses what time weaves.  
> A thousand blossoms drift and fall,  
> Yet none shall answer time's own call.
>
> A princess wanders through the night,  
> Her pale blue smile beneath the light.  
> She carries memories without end,  
> And calls the fading flowers her friend.
>
> The Saigyouji, a name once known,  
> A family beneath the blossoms grown.  
> Through distant years, through life and death,  
> Its garden keeps a silent breath.
>
> And should the final petals fly,  
> And twilight swallow up the sky,  
> Remember, when the spring winds sigh:
>
> **Some flowers never truly die.**

*— Beneath the Eternal Blossoms*

---

## 🦀 Technology and Architecture

ELIDE is built primarily with **Rust**.

Its architecture emphasizes simplicity, modularity, and dependable behavior.

### Design principles

- **Memory safety:** Rust provides compile-time guarantees that help prevent common memory-safety errors.
- **Minimal dependencies:** Raw Crossterm rendering avoids introducing a dedicated TUI framework.
- **Modular architecture:** Editor, command palette, file tree, LSP, and screen responsibilities are separated into modules.
- **State management:** Buffer and application state are supported by dedicated logic and tests.
- **Maintainability:** Features are designed around clear responsibilities rather than unnecessary abstraction.

### Technology

| Component | Technology |
|---|---|
| Primary language | Rust |
| Terminal interaction | Crossterm |
| Clipboard integration | arboard |
| Remote clipboard fallback | OSC 52 |
| Language intelligence | Language Server Protocol |
| Build system | Cargo |

### Testing

The project reports **30 passing unit tests** covering areas including:

- Undo and redo.
- Line-ending preservation.
- Clipboard fallback.
- Theme parsing.
- LSP protocol handling.
- Recovery cache behavior.

Test results describe the current test suite; they do not guarantee that every possible environment or failure scenario has been covered.

---

## 🛠️ Project Philosophy

> Stability over complexity. Reliability over unnecessary features.

Not every feature makes software better.

ELIDE prioritizes what matters:

- A dependable development environment.
- A maintainable codebase.
- An efficient terminal interface.
- An experience that respects the developer's time.
- A recovery system that treats unfinished work as worth preserving.

Features are not achievements when they compromise the foundation beneath them.

**Build less. Build carefully. Make it matter.**

---

## 🚧 Development Status

| Property | Value |
|---|---|
| Version | 3.1.0-special |
| Edition | Special |
| Primary language | Rust |
| Interface | Terminal User Interface |
| Themes | Hakugyokurou, Stillness |
| Primary focus | Stability and recovery |
| Accessibility focus | Beginner-friendly commands and help |
| Tests | 30 passing |
| Compiler warnings | 0 reported |

---

## 📜 License

See the repository's license file for the applicable licensing terms.

---

## 🌸 Acknowledgements

- The Rust community and ecosystem.
- ZUN and the Touhou Project for the inspiration behind Hakugyokurou and Yuyuko Saigyouji.
- Everyone who has contributed to ELIDE's development.

---

<p align="center">
  <i>"Even when the world forgets, the blossoms remember."</i>
  <br><br>
  <b>ELIDE — Easier Life @ IDE</b>
  <br>
  <sub>Among the falling cherry blossoms, development continues.</sub>
</p>
