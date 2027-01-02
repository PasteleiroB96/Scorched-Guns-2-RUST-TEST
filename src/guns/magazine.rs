// Reloading on the server: magazines, bullet by bullet reloads, the running reloads and their sound cues.
// Linked to: data (gun), ammo, client (reload clip), firing (wait between shots).

use super::*;

// A reload in progress: valid while the player holds the same gun in the same slot.
pub(super) struct Reload {
    pub(super) player: u128,
    pub(super) gun: Arc<Gun>,
    pub(super) slot: usize,
    // The selected slot when it started: changing it cancels the reload, of either hand.
    pub(super) main_slot: usize,
    pub(super) left: i32,
    pub(super) elapsed: i32,
    // Bullet by bullet: rounds already put in and rounds this reload will put in (0 for a whole magazine).
    pub(super) inserted: i32,
    pub(super) rounds: i32,
}

pub(super) static RELOADS: Mutex<Vec<Reload>> = Mutex::new(Vec::new());

pub(super) const MOD_ID: &str = "scguns";

// Id of the reload key (registered in lib.rs).
pub(super) const RELOAD_KEY: &str = "reload";

// How many shots of each magazine each player has fired with each gun. The server only needs this for guns
// with more than one shot (the Doublet): the last of the magazine waits the whole reload.
pub(super) static MAGAZINES: Mutex<BTreeMap<(u128, String), u8>> = Mutex::new(BTreeMap::new());

// Time until the next shot, in ticks. Single shot guns must reload after each shot, so they wait the
// whole reload (the original's `rate` of 6 ticks only applies between shots of one magazine).
pub(super) fn next_wait(player: u128, gun: &Gun) -> i32 {
    if gun.magazine <= 1 {
        return gun.full_reload();
    }
    let mut fired = MAGAZINES.guard();
    let count = fired.entry((player, gun.id.clone())).or_insert(0);
    *count += 1;
    if *count >= gun.magazine {
        *count = 0;
        gun.full_reload()
    } else {
        gun.rate
    }
}

// The reload request reached the server.
pub fn reload(cx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = cx.player().map_err(|_| "no player".to_string())?;
    let host = cx.server_host().map_err(|_| "no server".to_string())?;
    let started = start_reload(host, player);
    // The reload started: tell the player (and how long) so the client plays the animation.
    if let Some(ticks) = started {
        if let Some(token) = RELOAD_MSG.guard().as_ref() {
            let _ = token.reply(cx, &VarInt(ticks));
        }
    }
    Ok(())
}

// Starts the reload if the gun in hand has room, there is ammo in the inventory and the gun is not waiting. The
// item cooldown (and its bar) lasts the whole reload, which also blocks firing meanwhile.
pub(super) fn start_reload(host: &mut dyn ServerHost, player: PlayerRef) -> Option<i32> {
    if let Some(ticks) = start_reload_hand(host, player, false) {
        return Some(ticks);
    }
    // Two pistols: the main one is full (or cannot reload), so the other one.
    dual::off_gun(host, player)?;
    start_reload_hand(host, player, true)
        .map(|ticks| ticks.signum() * (ticks.abs() + dual::OFF_RELOAD))
}

fn start_reload_hand(host: &mut dyn ServerHost, player: PlayerRef, off: bool) -> Option<i32> {
    let Some(living) = host.living(player.entity()) else {
        return None;
    };
    let hand = if off { Hand::Off } else { Hand::Main };
    let Some(held) = living.hand_item(host, hand) else {
        return None;
    };
    let Some(gun) = gun_for(host, &held) else {
        return None;
    };
    // No reload in Creative, and a full gun does not reload.
    if player.has_infinite_materials(host) == Some(true)
        || player.has_item_cooldown(host, &gun.id) != Some(false)
        || loaded(&held) >= i32::from(gun.magazine)
    {
        return None;
    }
    let slot = if off {
        dual::OFF_SLOT
    } else {
        player.selected_slot(host)?
    };
    let uuid = player.uuid();
    if RELOADS.guard().iter().any(|reload| reload.player == uuid) {
        return None;
    }
    let next = ammo::next(host, player, &gun, &held, loaded(&held));
    let carried: u32 = next.map_or(0, |id| {
        ammo::stacks(host, player, &id)
            .iter()
            .map(|(_, stack)| stack.count())
            .sum()
    });
    if carried == 0 {
        sound(host, player, "minecraft:block.dispenser.fail", 0.6, 1.4);
        return None;
    }
    // Bullet by bullet: as many rounds as fit and are carried.
    let room = i32::from(gun.magazine) - loaded(&held).max(0);
    let (rounds, ticks) = if gun.single_reload() {
        let rounds = room.min(carried.min(255) as i32);
        (rounds, gun.insert_at(rounds - 1) + RELOAD_TAIL)
    } else {
        (0, gun.reload)
    };
    RELOADS.guard().push(Reload {
        player: uuid,
        gun: gun.clone(),
        slot,
        main_slot: player.selected_slot(host)?,
        left: ticks,
        elapsed: 0,
        inserted: 0,
        rounds,
    });
    // No item cooldown bullet by bullet: a shot may interrupt it.
    if !gun.single_reload() {
        let _ = player.set_item_cooldown(host, &gun.id, gun.reload);
    }
    // A gun with reload sounds plays them, timed; without them, the two game sounds remain, start
    // and finish.
    if gun.sounds.reload.is_empty() {
        sound(host, player, "minecraft:item.crossbow.loading_start", 0.8, 1.0);
    } else {
        play_reload_cues(host, player, &gun, -1, 0);
    }
    // The client reads a negative number as "bullet by bullet, loop for this long".
    if gun.single_reload() {
        Some(-(ticks - gun.reload_start))
    } else {
        Some(gun.reload)
    }
}

