use rustines_macro::Memento;

use crate::{
    AudioOutput,
    arch::{
        apu::{
            dmc::Dmc,
            filter::{Filter, HighPassFilter, LowPassFilter, SequenceFilter},
            mixer::Mixer,
            noise::Noise,
            pulse::Pulse,
            triangle::Triangle,
        },
        memento::{MementoReadable, MementoReader, MementoResult, MementoWriteable, MementoWriter},
    },
    utils::bit_utils::{BitIndex, BitManip},
};

// 48 kHz
const CPU_CLOCK: u64 = 1_789_773;

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum ApuMode {
    FourStep,
    FiveStep,
}

impl From<bool> for ApuMode {
    fn from(value: bool) -> Self {
        if value {
            ApuMode::FiveStep
        } else {
            ApuMode::FourStep
        }
    }
}

impl From<ApuMode> for bool {
    fn from(value: ApuMode) -> Self {
        match value {
            ApuMode::FiveStep => true,
            ApuMode::FourStep => false,
        }
    }
}

impl MementoReadable for ApuMode {
    fn read_memento(reader: &mut MementoReader) -> MementoResult<Self>
    where
        Self: Sized,
    {
        let b: bool = reader.read_memento()?;
        Ok(Self::from(b))
    }
}

impl MementoWriteable for ApuMode {
    fn write_memento(&self, writer: &mut MementoWriter) {
        let b: bool = (*self).into();
        b.write_memento(writer);
    }
}

#[derive(Memento)]
pub struct Apu {
    #[memento(fill)]
    pulse1: Pulse,
    #[memento(fill)]
    pulse2: Pulse,
    #[memento(fill)]
    triangle: Triangle,
    #[memento(fill)]
    noise: Noise,
    #[memento(fill)]
    dmc: Dmc,
    #[memento]
    irq_disabled: bool,
    #[memento]
    mode: ApuMode,
    #[memento]
    frame_irq_active: bool,
    #[memento]
    frame_cycles: u32,

    #[memento]
    delayed_reset_cycles: Option<u8>,
    #[memento]
    delayed_write_value: u8,
    #[memento]
    cpu_cycle_count: u64,

    #[memento]
    sample_accumulator: u64,

    sample_rate: u64,
    filter: SequenceFilter,
    mixer: Mixer,
}

impl Apu {
    pub fn new(sample_rate: u64) -> Self {
        let sample_rate_f = sample_rate as f32;
        Self {
            pulse1: Pulse::new(true),
            pulse2: Pulse::new(false),
            triangle: Triangle::default(),
            noise: Noise::default(),
            dmc: Dmc::new(),
            irq_disabled: false,
            mode: ApuMode::FourStep,
            frame_irq_active: false,
            frame_cycles: 0,

            delayed_reset_cycles: None,
            delayed_write_value: 0,
            cpu_cycle_count: 0,

            sample_accumulator: 0,
            sample_rate,
            filter: SequenceFilter::new(vec![
                Box::new(HighPassFilter::new(90.0, sample_rate_f)),
                Box::new(HighPassFilter::new(440.0, sample_rate_f)),
                Box::new(LowPassFilter::new(14_000.0, sample_rate_f)),
            ]),
            mixer: Mixer::default(),
        }
    }

    pub fn tick(&mut self, audio: &mut dyn AudioOutput) {
        self.cpu_cycle_count += 1;

        if self.cpu_cycle_count.is_multiple_of(2) {
            self.pulse1.tick_timer();
            self.pulse2.tick_timer();
            self.noise.tick_timer();
            self.dmc.tick_timer();
        }

        self.triangle.tick_timer();

        self.update_frame_counter();
        self.emit_output(audio);
    }

    fn emit_output(&mut self, audio: &mut dyn AudioOutput) {
        self.sample_accumulator += self.sample_rate;

        if self.sample_accumulator >= CPU_CLOCK {
            self.sample_accumulator -= CPU_CLOCK;

            let sample = self.mix_output();
            let sample = self.filter.process(sample);

            audio.push_sample(sample);
        }
    }

    fn update_frame_counter(&mut self) {
        self.delayed_reset_cycles = match self.delayed_reset_cycles {
            None => None,
            Some(0) => {
                let val = self.delayed_write_value;
                self.mode = val.get_bit(BitIndex::_7).into();
                self.irq_disabled = val.get_bit(BitIndex::_6);
                self.frame_cycles = 0;

                if self.mode == ApuMode::FiveStep {
                    self.quarter_frame();
                    self.half_frame();
                }

                None
            }
            Some(value) => Some(value - 1),
        };

        self.frame_cycles += 1;

        match self.frame_cycles {
            7457 => {
                self.quarter_frame();
            }
            14913 => {
                self.quarter_frame();
                self.half_frame();
            }
            22371 => {
                self.quarter_frame();
            }
            29829 if self.mode == ApuMode::FourStep => {
                self.quarter_frame();
                self.half_frame();

                if !self.irq_disabled {
                    self.frame_irq_active = true;
                }

                self.frame_cycles = 0;
            }
            37281 if self.mode == ApuMode::FiveStep => {
                self.quarter_frame();
                self.half_frame();
                self.frame_cycles = 0;
            }
            _ => {}
        }
    }

