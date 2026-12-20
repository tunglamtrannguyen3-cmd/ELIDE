Here's the full rewritten README — poem moved down next to the Visual Identity section (where it belongs), and the Features/Usage/Commands sections updated to match what actually exists now.

```markdown
# 🌸 ELIDE v3.0.0-lite

### Easier Life @ IDE

**A lightweight, Rust-powered TUI development environment.**

*Among the falling cherry blossoms, even forgotten things find a second life.*

---

## 🌙 About ELIDE

ELIDE (Easier Life @ IDE) is a terminal-based development environment built with Rust.

Version **3.0.0-lite** marks a new chapter in ELIDE's development. Instead of endlessly expanding its feature set, ELIDE returns to its foundations: stability, simplicity, maintainability, and essential development tools.

Experimental AI and Git integrations have been removed to reduce complexity and keep the core experience focused.

**Less complexity. More purpose.**

## ✨ Features

- **Terminal User Interface:** A focused development environment directly in your terminal, rendered with raw crossterm — no TUI framework.
- **Hakugyokurou Theme:** A custom dark palette inspired by Touhou Project's Hakugyokurou, with full syntax highlighting across the editor.
- **File Explorer:** Navigate and expand project directories with `Alt+E`.
- **Buffer Management:** Switch between open files while maintaining their editing state. Leaving a file auto-saves it.
- **Crash Recovery:** Unsaved buffers are snapshotted to a recovery cache on every keystroke and restored on next open.
- **Integrated Terminal:** Run shell commands (`sh <cmd>`) or interactive commands (`acel <cmd>`) without leaving the editor.
- **LSP Integration:** Language-server support with live diagnostics, color-coded by severity.
- **Clipboard Support:** System clipboard via arboard, with an OSC 52 fallback for headless / SSH terminals.
- **Syntax Highlighting:** Token-level coloring for Rust, Ada, Python, Go, Lua, Ruby, Kotlin, Scala, bash, and C-family languages.
- **Function Finder:** `:funcs` lists functions in the current buffer, using language-aware detection.
- **Line-Range Editing:** `copy a-b`, `cut a-b`, `del a-b`, `paste a-b` — operate on any line range.
- **Preserves File Metadata:** Per-buffer line endings (CRLF / LF) and trailing-newline presence are preserved on save.

## 📦 Installation

Clone the repository:

```bash
git clone https://github.com/tunglamtrannguyen3-cmd/ELIDE.git
cd ELIDE
```

Build the project:

```bash
cargo build --release
```

Run ELIDE:

```bash
cargo run --release
```

*Additional dependencies and installation instructions may vary depending on your platform.*

## ⌨️ Keyboard Shortcuts

| Key | Action |
|---|---|
| `Alt+T` | Toggle the command palette / terminal |
| `Alt+E` | Toggle the file tree |
| `Alt+L` | Toggle the LSP diagnostics pane |
| `Esc` | Close the active overlay (palette, tree, etc.) |

**In the editor:** arrow keys move the cursor, `Tab` inserts 4 spaces, `Enter` inserts a newline, `Backspace` and `Delete` work as expected.

**In the palette:** `Enter` runs the typed command, `Backspace` edits the input, `Esc` closes the palette.

**In the file tree:** `Up` / `Down` move the selection, `Enter` opens a file or expands/collapses a directory.

## 💻 Commands

Press `Alt+T` to open the palette, then type a command.

### File & Buffer

| Command | Effect |
|---|---|
| `new <file>` | Create or open a file |
| `code <file>` / `switch <file>` | Open a file |
| `tree` / `:tree` / `workspace` | Toggle the file tree |
| `:w` / `save` / `-s [file]` | Save the current buffer |
| `wa` / `:wa` / `-sa` | Save all dirty buffers |
| `:q!` / `q!` / `-l` | Quit without saving (clears recovery) |

### Clipboard & Range Editing

| Command | Effect |
|---|---|
| `copy` | Copy the whole buffer to the clipboard |
| `copy a-b` | Copy lines a–b to the clipboard |
| `cut a-b` / `cut all` | Cut lines a–b (or all) to the clipboard |
| `del a-b` / `del all` | Delete lines a–b (or all) |
| `paste` | Paste the clipboard at the cursor |
| `paste a-b` | Replace lines a–b with the clipboard |
| `paste a-b <code>` | Replace lines a–b with `<code>` |
| `copy term` / `copy log` | Copy terminal history |
| `copy lsp` | Copy active LSP diagnostics |

### Search & Navigation

| Command | Effect |
|---|---|
| `search <term>` / `/ <term>` | Find the next occurrence in the buffer |
| `:funcs` | List functions in the current buffer |

### Shell & LSP

| Command | Effect |
|---|---|
| `sh <cmd>` / `!# <cmd>` | Run a shell command (output captured) |
| `acel <cmd>` / `/! <cmd>` | Run an interactive command (suspends the TUI) |
| `lsp <cmd>` | Start an LSP server (e.g. `lsp rust-analyzer`) |

### Misc

| Command | Effect |
|---|---|
| `-i` / `info` | Show buffer info |
| `-h` / `help` / `?` | Show the command reference |
| `-bro!` / `bro` | Recovery station — game & self-care recommendations |
| `--im-*` | Easter egg responses |
| `theme <name>` | Switch theme |

## 🦀 Technology

ELIDE is built primarily with Rust.

Its architecture emphasizes:

- **Memory safety.**
- **Maintainable code.**
- **Lightweight operation** — raw crossterm rendering, no TUI framework.
- **Clear separation of responsibilities.**
- **Reliable buffer and application state management.**

## 🎨 Hakugyokurou Visual Identity

Inspired by the Netherworld residence of Yuyuko Saigyouji, ELIDE's signature theme captures the quiet beauty of eternal spring.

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

A world where cherry blossoms never cease to fall, and the night never truly ends.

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

## 🛠️ Project Philosophy

> Stability over complexity. Reliability over unnecessary features.

Not every feature makes software better.

ELIDE prioritizes what matters: a dependable development environment, a maintainable codebase, and an experience that respects the developer's time.

Features are not achievements when they compromise the foundation beneath them.

## 🚧 Development Status

| Property | Value |
|---|---|
| Version | 3.0.0-lite |
| Edition | Lite |
| Primary Language | Rust |
| Interface | Terminal User Interface |
| Theme | Hakugyokurou Dark |
| Focus | Stability and maintainability |

## 📜 License

See the repository's license file for the applicable licensing terms.

## 🌸 Acknowledgements

- The Rust community and ecosystem.
- ZUN and the Touhou Project for the inspiration behind Hakugyokurou and Yuyuko Saigyouji.


---

<p align="center">
  <i>"Even when the world forgets, the blossoms remember."</i>
  <br><br>
  <b>ELIDE — Easier Life @ IDE</b>
  <br>
  <sub>Among the falling cherry blossoms, development continues.</sub>
</p>
```
