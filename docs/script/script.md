# The script

*About the script. For the window version, see [EAX Restore](../app/gui.md).*

`eax-restore-linux.sh` restores EAX in a terminal. It asks its questions first and changes nothing until you answer "Proceed?". Its version numbers are separate from the app's.

## Install

You need `curl`, `unzip`, `file`, `grep`, `awk` and `jq`, plus `protontricks` for Steam games or `winetricks` and `wine` for GOG games. The script checks for them when it starts and offers to install what's missing on apt, pacman and dnf systems. On other distros it asks you to install them yourself, and on SteamOS it points you to Discover.

```bash
curl -LO https://github.com/tanuki2k/eax-restore-linux/raw/main/eax-restore-linux.sh
chmod +x eax-restore-linux.sh
./eax-restore-linux.sh
```

`--help` and `--version` print and exit without starting anything. The file you download is a small launcher. Each time you run it, it fetches the latest release, checks it against the release's `.sha256` and runs it, so you need a connection.

## Steam Deck

In Desktop Mode you can skip the terminal.

1. Switch to Desktop Mode and download `eax-restore-linux.desktop` from the [latest script release](https://github.com/tanuki2k/eax-restore-linux/releases/latest) to your Desktop or Downloads folder.
2. In Dolphin, right-click it, open Properties → Permissions and turn on **Allow Executing File as Program**.
3. Double-click it and choose **Execute**.

The launcher downloads the newest script to `~/eax-restore-linux.sh` and runs it in a terminal. The script refuses to run in Gaming Mode.

## Uninstall

Run the script, choose **[U]ninstall the EAX fix** and give it the game's folder. [How it works](how-it-works.md#uninstalling) says what it removes and restores.

## More

* [Your first install with the script](first-install.md)
* [How it works](how-it-works.md)
* [Library scanning](library-scanning.md)
* [Environment variables](environment-variables.md)
* [Troubleshooting](../shared/troubleshooting.md)
