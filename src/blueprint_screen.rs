// Client screen of the blueprint: recipe pages with the name and description of each gun (from the lang files).
// Before its guns, the Frontier Blueprint has pages that only show how the Mechanical Press makes the ammo,
// on a sheet of their own (blueprint_press.png).
// Linked to: blueprint (sends the chosen page to the server), bench (gun recipes), press_recipes (ammo).

use crate::bench;
use crate::press_recipes::{PressRecipe, RECIPES};
use mod_api::*;
use std::sync::Mutex;
use crate::locks::MutexExt;

const MOD_ID: &str = "scguns";
const PAPER: &str = "scguns:gui/blueprint";
const CHECK: &str = "scguns:gui/blueprint_check";
// The part of the image that holds the sheet (the rest is transparent).
const PAPER_SRC: [f32; 4] = [16.0, 3.0, 155.0, 177.0];
// The check mark in blueprint_check.png (the sheet cut-out, with its origin at (16, 3) of blueprint.png).
const CHECK_SRC: [f32; 4] = [13.0, 144.0, 34.0, 26.0];
const WINDOW_WIDTH: f32 = 192.0;
// From the top of the sheet to the bottom of the last button.
const ASSEMBLY_HEIGHT: f32 = 235.0;
const RESULT_AT: usize = 10;
const BLUEPRINT_AT: usize = 11;
const TEXT_COLOR: u32 = 0xFF1A2760;
const DESCRIPTION_WIDTH: f32 = 139.0;
// The description stops above the check mark and buttons: 6 lines of 9 pixels.
const DESCRIPTION_LINES: usize = 6;
// The blueprint that shows the ammo pages.
const AMMO_BLUEPRINT: &str = "scguns:frontier_blueprint";
// The Mechanical Press silhouette on those pages: where it goes on the sheet and its size.
const HINT: &str = "scguns:gui/press_hint";
const HINT_AT: [f32; 2] = [24.0, 40.0];
const HINT_SIZE: [f32; 2] = [27.0, 27.0];
// The press sheet and where its slots are: three inputs and the result.
const PRESS_PAPER: &str = "scguns:gui/blueprint_press";
const PRESS_INPUTS: [[f32; 2]; 3] = [[40.0, 17.0], [58.0, 17.0], [76.0, 17.0]];
const PRESS_RESULT: [f32; 2] = [128.0, 17.0];

#[derive(Clone, Copy)]
struct Layout {
    origin: [f32; 2],
    prev: [f32; 4],
    next: [f32; 4],
    done: [f32; 4],
    set: [f32; 4],
}

impl Layout {
    // Sheet and buttons centered on screen.
    fn new(width: f32, height: f32) -> Self {
        let ox = ((width - WINDOW_WIDTH) / 2.0).floor();
        let oy = (((height - ASSEMBLY_HEIGHT) / 2.0).floor() - 3.0).max(0.0);
        let wide_x = ((width - 200.0) / 2.0).floor();
        Self {
            origin: [ox, oy],
            prev: [ox + 117.0, oy + 151.0, 20.0, 20.0],
            next: [ox + 142.0, oy + 151.0, 20.0, 20.0],
            done: [wide_x, oy + 194.0, 200.0, 20.0],
            set: [wide_x, oy + 218.0, 200.0, 20.0],
        }
    }
}

struct State {
    // The page (recipe) the screen shows.
    page: usize,
    // The page of the recipe the blueprint holds, if any.
    set: Option<usize>,
    // Requests carried out by the client tick, because screen hooks cannot write.
    send: Option<usize>,
    close: bool,
    layout: Option<Layout>,
}

static STATE: Mutex<State> = Mutex::new(State {
    page: 0,
    set: None,
    send: None,
    close: false,
    layout: None,
});

// The message that takes the chosen recipe to the server.
static SET_RECIPE: Mutex<Option<ToServer<VarInt>>> = Mutex::new(None);

pub fn keep(token: ToServer<VarInt>) {
    *SET_RECIPE.guard() = Some(token);
}

fn inside(point: [f32; 2], rect: [f32; 4]) -> bool {
    point[0] >= rect[0]
        && point[0] < rect[0] + rect[2]
        && point[1] >= rect[1]
        && point[1] < rect[1] + rect[3]
}

// Name and description of a gun, in the player's language (lang files: `item.*` and `scguns.desc.*`).
fn info(host: &dyn ClientHost, id: &str) -> (String, String) {
    let short = id.split_once(':').map_or(id, |(_, path)| path);
    (
        tr(host, &format!("item.scguns.{short}")),
        tr(host, &format!("scguns.desc.{short}")),
    )
}

