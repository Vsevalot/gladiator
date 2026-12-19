use crate::{serialization::MyDeserialize, serialization::MySerialize};
use std::f32;

fn activation(function_number: u8) -> fn(f32) -> f32 {
    match function_number {
        0 => |x| x.max(0.0),
        _ => |x| x.max(0.0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neuron<const INPUTS_N: usize> {
    weights: [f32; INPUTS_N],
    bias: f32,
    activation_func_id: u8,
}

impl<const INPUTS_N: usize> Neuron<INPUTS_N> {
    fn size_of(&self) -> usize {
        return INPUTS_N * size_of::<f32>() + size_of::<f32>() + size_of::<u8>();
    }
    fn new_default_random() -> Self {
        let mut random_weights: [f32; INPUTS_N] = [0.0; INPUTS_N];
        for i in 0..INPUTS_N {
            random_weights[i] = rand::random_range(-1.0..=1.0);
        }

        return Self {
            weights: random_weights,
            bias: 0.0,
            activation_func_id: 0,
        };
    }

    fn forward(&self, input: [f32; INPUTS_N]) -> f32 {
        let mut summ: f32 = self.bias;
        for i in 0..INPUTS_N {
            summ += self.weights[i] * input[i];
        }
        return activation(self.activation_func_id)(summ);
    }

    pub fn mutate(&self, power: f32) -> Neuron<INPUTS_N> {
        let mut random_weights: [f32; INPUTS_N] = [0.0; INPUTS_N];
        for i in 0..INPUTS_N {
            random_weights[i] = self.weights[i] + power * rand::random_range(-1.0..=1.0);
        }

        return Self {
            weights: random_weights,
            bias: self.bias + power * rand::random_range(-1.0..=1.0),
            activation_func_id: self.activation_func_id,
        };
    }
}

impl<const INPUTS_N: usize> MySerialize for [f32; INPUTS_N] {
    fn serialize(&self, buffer: &mut Vec<u8>) {
        for value in self.iter().take(INPUTS_N) {
            buffer.extend_from_slice(&value.to_be_bytes());
        }
    }
}

impl<const INPUTS_N: usize> MyDeserialize for [f32; INPUTS_N] {
    fn deserialize(buffer: &[u8], cursor: &mut usize) -> Result<Self, String> {
        if *cursor + size_of::<f32>() * INPUTS_N > buffer.len() {
            return Err("Unexpected End of File reading [f32, INPUTS_N]".to_string());
        }
        let mut weights: [f32; INPUTS_N] = [0.0; INPUTS_N];
        for i in 0..INPUTS_N {
            weights[i] = f32::deserialize(buffer, cursor).unwrap();
        }
        Ok(weights)
    }
}

impl<const INPUTS_N: usize> MySerialize for Neuron<INPUTS_N> {
    fn serialize(&self, buffer: &mut Vec<u8>) {
        self.weights.serialize(buffer);
        self.bias.serialize(buffer);
        self.activation_func_id.serialize(buffer);
    }
}

impl<const INPUTS_N: usize> MyDeserialize for Neuron<INPUTS_N> {
    fn deserialize(buffer: &[u8], cursor: &mut usize) -> Result<Self, String> {
        let weights = <[f32; INPUTS_N]>::deserialize(buffer, cursor)
            .map_err(|e| format!("Neuron.weights: {e}"))?;
        let bias = f32::deserialize(buffer, cursor).map_err(|e| format!("Neuron.bias: {e}"))?;
        let activation_func_id = u8::deserialize(buffer, cursor)
            .map_err(|e| format!("Neuron.activation_func_id: {e}"))?;
        return Ok(Neuron {
            weights: weights,
            bias: bias,
            activation_func_id: activation_func_id,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_test() {
        const INPUTS_N: usize = 10;
        let mut random_weights: [f32; INPUTS_N] = [0.0; INPUTS_N];
        for i in 0..INPUTS_N {
            random_weights[i] = rand::random_range(-1.0..=1.0);
        }
        let mut buffer = Vec::<u8>::new();

        random_weights.serialize(&mut buffer);

        let mut cursor: usize = 0;

        let res = <[f32; INPUTS_N]>::deserialize(&buffer, &mut cursor).unwrap();

        assert_eq!(random_weights, res);
        assert_eq!(cursor, INPUTS_N * size_of::<f32>());
    }

    #[test]
    fn neuron_test() {
        const INPUTS_N: usize = 10;
        let neuron = Neuron::<INPUTS_N>::new_default_random();

        let mut buffer = Vec::<u8>::new();

        neuron.serialize(&mut buffer);

        let mut cursor: usize = 0;

        let res = Neuron::deserialize(&buffer, &mut cursor).unwrap();

        assert_eq!(neuron, res);
        assert_eq!(cursor, neuron.size_of(),);
    }

    #[test]
    fn layer_test() {
        const INPUTS_N: usize = 10;
        const NEURONS_N: usize = 7;
        let layer = Layer::<NEURONS_N, INPUTS_N>::new_default_random();

        let mut buffer = Vec::<u8>::new();

        layer.serialize(&mut buffer);

        let mut cursor: usize = 0;

        let res = Layer::deserialize(&buffer, &mut cursor).unwrap();

        assert_eq!(layer, res);
        assert_eq!(cursor, layer.size_of());
    }

    #[test]
    fn network_test() {
        let net1 = Network::new_default_random();
        let net2 = Network::new_default_random();

        let mut buffer = Vec::<u8>::new();

        net1.serialize(&mut buffer);
        net2.serialize(&mut buffer);

        let mut cursor: usize = 0;

        let res1 = Network::deserialize(&buffer, &mut cursor).unwrap();
        let res2 = Network::deserialize(&buffer, &mut cursor).unwrap();

        assert_eq!(net1, res1);
        assert_eq!(net2, res2);
        assert_eq!(cursor, net1.size_of() + net2.size_of());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer<const NEURONS_N: usize, const INPUTS_N: usize> {
    pub neurons: [Neuron<INPUTS_N>; NEURONS_N],
}

impl<const NEURONS_N: usize, const INPUTS_N: usize> Layer<NEURONS_N, INPUTS_N> {
    fn size_of(&self) -> usize {
        return NEURONS_N * Neuron::<INPUTS_N>::new_default_random().size_of();
    }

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

impl<const NEURONS_N: usize, const INPUTS_N: usize> MySerialize for Layer<NEURONS_N, INPUTS_N> {
    fn serialize(&self, buffer: &mut Vec<u8>) {
        for neuron in self.neurons.iter().take(NEURONS_N) {
            neuron.serialize(buffer);
        }
    }
}

impl<const NEURONS_N: usize, const INPUTS_N: usize> MyDeserialize for Layer<NEURONS_N, INPUTS_N> {
    fn deserialize(buffer: &[u8], cursor: &mut usize) -> Result<Self, String> {
        let placeholder = Neuron::new_default_random();
        let mut neurons: [Neuron<INPUTS_N>; NEURONS_N] = [placeholder; NEURONS_N];
        for i in 0..NEURONS_N {
            neurons[i] = Neuron::<INPUTS_N>::deserialize(buffer, cursor)
                .map_err(|e| format!("Layer.neurons: {e}"))?;
        }
        return Ok(Layer { neurons: neurons });
    }
}

const INPUT_LAYER_NEURON_N: usize = 27;
const INPUT_LAYER_NEURON_INPUT_N: usize = 27;

const HID_LAYER_NEURON_N: usize = 50;
const HID_LAYER_NEURON_INPUT_N: usize = INPUT_LAYER_NEURON_N;

const OUT_LAYER_NEURON_N: usize = 7;
const OUT_LAYER_NEURON_INPUT_N: usize = HID_LAYER_NEURON_N;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Network {
    inp_layer: Layer<INPUT_LAYER_NEURON_N, INPUT_LAYER_NEURON_INPUT_N>,
    hid_layer: Layer<HID_LAYER_NEURON_N, HID_LAYER_NEURON_INPUT_N>,
    out_layer: Layer<OUT_LAYER_NEURON_N, OUT_LAYER_NEURON_INPUT_N>,
}

impl Network {
    fn size_of(&self) -> usize {
        return self.inp_layer.size_of() + self.hid_layer.size_of() + self.out_layer.size_of();
    }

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

impl MySerialize for Network {
    fn serialize(&self, buffer: &mut Vec<u8>) {
        self.inp_layer.serialize(buffer);
        self.hid_layer.serialize(buffer);
        self.out_layer.serialize(buffer);
    }
}

impl MyDeserialize for Network {
    fn deserialize(buffer: &[u8], cursor: &mut usize) -> Result<Self, String> {
        return Ok(Network {
            inp_layer: Layer::<INPUT_LAYER_NEURON_N, INPUT_LAYER_NEURON_INPUT_N>::deserialize(
                buffer, cursor,
            )
            .map_err(|e| format!("Network.inp_layer: {e}"))?,
            hid_layer: Layer::<HID_LAYER_NEURON_N, HID_LAYER_NEURON_INPUT_N>::deserialize(
                buffer, cursor,
            )
            .map_err(|e| format!("Network.inp_layer: {e}"))?,
            out_layer: Layer::<OUT_LAYER_NEURON_N, OUT_LAYER_NEURON_INPUT_N>::deserialize(
                buffer, cursor,
            )
            .map_err(|e| format!("Network.inp_layer: {e}"))?,
        });
    }
}
