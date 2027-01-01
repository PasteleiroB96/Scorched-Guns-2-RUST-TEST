// The Mechanical Press: its slots, recipes, burning and pressing on the server, and its screen.
// Linked to: lib (registration), data/scguns/horizon/menu/mechanical_press.json (6 slots, 5 data slots).

use mod_api::*;

pub const PRESS: &str = "scguns:mechanical_press";

// Slots: three inputs (0 to 2), mold, fuel and result.
const MOLD: usize = 3;
const FUEL: usize = 4;
const OUTPUT: usize = 5;
const SLOTS: usize = 6;
const SLOT_POS: [[f32; 2]; SLOTS] = [
    [26.0, 27.0],
    [44.0, 27.0],
    [62.0, 27.0],
    [44.0, 45.0],
    [86.0, 62.0],
    [114.0, 27.0],
];

// Data slots the screen reads.
const BURN: usize = 0;
const BURN_TOTAL: usize = 1;
const PROGRESS: usize = 2;
const TOTAL: usize = 3;
const RECIPE: usize = 4;
const DATA: usize = 5;

struct PressRecipe {
    mold: Option<&'static str>,
    // One item of each, in any input slot.
    inputs: &'static [&'static str],
    result: &'static str,
    count: u32,
    time: i32,
}

// From the original mod's `mech_press` recipes: same results, amounts and times.
static RECIPES: &[PressRecipe] = &[
    PressRecipe { mold: Some("scguns:gun_parts_mold"), inputs: &["minecraft:iron_block"], result: "scguns:gun_parts", count: 2, time: 300 },
    PressRecipe { mold: Some("scguns:small_casing_mold"), inputs: &["minecraft:copper_ingot"], result: "scguns:small_copper_casing", count: 14, time: 50 },
    PressRecipe { mold: Some("scguns:medium_casing_mold"), inputs: &["minecraft:copper_ingot"], result: "scguns:medium_copper_casing", count: 10, time: 50 },
    PressRecipe { mold: None, inputs: &["scguns:small_copper_casing", "scguns:gunpowder_dust", "minecraft:iron_nugget"], result: "scguns:compact_copper_round", count: 1, time: 15 },
    PressRecipe { mold: None, inputs: &["scguns:medium_copper_casing", "scguns:gunpowder_dust", "minecraft:iron_nugget"], result: "scguns:standard_copper_round", count: 1, time: 15 },
    PressRecipe { mold: None, inputs: &["scguns:small_copper_casing", "minecraft:paper", "scguns:buckshot"], result: "scguns:shotgun_shell", count: 1, time: 15 },
];

const MOLDS: [&str; 3] = [
    "scguns:gun_parts_mold",
    "scguns:small_casing_mold",
    "scguns:medium_casing_mold",
];

fn key(host: &dyn Host, id: &str) -> Option<ItemKey> {
    Identifier::parse(id).ok().and_then(|id| host.item_key(&id))
}

fn is(host: &dyn Host, stack: Option<&ItemStack>, id: &str) -> bool {
    stack.is_some_and(|stack| key(host, id) == Some(stack.item()))
}

// The recipe the slots make now: its number, and the input slot each ingredient comes from.
fn find(host: &dyn Host, items: &[Option<ItemStack>]) -> Option<(usize, Vec<usize>)> {
    let filled = items[..MOLD].iter().filter(|item| item.is_some()).count();
    RECIPES.iter().enumerate().find_map(|(number, recipe)| {
        if recipe.inputs.len() != filled {
            return None;
        }
        if recipe.mold.is_some_and(|mold| !is(host, items[MOLD].as_ref(), mold)) {
            return None;
        }
        let mut used = Vec::new();
        for need in recipe.inputs {
            let slot = (0..MOLD)
                .find(|&slot| !used.contains(&slot) && is(host, items[slot].as_ref(), need))?;
            used.push(slot);
        }
        Some((number, used))
    })
}

// The result slot after one more pressing, or None when it does not fit.
fn pressed_into(host: &dyn Host, output: Option<&ItemStack>, recipe: &PressRecipe) -> Option<ItemStack> {
    let item = key(host, recipe.result)?;
    let have = match output {
        None => 0,
        Some(stack) if stack.item() == item => stack.count(),
        Some(_) => return None,
    };
    let count = have + recipe.count;
    if count > 64 {
        return None;
    }
    ItemStack::new(item, count)
}

pub fn container() -> ModContainer {
    ModContainer {
        slots: SLOTS,
        faces: std::array::from_fn(|_| Vec::new()),
        inputs: Vec::new(),
        outputs: Vec::new(),
        menu: Some(PRESS.into()),
    }
}

pub struct Press;

