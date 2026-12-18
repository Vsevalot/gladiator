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

    pub fn mutate(&self, power: f32) -> Neuron<INPUTS_N> {
        let mut random_weights: [f32; INPUTS_N] = [0.0; INPUTS_N];
        for i in 0..INPUTS_N {
            random_weights[i] = self.weights[i] + power * rand::random_range(-1.0..=1.0);
        }

        return Self {
            weights: random_weights,
            bias: self.bias + power * rand::random_range(-1.0..=1.0),
            activation_func: |x| f32::max(x, 0.0),
        };
    }
}

// TODO:
//
// difficult, possible solutions:
// 1. specific fields for each layer
// 2. everything to vec

#[derive(Clone, Copy)]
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

    pub fn mutate(&self, power: f32) -> Layer<NEURONS_N, INPUTS_N> {
        let placeholder = Neuron::new_default_random();
        let mut neurons: [Neuron<INPUTS_N>; NEURONS_N] = [placeholder; NEURONS_N];
        for i in 0..NEURONS_N {
            neurons[i] = self.neurons[i].mutate(power);
        }
        return Self { neurons };
    }
}

#[derive(Clone, Copy)]
pub struct Network {
    inp_layer: Layer<27, 27>,
    hid_layer: Layer<50, 27>,
    out_layer: Layer<7, 50>,
}

impl Network {
    pub fn new_default_random() -> Self {
        return Self {
            inp_layer: Layer::new_default_random(),
            hid_layer: Layer::new_default_random(),
            out_layer: Layer::new_default_random(),
        };
    }
    pub fn forward(&self, inputs: [f32; 27]) -> [f32; 7] {
        return self
            .out_layer
            .forward(self.hid_layer.forward(self.inp_layer.forward(inputs)));
    }
    pub fn mutate(&self, power: f32) -> Network {
        return Self {
            inp_layer: self.inp_layer.mutate(power),
            hid_layer: self.hid_layer.mutate(power),
            out_layer: self.out_layer.mutate(power),
        };
    }
}
