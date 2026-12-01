use log::trace;

use crate::{
    Mapper,
    arch::{
        apu::Apu,
        controller::NesController,
        mappers::mapper::MapperBox,
        ppu::Ppu,
        system::{DmcDmaState, NesRam, OamDmaState},
        zapper::Zapper,
    },
    utils::bit_utils::to_u16,
};

pub enum Controller2 {
    NesController(NesController),
    Zapper(Zapper),
}

impl Controller2 {
    pub fn nes_controller() -> Self {
        Controller2::NesController(NesController::new(2))
    }

    pub fn zapper() -> Self {
        Controller2::Zapper(Zapper::new())
    }

    pub fn reset(&mut self) {
        match self {
            Controller2::NesController(c) => c.reset(),
            Controller2::Zapper(c) => c.reset(),
        }
    }
}

pub struct Bus<'a> {
    nes_ram: &'a mut NesRam,
    ppu: &'a mut Ppu,
    apu: &'a mut Apu,
    mapper: &'a mut MapperBox,
    controller1: &'a mut NesController,
    controller2: &'a mut Controller2,
    open_bus_value: &'a mut u8,
    total_cycles: &'a mut usize,
    oam_dma_state: &'a mut OamDmaState,
    dmc_dma_state: &'a mut DmcDmaState,
    cycles_cnt: usize,
    tracing_enabled: bool,
}

