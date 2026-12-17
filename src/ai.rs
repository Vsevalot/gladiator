use crate::engine::InputEvent;
use crate::input_generator::{InputDecisionContext, InputGenerator};

pub struct AIInputGenerator {}

impl InputGenerator for AIInputGenerator {
    fn get_inputs(&self, _: &InputDecisionContext) -> Vec<InputEvent> {
        let mut v = vec![];
        for _ in 0..5 {
            let r = rand::random_range(1..=7);
            v.push(match r {
                1 => InputEvent::MoveUp,
                2 => InputEvent::MoveDown,
                3 => InputEvent::MoveLeft,
                4 => InputEvent::MoveRight,
                5 => InputEvent::RotateLeft,
                6 => InputEvent::RotateRight,
                7 => InputEvent::Attack,
                _ => panic!("never"),
            });
        }
        return v;
    }
}
