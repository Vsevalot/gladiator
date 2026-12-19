mod ai;
mod animation;
mod engine;
mod entity;
mod input_generator;
mod n_network;
mod serialization;

use std::env;
use std::fs::{read, File};
use std::io::{BufWriter, Write};
use std::thread;

use animation::Animation;
use engine::{Engine, InputEvent};
use entity::{Entity, ID, TICKS_PER_FRAME};
use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui, widgets};

pub const SPEED_TO_ANIMATE_WALK: f32 = 0.3;
const SEC_PER_UPDATE: f64 = 0.01;

use std::{collections::HashMap, f32::consts::PI, rc::Rc};

use crate::n_network::Network;
use crate::{
    ai::AIInputGenerator,
    animation::ProtoAnimation,
    entity::FootstepTracker,
    input_generator::{InputDecisionContext, InputGenerator},
    serialization::{MyDeserialize, MySerialize},
};

struct ProtoAnimationPack {
    gladiator_attack: ProtoAnimation,
    gladiator_walk: ProtoAnimation,
    gladiator_step_texture: Rc<Texture2D>,
    zombie: ProtoAnimation,
}

#[derive(Debug, Clone)]
struct Field {
    width: f32,
    height: f32,
}

impl MySerialize for Field {
    fn serialize(&self, buffer: &mut Vec<u8>) {
        self.width.serialize(buffer);
        self.height.serialize(buffer);
    }
}

impl MyDeserialize for Field {
    fn deserialize(buffer: &[u8], cursor: &mut usize) -> Result<Self, String> {
        Ok(Field {
            width: f32::deserialize(buffer, cursor)?,
            height: f32::deserialize(buffer, cursor)?,
        })
    }
}

fn draw_interface(hp: f32, stamina: f32, score: f32) {
    draw_rectangle(10.0, 10.0, 300.0, 100.0, GRAY);
    draw_text(format!("HP: {}", hp), 20.0, 30.0, 20.0, BLACK);
    draw_text(format!("Stamina: {}", stamina), 20.0, 45.0, 20.0, BLACK);
    draw_text(
        format!("Frame time: {}ms", get_frame_time() * 1000.0),
        20.0,
        90.0,
        20.0,
        BLACK,
    );
    draw_text(format!("FPS: {}", get_fps()), 20.0, 60.0, 20.0, BLACK);
    draw_text(format!("Score: {}", score), 20.0, 75.0, 20.0, BLACK);
}

fn draw_all(engine: &Engine, animations: &mut AnimationPack) {
    clear_background(WHITE);

    for entity in engine.get_entities() {
        let attack_animation = animations.attack_animations.get_mut(&entity.id).unwrap();
        let walk_animation = animations.walk_animations.get_mut(&entity.id).unwrap();
        let footstep_tracker = animations.footstep_trackers.get_mut(&entity.id).unwrap();
        draw_entity(
            entity,
            &engine.field,
            engine.global_tick,
            attack_animation,
            walk_animation,
            footstep_tracker,
        );
    }

    draw_interface(
        engine.gladiator.hp,
        engine.gladiator.stamina,
        engine.get_score(),
    );
}

fn draw_entity(
    entity: &Entity,
    field: &Field,
    global_tick: u32,
    attack_animation: &mut Animation,
    walk_animation: &mut Animation,
    footstep_tracker: &mut FootstepTracker,
) {
    entity.draw_status(field);
    entity.draw_hitbox(field);
    draw_steps(field, global_tick, footstep_tracker);

    if entity.is_attacking() {
        let texture_sector = attack_animation.get_frame();
        let mut frame = attack_animation.get_frame();
        frame.scale(2.0, 2.0);
        draw_texture_ex(
            attack_animation.get_texture(),
            entity.position.x - frame.h / 2.0,
            field.height - (entity.position.y + frame.h / 2.0),
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2 {
                    x: frame.h,
                    y: frame.h,
                }),
                rotation: -entity.direction_angle + PI / 2.0,
                source: Some(texture_sector),
                flip_x: false,
                flip_y: false,
                pivot: None,
            },
        );
    } else {
        let texture_sector = walk_animation.get_frame();
        let mut frame = walk_animation.get_frame();
        frame.scale(2.0, 2.0);
        draw_texture_ex(
            walk_animation.get_texture(),
            entity.position.x - frame.h / 2.0,
            field.height - (entity.position.y + frame.h / 2.0),
            WHITE,
            DrawTextureParams {
                dest_size: Some(Vec2 {
                    x: frame.h,
                    y: frame.h,
                }),
                rotation: -entity.direction_angle + PI / 2.0,
                source: Some(texture_sector),
                flip_x: false,
                flip_y: false,
                pivot: None,
            },
        );

        if entity.speed.length() < SPEED_TO_ANIMATE_WALK {
            return;
        }
    }
}

