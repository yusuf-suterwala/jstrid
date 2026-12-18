***J***u***st*** ***Ri***<sup><sup>[?]</sup></sup>a***d*** is a bare-bones CLI tool that uses the browser that already comes with your OS to read EPUB files.

## Download
<table>
<tr>
  <td><a href="https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-windows.exe">Windows</a></td>
  <td><a href="https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-linux">Linux</a></td>
  <td><a href="https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-macos-aarch64">MacOS (arm)</a></td>
  <td><a href="https://github.com/yusuf-suterwala/jstrid/releases/download/latest/jstrid-macos-x86_64">MacOS (x86)</a></td>
</table>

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
<table>
<tr><td><kbd>→</kbd></td><td>Go to next page/chapter in spline</td></tr>
<tr><td><kbd>←</kbd></td><td>Go to previous page/chapter spline</td></tr>
<tr><td><kbd>Ctrl</kbd> or <kbd>⌘</kbd> + <kbd>q</kbd> </td><td>Quit the program</td></tr>
</table>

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
| ----------------------- | ------------------------------------------------------------------------------------------------ |
