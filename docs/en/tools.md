# Tools

[Español](../es/herramientas.md) · [Back to the start](../../README.md)

Everything is done with the `vampire` command. If you do not name a file, it uses `main.vamp`.

| Command | What it does |
|---|---|
| `vampire new game` | Creates a project |
| `vampire run` | Runs the program |
| `vampire live` | Runs it, and applies your changes without closing it |
| `vampire check` | Looks for errors without running it |
| `vampire test` | Runs the tests |
| `vampire format` | Tidies up the code |
| `vampire debug` | Runs it line by line |
| `vampire profile` | Shows which function takes the longest |
| `vampire memory` | Shows who uses the memory |
| `vampire build` | Creates an optimized executable |
| `vampire export` | Leaves the game [ready to share](publish.md) |
| `vampire serve folder` | Shows an exported web game in your browser |
| `vampire doc` | Creates pages with the documentation of your code |
| `vampire map` | Summarizes a file. `vampire map audio` shows what a library has |
| `vampire libs` | Lists the libraries |
| `vampire guide en` | Shows the language guide in the terminal |
| `vampire setup` | Downloads what is needed to create programs |
| `vampire add` `install` `update` `remove` | [Libraries by other people](#libraries-by-other-people) |

## Visual Studio Code

The extension gives you colors, suggestions while you write, errors as you type, the type of anything under the mouse, jumping to definitions, formatting, and buttons to run, test and debug.

Download `vampire-vscode.vsix` from the [latest release](https://github.com/sisinoirtech/vampire/releases/latest), and in VS Code open Extensions, the `...` menu, “Install from VSIX”.

Other editors can use `vampire lsp`, which speaks the Language Server Protocol, and `vampire debug --dap` for debugging.

## Finding a problem

`vampire debug` stops at each line and shows the variables.

| | |
|---|---|
| `n` | Next line |
| `s` | Go into the function |
| `o` | Go out of the function |
| `c` | Continue |
| `b 12` | Stop at line 12 |
| `v` | See the variables |
| `w` | See where you are |
| `q` | Quit |

In VS Code, click to the left of a line to place a stop and press F5.

To see inside a game while you play it there are the libraries `debug_draw`, `console`, `inspector` and `profiler`. `crash_report` writes down what happened if a player's game closes by itself.

## Libraries by other people

A library is a git repository with a `.vamp` file named like it.

```bash
vampire add ana/caves
```

It is downloaded into `packages/caves` and you use it with `import caves`. The exact version is written in `vampire.toml`, so everyone who works on the project uses the same one: `vampire install` downloads the ones that are missing.

Read the permissions a library asks for before using it. They are in its header, and your program has to declare them too.

## Documentation of your code

Comments above a function, a struct or a field become its documentation.

```bash
vampire doc
```

`vampire doc --markdown` writes it as text files, and `vampire doc --libs` does it for the libraries that come with Vampire.

## Settings

| Environment variable | What it changes |
|---|---|
| `CC` | Which C compiler to use |
| `VAMPIRE_CFLAGS` | More options for that compiler |
| `VAMPIRE_CACHE_DIR` | Where compiled programs are kept. Empty, it keeps none |
| `VAMPIRE_HOME` | Where `vampire setup` puts what it downloads |

`vampire clean` deletes the compiled programs it keeps.
