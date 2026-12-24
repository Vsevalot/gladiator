mod ai;
mod animation;
mod engine;
mod entity;
mod input_generator;
mod n_network;
mod serialization;

use std::collections::VecDeque;
use std::fs::{read, File};
use std::io::{BufWriter, Write};
use std::sync::mpsc::{self};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use ::rand::random_range;
use engine::{Engine, InputEvent};
use entity::Entity;
use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui, Skin};

const TIME_PER_UPDATE: Duration = Duration::from_millis(10);
const LAST_RENDERED_ROUNDS: usize = 50;

use std::collections::HashMap;
use std::time::{Duration, SystemTime};

use crate::animation::{
    animations_tick, init_animations, load_proto_animation_pack, AnimationPack, ProtoAnimationPack,
};
use crate::n_network::Network;
use crate::{
    ai::AIInputGenerator,
    animation::draw_all,
    input_generator::{InputDecisionContext, InputGenerator},
    serialization::{MyDeserialize, MySerialize},
};

const FIELD_W: f32 = 1600.0;
const FIELD_H: f32 = 800.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "Gladiator AI brbrbr".to_owned(),
        window_width: FIELD_W as i32,
        window_height: FIELD_H as i32,
        window_resizable: false, // optional: prevent the user from resizing
        ..Default::default()
    }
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

fn make_gladiator() -> Entity {
    return Entity::make_gladiator(Vec2 { x: 250.0, y: 200.0 });
    // return Entity::make_gladiator(Vec2 {
    //     x: random_range(10.0..1000.0),
    //     y: random_range(10.0..600.0),
    // });
}

