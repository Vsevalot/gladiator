mod ai;
mod animation;
mod engine;
mod entity;
mod input_generator;
mod n_network;
mod serialization;

use std::fs::{read, File};
use std::io::{BufWriter, Write};
use std::thread;

use animation::Animation;
use engine::{Engine, InputEvent};
use entity::{Entity, ID, TICKS_PER_FRAME};
use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui};

pub const SPEED_TO_ANIMATE_WALK: f32 = 0.3;
const SEC_PER_UPDATE: Duration = Duration::from_millis(10);

use std::time::{Duration, SystemTime};
use std::{collections::HashMap, f32::consts::PI, rc::Rc};

use crate::n_network::Network;
use crate::{
    ai::AIInputGenerator,
    animation::ProtoAnimation,
    entity::FootstepTracker,
    input_generator::{InputDecisionContext, InputGenerator},
    serialization::{MyDeserialize, MySerialize},
};

#[derive(Clone)]
struct ProtoAnimationPack {
    gladiator_attack: ProtoAnimation,
    gladiator_walk: ProtoAnimation,
    step_texture: Rc<Texture2D>,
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

async fn load_proto_animation_pack() -> ProtoAnimationPack {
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
        step_texture: gladiator_step_texture,
        zombie: ProtoAnimation {
            texture: zombie_texture,
            frames: zombie_vec,
        },
    };
}