fn draw_steps(field: &Field, global_tick: u32, footstep_tracker: &mut FootstepTracker) {
    for step in footstep_tracker.footsteps.iter() {
        draw_texture_ex(
            &step.texture,
            step.position.x - step.texture.width() / 2.0,
            field.height - (step.position.y + step.texture.height() / 2.0),
            Color {
                r: (1.0),
                g: (1.0),
                b: (1.0),
                a: (1.0
                    - (global_tick.saturating_sub(step.created_at_tick)) as f32
                        / footstep_tracker.footstep_lifetime as f32)
                    - 0.5,
            },
            DrawTextureParams {
                dest_size: None,
                rotation: -step.direction_angle + PI / 2.0,
                source: None,
                flip_x: step.should_mirror,
                flip_y: false,
                pivot: None,
            },
        );
    }
}

async fn load_attack_animations() -> ProtoAnimationPack {
    let gladiator_walk_texture = Rc::new(
        load_texture("assets/textures/real/gladiator_walking.png")
            .await
            .unwrap(),
    );
    let mut walk_vec = vec![];
    for i in 0..8 {
        walk_vec.push((
            Rect::new(256.0 * (i as f32), 0.0, 256.0, 256.0),
            TICKS_PER_FRAME * 2,
        ));
    }

    let gladiator_attack_texture = Rc::new(
        load_texture("assets/textures/real/gladiator_attack.png")
            .await
            .unwrap(),
    );
    let mut attack_vec = vec![];
    for i in 0..15 {
        attack_vec.push((
            Rect::new(256.0 * (i as f32), 0.0, 256.0, 256.0),
            TICKS_PER_FRAME,
        ));
    }

    let gladiator_step_texture = Rc::new(
        load_texture("assets/textures/real/footstep_left.png")
            .await
            .unwrap(),
    );
    let mut step_vec = vec![];
    for i in 0..8 {
        step_vec.push((
            Rect::new(256.0 * (i as f32), 0.0, 256.0, 256.0),
            TICKS_PER_FRAME * 2,
        ));
    }
    let zombie_texture = Rc::new(
        load_texture("assets/textures/real/zombie_walking.png")
            .await
            .unwrap(),
    );
    let zombie_vec = vec![(Rect::new(0.0, 0.0, 256.0, 256.0), TICKS_PER_FRAME)];

    return ProtoAnimationPack {
        gladiator_walk: ProtoAnimation {
            texture: gladiator_walk_texture,
            frames: walk_vec,
        },
        gladiator_attack: ProtoAnimation {
            texture: gladiator_attack_texture,
            frames: attack_vec,
        },
        gladiator_step_texture: gladiator_step_texture,
        zombie: ProtoAnimation {
            texture: zombie_texture,
            frames: zombie_vec,
        },
    };
}

fn make_zombies() -> Vec<Entity> {
    return vec![
        Entity::make_zombie(2, Vec2 { x: 50.0, y: 50.0 }),
        Entity::make_zombie(3, Vec2 { x: 350.0, y: 150.0 }),
        Entity::make_zombie(4, Vec2 { x: 500.0, y: 300.0 }),
    ];
}

struct UserInputGenerator {}

