<a href="https://www.buymeacoffee.com/michalsara" target="_blank"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-red.png" alt="Buy Me A Coffee" width="217" height="60"></a>

<p align="center">
  <img src="assets/logo.png" alt="Term Hold'em logo" width="608">
</p>

**English** | [Česky](README.cs.md)

# Term Hold'em

No-limit Texas Hold'em for the terminal: you against five computer opponents, each with a personality of their own. It is written in Rust on top of [Ratatui](https://ratatui.rs).

## Screenshots

Click an image to enlarge it.

<table>
  <tr>
    <td width="50%" align="center">
      <a href="assets/screen-01.webp"><img src="assets/screen-01.webp" alt="Title screen with a royal flush and the list of opponents"></a><br>
      Title screen with your opponents
    </td>
    <td width="50%" align="center">
      <a href="assets/screen-02.webp"><img src="assets/screen-02.webp" alt="Poker table with the player to act and the chance to win shown"></a><br>
      Your turn, with the chance to win
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="assets/screen-03.webp"><img src="assets/screen-03.webp" alt="Showdown won by the player, all hands are listed in the hand history"></a><br>
      Showdown
    </td>
    <td width="50%" align="center">
      <a href="assets/screen-04.webp"><img src="assets/screen-04.webp" alt="Help window with poker hands and controls"></a><br>
      Help with hands and controls
    </td>
  </tr>
</table>

## Features

- tournament for two to six players: everyone starts with the same number of chips, the blinds keep going up and the last one with chips wins
- complete no-limit rules including side pots, split pots and uncalled bets
- five opponents who differ in how they bet, bluff and talk, and who never see your cards
- animated cards and chips
- sound effects that can be turned off
- an optional estimate of your chance to win
- a hand history that lists the hands of everyone who stayed until the end, and the kicker when it decides
- three game speeds
- interface in Czech and English, switchable at any time

## Supported systems

| System | Status |
| --- | --- |
| macOS | supported |
| Linux | supported |
| Windows | supported |

## Installation

### Homebrew (recommended for macOS and Linux)