fn make_gladiator() -> Entity {
    return Entity::make_gladiator(Vec2 { x: 250.0, y: 200.0 });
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

fn init_animations(engine: &Engine, proto_animation_pack: &ProtoAnimationPack) -> AnimationPack {
    let mut attack_animations = HashMap::<ID, Animation>::new();
    attack_animations.insert(
        engine.gladiator.id,
        Animation::new(proto_animation_pack.gladiator_attack.clone()),
    );
    let mut walk_animations = HashMap::<ID, Animation>::new();
    walk_animations.insert(
        engine.gladiator.id,
        Animation::new(proto_animation_pack.gladiator_walk.clone()),
    );
    let mut footstep_trackers = HashMap::<ID, FootstepTracker>::new();
    footstep_trackers.insert(
        engine.gladiator.id,
        FootstepTracker::new(proto_animation_pack.step_texture.clone()),
    );

    for z in engine.zombies.iter() {
        let id = z.id;
        attack_animations.insert(id, Animation::new(proto_animation_pack.zombie.clone()));
        walk_animations.insert(id, Animation::new(proto_animation_pack.zombie.clone()));
        footstep_trackers.insert(
            id,
            FootstepTracker::new(proto_animation_pack.step_texture.clone()),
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

    let mut current_prog_state = ProgState::Menu;
    let mut training_room_state = TrainingRoomState::new();

    let field = Field {
        width: screen_width(),
        height: screen_height(),
    };
    let proto_ap = load_proto_animation_pack().await;

    // todo: this is tmp
    let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
    let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);
    let mut game_state = GameSession::new(engine, UserInputGenerator {}, ac, Replay::None);

    loop {
        match current_prog_state {
            ProgState::Menu => {
                clear_background(WHITE);
                root_ui().group(hash!(), vec2(270.0, 100.0), |ui| {
                    ui.label(None, "Menu");

                    if ui.button(None, "Play") {
                        let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
                        let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);
                        game_state = GameSession::new(
                            engine,
                            UserInputGenerator {},
                            ac,
                            Replay::RecordTo(Vec::<u8>::new()),
                        );
                        current_prog_state = ProgState::Play;
                    }
                    if ui.button(None, "Replay") {
                        let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
                        let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);

                        let replay_buffer = read(replay_path).unwrap();
                        game_state = GameSession::new(
                            engine,
                            UserInputGenerator {},
                            ac,
                            Replay::ReplayFrom((replay_buffer, 0)),
                        );
                        current_prog_state = ProgState::Replay;
                    }
                });
            }
            ProgState::Play => {
                if is_key_down(KeyCode::R) {
                    game_state.reset();
                }
                if is_key_down(KeyCode::Q) {
                    current_prog_state = ProgState::Menu;
                    game_state.replay.try_save(replay_path);
                    continue;
                }
                if root_ui().button(Some(vec2(520.0, 60.0)), "Main Menu") {
                    current_prog_state = ProgState::Menu;
                    game_state.replay.try_save(replay_path);
                    continue;
                }
                if let Some(_) = game_state.tick() {
                    current_prog_state = ProgState::Menu;
                    game_state.replay.try_save(replay_path);
                }
            }
            ProgState::Replay => {
                if is_key_down(KeyCode::Q) {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                if root_ui().button(Some(vec2(520.0, 60.0)), "Main Menu") {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                if let Some(_) = game_state.tick() {
                    current_prog_state = ProgState::Menu;
                }
            }
            ProgState::Evolve => {
                if is_key_down(KeyCode::Q) {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                if root_ui().button(Some(vec2(520.0, 60.0)), "Main Menu") {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                training_room_state.tick().await;
            }
        }
        next_frame().await;
    }
}

struct TrainingRoomState {}
impl TrainingRoomState {
    fn new() -> Self {
        return Self {};
    }
    async fn tick(&mut self) {
        main_evolve(10, 5, 0.2).await;
        todo!();
    }
}

trait AnimantionComponent {
    fn tick(&mut self, engine: &Engine);
    fn draw(&mut self, engine: &Engine);
    fn reset(&mut self, engine: &Engine);
}

struct RealAnimantionComponent {
    proto_animation_pack: ProtoAnimationPack,
    animations: AnimationPack,
    entities_positions: HashMap<u32, Vec2>,
}

impl RealAnimantionComponent {
    fn new(proto_animation_pack: ProtoAnimationPack, engine: &Engine) -> Self {
        let animations = init_animations(&engine, &proto_animation_pack);
        let mut entities_positions = HashMap::<u32, Vec2>::new();
        for entity in engine.get_entities() {
            entities_positions.insert(entity.id, entity.position);
        }
        return Self {
            proto_animation_pack: proto_animation_pack,
            animations: animations,
            entities_positions: entities_positions,
        };
    }
}

impl AnimantionComponent for RealAnimantionComponent {
    fn tick(&mut self, engine: &Engine) {
        animations_tick(&mut self.animations, engine);
    }

    fn draw(&mut self, engine: &Engine) {
        draw_all(engine, &mut self.animations);

        for (id, previous_position) in self.entities_positions.iter_mut() {
            let footstep_tracker = self.animations.footstep_trackers.get_mut(id).unwrap();
            let entity = engine.get_entity(*id);

            if let Some(ref e) = entity {
                let distance_travelled = (e.position - *previous_position).length();
                footstep_tracker.add_movement(distance_travelled, e.position, e.direction_angle);
                *previous_position = e.position;
            }
        }
    }
    fn reset(&mut self, engine: &Engine) {
        self.animations = init_animations(engine, &self.proto_animation_pack);
    }
}

struct EmptyAnimationComponent {}
impl AnimantionComponent for EmptyAnimationComponent {
    fn tick(&mut self, _: &Engine) {}
    fn draw(&mut self, _: &Engine) {}
    fn reset(&mut self, _: &Engine) {}
}

struct PlayResult {
    score: f32,
}

enum Replay {
    RecordTo(Vec<u8>),            // just holding buffer here for now
    ReplayFrom((Vec<u8>, usize)), // buffer and cursor
    None,
}

impl Replay {
    fn reset(&mut self) {
        match self {
            Replay::RecordTo(ref mut buff) => *buff = Vec::new(),
            Replay::ReplayFrom((_, ref mut cursor)) => *cursor = 0,
            Replay::None => {}
        }
    }
    fn try_save(&self, path: &str) {
        if let Replay::RecordTo(ref buffer) = self {
            let file = File::create(path).unwrap();
            let mut writer = BufWriter::new(file);
            writer.write_all(buffer).unwrap();
            writer.flush().unwrap();
            info!("Wrote {:} bytes to replay file {:}", buffer.len(), path);
        }
    }
}

struct GameSession<I: InputGenerator, A: AnimantionComponent> {
    engine: Engine,
    input_generator: I,
    replay: Replay,
    animation_component: A,
    t_lag: Duration,
    t_previous: Option<SystemTime>,
}

impl<I: InputGenerator, A: AnimantionComponent> GameSession<I, A> {
    fn new(engine: Engine, input_generator: I, animation_component: A, replay: Replay) -> Self {
        return Self {
            engine: engine,
            input_generator: input_generator,
            animation_component: animation_component,
            replay,
            t_lag: Duration::new(0, 0),
            t_previous: None,
        };
    }

    fn reset(&mut self) {
        self.engine = Engine::new(make_gladiator(), make_zombies(), self.engine.field.clone());
        self.replay.reset();
        self.animation_component.reset(&self.engine);
    }

    fn tick(&mut self) -> Option<PlayResult> {
        let t_current = SystemTime::now();
        let mut t_elapsed = Duration::new(0, 0);
        if let Some(t_prev) = self.t_previous {
            t_elapsed = t_current.duration_since(t_prev).unwrap_or_default();
        }
        self.t_previous = Some(t_current);
        self.t_lag += t_elapsed;

        let inputs = self.input_generator.get_inputs(&InputDecisionContext {
            hp: self.engine.gladiator.hp,
            stamina: self.engine.gladiator.stamina,
            speed: self.engine.gladiator.speed,
            direction_angle: self.engine.gladiator.direction_angle,
            position: self.engine.gladiator.position,
            closest_enemy_positions: self.engine.get_closest_zombies(10),
        });

        while self.t_lag >= SEC_PER_UPDATE {
            match self.replay {
                Replay::None => {
                    self.engine.process_inputs(&inputs);
                    self.engine.tick();
                }
                Replay::RecordTo(ref mut buff) => {
                    self.engine.process_inputs(&inputs);
                    self.engine.tick();
                    self.engine.serialize(buff);
                }
                Replay::ReplayFrom((ref buff, ref mut cursor)) => {
                    self.engine = Engine::deserialize(&buff, cursor).unwrap();
                }
            }

            self.animation_component.tick(&self.engine);
            self.t_lag -= SEC_PER_UPDATE;
        }

        self.animation_component.draw(&self.engine);

        if self.engine.game_ended {
            return Some(PlayResult {
                score: self.engine.get_score(),
            });
        }

        return None;
    }
    fn run_until_complete(&mut self) -> PlayResult {
        loop {
            if let Some(res) = self.tick() {
                return res;
            }
        }
    }
}

// TODO: move to training room state tick
// main thread will draw histograms and other graphics, while
// compositor thread will spawn worker threads running simulations
async fn main_evolve(top_n: usize, children_n: usize, power: f32) {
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
                    let mut game_state = GameSession::new(
                        Engine::new(make_gladiator(), make_zombies(), f_c),
                        AIInputGenerator { network: n_c },
                        EmptyAnimationComponent {},
                        Replay::None,
                    );
                    return game_state.run_until_complete();
                })
                .unwrap();
            threads.push(th);
        }

        let mut scores = Vec::<f32>::new();

        for t in threads {
            let r = t.join();
            scores.push(r.unwrap().score);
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
}