// Tick of the reloads in progress.
pub(super) fn tick_reloads(host: &mut dyn ServerHost) {
    let mut reloads = std::mem::take(&mut *RELOADS.guard());
    if reloads.is_empty() {
        return;
    }
    reloads.retain_mut(|reload| reload_step(host, reload));
    RELOADS.guard().extend(reloads);
}

// Plays the reload sounds falling between two moments of it (ticks from the start): `previous` exclusive,
// `now` inclusive. Those past the reload time never play, and a cancelled reload plays no more.
pub(super) fn play_reload_cues(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    gun: &Gun,
    previous: i32,
    now: i32,
) {
    for cue in due(&gun.sounds.reload, previous, now) {
        sound(host, player, &cue.name, cue.volume, cue.pitch);
    }
}

// One reload tick. Returns whether it goes on: not if the player left, switched gun or slot, or it
// finished.
pub(super) fn reload_step(host: &mut dyn ServerHost, reload: &mut Reload) -> bool {
    let Some(player) = host.player(reload.player) else {
        return false;
    };
    let same_gun = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, hand_of(reload.slot)))
        .and_then(|held| gun_for(host, &held))
        .is_some_and(|gun| gun.id == reload.gun.id);
    if !same_gun || player.selected_slot(host) != Some(reload.main_slot) {
        let _ = player.remove_item_cooldown(host, &reload.gun.id);
        return false;
    }
    reload.left -= 1;
    reload.elapsed += 1;
    let (previous, elapsed) = (reload.elapsed - 1, reload.elapsed);
    if reload.rounds == 0 {
        play_reload_cues(host, player, &reload.gun, previous, elapsed);
        if reload.left > 0 {
            return true;
        }
        finish_reload(host, player, &reload.gun, reload.slot, u32::from(reload.gun.magazine));
        return false;
    }
    // Bullet by bullet: the sounds of the start, then one round at each insert tick.
    if elapsed <= reload.gun.reload_start {
        play_reload_cues(host, player, &reload.gun, previous, elapsed);
    }
    if elapsed < reload.gun.insert_at(reload.inserted) {
        return true;
    }
    if !finish_reload(host, player, &reload.gun, reload.slot, 1) {
        return false;
    }
    sound(host, player, &reload.gun.insert_sound, 1.0, 1.0);
    reload.inserted += 1;
    reload.inserted < reload.rounds
}

// The hand a reload slot stands for.
fn hand_of(slot: usize) -> Hand {
    if slot == dual::OFF_SLOT {
        Hand::Off
    } else {
        Hand::Main
    }
}

// Moves up to `most` rounds from the inventory to the gun, without passing the magazine. Returns whether any went in.
pub(super) fn finish_reload(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    gun: &Gun,
    slot: usize,
    most: u32,
) -> bool {
    let Some(held) = host
        .living(player.entity())
        .and_then(|living| living.hand_item(host, hand_of(slot)))
    else {
        return false;
    };
    let have = loaded(&held).max(0);
    let mut needed = u32::from(gun.magazine).saturating_sub(have as u32).min(most);
    let mut taken = 0;
    let Some(round) = ammo::next(host, player, gun, &held, have) else {
        return false;
    };
    for (index, stack) in ammo::stacks(host, player, &round) {
        if needed == 0 {
            break;
        }
        let take = needed.min(stack.count());
        let _ = player.set_inventory_slot(host, index, stack.shrink(take));
        needed -= take;
        taken += take;
    }
    if taken == 0 {
        return false;
    }
    if let Some(new) = with_loaded(&held, have + taken as i32, Some(&round)) {
        let _ = player.set_inventory_slot(host, slot as u32, Some(new));
    }
    if gun.sounds.reload.is_empty() {
        sound(host, player, "minecraft:item.crossbow.loading_end", 0.8, 1.0);
    }
    true
}
