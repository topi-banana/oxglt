// TNT duper: a sticky piston moves TNT under a note block while an observer
// circuit primes it. The primed TNT entity spawns but the TNT block stays
// behind, ready to be duplicated by the next piston pulse.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// 11 x 10 stone platform with a bricks border.
world.fill(-5, 0, -4, 5, 0, 5, Blocks.STONE);
for (let x = -5; x <= 5; x++) {
  world.setBlock(x, 0, -4, Blocks.BRICKS);
  world.setBlock(x, 0, 5, Blocks.BRICKS);
}
for (let z = -4; z <= 5; z++) {
  world.setBlock(-5, 0, z, Blocks.BRICKS);
  world.setBlock(5, 0, z, Blocks.BRICKS);
}

const y = 2;
world.setBlock(0, y, 0, "tnt");
world.setBlock(1, y, 0, "observer[facing=north]");
world.setBlock(2, y, 0, "sticky_piston[facing=west]");
world.setBlock(-2, y, 0, "piston[facing=east]");
world.setBlock(0, y + 1, 0, "note_block");
world.setBlock(-1, y + 1, 0, "observer[facing=east]");

world.setBlock(0, y - 1, 1, "stone");
world.setBlock(1, y, 1, "redstone_block");
world.setBlock(0, y, 1, "redstone_wire");
world.setBlock(-1, y, 1, "note_block");

// Activation pulse for the sticky piston.
world.setBlock(2, y, 1, "redstone_block");
world.tick(3);

console.log("primed TNT block at (-1, y, 0):", world.getBlock(-1, y, 0));
console.log("sticky piston:", world.getBlock(2, y, 0));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([6.5, 6.5, -10.5], [-0.5, y + 0.4, 0.5], 42),
});
