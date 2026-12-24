//! Pot games over the site's real rooms: what the app holds and what the site
//! pays out must come to the same shells.

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{atomic::AtomicBool, Arc},
    thread,
    time::{Duration, Instant},
};

use banada_admin::{holdem::Pal, rooms::Live};
use serde_json::json;

use super::*;

struct Pc {
    room: GameRoom,
    igloo: Igloo,
    notes: Notifications,
}

struct World {
    dir: PathBuf,
    pcs: Vec<Pc>,
    ctx: egui::Context,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl World {
    fn new(name: &str, n: usize) -> World {
        let dir =
            std::env::temp_dir().join(format!("banada-room-real-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let live = Arc::new(Live::open(dir.join("usage")));
        let friends: BTreeMap<String, Pal> = (0..n)
            .map(|i| {
                (
                    format!("site-{i}"),
                    Pal {
                        key: format!("pal-{i}"),
                        temper: Temper::Sleepy,
                        skill: 1,
                    },
                )
            })
            .collect();
        let pcs = (0..n)
            .map(|i| {
                let (live, friends, key) = (live.clone(), friends.clone(), format!("site-{i}"));
                let service = Service::fake(Arc::new(move |question| {
                    Ok(match question {
                        Ok(_) => {
                            live.watch(&key, &key, friends.clone(), None, &AtomicBool::new(false))
                        }
                        Err(ask) => live.ask(&key, &key, friends.clone(), ask),
                    })
                }));
                let mut igloo = Igloo::open(Some(dir.join(format!("pc-{i}"))), "me");
                igloo.update(|s| s.shells = 200u32.into());
                Pc {
                    room: GameRoom {
                        service: Some(service),
                        on_screen: true,
                        ..GameRoom::default()
                    },
                    igloo,
                    notes: Notifications::default(),
                }
            })
            .collect();
        World {
            dir,
            pcs,
            ctx: egui::Context::default(),
        }
    }

    fn poll(&mut self) {
        for pc in &mut self.pcs {
            pc.room
                .poll(&self.ctx, true, &mut pc.igloo, &[], &mut pc.notes);
        }
        thread::sleep(Duration::from_millis(5));
    }

    /// Everyone's app goes on until `done`.
    fn until(&mut self, what: &str, secs: u64, done: impl Fn(&World) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < Duration::from_secs(secs), "never: {what}");
            self.poll();
        }
    }

    fn table(&self, i: usize) -> Option<RoomView> {
        self.pcs[i]
            .room
            .service
            .as_ref()?
            .answer()?
            .rooms
            .first()
            .cloned()
    }

    fn shells(&self) -> Vec<(u32, u32)> {
        self.pcs
            .iter()
            .map(|p| {
                (
                    p.igloo.get().shells.up_to_u32(),
                    p.igloo.get().total().up_to_u32(),
                )
            })
            .collect()
    }

    /// PC 0 opens Igloo 21 for 50 shells, the others sit down, and it starts.
    fn begin(&mut self) -> u64 {
        self.until("the first answer", 5, |w| {
            w.pcs
                .iter()
                .all(|p| p.room.free() && p.room.off(p.igloo.get(), 50).is_none())
        });
        let kind = kind_of(NightGame::Igloo21).unwrap();
        let pc = &mut self.pcs[0];
        pc.room.open_table(&mut pc.igloo, kind, 50, Value::Null);
        let n = self.pcs.len();
        self.until("the table", 5, |w| (0..n).all(|i| w.table(i).is_some()));
        for i in 1..n {
            let room = self.table(i).unwrap();
            let pc = &mut self.pcs[i];
            pc.room.sit(&mut pc.igloo, &room);
        }
        self.until("everyone sits", 5, |w| {
            (0..n).all(|i| w.table(i).is_some_and(|r| r.seats.len() == n))
        });
        assert_eq!(self.shells(), vec![(150, 200); n]);
        let room = self.table(0).unwrap().id;
        self.pcs[0].room.send(Ask::Start { room, buddies: 0 });
        self.until("the start", 5, |w| {
            (0..n).all(|i| w.table(i).is_some_and(|r| r.started))
        });
        room
    }

    fn settled(&self) -> bool {
        self.pcs.iter().all(|p| {
            p.igloo.get().poker.hold.is_none() && p.room.pots.tell.is_empty() && p.room.free()
        })
    }
}

#[test]
fn whoever_stays_takes_the_pot() {
    let mut w = World::new("leave", 3);
    let room = w.begin();
    w.pcs[1].room.send(Ask::Leave { room });
    w.until("one is out", 5, |w| {
        w.table(0).is_some_and(|r| r.seats.iter().any(|s| s.buddy))
    });
    assert_eq!(
        w.shells(),
        [(150, 200); 3],
        "nothing is paid before the end"
    );
    w.pcs[0].room.send(Ask::Leave { room });
    w.until("the pot is paid", 10, World::settled);
    assert_eq!(w.shells(), [(150, 150), (150, 150), (300, 300)]);
}

/// Ten rounds with their pauses: a minute.
#[test]
#[ignore]
fn ten_rounds_of_igloo_21_pay_the_pot_once() {
    let mut w = World::new("whole", 3);
    let room = w.begin();
    let start = Instant::now();
    let mut asked = [(0u64, 0u64); 3];
    while !w.settled() {
        assert!(
            start.elapsed() < Duration::from_secs(110),
            "never over: {:?}",
            w.table(0)
        );
        for (i, last) in asked.iter_mut().enumerate() {
            let Some(r) = w
                .table(i)
                .filter(|r| !r.over && r.your.is_some_and(|s| r.turn.contains(&s)))
            else {
                continue;
            };
            let Some(view) = &r.view else { continue };
            let beat = (
                view["round"].as_u64().unwrap(),
                view["beat"].as_u64().unwrap(),
            );
            if beat != *last && w.pcs[i].room.free() {
                *last = beat;
                let play = if view["phase"] == json!("asking") {
                    "decline"
                } else {
                    "stand"
                };
                w.pcs[i].room.send(Ask::Play {
                    room,
                    m: json!(play),
                });
            }
        }
        w.poll();
    }
    let end = w.table(0).unwrap();
    assert!(end.over && !end.winners.is_empty());
    let shells = w.shells();
    println!("{:?} -> {shells:?}, {:?}", end.winners, start.elapsed());
    assert_eq!(shells.iter().map(|s| s.0).sum::<u32>(), 600);
    // Seats fill in the order the asks arrive, so each looks up their own.
    for (i, s) in shells.iter().enumerate() {
        assert_eq!(
            s.0 > 150,
            end.winners.contains(&w.table(i).unwrap().your.unwrap())
        );
    }
}
