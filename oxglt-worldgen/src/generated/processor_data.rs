// Generated from Minecraft 26.4.1 processor lists.
static PROCESSOR_LIST_JSON: &[(&str, &str)] = &[
    ("ancient_city_generic_degradation", include_str!("../../data/vanilla/worldgen/processor_list/ancient_city_generic_degradation.json")),
    ("ancient_city_start_degradation", include_str!("../../data/vanilla/worldgen/processor_list/ancient_city_start_degradation.json")),
    ("ancient_city_walls_degradation", include_str!("../../data/vanilla/worldgen/processor_list/ancient_city_walls_degradation.json")),
    ("bastion_generic_degradation", include_str!("../../data/vanilla/worldgen/processor_list/bastion_generic_degradation.json")),
    ("bottom_rampart", include_str!("../../data/vanilla/worldgen/processor_list/bottom_rampart.json")),
    ("bridge", include_str!("../../data/vanilla/worldgen/processor_list/bridge.json")),
    ("empty", include_str!("../../data/vanilla/worldgen/processor_list/empty.json")),
    ("entrance_replacement", include_str!("../../data/vanilla/worldgen/processor_list/entrance_replacement.json")),
    ("farm_desert", include_str!("../../data/vanilla/worldgen/processor_list/farm_desert.json")),
    ("farm_plains", include_str!("../../data/vanilla/worldgen/processor_list/farm_plains.json")),
    ("farm_savanna", include_str!("../../data/vanilla/worldgen/processor_list/farm_savanna.json")),
    ("farm_snowy", include_str!("../../data/vanilla/worldgen/processor_list/farm_snowy.json")),
    ("farm_taiga", include_str!("../../data/vanilla/worldgen/processor_list/farm_taiga.json")),
    ("fossil_coal", include_str!("../../data/vanilla/worldgen/processor_list/fossil_coal.json")),
    ("fossil_diamonds", include_str!("../../data/vanilla/worldgen/processor_list/fossil_diamonds.json")),
    ("fossil_rot", include_str!("../../data/vanilla/worldgen/processor_list/fossil_rot.json")),
    ("high_rampart", include_str!("../../data/vanilla/worldgen/processor_list/high_rampart.json")),
    ("high_wall", include_str!("../../data/vanilla/worldgen/processor_list/high_wall.json")),
    ("housing", include_str!("../../data/vanilla/worldgen/processor_list/housing.json")),
    ("mossify_10_percent", include_str!("../../data/vanilla/worldgen/processor_list/mossify_10_percent.json")),
    ("mossify_20_percent", include_str!("../../data/vanilla/worldgen/processor_list/mossify_20_percent.json")),
    ("mossify_70_percent", include_str!("../../data/vanilla/worldgen/processor_list/mossify_70_percent.json")),
    ("outpost_rot", include_str!("../../data/vanilla/worldgen/processor_list/outpost_rot.json")),
    ("rampart_degradation", include_str!("../../data/vanilla/worldgen/processor_list/rampart_degradation.json")),
    ("roof", include_str!("../../data/vanilla/worldgen/processor_list/roof.json")),
    ("side_wall_degradation", include_str!("../../data/vanilla/worldgen/processor_list/side_wall_degradation.json")),
    ("stable_degradation", include_str!("../../data/vanilla/worldgen/processor_list/stable_degradation.json")),
    ("street_plains", include_str!("../../data/vanilla/worldgen/processor_list/street_plains.json")),
    ("street_savanna", include_str!("../../data/vanilla/worldgen/processor_list/street_savanna.json")),
    ("street_snowy_or_taiga", include_str!("../../data/vanilla/worldgen/processor_list/street_snowy_or_taiga.json")),
    ("trail_ruins_houses_archaeology", include_str!("../../data/vanilla/worldgen/processor_list/trail_ruins_houses_archaeology.json")),
    ("trail_ruins_roads_archaeology", include_str!("../../data/vanilla/worldgen/processor_list/trail_ruins_roads_archaeology.json")),
    ("trail_ruins_tower_top_archaeology", include_str!("../../data/vanilla/worldgen/processor_list/trail_ruins_tower_top_archaeology.json")),
    ("treasure_rooms", include_str!("../../data/vanilla/worldgen/processor_list/treasure_rooms.json")),
    ("trial_chambers_copper_bulb_degradation", include_str!("../../data/vanilla/worldgen/processor_list/trial_chambers_copper_bulb_degradation.json")),
    ("zombie_desert", include_str!("../../data/vanilla/worldgen/processor_list/zombie_desert.json")),
    ("zombie_plains", include_str!("../../data/vanilla/worldgen/processor_list/zombie_plains.json")),
    ("zombie_savanna", include_str!("../../data/vanilla/worldgen/processor_list/zombie_savanna.json")),
    ("zombie_snowy", include_str!("../../data/vanilla/worldgen/processor_list/zombie_snowy.json")),
    ("zombie_taiga", include_str!("../../data/vanilla/worldgen/processor_list/zombie_taiga.json")),
];

pub(crate) fn processor_list_json(name: &str) -> Option<&'static str> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    PROCESSOR_LIST_JSON
        .binary_search_by_key(&name, |(n, _)| *n)
        .ok()
        .map(|i| PROCESSOR_LIST_JSON[i].1)
}
