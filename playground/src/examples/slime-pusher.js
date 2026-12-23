// Slime & honey pusher.
//
// The piston rigs sit at y = 2, leaving a one-block air gap above the floor:
// slime and honey blocks stick to every adjacent movable block, including the
// floor, so they need to float free to be pushed.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// 14 x 9 platform at y = 0 with a bricks border.
world.fill(-2, 0, -4, 11, 0, 4, Blocks.STONE);
for (let x = -2; x <= 11; x++) {
  world.setBlock(x, 0, -4, Blocks.BRICKS);
  world.setBlock(x, 0, 4, Blocks.BRICKS);
}
for (let z = -4; z <= 4; z++) {
  world.setBlock(-2, 0, z, Blocks.BRICKS);
  world.setBlock(11, 0, z, Blocks.BRICKS);
}

// Left: sticky piston pushes slime blocks with an observer on top.
world.setBlock(1, 2, 0, "sticky_piston[facing=east]");
world.setBlock(2, 2, 0, "slime_block");
world.setBlock(3, 2, 0, "slime_block");
world.setBlock(3, 3, 0, "observer[facing=up]");
world.setBlock(0, 2, 0, "redstone_block");

// Right: sticky piston pushes honey blocks with a bricks block on top.
world.setBlock(8, 2, 0, "sticky_piston[facing=west]");
world.setBlock(7, 2, 0, "honey_block");
world.setBlock(6, 2, 0, "honey_block");
world.setBlock(6, 3, 0, "bricks");
world.setBlock(9, 2, 0, "redstone_block");

// Both pistons are done extending by tick 12.
world.tick(12);
console.log("slime now at x=4:", world.getBlock(4, 2, 0));
console.log("honey now at x=5:", world.getBlock(5, 2, 0));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([11.5, 7.0, 12.5], [4.0, 2.0, 0], 45),
});
