//! `Item.getPlayerPOVHitResult`'s `SOURCE_ONLY` ray clips a waterlogged block's fluid shape
//! along with its outline (`BlockGetter.clip`), so an empty bucket aimed through the gap of
//! a fence or bars takes the water in that block.
use super::*;
use crate::game::game_tests::tests::server_game;
use horizon_client::chunk::Chunk;
use horizon_client::motion::PlayerMotion;
use horizon_core::geometry::Vec3;
use horizon_core::position::ChunkPos;

fn game<'a>(resources: &'a mut Option<std::sync::Arc<crate::game::Resources>>) -> Game<'a> {
    let mut game = server_game(resources);
    game.build_registries();
    game.world
        .chunks
        .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));
    game.block_ticks
        .add_empty_chunk(ChunkPos::new(0, 0))
        .unwrap();
    game.selected = 0;
    game.set_mode_id(0);
    game
}

fn set(game: &mut Game<'_>, pos: [i32; 3], block: &str, waterlogged: bool) {
    let registry = &game.pack.assets.registry;
    let default = registry.default_state(block).unwrap();
    let mut state = registry.state(default).unwrap().clone();
    if waterlogged {
        state.properties.insert("waterlogged".into(), "true".into());
    }
    let state = registry.resolve(&state).unwrap();
    game.world.set(pos[0], pos[1], pos[2], state).unwrap();
}

fn stand(game: &mut Game<'_>, at: [f64; 3], pitch: f32) {
    let at = Vec3::new(at[0], at[1], at[2]);
    game.player = Some(PlayerMotion::new(game.motion, at).unwrap());
    (game.yaw, game.pitch) = (0.0, pitch);
}

#[test]
#[ignore = "daily"]
fn a_bucket_takes_the_water_in_the_gap_of_a_waterlogged_block() {
    let mut resources = None;
    let mut game = game(&mut resources);
    let (top, under) = ([8, 100, 8], [8, 99, 8]);
    // The block looked down on, where in it, and which cell gives its water.
    for (block, waterlogged, x, from) in [
        ("minecraft:iron_bars", true, 8.2, top),
        ("minecraft:oak_fence", true, 8.2, top),
        // On the post itself, as before.
        ("minecraft:oak_fence", true, 8.5, top),
        // Dry ones let the ray through to the source under them.
        ("minecraft:iron_bars", false, 8.2, under),
        ("minecraft:oak_fence", false, 8.2, under),
    ] {
        set(&mut game, top, block, waterlogged);
        set(&mut game, under, "minecraft:water", false);
        stand(&mut game, [x, 101.0, 8.2], 90.0);
        if x == 8.5 {
            stand(&mut game, [x, 101.0, 8.5], 90.0);
        }
        let bucket = ItemStack::new("minecraft:bucket", 1);
        game.inventory[0] = Some(bucket.clone());
        let case = format!("{block} at {x}, waterlogged: {waterlogged}");
        assert_eq!(game.bucket_hit().map(|h| h.pos), Some(from), "{case}");
        game.use_tool(&bucket, true).unwrap();
        let held = game.held().map(|s| &*s.item);
        assert_eq!(held, Some("minecraft:water_bucket"), "{case}");
        let facts = game.res.facts();
        let wet = |p: [i32; 3]| facts.get(game.world.block(p[0], p[1], p[2])).fluid != Fluid::None;
        assert_eq!(wet(top), waterlogged && from != top, "{case}");
        assert_eq!(wet(under), from != under, "{case}");
        assert_eq!(&*game.block_name(top), block, "{case}: it stays");
    }
}

/// `FlowingFluid.getShape`: the water in it is 8/9 tall, the whole block under more water.
#[test]
#[ignore = "daily"]
fn the_ray_passes_over_the_water_in_a_waterlogged_block() {
    let mut resources = None;
    let mut game = game(&mut resources);
    let (bars, behind) = ([8, 100, 9], [8, 100, 10]);
    set(&mut game, bars, "minecraft:iron_bars", true);
    set(&mut game, behind, "minecraft:stone", false);
    // Level with the bars' cell, at `height` in it, looking south past the post.
    let eyes = |game: &mut Game<'_>, height: f64| {
        stand(game, [8.2, 100.0, 8.5], 0.0);
        let eye = game.aim().unwrap().0[1];
        stand(game, [8.2, 200.0 + height - eye, 8.5], 0.0);
    };
    eyes(&mut game, 0.8);
    assert_eq!(game.bucket_hit().map(|h| h.pos), Some(bars), "in the water");
    eyes(&mut game, 0.95);
    let hit = game.bucket_hit().map(|h| h.pos);
    assert_eq!(hit, Some(behind), "over the water");
    set(&mut game, [8, 101, 9], "minecraft:water", false);
    let hit = game.bucket_hit().map(|h| h.pos);
    assert_eq!(hit, Some(bars), "under more water");
}
