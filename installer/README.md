# The installer

NSIS makes `Clankemon-Setup-<version>.exe` from `clankemon.nsi`. [Nobody can download one yet](../docs/program/releasing.md).

- **It installs only for you,** into `%LOCALAPPDATA%\Programs\Clankemon`, so nobody has to be an administrator.
- **Before uninstalling, it runs `clankemon.exe --leave`.** That disconnects all agents, also those in WSL.
- **Your clankemon in `~/.clankemon` stay,** unless you say that they should go too.
- **`THIRD-PARTY-LICENSES.txt` lands beside the program.** [`clankemon-tools licenses`](../docs/program/releasing.md#the-licenses-of-others) makes it each time.
- **The icon** comes from `crates/clankemon/icon/`: `icon.svg` for 48 pixels and more, and a drawing of its own for each smaller size (`icon-small.svg` for 32, `icon-smaller.svg` for 24 and 20, `icon-tiny.svg` for 16). After a change, run `cargo run -p clankemon-tools -- pictures icon`. It also makes the favicons of the website.
