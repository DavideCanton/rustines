use crate::{
    AudioOutput, AudioOutputBox, Controller2, Mapper, MapperBox, NesController, NoAudio,
    arch::{apu::Apu, bus::Bus, cpu::Cpu, ppu::Ppu, zapper::Zapper},
    render::{NoVideo, RenderQueue, VideoOutput, VideoOutputBox},
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_big_array::BigArray;

pub type NesRam = [u8; 2048];

pub struct Output {
    video: VideoOutputBox,
    audio: AudioOutputBox,
    render_queue: RenderQueue,
}

impl Output {
    pub fn new(video: VideoOutputBox, audio: AudioOutputBox) -> Self {
        Self {
            video,
            audio,
            render_queue: RenderQueue::new(),
        }
    }

    pub fn empty() -> Self {
        Self {
            video: Box::new(NoVideo),
            audio: Box::new(NoAudio),
            render_queue: RenderQueue::new(),
        }
    }

    pub fn video(&self) -> &dyn VideoOutput {
        self.video.as_ref()
    }

    pub fn video_mut(&mut self) -> &mut dyn VideoOutput {
        self.video.as_mut()
    }

    pub(crate) fn audio_mut(&mut self) -> &mut dyn AudioOutput {
        self.audio.as_mut()
    }

    pub fn render_queue_mut(&mut self) -> &mut RenderQueue {
        &mut self.render_queue
    }

    pub fn render(&mut self) {
        self.render_queue.draw(self.video.as_mut());
    }
}

#[derive(Serialize, Deserialize)]
pub struct System {
    cpu: Cpu,
    #[serde(with = "BigArray")]
    nes_ram: NesRam,
    ppu: Ppu,
    apu: Apu,
    mapper: MapperBox,
    #[serde(skip_serializing, skip_deserializing, default = "default_1")]
    controller1: NesController,
    #[serde(
        serialize_with = "serialize_ctrl_2",
        deserialize_with = "deserialize_ctrl_2"
    )]
    controller2: Controller2,
    open_bus_value: u8,
    cycles_cnt: usize,
    total_cycles: usize,
    tracing_enabled: bool,
    oam_dma_state: OamDmaState,
    dmc_dma_state: DmcDmaState,
}

fn create_controller_2(use_zapper: bool) -> Controller2 {
    if use_zapper {
        Controller2::zapper()
    } else {
        Controller2::nes_controller()
    }
}

impl System {
    pub fn new(mapper: MapperBox, use_zapper: bool) -> Self {
        Self {
            cpu: Cpu::new(),
            nes_ram: [0; 2048],
            ppu: Ppu::new(),
            apu: Apu::new(),
            mapper,
            controller1: NesController::new(1),
            controller2: create_controller_2(use_zapper),
            cycles_cnt: 0,
            total_cycles: 0,
            tracing_enabled: false,
            oam_dma_state: OamDmaState::NotRunning,
            dmc_dma_state: DmcDmaState::NotRunning,
            open_bus_value: 0,
        }
    }

    pub fn reset(&mut self) {
        self.cpu = Cpu::new();
        self.nes_ram.fill(0);
        self.ppu = Ppu::new();
        self.apu = Apu::new();
        self.mapper.reset();
        self.controller1 = NesController::new(1);
        self.controller2 = create_controller_2(matches!(self.controller2, Controller2::Zapper(..)));
        self.open_bus_value = 0;
        self.cycles_cnt = 0;
        self.total_cycles = 0;
        self.oam_dma_state = OamDmaState::NotRunning;
        self.dmc_dma_state = DmcDmaState::NotRunning;
    }

    pub fn tick(&mut self, output: &mut Output) {
        let (cpu, bus) = self.split_mut(output);
        cpu.tick(bus);
    }

    pub fn enable_tracing(&mut self, value: bool) {
        self.tracing_enabled = value;
        self.cpu.enable_tracing(value);
        self.ppu.enable_tracing(value);
    }

    pub fn split_mut<'s>(&'s mut self, output: &'s mut Output) -> (&'s mut Cpu, Bus<'s>) {
        let bus = Bus::new(
            &mut self.nes_ram,
            &mut self.ppu,
            &mut self.apu,
            &mut self.mapper,
            &mut self.controller1,
            &mut self.controller2,
            &mut self.open_bus_value,
            &mut self.total_cycles,
            &mut self.oam_dma_state,
            &mut self.dmc_dma_state,
            output,
            self.tracing_enabled,
        );

