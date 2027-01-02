// Two pistols, one in each hand: which pairs are allowed, which hand fires, and the client's view of it.
// Linked to: guns/firing (shots), guns/magazine (reload), guns/hud (tells the client), guns/client (first
// person, reload of the second gun), animation (the mirrored off hand gun).

use super::*;

// Server: players whose last shot came from the off hand.
pub(super) static LAST_OFF: Mutex<Vec<u128>> = Mutex::new(Vec::new());
// Client: whether the server says both hands hold pistols that go together.
pub(super) static DUAL: AtomicBool = AtomicBool::new(false);
// Client: hand of the confirmed shot (1: off hand). `FOLLOW` is not 0 while the other gun waits for the first
// one to finish reloading (it holds the selected slot plus 1), and `GRACE` are the ticks after it finished.
pub(super) static SHOT_HAND: AtomicUsize = AtomicUsize::new(0);
pub(super) static FOLLOW: AtomicU32 = AtomicU32::new(0);
pub(super) static GRACE: AtomicU32 = AtomicU32::new(0);

// Added to the "reload started" number when it is about the off hand gun.
pub(super) const OFF_RELOAD: i32 = 100_000;
pub(super) const OFF_SLOT: usize = 40;

// The off hand gun and its stack, when it can be used together with the main hand one.
pub(super) fn off_gun(host: &mut dyn ServerHost, player: PlayerRef) -> Option<(Arc<Gun>, ItemStack)> {
    let living = host.living(player.entity())?;
    let main = living.hand_item(host, Hand::Main)?;
    let off = living.hand_item(host, Hand::Off)?;
    if !gun_for(host, &main)?.dual {
        return None;
    }
    let gun = gun_for(host, &off)?;
    gun.dual.then_some((gun, off))
}

// Which hand shoots now: they take turns, and a hand without rounds is skipped. The second value says
// whether the other hand can shoot next (then the wait is half).
pub(super) fn next_hand(player: PlayerRef, main: bool, off: bool) -> (bool, bool) {
    let was_off = LAST_OFF.guard().contains(&player.uuid());
    let use_off = if was_off { !main && off } else { off };
    let other = if use_off { main } else { off };
    (use_off, other)
}

pub(super) fn remember(player: PlayerRef, off: bool) {
    let uuid = player.uuid();
    let mut last = LAST_OFF.guard();
    last.retain(|other| *other != uuid);
    if off {
        last.push(uuid);
    }
}

// Client: the gun in the off hand, when dual wielding.
pub(super) fn client_off_gun(host: &dyn ClientHost) -> Option<String> {
    if !DUAL.load(AtomicOrdering::Relaxed) {
        return None;
    }
    let stack = host
        .local_player()
        .and_then(|player| host.living(player.entity()))
        .and_then(|living| living.hand_item(host, Hand::Off))?;
    gun_id(host, &stack)
}

pub(super) fn clear() {
    DUAL.store(false, AtomicOrdering::Relaxed);
    SHOT_HAND.store(0, AtomicOrdering::Relaxed);
    FOLLOW.store(0, AtomicOrdering::Relaxed);
}
