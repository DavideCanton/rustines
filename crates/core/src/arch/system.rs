use rustines_macro::Memento;

use crate::{
    Apu, AudioOutput, AudioOutputBox, Controller2, Cpu, Mapper, MapperBox, MementoReadable,
    MementoReader, MementoResult, MementoWriteable, MementoWriter, NesController, Ppu, VideoOutput,
    VideoOutputBox,
    arch::{bus::Bus, zapper::Zapper},
};

pub type NesRam = [u8; 2048];

pub struct Output {
    video: VideoOutputBox,
    audio: AudioOutputBox,
}

impl Output {
    pub fn new(video: VideoOutputBox, audio: AudioOutputBox) -> Self {
        Self { video, audio }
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
}

#[derive(Memento)]
pub struct System {
    #[memento(fill)]
    cpu: Cpu,
    #[memento]
    nes_ram: NesRam,
    #[memento(fill)]
    ppu: Ppu,
    #[memento(fill)]
    apu: Apu,
    #[memento(fill)]
    mapper: MapperBox,
    controller1: NesController,
    controller2: Controller2,
    #[memento]
    open_bus_value: u8,
    #[memento]
    cycles_cnt: usize,
    #[memento]
    total_cycles: usize,
    #[memento]
    tracing_enabled: bool,
    #[memento]
    oam_dma_state: OamDmaState,
    #[memento]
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
    pub fn new(audio_sample_rate: u64, mapper: MapperBox, use_zapper: bool) -> Self {
        Self {
            cpu: Cpu::new(),
            nes_ram: [0; 2048],
            ppu: Ppu::new(),
            apu: Apu::new(audio_sample_rate),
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
        self.apu = Apu::new(self.apu.sample_rate());
        self.mapper.reset();
        self.controller1 = NesController::new(1);
        self.controller2 = create_controller_2(matches!(self.controller2, Controller2::Zapper(..)));
        self.open_bus_value = 0;
        self.cycles_cnt = 0;
        self.total_cycles = 0;
        self.oam_dma_state = OamDmaState::NotRunning;
        self.dmc_dma_state = DmcDmaState::NotRunning;
    }

    pub fn tick(&mut self, output: &mut Output) -> bool {
        let (cpu, bus) = self.split_mut(output);
        cpu.tick(bus);

        self.ppu.frame_ready()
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

    pub fn mapper_ref(&self) -> &dyn Mapper {
        self.mapper.as_ref()
    }

    pub fn ppu(&self) -> &Ppu {
        &self.ppu
    }

    pub fn ppu_mut(&mut self) -> &mut Ppu {
        &mut self.ppu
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

    pub fn current_frame(&self) -> u64 {
        self.ppu.current_frame()
    }

    pub fn clear_frame_ready(&mut self) {
        self.ppu.clear_frame_ready();
    }

    pub fn set_prg_ram(&mut self, decoded: &[u8]) {
        self.mapper.set_prg_ram(decoded);
    }
}

#[derive(Clone, Copy, Debug)]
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

impl MementoWriteable for OamDmaState {
    fn write_memento(&self, writer: &mut MementoWriter) {
        match self {
            OamDmaState::NotRunning => 0u8.write_memento(writer),
            OamDmaState::Starting {
                cnt,
                address,
                needs_alignment,
            } => {
                1u8.write_memento(writer);
                cnt.write_memento(writer);
                address.write_memento(writer);
                needs_alignment.write_memento(writer);
            }
            OamDmaState::Aligning { cnt, address } => {
                2u8.write_memento(writer);
                cnt.write_memento(writer);
                address.write_memento(writer);
            }
            OamDmaState::Reading { cnt, address } => {
                3u8.write_memento(writer);
                cnt.write_memento(writer);
                address.write_memento(writer);
            }
            OamDmaState::Writing { cnt, address, data } => {
                4u8.write_memento(writer);
                cnt.write_memento(writer);
                address.write_memento(writer);
                data.write_memento(writer);
            }
        }
    }
}

impl MementoReadable for OamDmaState {
    fn read_memento(reader: &mut MementoReader) -> MementoResult<Self> {
        match reader.read_memento::<u8>()? {
            0 => Ok(OamDmaState::NotRunning),
            1 => Ok(OamDmaState::Starting {
                cnt: reader.read_memento()?,
                address: reader.read_memento()?,
                needs_alignment: reader.read_memento()?,
            }),
            2 => Ok(OamDmaState::Aligning {
                cnt: reader.read_memento()?,
                address: reader.read_memento()?,
            }),
            3 => Ok(OamDmaState::Reading {
                cnt: reader.read_memento()?,
                address: reader.read_memento()?,
            }),
            4 => Ok(OamDmaState::Writing {
                cnt: reader.read_memento()?,
                address: reader.read_memento()?,
                data: reader.read_memento()?,
            }),
            v => Err(reader.read_error(v.to_string())),
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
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

impl MementoWriteable for DmcDmaState {
    fn write_memento(&self, writer: &mut MementoWriter) {
        match self {
            DmcDmaState::NotRunning => 0u8.write_memento(writer),
            DmcDmaState::Halt { address } => {
                1u8.write_memento(writer);
                address.write_memento(writer);
            }
            DmcDmaState::Dummy { address } => {
                2u8.write_memento(writer);
                address.write_memento(writer);
            }
            DmcDmaState::Alignment { address } => {
                3u8.write_memento(writer);
                address.write_memento(writer);
            }
            DmcDmaState::Read { address } => {
                4u8.write_memento(writer);
                address.write_memento(writer);
            }
        }
    }
}
impl MementoReadable for DmcDmaState {
    fn read_memento(reader: &mut MementoReader) -> MementoResult<Self> {
        match reader.read_memento::<u8>()? {
            0 => Ok(DmcDmaState::NotRunning),
            1 => Ok(DmcDmaState::Halt {
                address: reader.read_memento()?,
            }),
            2 => Ok(DmcDmaState::Dummy {
                address: reader.read_memento()?,
            }),
            3 => Ok(DmcDmaState::Alignment {
                address: reader.read_memento()?,
            }),
            4 => Ok(DmcDmaState::Read {
                address: reader.read_memento()?,
            }),
            v => Err(reader.read_error(v.to_string())),
        }
    }
}
