//! The rooms without an engine: a coach and his pupils over the real protocol, once straight and once over a way that loses datagrams, delays
//! them and changes their order. Every client has to get the very same frames, and every action exactly once and in its order.
use hots_room::{
    client::{Client, News, Say},
    invite::Invite,
    room::{Out, Room, To},
    server::{listen, Identity, Rules},
    wire::*,
};
use std::{
    collections::HashMap,
    net::{SocketAddr, UdpSocket},
    sync::mpsc::{channel, Receiver},
    time::{Duration, Instant},
};

fn start() -> Start {
    Start { build: 98785, map: "tank-field".into(), map_sum: 7, seed: 1, first: 112 }
}
/// The longest name a ground of the editor's has: with all the sets of data there are.
const LONGEST: &str = "own-208x160-StormKingsCrestGardens-6-7-braxisholdoutdata_conveyorbelts_gardenofterrordata_overwatchdata_starcraft_volskayadata_warheadjunctiondata";
fn order(slot: u8, n: u32) -> Done {
    Done { slot, action: Action::Order { units: vec![n], ability: String::new(), index: 0, aim: Aim::Place([4096, 8192, 0]), queued: false } }
}
struct Server {
    at: SocketAddr,
    print: String,
    _runtime: tokio::runtime::Runtime,
}
fn server(rules: Rules) -> Server {
    let identity = Identity::new();
    let print = identity.fingerprint();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let at = runtime.block_on(async { listen("127.0.0.1:0".parse().unwrap(), identity, rules).unwrap().local_addr().unwrap() });
    Server { at, print, _runtime: runtime }
}
/// Passes datagrams on both ways: one of `loses` is lost, the others come up to 40 ms late, so also out of order.
fn bad_way(to: SocketAddr, loses: u32) -> SocketAddr {
    let front = UdpSocket::bind("127.0.0.1:0").unwrap();
    let at = front.local_addr().unwrap();
    std::thread::spawn(move || {
        let mut chance = 12345u32;
        let mut next = move || {
            chance = chance.wrapping_mul(1664525).wrapping_add(1013904223);
            chance >> 8
        };
        let mut behind: HashMap<SocketAddr, UdpSocket> = HashMap::new();
        let mut late: Vec<(Instant, Vec<u8>, Option<SocketAddr>, SocketAddr)> = Vec::new();
        front.set_nonblocking(true).unwrap();
        let mut buffer = [0; 2048];
        loop {
            while let Ok((n, from)) = front.recv_from(&mut buffer) {
                behind.entry(from).or_insert_with(|| {
                    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
                    socket.set_nonblocking(true).unwrap();
                    socket
                });
                if next() % loses != 0 {
                    late.push((Instant::now() + Duration::from_millis(u64::from(next() % 40)), buffer[..n].to_vec(), Some(from), to));
                }
            }
            for (who, socket) in &behind {
                while let Ok(n) = socket.recv(&mut buffer) {
                    if next() % loses != 0 {
                        late.push((Instant::now() + Duration::from_millis(u64::from(next() % 40)), buffer[..n].to_vec(), None, *who));
                    }
                }
            }
            let now = Instant::now();
            for (_, bytes, from, to) in late.extract_if(.., |x| x.0 <= now) {
                let _ = match from {
                    Some(from) => behind[&from].send_to(&bytes, to),
                    None => front.send_to(&bytes, to),
                };
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    at
}
struct One {
    /// Loops he had before he opened the room.
    had: u32,
    client: Client,
    news: Receiver<News>,
    me: MemberId,
    room: Option<hots_room::wire::Room>,
    frames: Vec<Frame>,
    epoch: u32,
    no: Vec<No>,
    looks: usize,
    lands: Vec<Vec<u8>>,
    ended: Option<String>,
}
impl One {
    fn new(at: SocketAddr, print: &str, engine: u64, door: Door) -> Self {
        let (to, news) = channel();
        let had = if let Door::Make { loops, .. } | Door::MakeOwn { loops, .. } = &door { *loops } else { 0 };
        let invite = Invite { host: at.to_string(), code: String::new(), print: print.to_owned() };
        let tell = Box::new(move |what| {
            let _ = to.send(what);
        });
        let client = Client::connect(invite, engine, "Имя".into(), door, tell);
        Self { had, client, news, me: 0, room: None, frames: Vec::new(), epoch: 0, no: Vec::new(), looks: 0, lands: Vec::new(), ended: None }
    }
    fn hear(&mut self) {
        while let Ok(news) = self.news.try_recv() {
            match news {
                News::In(me) => self.me = me,
                News::Room(room) => {
                    if self.epoch != 0 && room.epoch != self.epoch {
                        self.frames.clear();
                        self.had = 0;
                    }
                    self.epoch = room.epoch;
                    self.room = Some(room);
                }
                News::Frames { epoch, frames } => {
                    assert_eq!(epoch, self.epoch);
                    self.frames.extend(frames);
                }
                News::Look(..) => self.looks += 1,
                News::Land(land) => self.lands.push(land),
                News::No(no) => self.no.push(no),
                News::Ended(why) => self.ended = Some(why),
                _ => {}
            }
        }
    }
    /// As an engine would: it says how far it is.
    fn report(&self, sum: u64) {
        self.client.say(Say::Ask(Ask::State { epoch: self.epoch, at: self.had + self.frames.len() as u32, sum }));
    }
}
fn until(all: &mut [One], seconds: u64, what: &str, mut is: impl FnMut(&mut [One]) -> bool) {
    let end = Instant::now() + Duration::from_secs(seconds);
    loop {
        all.iter_mut().for_each(One::hear);
        if is(all) {
            return;
        }
        assert!(Instant::now() < end, "{what}: {:?}", all.iter().map(|o| (o.me, o.frames.len(), o.room.clone(), o.no.clone(), o.ended.clone())).collect::<Vec<_>>());
        for one in all.iter() {
            if one.epoch != 0 {
                one.report(u64::from(one.had) + one.frames.len() as u64);
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
/// The frames of a client from the first one of the match on: one for every loop.
fn whole(one: &One, first: u32) {
    for (k, frame) in one.frames.iter().enumerate() {
        assert_eq!(frame.at, first + k as u32);
    }
}
fn play_together(at: SocketAddr, print: &str) {
    let mut all = vec![One::new(at, print, 5, Door::Make { mode: Mode::Group, start: start(), pass: String::new(), loops: 40 })];
    until(&mut all, 10, "the coach is in", |a| a[0].room.is_some());
    // what was done before
    let before: Before = vec![(3, Done { slot: 0, action: Action::Hero { player: 1, hero: "Jaina".into(), at: [1, 2], level: 20, talents: vec![(4, 1)] } }), (39, order(1, 77))];
    all[0].client.say(Say::Ask(Ask::Before { done: before.clone(), last: true }));
    let code = all[0].room.as_ref().unwrap().code.clone();
    for _ in 0..2 {
        all.push(One::new(at, print, 5, Door::Join { code: code.clone() }));
    }
    until(&mut all, 10, "all are in", |a| a.iter().all(|o| o.room.as_ref().is_some_and(|r| r.members.len() == 3)));
    let coach = all.iter().position(|o| o.room.as_ref().unwrap().members.iter().any(|m| m.id == o.me && m.coach)).unwrap();
    assert_eq!(coach, 0);
    for (k, slot) in [(0, 1), (1, 6), (2, 7)] {
        let member = all[k].me;
        all[0].client.say(Say::Ask(Ask::Slot { member, slot }));
    }
    until(&mut all, 10, "places are given", |a| a[1].room.as_ref().unwrap().members.iter().filter(|m| m.slot != 0).count() == 3);
    // everybody gives 60 orders, a few a turn
    for n in 0..60 {
        for (k, slot) in [(0, 1), (1, 6), (2, 7)] {
            all[k].client.say(Say::Act(order(slot, n)));
        }
        all[1].client.say(Say::Look(Look { at: [1, 1], yaw: 0, pitch: 0, distance: 0, fov: 0, pointer: None }));
        until(&mut all, 5, "a turn", |_| true);
        std::thread::sleep(Duration::from_millis(30));
    }
    let given = |frames: &[Frame], slot: u8, from: u32| -> Vec<u32> { frames.iter().filter(|f| f.at >= from).flat_map(|f| &f.done).filter(|d| d.slot == slot).filter_map(|d| if let Action::Order { units, .. } = &d.action { Some(units[0]) } else { None }).collect() };
    until(&mut all, 20, "all orders have come", |a| a.iter().all(|o| [1, 6, 7].iter().all(|slot| given(&o.frames, *slot, 40).len() >= 60)));
    for one in &all {
        for slot in [1, 6, 7] {
            assert_eq!(given(&one.frames, slot, 40), (0..60).collect::<Vec<_>>(), "member {} slot {slot}", one.me);
        }
    }
    whole(&all[0], 40); // his own loops he had himself
    whole(&all[1], 0);
    let n = all[1].frames.len().min(all[2].frames.len()).min(all[0].frames.len() + 40);
    assert!(n > 60, "{n}");
    assert_eq!(all[1].frames[40..n], all[0].frames[..n - 40]);
    assert_eq!(all[1].frames[..n], all[2].frames[..n]);
    assert_eq!(all[1].frames[3].done, vec![before[0].1.clone()]);
    assert_eq!(all[1].frames[39].done, vec![before[1].1.clone()]);
    assert!(all[0].looks > 20, "looks {}", all[0].looks);

    // a pupil gives orders for another one's hero, changes the world, stops the match: nothing of it is done
    all[1].client.say(Say::Act(order(7, 1000)));
    all[1].client.say(Say::Act(Done { slot: 0, action: Action::Clear }));
    all[1].client.say(Say::Ask(Ask::Pause(true)));
    // his own hero he may choose, and no other's
    let hero = |player| Done { slot: 0, action: Action::Hero { player, hero: "Raynor".into(), at: [5, 5], level: 1, talents: vec![] } };
    all[1].client.say(Say::Act(hero(6)));
    all[1].client.say(Say::Act(hero(7)));
    until(&mut all, 10, "he hears no", |a| a[1].no.len() >= 2);
    until(&mut all, 10, "his hero comes", |a| a.iter().all(|o| o.frames.iter().flat_map(|f| &f.done).any(|d| *d == hero(6))));
    assert!(all.iter().all(|o| o.frames.iter().flat_map(|f| &f.done).all(|d| *d != hero(7) && d.action != Action::Clear && *d != order(7, 1000))));

    // a pause: the match stands for all at the same loop; a change of the world lets one loop go by
    all[0].client.say(Say::Ask(Ask::Mark));
    all[0].client.say(Say::Ask(Ask::Pause(true)));
    until(&mut all, 10, "a pause", |a| a.iter().all(|o| o.room.as_ref().unwrap().stage == Stage::Paused));
    std::thread::sleep(Duration::from_millis(600));
    until(&mut all, 10, "all have the same", |a| a.iter().all(|o| o.frames.last().unwrap().at == a[0].frames.last().unwrap().at));
    let stands = all[0].frames.last().unwrap().at;
    std::thread::sleep(Duration::from_millis(400));
    until(&mut all, 1, "", |_| true);
    assert_eq!(all[2].frames.last().unwrap().at, stands);
    all[0].client.say(Say::Ask(Ask::World(Action::Arrange((0..900).map(|k| Action::Unit { kind: "FootmanMinion".into(), player: 11, at: [k, k] }).collect()))));
    until(&mut all, 10, "a long change", |a| a.iter().all(|o| o.frames.last().unwrap().done.iter().any(|d| matches!(&d.action, Action::Arrange(all) if all.len() == 900))));
    assert_eq!(all[2].frames.last().unwrap().at, stands + 1);

    // again from the mark: a new round, the same frames up to there
    let old = all[1].frames.clone();
    let mark = all[0].room.as_ref().unwrap().mark.unwrap() as usize;
    all[0].client.say(Say::Ask(Ask::Reset));
    until(&mut all, 10, "the exercise goes on anew", |a| a.iter().all(|o| o.epoch == 2 && o.frames.len() > mark + 20));
    for one in &all {
        whole(one, 0);
        assert_eq!(one.frames[..mark], old[..mark]);
        assert!(one.frames[mark..mark + 20].iter().all(|f| f.done.is_empty()));
    }

    // who goes is waited for; who has a place no more is not
    let gone = all.pop().unwrap();
    drop(gone);
    until(&mut all, 10, "he is out", |a| a[0].room.as_ref().unwrap().members.len() == 2);

    // the coach goes, and the room with him
    let coach = all.remove(0);
    drop(coach);
    until(&mut all, 10, "the room is over", |a| a[0].ended.is_some());
    assert!(all[0].ended.as_ref().unwrap().contains("закрыл комнату"), "{:?}", all[0].ended);
}
#[test]
fn together() {
    let server = server(Rules::default());
    play_together(server.at, &server.print);
}
#[test]
fn together_over_a_bad_way() {
    let server = server(Rules::default());
    play_together(bad_way(server.at, 12), &server.print);
}
#[test]
fn doors() {
    let server = server(Rules { pass: "ключ".into(), ..Default::default() });
    let make = |pass: &str| Door::Make { mode: Mode::Show, start: start(), pass: pass.into(), loops: 0 };
    let ends = |engine: u64, print: &str, door: Door, says: &str| {
        let mut one = vec![One::new(server.at, print, engine, door)];
        until(&mut one, 15, says, |o| o[0].ended.is_some());
        assert!(one[0].ended.as_ref().unwrap().contains(says), "{:?} and not {says}", one[0].ended);
    };
    ends(5, &server.print, make("другой"), "не разрешил");
    ends(5, &server.print, Door::Join { code: "ABCDEFGH".into() }, "Такой комнаты нет");
    ends(5, &"A".repeat(32), make("ключ"), "не отвечает"); // another certificate
    let mut coach = vec![One::new(server.at, &server.print, 5, make("ключ"))];
    until(&mut coach, 10, "he is in", |o| o[0].room.is_some());
    let code = coach[0].room.as_ref().unwrap().code.clone();
    ends(6, &server.print, Door::Join { code: code.clone() }, "разные версии");
    coach[0].client.say(Say::Ask(Ask::NewCode));
    until(&mut coach, 10, "a new code", |o| o[0].room.as_ref().unwrap().code != code);
    ends(5, &server.print, Door::Join { code }, "Такой комнаты нет");
}
#[test]
fn an_invitation_reads_as_it_is_written() {
    let invite = Invite { host: "example.org:7777".into(), code: "ABCDEFGH".into(), print: "A".repeat(32) };
    assert_eq!(invite.to_string().parse::<Invite>().unwrap(), invite);
    for bad in ["", "example.org/ABCDEFGH/A", "example.org:7777/ABCDEFG/AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "example.org:7777/ABCDEFGH"] {
        assert!(bad.parse::<Invite>().is_err(), "{bad}");
    }
}

// ---- the room alone, without a network
fn outs(room: &mut Room, id: MemberId) -> Vec<Tell> {
    room.out.drain(..).filter(|Out(to, _)| *to == To::All || *to == To::One(id) || matches!(to, To::Others(other) if *other != id)).map(|o| o.1).collect()
}
#[test]
fn waits_for_who_plays_and_not_for_who_looks_on() {
    let mut room = Room::new("X".into(), Mode::Group, start(), 1, 0);
    let coach = room.enter("тренер", 1, [1; 16]).unwrap();
    let plays = room.enter("ученик", 1, [2; 16]).unwrap();
    let looks_on = room.enter("гость", 1, [3; 16]).unwrap();
    room.ask(coach, Ask::Slot { member: plays, slot: 6 });
    let say = |room: &mut Room, id, at| room.ask(id, Ask::State { epoch: 1, at, sum: 9 });
    for _ in 0..100 {
        room.turn();
        let at = room.frames().len() as u32;
        say(&mut room, coach, at);
        if at < 20 {
            say(&mut room, plays, at);
        }
    }
    let _ = looks_on;
    let told = room.told();
    assert!(matches!(&told.why, Some(Why::Waiting(name)) if name == "ученик"), "{told:?}");
    let stands = room.frames().len() as u32;
    assert!(stands < 100 && stands > 64, "{stands}");
    say(&mut room, plays, stands);
    room.turn();
    assert_eq!(room.told().stage, Stage::Going);
    // he is gone: after three seconds it stands; back again it goes on
    room.gone(plays);
    for _ in 0..60 {
        room.turn();
        let at = room.frames().len() as u32;
        say(&mut room, coach, at);
    }
    assert!(matches!(room.told().why, Some(Why::Waiting(_))));
    let from = room.frames().len() as u32;
    assert_eq!(room.back([2; 16], 1, 1, from - 5), Ok(plays));
    let frames: usize = outs(&mut room, plays).iter().map(|t| if let Tell::Frames { frames, .. } = t { frames.len() } else { 0 }).sum();
    assert_eq!(frames, 5);
    say(&mut room, plays, from);
    room.turn();
    assert_eq!(room.told().stage, Stage::Going);
}
/// Taken back to its mark, or opened out of a long match, the room does not wait for reports that nobody can give before new frames come.
#[test]
fn a_long_exercise_goes_on_from_its_mark() {
    let mut room = Room::new("X".into(), Mode::Group, start(), 1, 900);
    let coach = room.enter("тренер", 1, [1; 16]).unwrap();
    let plays = room.enter("ученик", 1, [2; 16]).unwrap();
    room.ask(coach, Ask::Before { done: vec![(40, order(1, 7))], last: true });
    for _ in 0..40 {
        room.turn();
    }
    assert_eq!((room.told().stage, room.frames().len()), (Stage::Going, 940));
    room.ask(plays, Ask::State { epoch: 1, at: 928, sum: 1 });
    room.ask(coach, Ask::State { epoch: 1, at: 928, sum: 1 });
    room.ask(coach, Ask::Slot { member: plays, slot: 6 });
    room.ask(coach, Ask::Mark);
    let mark = room.told().mark.unwrap();
    for _ in 0..30 {
        room.turn();
    }
    room.ask(coach, Ask::Reset);
    for _ in 0..40 {
        room.turn();
    }
    let told = room.told();
    assert_eq!((told.epoch, told.stage, room.frames().len() as u32), (2, Stage::Going, mark + 40), "{told:?}");
}
#[test]
fn two_matches_that_differ_stand() {
    let mut room = Room::new("X".into(), Mode::Duel, start(), 1, 0);
    let coach = room.enter("a", 1, [1; 16]).unwrap();
    let other = room.enter("b", 1, [2; 16]).unwrap();
    let guest = room.enter("c", 1, [3; 16]).unwrap();
    room.ask(coach, Ask::Slot { member: coach, slot: 1 });
    room.ask(coach, Ask::Slot { member: other, slot: 6 });
    for _ in 0..32 {
        room.turn();
    }
    for (who, sum) in [(coach, 1), (other, 1), (guest, 2)] {
        room.ask(who, Ask::State { epoch: 1, at: 16, sum });
    }
    assert_eq!(room.told().why, None); // who only looks on does not halt the match, he hears it alone
    assert!(outs(&mut room, guest).contains(&Tell::No(No::Apart)));
    for (who, sum) in [(coach, 1), (other, 3)] {
        room.ask(who, Ask::State { epoch: 1, at: 32, sum });
    }
    assert_eq!(room.told().why, Some(Why::Apart(32)));
    let stands = room.frames().len();
    room.turn();
    assert_eq!(room.frames().len(), stands);
}
#[test]
fn a_place_changes_hands() {
    let mut room = Room::new("X".into(), Mode::Duel, start(), 1, 0);
    let coach = room.enter("a", 1, [1; 16]).unwrap();
    let one = room.enter("b", 1, [2; 16]).unwrap();
    let two = room.enter("c", 1, [3; 16]).unwrap();
    room.ask(one, Ask::Slot { member: one, slot: 6 });
    room.ask(two, Ask::Slot { member: two, slot: 6 });
    let slot = |room: &Room, id| room.told().members.iter().find(|m| m.id == id).unwrap().slot;
    assert_eq!((slot(&room, one), slot(&room, two)), (6, 0));
    // one on a side in a duel: also another place of the same side is not free
    room.ask(two, Ask::Slot { member: two, slot: 7 });
    assert_eq!(slot(&room, two), 0);
    // what the old owner had under way does not reach the new one's hero
    room.actions(one, 1, 0, vec![order(6, 1)]);
    room.ask(coach, Ask::Slot { member: two, slot: 6 });
    assert_eq!((slot(&room, one), slot(&room, two)), (0, 6));
    room.actions(two, 1, 0, vec![order(6, 2)]);
    room.turn();
    let orders: Vec<&Done> = room.frames().iter().flat_map(|f| &f.done).filter(|d| matches!(d.action, Action::Order { .. })).collect();
    assert_eq!(orders, vec![&order(6, 2)]);
    // in a show nobody takes a place himself
    room.ask(coach, Ask::Mode(Mode::Show));
    room.ask(one, Ask::Slot { member: one, slot: 1 });
    assert_eq!(slot(&room, one), 0);
}
#[test]
fn nobody_floods_the_match() {
    let mut room = Room::new("X".into(), Mode::Group, start(), 1, 0);
    let coach = room.enter("a", 1, [1; 16]).unwrap();
    let one = room.enter("b", 1, [2; 16]).unwrap();
    room.ask(coach, Ask::Slot { member: one, slot: 6 });
    let mut sent = 0;
    for _ in 0..160 {
        room.actions(one, 1, room.taken(one), (0..50).map(|k| order(6, sent + k)).collect());
        sent += 50;
        room.turn();
        for id in [coach, one] {
            room.ask(id, Ask::State { epoch: 1, at: room.frames().len() as u32, sum: 0 });
        }
    }
    let n = room.frames().iter().flat_map(|f| &f.done).count();
    assert!(n < 500, "{n}");
    // names of the game's data only: no paths, no lines
    for name in ["../a", "a\nb", "C:\\x", "a b", ""] {
        assert!(!Action::Unit { kind: name.into(), player: 1, at: [0, 0] }.is_sound(), "{name}");
    }
    assert!(Action::Order { units: vec![1], ability: "stop,Dance".into(), index: 0, aim: Aim::None, queued: false }.is_sound());
}

/// The coach's own map goes to whoever comes, before it is whole and after; the match stands until the coach lets it go, and begins there again.
#[test]
fn on_a_map_of_ones_own() {
    let server = server(Rules { pass: String::new(), ..Default::default() });
    let land: Vec<u8> = (0..450_000u32).map(|k| (k.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    let mut all = vec![One::new(server.at, &server.print, 5, Door::MakeOwn { mode: Mode::Group, start: Start { map: LONGEST.into(), ..start() }, pass: String::new(), loops: 30, land: land.len() as u32 })];
    until(&mut all, 5, "the room", |all| all[0].room.as_ref().is_some_and(|room| !room.code.is_empty()));
    let code = all[0].room.as_ref().unwrap().code.clone();
    all.push(One::new(server.at, &server.print, 5, Door::Join { code: code.clone() }));
    until(&mut all, 5, "the pupil is in", |all| all[1].me != 0);
    let world = |action| Done { slot: 0, action };
    let placed = (12, world(Action::Decor { id: 1, kind: "Tree".into(), variation: 2, at: [4096, 4096], facing: 0, scale: 4096, height: 0 }));
    all[0].client.say(Say::Ask(Ask::Before { done: vec![placed.clone()], last: true }));
    for (k, part) in land.chunks(LAND_PART).enumerate() {
        all[0].client.say(Say::Ask(Ask::Land { part: part.to_vec(), last: (k + 1) * LAND_PART >= land.len() }));
    }
    until(&mut all, 5, "the map", |all| all[1].lands.len() == 1 && all[1].frames.len() >= 30);
    assert!(all[1].lands[0] == land && all[1].frames[12].done == [placed.1.clone()]);
    std::thread::sleep(Duration::from_millis(300));
    all.iter_mut().for_each(One::hear);
    assert_eq!((all[1].frames.len(), all[1].room.as_ref().unwrap().mark), (30, Some(30)), "it stands until the coach lets it go");
    all[0].client.say(Say::Ask(Ask::Pause(false)));
    all[0].client.say(Say::Act(world(Action::Happens { rule: 3 })));
    until(&mut all, 5, "it goes", |all| all[1].frames.iter().any(|frame| frame.done == [world(Action::Happens { rule: 3 })]));
    all.push(One::new(server.at, &server.print, 5, Door::Join { code }));
    until(&mut all, 5, "one who comes later", |all| all[2].lands.len() == 1 && all[2].frames.len() > 30);
    assert!(all[2].lands[0] == land && all[0].lands.is_empty());
    // the map cannot be changed under the others
    all[1].client.say(Say::Ask(Ask::Land { part: vec![1], last: true }));
    until(&mut all, 5, "a pupil has no map to give", |all| !all[1].no.is_empty());
    all[0].client.say(Say::Ask(Ask::Reset));
    until(&mut all, 5, "from its beginning again", |all| all.iter().all(|one| one.epoch == 2 && one.frames.len() > 30));
    let is_told = |frame: &Frame| frame.done == [world(Action::Happens { rule: 3 })];
    assert!(all[1..].iter().all(|one| one.frames[12].done == [placed.1.clone()] && !one.frames.iter().any(is_told)), "what stood stands, what happened has not happened yet");
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