fn make_zombies() -> Vec<Entity> {
    return vec![
        Entity::make_zombie(
            2,
            Vec2 {
                x: random_range(10.0..1000.0),
                y: random_range(10.0..600.0),
            },
        ),
        Entity::make_zombie(
            3,
            Vec2 {
                x: random_range(10.0..1000.0),
                y: random_range(10.0..600.0),
            },
        ),
        Entity::make_zombie(
            4,
            Vec2 {
                x: random_range(10.0..1000.0),
                y: random_range(10.0..600.0),
            },
        ),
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

enum ProgState {
    Menu,
    Play,
    Replay,
    TrainingRoom,
}

#[macroquad::main(window_conf)]
async fn main() {
    let button_style = root_ui()
        .style_builder()
        .text_color(BLACK)
        .font_size(24)
        //.color(GRAY)
        .color_hovered(GREEN)
        .build();

    let skin = Skin {
        button_style,
        ..root_ui().default_skin()
    };

    let replay_path = "replay.bin";

    let mut current_prog_state = ProgState::Menu;
    let mut training_room_state = TrainingRoomState::new();

    let field = Field {
        width: FIELD_W,
        height: FIELD_H,
    };
    let proto_ap = load_proto_animation_pack().await;

    // todo: this is tmp
    let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
    let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);
    let mut game_state: Box<dyn GameSessionT> = Box::new(GameSession::new(
        engine,
        UserInputGenerator {},
        ac,
        Replay::None,
        BoundTickLimiter::new(),
        None,
    ));

    loop {
        root_ui().push_skin(&skin);
        match current_prog_state {
            ProgState::Menu => {
                clear_background(WHITE);
                root_ui().window(hash!(), vec2(10.0, 10.0), vec2(270.0, 200.0), |ui| {
                    if ui.button(None, "Play") {
                        let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
                        let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);
                        game_state = Box::new(GameSession::new(
                            engine,
                            UserInputGenerator {},
                            ac,
                            Replay::RecordTo(Vec::<u8>::new()),
                            BoundTickLimiter::new(),
                            None,
                        ));
                        current_prog_state = ProgState::Play;
                    }
                    if ui.button(None, "Replay") {
                        let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
                        let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);

                        let replay_buffer = read(replay_path).unwrap();
                        game_state = Box::new(GameSession::new(
                            engine,
                            UserInputGenerator {},
                            ac,
                            Replay::ReplayFrom((replay_buffer, 0)),
                            BoundTickLimiter::new(),
                            None,
                        ));
                        current_prog_state = ProgState::Replay;
                    }
                    if ui.button(None, "Training room") {
                        current_prog_state = ProgState::TrainingRoom;
                    }
                    if ui.button(None, "Play AI") {
                        let engine = Engine::new(make_gladiator(), make_zombies(), field.clone());
                        let ac = RealAnimantionComponent::new(proto_ap.clone(), &engine);
                        game_state = Box::new(GameSession::new(
                            engine,
                            AIInputGenerator {
                                network: training_room_state.get_best_network(),
                            },
                            ac,
                            Replay::None,
                            BoundTickLimiter::new(),
                            None,
                        ));
                        current_prog_state = ProgState::Play;
                    }
                });
            }
            ProgState::Play => {
                if is_key_down(KeyCode::R) {
                    game_state.reset();
                }
                if is_key_down(KeyCode::Q) {
                    current_prog_state = ProgState::Menu;
                    game_state.try_save_replay(replay_path);
                    continue;
                }
                if root_ui().button(Some(vec2(320.0, 10.0)), "Main Menu") {
                    current_prog_state = ProgState::Menu;
                    game_state.try_save_replay(replay_path);
                    continue;
                }
                if let Some(_) = game_state.tick() {
                    current_prog_state = ProgState::Menu;
                    game_state.try_save_replay(replay_path);
                }
            }
            ProgState::Replay => {
                if is_key_down(KeyCode::Q) {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                if root_ui().button(Some(vec2(320.0, 10.0)), "Main Menu") {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                if let Some(_) = game_state.tick() {
                    current_prog_state = ProgState::Menu;
                }
            }
            ProgState::TrainingRoom => {
                if is_key_down(KeyCode::Q) {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                if root_ui().button(Some(vec2(320.0, 10.0)), "Main Menu") {
                    current_prog_state = ProgState::Menu;
                    continue;
                }
                training_room_state.tick();
            }
        }
        root_ui().pop_skin();
        next_frame().await;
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

trait TickLimiter {
    fn on_tick_start(&mut self);
    fn should_tick(&mut self) -> bool;
}

struct BoundTickLimiter {
    t_lag: Duration,
    t_previous: Option<SystemTime>,
}
impl BoundTickLimiter {
    fn new() -> Self {
        return Self {
            t_lag: Duration::new(0, 0),
            t_previous: None,
        };
    }
}
impl TickLimiter for BoundTickLimiter {
    fn on_tick_start(&mut self) {
        let t_current = SystemTime::now();
        let mut t_elapsed = Duration::new(0, 0);
        if let Some(t_prev) = self.t_previous {
            t_elapsed = t_current.duration_since(t_prev).unwrap_or_default();
        }
        self.t_previous = Some(t_current);
        self.t_lag += t_elapsed;
    }
    fn should_tick(&mut self) -> bool {
        let ret = self.t_lag >= TIME_PER_UPDATE;
        if ret {
            self.t_lag -= TIME_PER_UPDATE;
        }
        return ret;
    }
}

struct TrainingTickLimiter {
    should_tick_: bool,
}
impl TrainingTickLimiter {
    fn new() -> Self {
        return Self {
            should_tick_: false,
        };
    }
}
impl TickLimiter for TrainingTickLimiter {
    fn on_tick_start(&mut self) {
        self.should_tick_ = true;
    }
    fn should_tick(&mut self) -> bool {
        let res = self.should_tick_;
        self.should_tick_ = false;
        return res;
    }
}

trait GameSessionT {
    fn reset(&mut self);
    fn tick(&mut self) -> Option<PlayResult>;
    fn run_until_complete(&mut self) -> PlayResult;
    fn try_save_replay(&self, path: &str);
}

struct GameSession<I, A, T>
where
    I: InputGenerator,
    A: AnimantionComponent,
    T: TickLimiter,
{
    engine: Engine,
    input_generator: I,
    replay: Replay,
    animation_component: A,
    tick_limiter: T,

    max_ticks: Option<u32>,
}

impl<I, A, T> GameSession<I, A, T>
where
    I: InputGenerator,
    A: AnimantionComponent,
    T: TickLimiter,
{
    fn new(
        engine: Engine,
        input_generator: I,
        animation_component: A,
        replay: Replay,
        tick_limiter: T,
        max_ticks: Option<u32>,
    ) -> Self {
        return Self {
            engine: engine,
            input_generator: input_generator,
            animation_component: animation_component,
            replay,
            tick_limiter,
            max_ticks,
        };
    }
}

impl<I, A, T> GameSessionT for GameSession<I, A, T>
where
    I: InputGenerator,
    A: AnimantionComponent,
    T: TickLimiter,
{
    fn reset(&mut self) {
        self.engine = Engine::new(make_gladiator(), make_zombies(), self.engine.field.clone());
        self.replay.reset();
        self.animation_component.reset(&self.engine);
    }

    fn tick(&mut self) -> Option<PlayResult> {
        self.tick_limiter.on_tick_start();

        let inputs = self.input_generator.get_inputs(&InputDecisionContext {
            hp: self.engine.gladiator.hp,
            stamina: self.engine.gladiator.stamina,
            speed: self.engine.gladiator.speed,
            direction_angle: self.engine.gladiator.direction_angle,
            position: self.engine.gladiator.position,
            closest_enemy_positions: self.engine.get_closest_zombies(10),
        });

        while self.tick_limiter.should_tick() {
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
                    if let Ok(eng) = Engine::deserialize(buff, cursor) {
                        self.engine = eng;
                    } else {
                        self.engine.end_game();
                    }
                }
            }

            self.animation_component.tick(&self.engine);

            if let Some(max_ticks) = self.max_ticks {
                if self.engine.global_tick > max_ticks {
                    self.engine.end_game();
                }
            }

            if self.engine.game_ended {
                return Some(PlayResult {
                    score: self.engine.get_score(),
                });
            }
        }

        self.animation_component.draw(&self.engine);

        return None;
    }

    fn try_save_replay(&self, path: &str) {
        self.replay.try_save(path);
    }
    fn run_until_complete(&mut self) -> PlayResult {
        loop {
            if let Some(res) = self.tick() {
                return res;
            }
        }
    }
}

struct TrainingSession {
    thread_handle: Option<JoinHandle<()>>,
    networks: Arc<Mutex<Vec<Network>>>,
    tx_stop: Option<Sender<bool>>,
}
impl TrainingSession {
    fn new() -> Self {
        let mut networks = Vec::new();
        for _ in 0..5 {
            networks.push(Network::new_default_random());
        }
        return Self {
            thread_handle: None,
            networks: Arc::new(Mutex::new(networks)),
            tx_stop: None,
        };
    }
    fn is_active(&self) -> bool {
        return self.thread_handle.is_some();
    }
    fn get_best_network(&self) -> Network {
        return self.networks.lock().unwrap()[0].clone();
    }
    fn start(&mut self, round_state_tx: Sender<TrainingRoundState>) {
        let (tx, rx): (Sender<bool>, Receiver<bool>) = mpsc::channel();
        self.tx_stop = Some(tx);
        let nets_clone = Arc::clone(&self.networks);
        self.thread_handle = Some(thread::spawn(move || {
            training_session_main_thread(nets_clone, 10, 0.2, round_state_tx, rx);
        }));
    }
    fn stop(&mut self) {
        if let Some(ref tx) = self.tx_stop {
            tx.send(true).unwrap();
        }
    }
}
struct TrainingRoundState {
    pub round: usize,
    pub top_scores: Vec<f32>,
}

struct TrainingRoomState {
    active_training_session: TrainingSession,
    tx: Sender<TrainingRoundState>,
    rx: Receiver<TrainingRoundState>,
    last_rounds: VecDeque<TrainingRoundState>,
}
impl TrainingRoomState {
    fn new() -> Self {
        let (tx, rx): (Sender<TrainingRoundState>, Receiver<TrainingRoundState>) = mpsc::channel();

        return Self {
            active_training_session: TrainingSession::new(),
            tx: tx,
            rx: rx,
            last_rounds: VecDeque::with_capacity(50),
        };
    }
    fn get_best_network(&self) -> Network {
        return self.active_training_session.get_best_network();
    }
    fn tick(&mut self) {
        clear_background(WHITE);

        if root_ui().button(Some(vec2(320.0, 150.0)), "Start training") {
            self.active_training_session.start(self.tx.clone());
        }

        if root_ui().button(Some(vec2(320.0, 185.0)), "Pause training") {
            self.active_training_session.stop();
        }

        loop {
            let res = self.rx.try_recv();
            match res {
                Ok(v) => self.last_rounds.push_back(v),
                Err(_) => break,
            }
        }
        if self.last_rounds.len() > LAST_RENDERED_ROUNDS {
            self.last_rounds.retain_back(LAST_RENDERED_ROUNDS);
        }

        let mut round = 1;
        if self.last_rounds.len() > 0 {
            round = self.last_rounds[self.last_rounds.len() - 1].round;
        }

        draw_rectangle(10.0, 10.0, 300.0, 100.0, GRAY);
        draw_text(
            format!(
                "Session active: {} \n Round: {}",
                self.active_training_session.is_active(),
                round,
            ),
            20.0,
            30.0,
            20.0,
            BLACK,
        );
        draw_graph(&self.last_rounds, 10.0, 150.0, 300.0, 250.0);
    }
}

fn draw_graph(last_rounds: &VecDeque<TrainingRoundState>, x: f32, y: f32, widht: f32, height: f32) {
    draw_rectangle(x, y, widht, height, GREEN);
    if last_rounds.len() < 1 {
        return;
    }
    draw_text(
        format!(
            "Best score: {:?}",
            last_rounds[last_rounds.len() - 1].top_scores[0],
        ),
        x,
        y,
        20.0,
        BLACK,
    );
    let mut max_score = -1000000.0;
    let mut min_score = 1000000.0;

    for i in 0..last_rounds.len() {
        if max_score < last_rounds[i].top_scores[0] {
            max_score = last_rounds[i].top_scores[0];
        }
        if min_score > last_rounds[i].top_scores[0] {
            min_score = last_rounds[i].top_scores[0];
        }
    }

    if min_score > 0.0 {
        min_score = 0.0;
    }
    let pixel_per_score = height / (max_score - min_score);
    let y_axis_height = y + height / 2.0;
    draw_line(x, y_axis_height, x + widht, y_axis_height, 1.0, BLACK);
    let pixel_per_round = widht / last_rounds.len() as f32;

    let mut previous_point = Vec2 {
        x: x,
        y: y_axis_height - (last_rounds[0].top_scores[0] * pixel_per_score) / 2.0,
    };
    for i in 1..last_rounds.len() {
        let point_x = x + pixel_per_round * i as f32;
        let point_y = y_axis_height - (last_rounds[i].top_scores[0] * pixel_per_score) / 2.0;

        draw_line(
            previous_point.x,
            previous_point.y,
            point_x,
            point_y,
            2.0,
            RED,
        );
        previous_point = Vec2 {
            x: point_x,
            y: point_y,
        };
    }
}

fn training_iteration(
    networks: Arc<Mutex<Vec<Network>>>,
    decendants_per_net: usize,
    mutation_coeff: f32,
) -> Vec<f32> {
    let mut network_mutants = Vec::<Network>::new();
    let networks_len;
    {
        let ns = networks.lock().unwrap();
        networks_len = ns.len();
        assert!(networks_len != 0);
        for orig_net in ns.iter() {
            network_mutants.push(orig_net.clone());
            for _ in 0..decendants_per_net {
                network_mutants.push(orig_net.mutate(mutation_coeff));
            }
        }
    }

    let mut threads = Vec::new();
    for i in 0..network_mutants.len() {
        let n_c = network_mutants[i].clone();
        let th = thread::Builder::new()
            .name(format!("thread{:}", i))
            .spawn(move || {
                let mut game_state = GameSession::new(
                    Engine::new(
                        make_gladiator(),
                        make_zombies(),
                        Field {
                            width: FIELD_W,
                            height: FIELD_H,
                        },
                    ),
                    AIInputGenerator { network: n_c },
                    EmptyAnimationComponent {},
                    Replay::None,
                    TrainingTickLimiter::new(),
                    Some(5000),
                );
                return game_state.run_until_complete();
            })
            .unwrap();
        threads.push(th);
    }

    let mut scores = Vec::<f32>::with_capacity(network_mutants.len());

    for t in threads {
        let r = t.join();
        scores.push(r.unwrap().score);
    }

    let mut score_indexes: Vec<usize> = (0..scores.len()).collect();
    score_indexes.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]));

    let mut best_scores: Vec<f32> = Vec::with_capacity(networks_len);
    {
        let mut ns = networks.lock().unwrap();
        for i in 0..ns.len() {
            ns[i] = network_mutants[score_indexes[i]];
            best_scores.push(scores[score_indexes[i]]);
        }
    }
    return best_scores;
}

fn training_session_main_thread(
    networks: Arc<Mutex<Vec<Network>>>,
    decendants_per_net: usize,
    mutation_coeff: f32,
    tx_rounds: Sender<TrainingRoundState>,
    rx_stop: Receiver<bool>,
) {
    let mut round = 0;
    while let Err(_) = rx_stop.try_recv() {
        let scores = training_iteration(networks.clone(), decendants_per_net, mutation_coeff);
        tx_rounds
            .send(TrainingRoundState {
                round: round,
                top_scores: scores,
            })
            .unwrap();
        round += 1;
    }
}