impl<'a> Bus<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        nes_ram: &'a mut NesRam,
        ppu: &'a mut Ppu,
        apu: &'a mut Apu,
        mapper: &'a mut MapperBox,
        controller1: &'a mut NesController,
        controller2: &'a mut Controller2,
        open_bus_value: &'a mut u8,
        total_cycles: &'a mut usize,
        oam_dma_state: &'a mut OamDmaState,
        dmc_dma_state: &'a mut DmcDmaState,
        tracing_enabled: bool,
    ) -> Self {
        Self {
            nes_ram,
            ppu,
            apu,
            mapper,
            controller1,
            controller2,
            open_bus_value,
            cycles_cnt: 0,
            total_cycles,
            tracing_enabled,
            oam_dma_state,
            dmc_dma_state,
        }
    }

    pub fn tick_ended(&mut self, exp: u8) -> Option<usize> {
        let exp = exp as usize;

        if self.cycles_cnt != exp {
            Some(self.cycles_cnt)
        } else {
            None
        }
    }

    pub fn total_cycles(&self) -> usize {
        *self.total_cycles
    }

    pub fn push(&mut self, sp: u8, val: u8) {
        let sp = sp as u16 + 0x0100;
        self.write(sp, val);
    }

    pub fn pop(&mut self, sp: u8) -> u8 {
        let sp = sp as u16 + 0x0100;
        self.read(sp)
    }

    fn controller2_mut(&mut self) -> Option<&mut NesController> {
        match &mut self.controller2 {
            Controller2::NesController(ctrl) => Some(ctrl),
            Controller2::Zapper(_) => None,
        }
    }

    pub fn burn_cycle_from_cpu(&mut self) {
        self.do_internal_cycle();
    }

    fn burn_cycle_from_bus(&mut self) {
        self.do_internal_cycle();
    }

    fn do_internal_cycle(&mut self) {
        self.cycles_cnt += 1;
        *self.total_cycles += 1;

        let mapper = self.mapper.as_mut();
        if self.tracing_enabled {
            trace!("Advancing PPU x 3 AND APU x 1");
        }
        for _ in 0..3 {
            self.ppu.tick(mapper);
        }

        self.apu_tick();
    }

    fn apu_tick(&mut self) {
        self.apu.tick();

        let dmc = self.apu.dmc();

        if *self.dmc_dma_state == DmcDmaState::NotRunning && dmc.needs_dma() {
            *self.dmc_dma_state = DmcDmaState::Halt {
                address: dmc.current_address(),
            };
        }
    }

    /// Peek the value at the given address without affecting the open bus value or triggering
    /// side effects.
    pub fn peek(&self, address: u16) -> u8 {
        match address {
            0x0000..=0x1FFF => self.nes_ram[(address & 0x7FF) as usize],
            0x6000..=0xFFFF => self.mapper.fetch_cpu(address),
            0x2002 => self.ppu.status_bits_shadow(),
            0x2007 => self.ppu.vram_buffer_shadow(self.mapper.as_ref()),
            0x4016 => self.controller1.peek_state(),
            0x4017 => match &self.controller2 {
                Controller2::NesController(ctrl) => ctrl.peek_state(),
                Controller2::Zapper(zapper) => zapper.read(self.ppu.zapper_light_detected()),
            },
            _ => *self.open_bus_value,
        }
    }

    /// Fetch the value at the given address, updating the open bus value and triggering side
    /// effects.
    pub fn read(&mut self, address: u16) -> u8 {
        let mut update_open_bus = true;
        let value = match address {
            0x0000..=0x1FFF => {
                let ind = address & 0b0000_0111_1111_1111;
                self.nes_ram[ind as usize]
            }
            0x2000..=0x3FFF => {
                let ind = (address & 0b0000_0000_0000_0111) as u8;
                self.ppu.cpu_read(ind, self.mapper.as_ref())
            }
            0x4000..=0x4017 => {
                if address == 0x4016 {
                    let data = self.controller1.read();
                    (data & 0b0001_1111) | (*self.open_bus_value & 0b1110_0000)
                } else if address == 0x4017 {
                    let data = match &mut self.controller2 {
                        Controller2::NesController(ctrl) => ctrl.read(),
                        Controller2::Zapper(zapper) => {
                            zapper.read(self.ppu.zapper_light_detected())
                        }
                    };
                    (data & 0b0001_1111) | (*self.open_bus_value & 0b1110_0000)
                } else if address == 0x4015 {
                    update_open_bus = false;
                    let ind = address & 0b1111_1111;
                    self.apu.cpu_read(ind, *self.open_bus_value)
                } else {
                    update_open_bus = false;
                    *self.open_bus_value
                }
            }
            0x4018..=0x5FFF => {
                update_open_bus = false;
                *self.open_bus_value
            }
            0x6000..=0xFFFF => {
                self.mapper.fetch_cpu(address)
                // TODO
                // self.open_bus_value
            }
        };
        if update_open_bus {
            *self.open_bus_value = value;
        }
        if self.tracing_enabled {
            trace!(
                "Fetch from bus, ADDRESS = {:#06X}, VALUE = {:#04X}",
                address, value
            );
        }
        self.burn_cycle_from_bus();
        value
    }

    /// Store the value at the given address, updating the open bus value and triggering side
    /// effects.
    pub fn write(&mut self, address: u16, val: u8) {
        if self.tracing_enabled {
            trace!(
                "Store in bus, ADDRESS = {:#06X}, VALUE = {:#04X}",
                address, val
            );
        }

        *self.open_bus_value = val;

        self.burn_cycle_from_bus();

        match address {
            0x0000..=0x1FFF => {
                let ind = address & 0b0000_0111_1111_1111;
                self.nes_ram[ind as usize] = val;
            }
            0x2000..=0x3FFF => {
                let ind = address & 0b0000_0000_0000_0111;
                self.ppu.cpu_write(ind as u8, val, self.mapper.as_mut());
            }
            0x4000..=0x4017 => {
                if address == 0x4016 {
                    self.controller1.write(val);
                    if let Some(ctrl) = self.controller2_mut() {
                        ctrl.write(val)
                    };
                } else if address == 0x4014 {
                    let address = (val as u16) << 8;
                    // DMA implementation

                    let state = OamDmaState::Starting {
                        cnt: 255,
                        address,
                        needs_alignment: !self.total_cycles.is_multiple_of(2),
                    };

                    *self.oam_dma_state = state;
                } else {
                    let ind = address & 0b1111_1111;
                    self.apu.cpu_write(ind as u8, val);
                }
            }
            0x4018..=0x401F => {
                // do nothing here
            }
            0x4020..=0xFFFF => {
                self.mapper.store_cpu(address, val);
            }
        };
    }

    /// Simulates a dummy read from the bus, which is used in certain addressing modes to account
    /// for the extra cycle when crossing a page boundary.
    ///
    /// It returns the final address after adding the offset and a flag indicating whether a page
    /// boundary was crossed (1 if crossed, 0 otherwise).
    pub fn perform_dummy_read(
        &mut self,
        low: u8,
        high: u8,
        offset: u8,
        is_write: bool,
    ) -> DummyReadResult {
        let base = to_u16(low, high);
        let raw_addr = base.wrapping_add(offset as u16);
        let boundary_crossed = low.overflowing_add(offset).1;
        let dummy_addr = (base & 0b1111_1111_0000_0000) | (raw_addr & 0b0000_0000_1111_1111);

        // dummy read
        // if boundary is crossed, do a dummy read in any case at the wrong address, else
        // only write instructions do a dummy read to the same address
        if boundary_crossed || is_write {
            let _ = self.read(dummy_addr);
        }
        DummyReadResult::new(raw_addr, boundary_crossed)
    }

    pub(crate) fn oam_dma_state(&self) -> &OamDmaState {
        self.oam_dma_state
    }

    pub(crate) fn dmc_dma_state(&self) -> &DmcDmaState {
        self.dmc_dma_state
    }

    pub(crate) fn oam_dma_state_mut(&mut self) -> &mut OamDmaState {
        self.oam_dma_state
    }

    pub(crate) fn dmc_dma_state_mut(&mut self) -> &mut DmcDmaState {
        self.dmc_dma_state
    }

    pub(crate) fn ppu_mut(&mut self) -> &mut Ppu {
        self.ppu
    }

    pub(crate) fn apu(&self) -> &Apu {
        self.apu
    }

    pub(crate) fn apu_mut(&mut self) -> &mut Apu {
        self.apu
    }

    pub(crate) fn mapper(&self) -> &dyn Mapper {
        self.mapper.as_ref()
    }
}

pub struct DummyReadResult {
    address: u16,
    page_boundary_crossed: bool,
}

impl DummyReadResult {
    fn new(address: u16, page_boundary_crossed: bool) -> Self {
        Self {
            address,
            page_boundary_crossed,
        }
    }

    pub fn address(&self) -> u16 {
        self.address
    }

    pub fn page_boundary_crossed(&self) -> bool {
        self.page_boundary_crossed
    }

    pub fn page_boundary_crossed_as_u8(&self) -> u8 {
        self.page_boundary_crossed as u8
    }
}