    pub fn irq_active(&self) -> bool {
        self.dmc.irq_active() || self.frame_irq_active
    }

    pub fn cpu_write(&mut self, reg_index: u8, value: u8) {
        match reg_index {
            0x00 => self.pulse1.update_1(value),
            0x01 => self.pulse1.update_2(value),
            0x02 => self.pulse1.update_3(value),
            0x03 => self.pulse1.update_4(value),
            0x04 => self.pulse2.update_1(value),
            0x05 => self.pulse2.update_2(value),
            0x06 => self.pulse2.update_3(value),
            0x07 => self.pulse2.update_4(value),
            0x08 => self.triangle.update_1(value),
            0x0a => self.triangle.update_2(value),
            0x0b => self.triangle.update_3(value),
            0x0c => self.noise.update_1(value),
            0x0e => self.noise.update_2(value),
            0x0f => self.noise.update_3(value),
            0x10 => self.dmc.update_1(value),
            0x11 => self.dmc.update_2(value),
            0x12 => self.dmc.update_3(value),
            0x13 => self.dmc.update_4(value),
            0x15 => {
                self.dmc.set_irq_active(false);
                self.dmc.set_enabled(value.get_bit(BitIndex::_4));
                self.noise.set_enabled(value.get_bit(BitIndex::_3));
                self.triangle.set_enabled(value.get_bit(BitIndex::_2));
                self.pulse2.set_enabled(value.get_bit(BitIndex::_1));
                self.pulse1.set_enabled(value.get_bit(BitIndex::_0));
            }
            0x17 => {
                self.delayed_write_value = value;

                if self.cpu_cycle_count.is_multiple_of(2) {
                    self.delayed_reset_cycles = Some(2);
                } else {
                    self.delayed_reset_cycles = Some(3);
                }

                if value.get_bit(BitIndex::_6) {
                    self.frame_irq_active = false;
                }
            }
            _ => {}
        }
    }

    pub fn cpu_read(&mut self, reg_index: u16, open_bus_value: u8) -> u8 {
        match reg_index {
            0x15 => {
                let mut ret = 0;

                // bit 5 is always open bus
                let open_bus_5 = open_bus_value.get_bit(BitIndex::_5);

                ret = ret.set_bit(BitIndex::_7, self.dmc.irq_active());
                ret = ret.set_bit(BitIndex::_6, self.frame_irq_active);
                ret = ret.set_bit(BitIndex::_5, open_bus_5);
                ret = ret.set_bit(BitIndex::_4, self.dmc.enabled());
                ret = ret.set_bit(BitIndex::_3, self.noise.length_counter().running());
                ret = ret.set_bit(BitIndex::_2, self.triangle.length_counter().running());
                ret = ret.set_bit(BitIndex::_1, self.pulse2.length_counter().running());
                ret = ret.set_bit(BitIndex::_0, self.pulse1.length_counter().running());

                self.frame_irq_active = false;
                self.dmc.set_irq_active(false);

                ret
            }
            _ => open_bus_value,
        }
    }

    fn quarter_frame(&mut self) {
        self.pulse1.clock_envelope();
        self.pulse2.clock_envelope();
        self.noise.clock_envelope();
        self.triangle.clock_linear_counter();
    }

    fn half_frame(&mut self) {
        self.pulse1.clock_length_counter();
        self.pulse2.clock_length_counter();

        self.triangle.clock_length_counter();
        self.noise.clock_length_counter();

        self.pulse1.clock_sweep();
        self.pulse2.clock_sweep();
    }

    fn mix_output(&self) -> f32 {
        let pulse1 = self.pulse1.output();
        let pulse2 = self.pulse2.output();
        let triangle = self.triangle.output();
        let noise = self.noise.output();
        let dmc = self.dmc.output();

        self.mixer.mix_output(pulse1, pulse2, triangle, noise, dmc)
    }

    pub fn dmc_mut(&mut self) -> &mut Dmc {
        &mut self.dmc
    }

    pub fn dmc(&self) -> &Dmc {
        &self.dmc
    }

    pub fn mixer_mut(&mut self) -> &mut Mixer {
        &mut self.mixer
    }

    pub(crate) fn sample_rate(&self) -> u64 {
        self.sample_rate
    }
}
