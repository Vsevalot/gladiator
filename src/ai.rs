use crate::engine::InputEvent;
use crate::input_generator::{InputDecisionContext, InputGenerator};
use crate::n_network::Network;

pub struct AIInputGenerator {
    network: Network,
}

impl AIInputGenerator {
    pub fn new() -> Self {
        Self {
            network: Network::new_default_random(),
        }
    }
}

impl InputGenerator for AIInputGenerator {
    fn get_inputs(&self, ctx: &InputDecisionContext) -> Vec<InputEvent> {
        let mut input: [f32; 27] = [0.0; 27];
        input[0] = ctx.hp;
        input[1] = ctx.stamina;
        input[2] = ctx.speed.x;
        input[3] = ctx.speed.y;
        input[4] = ctx.direction_angle;
        input[5] = ctx.position.x;
        input[6] = ctx.position.y;
        for i in 0..10 {
            if i >= ctx.closest_enemy_positions.len() {
                input[7 + i * 2] = 0.0;
                input[7 + i * 2 + 1] = 0.0;
                continue;
            }
            input[7 + i * 2] = ctx.closest_enemy_positions[i].x;
            input[7 + i * 2 + 1] = ctx.closest_enemy_positions[i].y;
        }

        let out = self.network.forward(input);
        println!("{:?}", out);
        let mut v: Vec<InputEvent> = vec![];
        for (i, e) in vec![
            InputEvent::MoveUp,
            InputEvent::MoveDown,
            InputEvent::MoveLeft,
            InputEvent::MoveRight,
            InputEvent::RotateLeft,
            InputEvent::RotateRight,
            InputEvent::Attack,
        ]
        .into_iter()
        .enumerate()
        {
            if out[i] > 0.5 {
                v.push(e);
            }
        }
        println!("{:?}", v);
        return v;
    }
}