        (&mut self.cpu, bus)
    }

    pub fn cpu(&self) -> &Cpu {
        &self.cpu
    }

    pub fn cpu_mut(&mut self) -> &mut Cpu {
        &mut self.cpu
    }

    pub fn mapper(&self) -> &dyn Mapper {
        self.mapper.as_ref()
    }

    pub fn mapper_mut(&mut self) -> &mut dyn Mapper {
        self.mapper.as_mut()
    }

    pub fn ram(&self) -> &NesRam {
        &self.nes_ram
    }

    pub fn ram_mut(&mut self) -> &mut NesRam {
        &mut self.nes_ram
    }

    pub fn ppu(&self) -> &Ppu {
        &self.ppu
    }

    pub fn ppu_mut(&mut self) -> &mut Ppu {
        &mut self.ppu
    }

    /// Helper to allow calling `vram_write` from outside, since it's impossible to split borrow
    /// of `ppu` and `mapper`.
    pub fn ppu_vram_write(&mut self, address: u16, value: u8) {
        self.ppu.vram_write(address, value, self.mapper.as_mut());
    }

    pub fn apu_mut(&mut self) -> &mut Apu {
        &mut self.apu
    }

    pub fn controller1_mut(&mut self) -> &mut NesController {
        &mut self.controller1
    }

    pub fn controller2_mut(&mut self) -> Option<&mut NesController> {
        match &mut self.controller2 {
            Controller2::NesController(ctrl) => Some(ctrl),
            Controller2::Zapper(_) => None,
        }
    }

    pub fn zapper_mut(&mut self) -> Option<&mut Zapper> {
        match &mut self.controller2 {
            Controller2::Zapper(zapper) => Some(zapper),
            Controller2::NesController(_) => None,
        }
    }

    pub fn set_zapper_input(&mut self, position: Option<(usize, usize)>, trigger_pressed: bool) {
        if let Some(zapper) = self.zapper_mut() {
            zapper.set_input(position, trigger_pressed);
            self.ppu.set_zapper_position(position);
        }
    }
}

/// Helper struct that exposes some fields of `System` as pointers.
///
/// Used by the scripting engine.
pub struct SystemFields {
    pub system: *mut System,
    pub cpu: *mut Cpu,
    pub ram: *mut NesRam,
    pub controller1: *mut NesController,
    pub controller2: Option<*mut NesController>,
}

impl SystemFields {
    pub fn new(system: &mut System) -> Self {
        SystemFields {
            system: system as *mut System,
            cpu: &raw mut system.cpu,
            ram: &raw mut system.nes_ram,
            controller1: &raw mut system.controller1,
            controller2: match &mut system.controller2 {
                Controller2::NesController(ctrl) => Some(&raw mut *ctrl),
                Controller2::Zapper(..) => None,
            },
        }
    }
}

fn default_1() -> NesController {
    NesController::new(1)
}

fn deserialize_ctrl_2<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Controller2, D::Error> {
    let use_zapper = bool::deserialize(deserializer)?;
    Ok(create_controller_2(use_zapper))
}

fn serialize_ctrl_2<S: Serializer>(value: &Controller2, serializer: S) -> Result<S::Ok, S::Error> {
    let use_zapper = matches!(value, Controller2::Zapper(..));
    serializer.serialize_bool(use_zapper)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum OamDmaState {
    NotRunning,
    Starting {
        cnt: usize,
        address: u16,
        needs_alignment: bool,
    },
    Aligning {
        cnt: usize,
        address: u16,
    },
    Reading {
        cnt: usize,
        address: u16,
    },
    Writing {
        cnt: usize,
        address: u16,
        data: u8,
    },
}

impl OamDmaState {
    pub fn is_running(&self) -> bool {
        !matches!(self, OamDmaState::NotRunning)
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug, Serialize, Deserialize)]
pub enum DmcDmaState {
    NotRunning,
    Halt { address: u16 },
    Dummy { address: u16 },
    Alignment { address: u16 },
    Read { address: u16 },
}

impl DmcDmaState {
    pub fn is_running(&self) -> bool {
        !matches!(self, DmcDmaState::NotRunning)
    }
}
