# Roadmap

This is where the project is heading. Nothing here has a date, and the order can change as things turn out harder or easier than expected. If you'd like to help, the [Add a game tutorial](tutorials/add-a-game.md) is the quickest way in.

## Keep adding games to the database

The database covers only some of the games that used EAX. The plan is to keep adding games, and to rate the Unknown ones as people check them on real installs. A game that's in the database shows up in the library scan, and the install can set it up without guessing.

## Turn EAX on automatically for more games

When a game's entry lists the setting that switches EAX on, the install changes it for you. Some entries don't list one yet. For those games the install puts the files in place and leaves you to look for the option in the game's menu, if it has one. The plan is to add the missing settings, so the install can enable EAX in those games too.

## Better docs and tutorials

The wiki has two short tutorials, one for installing the fix and one for adding a game. The plan is to turn them into proper walkthroughs: one for using the script from the first run to a working game, and one for using the profile editor from an empty entry to a pull request. They should make sense to someone who has never opened the project before.

## A desktop app alongside the script

[EAX Restore](gui.md), the desktop app, is an early preview built from the `dev` branch. You can browse your games, install the fix, change its settings and uninstall it, and write game profiles and send them in. It's a separate download, and it isn't part of a stable release yet.

The next steps are testing it against more real installs, redesigning the profile editor's preview of a profile, and giving it its own stable release.

The script stays, and it keeps getting fixes. An earlier terminal app is no longer developed, and it's archived at [eax-restore-tui](https://github.com/tanuki2k/eax-restore-tui).
