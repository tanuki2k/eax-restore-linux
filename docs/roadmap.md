# Roadmap

This is where the project is heading. Nothing here has a date, and the order can change as things turn out harder or easier than expected. If you'd like to help, the [Add a game tutorial](database/add-a-game.md) is the quickest way in.

## Keep adding games to the database

The database covers only some of the games that used EAX. The plan is to keep adding games, and to rate the Unknown ones as people check them on real installs. A game that's in the database shows up in the library scan, and the install can set it up without guessing.

## Turn EAX on automatically for more games

When a game's entry lists the setting that switches EAX on, the install changes it for you. Some entries don't list one yet. For those games the install puts the files in place and leaves you to look for the option in the game's menu, if it has one. The plan is to add the missing settings, so the install can enable EAX in those games too.

## Better docs and tutorials

The wiki has short tutorials for a first install, with the app or the script, and for adding a game. The plan is to turn them into proper walkthroughs: one for using the script from the first run to a working game, and one for using the profile editor from an empty entry to a pull request. They should make sense to someone who has never opened the project before.

## The app and the script

[EAX Restore](app/gui.md), the desktop app, and [the script](script/script.md) are released separately, each with its own version numbers. The next step for the app is testing it against more real installs. The script stays, and it keeps getting fixes. An earlier terminal app is no longer developed, and it's archived at [eax-restore-tui](https://github.com/tanuki2k/eax-restore-tui).

## Controller support in the app

The plan is to make [EAX Restore](app/gui.md) usable with a controller, so you can browse your games, restore EAX and uninstall it without a mouse or keyboard. This is mainly to improve Steam Deck support.
