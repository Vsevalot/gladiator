use crate::engine::Engine;
use crate::entity::{Entity, ID, TICKS_PER_FRAME};
use crate::Field;

use std::{collections::HashMap, f32::consts::PI, rc::Rc};

use crate::entity::FootstepTracker;

use macroquad::prelude::*;

const SPEED_TO_ANIMATE_WALK: f32 = 0.3;

#[derive(Debug, Clone)]
pub struct ProtoAnimation {
    pub texture: Rc<Texture2D>,
    pub frames: Vec<(Rect, u32)>,
}

#[derive(Clone)]
pub struct ProtoAnimationPack {
    pub gladiator_attack: ProtoAnimation,
    pub gladiator_walk: ProtoAnimation,
    pub step_texture: Rc<Texture2D>,
    pub zombie: ProtoAnimation,
}

#[derive(Debug, Clone)]
pub struct Animation {
    pub proto_animation: ProtoAnimation,
    pub current_frame: usize,
    pub current_tick: u32,
}

impl Animation {
    pub fn new(proto_animation: ProtoAnimation) -> Self {
        return Self {
            proto_animation: proto_animation,
            current_frame: 0,
            current_tick: 0,
        };
    }

    pub fn tick(&mut self) {
        let (_, ticks_per_frame) = self.proto_animation.frames[self.current_frame];

        self.current_tick += 1;

        if self.current_tick >= ticks_per_frame {
            self.current_tick = 0;
            self.current_frame += 1;
            if self.current_frame >= self.proto_animation.frames.len() {
                self.current_frame = 0;
            }
        }
    }

    pub fn get_texture(&self) -> &Texture2D {
        return &self.proto_animation.texture;
    }
    pub fn get_frame(&self) -> Rect {
        let (frame_rect, _) = self.proto_animation.frames[self.current_frame];
        return frame_rect;
    }
}

pub struct AnimationPack {
    attack_animations: HashMap<ID, Animation>,
    walk_animations: HashMap<ID, Animation>,
    pub footstep_trackers: HashMap<ID, FootstepTracker>,
}

pub fn init_animations(
    engine: &Engine,
    proto_animation_pack: &ProtoAnimationPack,
) -> AnimationPack {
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

pub fn animations_tick(animations: &mut AnimationPack, engine: &Engine) {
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

pub fn draw_all(engine: &Engine, animations: &mut AnimationPack) {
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

pub async fn load_proto_animation_pack() -> ProtoAnimationPack {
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
