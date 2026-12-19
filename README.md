***J***u***st*** ***Ri***<sup><sup>[?]</sup></sup>a***d*** is a bare-bones CLI tool that uses the browser that already comes with your OS to read EPUB files.

<img height="500" alt="screenshot" src="https://github.com/user-attachments/assets/2c86d6c0-b011-463e-8d1e-e40e91673883" />


## Download
| [Windows](https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-windows.exe)[^1] | [Linux](https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-linux)[^1] | [MacOS (arm)](https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-macos-aarch64) | [MacOS (x86)](https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-macos-x86_64)
| - | - | - | - |

## Compile
1. Install [rust](https://rust-lang.org/tools/install/)
2. `git clone https://github.com/yusuf-suterwala/jstrid.git`
3. `cd jstrid`
4. `cargo build -r`
5. Wait 200 years because ✨*rust*✨
6. Copy `./target/release/jstrid` to anywhere in your `$PATH`. 

## Usage
For CLI usage run `jstrid -h`.

### GUI
| Key | Purpose |
|-----|--------|
| <kbd>→</kbd> | Go to next page/chapter in spline |
| <kbd>←</kbd> | Go to previous page/chapter spline |
| <kbd>Ctrl</kbd> or <kbd>⌘</kbd> + <kbd>q</kbd> | Quit the program |   

## Config
### Required
Set up a config folder and resume folder by running:
```sh
mkdir %HOME/.config/jstrid/resume
```

### Highly Recommended
Put your preferred css style in `%HOME/.config/jstrid/custom.css`. Without it, the program will only use the default style that come with the EPUB.
If you don't have a preferred look, use [this](https://gist.github.com/yusuf-suterwala/49e71933e8fec5f77e7a78a59e5ad6e4) as the base and customize it your liking. 

## AI disclosure
| [AI:R](http://0rwx.com) | I have used Brave Leo, Google Gemini 4 Hydrogen, and DeepSeek v4.1 Flash (via OpenCode) for research, suggestions, and help with bugs or errors. However, all code is written and tested by me.  |
| - | - |

[^1]: Only fully tested on MacOS.
