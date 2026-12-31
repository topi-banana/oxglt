// Generated from Minecraft 26.4.1 blocks.json report.

#[derive(Clone, Copy)]
pub struct PropertyDef {
    pub(crate) name: &'static str,
    pub(crate) values: &'static [&'static str],
    default_index: usize,
}

#[derive(Clone, Copy)]
pub struct BlockDef {
    pub(crate) name: &'static str,
    min_id: u16,
    pub(crate) default_id: u16,
    pub(crate) props: &'static [PropertyDef],
}

impl BlockDef {
    pub(crate) fn state_id(&self, overrides: &[(&'static str, &'static str)]) -> u16 {
        let mut indices = [0usize; 8];
        for (i, prop) in self.props.iter().enumerate() {
            indices[i] = prop.default_index;
        }
        for &(name, value) in overrides {
            for (i, prop) in self.props.iter().enumerate() {
                if prop.name == name {
                    if let Some(pos) = prop.values.iter().position(|&v| v == value) {
                        indices[i] = pos;
                    }
                    break;
                }
            }
        }
        self.state_id_from_indices(&indices[..self.props.len()])
    }
    fn state_id_from_indices(&self, indices: &[usize]) -> u16 {
        let mut index = 0usize;
        for (prop, &value_index) in self.props.iter().zip(indices) {
            index = index * prop.values.len() + value_index;
        }
        self.min_id + index as u16
    }
    fn decode_state(&self, state: u16) -> [usize; 8] {
        let mut out = [0usize; 8];
        let mut index = (state - self.min_id) as usize;
        for i in (0..self.props.len()).rev() {
            let len = self.props[i].values.len();
            out[i] = index % len;
            index /= len;
        }
        out
    }
    pub(crate) fn get_property(&self, state: u16, name: &str) -> Option<&'static str> {
        let indices = self.decode_state(state);
        for (i, prop) in self.props.iter().enumerate() {
            if prop.name == name {
                return Some(prop.values[indices[i]]);
            }
        }
        None
    }
    pub(crate) fn with_property(&self, state: u16, name: &str, value: &str) -> u16 {
        let mut indices = self.decode_state(state);
        for (i, prop) in self.props.iter().enumerate() {
            if prop.name == name {
                if let Some(pos) = prop.values.iter().position(|&v| v == value) {
                    indices[i] = pos;
                }
                break;
            }
        }
        self.state_id_from_indices(&indices[..self.props.len()])
    }
}

