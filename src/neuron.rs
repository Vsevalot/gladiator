use std::f32;

#[derive(Clone, Copy)]
pub struct Neuron<const INPUTS_N: usize> {
    pub weights: [f32; INPUTS_N],
    pub bias: f32,
    activation_func: fn(f32) -> f32,
}

impl<const INPUTS_N: usize> Neuron<INPUTS_N> {
    fn new_default_random() -> Self {
        let mut random_weights: [f32; INPUTS_N] = [0.0; INPUTS_N];
        for i in 0..INPUTS_N {
            random_weights[i] = rand::random_range(-1.0..=1.0);
        }

        return Self {
            weights: random_weights,
            bias: 0.0,
            activation_func: |x| f32::max(x, 0.0),
        };
    }

    fn forward(&self, input: [f32; INPUTS_N]) -> f32 {
        let mut summ: f32 = self.bias;
        for i in 0..INPUTS_N {
            summ += self.weights[i] * input[i];
        }
        return (self.activation_func)(summ);
    }
}

pub struct Layer<const NEURONS_N: usize, const INPUTS_N: usize> {
    pub neurons: [Neuron<INPUTS_N>; NEURONS_N],
}

impl<const NEURONS_N: usize, const INPUTS_N: usize> Layer<NEURONS_N, INPUTS_N> {
    fn new_default_random() -> Self {
        let placeholder = Neuron::new_default_random();
        let mut neurons: [Neuron<INPUTS_N>; NEURONS_N] = [placeholder; NEURONS_N];
        for i in 0..NEURONS_N {
            neurons[i] = Neuron::new_default_random();
        }
        return Self { neurons };
    }

    fn forward(&self, input: [f32; INPUTS_N]) -> [f32; NEURONS_N] {
        let mut out: [f32; NEURONS_N] = [0.0; NEURONS_N];
        for (i, n) in self.neurons.iter().enumerate() {
            out[i] = n.forward(input);
        }
        return out;
    }
}
