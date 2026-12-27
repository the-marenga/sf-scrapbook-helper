# <img src="https://github.com/the-marenga/sf-scrapbook-helper/assets/107524538/e7bb7198-8f3f-434b-af4b-060269977d33" width="75" alt="Logo">  S&F Scrapbook Helper
![Build Status](https://img.shields.io/github/actions/workflow/status/the-marenga/sf-scrapbook-helper/rust.yml?branch=main)  [![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](https://opensource.org/licenses/MIT) [![Github All Releases](https://img.shields.io/github/downloads/the-marenga/sf-scrapbook-helper/total?logo=github)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest) [<img src='https://storage.ko-fi.com/cdn/kofi3.png?v=3' height='20'>](https://ko-fi.com/J3J0ULD4J)

Find the players with the most items, that you have not yet collected. You can either attack the best players manually (which might cost a mushroom), or click the automate button to battle the best character as soon as it is free.

Supports multiple normal, SF, Google and Steam accounts simultaneously.

The HoF will initially be fetched from a recent snapshot of the server. If you want a more recent version, you can crawl the server data yourself via the buttons on the left side. If you want to pause the progress, you can store this crawling progress to disk and restore it at a later date.

<img width="912" alt="Screenshot of the S&F Scrapbook Helper UI" src="https://github.com/the-marenga/sf-scrapbook-helper/assets/107524538/64c6be2b-2e60-4a16-99a6-37db6443fcb8">

## Install

### Prebuilt binary

Download for your platform:

[![Download for Windows x64](https://img.shields.io/badge/Download-Windows%20x64-0078D4?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/the-marenga/sf-scrapbook-helper/releases/latest/download/sf-scrapbook-helper-windows-x64.zip)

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

Requires a recent Rust toolchain (edition 2024, i.e. Rust 1.85+).

```sh
git clone https://github.com/the-marenga/sf-scrapbook-helper.git
cd sf-scrapbook-helper
cargo build --release --locked
./target/release/sf-scrapbook-helper
```

## Privacy Notice
If you want to have your account data (username+equipment) removed from the online HoF data set, or you represent playagames and you have an issue with the HoF data being shared at all, feel free to open an issue, or contact me via:

`remove_hof@marenga.dev`
