// Two-way flying machine: sticky pistons, slime blocks and observers.
//
// The engine starts when the observer at (0, 4, 0) notices the block above it
// change, then flies east along the runway. Tick 20 completes the first
// two-block step; tick 24 captures the machine mid-flight.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// Runway at y = 0: x in -2..12, z in -3..3.
for (let x = -2; x <= 12; x++) {
  for (let z = -3; z <= 3; z++) {
    let block = Blocks.STONE;
    if (x === -2 || x === 12 || z === -3 || z === 3) block = Blocks.BRICKS;
    else if (z === 0 || z === 1) block = Blocks.OAK_PLANKS;
    world.setBlock(x, 0, z, block);
  }
}

// Engine footprint at y = 2, floating one block above the runway.
const y = 2;
world.setBlock(0, y, 0, "slime_block");
world.setBlock(1, y, 0, "sticky_piston[facing=west]");
world.setBlock(0, y, 1, "sticky_piston[facing=east]");
world.setBlock(1, y, 1, "slime_block");
world.setBlock(0, y + 1, 0, "observer[facing=up]");
world.setBlock(1, y + 1, 1, "observer[facing=up]");

// Kick the engine: the observer above watches this block appear and vanish.
world.setBlock(0, y + 2, 0, "oak_planks");
world.setBlock(0, y + 2, 0, "air");

world.tick(24);
console.log("game time:", world.gameTime);
console.log("slime at (2, 2, 0):", world.getBlock(2, y, 0));
console.log("piston at (3, 2, 0):", world.getBlock(3, y, 0));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([7.2, 5.0, 7.8], [3.0, 3.4, 1.0], 45),
});
