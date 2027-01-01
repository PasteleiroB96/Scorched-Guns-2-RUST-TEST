// Client side of the Mechanical Press's recipe panel: the "?" button in the window and, at its left, one
// recipe per page. Linked to: press (forwards the screen hooks), press_recipes (what it shows).

use crate::press_recipes::RECIPES;
use mod_api::*;
use std::sync::atomic::{AtomicUsize, Ordering};

// 0: closed; otherwise the number of the page shown, from 1.
static PAGE: AtomicUsize = AtomicUsize::new(0);

// Rectangles in GUI pixels from the window's top left (negative x: left of the window).
const OPEN: [f32; 4] = [150.0, 6.0, 18.0, 18.0];
const PANEL: [f32; 4] = [-116.0, 0.0, 112.0, 112.0];
const PREV: [f32; 4] = [-110.0, 88.0, 20.0, 20.0];
const NEXT: [f32; 4] = [-30.0, 88.0, 20.0, 20.0];
const INPUT_Y: f32 = 24.0;
const MOLD_AT: [f32; 2] = [-110.0, 46.0];
const RESULT_AT: [f32; 2] = [-56.0, 66.0];
const TEXT_COLOR: u32 = 0xFFFFFFFF;

fn inside(point: [f32; 2], rect: [f32; 4]) -> bool {
    point[0] >= rect[0]
        && point[0] < rect[0] + rect[2]
        && point[1] >= rect[1]
        && point[1] < rect[1] + rect[3]
}

fn input_at(index: usize) -> [f32; 2] {
    [-110.0 + 18.0 * index as f32, INPUT_Y]
}

// A click on the button or on the panel. Returning a button number keeps the press from doing anything
// else (such as throwing the carried item); the press does nothing on the server.
pub fn click(at: [f32; 2]) -> Option<i32> {
    let page = PAGE.load(Ordering::Relaxed);
    let count = RECIPES.len();
    if inside(at, OPEN) {
        PAGE.store(usize::from(page == 0), Ordering::Relaxed);
    } else if page > 0 && inside(at, PREV) {
        PAGE.store((page + count - 2) % count + 1, Ordering::Relaxed);
    } else if page > 0 && inside(at, NEXT) {
        PAGE.store(page % count + 1, Ordering::Relaxed);
    } else if !(page > 0 && inside(at, PANEL)) {
        return None;
    }
    Some(0)
}

fn name(host: &dyn ClientHost, id: &str) -> String {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    for kind in ["item", "block"] {
        if let Some(text) = host.translate(&format!("{kind}.{namespace}.{path}")) {
            return text;
        }
    }
    path.to_string()
}

fn icon(host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>, at: [f32; 2], id: &str) {
    let Some(key) = Identifier::parse(id).ok().and_then(|id| host.item_key(&id)) else {
        return;
    };
    let Some(stack) = ItemStack::new(key, 1) else {
        return;
    };
    let [x, y] = event.origin;
    let _ = event.draw.item_stack(&stack, [x + at[0], y + at[1]], 16.0);
}

fn text(event: &mut ScreenDrawEvent<'_>, at: [f32; 2], words: &str) {
    let [x, y] = event.origin;
    event
        .draw
        .text(words, [x + at[0], y + at[1]], TEXT_COLOR, true);
}

fn button(event: &mut ScreenDrawEvent<'_>, rect: [f32; 4], label: &str) {
    let [x, y] = event.origin;
    let _ = event.draw.widget_button(
        [x + rect[0], y + rect[1], rect[2], rect[3]],
        &Text::literal(label),
        true,
        false,
    );
}

pub fn draw(host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
    button(event, OPEN, "?");
    let page = PAGE.load(Ordering::Relaxed);
    if page == 0 {
        return;
    }
    let Some(recipe) = RECIPES.get(page - 1) else {
        return;
    };
    let [x, y] = event.origin;
    event
        .draw
        .fill([x + PANEL[0], y + PANEL[1], PANEL[2], PANEL[3]], 0xE0202020);
    text(event, [-110.0, 8.0], &format!("{} / {}", page, RECIPES.len()));
    for (index, id) in recipe.inputs.iter().enumerate() {
        icon(host, event, input_at(index), id);
    }
    if let Some(mold) = recipe.mold {
        icon(host, event, MOLD_AT, mold);
    }
    text(event, [-90.0, 70.0], &format!("= {} x", recipe.count));
    icon(host, event, RESULT_AT, recipe.result);
    button(event, PREV, "<");
    button(event, NEXT, ">");
}

// The name of the item under the pointer on the panel.
pub fn tooltip(host: &dyn ClientHost, at: [f32; 2], lines: &mut Vec<String>) {
    let page = PAGE.load(Ordering::Relaxed);
    let Some(recipe) = page.checked_sub(1).and_then(|page| RECIPES.get(page)) else {
        return;
    };
    let over = |spot: [f32; 2]| inside(at, [spot[0], spot[1], 16.0, 16.0]);
    let id = recipe
        .inputs
        .iter()
        .enumerate()
        .find(|(index, _)| over(input_at(*index)))
        .map(|(_, id)| *id)
        .or_else(|| recipe.mold.filter(|_| over(MOLD_AT)))
        .or_else(|| over(RESULT_AT).then_some(recipe.result));
    if let Some(id) = id {
        lines.push(name(host, id));
    }
}
