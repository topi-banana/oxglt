// Block gallery: every block type the renderer knows, arranged on one
// platform. Back columns show the solid/sticky blocks; the front row shows
// the redstone components and piston states after four ticks.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// 13 x 9 platform with a bricks border.
world.fill(-6, 0, -4, 6, 0, 4, Blocks.STONE);
for (let x = -6; x <= 6; x++) {
  world.setBlock(x, 0, -4, Blocks.BRICKS);
  world.setBlock(x, 0, 4, Blocks.BRICKS);
}
for (let z = -4; z <= 4; z++) {
  world.setBlock(-6, 0, z, Blocks.BRICKS);
  world.setBlock(6, 0, z, Blocks.BRICKS);
}

// Back row: 2-high columns of the full-cube blocks.
const columns = [
  [-5, "stone"],
  [-3, "oak_planks"],
  [-1, "bricks"],
  [1, "slime_block"],
  [3, "honey_block"],
  [5, "redstone_block"],
];
for (const [x, block] of columns) {
  world.setBlock(x, 1, -2, block);
  if (block !== "redstone_block") world.setBlock(x, 2, -2, block);
}
world.setBlock(5, 2, -2, "redstone_torch");

// Front row: redstone components.
world.setBlock(-5, 1, 1, "redstone_block");
world.setBlock(-4, 1, 1, "redstone_wire");
world.setBlock(-3, 1, 1, "repeater[facing=west,delay=3]");
world.setBlock(-2, 1, 1, "comparator[facing=west,mode=compare]");
world.setBlock(-1, 1, 1, "observer[facing=south]");
world.setBlock(0, 1, 1, "piston[facing=south]");
world.setBlock(1, 1, 1, "sticky_piston[facing=south]");

// A bricks pillar with a wall torch, a standing torch on stone, and an
// upward-facing observer.
world.setBlock(2, 1, -2, "note_block");
world.setBlock(4, 1, -1, "tnt");

world.setBlock(3, 1, 1, "bricks");
world.setBlock(3, 2, 1, "bricks");
world.setBlock(3, 2, 2, "redstone_wall_torch[facing=north]");
world.setBlock(4, 1, 1, "stone");
world.setBlock(4, 2, 1, "redstone_torch");
world.setBlock(5, 1, 1, "observer[facing=up]");

// Glass panes between the back-row full blocks, connecting to both sturdy
// neighbours; the top centre pane is waterlogged.
for (const x of [-4, -2, 0, 4]) {
  world.setBlock(x, 1, -2, "glass_pane");
  world.setBlock(x, 2, -2, x === 0 ? "glass_pane[waterlogged=true]" : "glass_pane");
}

// Let the wire, repeater and comparator settle.
world.tick(4);
console.log("repeater:", world.getBlock(-3, 1, 1));
console.log("comparator:", world.getBlock(-2, 1, 1));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([9, 6.5, 12], [0, 1.6, -0.5], 40),
});
