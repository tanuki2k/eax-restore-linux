//! What the panel's tests share, here and in the terminal app's drawing tests.

use super::*;

pub fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code)
}

pub fn touch(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A Steam game with a prefix, as the integration tests' fake world has.
pub fn steam_game(home: &Path) -> PathBuf {
    let steam = home.join(".local/share/Steam/steamapps");
    touch(
        &steam.join("appmanifest_424242.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"424242\"\n\t\"name\"\t\t\"Test Game\"\n\t\"installdir\"\t\t\"Test Game\"\n}\n",
    );
    touch(
        &steam.join("libraryfolders.vdf"),
        &format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            steam.parent().unwrap().display()
        ),
    );
    std::fs::create_dir_all(steam.join("compatdata/424242/pfx/drive_c/windows/syswow64")).unwrap();
    let game = steam.join("common/Test Game");
    let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/pe32.exe");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::copy(exe, game.join("game.exe")).unwrap();
    game
}

pub fn pick(p: &mut Panel, kind: RowKind, option: usize) {
    p.focus = p
        .items()
        .iter()
        .position(|i| match i {
            Item::Choice(si, ri) => p.choice(*si, *ri).kind == kind,
            _ => false,
        })
        .unwrap();
    p.handle_key(key(KeyCode::Enter));
    let at = p.list.unwrap();
    for _ in 0..at {
        p.handle_key(key(KeyCode::Up));
    }
    for _ in 0..option {
        p.handle_key(key(KeyCode::Down));
    }
    p.handle_key(key(KeyCode::Enter));
}

/// A page in the middle of a run, with both ends of the worker's channels.
pub fn running_page() -> (
    tempfile::TempDir,
    Panel,
    std::sync::mpsc::Sender<run::Msg>,
    Receiver<run::Answer>,
) {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let game = steam_game(&home);
    let mut p = Panel::open("Test Game", &game, None, &home);
    let (view, tx, answers) = run::RunView::fake();
    p.screen = Screen::Run(view);
    (tmp, p, tx, answers)
}

/// The fake Steam game with its prefix found, ready to install.
pub fn ready(home: &Path) -> Panel {
    let game = steam_game(home);
    let mut p = Panel::open("Test Game", &game, None, home);
    p.facts.prefix = Some(home.join(".local/share/Steam/steamapps/compatdata/424242/pfx"));
    p.build();
    p
}

/// A game that has the fix, as the Apply tests set one up.
pub fn installed(home: &Path) -> Panel {
    let game = steam_game(home);
    touch(&game.join("alsoft.ini"), "[general]\nchannels=surround51\n");
    // DSOAL's dll has its name inside, which is how an uninstall knows it.
    touch(&game.join("dsound.dll"), "DSOAL");
    touch(
        &game.join(crate::engine::manifest::FILE_NAME),
        &format!(
            "{}\n{g}/dsound.dll\n{g}/alsoft.ini\n",
            crate::engine::manifest::HEADER,
            g = game.display()
        ),
    );
    Panel::open("Test Game", &game, None, home)
}

pub fn fix(title: &str, status: Status, keys: &[&str]) -> Fix {
    use crate::engine::config::Value;
    use crate::engine::game_settings::ViewRow;
    Fix {
        category: Category::Optional,
        index: 0,
        title: title.into(),
        reason: String::new(),
        follow_up: String::new(),
        untested: false,
        status,
        plan: Vec::new(),
        view: keys
            .iter()
            .map(|k| ViewRow {
                path: PathBuf::from("/g/autoexec.cfg"),
                section: String::new(),
                key: k.to_string(),
                old: None,
                new: Value::text("1"),
            })
            .collect(),
        missing_file: Some("Quake4Config.cfg".into()),
        absent_files: Vec::new(),
        files: Vec::new(),
    }
}

pub fn profile(eax: &str) -> crate::db::Game {
    crate::db::Database::parse(&format!(
        r#"{{"games":[{{"id":"t","name":"Test Game EE","stores":{{"steam":{{"id":424242}}}},
          "eax":{eax}}}]}}"#
    ))
    .unwrap()
    .games
    .remove(0)
}

pub fn pick_focus(p: &mut Panel, kind: RowKind) {
    p.focus = p
        .items()
        .iter()
        .position(|i| matches!(i, Item::Choice(si, ri) if p.choice(*si, *ri).kind == kind))
        .unwrap();
}
