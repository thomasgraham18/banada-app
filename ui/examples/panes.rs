//! Every piece of `banada_ui::panes`, laid out as some of Banada Admin's pages
//! so it can be held beside the drawing.
//!
//!     cargo run -p banada-ui --example panes
//!     cargo run -p banada-ui --example panes -- today 1684x1046 shot.png
//!
//! The second form takes a picture of one page (`site`, `today`, `packs`,
//! `bits`, `ask`, `empty`) and quits.

use banada_core::buddy::Buddy;
use banada_ui::{
    buddy::Dressed,
    panes::{self, *},
    sticker::Sticker,
};
use eframe::egui;
use Track::{Fix, Fr};

#[derive(Default)]
struct Gallery {
    page: usize,
    on: [bool; 4],
    words: String,
    long: String,
    number: f64,
    picked: usize,
    seg: usize,
    ask: bool,
    toast: Toast,
    got: std::sync::Arc<std::sync::Mutex<Option<std::sync::Arc<egui::ColorImage>>>>,
    shot: Option<(std::path::PathBuf, u32)>,
}

const PAGES: [(&str, Sticker); 6] = [
    ("site", Sticker::Lighthouse),
    ("today", Sticker::IglooAwake),
    ("packs", Sticker::SnowFort),
    ("bits", Sticker::Plinth),
    ("ask", Sticker::Gate),
    ("empty", Sticker::IglooAsleep),
];

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let now = PAGES[self.page].0;
        page(ui, now, |ui, p| self.draw(ui, p, now));
        let k = window_scale(ui.ctx());
        if now == "ask" || self.ask {
            let cancel = ask(ui.ctx(), k, "Block Jo?", CO, false, |ui| {
                say(ui, k, 16.0, TX, "Jo\u{2019}s Banada stops getting packs on every PC. You can take it back.");
                field(ui, k, "Why (only you see it)", &mut self.words, "Like: not a friend any more");
                gap(ui, k, 24.0);
                acts(ui, k, |ui| {
                    if btn_big(ui, k, Btn::Quiet, "Keep them").clicked() {
                        self.ask = false;
                    }
                    if btn_big(ui, k, Btn::Line(ER), "Block them").clicked() {
                        self.ask = false;
                        self.toast.say("Jo is blocked.", false);
                    }
                });
            });
            if cancel {
                self.ask = false;
                self.page = 0;
            }
        }
        self.toast.show(ui.ctx(), k);
        self.picture(ui.ctx());
    }
}

impl Gallery {
    fn draw(&mut self, ui: &mut egui::Ui, p: Page, now: &str) {
        let k = p.k;
        let all: Vec<Place> = PAGES.iter().enumerate().map(|(i, (n, s))| Place::new(n, *s).count(if i == 1 { 4 } else { 0 })).collect();
        let mut go = None;
        bar(
            ui,
            p,
            |ui| {
                if now == "today" {
                    title(ui, p, "Evening, Thomas");
                } else {
                    go = places(ui, p, &all, self.page);
                }
            },
            |ui| {
                st(ui, k, MI, "Up 3 days");
                if lk(ui, k, "Check again").clicked() {
                    self.toast.say("Checked everything just now.", false);
                }
            },
        );
        if let Some(i) = go {
            self.page = i;
        }
        match now {
            "site" | "ask" => self.site(ui, p),
            "today" => self.today(ui, p),
            "packs" => self.packs(ui, p),
            "bits" => self.bits(ui, p),
            _ => {
                empty(ui, k, Sticker::IglooAsleep, "Nothing needs you.", "Everybody is let in, answered and up to date.");
                loading(ui, k, "Reading the server folder\u{2026}");
                warn(ui, k, AM, "The server is running. Stop it to change mods.", |ui| {
                    btn(ui, k, Btn::Line(AM), "Stop it");
                });
            }
        }
    }

