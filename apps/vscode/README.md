# CircuitPR for VS Code

Open a Rust file in a trusted local workspace and run the CircuitPR command (`circuitpr.show`) from the editor menu or command palette. Set `circuitpr.binary` to the executable path if it is not on PATH. The extension starts one local UI process per workspace folder and closes it on deactivation. It opens the selected file and line in your default browser.

The browser can link back with `vscode://circuitpr.circuitpr/open?file=src%2Flib.rs&line=12&end=15&rev=FULL_COMMIT_SHA`. Paths are relative to a workspace folder. A full commit hash selects historical content when the working document differs. The historical document is read only. If a revision is omitted, navigation requires a saved buffer.

## Local package

Run `npm test` and `npm run package` here. Packaging requires the system `zip` utility. Install the resulting VSIX with **Extensions: Install from VSIX** in VS Code if desired.

## Edit coordination

The extension launches the server with `--editor` and keeps stdin open. The server sends a line `CIRCUIT_CHECK={"id":"request-id","files":["src/lib.rs"]}` before applying or undoing a patch. The extension responds on stdin with one JSON line `{"id":"request-id","blocked":["src/lib.rs"]}`. An empty array allows the server to proceed. The extension never sends document contents or saves buffers.

The extension checks disk readability and compares open documents against disk, including their dirty flag and version. Changes during the check conservatively block the request. Unreadable or invalid paths are blocked. The server must still check the patch base immediately before writing, and reject a missing or malformed response. A response describes the check at that moment and cannot prevent subsequent editor changes. For new files the server supplies an optional `new_files` array, a subset of `files`. The extension verifies that these paths do not exist and have no open buffers. Existing files still require a readable base.
