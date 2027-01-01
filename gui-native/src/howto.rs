//! The animated walkthrough beside a gate's steps: an abstract launcher drawn as boxes,
//! and the clicks that get the user through it. `ui/howto.slint` draws a frame.

use std::cell::{Cell, RefCell};

use eax_restore_gui_backend::status::HowTo;
use slint::{Color, ComponentHandle, ModelRc, VecModel};

use crate::{App, HowToView, Motion, Shape};

/// Seconds per click, how much of that the pointer spends moving, and the rest at the end.
const STEP: f32 = 1.35;
const MOVE: f32 = 0.8;
const HOLD: f32 = 2.2;
const TICK: f32 = 0.033;
const START: (f32, f32) = (360.0, 270.0);
/// The abstract cover that stands for the user's game.
const MINE: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    SteamLinuxBranch,
    SteamLinux,
    SteamRollback,
    Heroic,
    Irori,
}

/// What a click leaves on screen.
#[derive(Clone, Copy, Default)]
struct State {
    menu: bool,
    sub: bool,
    win: u8,
    list: bool,
    proton: bool,
    branch: bool,
    download: u8,
    play: bool,
    running: bool,
    page: bool,
    panel: bool,
    modal: bool,
    more: bool,
    pin: bool,
    ver: bool,
    done: bool,
}

const GENERAL: u8 = 1;
const COMPAT: u8 = 2;
const BETA: u8 = 3;