    fn site(&mut self, ui: &mut egui::Ui, p: Page) {
        let k = p.k;
        let tracks = Tracks::new(&[Fr(1.0), Fix(470.0), Fr(1.0)]).wide(&[Fr(1.0), Fix(580.0), Fr(1.0)]);
        grid(ui, p, "site", &tracks, &[Cell::scroll(), Cell::full(), Cell::span()], |ui, i| match i {
            0 => sec(ui, k, "Behind it", "", |ui| {
                Row::new("Your PC shares the files").sub("Port 8787, by itself in the background").dot(MI).show_with(ui, k, |ui| {
                    btn(ui, k, Btn::Quiet, "Stop\u{2026}");
                });
                Row::new("The way in from outside").sub("The Cloudflare tunnel is up").dot(MI).show(ui, k);
                Row::new("The background server").sub("0.71.0, same as this app").dot(AM).show_with(ui, k, |ui| {
                    btn(ui, k, Btn::Line(AM), "Update it");
                });
            }),
            1 => {
                Card::new("Light\u{2019}s on", MI).art(Art::Sticker(Sticker::Lighthouse)).show(ui, p, |ui| {
                    says(ui, k, "Friends can reach your site.", "banadaapp.example.com");
                    gap(ui, k, 14.0);
                    btn_tall(ui, k, Btn::Line(CY), "Check every file");
                });
            }
            _ => {
                sec(ui, k, "Lately", "214 visits today", |ui| {
                    for (words, time, color) in [("Kim got the pack list", "19:31", CY), ("A PC from Ohio was turned away", "18:51", AM), ("Riley got Banada 0.70.0", "18:40", CY)] {
                        Row::new(words).dot(color).value(time, MUT).thin().show(ui, k);
                    }
                    bt(ui, k, |ui| {
                        btn(ui, k, Btn::Quiet, "Open the log folder");
                    });
                });
                sec(ui, k, "Your packs live in", "", |ui| {
                    Row::new("Documents\\banada-workspace").sub("9.8 GB").sticker(Sticker::PlaceDepot).show_with(ui, k, |ui| {
                        btn(ui, k, Btn::Quiet, "Open");
                    });
                });
            }
        });
    }