// The text of a translation key, or the key itself when there is none.
fn tr(host: &dyn ClientHost, key: &str) -> String {
    host.translate(key).unwrap_or_else(|| key.to_string())
}

// Minecraft's book page sound, for this player only (client interface sound).
fn page_turn(host: &dyn ClientHost) {
    let _ = host.play_local_sound(&SoundPlay::ui("minecraft:item.book.page_turn"), 0);
}

// The press recipes shown as pages: the ones without a mold (the ammo).
fn ammo() -> impl Iterator<Item = &'static PressRecipe> {
    RECIPES.iter().filter(|recipe| recipe.mold.is_none())
}

// Pages are numbered with the gun recipes first, then the ammo. The arrows follow `order`, not the numbers.
fn page_count() -> usize {
    bench::defs().len() + ammo().count()
}

fn blueprint_of(page: usize) -> &'static str {
    bench::defs()
        .get(page)
        .map_or(AMMO_BLUEPRINT, |def| def.blueprint)
}

// The pages in the order the arrows turn them: Antique guns, then the ammo, then the Frontier guns.
fn order() -> Vec<usize> {
    let guns = bench::defs().len();
    let mut pages: Vec<usize> = (0..guns)
        .filter(|page| blueprint_of(*page) != AMMO_BLUEPRINT)
        .collect();
    pages.extend(guns..page_count());
    pages.extend((0..guns).filter(|page| blueprint_of(*page) == AMMO_BLUEPRINT));
    pages
}

// Opens the screen at the page of the recipe the blueprint already holds (or the first).
pub fn open(host: &mut dyn ClientHost, page: usize, set: Option<usize>) {
    {
        let mut state = STATE.guard();
        // With no recipe set, the Frontier Blueprint opens on its first page: the ammo.
        state.page = if set.is_none() && blueprint_of(page) == AMMO_BLUEPRINT {
            bench::defs().len()
        } else {
            page
        };
        state.set = set;
        state.send = None;
        state.close = false;
    }
    let _ = host.mod_screen_open(MOD_ID);
}

fn icon(
    host: &dyn ClientHost,
    event: &mut ScreenRenderPostEvent<'_>,
    origin: [f32; 2],
    at: [f32; 2],
    id: &str,
    count: u32,
) {
    let Ok(identifier) = Identifier::parse(id) else {
        return;
    };
    let Some(key) = host.item_key(&identifier) else {
        return;
    };
    let Some(stack) = ItemStack::new(key, count) else {
        return;
    };
    let _ = event
        .draw
        .item_stack(&stack, [origin[0] + at[0], origin[1] + at[1]], 16.0);
}