#[mod_api::horizon_part]
impl BlockPart for Press {
    // The press faces whoever places it, like the Gun Bench.
    fn state_for_placement(
        &self,
        host: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockState>> {
        let quarter = ((event.context.yaw / 90.0 + 0.5).floor() as i32).rem_euclid(4) as usize;
        let facing = ["north", "east", "south", "west"][quarter];
        host.state_with_property(event.state, "facing", facing)
            .map(Some)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Press {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    // Like a furnace: fuel is only spent when there is something to press.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let entity = &mut event.entity;
        if entity.items.len() < SLOTS {
            return;
        }
        if entity.data.len() < DATA {
            entity.data.resize(DATA, 0);
        }
        let before = [entity.data[BURN], entity.data[PROGRESS], entity.data[TOTAL]];
        if entity.data[BURN] > 0 {
            entity.data[BURN] -= 1;
        }

        let job = find(host, &entity.items).and_then(|(number, used)| {
            let recipe = &RECIPES[number];
            pressed_into(host, entity.items[OUTPUT].as_ref(), recipe)
                .map(|result| (number, used, result))
        });
        let Some((number, used, result)) = job else {
            entity.data[PROGRESS] = 0;
            if before == [0, 0, entity.data[TOTAL]] {
                *event.reply = BlockEntityTickReply::Unchanged;
            }
            return;
        };
        // Another recipe starts over.
        if entity.data[RECIPE] != number as i32 {
            entity.data[RECIPE] = number as i32;
            entity.data[PROGRESS] = 0;
        }
        entity.data[TOTAL] = RECIPES[number].time;

        if entity.data[BURN] == 0 {
            let fuel = entity.items[FUEL].as_ref().map(|stack| stack.item());
            let time = fuel.and_then(|item| host.item_burn_time(item)).unwrap_or(0);
            if time > 0 {
                entity.data[BURN] = time;
                entity.data[BURN_TOTAL] = time;
                // A lava bucket leaves the bucket behind.
                let lava = is(host, entity.items[FUEL].as_ref(), "minecraft:lava_bucket");
                entity.items[FUEL] = if lava {
                    key(host, "minecraft:bucket").and_then(|bucket| ItemStack::new(bucket, 1))
                } else {
                    entity.items[FUEL].take().and_then(|stack| stack.shrink(1))
                };
            }
        }
        if entity.data[BURN] == 0 {
            entity.data[PROGRESS] = 0;
            return;
        }

        entity.data[PROGRESS] += 1;
        if entity.data[PROGRESS] >= RECIPES[number].time {
            entity.data[PROGRESS] = 0;
            for slot in used {
                entity.items[slot] = entity.items[slot].take().and_then(|stack| stack.shrink(1));
            }
            entity.items[OUTPUT] = Some(result);
        }
    }

    fn screen(&self, _: &dyn Host, _: &mut ScreenEvent<'_>) -> Option<Screen> {
        Some(Screen {
            width: 176.0,
            height: 166.0,
            slots: SLOT_POS.iter().map(|p| Some(*p)).collect(),
            inventory_x: 8.0,
            inventory_y: 84.0,
            own_labels: false,
            own_background: true,
            ..Screen::default()
        })
    }

    // The original mod's picture: the panel, then the flame (fuel left) and the arrow (progress).
    fn screen_draw(&self, _: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        const GUI: &str = "scguns:gui/mechanical_press_gui";
        let [x, y] = event.origin;
        let _ = event
            .draw
            .sprite(GUI, [0.0, 0.0, 176.0, 166.0], [x, y, 176.0, 166.0], None);
        let value = |slot: usize| event.data.get(slot).copied().unwrap_or(0) as f32;
        let (burn, burn_total) = (value(BURN), value(BURN_TOTAL));
        let (progress, total) = (value(PROGRESS), value(TOTAL));
        if burn > 0.0 && burn_total > 0.0 {
            let h = (14.0 * burn / burn_total).ceil().min(14.0);
            let _ = event.draw.sprite(
                GUI,
                [176.0, 14.0 - h, 14.0, h],
                [x + 86.0, y + 46.0 + 14.0 - h, 14.0, h],
                None,
            );
        }
        if progress > 0.0 && total > 0.0 {
            let w = (24.0 * progress / total).floor().min(24.0);
            let _ = event
                .draw
                .sprite(GUI, [176.0, 15.0, w, 17.0], [x + 84.0, y + 26.0, w, 17.0], None);
        }
    }
}

// Molds only go in the mold slot, fuel only in the fuel slot, and coal stays out of the inputs, so that
// Shift+click sends each thing to its place.
pub struct PressMenu;

#[mod_api::horizon_part]
impl MenuPart for PressMenu {
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main || event.slot >= OUTPUT {
            return;
        }
        let item = event.stack.item();
        let mold = MOLDS.iter().any(|id| key(host, id) == Some(item));
        let coal = ["minecraft:coal", "minecraft:charcoal"]
            .iter()
            .any(|id| key(host, id) == Some(item));
        if event.slot == MOLD {
            event.may_place &= mold;
        } else if event.slot == FUEL {
            event.may_place &= host.item_burn_time(item).is_some() && !mold;
        } else {
            event.may_place &= !mold && !coal;
        }
    }
}
