# Function String Associate

A [Binary Ninja](https://binary.ninja/) plugin to associate strings with the
functions that reference them.

## Description

This plugin scans all strings in a binary and identifies where they are
referenced in the code (both direct and indirect references). It then:

1. Adds a comment at the instruction or data reference location indicating the
   string content.
2. Adds a summary comment to the function itself, listing all strings it
   references.
3. Propagates these comments to data references (like vtables) that point to the
   function.

## Features

- **Automated String Correlation**: Quickly see what strings a function uses
  without manually tracing references.
- **Reference Tagging**: Marks specific instructions that reference strings.
- **Summary Comments**: Functions get a "strings: ..." comment for a quick
  overview.
- **Indirect Reference Support**: Handles strings referenced via data pointers.

## Installation

### Building

1. Clone the repository.
2. Build the plugin:
   ```bash
   cargo build --release
   ```
3. Copy the resulting library to your Binary Ninja plugins folder:
    - **Linux**: `~/.binaryninja/plugins/`
    - **macOS**: `~/Library/Application Support/Binary Ninja/plugins/`
    - **Windows**: `%APPDATA%\Binary Ninja\plugins\`

## Usage

1. Open a binary in Binary Ninja.
2. Right-click or use the Command Palette (`Ctrl+P` or `Cmd+P`).
3. Select **Function String Associate > Apply**.
4. A settings dialog will appear. Choose whether to apply comments to:
    - **Function calls/references**: Direct string usage in code.
    - **Indirect references**: Strings referenced via data pointers (vtables).
    - **Function starts**: Summary comments listing all strings used by the
      function.
5. Click OK to process the binary.
6. Select **Function String Associate > Clear** to remove the comments added by
   the plugin.

## License

This project is licensed under the [GNU General Public License v3.0](LICENSE).
