// The list of Mechanical Press recipes, and nothing else, so that every reader shows the same ones.
// Linked to: press (makes them), press_screen and blueprint_screen (show them). A future recipe viewer (JEI) page would read it too.

pub(crate) struct PressRecipe {
    pub(crate) mold: Option<&'static str>,
    // One item of each, in any input slot.
    pub(crate) inputs: &'static [&'static str],
    pub(crate) result: &'static str,
    pub(crate) count: u32,
    pub(crate) time: i32,
}

// From the original mod's `mech_press` recipes: same results, amounts and times.
pub(crate) static RECIPES: &[PressRecipe] = &[
    PressRecipe { mold: Some("scguns:gun_parts_mold"), inputs: &["minecraft:iron_block"], result: "scguns:gun_parts", count: 2, time: 300 },
    PressRecipe { mold: Some("scguns:small_casing_mold"), inputs: &["minecraft:copper_ingot"], result: "scguns:small_copper_casing", count: 14, time: 50 },
    PressRecipe { mold: Some("scguns:medium_casing_mold"), inputs: &["minecraft:copper_ingot"], result: "scguns:medium_copper_casing", count: 10, time: 50 },
    PressRecipe { mold: None, inputs: &["scguns:small_copper_casing", "scguns:gunpowder_dust", "minecraft:iron_nugget"], result: "scguns:compact_copper_round", count: 1, time: 15 },
    PressRecipe { mold: None, inputs: &["scguns:medium_copper_casing", "scguns:gunpowder_dust", "minecraft:iron_nugget"], result: "scguns:standard_copper_round", count: 1, time: 15 },
    PressRecipe { mold: None, inputs: &["scguns:small_copper_casing", "minecraft:paper", "scguns:buckshot"], result: "scguns:shotgun_shell", count: 1, time: 15 },
];