/// The step it belongs to, what's clicked (none for a wait) and the change it makes.
type Act = (i32, Option<&'static str>, fn(&mut State));

fn acts(scene: Scene) -> Vec<Act> {
    let mut a: Vec<Act> = Vec::new();
    let steam = matches!(
        scene,
        Scene::SteamLinuxBranch | Scene::SteamLinux | Scene::SteamRollback
    );
    if steam {
        a.push((0, Some("game"), |s| s.menu = true));
        a.push((0, Some("props"), |s| {
            s.menu = false;
            s.win = GENERAL;
        }));
    }
    if matches!(scene, Scene::SteamLinuxBranch | Scene::SteamLinux) {
        a.push((1, Some("compat"), |s| s.win = COMPAT));
        a.push((1, Some("tool"), |s| s.list = true));
        a.push((1, Some("proton"), |s| {
            s.list = false;
            s.proton = true;
        }));
    }
    let branch = |a: &mut Vec<Act>, step| {
        a.push((step, Some("beta"), |s| {
            s.win = BETA;
            s.list = false;
        }));
        a.push((step, Some("branch"), |s| s.list = true));
        a.push((step, Some("pick"), |s| {
            s.list = false;
            s.branch = true;
            s.download = 1;
        }));
        a.push((step, None, |s| s.download = 2));
    };
    let launch = |a: &mut Vec<Act>, step| {
        a.push((step, Some("game"), |s| {
            s.play = true;
            s.download = 0;
        }));
        a.push((step, Some("play"), |s| {
            s.play = false;
            s.running = true;
        }));
        a.push((step, Some("quit"), |s| s.running = false));
    };
    match scene {
        Scene::SteamLinuxBranch => {
            branch(&mut a, 2);
            a.push((3, Some("close"), |s| {
                s.win = 0;
                s.download = 0;
            }));
            launch(&mut a, 3);
        }
        Scene::SteamLinux => {
            a.push((2, Some("close"), |s| {
                s.win = 0;
                s.download = 1;
            }));
            a.push((2, None, |s| s.download = 2));
            launch(&mut a, 3);
        }
        Scene::SteamRollback => {
            branch(&mut a, 1);
            a.push((2, Some("close"), |s| {
                s.win = 0;
                s.download = 0;
            }));
        }
        Scene::Heroic => {
            a.push((0, Some("game"), |s| s.page = true));
            a.push((1, Some("dots"), |s| s.menu = true));
            a.push((1, Some("modify"), |s| {
                s.menu = false;
                s.modal = true;
            }));
            a.push((2, Some("pin"), |s| s.pin = true));
            a.push((3, Some("ver"), |s| s.list = true));
            a.push((3, Some("old"), |s| {
                s.list = false;
                s.ver = true;
            }));
            a.push((3, Some("apply"), |s| {
                s.modal = false;
                s.download = 1;
            }));
            a.push((3, None, |s| s.download = 2));
            a.push((4, None, |s| {
                s.download = 0;
                s.done = true;
            }));
        }
        Scene::Irori => {
            a.push((0, Some("game"), |s| s.panel = true));
            a.push((1, Some("arrow"), |s| s.menu = true));
            a.push((1, Some("manage"), |s| s.sub = true));
            a.push((1, Some("modify"), |s| {
                s.menu = false;
                s.sub = false;
                s.modal = true;
            }));
            a.push((2, Some("more"), |s| s.more = true));
            a.push((2, Some("pin"), |s| s.pin = true));
            a.push((3, Some("ver"), |s| s.list = true));
            a.push((3, Some("old"), |s| {
                s.list = false;
                s.ver = true;
            }));
            a.push((4, Some("save"), |s| {
                s.modal = false;
                s.download = 1;
            }));
            a.push((4, None, |s| s.download = 2));
            a.push((4, None, |s| {
                s.download = 0;
                s.done = true;
            }));
        }
    }
    a
}

/// How many steps the scene walks through: a dialog listing another number isn't highlighted.
fn step_count(scene: Scene) -> usize {
    match scene {
        Scene::SteamRollback => 3,
        Scene::SteamLinuxBranch | Scene::SteamLinux => 4,
        Scene::Heroic => 5,
        Scene::Irori => 6,
    }
}

/// One box of a frame; `id` names it as a click target.
#[derive(Clone, Default)]
struct B {
    id: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: u32,
    radius: f32,
    border: u32,
    text: String,
    ink: u32,
    size: f32,
    bold: bool,
    centred: bool,
}

impl B {
    fn text(mut self, text: impl Into<String>, ink: u32) -> B {
        self.text = text.into();
        self.ink = ink;
        self
    }
    fn id(mut self, id: &'static str) -> B {
        self.id = id;
        self
    }
    fn edge(mut self, border: u32) -> B {
        self.border = border;
        self
    }
    fn size(mut self, size: f32) -> B {
        self.size = size;
        self
    }
    fn bold(mut self) -> B {
        self.bold = true;
        self
    }
    fn centred(mut self) -> B {
        self.centred = true;
        self
    }
}

// Colours are 0xRRGGBBAA.
const WHITE: u32 = 0xd5d9f0ff;
const BAR: u32 = 0xffffff26;

#[derive(Default)]
struct Canvas(Vec<B>);

impl Canvas {
    fn add(&mut self, x: f32, y: f32, w: f32, h: f32, fill: u32) -> &mut B {
        self.0.push(B {
            x,
            y,
            w,
            h,
            fill,
            radius: 4.0,
            size: 11.0,
            ..Default::default()
        });
        self.0.last_mut().unwrap()
    }
    fn put(&mut self, x: f32, y: f32, w: f32, h: f32, fill: u32, f: impl FnOnce(B) -> B) {
        let b = self.add(x, y, w, h, fill);
        *b = f(std::mem::take(b));
    }
    fn bar(&mut self, x: f32, y: f32, w: f32, fill: u32) {
        self.add(x, y, w, 6.0, fill).radius = 3.0;
    }
    fn label(&mut self, x: f32, y: f32, text: &str, ink: u32) {
        self.put(x, y, 220.0, 17.0, 0, |b| b.text(text, ink));
    }
    fn dropdown(&mut self, x: f32, y: f32, w: f32, fill: u32, text: &str, id: &'static str) {
        self.put(x, y, w, 24.0, fill, |b| b.text(text, WHITE).id(id));
        self.put(x + w - 20.0, y, 14.0, 24.0, 0, |b| b.text("▾", WHITE));
    }
    /// The bar along the bottom: 1 while downloading, 2 when it's done, 0 for none.
    fn download(&mut self, state: u8) {
        if state == 0 {
            return;
        }
        self.add(0.0, 272.0, 440.0, 28.0, 0x11151bff);
        let said = if state == 2 {
            "Download complete"
        } else {
            "Downloading"
        };
        self.label(16.0, 278.0, said, WHITE);
        self.bar(160.0, 283.0, 260.0, BAR);
        self.put(160.0, 283.0, 260.0, 6.0, 0x59d3a2ff, |b| b.id("progress"));
    }
    fn tick(&mut self, x: f32, y: f32, on: bool, fill: u32) {
        self.put(x, y, 14.0, 14.0, if on { fill } else { 0x00000044 }, |b| {
            b.text(if on { "✓" } else { "" }, 0x111111ff)
                .edge(0xffffff55)
                .centred()
                .id("pin")
        });
    }
    /// An abstract cover: a ground, one shape and a plinth with a title bar.
    fn cover(&mut self, x: f32, y: f32, w: f32, h: f32, i: usize, id: &'static str) {
        const ART: [[u32; 3]; 8] = [
            [0x31566bff, 0xe8b35aff, 0x1f3b4cff],
            [0x6b3f55ff, 0xf08a70ff, 0x47293aff],
            [0x355e4aff, 0xa8d68aff, 0x22402fff],
            [0x4d4a7aff, 0x8fd3e8ff, 0x33304fff],
            [0x7a5236ff, 0xf2d27aff, 0x523522ff],
            [0x2f4858ff, 0x7fc8a9ff, 0x1d2f3aff],
            [0x62404aff, 0xe6a3b8ff, 0x40272fff],
            [0x45596bff, 0xf4a259ff, 0x2c3a47ff],
        ];
        let [ground, shape, plinth] = ART[i % 8];
        self.put(x, y, w, h, ground, |b| b.id(id));
        let d = w * (0.45 + (i % 3) as f32 * 0.1);
        let round = if i % 2 == 1 { d / 2.0 } else { 4.0 };
        self.add(x + (w - d) / 2.0, y + h * 0.15, d, d.min(h * 0.55), shape)
            .radius = round;
        self.add(x, y + h * 0.7, w, h * 0.3, plinth);
        self.bar(x + 8.0, y + h * 0.82, w * 0.55, 0xffffffaa);
    }
}

fn steam(s: State, branch: &str, no_beta: bool) -> Vec<B> {
    const FIELD: u32 = 0x3b4452ff;
    const ROW: u32 = 0x2b3240ff;
    const SELECTED: u32 = 0x465063ff;
    let mut c = Canvas::default();
    c.add(0.0, 0.0, 440.0, 300.0, 0x1b2028ff);
    c.bar(16.0, 16.0, 44.0, BAR);
    c.bar(76.0, 16.0, 60.0, 0x5aa9ffff);
    c.bar(152.0, 16.0, 72.0, BAR);
    for i in 0..10 {
        let (x, y) = (16.0 + (i % 5) as f32 * 84.0, 42.0 + (i / 5) as f32 * 116.0);
        let id = if i == MINE { "game" } else { "" };
        c.cover(x, y, 74.0, 104.0, i, id);
    }
    if s.menu {
        c.add(128.0, 108.0, 124.0, 116.0, 0x39414eff);
        for (y, w) in [(122.0, 60.0), (144.0, 90.0), (166.0, 48.0)] {
            c.bar(141.0, y, w, BAR);
        }
        c.put(133.0, 194.0, 114.0, 22.0, 0x39414eff, |b| {
            b.text("Properties", WHITE).id("props")
        });
    }
    if s.win != 0 {
        c.put(36.0, 30.0, 368.0, 240.0, 0x232935ff, |b| b.edge(0x4a5364ff));
        c.add(37.0, 31.0, 112.0, 238.0, 0x2c3341ff);
        c.add(49.0, 46.0, 80.0, 9.0, 0x5aa9ffff);
        let mut tab = |y, name: &str, id, win| {
            let fill = if s.win == win { SELECTED } else { 0 };
            c.put(37.0, y, 112.0, 26.0, fill, |b| {
                b.text(name, WHITE).id(id).size(10.0)
            });
        };
        tab(70.0, "General", "general", GENERAL);
        tab(96.0, "Compatibility", "compat", COMPAT);
        if no_beta {
            c.bar(49.0, 132.0, 66.0, BAR);
        } else {
            let fill = if s.win == BETA { SELECTED } else { 0 };
            c.put(37.0, 122.0, 112.0, 26.0, fill, |b| {
                b.text("Game Versions & Betas", WHITE).id("beta").size(10.0)
            });
        }
        c.bar(49.0, 160.0, 52.0, BAR);
        c.bar(49.0, 184.0, 74.0, BAR);
        c.put(380.0, 36.0, 18.0, 18.0, SELECTED, |b| {
            b.text("×", WHITE).centred().id("close")
        });
        if s.win == GENERAL {
            c.add(162.0, 48.0, 80.0, 10.0, 0xffffff40);
            for (y, h) in [(76.0, 40.0), (122.0, 40.0), (168.0, 70.0)] {
                c.add(160.0, y, 230.0, h, ROW);
            }
        } else {
            let (title, label, value, id, choices, pick) = if s.win == COMPAT {
                let value = if s.proton { "Proton" } else { "Default" };
                let choices = ["Default", "Proton"];
                (
                    "Compatibility",
                    "Select compatibility tool",
                    value,
                    "tool",
                    choices,
                    "proton",
                )
            } else {
                let value = if s.branch { branch } else { "None" };
                let choices = ["None", branch];
                (
                    "Game Versions & Betas",
                    "Beta branch",
                    value,
                    "branch",
                    choices,
                    "pick",
                )
            };
            c.put(160.0, 44.0, 230.0, 20.0, 0, |b| {
                b.text(title, WHITE).bold().size(14.0)
            });
            c.add(160.0, 72.0, 234.0, 66.0, ROW);
            c.label(170.0, 79.0, label, WHITE);
            c.dropdown(170.0, 100.0, 214.0, FIELD, value, id);
            if s.list {
                c.add(170.0, 126.0, 214.0, 60.0, FIELD);
                c.put(174.0, 130.0, 206.0, 24.0, FIELD, |b| {
                    b.text(choices[0], WHITE)
                });
                c.put(174.0, 156.0, 206.0, 24.0, FIELD, |b| {
                    b.text(choices[1], WHITE).id(pick)
                });
            }
        }
    }
    c.download(s.download);
    if s.play {
        c.put(108.0, 112.0, 58.0, 22.0, 0x59a52fff, |b| {
            b.text("▶ Play", WHITE).centred().id("play")
        });
    }
    if s.running {
        c.put(36.0, 30.0, 368.0, 240.0, 0x05070aff, |b| b.edge(0x4a5364ff));
        c.add(190.0, 100.0, 60.0, 60.0, 0xf08a70ff).radius = 30.0;
        c.bar(170.0, 186.0, 100.0, 0xffffff55);
        c.put(380.0, 36.0, 18.0, 18.0, 0x465063ff, |b| {
            b.text("×", WHITE).centred().id("quit")
        });
    }
    c.0
}

fn heroic(s: State, version: &str) -> Vec<B> {
    const SIDE: u32 = 0x474a5eff;
    const PAGE: u32 = 0x2d2e39ff;
    const MAUVE: u32 = 0xbd93f9ff;
    const GREEN: u32 = 0x16e596ff;
    const LIST: u32 = 0x5a5e76ff;
    // Heroic writes "1.0b · 2019-05-29" as "Version 1.0b - 29/05/2019".
    let (number, date) = version.split_once(" · ").unwrap_or((version, ""));
    let wanted = if date.is_empty() {
        format!("Version {number}")
    } else {
        let date = date.split('-').rev().collect::<Vec<_>>().join("/");
        format!("Version {number} - {date}")
    };
    let mut c = Canvas::default();
    c.add(0.0, 0.0, 440.0, 300.0, PAGE);
    c.add(0.0, 0.0, 86.0, 300.0, SIDE);
    c.add(32.0, 10.0, 22.0, 26.0, 0x3fb0e8ff).radius = 8.0;
    c.put(0.0, 48.0, 86.0, 22.0, PAGE, |b| {
        b.text("Library", MAUVE).centred()
    });
    for (i, y) in [80.0, 102.0, 124.0, 146.0, 168.0, 190.0]
        .into_iter()
        .enumerate()
    {
        c.bar(12.0, y + 4.0, 40.0 + (i % 3) as f32 * 9.0, BAR);
    }
    if !s.page {
        c.add(98.0, 10.0, 220.0, 22.0, SIDE);
        c.bar(108.0, 18.0, 80.0, BAR);
        c.add(328.0, 10.0, 48.0, 22.0, SIDE);
        c.add(382.0, 10.0, 48.0, 22.0, SIDE);
        for i in 0..8 {
            let (x, y) = (98.0 + (i % 4) as f32 * 84.0, 44.0 + (i / 4) as f32 * 132.0);
            let id = if i == MINE { "game" } else { "" };
            c.cover(x, y, 76.0, 100.0, i, id);
            c.add(x, y + 100.0, 76.0, 22.0, 0x1f2029ff);
            c.bar(x + 22.0, y + 108.0, 14.0, 0xffffff88);
            c.add(x + 52.0, y + 104.0, 14.0, 14.0, 0x50fa7bff).radius = 7.0;
        }
        return c.0;
    }
    c.put(96.0, 8.0, 22.0, 22.0, SIDE, |b| {
        b.text("‹", WHITE).centred()
    });
    c.put(410.0, 8.0, 22.0, 22.0, SIDE, |b| {
        b.text("⋮", MAUVE).centred().id("dots")
    });
    c.add(96.0, 40.0, 166.0, 250.0, 0x24252fff);
    c.cover(96.0, 40.0, 166.0, 110.0, MINE, "");
    c.add(108.0, 166.0, 130.0, 10.0, 0x8be9fdff);
    c.bar(108.0, 192.0, 140.0, BAR);
    c.bar(108.0, 206.0, 120.0, BAR);
    c.add(108.0, 256.0, 120.0, 22.0, GREEN);
    c.bar(140.0, 264.0, 56.0, 0x111111aa);
    c.add(270.0, 40.0, 162.0, 250.0, 0x24252fff);
    for i in 0..5 {
        let y = 62.0 + i as f32 * 28.0;
        c.bar(282.0, y, 44.0, BAR);
        c.bar(382.0, y, 36.0, 0xffffff18);
    }
    if s.menu {
        c.add(296.0, 32.0, 136.0, 152.0, SIDE);
        for (i, y) in [48.0, 68.0, 88.0, 108.0, 128.0].into_iter().enumerate() {
            c.bar(308.0, y, 60.0 + (i % 3) as f32 * 14.0, 0xffffff55);
        }
        c.put(300.0, 152.0, 128.0, 24.0, SIDE, |b| {
            b.text("Modify Installation", MAUVE).id("modify")
        });
    }
    if s.modal {
        c.add(0.0, 0.0, 440.0, 300.0, 0x000000aa);
        c.add(120.0, 14.0, 200.0, 274.0, PAGE);
        c.put(134.0, 24.0, 180.0, 18.0, 0, |b| {
            b.text("Modify Installation", WHITE).bold().size(13.0)
        });
        c.label(134.0, 50.0, "Game Version", MAUVE);
        c.add(134.0, 70.0, 84.0, 2.0, MAUVE);
        c.label(240.0, 50.0, "DLC", WHITE);
        c.bar(134.0, 82.0, 70.0, BAR);
        c.dropdown(134.0, 94.0, 172.0, SIDE, "", "");
        c.bar(134.0, 128.0, 50.0, BAR);
        c.dropdown(134.0, 140.0, 172.0, SIDE, "", "");
        c.tick(134.0, 176.0, s.pin, MAUVE);
        c.put(154.0, 175.0, 164.0, 17.0, 0, |b| {
            b.text("Keep the game at specific version", WHITE)
                .size(10.0)
        });
        if s.pin {
            c.label(134.0, 198.0, "Select game version", WHITE);
            let value = if s.ver {
                wanted.as_str()
            } else {
                "Newer version"
            };
            c.dropdown(134.0, 216.0, 172.0, SIDE, value, "ver");
            c.put(134.0, 250.0, 80.0, 26.0, GREEN, |b| {
                b.text("Apply", 0x111111ff).centred().id("apply")
            });
        }
        if s.list {
            c.add(134.0, 152.0, 172.0, 62.0, LIST);
            c.put(138.0, 156.0, 164.0, 26.0, LIST, |b| {
                b.text("Newer version", WHITE)
            });
            c.put(138.0, 184.0, 164.0, 26.0, LIST, |b| {
                b.text(wanted.as_str(), WHITE).id("old")
            });
        }
    }
    c.download(s.download);
    if s.done {
        c.put(250.0, 262.0, 182.0, 28.0, 0x1f4a3aff, |b| {
            b.text(format!("✓ Kept on version {number}"), WHITE)
        });
    }
    c.0
}

fn irori(s: State, version: &str) -> Vec<B> {
    const SIDE: u32 = 0x1f2328ff;
    const BLUE: u32 = 0x3a6f96ff;
    const PANEL: u32 = 0x232a33ff;
    const MENU: u32 = 0x2a313bff;
    const LIST: u32 = 0x343d49ff;
    const EDGE: u32 = 0x3a434fff;
    let mut c = Canvas::default();
    c.add(0.0, 0.0, 440.0, 300.0, 0x171d24ff);
    c.add(0.0, 0.0, 86.0, 300.0, SIDE);
    c.add(12.0, 12.0, 14.0, 18.0, 0xe8663aff).radius = 7.0;
    c.put(30.0, 13.0, 50.0, 18.0, 0, |b| {
        b.text("irori", WHITE).bold().size(13.0)
    });
    c.put(6.0, 44.0, 74.0, 22.0, 0x24384aff, |b| {
        b.text("Library", WHITE)
    });
    for (i, y) in [76.0, 100.0, 124.0, 262.0].into_iter().enumerate() {
        c.bar(16.0, y + 4.0, 40.0 + (i % 3) as f32 * 10.0, BAR);
    }
    c.add(150.0, 8.0, 170.0, 20.0, SIDE).radius = 10.0;
    let (n, cols) = if s.panel { (4, 2) } else { (8, 4) };
    for i in 0..n {
        let (x, y) = (
            98.0 + (i % cols) as f32 * 84.0,
            44.0 + (i / cols) as f32 * 128.0,
        );
        let id = if i == MINE { "game" } else { "" };
        c.cover(x, y, 76.0, 108.0, i, id);
        c.bar(x, y + 115.0, 58.0, BAR);
    }
    if s.panel {
        c.put(272.0, 8.0, 162.0, 286.0, PANEL, |b| b.edge(EDGE));
        c.cover(282.0, 30.0, 40.0, 56.0, MINE, "");
        c.add(330.0, 48.0, 90.0, 8.0, 0xffffffaa);
        c.bar(330.0, 66.0, 70.0, BAR);
        c.put(282.0, 96.0, 120.0, 26.0, BLUE, |b| {
            b.text("▷ Play", WHITE).centred()
        });
        c.put(403.0, 96.0, 22.0, 26.0, BLUE, |b| {
            b.text("⌄", WHITE).centred().id("arrow")
        });
        c.bar(282.0, 134.0, 130.0, BAR);
        c.add(282.0, 150.0, 143.0, 50.0, MENU);
        c.add(282.0, 210.0, 68.0, 44.0, MENU);
        c.add(356.0, 210.0, 68.0, 44.0, MENU);
    }
    if s.menu {
        c.put(318.0, 126.0, 112.0, 120.0, MENU, |b| b.edge(EDGE));
        c.bar(328.0, 138.0, 58.0, 0xffffff55);
        c.put(322.0, 156.0, 104.0, 22.0, MENU, |b| {
            b.text("Manage install ›", WHITE).id("manage")
        });
        c.bar(328.0, 192.0, 40.0, 0xffffff55);
        c.bar(328.0, 214.0, 66.0, 0xffffff55);
    }
    if s.sub {
        c.put(190.0, 152.0, 130.0, 86.0, MENU, |b| b.edge(EDGE));
        c.bar(200.0, 164.0, 80.0, 0xffffff55);
        c.put(194.0, 180.0, 122.0, 22.0, MENU, |b| {
            b.text("Modify installation…", WHITE).id("modify")
        });
        c.bar(200.0, 218.0, 66.0, 0xffffff55);
    }
    if s.modal {
        c.add(0.0, 0.0, 440.0, 300.0, 0x000000aa);
        c.put(72.0, 8.0, 296.0, 284.0, 0x1b222aff, |b| b.edge(EDGE));
        c.cover(84.0, 18.0, 36.0, 50.0, MINE, "");
        c.add(130.0, 28.0, 180.0, 9.0, 0xffffffcc);
        c.put(130.0, 46.0, 48.0, 16.0, 0x24384aff, |b| {
            b.text("Modify", WHITE)
        });
        let height = if s.more { 172.0 } else { 30.0 };
        c.put(84.0, 78.0, 272.0, height, PANEL, |b| b.edge(EDGE));
        c.put(85.0, 79.0, 270.0, 28.0, PANEL, |b| {
            b.text("☰ More options", WHITE).id("more")
        });
        if s.more {
            c.bar(96.0, 116.0, 48.0, BAR);
            c.dropdown(96.0, 128.0, 248.0, MENU, "English", "");
            c.tick(96.0, 162.0, s.pin, 0x6fb3e0ff);
            c.label(114.0, 161.0, "Stay on a specific version", WHITE);
            if s.pin {
                let value = if s.ver { version } else { "Newer version" };
                c.dropdown(96.0, 184.0, 248.0, MENU, value, "ver");
            }
            c.add(96.0, 216.0, 248.0, 22.0, MENU);
            c.bar(106.0, 224.0, 90.0, BAR);
            if s.list {
                c.add(96.0, 210.0, 248.0, 56.0, LIST);
                c.put(100.0, 213.0, 240.0, 24.0, LIST, |b| {
                    b.text("Newer version", WHITE)
                });
                c.put(100.0, 239.0, 240.0, 24.0, LIST, |b| {
                    b.text(version, WHITE).id("old")
                });
            }
        }
        c.put(268.0, 260.0, 88.0, 24.0, BLUE, |b| {
            b.text("Save changes", WHITE).centred().id("save")
        });
    }
    c.download(s.download);
    if s.done {
        c.put(240.0, 262.0, 192.0, 28.0, 0x1f3f55ff, |b| {
            b.text(format!("✓ Kept on {version}"), WHITE)
        });
    }
    c.0
}

struct Player {
    scene: Scene,
    value: String,
    acts: Vec<Act>,
    /// `states[n]` is the screen after n clicks.
    states: Vec<State>,
    /// Where the pointer goes for each act.
    points: Vec<(f32, f32)>,
}

struct Frame {
    boxes: Vec<B>,
    pointer: (f32, f32),
    /// How far through a click's ripple, 0 to 1; None between clicks.
    ripple: Option<f32>,
    step: i32,
}

impl Player {
    fn new(how: &HowTo) -> Option<Player> {
        let scene = match how.scene {
            "steam_linux_branch" => Scene::SteamLinuxBranch,
            "steam_linux" => Scene::SteamLinux,
            "steam_rollback" => Scene::SteamRollback,
            "heroic" => Scene::Heroic,
            "irori" => Scene::Irori,
            _ => return None,
        };
        let acts = acts(scene);
        let mut states = vec![State::default()];
        for act in &acts {
            let mut next = *states.last().unwrap();
            act.2(&mut next);
            states.push(next);
        }
        let mut player = Player {
            scene,
            value: how.value.clone(),
            acts,
            states,
            points: Vec::new(),
        };
        let mut at = START;
        for i in 0..player.acts.len() {
            if let Some(b) = player.target(i) {
                at = (b.x + (b.w / 2.0).min(50.0), b.y + b.h / 2.0);
            }
            player.points.push(at);
        }
        Some(player)
    }

    fn screen(&self, state: State) -> Vec<B> {
        match self.scene {
            Scene::Heroic => heroic(state, &self.value),
            Scene::Irori => irori(state, &self.value),
            scene => steam(state, &self.value, scene == Scene::SteamLinux),
        }
    }

    /// The box act `i` clicks, on the screen it's clicked on.
    fn target(&self, i: usize) -> Option<B> {
        let id = self.acts[i].1?;
        self.screen(self.states[i]).into_iter().find(|b| b.id == id)
    }

    fn length(&self) -> f32 {
        self.acts.len() as f32 * STEP + HOLD
    }

    fn frame(&self, time: f32) -> Frame {
        let i = ((time / STEP) as usize).min(self.acts.len() - 1);
        let local = time - i as f32 * STEP;
        let clicked = local >= MOVE;
        let (step, target, _) = self.acts[i];
        let state = self.states[if clicked { i + 1 } else { i }];
        let from = if i > 0 { self.points[i - 1] } else { START };
        let to = self.points[i];
        let k = (local / MOVE).min(1.0);
        let k = k * k * (3.0 - 2.0 * k);
        let mut boxes = self.screen(state);
        for b in &mut boxes {
            // The target lights up as the pointer arrives.
            if !clicked && k > 0.85 && target == Some(b.id) {
                b.border = 0xffffffff;
            }
            if b.id == "progress" && state.download != 2 {
                let waiting = if target.is_none() { STEP } else { 0.0 };
                b.w *= ((local - MOVE + waiting) / STEP).clamp(0.0, 1.0);
            }
        }
        let since = local - MOVE;
        Frame {
            boxes,
            pointer: (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k),
            ripple: (target.is_some() && (0.0..0.35).contains(&since)).then_some(since / 0.35),
            step,
        }
    }
}

thread_local! {
    static PLAYER: RefCell<Option<Player>> = const { RefCell::new(None) };
    static TIME: Cell<f32> = const { Cell::new(0.0) };
}

fn colour(c: u32) -> Color {
    let [r, g, b, a] = c.to_be_bytes();
    Color::from_argb_u8(a, r, g, b)
}

fn draw(app: &App) {
    PLAYER.with_borrow(|p| {
        let Some(p) = p else { return };
        let f = p.frame(TIME.get());
        let shapes: Vec<Shape> = f
            .boxes
            .into_iter()
            .map(|b| Shape {
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
                fill: colour(b.fill),
                radius: b.radius,
                edge: colour(b.border),
                text: b.text.into(),
                ink: colour(b.ink),
                size: b.size,
                bold: b.bold,
                centred: b.centred,
            })
            .collect();
        let view = app.global::<HowToView>();
        view.set_shapes(ModelRc::new(VecModel::from(shapes)));
        view.set_pointer_x(f.pointer.0);
        view.set_pointer_y(f.pointer.1);
        view.set_ripple(f.ripple.unwrap_or(-1.0));
        let listed = view.get_listed() as usize == step_count(p.scene);
        view.set_step(if listed { f.step } else { -1 });
    });
}

/// Shows the walkthrough for this game's gate, or none. The same one again keeps playing.
pub fn show(app: &App, how: Option<&HowTo>, listed: usize) {
    let view = app.global::<HowToView>();
    view.set_listed(listed as i32);
    let same = PLAYER.with_borrow(|p| match (p, how) {
        (Some(p), Some(how)) => {
            p.value == how.value && Player::new(how).is_some_and(|n| n.scene == p.scene)
        }
        _ => false,
    });
    if !same {
        PLAYER.set(how.and_then(Player::new));
        // With motion off it opens paused, on the finished screen.
        let still = !app.global::<Motion>().get_on();
        let end = PLAYER.with_borrow(|p| p.as_ref().map_or(0.0, Player::length));
        TIME.set(if still { end - 0.01 } else { 0.0 });
        view.set_paused(still);
    }
    view.set_shown(PLAYER.with_borrow(Option::is_some));
    draw(app);
}

pub fn wire(app: &App) {
    let weak = app.as_weak();
    app.global::<HowToView>().on_tick(move || {
        let Some(app) = weak.upgrade() else { return };
        let Some(length) = PLAYER.with_borrow(|p| p.as_ref().map(Player::length)) else {
            return;
        };
        TIME.set((TIME.get() + TICK) % length);
        draw(&app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENES: [&str; 5] = [
        "steam_linux_branch",
        "steam_linux",
        "steam_rollback",
        "heroic",
        "irori",
    ];

    fn player(scene: &'static str) -> Player {
        let how = HowTo {
            scene,
            value: "1.0b · 2019-05-29".into(),
        };
        Player::new(&how).unwrap()
    }

    #[test]
    fn every_click_lands_on_something_on_screen() {
        for scene in SCENES {
            let p = player(scene);
            for (i, act) in p.acts.iter().enumerate() {
                assert_eq!(
                    act.1.is_some(),
                    p.target(i).is_some(),
                    "{scene} {i} {:?}",
                    act.1
                );
            }
        }
    }

    #[test]
    fn a_scene_ends_on_its_last_listed_step() {
        for scene in SCENES {
            let p = player(scene);
            let last = p.frame(p.length() - 0.01).step as usize;
            // "Then check again" has nothing to click on the Irori and rollback screens.
            assert!(
                last + 2 >= step_count(p.scene) && last < step_count(p.scene),
                "{scene}"
            );
        }
    }

    #[test]
    fn every_scene_downloads_and_the_bar_never_goes_back() {
        for scene in SCENES {
            let p = player(scene);
            let (mut time, mut last, mut seen) = (0.0, 0.0, false);
            while time < p.length() {
                match p.frame(time).boxes.iter().find(|b| b.id == "progress") {
                    Some(bar) => {
                        assert!(bar.w >= last - 0.01, "{scene} {time}: {} < {last}", bar.w);
                        (last, seen) = (bar.w, true);
                    }
                    None => last = 0.0,
                }
                time += TICK;
            }
            assert!(seen, "{scene}");
        }
    }

    #[test]
    fn the_versions_are_the_databases() {
        let p = player("heroic");
        let done = p.frame(p.length() - 0.01);
        assert!(done
            .boxes
            .iter()
            .any(|b| b.text == "✓ Kept on version 1.0b"));
        let list = p.screen(p.states[5]);
        assert!(list.iter().any(|b| b.text == "Version 1.0b - 29/05/2019"));
    }
}
