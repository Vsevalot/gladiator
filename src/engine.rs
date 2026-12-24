use crate::entity::Entity;
use crate::serialization::{MyDeserialize, MySerialize};
use crate::Field;

use macroquad::prelude::*;

const MAX_ROTATION_SPEED: f32 = 0.01;
const MIN_ROTATION_SPEED: f32 = 0.001;

#[derive(Debug)]
pub enum InputEvent {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    RotateLeft,
    RotateRight,
    Attack,
}

#[derive(Debug)]
pub enum ScoreEvent {
    TickPassed,
    DamageTaken(f32),
    DamageDealt(f32),
    ZombieKilled,
    Died,
}

#[derive(Debug)]
pub struct Engine {
    pub gladiator: Entity,
    pub zombies: Vec<Entity>,
    pub field: Field,
    pub game_ended: bool,
    pub global_tick: u32,

    score: f32,
    score_events: Vec<ScoreEvent>,
}

impl Engine {
    fn get_position_within_field(entity: &Entity, field: &Field) -> Vec2 {
        let mut new_pos = entity.position;

        if new_pos.x + entity.radius > field.width {
            new_pos.x = field.width - entity.radius;
        }
        if new_pos.x - entity.radius < 0.0 {
            new_pos.x = entity.radius;
        }
        if new_pos.y + entity.radius > field.height {
            new_pos.y = field.height - entity.radius;
        }
        if new_pos.y - entity.radius < 0.0 {
            new_pos.y = entity.radius;
        }

        return new_pos;
    }

    pub fn new(gladiator: Entity, zombies: Vec<Entity>, field: Field) -> Self {
        let engine = Engine {
            gladiator: gladiator,
            zombies: zombies,
            field: field,
            game_ended: false,
            global_tick: 0,
            score: 0.0,
            score_events: Vec::new(),
        };
        return engine;
    }
    pub fn get_entity(&self, id: u32) -> Option<Entity> {
        for entity in self.get_entities() {
            // TODO: refactor to map?
            if entity.id == id {
                return Some(entity.clone());
            }
        }
        return None;
    }

    pub fn process_inputs(&mut self, inputs: &Vec<InputEvent>) {
        for inp in inputs.iter() {
            match inp {
                InputEvent::MoveUp => self.gladiator.speed.y += 1.0,
                InputEvent::MoveDown => self.gladiator.speed.y -= 1.0,
                InputEvent::MoveLeft => self.gladiator.speed.x -= 1.0,
                InputEvent::MoveRight => self.gladiator.speed.x += 1.0,
                InputEvent::RotateLeft => {
                    self.gladiator.direction_angle += (0.1) / std::f32::consts::PI
                }
                InputEvent::RotateRight => {
                    self.gladiator.direction_angle -= (0.1) / std::f32::consts::PI
                }
                InputEvent::Attack => self.attack_by_gladiator(),
            }
        }
    }

    pub fn attack_by_gladiator(&mut self) {
        self.gladiator.attack();
    }
    pub fn trigger_attack_by_zombies(&mut self) {
        for zombie in self.zombies.iter_mut() {
            if zombie.weapon_intersects_with(&self.gladiator) {
                zombie.attack();
            }
        }
    }

    pub fn get_closest_zombies(&self, top: usize) -> Vec<Vec2> {
        let mut distances: Vec<Vec2> = self
            .zombies
            .iter()
            .map(|z| z.position - self.gladiator.position)
            .collect();

        distances.sort_by(|a, b| b.length().total_cmp(&a.length()));
        return distances.into_iter().take(top).collect();
    }

    pub fn set_zombie_speed(&mut self) {
        for zombie in &mut self.zombies.iter_mut() {
            let mut angle_to_target = zombie
                .get_direction_vec()
                .angle_between(self.gladiator.position - zombie.position);

            if angle_to_target.abs() >= MAX_ROTATION_SPEED {
                if angle_to_target > 0.0 {
                    angle_to_target = MAX_ROTATION_SPEED;
                } else {
                    angle_to_target = -MAX_ROTATION_SPEED;
                }
            }
            if angle_to_target.abs() <= MIN_ROTATION_SPEED {
                // to prevent shaking and fight float
                // point operations
                angle_to_target = 0.0;
            }
            zombie.direction_angle += angle_to_target;
            zombie.speed = Vec2 {
                x: zombie.direction_angle.cos() * 0.8,
                y: zombie.direction_angle.sin() * 0.8,
            };
        }
    }

    fn remove_dead_zombies(&mut self) {
        let was = self.zombies.len();

        self.zombies = self
            .zombies
            .clone()
            .into_iter()
            .filter(|z| z.hp > 0.0)
            .collect();

        for _ in 0..was - self.zombies.len() {
            self.score_events.push(ScoreEvent::ZombieKilled);
        }
    }