impl InputGenerator for UserInputGenerator {
    fn get_inputs(&self, _: &InputDecisionContext) -> Vec<InputEvent> {
        let mut inputs = vec![];
        if is_key_down(KeyCode::W) {
            inputs.push(InputEvent::MoveUp);
        }
        if is_key_down(KeyCode::S) {
            inputs.push(InputEvent::MoveDown);
        }
        if is_key_down(KeyCode::A) {
            inputs.push(InputEvent::MoveLeft);
        }
        if is_key_down(KeyCode::D) {
            inputs.push(InputEvent::MoveRight);
        }
        if is_key_down(KeyCode::Left) {
            inputs.push(InputEvent::RotateLeft);
        }
        if is_key_down(KeyCode::Right) {
            inputs.push(InputEvent::RotateRight);
        }
        if is_key_pressed(KeyCode::Space) {
            inputs.push(InputEvent::Attack);
        }
        return inputs;
    }
}

struct AnimationPack {
    attack_animations: HashMap<ID, Animation>,
    walk_animations: HashMap<ID, Animation>,
    footstep_trackers: HashMap<ID, FootstepTracker>,
}

async fn init_animations(engine: &Engine) -> AnimationPack {
    let annimation_pack = load_attack_animations().await;

    let mut attack_animations = HashMap::<ID, Animation>::new();
    attack_animations.insert(
        engine.gladiator.id,
        Animation::new(annimation_pack.gladiator_attack),
    );
    let mut walk_animations = HashMap::<ID, Animation>::new();
    walk_animations.insert(
        engine.gladiator.id,
        Animation::new(annimation_pack.gladiator_walk),
    );
    let mut footstep_trackers = HashMap::<ID, FootstepTracker>::new();
    footstep_trackers.insert(
        engine.gladiator.id,
        FootstepTracker::new(annimation_pack.gladiator_step_texture.clone()),
    );

    for id in 2..5 {
        attack_animations.insert(id, Animation::new(annimation_pack.zombie.clone()));
        walk_animations.insert(id, Animation::new(annimation_pack.zombie.clone()));
        footstep_trackers.insert(
            id,
            FootstepTracker::new(annimation_pack.gladiator_step_texture.clone()),
        );
    }

    return AnimationPack {
        attack_animations,
        walk_animations,
        footstep_trackers,
    };
}

fn animations_tick(animations: &mut AnimationPack, engine: &Engine) {
    for entity in engine.get_entities() {
        if entity.is_attacking() {
            let attack_animation = animations.attack_animations.get_mut(&entity.id).unwrap();
            attack_animation.tick();
        }

        if entity.speed.length() >= SPEED_TO_ANIMATE_WALK {
            let walk_animation = animations.walk_animations.get_mut(&entity.id).unwrap();
            walk_animation.tick();
        }

        let footstep_tracker = animations.footstep_trackers.get_mut(&entity.id).unwrap();
        footstep_tracker.tick(engine.global_tick);
    }
}

enum ProgState {
    Menu,
    Play,
    Replay,
    Evolve,
}

#[macroquad::main("Gladiator")]
async fn main() {
    let replay_path = "replay.bin";
    let mut current_state = ProgState::Menu;
    let mut game_state = GameState::new().await;
    let user_ig = UserInputGenerator {};

    loop {
        match current_state {
            ProgState::Menu => {
                clear_background(WHITE);
                root_ui().group(hash!(), vec2(70.0, 100.0), |ui| {
                    ui.label(None, "Menu");

                    if ui.button(None, "Play") {
                        current_state = ProgState::Play;
                    }
                });
            }
            ProgState::Play => {
                if let Some(_) = game_state.tick(&user_ig).await {
                    game_state = GameState::new().await;
                    current_state = ProgState::Menu;
                }
            }
            ProgState::Replay => {}
            ProgState::Evolve => {}
        }
        next_frame().await;
    }
}

