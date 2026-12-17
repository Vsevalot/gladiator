use macroquad::math::Vec2;

use crate::engine::InputEvent;

pub struct InputDecisionContext {
    pub hp: f32,
    pub stamina: f32,
    pub speed: Vec2,
    pub direction_angle: f32,
    pub position: Vec2,
    pub closest_enemy_positions: Vec<Vec2>,
}

pub trait InputGenerator {
    fn get_inputs(&self, ctx: &InputDecisionContext) -> Vec<InputEvent>;
}