pub fn draw(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if host.mod_screen() != Some(MOD_ID) {
        return;
    }
    let [width, height] = event.draw.size();
    let layout = Layout::new(width, height);
    let (page, set) = {
        let mut state = STATE.guard();
        state.layout = Some(layout);
        (state.page.min(page_count() - 1), state.set)
    };
    let selected = set == Some(page);
    let [ox, oy] = layout.origin;
    let mouse = event.screen.mouse;
    // A gun page has a bench recipe; an ammo page has a press recipe.
    let def = bench::defs().get(page);
    let pressed_ammo = ammo().nth(page.wrapping_sub(bench::defs().len()));

    event.draw.fill([0.0, 0.0, width, height], 0x40000000);
    let paper = if def.is_some() { PAPER } else { PRESS_PAPER };
    if !event
        .draw
        .sprite(paper, PAPER_SRC, [ox + 16.0, oy + 3.0, 155.0, 177.0], None)
    {
        event.draw.fill([ox + 16.0, oy + 3.0, 155.0, 177.0], 0xFFB2DFFF);
    }

    // The ingredient grid, the blueprint and the result.
    let mut ingredients: Vec<([f32; 2], &str)> = Vec::new();
    if let Some(def) = def {
        for (i, need) in def.needs.iter().enumerate() {
            if let Some(id) = need {
                ingredients.push((bench::SLOT_POS[i], crate::blueprint::display_id(id)));
            }
        }
    } else if let Some(recipe) = pressed_ammo {
        ingredients.extend(PRESS_INPUTS.into_iter().zip(recipe.inputs.iter().copied()));
    }
    for (at, id) in ingredients {
        icon(host, event, layout.origin, at, id, 1);
    }
    let (result, count) = match (def, pressed_ammo) {
        (Some(def), _) => (def.result, def.count),
        (None, Some(recipe)) => (recipe.result, recipe.count),
        (None, None) => return,
    };
    // The press sheet has no blueprint slot.
    let result_at = if def.is_some() {
        icon(
            host,
            event,
            layout.origin,
            bench::SLOT_POS[BLUEPRINT_AT],
            blueprint_of(page),
            1,
        );
        bench::SLOT_POS[RESULT_AT]
    } else {
        PRESS_RESULT
    };
    icon(host, event, layout.origin, result_at, result, count);
    // The hint that this one is made somewhere else.
    if def.is_none() {
        let _ = event.draw.sprite(
            HINT,
            [0.0, 0.0, HINT_SIZE[0], HINT_SIZE[1]],
            [ox + HINT_AT[0], oy + HINT_AT[1], HINT_SIZE[0], HINT_SIZE[1]],
            None,
        );
    }

    // The name (above the line on the sheet) and the description, wrapped in lines.
    let (name, description) = info(host, result);
    event
        .draw
        .text(&name, [ox + 28.0, oy + 77.0], TEXT_COLOR, false);
    let mut line = String::new();
    let mut y = oy + 92.0;
    let mut drawn = 0;
    for word in description.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && event.draw.text_width(&candidate) > DESCRIPTION_WIDTH {
            event.draw.text(&line, [ox + 21.0, y], TEXT_COLOR, false);
            drawn += 1;
            if drawn == DESCRIPTION_LINES {
                line.clear();
                break;
            }
            y += 9.0;
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        event.draw.text(&line, [ox + 21.0, y], TEXT_COLOR, false);
    }

    // The green check, when this page's recipe is the one the blueprint holds.
    if selected {
        let _ = event.draw.sprite(
            CHECK,
            CHECK_SRC,
            [
                ox + 16.0 + CHECK_SRC[0],
                oy + 3.0 + CHECK_SRC[1],
                CHECK_SRC[2],
                CHECK_SRC[3],
            ],
            None,
        );
    }

    // The buttons. With the recipe already set, the lower button is greyed out.
    let set_label = tr(
        host,
        if selected {
            "scguns.blueprint.recipe_set"
        } else {
            "scguns.blueprint.set_recipe"
        },
    );
    let done_label = tr(host, "gui.done");
    let mut buttons = vec![
        (layout.prev, "<", true),
        (layout.next, ">", true),
        (layout.done, done_label.as_str(), true),
    ];
    // Ammo pages have nothing to set.
    if def.is_some() {
        buttons.push((layout.set, set_label.as_str(), !selected));
    }
    for (rect, label, active) in buttons {
        let highlighted = active && inside(mouse, rect);
        let _ = event
            .draw
            .widget_button(rect, &Text::literal(label), active, highlighted);
    }
}

// The next (or previous) page of the same blueprint as `page`.
fn turned(page: usize, forward: bool) -> usize {
    let own: Vec<usize> = order()
        .into_iter()
        .filter(|other| blueprint_of(*other) == blueprint_of(page))
        .collect();
    let Some(at) = own.iter().position(|other| *other == page) else {
        return page;
    };
    let step = if forward { 1 } else { own.len() - 1 };
    own[(at + step) % own.len()]
}

// A click on the screen: previous page, next, Set recipe or Done. Every click is consumed.
pub fn pressed(host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> Flow {
    if host.mod_screen() != Some(MOD_ID) {
        return Flow::Continue;
    }
    if event.button == 0 {
        let mouse = event.screen.mouse;
        let count = page_count();
        let mut state = STATE.guard();
        if let Some(layout) = state.layout {
            if inside(mouse, layout.prev) {
                state.page = turned(state.page.min(count - 1), false);
                page_turn(host);
            } else if inside(mouse, layout.next) {
                state.page = turned(state.page.min(count - 1), true);
                page_turn(host);
            } else if inside(mouse, layout.set) && state.page < bench::defs().len() {
                let page = state.page.min(count - 1);
                if state.set != Some(page) {
                    state.set = Some(page);
                    state.send = Some(page);
                }
            } else if inside(mouse, layout.done) {
                state.close = true;
            }
        }
    }
    Flow::Cancel
}

// Screen hooks only get a read-only client, so sending to the server and
// "Done" happen here, on the client tick.
pub fn tick(host: &mut dyn ClientHost) {
    let (close, send) = {
        let mut state = STATE.guard();
        (std::mem::take(&mut state.close), state.send.take())
    };
    if let Some(page) = send {
        if let Some(token) = SET_RECIPE.guard().as_ref() {
            let _ = token.send(host, &VarInt(page as i32));
        }
    }
    if close {
        host.mod_screen_close(MOD_ID);
    }
}