// #[macroquad::main("Gladiator")]
// async fn main() {
//     let args: Vec<String> = env::args().collect();
//
//     let mode = &args[1];
//     let replay_path = "replay.bin";
//     match mode.as_str() {
//         "replay" => {
//             main_replay(replay_path).await;
//         }
//         "play" => {
//             main_play(replay_path, UserInputGenerator {}).await;
//         }
//         "ai" => {
//             main_play(
//                 replay_path,
//                 AIInputGenerator {
//                     network: Network::new_default_random(),
//                 },
//             )
//             .await;
//         }
//         "evolve" => {
//             main_evolve(10, 5, 0.2, replay_path).await;
//         }
//         _ => panic!("Unknown option."),
//     }
// }
//

async fn main_replay(replay_path: &str) {
    let field = Field {
        width: screen_width(),
        height: screen_height(),
    };

    let mut engine = Engine::new(
        Entity::make_gladiator(Vec2 { x: 50.0, y: 50.0 }),
        make_zombies(),
        field.clone(),
    );

    let mut animations = init_animations(&engine).await;

    let mut entities_positions = HashMap::<u32, Vec2>::new();
    for entity in engine.get_entities() {
        entities_positions.insert(entity.id, entity.position);
    }

    let mut previous = macroquad::time::get_time();
    let mut lag = 0.0;

    let replay: Vec<u8> = read(replay_path).unwrap();
    let mut cursor: usize = 0;

    loop {
        let current = macroquad::time::get_time();
        let elapsed = current - previous;
        previous = current;
        lag += elapsed;

        if is_key_down(KeyCode::Q) {
            break;
        }

        while lag >= SEC_PER_UPDATE {
            engine = Engine::deserialize(&replay, &mut cursor).unwrap();
            animations_tick(&mut animations, &engine);

            lag -= SEC_PER_UPDATE;
        }
        if engine.game_ended {
            break;
        }

        // Drawing
        draw_all(&engine, &mut animations);

        for (id, previous_position) in entities_positions.iter_mut() {
            let footstep_tracker = animations.footstep_trackers.get_mut(id).unwrap(); // TODO: unite
                                                                                      // footstep_tracker and previous_position?
            let entity = engine.get_entity(*id);

            if let Some(ref e) = entity {
                let distance_travelled = (e.position - *previous_position).length();
                footstep_tracker.add_movement(distance_travelled, e.position, e.direction_angle);
                *previous_position = e.position;
            }
        }

        next_frame().await
    }
}

struct PlayResult {
    score: f32,
}

struct GameState {
    field: Field,
    engine: Engine,
    animations: AnimationPack,
    entities_positions: HashMap<u32, Vec2>,
    replay: Vec<u8>,

    t_lag: f64,
    t_previous: f64,
}