    fn today(&mut self, ui: &mut egui::Ui, p: Page) {
        let k = p.k;
        let friends: Vec<Dressed> = (1..=4).map(|n| Dressed::plain(Buddy::of(&format!("{n:032x}")))).collect();
        let lm = |what, high, color, name, line, group| Stand { figure: Figure::Sticker(what), name, line, color, high, group };
        let bu = |d, name, line, group| Stand { figure: Figure::Buddy(d), name, line, color: CY, high: 125.0, group };
        scene(
            ui,
            p,
            &[
                lm(Sticker::Lighthouse, 250.0, MI, "Your site is on", "Friends can reach it", 0),
                lm(Sticker::SnowFort, 170.0, MI, "Minecraft", "Running, 2 on", 1),
                bu(&friends[0], "Jo", "41 min", 1),
                bu(&friends[1], "Kim", "12 min", 1),
                lm(Sticker::IglooAwake, 140.0, CY, "In Banada", "3 here", 2),
                bu(&friends[2], "Thomas", "You", 2),
                bu(&friends[3], "Sam", "Igloo 21", 2),
                lm(Sticker::PlaceDepot, 130.0, AM, "0.71.0 is ready", "On your PCs only", 3),
                lm(Sticker::Mailbox, 170.0, AM, "3 in the inbox", "Help, reports, files", 4),
            ],
        );
        let tracks = Tracks::new(&[Fr(1.15), Fr(1.1), Fr(0.9)]);
        grid(ui, p, "today", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::span()], |ui, i| match i {
            0 => sec(ui, k, "Needs you, 3", "", |ui| {
                Row::new("Riley wants help").sub("\u{201c}Minecraft closes right after I press Play.\u{201d}").buddy(friends[0]).show_with(ui, k, |ui| {
                    cta(ui, k, Cta::Small, "Connect", true);
                });
                Row::new("Charlie wants to come in").sub("@charlie, in your Discord server").sticker(Sticker::Gate).show_with(ui, k, |ui| {
                    btn_big(ui, k, Btn::Line(MI), "Let in");
                });
                Row::new("Give 0.71.0 to everyone?").sub("You have been playing it for 3 hours").sticker(Sticker::Sled).show_with(ui, k, |ui| {
                    btn_big(ui, k, Btn::Line(AM), "Release");
                });
            }),
            1 => sec(ui, k, "Do something", "", |ui| {
                let tile = |picture, title, line| Do { picture, title, line, color: CY };
                doing(
                    ui,
                    k,
                    &[
                        tile(Sticker::Shell, "Give a gift", "Shells, treats, hats"),
                        tile(Sticker::SnowLantern, "Test Banada", "1 of 5 checks failed"),
                        tile(Sticker::Mailbox, "Copy the invite", "Paste it in Discord"),
                        tile(Sticker::SnowFort, "Restart Minecraft", "2 players get a warning"),
                    ],
                );
            }),
            _ => sec(ui, k, "Tell everyone", "", |ui| {
                field(ui, k, "What it says", &mut self.long, "Leave it empty for no message");
                bt(ui, k, |ui| {
                    for (n, words) in ["In Banada", "In Discord", "In Minecraft"].iter().enumerate() {
                        if toggle(ui, k, self.on[n], words) {
                            self.on[n] = !self.on[n];
                        }
                    }
                });
                bt(ui, k, |ui| {
                    btn_big(ui, k, Btn::Line(CY), "Send it");
                });
            }),
        });
    }

    fn packs(&mut self, ui: &mut egui::Ui, p: Page) {
        let k = p.k;
        let stop = |color, label, head, line, picture| Stop { color, label, head, line, picture };
        stops(
            ui,
            p,
            &[
                stop(CY, "Prism", "Where you test", "179 mods, 8 new or changed", Sticker::IglooAwake),
                stop(AM, "Server", "Behind", "7 to change, 2 people on", Sticker::SnowFort),
                stop(MI, "Friends", "The same", "They have 2.0.12", Sticker::LongTable),
            ],
            &[false, true],
            |ui, i| {
                if i == 0 {
                    cta(ui, k, Cta::Small, "Update everyone", true);
                }
            },
        );
        gap(ui, k, 14.0);
        let tracks = Tracks::new(&[Fr(1.7), Fr(0.9), Fr(0.9)]).small(&[Fr(1.5), Fr(1.0)]);
        grid(ui, p, "packs", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::scroll()], |ui, i| match i {
            0 => sec(ui, k, "8 mods to send", "", |ui| {
                for (name, from, what, color) in [("Farmer\u{2019}s Delight", "3.6.32 \u{2192} 3.6.33", "New", MI), ("Applied Energistics 2", "4.1.0 \u{2192} 4.1.2", "Update", CY), ("Old Lamps", "", "Removed", ER)] {
                    Row::new(name).sub(from).tail(what, color).dot(color).show_with(ui, k, |ui| {
                        if let Some(n) = pick(ui, k, "", &["Friends + server", "Friends only", "Server only", "Nobody"], self.picked) {
                            self.picked = n;
                        }
                    });
                }
            }),
            1 => sec(ui, k, "Everything else", "", |ui| {
                Row::new("Quests, menus and settings").value("117 files", MUT).clickable().show(ui, k);
                Row::new("Linked to Prism").value("26.4 Fabric", MUT).on(true).show(ui, k);
                bt(ui, k, |ui| {
                    btn(ui, k, Btn::Quiet, "Look again");
                    btn(ui, k, Btn::Quiet, "Only friends");
                    btn(ui, k, Btn::Off, "Only the server");
                });
            }),
            _ => {
                sec(ui, k, "What will happen", "", |ui| {
                    steps(ui, k, &[("Copied from Prism", "6 s"), ("Backed up the world", "48 s"), ("Putting the new mods in", ""), ("Sending it to friends", "")], 2, false);
                    trk(ui, k, 0.45, MI);
                    fade(ui, k, "If the server won\u{2019}t start, its old mods go back and friends get nothing.");
                });
                drop_zone(ui, k, Sticker::Sled, "Drop files or folders here", "They go into the game\u{2019}s folder");
            }
        });
    }

    fn bits(&mut self, ui: &mut egui::Ui, p: Page) {
        let k = p.k;
        let tracks = Tracks::new(&[Fix(340.0), Fr(1.0), Fr(1.0), Fr(1.0)]).small(&[Fr(1.0), Fr(1.0)]);
        grid(ui, p, "bits", &tracks, &[Cell::scroll(), Cell::scroll(), Cell::scroll(), Cell::scroll()], |ui, i| match i {
            0 => {
                for (n, (name, line)) in [("Welcome", "Hello and pinned messages"), ("Auto roles", "Given when someone joins"), ("Levels", "For chatting")].iter().enumerate() {
                    if Row::new(name).sub(line).on(n == 0).thin().show(ui, k).clicked() {
                        self.toast.say(*name, false);
                    }
                }
                lab(ui, k, "A tree");
                Row::new("Data").sub("212 files").sticker(Sticker::PlaceDepot).thin().show(ui, k);
                Row::new("skse_loader.exe").sub("320 KB").dot(CY).plain().indent(1).thin().show_with(ui, k, |ui| {
                    lk_in(ui, k, ER, "Delete");
                });
                Row::new("0.70.0 is here").number("0.70.0", CY, 70.0).thin().show(ui, k);
                sec(ui, k, "Games", "Click one", |ui| {
                    let game = |picture, name, line, open, dim| Game { picture, name, line, open, fixed: false, dim };
                    games(ui, k, 150.0, &[game(Sticker::Igloo21, "Igloo 21", "Open to everyone", true, false), game(Sticker::Icefall, "Icefall", "Closed", false, false)]);
                });
            }
            1 => sec(ui, k, "Say hello", "", |ui| {
                sw(ui, k, &mut self.on[3], "Greet new people", "");
                sw(ui, k, &mut self.on[0], "Restart every day at 05:00", "Players are warned 5 and 1 minutes before");
                if let Some(n) = pick(ui, k, "Where", &["# general", "# hello"], self.picked.min(1)) {
                    self.picked = n;
                }
                area(ui, k, "What it says", &mut self.words, "Hey {name}, welcome to the ice.", 3);
                password(ui, k, "The secret", &mut self.long, "Paste it here");
                slide(ui, k, "Memory it may use", &mut self.number, 2.0..=16.0, 1.0, " GB");
                gap(ui, k, 14.0);
                if let Some(n) = seg(ui, k, &["Off", "This song", "The list"], self.seg) {
                    self.seg = n;
                }
                gap(ui, k, 8.0);
                if let Some(n) = seg_fill(ui, k, &["All", "Chat", "Trouble"], self.seg) {
                    self.seg = n;
                }
                gap(ui, k, 8.0);
                cmd(ui, k, &mut self.words, "Say something to everyone", "Say");
                gap(ui, k, 14.0);
                bt(ui, k, |ui| {
                    cta(ui, k, Cta::Small, "Save", true);
                    btn_big(ui, k, Btn::Quiet, "Undo");
                    cta(ui, k, Cta::Small, "Nothing to save", false);
                });
            }),
            2 => {
                sec(ui, k, "How it looks", "", |ui| {
                    chat(ui, k, Sticker::SnowWalrus, "Banada", "App", "Today at 06:14", |ui| {
                        say(ui, k, 15.0, TX, "Banada 0.70.0 is here");
                        reactions(ui, k, &["\u{2744} 6", "\u{1f389} 4"]);
                    });
                    gap(ui, k, 14.0);
                    motd(ui, k, Sticker::SnowFort, &[&[("Banada MC", CO), (" since 2026", MUT)], &[("Mind the chickens", MI)]], "2/20");
                    quote(ui, k, "\u{201c}Minecraft closes right after I press Play.\u{201d}");
                });
                sec_with(ui, k, "Latest", |ui| {
                    lk(ui, k, "Open the console");
                }, |ui| {
                    log(ui, k, "log", k.l(180.0), true, |ui| {
                        log_line(ui, k, "19:01:07", "JoBuilds joined the game", MI);
                        log_line(ui, k, "19:12:44", "<JoBuilds> who moved my chickens", CY);
                        log_line(ui, k, "19:31:40", "Can\u{2019}t keep up! Running 41 ticks behind", AM);
                        log_line(ui, k, "19:40:00", "Saving the game", panes::LOG_TEXT);
                    });
                });
            }
            _ => {
                sec(ui, k, "How it\u{2019}s running", "Last 5 minutes", |ui| {
                    gauge(ui, k, "Processor", "23%", "", &[18.0, 22.0, 20.0, 31.0, 26.0, 60.0, 34.0, 23.0], 100.0, CY);
                    gauge(ui, k, "Memory", "5.1 GB", "of 6", &[60.0, 63.0, 71.0, 80.0, 61.0, 70.0, 79.0, 85.0], 100.0, VI);
                    stats(ui, k, &[("2 of 20", "players", TX), ("20.0", "speed", MI), ("05:00", "next restart", TX)]);
                });
                sec(ui, k, "Go back to", "Taller is bigger", |ui| {
                    let ticks: Vec<panes::Tick> = [0.58, 0.6, 0.64, 0.7, 0.71, 0.76, 0.8, 0.84]
                        .iter()
                        .enumerate()
                        .map(|(n, h)| panes::Tick { part: *h, mine: n == 4, name: "A backup" })
                        .collect();
                    tl(ui, k, &ticks, 7, ("December 11", "Today"));
                });
                sec(ui, k, "Playing", "", |ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), k.l(220.0)), egui::Sense::hover());
                    disc(ui, k, rect, VI, Sticker::IglooAwake, "What is playing");
                    bt(ui, k, |ui| {
                        tag(ui, k, "Not sent", AM);
                        value(ui, k, "1:38", MUT);
                    });
                    let mut words = String::new();
                    srch(ui, k, &mut words, "Find someone", |ui| {
                        lk_in(ui, k, MUT, "Copy");
                    });
                });
            }
        });
    }

    fn picture(&mut self, ctx: &egui::Context) {
        let Some((path, frames)) = &mut self.shot else { return };
        *frames += 1;
        ctx.request_repaint();
        if *frames == 20 {
            let slot = self.got.clone();
            ctx.request_screenshot(move |image| *slot.lock().expect("not poisoned") = Some(image));
        }
        if let Some(image) = self.got.lock().expect("not poisoned").take() {
            let file = std::fs::File::create(path).expect("the picture's file");
            let mut png = png::Encoder::new(std::io::BufWriter::new(file), image.width() as u32, image.height() as u32);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            png.write_header().and_then(|mut w| w.write_image_data(&bytes)).expect("written");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut gallery = Gallery { on: [true, false, false, true], number: 6.0, long: "Server restarts Friday at 8.".into(), ..Default::default() };
    if let Some(name) = args.first() {
        gallery.page = PAGES.iter().position(|p| p.0 == name).unwrap_or(0);
    }
    let size = args
        .get(1)
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .unwrap_or([1280.0, 764.0]);
    gallery.shot = args.get(2).map(|p| (p.into(), 0));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size(size).with_decorations(false),
        ..Default::default()
    };
    eframe::run_native(
        "panes",
        options,
        Box::new(|cc| {
            banada_ui::set_theme(banada_ui::Theme::Igloo);
            banada_ui::setup(&cc.egui_ctx);
            Ok(Box::new(gallery))
        }),
    )
}