On macOS and Linux (both x86_64 and ARM), the easiest way to install the game is with [Homebrew](https://brew.sh) from [its own tap](https://github.com/MikeshCZ/homebrew-tap):

```sh
brew tap MikeshCZ/tap
brew install term-holdem
```

If Homebrew refuses to install from an untrusted tap, allow it with `brew trust MikeshCZ/tap` and repeat the installation.

To install a new version, run `brew update` and `brew upgrade term-holdem`. Linux needs glibc 2.34 or newer.

### Windows

Download the archive for your processor from the [latest release](https://github.com/MikeshCZ/Term-Holdem/releases/latest):

- `term-holdem-…-windows-x86_64.zip` for Intel and AMD
- `term-holdem-…-windows-arm64.zip` for ARM

Extract it, open the folder in [Windows Terminal](https://aka.ms/terminal) and run:

```powershell
.\term-holdem.exe
```

The program is not signed, so Windows may warn you the first time you run it. In that case choose **More info** and **Run anyway**.

### From source

You need [Rust](https://www.rust-lang.org/tools/install) 1.89 or newer. In the project folder, run:

```sh
cargo install --path . --locked
```

This installs the `term-holdem` program. To just try the game without installing it, use `cargo run --release`.

### Terminal

The window has to be at least 80×24 characters. From 116 columns up, the hand history is shown next to the table.

The game looks best in a terminal with 24-bit colors, which it recognizes by the `COLORTERM` variable. It also recognizes Windows Terminal. Elsewhere it uses the 256-color palette.

## Usage

```sh
term-holdem
term-holdem --chips 20000 --players 3
```

| Argument | Meaning |
| --- | --- |
| `--chips N` | starting chips of each player, 1000 to 100000, 5000 by default |
| `--players N` | number of opponents, 1 to 5, 5 by default |
| `--version` | print the version and exit |

With fewer than five opponents, they are drawn at random again for every new game. The blinds do not depend on the number of chips, so a tournament with more chips takes longer.

### Controls

The game shows the same overview, along with the ranking of poker hands, when you press `H`. The space bar works like `Enter`, except that it types a space in your name and does not confirm leaving the table.

The whole game can be played with a mouse too. You can click all the buttons and the menu below them, and set the amount with the `−` and `+` buttons or by clicking and dragging on the slider. Only the name needs a keyboard, without one you sit down as Player. To select text in the window, hold `Shift` while dragging, or `Option` or `Fn` in some terminals. In tmux, the mouse has to be turned on (`set -g mouse on`).

**At the table**

| Key | Action |
| --- | --- |
| `F` | fold |
| `C` | check or call |
| `R` | bet or raise, then pick the amount |
| `I` | all-in, `Enter` confirms it |
| `Enter` | next hand |

**Choosing the amount**

| Key | Action |
| --- | --- |
| `←` / `→` or `A` / `D` | one big blind less / more |
| `↓` / `↑` or `S` / `W` | a twentieth of your chips less / more |
| `1`, `2`, `3` | half, three quarters, the whole pot |
| `4`, `I` | all-in |
| `Enter` / `Esc` | confirm / cancel |

The number keys above the letters also work without `Shift` on Czech, Slovak and French keyboards, where they type `+ěšč`, `+ľšč` and `&é"'`.

**Other**

| Key | Action |
| --- | --- |
| `T` | chance to win on or off |
| `P` | game speed: 1×, 2×, 4× |
| `M` | sound on or off |
| `L` | switch between English and Czech |
| `H`, `?` | help |
| `Q` | quit, asks first at the table |
| `Ctrl+C` | quit without asking |

### Sound

The system plays the sounds: `afplay` on macOS, the first available of `paplay`, `pw-play` and `aplay` on Linux, and the built-in waveOut interface on Windows. If none of them is available, the game is silent. Over SSH the sound starts turned off, because it would play on the remote computer.

### Opponents

| Name | Style |
| --- | --- |
| Marie | a careful granny who bets only the goods |
| Karel | a notorious bluffer |
| Prof | goes by probabilities |
| Joe | a cowboy who wants to see every flop |
| R-7 | a robot with a balanced strategy |

Opponents decide by a Monte Carlo estimate of their chances and by their personality. They only know their own cards and what is visible on the table. After losing a big pot, they play more recklessly for a while.

### Language

At the start, the language follows the `LC_ALL`, `LC_MESSAGES` and `LANG` variables, and the system settings when they name no language. On a Czech system it means Czech, on any other English.

The `L` key switches it at any time except while you type your name. The choice lasts until you quit.

## Limitations

- A game in progress is not saved, quitting ends it.
- There is no multiplayer, you can only play against the computer.

## Development

```sh
cargo run
cargo test
cargo clippy --all-targets
```

The `.vscode` folder has debugging (F5) and tasks for debug and release builds ready. They need the rust-analyzer and CodeLLDB extensions.

The code is commented in Czech.

| File | Contents |
| --- | --- |
| `src/main.rs` | start and the main loop |
| `src/args.rs` | command-line arguments |
| `src/app.rs` | the course of the game in time, controls and hand history |
| `src/game.rs` | rules: blinds, bets, side pots, splitting the winnings |
| `src/eval.rs` | evaluation and description of poker hands |
| `src/ai.rs` | opponents and their decisions |
| `src/cards.rs` | cards and the deck |
| `src/ui.rs` | drawing on the screen |
| `src/sound.rs` | sound effects |
| `src/sound/` | sound playback on each system |
| `src/lang.rs` | language detection and translation helpers |
| `README.cs.md` | Czech version of this README |

## 🧑‍💻 Author

- [More about the author](https://www.michalsara.cz)

## ☕ If you like this repository, you can **[buy me a coffee](https://www.buymeacoffee.com/michalsara)**. Thanks!