impl GameState {
    async fn new() -> Self {
        let field = Field {
            width: screen_width(),
            height: screen_height(),
        };
        let engine = Engine::new(
            Entity::make_gladiator(Vec2 { x: 250.0, y: 200.0 }),
            make_zombies(),
            field.clone(),
        );
        let animations = init_animations(&engine).await;

        let mut entities_positions = HashMap::<u32, Vec2>::new();
        for entity in engine.get_entities() {
            entities_positions.insert(entity.id, entity.position);
        }

        return Self {
            field: field,
            engine: engine,
            animations: animations,
            entities_positions: entities_positions,
            replay: Vec::<u8>::new(),

            t_lag: 0.0,
            t_previous: 0.0,
        };
    }
    async fn tick<I: InputGenerator>(&mut self, input_generator: &I) -> Option<PlayResult> {
        if self.t_previous == 0.0 {
            self.t_previous = macroquad::time::get_time();
        }
        let t_current = macroquad::time::get_time();
        let t_elapsed = t_current - self.t_previous;
        self.t_previous = t_current;
        self.t_lag += t_elapsed;

        if is_key_down(KeyCode::R) {
            self.engine = Engine::new(
                Entity::make_gladiator(Vec2 { x: 250.0, y: 200.0 }),
                make_zombies(),
                self.field.clone(),
            );
            self.animations = init_animations(&self.engine).await;
        }
        if is_key_down(KeyCode::Q) {
            return Some(PlayResult {
                score: self.engine.get_score(),
            });
        }

        let inputs = input_generator.get_inputs(&InputDecisionContext {
            hp: self.engine.gladiator.hp,
            stamina: self.engine.gladiator.stamina,
            speed: self.engine.gladiator.speed,
            direction_angle: self.engine.gladiator.direction_angle,
            position: self.engine.gladiator.position,
            closest_enemy_positions: self.engine.get_closest_zombies(10),
        });

        while self.t_lag >= SEC_PER_UPDATE {
            self.engine.process_inputs(&inputs);
            self.engine.tick();
            self.engine.serialize(&mut self.replay);

            animations_tick(&mut self.animations, &self.engine);

            self.t_lag -= SEC_PER_UPDATE;
        }

        if self.engine.game_ended {
            return Some(PlayResult {
                score: self.engine.get_score(),
            });
        }

        // Drawing
        draw_all(&self.engine, &mut self.animations);

        if root_ui().button(Some(vec2(20.0, 60.0)), "Main Menu") {
            return Some(PlayResult {
                score: self.engine.get_score(),
            });
        }

        for (id, previous_position) in self.entities_positions.iter_mut() {
            let footstep_tracker = self.animations.footstep_trackers.get_mut(id).unwrap(); // TODO: unite
                                                                                           // footstep_tracker and previous_position?
            let entity = self.engine.get_entity(*id);

            if let Some(ref e) = entity {
                let distance_travelled = (e.position - *previous_position).length();
                footstep_tracker.add_movement(distance_travelled, e.position, e.direction_angle);
                *previous_position = e.position;
            }
        }

        return None;
    }
}

fn play(network: Network, field: Field) -> f32 {
    let mut engine = Engine::new(
        Entity::make_gladiator(Vec2 { x: 250.0, y: 200.0 }),
        make_zombies(),
        field.clone(),
    );
    let input_generator = AIInputGenerator { network };

    while !engine.game_ended && engine.global_tick < 3000 {
        let inputs = input_generator.get_inputs(&InputDecisionContext {
            hp: engine.gladiator.hp,
            stamina: engine.gladiator.stamina,
            speed: engine.gladiator.speed,
            direction_angle: engine.gladiator.direction_angle,
            position: engine.gladiator.position,
            closest_enemy_positions: engine.get_closest_zombies(10),
        });
        engine.process_inputs(&inputs);
        engine.tick();
    }
    return engine.get_score();
}

async fn main_evolve(top_n: usize, children_n: usize, power: f32, replay_path: &str) {
    let mut rounds = 0;
    let mut best_score = -1000000.0;
    println!("Starting for {:?}", top_n * children_n);
    let mut networks = Vec::<Network>::new();
    for _ in 0..top_n * children_n {
        networks.push(Network::new_default_random());
    }

    let field = Field {
        width: screen_width(),
        height: screen_height(),
    };

    let mut de_best = networks[0];

    while rounds < 15 {
        let mut threads = Vec::new();
        for i in 0..networks.len() {
            let n_c = networks[i].clone();
            let f_c = field.clone();

            let th = thread::Builder::new()
                .name(format!("thread{:}", i))
                .spawn(move || {
                    return play(n_c, f_c);
                })
                .unwrap();
            threads.push(th);
        }

        let mut scores = Vec::<f32>::new();

        for t in threads {
            let r = t.join();
            scores.push(r.unwrap());
        }

        let mut score_indexes: Vec<usize> = (0..scores.len()).collect();
        score_indexes.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));

        let mut children_networks = Vec::<Network>::new();
        for i in 0..top_n {
            for _ in 0..children_n {
                children_networks.push(networks[score_indexes[i]].mutate(power));
            }
        }
        if scores[score_indexes[0]] > best_score {
            de_best = networks[score_indexes[0]];
            best_score = scores[score_indexes[0]];
        }
        networks = children_networks;

        println!(
            "Round {:?} best score of generation: {:?} \n\n",
            rounds, scores[score_indexes[0]]
        );
        rounds += 1;
    }

    // main_play(replay_path, AIInputGenerator { network: de_best }).await;
}