    fn move_entitites(&mut self) {
        let mut entities = std::iter::once(&mut self.gladiator)
            .chain(self.zombies.iter_mut())
            .collect::<Vec<&mut Entity>>();

        for i in 0..entities.len() {
            let mut collided_indexes = Vec::new();
            for k in 0..entities.len() {
                if i == k {
                    continue;
                }
                if entities[i].intersects_with(entities[k]) {
                    collided_indexes.push(k);
                }
            }
            for k in collided_indexes {
                let (new_speed1, new_speed2) = get_pushed_out_speeds(entities[i], entities[k]);
                entities[i].speed += new_speed1;
                entities[k].speed += new_speed2;
            }
            entities[i].move_self();
            entities[i].position = Engine::get_position_within_field(entities[i], &self.field);
        }
    }

    fn apply_damage(&mut self) {
        let gladiator_id = self.gladiator.id;
        let mut entities = std::iter::once(&mut self.gladiator)
            .chain(self.zombies.iter_mut())
            .collect::<Vec<&mut Entity>>();

        for i in 0..entities.len() {
            if !entities[i].is_attacking() {
                continue;
            }

            for k in 0..entities.len() {
                if i == k {
                    continue;
                }

                let hit_id = entities[k].id;

                if entities[i].weapon.is_already_hit_this_cycle(&hit_id) {
                    continue;
                }

                if entities[i].weapon_intersects_with(entities[k]) {
                    let dmg = entities[i].weapon.damage;
                    entities[k].hp -= dmg;
                    entities[i].weapon.register_hit(hit_id);

                    if entities[k].id == gladiator_id {
                        self.score_events.push(ScoreEvent::DamageTaken(dmg));
                    } else if entities[i].id == gladiator_id {
                        self.score_events.push(ScoreEvent::DamageDealt(dmg));
                    }
                }
            }
        }
    }

    pub fn get_score(&self) -> f32 {
        return self.score;
    }

    pub fn end_game(&mut self) {
        self.game_ended = true;
    }

    fn process_score_events(&mut self) {
        for e in self.score_events.iter() {
            self.score += match e {
                ScoreEvent::TickPassed => -1.0,
                ScoreEvent::DamageTaken(d) => -20.0 * d,
                ScoreEvent::DamageDealt(d) => 10.0 * d,
                ScoreEvent::ZombieKilled => 500.0,
                ScoreEvent::Died => -10000.0,
            }
        }
        self.score_events.clear();
    }

    pub fn tick(&mut self) {
        if self.game_ended {
            return;
        }
        self.global_tick += 1;

        self.remove_dead_zombies();
        self.set_zombie_speed();
        self.move_entitites();
        self.trigger_attack_by_zombies();
        self.apply_damage();

        let entities = std::iter::once(&mut self.gladiator)
            .chain(self.zombies.iter_mut())
            .collect::<Vec<&mut Entity>>();

        for entity in entities {
            entity.tick(self.global_tick);
        }

        self.score_events.push(ScoreEvent::TickPassed);

        if self.gladiator.hp < 0.0 {
            self.score_events.push(ScoreEvent::Died);
            self.end_game()
        }

        if self.zombies.is_empty() {
            self.end_game()
        }
        self.process_score_events();
    }

    pub fn get_entities(&self) -> Vec<&Entity> {
        return std::iter::once(&self.gladiator)
            .chain(self.zombies.iter())
            .collect::<Vec<&Entity>>();
    }
}

impl MySerialize for Engine {
    fn serialize(&self, buffer: &mut Vec<u8>) {
        self.gladiator.serialize(buffer);
        self.zombies.serialize(buffer);
        self.field.serialize(buffer);
        self.game_ended.serialize(buffer);
        self.global_tick.serialize(buffer);
        self.score.serialize(buffer);
    }
}

impl MyDeserialize for Engine {
    fn deserialize(buffer: &[u8], cursor: &mut usize) -> Result<Self, String> {
        Ok(Engine {
            gladiator: Entity::deserialize(buffer, cursor)
                .map_err(|e| format!("Engine.gladiator: {e}"))?,
            zombies: Vec::<Entity>::deserialize(buffer, cursor)?,
            field: Field::deserialize(buffer, cursor)?,
            game_ended: bool::deserialize(buffer, cursor)?,
            global_tick: u32::deserialize(buffer, cursor)?,
            score: f32::deserialize(buffer, cursor)?,
            score_events: Vec::new(),
        })
    }
}
fn get_pushed_out_speeds(entity1: &Entity, entity2: &Entity) -> (Vec2, Vec2) {
    let center_to_center_vector = entity1.position - entity2.position;
    let min_not_pushable_distance = entity1.radius + entity2.radius;
    if center_to_center_vector.length() >= min_not_pushable_distance {
        return (Vec2::ZERO, Vec2::ZERO);
    }

    let mut push_coef = min_not_pushable_distance / center_to_center_vector.length();
    push_coef = 0.01 * push_coef * push_coef * push_coef * push_coef * push_coef * push_coef;

    return (
        entity2.mass * push_coef / (entity1.mass + entity2.mass) * center_to_center_vector,
        -entity1.mass * push_coef / (entity1.mass + entity2.mass) * center_to_center_vector,
    );
}
