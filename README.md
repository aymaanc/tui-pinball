# tui-pinball

Pinball in your terminal, drawn entirely in quiet grey ASCII. No images and no
background colours: from across the room it could be any other terminal window.

```
                       __---"""""""""""---__
                  _--""                     ""--_
               _-"         ,    ,   ,            "-_
            _-"       ,        o         ,          "-_
          -"      ,                           ,        "-
        /                                 o       ,       \
       /       ,                                           \
      /         o       v.v                                |\
    /                                             o        |  \
    /                                        o             |  \
   /                                                       |   \
  |-_        v                   \     \                   |    |
  |  "-            /              \     \                  |    |
  |    "-_       _/                \     \       /_\       |    |
  |       ""----"                   /    /                 |    |
  |                          o     /    /                  |    |
  ||                              /    /        _-         |    |
  |                              /     /       "           |    |
  ||                o   nnn     \     \             o      |    |
  ||                 ()          \     \                   |    |
  ||                              \    \                   |    |
  |     .---.              o      \     \                 ||    |
  |    ~'-~-'~ ~  ~  ~  ~        ~  ~  ~  ~  ~  ~  ~       |    |
  | ~             .----.   ~  ~                       ~  ~||    |
  |               (    )                            o      |    |
  |               '----'              *                   ||    |
  |      .----.                             o              |    |
  |      (    )                                           ||    |
  |      '----'                     ><>                    |    |
  |                      ,  ,           ,      ,          ||    |
  | []          ,     ,   .    ,     ,        o     o      |    |
  |                  .                                     |    |
  |\           o    .     .   ***            o           _ |    |
  | \                                                 _-"  |    |
  | /               .    .     o                           |    |
  /           --_    t     i      d      e                 |    |
  |                                                        |    |
  |         \ ,              ,        ,  ,  ,              |    |
  |    |    |\   ,  ,           ,  ,           ,       |   |    |
  |    |    | \                             .----.     |   |    |
  |    |    |  \                            (    )     |   |    |
  |    _    --_ \                           '----'    _|   |    |
  |     "--_   --\                                 _-"     |    |
  |         "-_   "                            _--"        |    |
  |            "-_                          _-"            |    |
  |               "-                      -"               |    |
  |                  "-_              _-"                  |    |
  |                     "--_      _--"                     |    |
  |                                                        |    |
  |                                                        |    |
  |                                                        |  = |
  |                                                        |    |
```

*low water, one of the six tables*

- **Six tables**, each with its own layout, physics, moving parts and sounds
- **24 timed modes**, four per table, with a finale for beating all four
- **Multiball on every table**, plus skill shots, combos, tunnels and extra balls
- **Synthesised sound**, with no audio files to install
- **Light**: only the characters that change are redrawn, so it runs on almost any machine

## Runs on

- **Linux.** macOS may work but is untested. Windows is not supported.
- **A terminal with truecolor and the [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/)**,
  which tells the game when a key is released. It is developed and tested in kitty.
  It does not work inside tmux.
- A window of about 100 columns by 50 rows is ideal.

If there is no sound device, the game plays silently.

## Install

You need a recent stable [Rust](https://rustup.rs) and, on Linux, the ALSA
development files (`libasound2-dev` on Debian and Ubuntu, `alsa-lib-devel` on
Fedora, `alsa-lib` on Arch).

```sh
cargo install --locked --git https://github.com/aymq3/tui-pinball
tui-pinball
```

Or, from a copy of this repository, run it without installing: `cargo run --release`

## Controls

| Key | Action |
|---|---|
| Left / Right Shift, or Z and / | flippers |
| Space | hold and release to launch the ball |
| Arrows | nudge (too much tilts) |
| S | change route (signal box only) |
| P | pause |
| M | mute |
| Esc | back to the table list |
| Q | quit |

Quick double and triple flips are fine, but mashing a flipper jams it for a second.

## Tables

| Table | What it is | Modes |
|---|---|---|
| **low water** | a rock pool with a tide the ball floats in | storm surge, moonlight, barnacle hour, shoal |
| **escapement** | inside a watch: a turning ring with gaps, and a pendulum | overwound, stopped clock, rewind, alarm |
| **signal box** | a railway: set the route and dodge the shunter | night mail, runaway, signal failure, rush job |
| **gather** | a glassworks: a hot ball is heavy, a cold one lively | flash fire, cold snap, glass rain, quench run |
| **mycelium** | a forest floor of nodes that grow threads, and a beetle | rain, beetle hunt, north wind, moon spores |
| **coin-op** | a classic arcade table: ramps, loops, combos, kickback | invader, maze, meteors, racer |

The side panel shows each table's rules and progress. The one muted colour marks
what to aim for. On every table you can also:

- clear the trail of dots for a growing bonus
- spell the word above the flippers for prizes
- catch drifting things; every fifth doubles scoring for 20 seconds
- hit all the side targets to light the tunnel

## Options

| Option | Effect |
|---|---|
| `--table NAME` | go straight to a table, such as `coin-op` |
| `--mute` | start with the sound off |
| `--screenshot NAME FILE [SECONDS]` | save a frame as plain text |
| `--simulate NAME\|all [GAMES]` | let a bot play and print statistics |
| `--bench SECONDS` | measure frame times |

The top five scores for each table are kept in `$XDG_DATA_HOME/tui-pinball`
(usually `~/.local/share/tui-pinball`).

## Development

```sh
cargo test
```

The tests include firing the flippers at many timings to check that each table's
main shots can be reached.

| Where | What |
|---|---|
| `src/physics.rs` | balls, walls and flippers; the feel is set near the top |
| `src/table.rs` | rules shared by every table |
| `src/tables/` | one file per table |
| `src/kit.rs` | trails, words, targets and obstacles |
| `src/ascii.rs` | drawing |
| `src/audio.rs` | the synthesiser |

## License

[MIT](LICENSE)
