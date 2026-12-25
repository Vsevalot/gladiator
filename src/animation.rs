use crate::engine::Engine;
use crate::entity::{Entity, ID, TICKS_PER_FRAME};
use crate::Field;

use std::{collections::HashMap, f32::consts::PI, rc::Rc};

use crate::entity::FootstepTracker;

use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui};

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

pub trait AnimantionComponent {
    fn tick(&mut self, engine: &Engine);
    fn draw(&mut self, engine: &Engine);
    fn reset(&mut self, engine: &Engine);
}

pub struct RealAnimantionComponent {
    proto_animation_pack: ProtoAnimationPack,
    animations: AnimationPack,
    entities_positions: HashMap<u32, Vec2>,

    show_entity_hitbox: bool,
    show_entity_attack_point: bool,
    show_entity_direction_vec: bool,
}

impl RealAnimantionComponent {
    pub fn new(proto_animation_pack: ProtoAnimationPack, engine: &Engine) -> Self {
        let animations = init_animations(&engine, &proto_animation_pack);
        let mut entities_positions = HashMap::<u32, Vec2>::new();
        for entity in engine.get_entities() {
            entities_positions.insert(entity.id, entity.position);
        }
        return Self {
            proto_animation_pack: proto_animation_pack,
            animations: animations,
            entities_positions: entities_positions,
            show_entity_hitbox: false,
            show_entity_attack_point: false,
            show_entity_direction_vec: false,
        };
    }

    pub fn animations_tick(&mut self, engine: &Engine) {
        for entity in engine.get_entities() {
            if entity.is_attacking() {
                let attack_animation = self
                    .animations
                    .attack_animations
                    .get_mut(&entity.id)
                    .unwrap();
                attack_animation.tick();
            }

            if entity.speed.length() >= SPEED_TO_ANIMATE_WALK {
                let walk_animation = self.animations.walk_animations.get_mut(&entity.id).unwrap();
                walk_animation.tick();
            }

            let footstep_tracker = self
                .animations
                .footstep_trackers
                .get_mut(&entity.id)
                .unwrap();
            footstep_tracker.tick(engine.global_tick);
        }
    }

    pub fn draw_all(&mut self, engine: &Engine) {
        clear_background(WHITE);

        for entity in engine.get_entities() {
            self.draw_entity(entity, engine);
        }

        self.draw_interface(engine);
    }

    fn draw_entity(&self, entity: &Entity, engine: &Engine) {
        let field = &engine.field;
        let attack_animation = self.animations.attack_animations.get(&entity.id).unwrap();
        let walk_animation = self.animations.walk_animations.get(&entity.id).unwrap();
        let footstep_tracker = self.animations.footstep_trackers.get(&entity.id).unwrap();

        self.draw_entity_status(entity, field);

        if self.show_entity_hitbox {
            self.draw_entity_hitbox(entity, field);
        }
        if self.show_entity_attack_point {
            self.draw_entity_attack_point(entity, field);
        }
        if self.show_entity_direction_vec {
            self.draw_entity_direction_vec(entity, field);
        }

        draw_steps(field, engine.global_tick, footstep_tracker);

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

    pub fn draw_entity_status(&self, entity: &Entity, field: &Field) {
        // HP
        draw_rectangle(
            entity.position.x - entity.radius * 0.5,
            field.height - entity.position.y - entity.radius - 37.0,
            entity.radius,
            10.0,
            RED,
        );
        draw_rectangle(
            entity.position.x - entity.radius * 0.5,
            field.height - entity.position.y - entity.radius - 37.0,
            entity.radius * (entity.hp / entity.max_hp),
            10.0,
            GREEN,
        );
    }

    pub fn draw_entity_hitbox(&self, entity: &Entity, field: &Field) {
        draw_circle(
            entity.position.x,
            field.height - entity.position.y,
            entity.radius,
            Color::new(0.0, 0.0, 0.0, 0.3),
        );
    }

    pub fn draw_entity_attack_point(&self, entity: &Entity, field: &Field) {
        let e_attack = entity.get_attack_vec();
        let mut weapon_color = RED;
        if entity.weapon.is_attacking() {
            weapon_color = ORANGE;
        }
        if entity.weapon.is_damaging() {
            weapon_color = BLACK;
        }
        draw_circle(e_attack.x, field.height - e_attack.y, 5.0, weapon_color)
    }

    pub fn draw_entity_direction_vec(&self, entity: &Entity, field: &Field) {
        let e_direction = entity.radius * entity.get_direction_vec() + entity.position;
        draw_line(
            entity.position.x,
            field.height - entity.position.y,
            e_direction.x,
            field.height - e_direction.y,
            4.0,
            BLACK,
        );
    }

    fn draw_interface(&mut self, engine: &Engine) {
        let hp = engine.gladiator.hp;
        let stamina = engine.gladiator.stamina;
        let score = engine.get_score();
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

        root_ui().checkbox(hash!(), "Show hitboxes", &mut self.show_entity_hitbox);
        root_ui().checkbox(
            hash!(),
            "Show attack points",
            &mut self.show_entity_attack_point,
        );
        root_ui().checkbox(
            hash!(),
            "Show direction vec",
            &mut self.show_entity_direction_vec,
        );
    }
}

fn draw_steps(field: &Field, global_tick: u32, footstep_tracker: &FootstepTracker) {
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

impl AnimantionComponent for RealAnimantionComponent {
    fn tick(&mut self, engine: &Engine) {
        self.animations_tick(engine);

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

    fn draw(&mut self, engine: &Engine) {
        self.draw_all(engine);
    }
    fn reset(&mut self, engine: &Engine) {
        self.animations = init_animations(engine, &self.proto_animation_pack);
    }
}

pub struct EmptyAnimationComponent {}
impl AnimantionComponent for EmptyAnimationComponent {
    fn tick(&mut self, _: &Engine) {}
    fn draw(&mut self, _: &Engine) {}
    fn reset(&mut self, _: &Engine) {}
}