pub(crate) static BLOCK_DEFS: &[BlockDef] = &[
    BlockDef {
        name: "acacia_button",
        min_id: 12927,
        default_id: 12936,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_door",
        min_id: 16988,
        default_id: 16999,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_fence",
        min_id: 16572,
        default_id: 16603,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_fence_gate",
        min_id: 16252,
        default_id: 16259,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_hanging_sign",
        min_id: 7695,
        default_id: 7744,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_leaves",
        min_id: 379,
        default_id: 406,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_log",
        min_id: 151,
        default_id: 152,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "acacia_planks",
        min_id: 19,
        default_id: 19,
        props: &[],
    },
    BlockDef {
        name: "acacia_pressure_plate",
        min_id: 8537,
        default_id: 8538,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "acacia_sapling",
        min_id: 38,
        default_id: 38,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "acacia_shelf",
        min_id: 4092,
        default_id: 4101,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_sign",
        min_id: 6987,
        default_id: 7004,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_slab",
        min_id: 16026,
        default_id: 16029,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_stairs",
        min_id: 14152,
        default_id: 14163,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_trapdoor",
        min_id: 9453,
        default_id: 9468,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_wall_hanging_sign",
        min_id: 8359,
        default_id: 8360,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_wall_sign",
        min_id: 7439,
        default_id: 7440,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "acacia_wood",
        min_id: 222,
        default_id: 223,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "activator_rail",
        min_id: 13588,
        default_id: 13601,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "north_south",
                    "east_west",
                    "ascending_east",
                    "ascending_west",
                    "ascending_north",
                    "ascending_south",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "air",
        min_id: 0,
        default_id: 0,
        props: &[],
    },
    BlockDef {
        name: "allium",
        min_id: 3818,
        default_id: 3818,
        props: &[],
    },
    BlockDef {
        name: "amethyst_block",
        min_id: 27588,
        default_id: 27588,
        props: &[],
    },
    BlockDef {
        name: "amethyst_cluster",
        min_id: 27602,
        default_id: 27611,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "ancient_debris",
        min_id: 26005,
        default_id: 26005,
        props: &[],
    },
    BlockDef {
        name: "andesite",
        min_id: 6,
        default_id: 6,
        props: &[],
    },
    BlockDef {
        name: "andesite_slab",
        min_id: 20656,
        default_id: 20659,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "andesite_stairs",
        min_id: 20282,
        default_id: 20293,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "andesite_wall",
        min_id: 23272,
        default_id: 23275,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "anvil",
        min_id: 13375,
        default_id: 13375,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "attached_melon_stem",
        min_id: 10485,
        default_id: 10485,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "attached_pumpkin_stem",
        min_id: 10481,
        default_id: 10481,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "azalea",
        min_id: 35778,
        default_id: 35778,
        props: &[],
    },
    BlockDef {
        name: "azalea_leaves",
        min_id: 603,
        default_id: 630,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "azure_bluet",
        min_id: 3819,
        default_id: 3819,
        props: &[],
    },
    BlockDef {
        name: "bamboo",
        min_id: 19465,
        default_id: 19465,
        props: &[
            PropertyDef {
                name: "age",
                values: &["0", "1"],
                default_index: 0,
            },
            PropertyDef {
                name: "leaves",
                values: &["none", "small", "large"],
                default_index: 0,
            },
            PropertyDef {
                name: "stage",
                values: &["0", "1"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "bamboo_block",
        min_id: 174,
        default_id: 175,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "bamboo_button",
        min_id: 13071,
        default_id: 13080,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_door",
        min_id: 17372,
        default_id: 17383,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_fence",
        min_id: 16764,
        default_id: 16795,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_fence_gate",
        min_id: 16444,
        default_id: 16451,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_hanging_sign",
        min_id: 8271,
        default_id: 8320,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_mosaic",
        min_id: 29,
        default_id: 29,
        props: &[],
    },
    BlockDef {
        name: "bamboo_mosaic_slab",
        min_id: 16068,
        default_id: 16071,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_mosaic_stairs",
        min_id: 14712,
        default_id: 14723,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_planks",
        min_id: 28,
        default_id: 28,
        props: &[],
    },
    BlockDef {
        name: "bamboo_pressure_plate",
        min_id: 8549,
        default_id: 8550,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "bamboo_sapling",
        min_id: 19464,
        default_id: 19464,
        props: &[],
    },
    BlockDef {
        name: "bamboo_shelf",
        min_id: 4156,
        default_id: 4165,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_sign",
        min_id: 7211,
        default_id: 7228,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_slab",
        min_id: 16062,
        default_id: 16065,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_stairs",
        min_id: 14632,
        default_id: 14643,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_trapdoor",
        min_id: 9837,
        default_id: 9852,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_wall_hanging_sign",
        min_id: 8431,
        default_id: 8432,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bamboo_wall_sign",
        min_id: 7495,
        default_id: 7496,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "barrel",
        min_id: 24928,
        default_id: 24929,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "barrier",
        min_id: 14793,
        default_id: 14794,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "basalt",
        min_id: 9083,
        default_id: 9084,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "beacon",
        min_id: 12135,
        default_id: 12135,
        props: &[],
    },
    BlockDef {
        name: "bedrock",
        min_id: 88,
        default_id: 88,
        props: &[],
    },
    BlockDef {
        name: "bee_nest",
        min_id: 25954,
        default_id: 25954,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "honey_level",
                values: &["0", "1", "2", "3", "4", "5"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "beehive",
        min_id: 25978,
        default_id: 25978,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "honey_level",
                values: &["0", "1", "2", "3", "4", "5"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "beetroots",
        min_id: 17617,
        default_id: 17617,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "bell",
        min_id: 24991,
        default_id: 24992,
        props: &[
            PropertyDef {
                name: "attachment",
                values: &["floor", "ceiling", "single_wall", "double_wall"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "big_dripleaf",
        min_id: 35830,
        default_id: 35831,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "tilt",
                values: &["none", "unstable", "partial", "full"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "big_dripleaf_stem",
        min_id: 35862,
        default_id: 35863,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_button",
        min_id: 12879,
        default_id: 12888,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_door",
        min_id: 16860,
        default_id: 16871,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_fence",
        min_id: 16508,
        default_id: 16539,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_fence_gate",
        min_id: 16188,
        default_id: 16195,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_hanging_sign",
        min_id: 7631,
        default_id: 7680,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_leaves",
        min_id: 323,
        default_id: 350,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_log",
        min_id: 145,
        default_id: 146,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "birch_planks",
        min_id: 17,
        default_id: 17,
        props: &[],
    },
    BlockDef {
        name: "birch_pressure_plate",
        min_id: 8533,
        default_id: 8534,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "birch_sapling",
        min_id: 34,
        default_id: 34,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "birch_shelf",
        min_id: 4220,
        default_id: 4229,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_sign",
        min_id: 6955,
        default_id: 6972,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_slab",
        min_id: 16014,
        default_id: 16017,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_stairs",
        min_id: 11963,
        default_id: 11974,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_trapdoor",
        min_id: 9325,
        default_id: 9340,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_wall_hanging_sign",
        min_id: 8351,
        default_id: 8352,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_wall_sign",
        min_id: 7431,
        default_id: 7432,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "birch_wood",
        min_id: 216,
        default_id: 217,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "black_banner",
        min_id: 15839,
        default_id: 15847,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "black_bed",
        min_id: 2270,
        default_id: 2273,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "black_candle",
        min_id: 27538,
        default_id: 27541,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "black_candle_cake",
        min_id: 27586,
        default_id: 27587,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "black_carpet",
        min_id: 15171,
        default_id: 15171,
        props: &[],
    },
    BlockDef {
        name: "black_concrete",
        min_id: 17855,
        default_id: 17855,
        props: &[],
    },
    BlockDef {
        name: "black_concrete_powder",
        min_id: 19247,
        default_id: 19247,
        props: &[],
    },
    BlockDef {
        name: "black_concrete_slab",
        min_id: 19226,
        default_id: 19229,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "black_concrete_stairs",
        min_id: 19056,
        default_id: 19067,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "black_glazed_terracotta",
        min_id: 17836,
        default_id: 17836,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "black_shulker_box",
        min_id: 17770,
        default_id: 17774,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "black_stained_glass",
        min_id: 9196,
        default_id: 9196,
        props: &[],
    },
    BlockDef {
        name: "black_stained_glass_pane",
        min_id: 14120,
        default_id: 14151,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "black_terracotta",
        min_id: 13639,
        default_id: 13639,
        props: &[],
    },
    BlockDef {
        name: "black_wall_banner",
        min_id: 15915,
        default_id: 15915,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "black_wool",
        min_id: 2424,
        default_id: 2424,
        props: &[],
    },
    BlockDef {
        name: "black_wool_slab",
        min_id: 3795,
        default_id: 3798,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "black_wool_stairs",
        min_id: 3625,
        default_id: 3636,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blackstone",
        min_id: 26017,
        default_id: 26017,
        props: &[],
    },
    BlockDef {
        name: "blackstone_slab",
        min_id: 26422,
        default_id: 26425,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blackstone_stairs",
        min_id: 26018,
        default_id: 26029,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blackstone_wall",
        min_id: 26098,
        default_id: 26101,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "blast_furnace",
        min_id: 24948,
        default_id: 24949,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_banner",
        min_id: 15775,
        default_id: 15783,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "blue_bed",
        min_id: 2206,
        default_id: 2209,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_candle",
        min_id: 27474,
        default_id: 27477,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_candle_cake",
        min_id: 27578,
        default_id: 27579,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "blue_carpet",
        min_id: 15167,
        default_id: 15167,
        props: &[],
    },
    BlockDef {
        name: "blue_concrete",
        min_id: 17851,
        default_id: 17851,
        props: &[],
    },
    BlockDef {
        name: "blue_concrete_powder",
        min_id: 19243,
        default_id: 19243,
        props: &[],
    },
    BlockDef {
        name: "blue_concrete_slab",
        min_id: 19202,
        default_id: 19205,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_concrete_stairs",
        min_id: 18736,
        default_id: 18747,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_glazed_terracotta",
        min_id: 17820,
        default_id: 17820,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "blue_ice",
        min_id: 19461,
        default_id: 19461,
        props: &[],
    },
    BlockDef {
        name: "blue_orchid",
        min_id: 3817,
        default_id: 3817,
        props: &[],
    },
    BlockDef {
        name: "blue_shulker_box",
        min_id: 17746,
        default_id: 17750,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "blue_stained_glass",
        min_id: 9192,
        default_id: 9192,
        props: &[],
    },
    BlockDef {
        name: "blue_stained_glass_pane",
        min_id: 13992,
        default_id: 14023,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_terracotta",
        min_id: 13635,
        default_id: 13635,
        props: &[],
    },
    BlockDef {
        name: "blue_wall_banner",
        min_id: 15899,
        default_id: 15899,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "blue_wool",
        min_id: 2420,
        default_id: 2420,
        props: &[],
    },
    BlockDef {
        name: "blue_wool_slab",
        min_id: 3771,
        default_id: 3774,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "blue_wool_stairs",
        min_id: 3305,
        default_id: 3316,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bone_block",
        min_id: 17658,
        default_id: 17659,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "bookshelf",
        min_id: 3835,
        default_id: 3835,
        props: &[],
    },
    BlockDef {
        name: "brain_coral",
        min_id: 19345,
        default_id: 19345,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "brain_coral_block",
        min_id: 19329,
        default_id: 19329,
        props: &[],
    },
    BlockDef {
        name: "brain_coral_fan",
        min_id: 19365,
        default_id: 19365,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "brain_coral_wall_fan",
        min_id: 19421,
        default_id: 19421,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "brewing_stand",
        min_id: 11599,
        default_id: 11606,
        props: &[
            PropertyDef {
                name: "has_bottle_0",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "has_bottle_1",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "has_bottle_2",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brick_slab",
        min_id: 16104,
        default_id: 16107,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brick_stairs",
        min_id: 10825,
        default_id: 10836,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brick_wall",
        min_id: 20680,
        default_id: 20683,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "bricks",
        min_id: 3832,
        default_id: 3832,
        props: &[],
    },
    BlockDef {
        name: "brittle_ice",
        min_id: 17651,
        default_id: 17651,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "brown_banner",
        min_id: 15791,
        default_id: 15799,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "brown_bed",
        min_id: 2222,
        default_id: 2225,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brown_candle",
        min_id: 27490,
        default_id: 27493,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brown_candle_cake",
        min_id: 27580,
        default_id: 27581,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "brown_carpet",
        min_id: 15168,
        default_id: 15168,
        props: &[],
    },
    BlockDef {
        name: "brown_concrete",
        min_id: 17852,
        default_id: 17852,
        props: &[],
    },
    BlockDef {
        name: "brown_concrete_powder",
        min_id: 19244,
        default_id: 19244,
        props: &[],
    },
    BlockDef {
        name: "brown_concrete_slab",
        min_id: 19208,
        default_id: 19211,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brown_concrete_stairs",
        min_id: 18816,
        default_id: 18827,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brown_glazed_terracotta",
        min_id: 17824,
        default_id: 17824,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "brown_mushroom",
        min_id: 3828,
        default_id: 3828,
        props: &[],
    },
    BlockDef {
        name: "brown_mushroom_block",
        min_id: 9913,
        default_id: 9913,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "brown_shulker_box",
        min_id: 17752,
        default_id: 17756,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "brown_stained_glass",
        min_id: 9193,
        default_id: 9193,
        props: &[],
    },
    BlockDef {
        name: "brown_stained_glass_pane",
        min_id: 14024,
        default_id: 14055,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brown_terracotta",
        min_id: 13636,
        default_id: 13636,
        props: &[],
    },
    BlockDef {
        name: "brown_wall_banner",
        min_id: 15903,
        default_id: 15903,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "brown_wool",
        min_id: 2421,
        default_id: 2421,
        props: &[],
    },
    BlockDef {
        name: "brown_wool_slab",
        min_id: 3777,
        default_id: 3780,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "brown_wool_stairs",
        min_id: 3385,
        default_id: 3396,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "bubble_column",
        min_id: 19480,
        default_id: 19480,
        props: &[PropertyDef {
            name: "drag",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "bubble_coral",
        min_id: 19347,
        default_id: 19347,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "bubble_coral_block",
        min_id: 19330,
        default_id: 19330,
        props: &[],
    },
    BlockDef {
        name: "bubble_coral_fan",
        min_id: 19367,
        default_id: 19367,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "bubble_coral_wall_fan",
        min_id: 19429,
        default_id: 19429,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "budding_amethyst",
        min_id: 27601,
        default_id: 27601,
        props: &[],
    },
    BlockDef {
        name: "bush",
        min_id: 2366,
        default_id: 2366,
        props: &[],
    },
    BlockDef {
        name: "cactus",
        min_id: 9010,
        default_id: 9010,
        props: &[PropertyDef {
            name: "age",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cactus_flower",
        min_id: 9026,
        default_id: 9026,
        props: &[],
    },
    BlockDef {
        name: "cake",
        min_id: 9110,
        default_id: 9110,
        props: &[PropertyDef {
            name: "bites",
            values: &["0", "1", "2", "3", "4", "5", "6"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "calcite",
        min_id: 31358,
        default_id: 31358,
        props: &[],
    },
    BlockDef {
        name: "calcite_pillar",
        min_id: 31359,
        default_id: 31360,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "calcite_slab",
        min_id: 31362,
        default_id: 31365,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "calcite_stairs",
        min_id: 31368,
        default_id: 31379,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "calcite_wall",
        min_id: 31448,
        default_id: 31451,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "calibrated_sculk_sensor",
        min_id: 32692,
        default_id: 32693,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "power",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "sculk_sensor_phase",
                values: &["inactive", "active", "cooldown"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "campfire",
        min_id: 25063,
        default_id: 25066,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "signal_fire",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "candle",
        min_id: 27282,
        default_id: 27285,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "candle_cake",
        min_id: 27554,
        default_id: 27555,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "carrots",
        min_id: 12815,
        default_id: 12815,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3", "4", "5", "6", "7"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cartography_table",
        min_id: 24956,
        default_id: 24956,
        props: &[],
    },
    BlockDef {
        name: "carved_pumpkin",
        min_id: 9102,
        default_id: 9102,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cauldron",
        min_id: 11607,
        default_id: 11607,
        props: &[],
    },
    BlockDef {
        name: "cave_air",
        min_id: 19479,
        default_id: 19479,
        props: &[],
    },
    BlockDef {
        name: "cave_vines",
        min_id: 35723,
        default_id: 35724,
        props: &[
            PropertyDef {
                name: "age",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "berries",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cave_vines_plant",
        min_id: 35775,
        default_id: 35776,
        props: &[PropertyDef {
            name: "berries",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "chain_command_block",
        min_id: 17635,
        default_id: 17641,
        props: &[
            PropertyDef {
                name: "conditional",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "cherry_button",
        min_id: 12951,
        default_id: 12960,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_door",
        min_id: 17052,
        default_id: 17063,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_fence",
        min_id: 16604,
        default_id: 16635,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_fence_gate",
        min_id: 16284,
        default_id: 16291,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_hanging_sign",
        min_id: 7759,
        default_id: 7808,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_leaves",
        min_id: 407,
        default_id: 434,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_log",
        min_id: 154,
        default_id: 155,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "cherry_planks",
        min_id: 20,
        default_id: 20,
        props: &[],
    },
    BlockDef {
        name: "cherry_pressure_plate",
        min_id: 8539,
        default_id: 8540,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "cherry_sapling",
        min_id: 40,
        default_id: 40,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cherry_shelf",
        min_id: 4284,
        default_id: 4293,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_sign",
        min_id: 7019,
        default_id: 7036,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_slab",
        min_id: 16032,
        default_id: 16035,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_stairs",
        min_id: 14232,
        default_id: 14243,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_trapdoor",
        min_id: 9517,
        default_id: 9532,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_wall_hanging_sign",
        min_id: 8367,
        default_id: 8368,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_wall_sign",
        min_id: 7447,
        default_id: 7448,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cherry_wood",
        min_id: 225,
        default_id: 226,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "chest",
        min_id: 5543,
        default_id: 5544,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "chipped_anvil",
        min_id: 13379,
        default_id: 13379,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "chiseled_bookshelf",
        min_id: 3836,
        default_id: 3899,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "slot_0_occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "slot_1_occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "slot_2_occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "slot_3_occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "slot_4_occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "slot_5_occupied",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "chiseled_cinnabar",
        min_id: 31357,
        default_id: 31357,
        props: &[],
    },
    BlockDef {
        name: "chiseled_copper",
        min_id: 33234,
        default_id: 33234,
        props: &[],
    },
    BlockDef {
        name: "chiseled_deepslate",
        min_id: 37537,
        default_id: 37537,
        props: &[],
    },
    BlockDef {
        name: "chiseled_nether_bricks",
        min_id: 27279,
        default_id: 27279,
        props: &[],
    },
    BlockDef {
        name: "chiseled_packed_ice",
        min_id: 15586,
        default_id: 15586,
        props: &[],
    },
    BlockDef {
        name: "chiseled_polished_blackstone",
        min_id: 26431,
        default_id: 26431,
        props: &[],
    },
    BlockDef {
        name: "chiseled_quartz_block",
        min_id: 13504,
        default_id: 13504,
        props: &[],
    },
    BlockDef {
        name: "chiseled_red_sandstone",
        min_id: 15920,
        default_id: 15920,
        props: &[],
    },
    BlockDef {
        name: "chiseled_resin_bricks",
        min_id: 11480,
        default_id: 11480,
        props: &[],
    },
    BlockDef {
        name: "chiseled_sandstone",
        min_id: 678,
        default_id: 678,
        props: &[],
    },
    BlockDef {
        name: "chiseled_soulshale",
        min_id: 33215,
        default_id: 33215,
        props: &[],
    },
    BlockDef {
        name: "chiseled_stone_bricks",
        min_id: 9904,
        default_id: 9904,
        props: &[],
    },
    BlockDef {
        name: "chiseled_sulfur",
        min_id: 30123,
        default_id: 30123,
        props: &[],
    },
    BlockDef {
        name: "chiseled_tuff",
        min_id: 28472,
        default_id: 28472,
        props: &[],
    },
    BlockDef {
        name: "chiseled_tuff_bricks",
        min_id: 28884,
        default_id: 28884,
        props: &[],
    },
    BlockDef {
        name: "chorus_flower",
        min_id: 17506,
        default_id: 17506,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3", "4", "5"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "chorus_plant",
        min_id: 17442,
        default_id: 17505,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cinnabar",
        min_id: 30124,
        default_id: 30124,
        props: &[],
    },
    BlockDef {
        name: "cinnabar_brick_slab",
        min_id: 30947,
        default_id: 30950,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cinnabar_brick_stairs",
        min_id: 30953,
        default_id: 30964,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cinnabar_brick_wall",
        min_id: 31033,
        default_id: 31036,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "cinnabar_bricks",
        min_id: 30946,
        default_id: 30946,
        props: &[],
    },
    BlockDef {
        name: "cinnabar_slab",
        min_id: 30125,
        default_id: 30128,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cinnabar_stairs",
        min_id: 30131,
        default_id: 30142,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cinnabar_wall",
        min_id: 30211,
        default_id: 30214,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "clay",
        min_id: 9027,
        default_id: 9027,
        props: &[],
    },
    BlockDef {
        name: "closed_eyeblossom",
        min_id: 37836,
        default_id: 37836,
        props: &[],
    },
    BlockDef {
        name: "coal_block",
        min_id: 15173,
        default_id: 15173,
        props: &[],
    },
    BlockDef {
        name: "coal_ore",
        min_id: 136,
        default_id: 136,
        props: &[],
    },
    BlockDef {
        name: "coarse_dirt",
        min_id: 11,
        default_id: 11,
        props: &[],
    },
    BlockDef {
        name: "cobbled_deepslate",
        min_id: 35893,
        default_id: 35893,
        props: &[],
    },
    BlockDef {
        name: "cobbled_deepslate_slab",
        min_id: 35974,
        default_id: 35977,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cobbled_deepslate_stairs",
        min_id: 35894,
        default_id: 35905,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cobbled_deepslate_wall",
        min_id: 35980,
        default_id: 35983,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "cobblestone",
        min_id: 14,
        default_id: 14,
        props: &[],
    },
    BlockDef {
        name: "cobblestone_slab",
        min_id: 16098,
        default_id: 16101,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cobblestone_stairs",
        min_id: 7335,
        default_id: 7346,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cobblestone_wall",
        min_id: 12136,
        default_id: 12139,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "cobweb",
        min_id: 2362,
        default_id: 2362,
        props: &[],
    },
    BlockDef {
        name: "cocoa",
        min_id: 11628,
        default_id: 11628,
        props: &[
            PropertyDef {
                name: "age",
                values: &["0", "1", "2"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "command_block",
        min_id: 12123,
        default_id: 12129,
        props: &[
            PropertyDef {
                name: "conditional",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "comparator",
        min_id: 13443,
        default_id: 13444,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "mode",
                values: &["compare", "subtract"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "composter",
        min_id: 25929,
        default_id: 25929,
        props: &[PropertyDef {
            name: "level",
            values: &["0", "1", "2", "3", "4", "5", "6", "7", "8"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "conduit",
        min_id: 19462,
        default_id: 19462,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "copper_bars",
        min_id: 10137,
        default_id: 10168,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_block",
        min_id: 33216,
        default_id: 33216,
        props: &[],
    },
    BlockDef {
        name: "copper_bulb",
        min_id: 34970,
        default_id: 34973,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_chain",
        min_id: 10399,
        default_id: 10402,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_chest",
        min_id: 35002,
        default_id: 35003,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_door",
        min_id: 33930,
        default_id: 33941,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_golem_statue",
        min_id: 35194,
        default_id: 35195,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_grate",
        min_id: 34954,
        default_id: 34955,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "copper_lantern",
        min_id: 25031,
        default_id: 25034,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_ore",
        min_id: 33224,
        default_id: 33224,
        props: &[],
    },
    BlockDef {
        name: "copper_torch",
        min_id: 9094,
        default_id: 9094,
        props: &[],
    },
    BlockDef {
        name: "copper_trapdoor",
        min_id: 34442,
        default_id: 34457,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "copper_wall_torch",
        min_id: 9095,
        default_id: 9095,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cornflower",
        min_id: 3825,
        default_id: 3825,
        props: &[],
    },
    BlockDef {
        name: "cracked_deepslate_bricks",
        min_id: 37538,
        default_id: 37538,
        props: &[],
    },
    BlockDef {
        name: "cracked_deepslate_tiles",
        min_id: 37539,
        default_id: 37539,
        props: &[],
    },
    BlockDef {
        name: "cracked_nether_bricks",
        min_id: 27280,
        default_id: 27280,
        props: &[],
    },
    BlockDef {
        name: "cracked_polished_blackstone_bricks",
        min_id: 26430,
        default_id: 26430,
        props: &[],
    },
    BlockDef {
        name: "cracked_stone_bricks",
        min_id: 9903,
        default_id: 9903,
        props: &[],
    },
    BlockDef {
        name: "crafter",
        min_id: 37576,
        default_id: 37621,
        props: &[
            PropertyDef {
                name: "crafting",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "orientation",
                values: &[
                    "down_east",
                    "down_north",
                    "down_south",
                    "down_west",
                    "up_east",
                    "up_north",
                    "up_south",
                    "up_west",
                    "west_up",
                    "east_up",
                    "north_up",
                    "south_up",
                ],
                default_index: 10,
            },
            PropertyDef {
                name: "triggered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crafting_table",
        min_id: 6866,
        default_id: 6866,
        props: &[],
    },
    BlockDef {
        name: "creaking_heart",
        min_id: 5445,
        default_id: 5452,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "creaking_heart_state",
                values: &["uprooted", "dormant", "awake"],
                default_index: 0,
            },
            PropertyDef {
                name: "natural",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "creeper_head",
        min_id: 13255,
        default_id: 13271,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "creeper_wall_head",
        min_id: 13287,
        default_id: 13288,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_button",
        min_id: 25652,
        default_id: 25661,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_door",
        min_id: 25700,
        default_id: 25711,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_fence",
        min_id: 25236,
        default_id: 25267,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_fence_gate",
        min_id: 25428,
        default_id: 25435,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_fungus",
        min_id: 25161,
        default_id: 25161,
        props: &[],
    },
    BlockDef {
        name: "crimson_hanging_sign",
        min_id: 8015,
        default_id: 8064,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_hyphae",
        min_id: 25154,
        default_id: 25155,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "crimson_nylium",
        min_id: 25160,
        default_id: 25160,
        props: &[],
    },
    BlockDef {
        name: "crimson_planks",
        min_id: 25218,
        default_id: 25218,
        props: &[],
    },
    BlockDef {
        name: "crimson_pressure_plate",
        min_id: 25232,
        default_id: 25233,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "crimson_roots",
        min_id: 25217,
        default_id: 25217,
        props: &[],
    },
    BlockDef {
        name: "crimson_shelf",
        min_id: 4348,
        default_id: 4357,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_sign",
        min_id: 25828,
        default_id: 25845,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_slab",
        min_id: 25220,
        default_id: 25223,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_stairs",
        min_id: 25492,
        default_id: 25503,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_stem",
        min_id: 25148,
        default_id: 25149,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "crimson_trapdoor",
        min_id: 25300,
        default_id: 25315,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_wall_hanging_sign",
        min_id: 8415,
        default_id: 8416,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crimson_wall_sign",
        min_id: 25892,
        default_id: 25893,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "crying_obsidian",
        min_id: 26006,
        default_id: 26006,
        props: &[],
    },
    BlockDef {
        name: "cut_copper",
        min_id: 33226,
        default_id: 33226,
        props: &[],
    },
    BlockDef {
        name: "cut_copper_slab",
        min_id: 33882,
        default_id: 33885,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cut_copper_stairs",
        min_id: 33242,
        default_id: 33253,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cut_red_sandstone",
        min_id: 15921,
        default_id: 15921,
        props: &[],
    },
    BlockDef {
        name: "cut_red_sandstone_slab",
        min_id: 16140,
        default_id: 16143,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cut_sandstone",
        min_id: 679,
        default_id: 679,
        props: &[],
    },
    BlockDef {
        name: "cut_sandstone_slab",
        min_id: 16086,
        default_id: 16089,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_banner",
        min_id: 15743,
        default_id: 15751,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "cyan_bed",
        min_id: 2174,
        default_id: 2177,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_candle",
        min_id: 27442,
        default_id: 27445,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_candle_cake",
        min_id: 27574,
        default_id: 27575,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "cyan_carpet",
        min_id: 15165,
        default_id: 15165,
        props: &[],
    },
    BlockDef {
        name: "cyan_concrete",
        min_id: 17849,
        default_id: 17849,
        props: &[],
    },
    BlockDef {
        name: "cyan_concrete_powder",
        min_id: 19241,
        default_id: 19241,
        props: &[],
    },
    BlockDef {
        name: "cyan_concrete_slab",
        min_id: 19190,
        default_id: 19193,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_concrete_stairs",
        min_id: 18576,
        default_id: 18587,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_glazed_terracotta",
        min_id: 17812,
        default_id: 17812,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cyan_shulker_box",
        min_id: 17734,
        default_id: 17738,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "cyan_stained_glass",
        min_id: 9190,
        default_id: 9190,
        props: &[],
    },
    BlockDef {
        name: "cyan_stained_glass_pane",
        min_id: 13928,
        default_id: 13959,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_terracotta",
        min_id: 13633,
        default_id: 13633,
        props: &[],
    },
    BlockDef {
        name: "cyan_wall_banner",
        min_id: 15891,
        default_id: 15891,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "cyan_wool",
        min_id: 2418,
        default_id: 2418,
        props: &[],
    },
    BlockDef {
        name: "cyan_wool_slab",
        min_id: 3759,
        default_id: 3762,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "cyan_wool_stairs",
        min_id: 3145,
        default_id: 3156,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "damaged_anvil",
        min_id: 13383,
        default_id: 13383,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dandelion",
        min_id: 3813,
        default_id: 3813,
        props: &[],
    },
    BlockDef {
        name: "dark_oak_button",
        min_id: 12975,
        default_id: 12984,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_door",
        min_id: 17116,
        default_id: 17127,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_fence",
        min_id: 16636,
        default_id: 16667,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_fence_gate",
        min_id: 16316,
        default_id: 16323,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_hanging_sign",
        min_id: 7887,
        default_id: 7936,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_leaves",
        min_id: 435,
        default_id: 462,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_log",
        min_id: 157,
        default_id: 158,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "dark_oak_planks",
        min_id: 21,
        default_id: 21,
        props: &[],
    },
    BlockDef {
        name: "dark_oak_pressure_plate",
        min_id: 8541,
        default_id: 8542,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "dark_oak_sapling",
        min_id: 42,
        default_id: 42,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dark_oak_shelf",
        min_id: 4412,
        default_id: 4421,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_sign",
        min_id: 7083,
        default_id: 7100,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_slab",
        min_id: 16038,
        default_id: 16041,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_stairs",
        min_id: 14312,
        default_id: 14323,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_trapdoor",
        min_id: 9581,
        default_id: 9596,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_wall_hanging_sign",
        min_id: 8383,
        default_id: 8384,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_wall_sign",
        min_id: 7463,
        default_id: 7464,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_oak_wood",
        min_id: 228,
        default_id: 229,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "dark_prismarine",
        min_id: 14893,
        default_id: 14893,
        props: &[],
    },
    BlockDef {
        name: "dark_prismarine_slab",
        min_id: 15146,
        default_id: 15149,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dark_prismarine_stairs",
        min_id: 15054,
        default_id: 15065,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "daylight_detector",
        min_id: 13459,
        default_id: 13475,
        props: &[
            PropertyDef {
                name: "inverted",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "power",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dead_brain_coral",
        min_id: 19335,
        default_id: 19335,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_brain_coral_block",
        min_id: 19324,
        default_id: 19324,
        props: &[],
    },
    BlockDef {
        name: "dead_brain_coral_fan",
        min_id: 19355,
        default_id: 19355,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_brain_coral_wall_fan",
        min_id: 19381,
        default_id: 19381,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dead_bubble_coral",
        min_id: 19337,
        default_id: 19337,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_bubble_coral_block",
        min_id: 19325,
        default_id: 19325,
        props: &[],
    },
    BlockDef {
        name: "dead_bubble_coral_fan",
        min_id: 19357,
        default_id: 19357,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_bubble_coral_wall_fan",
        min_id: 19389,
        default_id: 19389,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dead_bush",
        min_id: 2365,
        default_id: 2365,
        props: &[],
    },
    BlockDef {
        name: "dead_fire_coral",
        min_id: 19339,
        default_id: 19339,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_fire_coral_block",
        min_id: 19326,
        default_id: 19326,
        props: &[],
    },
    BlockDef {
        name: "dead_fire_coral_fan",
        min_id: 19359,
        default_id: 19359,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_fire_coral_wall_fan",
        min_id: 19397,
        default_id: 19397,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dead_horn_coral",
        min_id: 19341,
        default_id: 19341,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_horn_coral_block",
        min_id: 19327,
        default_id: 19327,
        props: &[],
    },
    BlockDef {
        name: "dead_horn_coral_fan",
        min_id: 19361,
        default_id: 19361,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_horn_coral_wall_fan",
        min_id: 19405,
        default_id: 19405,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dead_tube_coral",
        min_id: 19333,
        default_id: 19333,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_tube_coral_block",
        min_id: 19323,
        default_id: 19323,
        props: &[],
    },
    BlockDef {
        name: "dead_tube_coral_fan",
        min_id: 19353,
        default_id: 19353,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "dead_tube_coral_wall_fan",
        min_id: 19373,
        default_id: 19373,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "decorated_pot",
        min_id: 37560,
        default_id: 37569,
        props: &[
            PropertyDef {
                name: "cracked",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "deepslate",
        min_id: 35890,
        default_id: 35891,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "deepslate_brick_slab",
        min_id: 37207,
        default_id: 37210,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "deepslate_brick_stairs",
        min_id: 37127,
        default_id: 37138,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "deepslate_brick_wall",
        min_id: 37213,
        default_id: 37216,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "deepslate_bricks",
        min_id: 37126,
        default_id: 37126,
        props: &[],
    },
    BlockDef {
        name: "deepslate_coal_ore",
        min_id: 137,
        default_id: 137,
        props: &[],
    },
    BlockDef {
        name: "deepslate_copper_ore",
        min_id: 33225,
        default_id: 33225,
        props: &[],
    },
    BlockDef {
        name: "deepslate_diamond_ore",
        min_id: 6864,
        default_id: 6864,
        props: &[],
    },
    BlockDef {
        name: "deepslate_emerald_ore",
        min_id: 11729,
        default_id: 11729,
        props: &[],
    },
    BlockDef {
        name: "deepslate_gold_ore",
        min_id: 133,
        default_id: 133,
        props: &[],
    },
    BlockDef {
        name: "deepslate_iron_ore",
        min_id: 135,
        default_id: 135,
        props: &[],
    },
    BlockDef {
        name: "deepslate_lapis_ore",
        min_id: 663,
        default_id: 663,
        props: &[],
    },
    BlockDef {
        name: "deepslate_redstone_ore",
        min_id: 8553,
        default_id: 8554,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "deepslate_tile_slab",
        min_id: 36796,
        default_id: 36799,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "deepslate_tile_stairs",
        min_id: 36716,
        default_id: 36727,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "deepslate_tile_wall",
        min_id: 36802,
        default_id: 36805,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "deepslate_tiles",
        min_id: 36715,
        default_id: 36715,
        props: &[],
    },
    BlockDef {
        name: "detector_rail",
        min_id: 2326,
        default_id: 2339,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "north_south",
                    "east_west",
                    "ascending_east",
                    "ascending_west",
                    "ascending_north",
                    "ascending_south",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "diamond_block",
        min_id: 6865,
        default_id: 6865,
        props: &[],
    },
    BlockDef {
        name: "diamond_ore",
        min_id: 6863,
        default_id: 6863,
        props: &[],
    },
    BlockDef {
        name: "diorite",
        min_id: 4,
        default_id: 4,
        props: &[],
    },
    BlockDef {
        name: "diorite_slab",
        min_id: 20674,
        default_id: 20677,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "diorite_stairs",
        min_id: 20522,
        default_id: 20533,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "diorite_wall",
        min_id: 24568,
        default_id: 24571,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dirt",
        min_id: 10,
        default_id: 10,
        props: &[],
    },
    BlockDef {
        name: "dirt_path",
        min_id: 17621,
        default_id: 17621,
        props: &[],
    },
    BlockDef {
        name: "dispenser",
        min_id: 665,
        default_id: 666,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "triggered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dragon_egg",
        min_id: 11625,
        default_id: 11625,
        props: &[],
    },
    BlockDef {
        name: "dragon_head",
        min_id: 13295,
        default_id: 13311,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "dragon_wall_head",
        min_id: 13327,
        default_id: 13328,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dried_ghast",
        min_id: 19291,
        default_id: 19292,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "hydration",
                values: &["0", "1", "2", "3"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "dried_kelp_block",
        min_id: 19275,
        default_id: 19275,
        props: &[],
    },
    BlockDef {
        name: "dripstone_block",
        min_id: 35642,
        default_id: 35642,
        props: &[],
    },
    BlockDef {
        name: "dropper",
        min_id: 13612,
        default_id: 13613,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "triggered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "emerald_block",
        min_id: 11882,
        default_id: 11882,
        props: &[],
    },
    BlockDef {
        name: "emerald_ore",
        min_id: 11728,
        default_id: 11728,
        props: &[],
    },
    BlockDef {
        name: "enchanting_table",
        min_id: 11598,
        default_id: 11598,
        props: &[],
    },
    BlockDef {
        name: "end_gateway",
        min_id: 17622,
        default_id: 17622,
        props: &[],
    },
    BlockDef {
        name: "end_portal",
        min_id: 11615,
        default_id: 11615,
        props: &[],
    },
    BlockDef {
        name: "end_portal_frame",
        min_id: 11616,
        default_id: 11620,
        props: &[
            PropertyDef {
                name: "eye",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "end_rod",
        min_id: 17436,
        default_id: 17440,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "end_stone",
        min_id: 11624,
        default_id: 11624,
        props: &[],
    },
    BlockDef {
        name: "end_stone_brick_slab",
        min_id: 20632,
        default_id: 20635,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "end_stone_brick_stairs",
        min_id: 19882,
        default_id: 19893,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "end_stone_brick_wall",
        min_id: 24244,
        default_id: 24247,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "end_stone_bricks",
        min_id: 17602,
        default_id: 17602,
        props: &[],
    },
    BlockDef {
        name: "ender_chest",
        min_id: 11730,
        default_id: 11731,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_chiseled_copper",
        min_id: 33235,
        default_id: 33235,
        props: &[],
    },
    BlockDef {
        name: "exposed_copper",
        min_id: 33217,
        default_id: 33217,
        props: &[],
    },
    BlockDef {
        name: "exposed_copper_bars",
        min_id: 10169,
        default_id: 10200,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_bulb",
        min_id: 34974,
        default_id: 34977,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_chain",
        min_id: 10405,
        default_id: 10408,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_chest",
        min_id: 35026,
        default_id: 35027,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_door",
        min_id: 33994,
        default_id: 34005,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_golem_statue",
        min_id: 35226,
        default_id: 35227,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_grate",
        min_id: 34956,
        default_id: 34957,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "exposed_copper_lantern",
        min_id: 25035,
        default_id: 25038,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_copper_trapdoor",
        min_id: 34506,
        default_id: 34521,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_cut_copper",
        min_id: 33227,
        default_id: 33227,
        props: &[],
    },
    BlockDef {
        name: "exposed_cut_copper_slab",
        min_id: 33888,
        default_id: 33891,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_cut_copper_stairs",
        min_id: 33322,
        default_id: 33333,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "exposed_lightning_rod",
        min_id: 35474,
        default_id: 35493,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "farmland",
        min_id: 6875,
        default_id: 6875,
        props: &[PropertyDef {
            name: "moisture",
            values: &["0", "1", "2", "3", "4", "5", "6", "7"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "fern",
        min_id: 2364,
        default_id: 2364,
        props: &[],
    },
    BlockDef {
        name: "fire",
        min_id: 4931,
        default_id: 4962,
        props: &[
            PropertyDef {
                name: "age",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "fire_coral",
        min_id: 19349,
        default_id: 19349,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "fire_coral_block",
        min_id: 19331,
        default_id: 19331,
        props: &[],
    },
    BlockDef {
        name: "fire_coral_fan",
        min_id: 19369,
        default_id: 19369,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "fire_coral_wall_fan",
        min_id: 19437,
        default_id: 19437,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "firefly_bush",
        min_id: 37839,
        default_id: 37839,
        props: &[],
    },
    BlockDef {
        name: "fletching_table",
        min_id: 24957,
        default_id: 24957,
        props: &[],
    },
    BlockDef {
        name: "flower_pot",
        min_id: 12784,
        default_id: 12784,
        props: &[],
    },
    BlockDef {
        name: "flowering_azalea",
        min_id: 35779,
        default_id: 35779,
        props: &[],
    },
    BlockDef {
        name: "flowering_azalea_leaves",
        min_id: 631,
        default_id: 658,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "frogspawn",
        min_id: 37558,
        default_id: 37558,
        props: &[],
    },
    BlockDef {
        name: "frosted_ice",
        min_id: 17647,
        default_id: 17647,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "furnace",
        min_id: 6883,
        default_id: 6884,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gilded_blackstone",
        min_id: 26842,
        default_id: 26842,
        props: &[],
    },
    BlockDef {
        name: "glass",
        min_id: 661,
        default_id: 661,
        props: &[],
    },
    BlockDef {
        name: "glass_pane",
        min_id: 10447,
        default_id: 10478,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "glow_lichen",
        min_id: 10537,
        default_id: 10664,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "glowstone",
        min_id: 9099,
        default_id: 9099,
        props: &[],
    },
    BlockDef {
        name: "gold_block",
        min_id: 3830,
        default_id: 3830,
        props: &[],
    },
    BlockDef {
        name: "gold_ore",
        min_id: 132,
        default_id: 132,
        props: &[],
    },
    BlockDef {
        name: "golden_dandelion",
        min_id: 3814,
        default_id: 3814,
        props: &[],
    },
    BlockDef {
        name: "granite",
        min_id: 2,
        default_id: 2,
        props: &[],
    },
    BlockDef {
        name: "granite_slab",
        min_id: 20650,
        default_id: 20653,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "granite_stairs",
        min_id: 20202,
        default_id: 20213,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "granite_wall",
        min_id: 21976,
        default_id: 21979,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "grass_block",
        min_id: 8,
        default_id: 9,
        props: &[PropertyDef {
            name: "snowy",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "gravel",
        min_id: 127,
        default_id: 127,
        props: &[],
    },
    BlockDef {
        name: "gray_banner",
        min_id: 15711,
        default_id: 15719,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "gray_bed",
        min_id: 2142,
        default_id: 2145,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gray_candle",
        min_id: 27410,
        default_id: 27413,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gray_candle_cake",
        min_id: 27570,
        default_id: 27571,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "gray_carpet",
        min_id: 15163,
        default_id: 15163,
        props: &[],
    },
    BlockDef {
        name: "gray_concrete",
        min_id: 17847,
        default_id: 17847,
        props: &[],
    },
    BlockDef {
        name: "gray_concrete_powder",
        min_id: 19239,
        default_id: 19239,
        props: &[],
    },
    BlockDef {
        name: "gray_concrete_slab",
        min_id: 19178,
        default_id: 19181,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gray_concrete_stairs",
        min_id: 18416,
        default_id: 18427,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gray_glazed_terracotta",
        min_id: 17804,
        default_id: 17804,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "gray_shulker_box",
        min_id: 17722,
        default_id: 17726,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "gray_stained_glass",
        min_id: 9188,
        default_id: 9188,
        props: &[],
    },
    BlockDef {
        name: "gray_stained_glass_pane",
        min_id: 13864,
        default_id: 13895,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gray_terracotta",
        min_id: 13631,
        default_id: 13631,
        props: &[],
    },
    BlockDef {
        name: "gray_wall_banner",
        min_id: 15883,
        default_id: 15883,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "gray_wool",
        min_id: 2416,
        default_id: 2416,
        props: &[],
    },
    BlockDef {
        name: "gray_wool_slab",
        min_id: 3747,
        default_id: 3750,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "gray_wool_stairs",
        min_id: 2985,
        default_id: 2996,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_banner",
        min_id: 15807,
        default_id: 15815,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "green_bed",
        min_id: 2238,
        default_id: 2241,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_candle",
        min_id: 27506,
        default_id: 27509,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_candle_cake",
        min_id: 27582,
        default_id: 27583,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "green_carpet",
        min_id: 15169,
        default_id: 15169,
        props: &[],
    },
    BlockDef {
        name: "green_concrete",
        min_id: 17853,
        default_id: 17853,
        props: &[],
    },
    BlockDef {
        name: "green_concrete_powder",
        min_id: 19245,
        default_id: 19245,
        props: &[],
    },
    BlockDef {
        name: "green_concrete_slab",
        min_id: 19214,
        default_id: 19217,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_concrete_stairs",
        min_id: 18896,
        default_id: 18907,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_glazed_terracotta",
        min_id: 17828,
        default_id: 17828,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "green_shulker_box",
        min_id: 17758,
        default_id: 17762,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "green_stained_glass",
        min_id: 9194,
        default_id: 9194,
        props: &[],
    },
    BlockDef {
        name: "green_stained_glass_pane",
        min_id: 14056,
        default_id: 14087,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_terracotta",
        min_id: 13637,
        default_id: 13637,
        props: &[],
    },
    BlockDef {
        name: "green_wall_banner",
        min_id: 15907,
        default_id: 15907,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "green_wool",
        min_id: 2422,
        default_id: 2422,
        props: &[],
    },
    BlockDef {
        name: "green_wool_slab",
        min_id: 3783,
        default_id: 3786,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "green_wool_stairs",
        min_id: 3465,
        default_id: 3476,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "grindstone",
        min_id: 24958,
        default_id: 24962,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "hanging_roots",
        min_id: 35886,
        default_id: 35887,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "hay_block",
        min_id: 15153,
        default_id: 15154,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "heavy_core",
        min_id: 37668,
        default_id: 37669,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "heavy_weighted_pressure_plate",
        min_id: 13427,
        default_id: 13427,
        props: &[PropertyDef {
            name: "power",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "honey_block",
        min_id: 26002,
        default_id: 26002,
        props: &[],
    },
    BlockDef {
        name: "honeycomb_block",
        min_id: 26003,
        default_id: 26003,
        props: &[],
    },
    BlockDef {
        name: "hopper",
        min_id: 13493,
        default_id: 13493,
        props: &[
            PropertyDef {
                name: "enabled",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["down", "north", "south", "west", "east"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "horn_coral",
        min_id: 19351,
        default_id: 19351,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "horn_coral_block",
        min_id: 19332,
        default_id: 19332,
        props: &[],
    },
    BlockDef {
        name: "horn_coral_fan",
        min_id: 19371,
        default_id: 19371,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "horn_coral_wall_fan",
        min_id: 19445,
        default_id: 19445,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "ice",
        min_id: 8597,
        default_id: 8597,
        props: &[],
    },
    BlockDef {
        name: "ice_crystal",
        min_id: 27589,
        default_id: 27598,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "icicle",
        min_id: 35643,
        default_id: 35668,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "thickness",
                values: &["tip_merge", "tip", "frustum", "middle", "base"],
                default_index: 1,
            },
            PropertyDef {
                name: "vertical_direction",
                values: &["up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "infested_chiseled_stone_bricks",
        min_id: 9912,
        default_id: 9912,
        props: &[],
    },
    BlockDef {
        name: "infested_cobblestone",
        min_id: 9908,
        default_id: 9908,
        props: &[],
    },
    BlockDef {
        name: "infested_cracked_stone_bricks",
        min_id: 9911,
        default_id: 9911,
        props: &[],
    },
    BlockDef {
        name: "infested_deepslate",
        min_id: 37540,
        default_id: 37541,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "infested_mossy_stone_bricks",
        min_id: 9910,
        default_id: 9910,
        props: &[],
    },
    BlockDef {
        name: "infested_stone",
        min_id: 9907,
        default_id: 9907,
        props: &[],
    },
    BlockDef {
        name: "infested_stone_bricks",
        min_id: 9909,
        default_id: 9909,
        props: &[],
    },
    BlockDef {
        name: "iron_bars",
        min_id: 10105,
        default_id: 10136,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "iron_block",
        min_id: 3831,
        default_id: 3831,
        props: &[],
    },
    BlockDef {
        name: "iron_chain",
        min_id: 10393,
        default_id: 10396,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "iron_door",
        min_id: 8465,
        default_id: 8476,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "iron_ore",
        min_id: 134,
        default_id: 134,
        props: &[],
    },
    BlockDef {
        name: "iron_trapdoor",
        min_id: 14827,
        default_id: 14842,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jack_o_lantern",
        min_id: 9106,
        default_id: 9106,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "jigsaw",
        min_id: 25912,
        default_id: 25922,
        props: &[PropertyDef {
            name: "orientation",
            values: &[
                "down_east",
                "down_north",
                "down_south",
                "down_west",
                "up_east",
                "up_north",
                "up_south",
                "up_west",
                "west_up",
                "east_up",
                "north_up",
                "south_up",
            ],
            default_index: 10,
        }],
    },
    BlockDef {
        name: "jukebox",
        min_id: 9044,
        default_id: 9047,
        props: &[
            PropertyDef {
                name: "has_record",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "playlist_mode",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_button",
        min_id: 12903,
        default_id: 12912,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_door",
        min_id: 16924,
        default_id: 16935,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_fence",
        min_id: 16540,
        default_id: 16571,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_fence_gate",
        min_id: 16220,
        default_id: 16227,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_hanging_sign",
        min_id: 7823,
        default_id: 7872,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_leaves",
        min_id: 351,
        default_id: 378,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_log",
        min_id: 148,
        default_id: 149,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "jungle_planks",
        min_id: 18,
        default_id: 18,
        props: &[],
    },
    BlockDef {
        name: "jungle_pressure_plate",
        min_id: 8535,
        default_id: 8536,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "jungle_sapling",
        min_id: 36,
        default_id: 36,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "jungle_shelf",
        min_id: 4476,
        default_id: 4485,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_sign",
        min_id: 7051,
        default_id: 7068,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_slab",
        min_id: 16020,
        default_id: 16023,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_stairs",
        min_id: 12043,
        default_id: 12054,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_trapdoor",
        min_id: 9389,
        default_id: 9404,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_wall_hanging_sign",
        min_id: 8375,
        default_id: 8376,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_wall_sign",
        min_id: 7455,
        default_id: 7456,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "jungle_wood",
        min_id: 219,
        default_id: 220,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "kelp",
        min_id: 19248,
        default_id: 19248,
        props: &[PropertyDef {
            name: "age",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "kelp_plant",
        min_id: 19274,
        default_id: 19274,
        props: &[],
    },
    BlockDef {
        name: "ladder",
        min_id: 7307,
        default_id: 7308,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lantern",
        min_id: 25023,
        default_id: 25026,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lapis_block",
        min_id: 664,
        default_id: 664,
        props: &[],
    },
    BlockDef {
        name: "lapis_ore",
        min_id: 662,
        default_id: 662,
        props: &[],
    },
    BlockDef {
        name: "large_amethyst_bud",
        min_id: 27614,
        default_id: 27623,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "large_fern",
        min_id: 15597,
        default_id: 15598,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "lava",
        min_id: 105,
        default_id: 105,
        props: &[PropertyDef {
            name: "level",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "lava_cauldron",
        min_id: 11611,
        default_id: 11611,
        props: &[],
    },
    BlockDef {
        name: "leaf_litter",
        min_id: 35813,
        default_id: 35813,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "segment_amount",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "lectern",
        min_id: 24970,
        default_id: 24973,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "has_book",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lever",
        min_id: 8439,
        default_id: 8448,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light",
        min_id: 14795,
        default_id: 14826,
        props: &[
            PropertyDef {
                name: "level",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 15,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_banner",
        min_id: 15647,
        default_id: 15655,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "light_blue_bed",
        min_id: 2078,
        default_id: 2081,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_candle",
        min_id: 27346,
        default_id: 27349,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_candle_cake",
        min_id: 27562,
        default_id: 27563,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "light_blue_carpet",
        min_id: 15159,
        default_id: 15159,
        props: &[],
    },
    BlockDef {
        name: "light_blue_concrete",
        min_id: 17843,
        default_id: 17843,
        props: &[],
    },
    BlockDef {
        name: "light_blue_concrete_powder",
        min_id: 19235,
        default_id: 19235,
        props: &[],
    },
    BlockDef {
        name: "light_blue_concrete_slab",
        min_id: 19154,
        default_id: 19157,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_concrete_stairs",
        min_id: 18096,
        default_id: 18107,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_glazed_terracotta",
        min_id: 17788,
        default_id: 17788,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "light_blue_shulker_box",
        min_id: 17698,
        default_id: 17702,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "light_blue_stained_glass",
        min_id: 9184,
        default_id: 9184,
        props: &[],
    },
    BlockDef {
        name: "light_blue_stained_glass_pane",
        min_id: 13736,
        default_id: 13767,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_terracotta",
        min_id: 13627,
        default_id: 13627,
        props: &[],
    },
    BlockDef {
        name: "light_blue_wall_banner",
        min_id: 15867,
        default_id: 15867,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "light_blue_wool",
        min_id: 2412,
        default_id: 2412,
        props: &[],
    },
    BlockDef {
        name: "light_blue_wool_slab",
        min_id: 3723,
        default_id: 3726,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_blue_wool_stairs",
        min_id: 2665,
        default_id: 2676,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_banner",
        min_id: 15727,
        default_id: 15735,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "light_gray_bed",
        min_id: 2158,
        default_id: 2161,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_candle",
        min_id: 27426,
        default_id: 27429,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_candle_cake",
        min_id: 27572,
        default_id: 27573,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "light_gray_carpet",
        min_id: 15164,
        default_id: 15164,
        props: &[],
    },
    BlockDef {
        name: "light_gray_concrete",
        min_id: 17848,
        default_id: 17848,
        props: &[],
    },
    BlockDef {
        name: "light_gray_concrete_powder",
        min_id: 19240,
        default_id: 19240,
        props: &[],
    },
    BlockDef {
        name: "light_gray_concrete_slab",
        min_id: 19184,
        default_id: 19187,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_concrete_stairs",
        min_id: 18496,
        default_id: 18507,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_glazed_terracotta",
        min_id: 17808,
        default_id: 17808,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "light_gray_shulker_box",
        min_id: 17728,
        default_id: 17732,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "light_gray_stained_glass",
        min_id: 9189,
        default_id: 9189,
        props: &[],
    },
    BlockDef {
        name: "light_gray_stained_glass_pane",
        min_id: 13896,
        default_id: 13927,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_terracotta",
        min_id: 13632,
        default_id: 13632,
        props: &[],
    },
    BlockDef {
        name: "light_gray_wall_banner",
        min_id: 15887,
        default_id: 15887,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "light_gray_wool",
        min_id: 2417,
        default_id: 2417,
        props: &[],
    },
    BlockDef {
        name: "light_gray_wool_slab",
        min_id: 3753,
        default_id: 3756,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_gray_wool_stairs",
        min_id: 3065,
        default_id: 3076,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "light_weighted_pressure_plate",
        min_id: 13411,
        default_id: 13411,
        props: &[PropertyDef {
            name: "power",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "lightning_rod",
        min_id: 35450,
        default_id: 35469,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lilac",
        min_id: 15589,
        default_id: 15590,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "lily_of_the_valley",
        min_id: 3827,
        default_id: 3827,
        props: &[],
    },
    BlockDef {
        name: "lily_pad",
        min_id: 11067,
        default_id: 11067,
        props: &[],
    },
    BlockDef {
        name: "lime_banner",
        min_id: 15679,
        default_id: 15687,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "lime_bed",
        min_id: 2110,
        default_id: 2113,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lime_candle",
        min_id: 27378,
        default_id: 27381,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lime_candle_cake",
        min_id: 27566,
        default_id: 27567,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "lime_carpet",
        min_id: 15161,
        default_id: 15161,
        props: &[],
    },
    BlockDef {
        name: "lime_concrete",
        min_id: 17845,
        default_id: 17845,
        props: &[],
    },
    BlockDef {
        name: "lime_concrete_powder",
        min_id: 19237,
        default_id: 19237,
        props: &[],
    },
    BlockDef {
        name: "lime_concrete_slab",
        min_id: 19166,
        default_id: 19169,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lime_concrete_stairs",
        min_id: 18256,
        default_id: 18267,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lime_glazed_terracotta",
        min_id: 17796,
        default_id: 17796,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "lime_shulker_box",
        min_id: 17710,
        default_id: 17714,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "lime_stained_glass",
        min_id: 9186,
        default_id: 9186,
        props: &[],
    },
    BlockDef {
        name: "lime_stained_glass_pane",
        min_id: 13800,
        default_id: 13831,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lime_terracotta",
        min_id: 13629,
        default_id: 13629,
        props: &[],
    },
    BlockDef {
        name: "lime_wall_banner",
        min_id: 15875,
        default_id: 15875,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "lime_wool",
        min_id: 2414,
        default_id: 2414,
        props: &[],
    },
    BlockDef {
        name: "lime_wool_slab",
        min_id: 3735,
        default_id: 3738,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lime_wool_stairs",
        min_id: 2825,
        default_id: 2836,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "lodestone",
        min_id: 26016,
        default_id: 26016,
        props: &[],
    },
    BlockDef {
        name: "loom",
        min_id: 24924,
        default_id: 24924,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "magenta_banner",
        min_id: 15631,
        default_id: 15639,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "magenta_bed",
        min_id: 2062,
        default_id: 2065,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magenta_candle",
        min_id: 27330,
        default_id: 27333,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magenta_candle_cake",
        min_id: 27560,
        default_id: 27561,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "magenta_carpet",
        min_id: 15158,
        default_id: 15158,
        props: &[],
    },
    BlockDef {
        name: "magenta_concrete",
        min_id: 17842,
        default_id: 17842,
        props: &[],
    },
    BlockDef {
        name: "magenta_concrete_powder",
        min_id: 19234,
        default_id: 19234,
        props: &[],
    },
    BlockDef {
        name: "magenta_concrete_slab",
        min_id: 19148,
        default_id: 19151,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magenta_concrete_stairs",
        min_id: 18016,
        default_id: 18027,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magenta_glazed_terracotta",
        min_id: 17784,
        default_id: 17784,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "magenta_shulker_box",
        min_id: 17692,
        default_id: 17696,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "magenta_stained_glass",
        min_id: 9183,
        default_id: 9183,
        props: &[],
    },
    BlockDef {
        name: "magenta_stained_glass_pane",
        min_id: 13704,
        default_id: 13735,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magenta_terracotta",
        min_id: 13626,
        default_id: 13626,
        props: &[],
    },
    BlockDef {
        name: "magenta_wall_banner",
        min_id: 15863,
        default_id: 15863,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "magenta_wool",
        min_id: 2411,
        default_id: 2411,
        props: &[],
    },
    BlockDef {
        name: "magenta_wool_slab",
        min_id: 3717,
        default_id: 3720,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magenta_wool_stairs",
        min_id: 2585,
        default_id: 2596,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "magma_block",
        min_id: 17655,
        default_id: 17655,
        props: &[],
    },
    BlockDef {
        name: "mangrove_button",
        min_id: 13023,
        default_id: 13032,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_door",
        min_id: 17244,
        default_id: 17255,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_fence",
        min_id: 16700,
        default_id: 16731,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_fence_gate",
        min_id: 16380,
        default_id: 16387,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_hanging_sign",
        min_id: 8143,
        default_id: 8192,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_leaves",
        min_id: 491,
        default_id: 518,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_log",
        min_id: 163,
        default_id: 164,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "mangrove_planks",
        min_id: 26,
        default_id: 26,
        props: &[],
    },
    BlockDef {
        name: "mangrove_pressure_plate",
        min_id: 8545,
        default_id: 8546,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "mangrove_propagule",
        min_id: 46,
        default_id: 51,
        props: &[
            PropertyDef {
                name: "age",
                values: &["0", "1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "stage",
                values: &["0", "1"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_roots",
        min_id: 169,
        default_id: 170,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "mangrove_shelf",
        min_id: 4540,
        default_id: 4549,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_sign",
        min_id: 7147,
        default_id: 7164,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_slab",
        min_id: 16050,
        default_id: 16053,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_stairs",
        min_id: 14472,
        default_id: 14483,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_trapdoor",
        min_id: 9709,
        default_id: 9724,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_wall_hanging_sign",
        min_id: 8399,
        default_id: 8400,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_wall_sign",
        min_id: 7479,
        default_id: 7480,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mangrove_wood",
        min_id: 231,
        default_id: 232,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "medium_amethyst_bud",
        min_id: 27626,
        default_id: 27635,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "melon",
        min_id: 10480,
        default_id: 10480,
        props: &[],
    },
    BlockDef {
        name: "melon_stem",
        min_id: 10497,
        default_id: 10497,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3", "4", "5", "6", "7"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "moss_block",
        min_id: 35829,
        default_id: 35829,
        props: &[],
    },
    BlockDef {
        name: "moss_carpet",
        min_id: 35780,
        default_id: 35780,
        props: &[],
    },
    BlockDef {
        name: "mossy_cobblestone",
        min_id: 4924,
        default_id: 4924,
        props: &[],
    },
    BlockDef {
        name: "mossy_cobblestone_slab",
        min_id: 20626,
        default_id: 20629,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mossy_cobblestone_stairs",
        min_id: 19802,
        default_id: 19813,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mossy_cobblestone_wall",
        min_id: 12460,
        default_id: 12463,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "mossy_stone_brick_slab",
        min_id: 20614,
        default_id: 20617,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mossy_stone_brick_stairs",
        min_id: 19642,
        default_id: 19653,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mossy_stone_brick_wall",
        min_id: 21652,
        default_id: 21655,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "mossy_stone_bricks",
        min_id: 9902,
        default_id: 9902,
        props: &[],
    },
    BlockDef {
        name: "moving_piston",
        min_id: 3801,
        default_id: 3801,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["normal", "sticky"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "mud",
        min_id: 35889,
        default_id: 35889,
        props: &[],
    },
    BlockDef {
        name: "mud_brick_slab",
        min_id: 16116,
        default_id: 16119,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mud_brick_stairs",
        min_id: 10985,
        default_id: 10996,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "mud_brick_wall",
        min_id: 22624,
        default_id: 22627,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "mud_bricks",
        min_id: 9906,
        default_id: 9906,
        props: &[],
    },
    BlockDef {
        name: "muddy_mangrove_roots",
        min_id: 171,
        default_id: 172,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "mushroom_stem",
        min_id: 10041,
        default_id: 10041,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "mycelium",
        min_id: 11065,
        default_id: 11066,
        props: &[PropertyDef {
            name: "snowy",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "nether_brick_fence",
        min_id: 11482,
        default_id: 11513,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "nether_brick_slab",
        min_id: 16122,
        default_id: 16125,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "nether_brick_stairs",
        min_id: 11514,
        default_id: 11525,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "nether_brick_wall",
        min_id: 22948,
        default_id: 22951,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "nether_bricks",
        min_id: 11481,
        default_id: 11481,
        props: &[],
    },
    BlockDef {
        name: "nether_gold_ore",
        min_id: 138,
        default_id: 138,
        props: &[],
    },
    BlockDef {
        name: "nether_portal",
        min_id: 9100,
        default_id: 9100,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "z"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "nether_quartz_ore",
        min_id: 13492,
        default_id: 13492,
        props: &[],
    },
    BlockDef {
        name: "nether_sprouts",
        min_id: 25147,
        default_id: 25147,
        props: &[],
    },
    BlockDef {
        name: "nether_wart",
        min_id: 11594,
        default_id: 11594,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "nether_wart_block",
        min_id: 17656,
        default_id: 17656,
        props: &[],
    },
    BlockDef {
        name: "netherite_block",
        min_id: 26004,
        default_id: 26004,
        props: &[],
    },
    BlockDef {
        name: "netherrack",
        min_id: 9080,
        default_id: 9080,
        props: &[],
    },
    BlockDef {
        name: "note_block",
        min_id: 680,
        default_id: 681,
        props: &[
            PropertyDef {
                name: "instrument",
                values: &[
                    "harp",
                    "basedrum",
                    "snare",
                    "hat",
                    "bass",
                    "flute",
                    "bell",
                    "guitar",
                    "chime",
                    "xylophone",
                    "iron_xylophone",
                    "cow_bell",
                    "didgeridoo",
                    "bit",
                    "banjo",
                    "pling",
                    "trumpet",
                    "trumpet_exposed",
                    "trumpet_oxidized",
                    "trumpet_weathered",
                    "zombie",
                    "skeleton",
                    "creeper",
                    "dragon",
                    "wither_skeleton",
                    "piglin",
                    "custom_head",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "note",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15", "16", "17", "18", "19", "20", "21", "22", "23", "24",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_button",
        min_id: 12831,
        default_id: 12840,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_door",
        min_id: 7243,
        default_id: 7254,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_fence",
        min_id: 9048,
        default_id: 9079,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_fence_gate",
        min_id: 10793,
        default_id: 10800,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_hanging_sign",
        min_id: 7503,
        default_id: 7552,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_leaves",
        min_id: 267,
        default_id: 294,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_log",
        min_id: 139,
        default_id: 140,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "oak_planks",
        min_id: 15,
        default_id: 15,
        props: &[],
    },
    BlockDef {
        name: "oak_pressure_plate",
        min_id: 8529,
        default_id: 8530,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "oak_sapling",
        min_id: 30,
        default_id: 30,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "oak_shelf",
        min_id: 4604,
        default_id: 4613,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_sign",
        min_id: 6891,
        default_id: 6908,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_slab",
        min_id: 16002,
        default_id: 16005,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_stairs",
        min_id: 5463,
        default_id: 5474,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_trapdoor",
        min_id: 9197,
        default_id: 9212,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_wall_hanging_sign",
        min_id: 8335,
        default_id: 8336,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_wall_sign",
        min_id: 7415,
        default_id: 7416,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oak_wood",
        min_id: 210,
        default_id: 211,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "observer",
        min_id: 17662,
        default_id: 17667,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 2,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "obsidian",
        min_id: 4925,
        default_id: 4925,
        props: &[],
    },
    BlockDef {
        name: "ochre_froglight",
        min_id: 37549,
        default_id: 37550,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "open_eyeblossom",
        min_id: 37835,
        default_id: 37835,
        props: &[],
    },
    BlockDef {
        name: "orange_banner",
        min_id: 15615,
        default_id: 15623,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "orange_bed",
        min_id: 2046,
        default_id: 2049,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_candle",
        min_id: 27314,
        default_id: 27317,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_candle_cake",
        min_id: 27558,
        default_id: 27559,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "orange_carpet",
        min_id: 15157,
        default_id: 15157,
        props: &[],
    },
    BlockDef {
        name: "orange_concrete",
        min_id: 17841,
        default_id: 17841,
        props: &[],
    },
    BlockDef {
        name: "orange_concrete_powder",
        min_id: 19233,
        default_id: 19233,
        props: &[],
    },
    BlockDef {
        name: "orange_concrete_slab",
        min_id: 19142,
        default_id: 19145,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_concrete_stairs",
        min_id: 17936,
        default_id: 17947,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_glazed_terracotta",
        min_id: 17780,
        default_id: 17780,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "orange_poplar_leaves",
        min_id: 547,
        default_id: 574,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_shulker_box",
        min_id: 17686,
        default_id: 17690,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "orange_stained_glass",
        min_id: 9182,
        default_id: 9182,
        props: &[],
    },
    BlockDef {
        name: "orange_stained_glass_pane",
        min_id: 13672,
        default_id: 13703,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_terracotta",
        min_id: 13625,
        default_id: 13625,
        props: &[],
    },
    BlockDef {
        name: "orange_tulip",
        min_id: 3821,
        default_id: 3821,
        props: &[],
    },
    BlockDef {
        name: "orange_wall_banner",
        min_id: 15859,
        default_id: 15859,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "orange_wool",
        min_id: 2410,
        default_id: 2410,
        props: &[],
    },
    BlockDef {
        name: "orange_wool_slab",
        min_id: 3711,
        default_id: 3714,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "orange_wool_stairs",
        min_id: 2505,
        default_id: 2516,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxeye_daisy",
        min_id: 3824,
        default_id: 3824,
        props: &[],
    },
    BlockDef {
        name: "oxidized_chiseled_copper",
        min_id: 33237,
        default_id: 33237,
        props: &[],
    },
    BlockDef {
        name: "oxidized_copper",
        min_id: 33219,
        default_id: 33219,
        props: &[],
    },
    BlockDef {
        name: "oxidized_copper_bars",
        min_id: 10233,
        default_id: 10264,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_bulb",
        min_id: 34982,
        default_id: 34985,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_chain",
        min_id: 10417,
        default_id: 10420,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_chest",
        min_id: 35074,
        default_id: 35075,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_door",
        min_id: 34122,
        default_id: 34133,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_golem_statue",
        min_id: 35290,
        default_id: 35291,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_grate",
        min_id: 34960,
        default_id: 34961,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "oxidized_copper_lantern",
        min_id: 25043,
        default_id: 25046,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_copper_trapdoor",
        min_id: 34634,
        default_id: 34649,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_cut_copper",
        min_id: 33229,
        default_id: 33229,
        props: &[],
    },
    BlockDef {
        name: "oxidized_cut_copper_slab",
        min_id: 33900,
        default_id: 33903,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_cut_copper_stairs",
        min_id: 33482,
        default_id: 33493,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "oxidized_lightning_rod",
        min_id: 35522,
        default_id: 35541,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "packed_ice",
        min_id: 15174,
        default_id: 15174,
        props: &[],
    },
    BlockDef {
        name: "packed_ice_brick_slab",
        min_id: 15176,
        default_id: 15179,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "packed_ice_brick_stairs",
        min_id: 15182,
        default_id: 15193,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "packed_ice_brick_wall",
        min_id: 15262,
        default_id: 15265,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "packed_ice_bricks",
        min_id: 15175,
        default_id: 15175,
        props: &[],
    },
    BlockDef {
        name: "packed_mud",
        min_id: 9905,
        default_id: 9905,
        props: &[],
    },
    BlockDef {
        name: "pale_hanging_moss",
        min_id: 37833,
        default_id: 37833,
        props: &[PropertyDef {
            name: "tip",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "pale_moss_block",
        min_id: 37670,
        default_id: 37670,
        props: &[],
    },
    BlockDef {
        name: "pale_moss_carpet",
        min_id: 37671,
        default_id: 37671,
        props: &[
            PropertyDef {
                name: "bottom",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_button",
        min_id: 12999,
        default_id: 13008,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_door",
        min_id: 17180,
        default_id: 17191,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_fence",
        min_id: 16668,
        default_id: 16699,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_fence_gate",
        min_id: 16348,
        default_id: 16355,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_hanging_sign",
        min_id: 7951,
        default_id: 8000,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_leaves",
        min_id: 463,
        default_id: 490,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_log",
        min_id: 160,
        default_id: 161,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "pale_oak_planks",
        min_id: 25,
        default_id: 25,
        props: &[],
    },
    BlockDef {
        name: "pale_oak_pressure_plate",
        min_id: 8543,
        default_id: 8544,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "pale_oak_sapling",
        min_id: 44,
        default_id: 44,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "pale_oak_shelf",
        min_id: 4668,
        default_id: 4677,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_sign",
        min_id: 7115,
        default_id: 7132,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_slab",
        min_id: 16044,
        default_id: 16047,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_stairs",
        min_id: 14392,
        default_id: 14403,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_trapdoor",
        min_id: 9645,
        default_id: 9660,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_wall_hanging_sign",
        min_id: 8391,
        default_id: 8392,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_wall_sign",
        min_id: 7471,
        default_id: 7472,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pale_oak_wood",
        min_id: 22,
        default_id: 23,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "pearlescent_froglight",
        min_id: 37555,
        default_id: 37556,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "peony",
        min_id: 15593,
        default_id: 15594,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "petrified_oak_slab",
        min_id: 16092,
        default_id: 16095,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "piglin_head",
        min_id: 13335,
        default_id: 13351,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "piglin_wall_head",
        min_id: 13367,
        default_id: 13368,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_banner",
        min_id: 15695,
        default_id: 15703,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "pink_bed",
        min_id: 2126,
        default_id: 2129,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_candle",
        min_id: 27394,
        default_id: 27397,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_candle_cake",
        min_id: 27568,
        default_id: 27569,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "pink_carpet",
        min_id: 15162,
        default_id: 15162,
        props: &[],
    },
    BlockDef {
        name: "pink_concrete",
        min_id: 17846,
        default_id: 17846,
        props: &[],
    },
    BlockDef {
        name: "pink_concrete_powder",
        min_id: 19238,
        default_id: 19238,
        props: &[],
    },
    BlockDef {
        name: "pink_concrete_slab",
        min_id: 19172,
        default_id: 19175,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_concrete_stairs",
        min_id: 18336,
        default_id: 18347,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_glazed_terracotta",
        min_id: 17800,
        default_id: 17800,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "pink_petals",
        min_id: 35781,
        default_id: 35781,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "flower_amount",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "pink_shulker_box",
        min_id: 17716,
        default_id: 17720,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "pink_stained_glass",
        min_id: 9187,
        default_id: 9187,
        props: &[],
    },
    BlockDef {
        name: "pink_stained_glass_pane",
        min_id: 13832,
        default_id: 13863,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_terracotta",
        min_id: 13630,
        default_id: 13630,
        props: &[],
    },
    BlockDef {
        name: "pink_tulip",
        min_id: 3823,
        default_id: 3823,
        props: &[],
    },
    BlockDef {
        name: "pink_wall_banner",
        min_id: 15879,
        default_id: 15879,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "pink_wool",
        min_id: 2415,
        default_id: 2415,
        props: &[],
    },
    BlockDef {
        name: "pink_wool_slab",
        min_id: 3741,
        default_id: 3744,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pink_wool_stairs",
        min_id: 2905,
        default_id: 2916,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "piston",
        min_id: 2373,
        default_id: 2379,
        props: &[
            PropertyDef {
                name: "extended",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "piston_head",
        min_id: 2385,
        default_id: 2387,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "short",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "type",
                values: &["normal", "sticky"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "pitcher_crop",
        min_id: 17605,
        default_id: 17606,
        props: &[
            PropertyDef {
                name: "age",
                values: &["0", "1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "pitcher_plant",
        min_id: 17615,
        default_id: 17616,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "player_head",
        min_id: 13215,
        default_id: 13231,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "player_wall_head",
        min_id: 13247,
        default_id: 13248,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "podzol",
        min_id: 12,
        default_id: 13,
        props: &[PropertyDef {
            name: "snowy",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "pointed_dripstone",
        min_id: 35683,
        default_id: 35688,
        props: &[
            PropertyDef {
                name: "thickness",
                values: &["tip_merge", "tip", "frustum", "middle", "base"],
                default_index: 1,
            },
            PropertyDef {
                name: "vertical_direction",
                values: &["up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_andesite",
        min_id: 7,
        default_id: 7,
        props: &[],
    },
    BlockDef {
        name: "polished_andesite_slab",
        min_id: 20668,
        default_id: 20671,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_andesite_stairs",
        min_id: 20442,
        default_id: 20453,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_basalt",
        min_id: 9086,
        default_id: 9087,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "polished_blackstone",
        min_id: 26428,
        default_id: 26428,
        props: &[],
    },
    BlockDef {
        name: "polished_blackstone_brick_slab",
        min_id: 26432,
        default_id: 26435,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_blackstone_brick_stairs",
        min_id: 26438,
        default_id: 26449,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_blackstone_brick_wall",
        min_id: 26518,
        default_id: 26521,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_blackstone_bricks",
        min_id: 26429,
        default_id: 26429,
        props: &[],
    },
    BlockDef {
        name: "polished_blackstone_button",
        min_id: 26931,
        default_id: 26940,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_blackstone_pressure_plate",
        min_id: 26929,
        default_id: 26930,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "polished_blackstone_slab",
        min_id: 26923,
        default_id: 26926,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_blackstone_stairs",
        min_id: 26843,
        default_id: 26854,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_blackstone_wall",
        min_id: 26955,
        default_id: 26958,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_calcite",
        min_id: 31772,
        default_id: 31772,
        props: &[],
    },
    BlockDef {
        name: "polished_calcite_brick_slab",
        min_id: 32184,
        default_id: 32187,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_calcite_brick_stairs",
        min_id: 32190,
        default_id: 32201,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_calcite_brick_wall",
        min_id: 32270,
        default_id: 32273,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_calcite_bricks",
        min_id: 32183,
        default_id: 32183,
        props: &[],
    },
    BlockDef {
        name: "polished_calcite_slab",
        min_id: 31773,
        default_id: 31776,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_calcite_stairs",
        min_id: 31779,
        default_id: 31790,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_calcite_wall",
        min_id: 31859,
        default_id: 31862,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_cinnabar",
        min_id: 30535,
        default_id: 30535,
        props: &[],
    },
    BlockDef {
        name: "polished_cinnabar_slab",
        min_id: 30536,
        default_id: 30539,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_cinnabar_stairs",
        min_id: 30542,
        default_id: 30553,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_cinnabar_wall",
        min_id: 30622,
        default_id: 30625,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_deepslate",
        min_id: 36304,
        default_id: 36304,
        props: &[],
    },
    BlockDef {
        name: "polished_deepslate_slab",
        min_id: 36385,
        default_id: 36388,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_deepslate_stairs",
        min_id: 36305,
        default_id: 36316,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_deepslate_wall",
        min_id: 36391,
        default_id: 36394,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_diorite",
        min_id: 5,
        default_id: 5,
        props: &[],
    },
    BlockDef {
        name: "polished_diorite_slab",
        min_id: 20620,
        default_id: 20623,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_diorite_stairs",
        min_id: 19722,
        default_id: 19733,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_granite",
        min_id: 3,
        default_id: 3,
        props: &[],
    },
    BlockDef {
        name: "polished_granite_slab",
        min_id: 20602,
        default_id: 20605,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_granite_stairs",
        min_id: 19482,
        default_id: 19493,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_sulfur",
        min_id: 29301,
        default_id: 29301,
        props: &[],
    },
    BlockDef {
        name: "polished_sulfur_slab",
        min_id: 29302,
        default_id: 29305,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_sulfur_stairs",
        min_id: 29308,
        default_id: 29319,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_sulfur_wall",
        min_id: 29388,
        default_id: 29391,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "polished_tuff",
        min_id: 28061,
        default_id: 28061,
        props: &[],
    },
    BlockDef {
        name: "polished_tuff_slab",
        min_id: 28062,
        default_id: 28065,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_tuff_stairs",
        min_id: 28068,
        default_id: 28079,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "polished_tuff_wall",
        min_id: 28148,
        default_id: 28151,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "poplar_button",
        min_id: 13047,
        default_id: 13056,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_door",
        min_id: 17308,
        default_id: 17319,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_fence",
        min_id: 16732,
        default_id: 16763,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_fence_gate",
        min_id: 16412,
        default_id: 16419,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_hanging_sign",
        min_id: 8207,
        default_id: 8256,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_log",
        min_id: 166,
        default_id: 167,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "poplar_planks",
        min_id: 27,
        default_id: 27,
        props: &[],
    },
    BlockDef {
        name: "poplar_pressure_plate",
        min_id: 8547,
        default_id: 8548,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "poplar_sapling",
        min_id: 86,
        default_id: 86,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "poplar_shelf",
        min_id: 4732,
        default_id: 4741,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_sign",
        min_id: 7179,
        default_id: 7196,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_slab",
        min_id: 16056,
        default_id: 16059,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_stairs",
        min_id: 14552,
        default_id: 14563,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_trapdoor",
        min_id: 9773,
        default_id: 9788,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_wall_hanging_sign",
        min_id: 8407,
        default_id: 8408,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_wall_sign",
        min_id: 7487,
        default_id: 7488,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "poplar_wood",
        min_id: 234,
        default_id: 235,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "poppy",
        min_id: 3816,
        default_id: 3816,
        props: &[],
    },
    BlockDef {
        name: "potatoes",
        min_id: 12823,
        default_id: 12823,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3", "4", "5", "6", "7"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "potent_sulfur",
        min_id: 28886,
        default_id: 28886,
        props: &[PropertyDef {
            name: "potent_sulfur_state",
            values: &["dry", "wet", "dormant", "erupting", "continuous"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "potted_acacia_sapling",
        min_id: 12790,
        default_id: 12790,
        props: &[],
    },
    BlockDef {
        name: "potted_allium",
        min_id: 12801,
        default_id: 12801,
        props: &[],
    },
    BlockDef {
        name: "potted_azalea_bush",
        min_id: 37547,
        default_id: 37547,
        props: &[],
    },
    BlockDef {
        name: "potted_azure_bluet",
        min_id: 12802,
        default_id: 12802,
        props: &[],
    },
    BlockDef {
        name: "potted_bamboo",
        min_id: 19477,
        default_id: 19477,
        props: &[],
    },
    BlockDef {
        name: "potted_birch_sapling",
        min_id: 12788,
        default_id: 12788,
        props: &[],
    },
    BlockDef {
        name: "potted_blue_orchid",
        min_id: 12800,
        default_id: 12800,
        props: &[],
    },
    BlockDef {
        name: "potted_brown_mushroom",
        min_id: 12812,
        default_id: 12812,
        props: &[],
    },
    BlockDef {
        name: "potted_cactus",
        min_id: 12814,
        default_id: 12814,
        props: &[],
    },
    BlockDef {
        name: "potted_cherry_sapling",
        min_id: 12791,
        default_id: 12791,
        props: &[],
    },
    BlockDef {
        name: "potted_closed_eyeblossom",
        min_id: 37838,
        default_id: 37838,
        props: &[],
    },
    BlockDef {
        name: "potted_cornflower",
        min_id: 12808,
        default_id: 12808,
        props: &[],
    },
    BlockDef {
        name: "potted_crimson_fungus",
        min_id: 26012,
        default_id: 26012,
        props: &[],
    },
    BlockDef {
        name: "potted_crimson_roots",
        min_id: 26014,
        default_id: 26014,
        props: &[],
    },
    BlockDef {
        name: "potted_dandelion",
        min_id: 12797,
        default_id: 12797,
        props: &[],
    },
    BlockDef {
        name: "potted_dark_oak_sapling",
        min_id: 12792,
        default_id: 12792,
        props: &[],
    },
    BlockDef {
        name: "potted_dead_bush",
        min_id: 12813,
        default_id: 12813,
        props: &[],
    },
    BlockDef {
        name: "potted_fern",
        min_id: 12796,
        default_id: 12796,
        props: &[],
    },
    BlockDef {
        name: "potted_flowering_azalea_bush",
        min_id: 37548,
        default_id: 37548,
        props: &[],
    },
    BlockDef {
        name: "potted_golden_dandelion",
        min_id: 12798,
        default_id: 12798,
        props: &[],
    },
    BlockDef {
        name: "potted_jungle_sapling",
        min_id: 12789,
        default_id: 12789,
        props: &[],
    },
    BlockDef {
        name: "potted_lily_of_the_valley",
        min_id: 12809,
        default_id: 12809,
        props: &[],
    },
    BlockDef {
        name: "potted_mangrove_propagule",
        min_id: 12795,
        default_id: 12795,
        props: &[],
    },
    BlockDef {
        name: "potted_oak_sapling",
        min_id: 12786,
        default_id: 12786,
        props: &[],
    },
    BlockDef {
        name: "potted_open_eyeblossom",
        min_id: 37837,
        default_id: 37837,
        props: &[],
    },
    BlockDef {
        name: "potted_orange_tulip",
        min_id: 12804,
        default_id: 12804,
        props: &[],
    },
    BlockDef {
        name: "potted_oxeye_daisy",
        min_id: 12807,
        default_id: 12807,
        props: &[],
    },
    BlockDef {
        name: "potted_pale_oak_sapling",
        min_id: 12793,
        default_id: 12793,
        props: &[],
    },
    BlockDef {
        name: "potted_pink_tulip",
        min_id: 12806,
        default_id: 12806,
        props: &[],
    },
    BlockDef {
        name: "potted_poplar_sapling",
        min_id: 12794,
        default_id: 12794,
        props: &[],
    },
    BlockDef {
        name: "potted_poppy",
        min_id: 12799,
        default_id: 12799,
        props: &[],
    },
    BlockDef {
        name: "potted_red_mushroom",
        min_id: 12811,
        default_id: 12811,
        props: &[],
    },
    BlockDef {
        name: "potted_red_tulip",
        min_id: 12803,
        default_id: 12803,
        props: &[],
    },
    BlockDef {
        name: "potted_spruce_sapling",
        min_id: 12787,
        default_id: 12787,
        props: &[],
    },
    BlockDef {
        name: "potted_torchflower",
        min_id: 12785,
        default_id: 12785,
        props: &[],
    },
    BlockDef {
        name: "potted_warped_fungus",
        min_id: 26013,
        default_id: 26013,
        props: &[],
    },
    BlockDef {
        name: "potted_warped_roots",
        min_id: 26015,
        default_id: 26015,
        props: &[],
    },
    BlockDef {
        name: "potted_white_tulip",
        min_id: 12805,
        default_id: 12805,
        props: &[],
    },
    BlockDef {
        name: "potted_wither_rose",
        min_id: 12810,
        default_id: 12810,
        props: &[],
    },
    BlockDef {
        name: "powder_snow",
        min_id: 32595,
        default_id: 32595,
        props: &[],
    },
    BlockDef {
        name: "powder_snow_cauldron",
        min_id: 11612,
        default_id: 11612,
        props: &[PropertyDef {
            name: "level",
            values: &["1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "powered_rail",
        min_id: 2302,
        default_id: 2315,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "north_south",
                    "east_west",
                    "ascending_east",
                    "ascending_west",
                    "ascending_north",
                    "ascending_south",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "prismarine",
        min_id: 14891,
        default_id: 14891,
        props: &[],
    },
    BlockDef {
        name: "prismarine_brick_slab",
        min_id: 15140,
        default_id: 15143,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "prismarine_brick_stairs",
        min_id: 14974,
        default_id: 14985,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "prismarine_bricks",
        min_id: 14892,
        default_id: 14892,
        props: &[],
    },
    BlockDef {
        name: "prismarine_slab",
        min_id: 15134,
        default_id: 15137,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "prismarine_stairs",
        min_id: 14894,
        default_id: 14905,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "prismarine_wall",
        min_id: 21004,
        default_id: 21007,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "pumpkin",
        min_id: 10479,
        default_id: 10479,
        props: &[],
    },
    BlockDef {
        name: "pumpkin_stem",
        min_id: 10489,
        default_id: 10489,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3", "4", "5", "6", "7"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "purple_banner",
        min_id: 15759,
        default_id: 15767,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "purple_bed",
        min_id: 2190,
        default_id: 2193,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purple_candle",
        min_id: 27458,
        default_id: 27461,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purple_candle_cake",
        min_id: 27576,
        default_id: 27577,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "purple_carpet",
        min_id: 15166,
        default_id: 15166,
        props: &[],
    },
    BlockDef {
        name: "purple_concrete",
        min_id: 17850,
        default_id: 17850,
        props: &[],
    },
    BlockDef {
        name: "purple_concrete_powder",
        min_id: 19242,
        default_id: 19242,
        props: &[],
    },
    BlockDef {
        name: "purple_concrete_slab",
        min_id: 19196,
        default_id: 19199,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purple_concrete_stairs",
        min_id: 18656,
        default_id: 18667,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purple_glazed_terracotta",
        min_id: 17816,
        default_id: 17816,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "purple_shulker_box",
        min_id: 17740,
        default_id: 17744,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "purple_stained_glass",
        min_id: 9191,
        default_id: 9191,
        props: &[],
    },
    BlockDef {
        name: "purple_stained_glass_pane",
        min_id: 13960,
        default_id: 13991,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purple_terracotta",
        min_id: 13634,
        default_id: 13634,
        props: &[],
    },
    BlockDef {
        name: "purple_wall_banner",
        min_id: 15895,
        default_id: 15895,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "purple_wool",
        min_id: 2419,
        default_id: 2419,
        props: &[],
    },
    BlockDef {
        name: "purple_wool_slab",
        min_id: 3765,
        default_id: 3768,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purple_wool_stairs",
        min_id: 3225,
        default_id: 3236,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purpur_block",
        min_id: 17512,
        default_id: 17512,
        props: &[],
    },
    BlockDef {
        name: "purpur_pillar",
        min_id: 17519,
        default_id: 17520,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "purpur_slab",
        min_id: 17513,
        default_id: 17516,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "purpur_stairs",
        min_id: 17522,
        default_id: 17533,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "quartz_block",
        min_id: 13503,
        default_id: 13503,
        props: &[],
    },
    BlockDef {
        name: "quartz_bricks",
        min_id: 27281,
        default_id: 27281,
        props: &[],
    },
    BlockDef {
        name: "quartz_pillar",
        min_id: 13505,
        default_id: 13506,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "quartz_slab",
        min_id: 16128,
        default_id: 16131,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "quartz_stairs",
        min_id: 13508,
        default_id: 13519,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "rail",
        min_id: 7315,
        default_id: 7316,
        props: &[
            PropertyDef {
                name: "shape",
                values: &[
                    "north_south",
                    "east_west",
                    "ascending_east",
                    "ascending_west",
                    "ascending_north",
                    "ascending_south",
                    "south_east",
                    "south_west",
                    "north_west",
                    "north_east",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "raw_copper_block",
        min_id: 37545,
        default_id: 37545,
        props: &[],
    },
    BlockDef {
        name: "raw_gold_block",
        min_id: 37546,
        default_id: 37546,
        props: &[],
    },
    BlockDef {
        name: "raw_iron_block",
        min_id: 37544,
        default_id: 37544,
        props: &[],
    },
    BlockDef {
        name: "red_banner",
        min_id: 15823,
        default_id: 15831,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "red_bed",
        min_id: 2254,
        default_id: 2257,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_candle",
        min_id: 27522,
        default_id: 27525,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_candle_cake",
        min_id: 27584,
        default_id: 27585,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "red_carpet",
        min_id: 15170,
        default_id: 15170,
        props: &[],
    },
    BlockDef {
        name: "red_concrete",
        min_id: 17854,
        default_id: 17854,
        props: &[],
    },
    BlockDef {
        name: "red_concrete_powder",
        min_id: 19246,
        default_id: 19246,
        props: &[],
    },
    BlockDef {
        name: "red_concrete_slab",
        min_id: 19220,
        default_id: 19223,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_concrete_stairs",
        min_id: 18976,
        default_id: 18987,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_glazed_terracotta",
        min_id: 17832,
        default_id: 17832,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "red_mushroom",
        min_id: 3829,
        default_id: 3829,
        props: &[],
    },
    BlockDef {
        name: "red_mushroom_block",
        min_id: 9977,
        default_id: 9977,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "red_nether_brick_slab",
        min_id: 20662,
        default_id: 20665,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_nether_brick_stairs",
        min_id: 20362,
        default_id: 20373,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_nether_brick_wall",
        min_id: 23596,
        default_id: 23599,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "red_nether_bricks",
        min_id: 17657,
        default_id: 17657,
        props: &[],
    },
    BlockDef {
        name: "red_poplar_leaves",
        min_id: 519,
        default_id: 546,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_sand",
        min_id: 126,
        default_id: 126,
        props: &[],
    },
    BlockDef {
        name: "red_sandstone",
        min_id: 15919,
        default_id: 15919,
        props: &[],
    },
    BlockDef {
        name: "red_sandstone_slab",
        min_id: 16134,
        default_id: 16137,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_sandstone_stairs",
        min_id: 15922,
        default_id: 15933,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_sandstone_wall",
        min_id: 21328,
        default_id: 21331,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "red_shrub",
        min_id: 2367,
        default_id: 2367,
        props: &[],
    },
    BlockDef {
        name: "red_shulker_box",
        min_id: 17764,
        default_id: 17768,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "red_stained_glass",
        min_id: 9195,
        default_id: 9195,
        props: &[],
    },
    BlockDef {
        name: "red_stained_glass_pane",
        min_id: 14088,
        default_id: 14119,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_terracotta",
        min_id: 13638,
        default_id: 13638,
        props: &[],
    },
    BlockDef {
        name: "red_tulip",
        min_id: 3820,
        default_id: 3820,
        props: &[],
    },
    BlockDef {
        name: "red_wall_banner",
        min_id: 15911,
        default_id: 15911,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "red_wool",
        min_id: 2423,
        default_id: 2423,
        props: &[],
    },
    BlockDef {
        name: "red_wool_slab",
        min_id: 3789,
        default_id: 3792,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "red_wool_stairs",
        min_id: 3545,
        default_id: 3556,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "redstone_block",
        min_id: 13491,
        default_id: 13491,
        props: &[],
    },
    BlockDef {
        name: "redstone_lamp",
        min_id: 11626,
        default_id: 11627,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "redstone_ore",
        min_id: 8551,
        default_id: 8552,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "redstone_torch",
        min_id: 8555,
        default_id: 8555,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "redstone_wall_torch",
        min_id: 8557,
        default_id: 8557,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "redstone_wire",
        min_id: 5567,
        default_id: 6727,
        props: &[
            PropertyDef {
                name: "east",
                values: &["up", "side", "none"],
                default_index: 2,
            },
            PropertyDef {
                name: "north",
                values: &["up", "side", "none"],
                default_index: 2,
            },
            PropertyDef {
                name: "power",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["up", "side", "none"],
                default_index: 2,
            },
            PropertyDef {
                name: "west",
                values: &["up", "side", "none"],
                default_index: 2,
            },
        ],
    },
    BlockDef {
        name: "reinforced_deepslate",
        min_id: 37559,
        default_id: 37559,
        props: &[],
    },
    BlockDef {
        name: "repeater",
        min_id: 9117,
        default_id: 9120,
        props: &[
            PropertyDef {
                name: "delay",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "locked",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "repeating_command_block",
        min_id: 17623,
        default_id: 17629,
        props: &[
            PropertyDef {
                name: "conditional",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "resin_block",
        min_id: 11068,
        default_id: 11068,
        props: &[],
    },
    BlockDef {
        name: "resin_brick_slab",
        min_id: 11150,
        default_id: 11153,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "resin_brick_stairs",
        min_id: 11070,
        default_id: 11081,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "resin_brick_wall",
        min_id: 11156,
        default_id: 11159,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "resin_bricks",
        min_id: 11069,
        default_id: 11069,
        props: &[],
    },
    BlockDef {
        name: "resin_clump",
        min_id: 10665,
        default_id: 10792,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "respawn_anchor",
        min_id: 26007,
        default_id: 26007,
        props: &[PropertyDef {
            name: "charges",
            values: &["0", "1", "2", "3", "4"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "rooted_dirt",
        min_id: 35888,
        default_id: 35888,
        props: &[],
    },
    BlockDef {
        name: "rose_bush",
        min_id: 15591,
        default_id: 15592,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "sand",
        min_id: 121,
        default_id: 121,
        props: &[],
    },
    BlockDef {
        name: "sandstone",
        min_id: 677,
        default_id: 677,
        props: &[],
    },
    BlockDef {
        name: "sandstone_slab",
        min_id: 16080,
        default_id: 16083,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sandstone_stairs",
        min_id: 11648,
        default_id: 11659,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sandstone_wall",
        min_id: 23920,
        default_id: 23923,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "scaffolding",
        min_id: 24892,
        default_id: 24923,
        props: &[
            PropertyDef {
                name: "bottom",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "distance",
                values: &["0", "1", "2", "3", "4", "5", "6", "7"],
                default_index: 7,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sculk",
        min_id: 33076,
        default_id: 33076,
        props: &[],
    },
    BlockDef {
        name: "sculk_catalyst",
        min_id: 33205,
        default_id: 33206,
        props: &[PropertyDef {
            name: "bloom",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "sculk_sensor",
        min_id: 32596,
        default_id: 32597,
        props: &[
            PropertyDef {
                name: "power",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "sculk_sensor_phase",
                values: &["inactive", "active", "cooldown"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sculk_shrieker",
        min_id: 33207,
        default_id: 33214,
        props: &[
            PropertyDef {
                name: "can_summon",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "shrieking",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sculk_vein",
        min_id: 33077,
        default_id: 33204,
        props: &[
            PropertyDef {
                name: "down",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sea_lantern",
        min_id: 15152,
        default_id: 15152,
        props: &[],
    },
    BlockDef {
        name: "sea_pickle",
        min_id: 19453,
        default_id: 19453,
        props: &[
            PropertyDef {
                name: "pickles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "seagrass",
        min_id: 2370,
        default_id: 2370,
        props: &[],
    },
    BlockDef {
        name: "shelf_mushroom",
        min_id: 11640,
        default_id: 11640,
        props: &[
            PropertyDef {
                name: "age",
                values: &["0", "1"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "short_dry_grass",
        min_id: 2368,
        default_id: 2368,
        props: &[],
    },
    BlockDef {
        name: "short_grass",
        min_id: 2363,
        default_id: 2363,
        props: &[],
    },
    BlockDef {
        name: "shroomlight",
        min_id: 25162,
        default_id: 25162,
        props: &[],
    },
    BlockDef {
        name: "shulker_box",
        min_id: 17674,
        default_id: 17678,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "skeleton_skull",
        min_id: 13095,
        default_id: 13111,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "skeleton_wall_skull",
        min_id: 13127,
        default_id: 13128,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "slime_block",
        min_id: 14792,
        default_id: 14792,
        props: &[],
    },
    BlockDef {
        name: "small_amethyst_bud",
        min_id: 27638,
        default_id: 27647,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "small_dripleaf",
        min_id: 35870,
        default_id: 35873,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smithing_table",
        min_id: 24986,
        default_id: 24986,
        props: &[],
    },
    BlockDef {
        name: "smoker",
        min_id: 24940,
        default_id: 24941,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_basalt",
        min_id: 37543,
        default_id: 37543,
        props: &[],
    },
    BlockDef {
        name: "smooth_quartz",
        min_id: 16154,
        default_id: 16154,
        props: &[],
    },
    BlockDef {
        name: "smooth_quartz_slab",
        min_id: 20644,
        default_id: 20647,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_quartz_stairs",
        min_id: 20122,
        default_id: 20133,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_red_sandstone",
        min_id: 16155,
        default_id: 16155,
        props: &[],
    },
    BlockDef {
        name: "smooth_red_sandstone_slab",
        min_id: 20608,
        default_id: 20611,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_red_sandstone_stairs",
        min_id: 19562,
        default_id: 19573,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_sandstone",
        min_id: 16153,
        default_id: 16153,
        props: &[],
    },
    BlockDef {
        name: "smooth_sandstone_slab",
        min_id: 20638,
        default_id: 20641,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_sandstone_stairs",
        min_id: 20042,
        default_id: 20053,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "smooth_stone",
        min_id: 16146,
        default_id: 16146,
        props: &[],
    },
    BlockDef {
        name: "smooth_stone_slab",
        min_id: 16147,
        default_id: 16150,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sniffer_egg",
        min_id: 19288,
        default_id: 19288,
        props: &[PropertyDef {
            name: "hatch",
            values: &["0", "1", "2"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "snow",
        min_id: 8589,
        default_id: 8589,
        props: &[PropertyDef {
            name: "layers",
            values: &["1", "2", "3", "4", "5", "6", "7", "8"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "snow_block",
        min_id: 8598,
        default_id: 8598,
        props: &[],
    },
    BlockDef {
        name: "snow_brick_slab",
        min_id: 8600,
        default_id: 8603,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "snow_brick_stairs",
        min_id: 8606,
        default_id: 8617,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "snow_brick_wall",
        min_id: 8686,
        default_id: 8689,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "snow_bricks",
        min_id: 8599,
        default_id: 8599,
        props: &[],
    },
    BlockDef {
        name: "soul_campfire",
        min_id: 25095,
        default_id: 25098,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "signal_fire",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "soul_fire",
        min_id: 5443,
        default_id: 5443,
        props: &[],
    },
    BlockDef {
        name: "soul_lantern",
        min_id: 25027,
        default_id: 25030,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "soul_sand",
        min_id: 9081,
        default_id: 9081,
        props: &[],
    },
    BlockDef {
        name: "soul_soil",
        min_id: 9082,
        default_id: 9082,
        props: &[],
    },
    BlockDef {
        name: "soul_torch",
        min_id: 9089,
        default_id: 9089,
        props: &[],
    },
    BlockDef {
        name: "soul_wall_torch",
        min_id: 9090,
        default_id: 9090,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "spawner",
        min_id: 5444,
        default_id: 5444,
        props: &[],
    },
    BlockDef {
        name: "sponge",
        min_id: 659,
        default_id: 659,
        props: &[],
    },
    BlockDef {
        name: "spore_blossom",
        min_id: 35777,
        default_id: 35777,
        props: &[],
    },
    BlockDef {
        name: "spruce_button",
        min_id: 12855,
        default_id: 12864,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_door",
        min_id: 16796,
        default_id: 16807,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_fence",
        min_id: 16476,
        default_id: 16507,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_fence_gate",
        min_id: 16156,
        default_id: 16163,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_hanging_sign",
        min_id: 7567,
        default_id: 7616,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_leaves",
        min_id: 295,
        default_id: 322,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_log",
        min_id: 142,
        default_id: 143,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "spruce_planks",
        min_id: 16,
        default_id: 16,
        props: &[],
    },
    BlockDef {
        name: "spruce_pressure_plate",
        min_id: 8531,
        default_id: 8532,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "spruce_sapling",
        min_id: 32,
        default_id: 32,
        props: &[PropertyDef {
            name: "stage",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "spruce_shelf",
        min_id: 4796,
        default_id: 4805,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_sign",
        min_id: 6923,
        default_id: 6940,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_slab",
        min_id: 16008,
        default_id: 16011,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_stairs",
        min_id: 11883,
        default_id: 11894,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_trapdoor",
        min_id: 9261,
        default_id: 9276,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_wall_hanging_sign",
        min_id: 8343,
        default_id: 8344,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_wall_sign",
        min_id: 7423,
        default_id: 7424,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "spruce_wood",
        min_id: 213,
        default_id: 214,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "sticky_piston",
        min_id: 2350,
        default_id: 2356,
        props: &[
            PropertyDef {
                name: "extended",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "stone",
        min_id: 1,
        default_id: 1,
        props: &[],
    },
    BlockDef {
        name: "stone_brick_slab",
        min_id: 16110,
        default_id: 16113,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "stone_brick_stairs",
        min_id: 10905,
        default_id: 10916,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "stone_brick_wall",
        min_id: 22300,
        default_id: 22303,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "stone_bricks",
        min_id: 9901,
        default_id: 9901,
        props: &[],
    },
    BlockDef {
        name: "stone_button",
        min_id: 8565,
        default_id: 8574,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "stone_pressure_plate",
        min_id: 8463,
        default_id: 8464,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stone_slab",
        min_id: 16074,
        default_id: 16077,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "stone_stairs",
        min_id: 19962,
        default_id: 19973,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "stonecutter",
        min_id: 24987,
        default_id: 24987,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "straw_bed",
        min_id: 2286,
        default_id: 2289,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "stripped_acacia_log",
        min_id: 186,
        default_id: 187,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_acacia_wood",
        min_id: 249,
        default_id: 250,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_bamboo_block",
        min_id: 207,
        default_id: 208,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_birch_log",
        min_id: 180,
        default_id: 181,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_birch_wood",
        min_id: 243,
        default_id: 244,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_cherry_log",
        min_id: 189,
        default_id: 190,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_cherry_wood",
        min_id: 252,
        default_id: 253,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_crimson_hyphae",
        min_id: 25157,
        default_id: 25158,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_crimson_stem",
        min_id: 25151,
        default_id: 25152,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_dark_oak_log",
        min_id: 192,
        default_id: 193,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_dark_oak_wood",
        min_id: 255,
        default_id: 256,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_jungle_log",
        min_id: 183,
        default_id: 184,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_jungle_wood",
        min_id: 246,
        default_id: 247,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_mangrove_log",
        min_id: 201,
        default_id: 202,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_mangrove_wood",
        min_id: 261,
        default_id: 262,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_oak_log",
        min_id: 198,
        default_id: 199,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_oak_wood",
        min_id: 237,
        default_id: 238,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_pale_oak_log",
        min_id: 195,
        default_id: 196,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_pale_oak_wood",
        min_id: 258,
        default_id: 259,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_poplar_log",
        min_id: 204,
        default_id: 205,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_poplar_wood",
        min_id: 264,
        default_id: 265,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_spruce_log",
        min_id: 177,
        default_id: 178,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_spruce_wood",
        min_id: 240,
        default_id: 241,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_warped_hyphae",
        min_id: 25140,
        default_id: 25141,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "stripped_warped_stem",
        min_id: 25134,
        default_id: 25135,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "structure_block",
        min_id: 25908,
        default_id: 25909,
        props: &[PropertyDef {
            name: "mode",
            values: &["save", "load", "corner", "data"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "structure_void",
        min_id: 17661,
        default_id: 17661,
        props: &[],
    },
    BlockDef {
        name: "sugar_cane",
        min_id: 9028,
        default_id: 9028,
        props: &[PropertyDef {
            name: "age",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "sulfur",
        min_id: 28885,
        default_id: 28885,
        props: &[],
    },
    BlockDef {
        name: "sulfur_brick_slab",
        min_id: 29713,
        default_id: 29716,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sulfur_brick_stairs",
        min_id: 29719,
        default_id: 29730,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sulfur_brick_wall",
        min_id: 29799,
        default_id: 29802,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "sulfur_bricks",
        min_id: 29712,
        default_id: 29712,
        props: &[],
    },
    BlockDef {
        name: "sulfur_slab",
        min_id: 28891,
        default_id: 28894,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sulfur_spike",
        min_id: 35703,
        default_id: 35708,
        props: &[
            PropertyDef {
                name: "thickness",
                values: &["tip_merge", "tip", "frustum", "middle", "base"],
                default_index: 1,
            },
            PropertyDef {
                name: "vertical_direction",
                values: &["up", "down"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sulfur_stairs",
        min_id: 28897,
        default_id: 28908,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "sulfur_wall",
        min_id: 28977,
        default_id: 28980,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "sunflower",
        min_id: 15587,
        default_id: 15588,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "suspicious_gravel",
        min_id: 128,
        default_id: 128,
        props: &[PropertyDef {
            name: "dusted",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "suspicious_sand",
        min_id: 122,
        default_id: 122,
        props: &[PropertyDef {
            name: "dusted",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "sweet_berry_bush",
        min_id: 25127,
        default_id: 25127,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "tall_dry_grass",
        min_id: 2369,
        default_id: 2369,
        props: &[],
    },
    BlockDef {
        name: "tall_grass",
        min_id: 15595,
        default_id: 15596,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "tall_seagrass",
        min_id: 2371,
        default_id: 2372,
        props: &[PropertyDef {
            name: "half",
            values: &["upper", "lower"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "target",
        min_id: 25938,
        default_id: 25938,
        props: &[PropertyDef {
            name: "power",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "terracotta",
        min_id: 15172,
        default_id: 15172,
        props: &[],
    },
    BlockDef {
        name: "test_block",
        min_id: 25924,
        default_id: 25924,
        props: &[PropertyDef {
            name: "mode",
            values: &["start", "log", "fail", "accept"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "test_instance_block",
        min_id: 25928,
        default_id: 25928,
        props: &[],
    },
    BlockDef {
        name: "tinted_glass",
        min_id: 32594,
        default_id: 32594,
        props: &[],
    },
    BlockDef {
        name: "tnt",
        min_id: 3833,
        default_id: 3834,
        props: &[PropertyDef {
            name: "unstable",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "torch",
        min_id: 4926,
        default_id: 4926,
        props: &[],
    },
    BlockDef {
        name: "torchflower",
        min_id: 3815,
        default_id: 3815,
        props: &[],
    },
    BlockDef {
        name: "torchflower_crop",
        min_id: 17603,
        default_id: 17603,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "trapped_chest",
        min_id: 13387,
        default_id: 13388,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "trial_spawner",
        min_id: 37624,
        default_id: 37630,
        props: &[
            PropertyDef {
                name: "ominous",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "trial_spawner_state",
                values: &[
                    "inactive",
                    "waiting_for_players",
                    "active",
                    "waiting_for_reward_ejection",
                    "ejecting_reward",
                    "cooldown",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "tripwire",
        min_id: 11754,
        default_id: 11881,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "disarmed",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "tripwire_hook",
        min_id: 11738,
        default_id: 11747,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "tube_coral",
        min_id: 19343,
        default_id: 19343,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "tube_coral_block",
        min_id: 19328,
        default_id: 19328,
        props: &[],
    },
    BlockDef {
        name: "tube_coral_fan",
        min_id: 19363,
        default_id: 19363,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "tube_coral_wall_fan",
        min_id: 19413,
        default_id: 19413,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "tuff",
        min_id: 27650,
        default_id: 27650,
        props: &[],
    },
    BlockDef {
        name: "tuff_brick_slab",
        min_id: 28474,
        default_id: 28477,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "tuff_brick_stairs",
        min_id: 28480,
        default_id: 28491,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "tuff_brick_wall",
        min_id: 28560,
        default_id: 28563,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "tuff_bricks",
        min_id: 28473,
        default_id: 28473,
        props: &[],
    },
    BlockDef {
        name: "tuff_slab",
        min_id: 27651,
        default_id: 27654,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "tuff_stairs",
        min_id: 27657,
        default_id: 27668,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "tuff_wall",
        min_id: 27737,
        default_id: 27740,
        props: &[
            PropertyDef {
                name: "east",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "north",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "south",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["none", "low", "tall"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "turtle_egg",
        min_id: 19276,
        default_id: 19276,
        props: &[
            PropertyDef {
                name: "eggs",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "hatch",
                values: &["0", "1", "2"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "twisting_vines",
        min_id: 25190,
        default_id: 25190,
        props: &[PropertyDef {
            name: "age",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "twisting_vines_plant",
        min_id: 25216,
        default_id: 25216,
        props: &[],
    },
    BlockDef {
        name: "vault",
        min_id: 37636,
        default_id: 37640,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "ominous",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "vault_state",
                values: &["inactive", "active", "unlocking", "ejecting"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "verdant_froglight",
        min_id: 37552,
        default_id: 37553,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "vine",
        min_id: 10505,
        default_id: 10536,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "up",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "void_air",
        min_id: 19478,
        default_id: 19478,
        props: &[],
    },
    BlockDef {
        name: "wall_torch",
        min_id: 4927,
        default_id: 4927,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "warped_button",
        min_id: 25676,
        default_id: 25685,
        props: &[
            PropertyDef {
                name: "face",
                values: &["floor", "wall", "ceiling"],
                default_index: 1,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_door",
        min_id: 25764,
        default_id: 25775,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_fence",
        min_id: 25268,
        default_id: 25299,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_fence_gate",
        min_id: 25460,
        default_id: 25467,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "in_wall",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_fungus",
        min_id: 25144,
        default_id: 25144,
        props: &[],
    },
    BlockDef {
        name: "warped_hanging_sign",
        min_id: 8079,
        default_id: 8128,
        props: &[
            PropertyDef {
                name: "attached",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_hyphae",
        min_id: 25137,
        default_id: 25138,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "warped_nylium",
        min_id: 25143,
        default_id: 25143,
        props: &[],
    },
    BlockDef {
        name: "warped_planks",
        min_id: 25219,
        default_id: 25219,
        props: &[],
    },
    BlockDef {
        name: "warped_pressure_plate",
        min_id: 25234,
        default_id: 25235,
        props: &[PropertyDef {
            name: "powered",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "warped_roots",
        min_id: 25146,
        default_id: 25146,
        props: &[],
    },
    BlockDef {
        name: "warped_shelf",
        min_id: 4860,
        default_id: 4869,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "side_chain",
                values: &["unconnected", "right", "center", "left"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_sign",
        min_id: 25860,
        default_id: 25877,
        props: &[
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 8,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_slab",
        min_id: 25226,
        default_id: 25229,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_stairs",
        min_id: 25572,
        default_id: 25583,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_stem",
        min_id: 25131,
        default_id: 25132,
        props: &[PropertyDef {
            name: "axis",
            values: &["x", "y", "z"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "warped_trapdoor",
        min_id: 25364,
        default_id: 25379,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_wall_hanging_sign",
        min_id: 8423,
        default_id: 8424,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_wall_sign",
        min_id: 25900,
        default_id: 25901,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "warped_wart_block",
        min_id: 25145,
        default_id: 25145,
        props: &[],
    },
    BlockDef {
        name: "water",
        min_id: 89,
        default_id: 89,
        props: &[PropertyDef {
            name: "level",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "water_cauldron",
        min_id: 11608,
        default_id: 11608,
        props: &[PropertyDef {
            name: "level",
            values: &["1", "2", "3"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "waxed_chiseled_copper",
        min_id: 33238,
        default_id: 33238,
        props: &[],
    },
    BlockDef {
        name: "waxed_copper_bars",
        min_id: 10265,
        default_id: 10296,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_block",
        min_id: 33220,
        default_id: 33220,
        props: &[],
    },
    BlockDef {
        name: "waxed_copper_bulb",
        min_id: 34986,
        default_id: 34989,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_chain",
        min_id: 10423,
        default_id: 10426,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_chest",
        min_id: 35098,
        default_id: 35099,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_door",
        min_id: 34186,
        default_id: 34197,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_golem_statue",
        min_id: 35322,
        default_id: 35323,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_grate",
        min_id: 34962,
        default_id: 34963,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "waxed_copper_lantern",
        min_id: 25047,
        default_id: 25050,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_copper_trapdoor",
        min_id: 34698,
        default_id: 34713,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_cut_copper",
        min_id: 33230,
        default_id: 33230,
        props: &[],
    },
    BlockDef {
        name: "waxed_cut_copper_slab",
        min_id: 33906,
        default_id: 33909,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_cut_copper_stairs",
        min_id: 33562,
        default_id: 33573,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_chiseled_copper",
        min_id: 33239,
        default_id: 33239,
        props: &[],
    },
    BlockDef {
        name: "waxed_exposed_copper",
        min_id: 33221,
        default_id: 33221,
        props: &[],
    },
    BlockDef {
        name: "waxed_exposed_copper_bars",
        min_id: 10297,
        default_id: 10328,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_bulb",
        min_id: 34990,
        default_id: 34993,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_chain",
        min_id: 10429,
        default_id: 10432,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_chest",
        min_id: 35122,
        default_id: 35123,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_door",
        min_id: 34250,
        default_id: 34261,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_golem_statue",
        min_id: 35354,
        default_id: 35355,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_grate",
        min_id: 34964,
        default_id: 34965,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "waxed_exposed_copper_lantern",
        min_id: 25051,
        default_id: 25054,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_copper_trapdoor",
        min_id: 34762,
        default_id: 34777,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_cut_copper",
        min_id: 33231,
        default_id: 33231,
        props: &[],
    },
    BlockDef {
        name: "waxed_exposed_cut_copper_slab",
        min_id: 33912,
        default_id: 33915,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_cut_copper_stairs",
        min_id: 33642,
        default_id: 33653,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_exposed_lightning_rod",
        min_id: 35570,
        default_id: 35589,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_lightning_rod",
        min_id: 35546,
        default_id: 35565,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_chiseled_copper",
        min_id: 33241,
        default_id: 33241,
        props: &[],
    },
    BlockDef {
        name: "waxed_oxidized_copper",
        min_id: 33223,
        default_id: 33223,
        props: &[],
    },
    BlockDef {
        name: "waxed_oxidized_copper_bars",
        min_id: 10361,
        default_id: 10392,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_bulb",
        min_id: 34998,
        default_id: 35001,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_chain",
        min_id: 10441,
        default_id: 10444,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_chest",
        min_id: 35170,
        default_id: 35171,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_door",
        min_id: 34378,
        default_id: 34389,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_golem_statue",
        min_id: 35418,
        default_id: 35419,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_grate",
        min_id: 34968,
        default_id: 34969,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "waxed_oxidized_copper_lantern",
        min_id: 25059,
        default_id: 25062,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_copper_trapdoor",
        min_id: 34890,
        default_id: 34905,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_cut_copper",
        min_id: 33233,
        default_id: 33233,
        props: &[],
    },
    BlockDef {
        name: "waxed_oxidized_cut_copper_slab",
        min_id: 33924,
        default_id: 33927,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_cut_copper_stairs",
        min_id: 33802,
        default_id: 33813,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_oxidized_lightning_rod",
        min_id: 35618,
        default_id: 35637,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_chiseled_copper",
        min_id: 33240,
        default_id: 33240,
        props: &[],
    },
    BlockDef {
        name: "waxed_weathered_copper",
        min_id: 33222,
        default_id: 33222,
        props: &[],
    },
    BlockDef {
        name: "waxed_weathered_copper_bars",
        min_id: 10329,
        default_id: 10360,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_bulb",
        min_id: 34994,
        default_id: 34997,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_chain",
        min_id: 10435,
        default_id: 10438,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_chest",
        min_id: 35146,
        default_id: 35147,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_door",
        min_id: 34314,
        default_id: 34325,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_golem_statue",
        min_id: 35386,
        default_id: 35387,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_grate",
        min_id: 34966,
        default_id: 34967,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "waxed_weathered_copper_lantern",
        min_id: 25055,
        default_id: 25058,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_copper_trapdoor",
        min_id: 34826,
        default_id: 34841,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_cut_copper",
        min_id: 33232,
        default_id: 33232,
        props: &[],
    },
    BlockDef {
        name: "waxed_weathered_cut_copper_slab",
        min_id: 33918,
        default_id: 33921,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_cut_copper_stairs",
        min_id: 33722,
        default_id: 33733,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "waxed_weathered_lightning_rod",
        min_id: 35594,
        default_id: 35613,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_chiseled_copper",
        min_id: 33236,
        default_id: 33236,
        props: &[],
    },
    BlockDef {
        name: "weathered_copper",
        min_id: 33218,
        default_id: 33218,
        props: &[],
    },
    BlockDef {
        name: "weathered_copper_bars",
        min_id: 10201,
        default_id: 10232,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_bulb",
        min_id: 34978,
        default_id: 34981,
        props: &[
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_chain",
        min_id: 10411,
        default_id: 10414,
        props: &[
            PropertyDef {
                name: "axis",
                values: &["x", "y", "z"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_chest",
        min_id: 35050,
        default_id: 35051,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "type",
                values: &["single", "left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_door",
        min_id: 34058,
        default_id: 34069,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["upper", "lower"],
                default_index: 1,
            },
            PropertyDef {
                name: "hinge",
                values: &["left", "right"],
                default_index: 0,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_golem_statue",
        min_id: 35258,
        default_id: 35259,
        props: &[
            PropertyDef {
                name: "copper_golem_pose",
                values: &["standing", "sitting", "running", "star"],
                default_index: 0,
            },
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_grate",
        min_id: 34958,
        default_id: 34959,
        props: &[PropertyDef {
            name: "waterlogged",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "weathered_copper_lantern",
        min_id: 25039,
        default_id: 25042,
        props: &[
            PropertyDef {
                name: "hanging",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_copper_trapdoor",
        min_id: 34570,
        default_id: 34585,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "open",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_cut_copper",
        min_id: 33228,
        default_id: 33228,
        props: &[],
    },
    BlockDef {
        name: "weathered_cut_copper_slab",
        min_id: 33894,
        default_id: 33897,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_cut_copper_stairs",
        min_id: 33402,
        default_id: 33413,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weathered_lightning_rod",
        min_id: 35498,
        default_id: 35517,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "east", "south", "west", "up", "down"],
                default_index: 4,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "weeping_vines",
        min_id: 25163,
        default_id: 25163,
        props: &[PropertyDef {
            name: "age",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25",
            ],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "weeping_vines_plant",
        min_id: 25189,
        default_id: 25189,
        props: &[],
    },
    BlockDef {
        name: "wet_sponge",
        min_id: 660,
        default_id: 660,
        props: &[],
    },
    BlockDef {
        name: "wheat",
        min_id: 6867,
        default_id: 6867,
        props: &[PropertyDef {
            name: "age",
            values: &["0", "1", "2", "3", "4", "5", "6", "7"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "white_banner",
        min_id: 15599,
        default_id: 15607,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "white_bed",
        min_id: 2030,
        default_id: 2033,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "white_candle",
        min_id: 27298,
        default_id: 27301,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "white_candle_cake",
        min_id: 27556,
        default_id: 27557,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "white_carpet",
        min_id: 15156,
        default_id: 15156,
        props: &[],
    },
    BlockDef {
        name: "white_concrete",
        min_id: 17840,
        default_id: 17840,
        props: &[],
    },
    BlockDef {
        name: "white_concrete_powder",
        min_id: 19232,
        default_id: 19232,
        props: &[],
    },
    BlockDef {
        name: "white_concrete_slab",
        min_id: 19136,
        default_id: 19139,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "white_concrete_stairs",
        min_id: 17856,
        default_id: 17867,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "white_glazed_terracotta",
        min_id: 17776,
        default_id: 17776,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "white_shulker_box",
        min_id: 17680,
        default_id: 17684,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "white_stained_glass",
        min_id: 9181,
        default_id: 9181,
        props: &[],
    },
    BlockDef {
        name: "white_stained_glass_pane",
        min_id: 13640,
        default_id: 13671,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "white_terracotta",
        min_id: 13624,
        default_id: 13624,
        props: &[],
    },
    BlockDef {
        name: "white_tulip",
        min_id: 3822,
        default_id: 3822,
        props: &[],
    },
    BlockDef {
        name: "white_wall_banner",
        min_id: 15855,
        default_id: 15855,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "white_wool",
        min_id: 2409,
        default_id: 2409,
        props: &[],
    },
    BlockDef {
        name: "white_wool_slab",
        min_id: 3705,
        default_id: 3708,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "white_wool_stairs",
        min_id: 2425,
        default_id: 2436,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "wildflowers",
        min_id: 35797,
        default_id: 35797,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "flower_amount",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "wither_rose",
        min_id: 3826,
        default_id: 3826,
        props: &[],
    },
    BlockDef {
        name: "wither_skeleton_skull",
        min_id: 13135,
        default_id: 13151,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "wither_skeleton_wall_skull",
        min_id: 13167,
        default_id: 13168,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_banner",
        min_id: 15663,
        default_id: 15671,
        props: &[PropertyDef {
            name: "rotation",
            values: &[
                "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                "15",
            ],
            default_index: 8,
        }],
    },
    BlockDef {
        name: "yellow_bed",
        min_id: 2094,
        default_id: 2097,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "occupied",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "part",
                values: &["head", "foot"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_candle",
        min_id: 27362,
        default_id: 27365,
        props: &[
            PropertyDef {
                name: "candles",
                values: &["1", "2", "3", "4"],
                default_index: 0,
            },
            PropertyDef {
                name: "lit",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_candle_cake",
        min_id: 27564,
        default_id: 27565,
        props: &[PropertyDef {
            name: "lit",
            values: &["true", "false"],
            default_index: 1,
        }],
    },
    BlockDef {
        name: "yellow_carpet",
        min_id: 15160,
        default_id: 15160,
        props: &[],
    },
    BlockDef {
        name: "yellow_concrete",
        min_id: 17844,
        default_id: 17844,
        props: &[],
    },
    BlockDef {
        name: "yellow_concrete_powder",
        min_id: 19236,
        default_id: 19236,
        props: &[],
    },
    BlockDef {
        name: "yellow_concrete_slab",
        min_id: 19160,
        default_id: 19163,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_concrete_stairs",
        min_id: 18176,
        default_id: 18187,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_glazed_terracotta",
        min_id: 17792,
        default_id: 17792,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "yellow_poplar_leaves",
        min_id: 575,
        default_id: 602,
        props: &[
            PropertyDef {
                name: "distance",
                values: &["1", "2", "3", "4", "5", "6", "7"],
                default_index: 6,
            },
            PropertyDef {
                name: "persistent",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_shulker_box",
        min_id: 17704,
        default_id: 17708,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "east", "south", "west", "up", "down"],
            default_index: 4,
        }],
    },
    BlockDef {
        name: "yellow_stained_glass",
        min_id: 9185,
        default_id: 9185,
        props: &[],
    },
    BlockDef {
        name: "yellow_stained_glass_pane",
        min_id: 13768,
        default_id: 13799,
        props: &[
            PropertyDef {
                name: "east",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "north",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "south",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "west",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_terracotta",
        min_id: 13628,
        default_id: 13628,
        props: &[],
    },
    BlockDef {
        name: "yellow_wall_banner",
        min_id: 15871,
        default_id: 15871,
        props: &[PropertyDef {
            name: "facing",
            values: &["north", "south", "west", "east"],
            default_index: 0,
        }],
    },
    BlockDef {
        name: "yellow_wool",
        min_id: 2413,
        default_id: 2413,
        props: &[],
    },
    BlockDef {
        name: "yellow_wool_slab",
        min_id: 3729,
        default_id: 3732,
        props: &[
            PropertyDef {
                name: "type",
                values: &["top", "bottom", "double"],
                default_index: 1,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "yellow_wool_stairs",
        min_id: 2745,
        default_id: 2756,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "half",
                values: &["top", "bottom"],
                default_index: 1,
            },
            PropertyDef {
                name: "shape",
                values: &[
                    "straight",
                    "inner_left",
                    "inner_right",
                    "outer_left",
                    "outer_right",
                ],
                default_index: 0,
            },
            PropertyDef {
                name: "waterlogged",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
    BlockDef {
        name: "zombie_head",
        min_id: 13175,
        default_id: 13191,
        props: &[
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
            PropertyDef {
                name: "rotation",
                values: &[
                    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14",
                    "15",
                ],
                default_index: 0,
            },
        ],
    },
    BlockDef {
        name: "zombie_wall_head",
        min_id: 13207,
        default_id: 13208,
        props: &[
            PropertyDef {
                name: "facing",
                values: &["north", "south", "west", "east"],
                default_index: 0,
            },
            PropertyDef {
                name: "powered",
                values: &["true", "false"],
                default_index: 1,
            },
        ],
    },
];

pub(crate) fn block_def(name: &str) -> Option<&'static BlockDef> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    BLOCK_DEFS
        .binary_search_by_key(&name, |b| b.name)
        .ok()
        .map(|i| &BLOCK_DEFS[i])
}

pub(crate) fn block_def_index(name: &str) -> Option<usize> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    BLOCK_DEFS.binary_search_by_key(&name, |b| b.name).ok()
}

static BLOCK_RANGES: &[(u16, u16)] = &[
    (0, 19),
    (1, 1078),
    (2, 450),
    (3, 841),
    (4, 385),
    (5, 838),
    (6, 24),
    (7, 808),
    (8, 454),
    (10, 389),
    (11, 235),
    (12, 806),
    (14, 240),
    (15, 697),
    (16, 1066),
    (17, 72),
    (18, 530),
    (19, 7),
    (20, 192),
    (21, 328),
    (22, 774),
    (25, 764),
    (26, 642),
    (27, 858),
    (28, 44),
    (29, 41),
    (30, 699),
    (32, 1068),
    (34, 74),
    (36, 532),
    (38, 9),
    (40, 194),
    (42, 330),
    (44, 766),
    (46, 644),
    (86, 860),
    (88, 58),
    (89, 1186),
    (105, 549),
    (121, 1004),
    (122, 1128),
    (126, 971),
    (127, 455),
    (128, 1127),
    (132, 448),
    (133, 374),
    (134, 518),
    (135, 375),
    (136, 234),
    (137, 370),
    (138, 681),
    (139, 696),
    (142, 1065),
    (145, 71),
    (148, 529),
    (151, 6),
    (154, 191),
    (157, 327),
    (160, 763),
    (163, 641),
    (166, 857),
    (169, 645),
    (171, 673),
    (174, 35),
    (177, 1110),
    (180, 1092),
    (183, 1100),
    (186, 1089),
    (189, 1094),
    (192, 1098),
    (195, 1106),
    (198, 1104),
    (201, 1102),
    (204, 1108),
    (207, 1091),
    (210, 707),
    (213, 1076),
    (216, 82),
    (219, 540),
    (222, 17),
    (225, 202),
    (228, 338),
    (231, 653),
    (234, 868),
    (237, 1105),
    (240, 1111),
    (243, 1093),
    (246, 1101),
    (249, 1090),
    (252, 1095),
    (255, 1099),
    (258, 1107),
    (261, 1103),
    (264, 1109),
    (267, 695),
    (295, 1064),
    (323, 70),
    (351, 528),
    (379, 5),
    (407, 190),
    (435, 326),
    (463, 762),
    (491, 640),
    (519, 970),
    (547, 722),
    (575, 1300),
    (603, 32),
    (631, 438),
    (659, 1057),
    (660, 1265),
    (661, 443),
    (662, 546),
    (663, 376),
    (664, 545),
    (665, 391),
    (677, 1005),
    (678, 215),
    (679, 299),
    (680, 689),
    (2030, 1268),
    (2046, 713),
    (2062, 617),
    (2078, 556),
    (2094, 1291),
    (2110, 597),
    (2126, 781),
    (2142, 457),
    (2158, 574),
    (2174, 302),
    (2190, 924),
    (2206, 107),
    (2222, 139),
    (2238, 475),
    (2254, 955),
    (2270, 84),
    (2286, 1088),
    (2302, 913),
    (2326, 382),
    (2350, 1077),
    (2362, 244),
    (2363, 1020),
    (2364, 428),
    (2365, 351),
    (2366, 164),
    (2367, 976),
    (2368, 1019),
    (2369, 1130),
    (2370, 1017),
    (2371, 1132),
    (2373, 800),
    (2385, 801),
    (2409, 1283),
    (2410, 729),
    (2411, 631),
    (2412, 570),
    (2413, 1306),
    (2414, 611),
    (2415, 797),
    (2416, 471),
    (2417, 588),
    (2418, 316),
    (2419, 938),
    (2420, 123),
    (2421, 155),
    (2422, 489),
    (2423, 983),
    (2424, 98),
    (2425, 1285),
    (2505, 731),
    (2585, 633),
    (2665, 572),
    (2745, 1308),
    (2825, 613),
    (2905, 799),
    (2985, 473),
    (3065, 590),
    (3145, 318),
    (3225, 940),
    (3305, 125),
    (3385, 157),
    (3465, 491),
    (3545, 985),
    (3625, 100),
    (3705, 1284),
    (3711, 730),
    (3717, 632),
    (3723, 571),
    (3729, 1307),
    (3735, 612),
    (3741, 798),
    (3747, 472),
    (3753, 589),
    (3759, 317),
    (3765, 939),
    (3771, 124),
    (3777, 156),
    (3783, 490),
    (3789, 984),
    (3795, 99),
    (3801, 667),
    (3813, 320),
    (3814, 449),
    (3815, 1140),
    (3816, 869),
    (3817, 117),
    (3818, 20),
    (3819, 33),
    (3820, 981),
    (3821, 727),
    (3822, 1281),
    (3823, 795),
    (3824, 732),
    (3825, 263),
    (3826, 1287),
    (3827, 594),
    (3828, 148),
    (3829, 964),
    (3830, 447),
    (3831, 515),
    (3832, 136),
    (3833, 1138),
    (3835, 127),
    (3836, 205),
    (4092, 10),
    (4156, 47),
    (4220, 75),
    (4284, 195),
    (4348, 285),
    (4412, 331),
    (4476, 533),
    (4540, 646),
    (4604, 700),
    (4668, 767),
    (4732, 861),
    (4796, 1069),
    (4860, 1177),
    (4924, 659),
    (4925, 709),
    (4926, 1139),
    (4927, 1165),
    (4931, 429),
    (5443, 1050),
    (5444, 1056),
    (5445, 271),
    (5463, 703),
    (5543, 203),
    (5567, 991),
    (6863, 384),
    (6864, 372),
    (6865, 383),
    (6866, 270),
    (6867, 1266),
    (6875, 427),
    (6883, 441),
    (6891, 701),
    (6923, 1070),
    (6955, 76),
    (6987, 11),
    (7019, 196),
    (7051, 534),
    (7083, 332),
    (7115, 768),
    (7147, 647),
    (7179, 862),
    (7211, 48),
    (7243, 691),
    (7307, 543),
    (7315, 950),
    (7335, 242),
    (7415, 706),
    (7423, 1075),
    (7431, 81),
    (7439, 16),
    (7447, 201),
    (7455, 539),
    (7463, 337),
    (7471, 773),
    (7479, 652),
    (7487, 867),
    (7495, 53),
    (7503, 694),
    (7567, 1063),
    (7631, 69),
    (7695, 4),
    (7759, 189),
    (7823, 527),
    (7887, 325),
    (7951, 761),
    (8015, 279),
    (8079, 1171),
    (8143, 639),
    (8207, 856),
    (8271, 40),
    (8335, 705),
    (8343, 1074),
    (8351, 80),
    (8359, 15),
    (8367, 200),
    (8375, 538),
    (8383, 336),
    (8391, 772),
    (8399, 651),
    (8407, 866),
    (8415, 291),
    (8423, 1183),
    (8431, 52),
    (8439, 553),
    (8463, 1084),
    (8465, 517),
    (8529, 698),
    (8531, 1067),
    (8533, 73),
    (8535, 531),
    (8537, 8),
    (8539, 193),
    (8541, 329),
    (8543, 765),
    (8545, 643),
    (8547, 859),
    (8549, 45),
    (8551, 988),
    (8553, 377),
    (8555, 989),
    (8557, 990),
    (8565, 1083),
    (8589, 1043),
    (8597, 504),
    (8598, 1044),
    (8599, 1048),
    (8600, 1045),
    (8606, 1046),
    (8686, 1047),
    (9010, 165),
    (9026, 166),
    (9027, 231),
    (9028, 1116),
    (9044, 522),
    (9048, 692),
    (9080, 688),
    (9081, 1052),
    (9082, 1053),
    (9083, 56),
    (9086, 811),
    (9089, 1054),
    (9090, 1055),
    (9094, 260),
    (9095, 262),
    (9099, 446),
    (9100, 682),
    (9102, 179),
    (9106, 520),
    (9110, 167),
    (9117, 993),
    (9181, 1278),
    (9182, 724),
    (9183, 627),
    (9184, 566),
    (9185, 1302),
    (9186, 607),
    (9187, 792),
    (9188, 467),
    (9189, 584),
    (9190, 312),
    (9191, 934),
    (9192, 119),
    (9193, 151),
    (9194, 485),
    (9195, 978),
    (9196, 94),
    (9197, 704),
    (9261, 1073),
    (9325, 79),
    (9389, 537),
    (9453, 14),
    (9517, 199),
    (9581, 335),
    (9645, 771),
    (9709, 650),
    (9773, 865),
    (9837, 51),
    (9901, 1082),
    (9902, 666),
    (9903, 268),
    (9904, 217),
    (9905, 753),
    (9906, 672),
    (9907, 512),
    (9908, 508),
    (9909, 513),
    (9910, 511),
    (9911, 509),
    (9912, 507),
    (9913, 149),
    (9977, 965),
    (10041, 674),
    (10105, 514),
    (10137, 250),
    (10169, 414),
    (10201, 1250),
    (10233, 735),
    (10265, 1189),
    (10297, 1204),
    (10329, 1235),
    (10361, 1220),
    (10393, 516),
    (10399, 253),
    (10405, 416),
    (10411, 1252),
    (10417, 737),
    (10423, 1192),
    (10429, 1206),
    (10435, 1237),
    (10441, 1222),
    (10447, 444),
    (10479, 921),
    (10480, 655),
    (10481, 30),
    (10485, 29),
    (10489, 922),
    (10497, 656),
    (10505, 1163),
    (10537, 445),
    (10665, 1000),
    (10793, 693),
    (10825, 134),
    (10905, 1080),
    (10985, 670),
    (11065, 675),
    (11067, 595),
    (11068, 995),
    (11069, 999),
    (11070, 997),
    (11150, 996),
    (11156, 998),
    (11480, 214),
    (11481, 680),
    (11482, 676),
    (11514, 678),
    (11594, 685),
    (11598, 401),
    (11599, 132),
    (11607, 180),
    (11608, 1187),
    (11611, 550),
    (11612, 912),
    (11615, 403),
    (11616, 404),
    (11624, 406),
    (11625, 392),
    (11626, 987),
    (11628, 245),
    (11640, 1018),
    (11648, 1007),
    (11728, 400),
    (11729, 373),
    (11730, 411),
    (11738, 1145),
    (11754, 1144),
    (11882, 399),
    (11883, 1072),
    (11963, 78),
    (12043, 536),
    (12123, 246),
    (12135, 57),
    (12136, 243),
    (12460, 662),
    (12784, 436),
    (12785, 906),
    (12786, 895),
    (12787, 905),
    (12788, 877),
    (12789, 892),
    (12790, 872),
    (12791, 881),
    (12792, 887),
    (12793, 899),
    (12794, 901),
    (12795, 894),
    (12796, 889),
    (12797, 886),
    (12798, 891),
    (12799, 902),
    (12800, 878),
    (12801, 873),
    (12802, 875),
    (12803, 904),
    (12804, 897),
    (12805, 909),
    (12806, 900),
    (12807, 898),
    (12808, 883),
    (12809, 893),
    (12810, 910),
    (12811, 903),
    (12812, 879),
    (12813, 888),
    (12814, 880),
    (12815, 177),
    (12823, 870),
    (12831, 690),
    (12855, 1059),
    (12879, 65),
    (12903, 523),
    (12927, 0),
    (12951, 185),
    (12975, 321),
    (12999, 757),
    (13023, 635),
    (13047, 852),
    (13071, 36),
    (13095, 1023),
    (13127, 1024),
    (13135, 1288),
    (13167, 1289),
    (13175, 1309),
    (13207, 1310),
    (13215, 804),
    (13247, 805),
    (13255, 272),
    (13287, 273),
    (13295, 393),
    (13327, 394),
    (13335, 778),
    (13367, 779),
    (13375, 28),
    (13379, 204),
    (13383, 319),
    (13387, 1142),
    (13411, 591),
    (13427, 496),
    (13443, 247),
    (13459, 342),
    (13491, 986),
    (13492, 683),
    (13493, 499),
    (13503, 945),
    (13504, 212),
    (13505, 947),
    (13508, 949),
    (13588, 18),
    (13612, 398),
    (13624, 1280),
    (13625, 726),
    (13626, 629),
    (13627, 568),
    (13628, 1304),
    (13629, 609),
    (13630, 794),
    (13631, 469),
    (13632, 586),
    (13633, 314),
    (13634, 936),
    (13635, 121),
    (13636, 153),
    (13637, 487),
    (13638, 980),
    (13639, 96),
    (13640, 1279),
    (13672, 725),
    (13704, 628),
    (13736, 567),
    (13768, 1303),
    (13800, 608),
    (13832, 793),
    (13864, 468),
    (13896, 585),
    (13928, 313),
    (13960, 935),
    (13992, 120),
    (14024, 152),
    (14056, 486),
    (14088, 979),
    (14120, 95),
    (14152, 13),
    (14232, 198),
    (14312, 334),
    (14392, 770),
    (14472, 649),
    (14552, 864),
    (14632, 50),
    (14712, 43),
    (14792, 1025),
    (14793, 55),
    (14795, 554),
    (14827, 519),
    (14891, 914),
    (14892, 917),
    (14893, 339),
    (14894, 919),
    (14974, 916),
    (15054, 341),
    (15134, 918),
    (15140, 915),
    (15146, 340),
    (15152, 1015),
    (15153, 494),
    (15156, 1271),
    (15157, 716),
    (15158, 620),
    (15159, 559),
    (15160, 1294),
    (15161, 600),
    (15162, 784),
    (15163, 460),
    (15164, 577),
    (15165, 305),
    (15166, 927),
    (15167, 110),
    (15168, 142),
    (15169, 478),
    (15170, 958),
    (15171, 87),
    (15172, 1134),
    (15173, 233),
    (15174, 748),
    (15175, 752),
    (15176, 749),
    (15182, 750),
    (15262, 751),
    (15586, 210),
    (15587, 1126),
    (15589, 593),
    (15591, 1003),
    (15593, 776),
    (15595, 1131),
    (15597, 548),
    (15599, 1267),
    (15615, 712),
    (15631, 616),
    (15647, 555),
    (15663, 1290),
    (15679, 596),
    (15695, 780),
    (15711, 456),
    (15727, 573),
    (15743, 301),
    (15759, 923),
    (15775, 106),
    (15791, 138),
    (15807, 474),
    (15823, 954),
    (15839, 83),
    (15855, 1282),
    (15859, 728),
    (15863, 630),
    (15867, 569),
    (15871, 1305),
    (15875, 610),
    (15879, 796),
    (15883, 470),
    (15887, 587),
    (15891, 315),
    (15895, 937),
    (15899, 122),
    (15903, 154),
    (15907, 488),
    (15911, 982),
    (15915, 97),
    (15919, 972),
    (15920, 213),
    (15921, 297),
    (15922, 974),
    (16002, 702),
    (16008, 1071),
    (16014, 77),
    (16020, 535),
    (16026, 12),
    (16032, 197),
    (16038, 333),
    (16044, 769),
    (16050, 648),
    (16056, 863),
    (16062, 49),
    (16068, 42),
    (16074, 1085),
    (16080, 1006),
    (16086, 300),
    (16092, 777),
    (16098, 241),
    (16104, 133),
    (16110, 1079),
    (16116, 669),
    (16122, 677),
    (16128, 948),
    (16134, 973),
    (16140, 298),
    (16146, 1040),
    (16147, 1041),
    (16153, 1037),
    (16154, 1031),
    (16155, 1034),
    (16156, 1062),
    (16188, 68),
    (16220, 526),
    (16252, 3),
    (16284, 188),
    (16316, 324),
    (16348, 760),
    (16380, 638),
    (16412, 855),
    (16444, 39),
    (16476, 1061),
    (16508, 67),
    (16540, 525),
    (16572, 2),
    (16604, 187),
    (16636, 323),
    (16668, 759),
    (16700, 637),
    (16732, 854),
    (16764, 38),
    (16796, 1060),
    (16860, 66),
    (16924, 524),
    (16988, 1),
    (17052, 186),
    (17116, 322),
    (17180, 758),
    (17244, 636),
    (17308, 853),
    (17372, 37),
    (17436, 405),
    (17442, 222),
    (17506, 221),
    (17512, 941),
    (17513, 943),
    (17519, 942),
    (17522, 944),
    (17602, 410),
    (17603, 1141),
    (17605, 802),
    (17615, 803),
    (17617, 61),
    (17621, 390),
    (17622, 402),
    (17623, 994),
    (17635, 184),
    (17647, 440),
    (17651, 137),
    (17655, 634),
    (17656, 686),
    (17657, 969),
    (17658, 126),
    (17661, 1115),
    (17662, 708),
    (17674, 1022),
    (17680, 1277),
    (17686, 723),
    (17692, 626),
    (17698, 565),
    (17704, 1301),
    (17710, 606),
    (17716, 791),
    (17722, 466),
    (17728, 583),
    (17734, 311),
    (17740, 933),
    (17746, 118),
    (17752, 150),
    (17758, 484),
    (17764, 977),
    (17770, 93),
    (17776, 1276),
    (17780, 721),
    (17784, 625),
    (17788, 564),
    (17792, 1299),
    (17796, 605),
    (17800, 789),
    (17804, 465),
    (17808, 582),
    (17812, 310),
    (17816, 932),
    (17820, 115),
    (17824, 147),
    (17828, 483),
    (17832, 963),
    (17836, 92),
    (17840, 1272),
    (17841, 717),
    (17842, 621),
    (17843, 560),
    (17844, 1295),
    (17845, 601),
    (17846, 785),
    (17847, 461),
    (17848, 578),
    (17849, 306),
    (17850, 928),
    (17851, 111),
    (17852, 143),
    (17853, 479),
    (17854, 959),
    (17855, 88),
    (17856, 1275),
    (17936, 720),
    (18016, 624),
    (18096, 563),
    (18176, 1298),
    (18256, 604),
    (18336, 788),
    (18416, 464),
    (18496, 581),
    (18576, 309),
    (18656, 931),
    (18736, 114),
    (18816, 146),
    (18896, 482),
    (18976, 962),
    (19056, 91),
    (19136, 1274),
    (19142, 719),
    (19148, 623),
    (19154, 562),
    (19160, 1297),
    (19166, 603),
    (19172, 787),
    (19178, 463),
    (19184, 580),
    (19190, 308),
    (19196, 930),
    (19202, 113),
    (19208, 145),
    (19214, 481),
    (19220, 961),
    (19226, 90),
    (19232, 1273),
    (19233, 718),
    (19234, 622),
    (19235, 561),
    (19236, 1296),
    (19237, 602),
    (19238, 786),
    (19239, 462),
    (19240, 579),
    (19241, 307),
    (19242, 929),
    (19243, 112),
    (19244, 144),
    (19245, 480),
    (19246, 960),
    (19247, 89),
    (19248, 541),
    (19274, 542),
    (19275, 396),
    (19276, 1158),
    (19288, 1042),
    (19291, 395),
    (19323, 361),
    (19324, 344),
    (19325, 348),
    (19326, 353),
    (19327, 357),
    (19328, 1147),
    (19329, 129),
    (19330, 160),
    (19331, 431),
    (19332, 501),
    (19333, 360),
    (19335, 343),
    (19337, 347),
    (19339, 352),
    (19341, 356),
    (19343, 1146),
    (19345, 128),
    (19347, 159),
    (19349, 430),
    (19351, 500),
    (19353, 362),
    (19355, 345),
    (19357, 349),
    (19359, 354),
    (19361, 358),
    (19363, 1148),
    (19365, 130),
    (19367, 161),
    (19369, 432),
    (19371, 502),
    (19373, 363),
    (19381, 346),
    (19389, 350),
    (19397, 355),
    (19405, 359),
    (19413, 1149),
    (19421, 131),
    (19429, 162),
    (19437, 433),
    (19445, 503),
    (19453, 1016),
    (19461, 116),
    (19462, 249),
    (19464, 46),
    (19465, 34),
    (19477, 876),
    (19478, 1164),
    (19479, 181),
    (19480, 158),
    (19482, 843),
    (19562, 1036),
    (19642, 664),
    (19722, 840),
    (19802, 661),
    (19882, 408),
    (19962, 1086),
    (20042, 1039),
    (20122, 1033),
    (20202, 452),
    (20282, 26),
    (20362, 967),
    (20442, 810),
    (20522, 387),
    (20602, 842),
    (20608, 1035),
    (20614, 663),
    (20620, 839),
    (20626, 660),
    (20632, 407),
    (20638, 1038),
    (20644, 1032),
    (20650, 451),
    (20656, 25),
    (20662, 966),
    (20668, 809),
    (20674, 386),
    (20680, 135),
    (21004, 920),
    (21328, 975),
    (21652, 665),
    (21976, 453),
    (22300, 1081),
    (22624, 671),
    (22948, 679),
    (23272, 27),
    (23596, 968),
    (23920, 1008),
    (24244, 409),
    (24568, 388),
    (24892, 1009),
    (24924, 615),
    (24928, 54),
    (24940, 1029),
    (24948, 105),
    (24956, 178),
    (24957, 435),
    (24958, 492),
    (24970, 552),
    (24986, 1028),
    (24987, 1087),
    (24991, 62),
    (25023, 544),
    (25027, 1051),
    (25031, 258),
    (25035, 421),
    (25039, 1257),
    (25043, 742),
    (25047, 1197),
    (25051, 1211),
    (25055, 1242),
    (25059, 1227),
    (25063, 174),
    (25095, 1049),
    (25127, 1129),
    (25131, 1181),
    (25134, 1113),
    (25137, 1172),
    (25140, 1112),
    (25143, 1173),
    (25144, 1170),
    (25145, 1185),
    (25146, 1176),
    (25147, 684),
    (25148, 289),
    (25151, 1097),
    (25154, 280),
    (25157, 1096),
    (25160, 281),
    (25161, 278),
    (25162, 1021),
    (25163, 1263),
    (25189, 1264),
    (25190, 1159),
    (25216, 1160),
    (25217, 284),
    (25218, 282),
    (25219, 1174),
    (25220, 287),
    (25226, 1179),
    (25232, 283),
    (25234, 1175),
    (25236, 276),
    (25268, 1168),
    (25300, 290),
    (25364, 1182),
    (25428, 277),
    (25460, 1169),
    (25492, 288),
    (25572, 1180),
    (25652, 274),
    (25676, 1166),
    (25700, 275),
    (25764, 1167),
    (25828, 286),
    (25860, 1178),
    (25892, 292),
    (25900, 1184),
    (25908, 1114),
    (25912, 521),
    (25924, 1135),
    (25928, 1136),
    (25929, 248),
    (25938, 1133),
    (25954, 59),
    (25978, 60),
    (26002, 497),
    (26003, 498),
    (26004, 687),
    (26005, 23),
    (26006, 293),
    (26007, 1001),
    (26012, 884),
    (26013, 907),
    (26014, 885),
    (26015, 908),
    (26016, 614),
    (26017, 101),
    (26018, 103),
    (26098, 104),
    (26422, 102),
    (26428, 812),
    (26429, 816),
    (26430, 267),
    (26431, 211),
    (26432, 813),
    (26438, 814),
    (26518, 815),
    (26842, 442),
    (26843, 820),
    (26923, 819),
    (26929, 818),
    (26931, 817),
    (26955, 821),
    (27279, 209),
    (27280, 266),
    (27281, 946),
    (27282, 175),
    (27298, 1269),
    (27314, 714),
    (27330, 618),
    (27346, 557),
    (27362, 1292),
    (27378, 598),
    (27394, 782),
    (27410, 458),
    (27426, 575),
    (27442, 303),
    (27458, 925),
    (27474, 108),
    (27490, 140),
    (27506, 476),
    (27522, 956),
    (27538, 85),
    (27554, 176),
    (27556, 1270),
    (27558, 715),
    (27560, 619),
    (27562, 558),
    (27564, 1293),
    (27566, 599),
    (27568, 783),
    (27570, 459),
    (27572, 576),
    (27574, 304),
    (27576, 926),
    (27578, 109),
    (27580, 141),
    (27582, 477),
    (27584, 957),
    (27586, 86),
    (27588, 21),
    (27589, 505),
    (27601, 163),
    (27602, 22),
    (27614, 547),
    (27626, 654),
    (27638, 1026),
    (27650, 1150),
    (27651, 1155),
    (27657, 1156),
    (27737, 1157),
    (28061, 848),
    (28062, 849),
    (28068, 850),
    (28148, 851),
    (28472, 219),
    (28473, 1154),
    (28474, 1151),
    (28480, 1152),
    (28560, 1153),
    (28884, 220),
    (28885, 1117),
    (28886, 871),
    (28891, 1122),
    (28897, 1124),
    (28977, 1125),
    (29301, 844),
    (29302, 845),
    (29308, 846),
    (29388, 847),
    (29712, 1121),
    (29713, 1118),
    (29719, 1119),
    (29799, 1120),
    (30123, 218),
    (30124, 223),
    (30125, 228),
    (30131, 229),
    (30211, 230),
    (30535, 830),
    (30536, 831),
    (30542, 832),
    (30622, 833),
    (30946, 227),
    (30947, 224),
    (30953, 225),
    (31033, 226),
    (31357, 206),
    (31358, 168),
    (31359, 169),
    (31362, 170),
    (31368, 171),
    (31448, 172),
    (31772, 822),
    (31773, 827),
    (31779, 828),
    (31859, 829),
    (32183, 826),
    (32184, 823),
    (32190, 824),
    (32270, 825),
    (32594, 1137),
    (32595, 911),
    (32596, 1012),
    (32692, 173),
    (33076, 1010),
    (33077, 1014),
    (33205, 1011),
    (33207, 1013),
    (33215, 216),
    (33216, 251),
    (33217, 413),
    (33218, 1249),
    (33219, 734),
    (33220, 1190),
    (33221, 1203),
    (33222, 1234),
    (33223, 1219),
    (33224, 259),
    (33225, 371),
    (33226, 294),
    (33227, 423),
    (33228, 1259),
    (33229, 744),
    (33230, 1199),
    (33231, 1213),
    (33232, 1244),
    (33233, 1229),
    (33234, 207),
    (33235, 412),
    (33236, 1248),
    (33237, 733),
    (33238, 1188),
    (33239, 1202),
    (33240, 1233),
    (33241, 1218),
    (33242, 296),
    (33322, 425),
    (33402, 1261),
    (33482, 746),
    (33562, 1201),
    (33642, 1215),
    (33722, 1246),
    (33802, 1231),
    (33882, 295),
    (33888, 424),
    (33894, 1260),
    (33900, 745),
    (33906, 1200),
    (33912, 1214),
    (33918, 1245),
    (33924, 1230),
    (33930, 255),
    (33994, 418),
    (34058, 1254),
    (34122, 739),
    (34186, 1194),
    (34250, 1208),
    (34314, 1239),
    (34378, 1224),
    (34442, 261),
    (34506, 422),
    (34570, 1258),
    (34634, 743),
    (34698, 1198),
    (34762, 1212),
    (34826, 1243),
    (34890, 1228),
    (34954, 257),
    (34956, 420),
    (34958, 1256),
    (34960, 741),
    (34962, 1196),
    (34964, 1210),
    (34966, 1241),
    (34968, 1226),
    (34970, 252),
    (34974, 415),
    (34978, 1251),
    (34982, 736),
    (34986, 1191),
    (34990, 1205),
    (34994, 1236),
    (34998, 1221),
    (35002, 254),
    (35026, 417),
    (35050, 1253),
    (35074, 738),
    (35098, 1193),
    (35122, 1207),
    (35146, 1238),
    (35170, 1223),
    (35194, 256),
    (35226, 419),
    (35258, 1255),
    (35290, 740),
    (35322, 1195),
    (35354, 1209),
    (35386, 1240),
    (35418, 1225),
    (35450, 592),
    (35474, 426),
    (35498, 1262),
    (35522, 747),
    (35546, 1217),
    (35570, 1216),
    (35594, 1247),
    (35618, 1232),
    (35642, 397),
    (35643, 506),
    (35683, 807),
    (35703, 1123),
    (35723, 182),
    (35775, 183),
    (35777, 1058),
    (35778, 31),
    (35779, 437),
    (35780, 658),
    (35781, 790),
    (35797, 1286),
    (35813, 551),
    (35829, 657),
    (35830, 63),
    (35862, 64),
    (35870, 1027),
    (35886, 493),
    (35888, 1002),
    (35889, 668),
    (35890, 365),
    (35893, 236),
    (35894, 238),
    (35974, 237),
    (35980, 239),
    (36304, 834),
    (36305, 836),
    (36385, 835),
    (36391, 837),
    (36715, 381),
    (36716, 379),
    (36796, 378),
    (36802, 380),
    (37126, 369),
    (37127, 367),
    (37207, 366),
    (37213, 368),
    (37537, 208),
    (37538, 264),
    (37539, 265),
    (37540, 510),
    (37543, 1030),
    (37544, 953),
    (37545, 951),
    (37546, 952),
    (37547, 874),
    (37548, 890),
    (37549, 710),
    (37552, 1162),
    (37555, 775),
    (37558, 439),
    (37559, 992),
    (37560, 364),
    (37576, 269),
    (37624, 1143),
    (37636, 1161),
    (37668, 495),
    (37670, 755),
    (37671, 756),
    (37833, 754),
    (37835, 711),
    (37836, 232),
    (37837, 896),
    (37838, 882),
    (37839, 434),
];

pub(crate) fn block_def_for_state(state: u16) -> &'static BlockDef {
    let pos = BLOCK_RANGES.partition_point(|&(min_id, _)| min_id <= state);
    let idx = BLOCK_RANGES[pos - 1].1 as usize;
    &BLOCK_DEFS[idx]
}

pub(crate) fn block_index_for_state(state: u16) -> u16 {
    let pos = BLOCK_RANGES.partition_point(|&(min_id, _)| min_id <= state);
    BLOCK_RANGES[pos - 1].1
}
