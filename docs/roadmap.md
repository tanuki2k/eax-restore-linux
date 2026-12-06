# Roadmap

This is where the project is heading. Nothing here has a date, and the order can change as things turn out harder or easier than expected. If you'd like to help, the [Add a game tutorial](tutorials/add-a-game.md) is the quickest way in.

## Keep adding games to the database

The database covers only some of the games that used EAX. The plan is to keep adding games, and to rate the Unknown ones as people check them on real installs. A game that's in the database shows up in the library scan, and the install can set it up without guessing.

## Turn EAX on automatically for more games

When a game's entry lists the setting that switches EAX on, the install changes it for you. Some entries don't list one yet. For those games the install puts the files in place and leaves you to look for the option in the game's menu, if it has one. The plan is to add the missing settings, so the install can enable EAX in those games too.

## Better docs and tutorials

The wiki has two short tutorials, one for installing the fix and one for adding a game. The plan is to turn them into proper walkthroughs: one for using the script from the first run to a working game, and one for using the profile editor from an empty entry to a pull request. They should make sense to someone who has never opened the project before.

## A profile editor that runs on its own

The profile editor is a web page you start from a terminal inside a clone of the repository. The desktop app now has its own Editor mode with forms, so editing a profile doesn't need a development setup. Sending a profile in to the project from the app is still to come.

## A desktop app alongside the script

A desktop app is being built on the `dev` branch. It has a library of your games, which you can browse as a grid or a list, and a page for each game. From there you can install the fix, change its settings and uninstall it. It also has an Editor mode, off by default, for changing game profiles, with forms for every part of a profile. The screens now share one set of parts and follow the design mockups. The next piece of work is sending a profile in from the app. It's a separate download, and it isn't part of a release yet.

The script stays, and it keeps getting fixes. The full-screen text interface on `dev` was an experiment. It's likely to be dropped once the app can do everything it does.
