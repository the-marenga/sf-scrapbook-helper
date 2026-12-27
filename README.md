# <img src="https://github.com/the-marenga/sf-scrapbook-helper/assets/107524538/e7bb7198-8f3f-434b-af4b-060269977d33" width="75" alt="Logo">  S&F Scrapbook Helper
![Build Status](https://img.shields.io/github/actions/workflow/status/the-marenga/sf-scrapbook-helper/rust.yml?branch=main) [![Rust](https://img.shields.io/badge/built%20with-Rust-CE422B?logo=rust&logoColor=white&labelColor=1F1F1F)](https://www.rust-lang.org/) [![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT) [![Github All Releases](https://img.shields.io/github/downloads/the-marenga/sf-scrapbook-helper/total?logo=github)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest) [<img src='https://storage.ko-fi.com/cdn/kofi3.png?v=3' height='20'>](https://ko-fi.com/J3J0ULD4J)

Find players wearing items you haven't collected yet. Attack the best target manually (which may cost a mushroom), or enable auto-battle to attack automatically whenever your arena fight is free. Supports multiple normal, SF, Google and Steam accounts simultaneously.

<img width="912" alt="Scrapbook view for a character, showing targets and filters" src="assets/account_view.png">

## Hall of Fame Data

The HoF is initially fetched from a recent snapshot of the server. If you want a more recent version, you can crawl the server data yourself via the gear icon in the top-left corner. From there, you may clear the existing data, which will start re-crawling the server. You can also filter which players to crawl from that interface. Note that the S&F servers limit crawling to 200 req/min, so crawling an entire server might take a while.

## Install

### Prebuilt binary

Download for your platform:

[![Download for Windows x64](https://img.shields.io/badge/Download-Windows%20x64-0078D4?style=for-the-badge&logo=data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNCAyNCI+PHBhdGggZmlsbD0iI2ZmZiIgZD0iTTAgMy40NDlMOS43NSAyLjF2OS40NTFIMG0xMC45NDktOS42MDJMMjQgMHYxMS40SDEwLjk0OU0wIDEyLjZoOS43NXY5LjQ1MUwwIDIwLjY5OU0xMC45NDkgMTIuNkgyNFYyNGwtMTIuOS0xLjgwMSIvPjwvc3ZnPg==)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest/download/sf-scrapbook-helper-windows-x64.zip)

[![Download for Linux x64](https://img.shields.io/badge/Download-Linux%20x64-FCC624?style=for-the-badge&logo=linux&logoColor=black)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest/download/sf-scrapbook-helper-linux-x64.tar.gz)

[![Download for macOS Apple Silicon](https://img.shields.io/badge/Download-macOS%20Apple%20Silicon-000000?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest/download/sf-scrapbook-helper-macos-arm64.zip)

[![Download for macOS Intel](https://img.shields.io/badge/Download-macOS%20Intel-000000?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest/download/sf-scrapbook-helper-macos-x64.zip)

Extract the archive and run the binary.

**macOS:** the binary is unsigned, so Gatekeeper blocks it. Clear the quarantine flag once before running:

```sh
xattr -d com.apple.quarantine ./sf-scrapbook-helper
./sf-scrapbook-helper
```

### Build from source

Requires a recent Rust toolchain.

```sh
git clone https://github.com/the-marenga/sf-scrapbook-helper.git
cd sf-scrapbook-helper
cargo build --release --locked
./target/release/sf-scrapbook-helper
```

## Privacy Notice
If you want to have your account data (username+equipment) removed from the online HoF data set, or you represent playagames and you have an issue with the HoF data being shared at all, feel free to open an issue, or contact me via:

`remove_hof@marenga.dev`

## Support
- **Found a bug?** Open a [bug report](https://github.com/the-marenga/sf-scrapbook-helper/issues/new?template=bug_report.md).
- **Have an idea?** Open a [feature request](https://github.com/the-marenga/sf-scrapbook-helper/issues/new?template=feature-request.md).
- **Enjoying the tool?** You can [buy me a coffee](https://ko-fi.com/J3J0ULD4J) to support development.

## Disclaimer
Not affiliated with Shakes & Fidget or Playa Games.