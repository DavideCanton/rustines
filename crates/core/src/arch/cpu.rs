use log::warn;
use serde::{Deserialize, Serialize};

use crate::{
    arch::{
        bus::{Bus, DummyReadResult},
        instr_tracer::InstructionTracer,
        instrs::instr_table::INSTR_TABLE,
        registers::*,
        system::{DmcDmaState, OamDmaState},
    },
    utils::bit_utils::*,
};

#[derive(Serialize, Deserialize)]
pub struct Cpu {
    pub(crate) registers: Registers,
    clock: u64,
    pub(crate) pending_irq_execution: bool,
    pub(crate) pending_nmi_execution: bool,
    pub(crate) pending_rst_execution: bool,
    tracer: InstructionTracer,
}

impl Cpu {
    pub(crate) fn new() -> Self {
        Cpu {
            registers: Registers::new(),
            clock: 0,
            pending_irq_execution: false,
            pending_nmi_execution: false,
            pending_rst_execution: true,
            tracer: InstructionTracer::new(),
        }
    }

    pub(crate) fn tick(&mut self, mut bus: Bus) {
        if bus.oam_dma_state.is_running() {
            self.run_oam_dma_cycle(&mut bus);
            return;
        }

        if bus.dmc_dma_state.is_running() {
            self.run_dmc_dma_cycle(&mut bus);
            return;
        }

        if let Some(value) = self.handle_interrupts(&mut bus) {
            self.clock += value as u64;
            return;
        }

        let pc = self.registers.pc;
        let opcode = bus.read(self.registers.pc);

        self.poll_irq(&bus, self.registers.get_i());

        let instr = &INSTR_TABLE[opcode as usize];

        self.tracer
            .trace_instruction(&self.registers, self.clock, &bus, instr);

        self.registers.pc = self.registers.pc.wrapping_add(1);

        let cycles = (instr.fun)(self, &mut bus);

        self.clock += cycles as u64;

        if let Some(cnt) = bus.tick_ended(cycles) {
            warn!(
                "Bus tick count mismatch: expected {}, got {}, pc = {:#06X}, opcode = {:#04X}, instr = {}",
                cycles, cnt, pc, opcode, instr.fname,
            );
        }

        self.poll_nmi(&mut bus);
    }

    pub fn burn_internal_cycle(&mut self, bus: &mut Bus) {
        bus.burn_cycle_from_cpu();
    }

    pub fn push16(&mut self, bus: &mut Bus, v: u16) {
        let (low, high) = to_u8_lh(v);

        self.push8(bus, high);
        self.push8(bus, low);
    }

    pub fn push8(&mut self, bus: &mut Bus, v: u8) {
        bus.push(self.registers.sp, v);
        self.registers.sp = self.registers.sp.wrapping_sub(1);
    }

    pub fn pop8(&mut self, bus: &mut Bus) -> u8 {
        self.registers.sp = self.registers.sp.wrapping_add(1);
        bus.pop(self.registers.sp)
    }

    pub fn pop16(&mut self, bus: &mut Bus) -> u16 {
        let low = self.pop8(bus);
        let high = self.pop8(bus);

        to_u16(low, high)
    }

    #[cfg(test)]
    pub fn peek8(&self, bus: &mut Bus) -> u8 {
        bus.pop(self.registers.sp.wrapping_add(1))
    }

    // decode functions

    pub fn decode_absolute(&mut self, bus: &mut Bus) -> u16 {
        let low = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);

        let high = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);

        to_u16(low, high)
    }

    pub fn decode_immediate(&mut self, bus: &mut Bus) -> u8 {
        let val = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);
        val
    }

    pub fn decode_zeropage(&mut self, bus: &mut Bus) -> u8 {
        let val = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);
        val
    }

    pub fn decode_absolute_indexed(
        &mut self,
        bus: &mut Bus,
        offset: u8,
        is_write: bool,
    ) -> DummyReadResult {
        let low = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);

        let high = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);

        bus.perform_dummy_read(low, high, offset, is_write)
    }

    pub fn decode_zeropage_indexed(&mut self, bus: &mut Bus, offset: u8) -> u8 {
        let addr = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);

        self.burn_internal_cycle(bus);

        addr.wrapping_add(offset)
    }

    pub fn decode_indexed_indirect(&mut self, bus: &mut Bus) -> u16 {
        let base = bus.read(self.registers.pc);
        self.registers.pc = self.registers.pc.wrapping_add(1);

        self.burn_internal_cycle(bus);

        let op = (base.wrapping_add(self.registers.x_reg)) as u16 & 0b1111_1111;
        let low = bus.read(op);
        let high = bus.read((op + 1) & 0b1111_1111);

        to_u16(low, high)
    }

    pub fn decode_indirect_indexed(&mut self, bus: &mut Bus, is_write: bool) -> DummyReadResult {
        let op = bus.read(self.registers.pc) as u16;
        self.registers.pc = self.registers.pc.wrapping_add(1);

        let low = bus.read(op);
        let high = bus.read((op + 1) & 0b1111_1111);

        bus.perform_dummy_read(low, high, self.registers.y_reg, is_write)
    }

    pub fn enable_tracing(&mut self, tracing_enabled: bool) {
        self.tracer.enable_tracing(tracing_enabled);
    }

    pub fn registers(&self) -> &Registers {
        &self.registers
    }

    pub fn registers_mut(&mut self) -> &mut Registers {
        &mut self.registers
    }

    fn save_state_before_interrupt(&mut self, bus: &mut Bus) {
        let pc = self.registers.pc;
        self.push16(bus, pc);

        let p = self.registers.get_p_force_b(false);
        self.push8(bus, p);
        self.registers.set_i(true);
    }

    fn perform_irq(&mut self, bus: &mut Bus) -> u8 {
        bus.read(self.registers.pc);
        bus.read(self.registers.pc);

        self.save_state_before_interrupt(bus);

        let low = bus.read(0xFFFE);
        let high = bus.read(0xFFFF);

        let irq_address = to_u16(low, high);
        self.tracer
            .trace_interrupt("IRQ", irq_address, &self.registers, self.clock);

        self.registers.pc = irq_address;

        7
    }

    fn perform_nmi(&mut self, bus: &mut Bus) -> u8 {
        bus.read(self.registers.pc);
        bus.read(self.registers.pc);

        self.save_state_before_interrupt(bus);

        let low = bus.read(0xFFFA);
        let high = bus.read(0xFFFB);

        let nmi_address = to_u16(low, high);
        self.tracer
            .trace_interrupt("NMI", nmi_address, &self.registers, self.clock);

        self.registers.pc = nmi_address;

        7
    }

    fn perform_rst(&mut self, bus: &mut Bus) -> u8 {
        for _ in 0..5 {
            bus.burn_cycle_from_cpu();
        }

        let low = bus.read(0xFFFC);
        let high = bus.read(0xFFFD);

        let rst_address = to_u16(low, high);
        self.tracer
            .trace_interrupt("RST", rst_address, &self.registers, self.clock);

        self.registers.pc = rst_address;

        self.registers.set_i(true);
        self.registers.sp = self.registers.sp.wrapping_sub(3);

        7
    }

    fn handle_interrupts(&mut self, bus: &mut Bus) -> Option<u8> {
        if self.pending_rst_execution {
            self.pending_rst_execution = false;
            Some(self.perform_rst(bus))
        } else if self.pending_nmi_execution {
            self.clear_nmi(bus);
            Some(self.perform_nmi(bus))
        } else if self.pending_irq_execution {
            self.pending_irq_execution = false;
            Some(self.perform_irq(bus))
        } else {
            None
        }
    }

    pub fn clear_nmi(&mut self, bus: &mut Bus) {
        self.pending_nmi_execution = false;
        bus.ppu.clear_nmi();
    }

    pub fn poll_nmi(&mut self, bus: &mut Bus) {
        if bus.ppu.take_nmi_requested() {
            self.pending_nmi_execution = true;
        }
    }

    fn poll_irq(&mut self, bus: &Bus, irq_masked: bool) {
        let irq_line_low = bus.apu.irq_active() || bus.mapper.irq_active();

        if irq_line_low && !irq_masked {
            self.pending_irq_execution = true;
        }
    }

    fn run_oam_dma_cycle(&mut self, bus: &mut Bus) {
        use OamDmaState::*;

        let next_state = match *bus.oam_dma_state {
            Starting {
                cnt,
                address,
                needs_alignment,
            } => {
                bus.read(self.registers.pc);
                if needs_alignment {
                    Aligning { cnt, address }
                } else {
                    Reading { cnt, address }
                }
            }
            Aligning { cnt, address } => {
                bus.read(self.registers.pc);
                Reading { cnt, address }
            }
            Reading { address, cnt } => Writing {
                cnt,
                address,
                data: bus.read(address),
            },
            Writing { cnt, address, data } => {
                bus.write(0x2004, data);
                if cnt == 0 {
                    NotRunning
                } else {
                    Reading {
                        cnt: cnt - 1,
                        address: address.wrapping_add(1),
                    }
                }
            }
            NotRunning => unreachable!(),
        };

        *bus.oam_dma_state = next_state;
        self.clock += 1;
    }

    fn run_dmc_dma_cycle(&mut self, bus: &mut Bus) {
        use DmcDmaState::*;

        let next_state = match *bus.dmc_dma_state {
            Halt { address } => {
                bus.read(self.registers.pc);
                Dummy { address }
            }
            Dummy { address } => {
                bus.read(self.registers.pc);
                if bus.total_cycles().is_multiple_of(2) {
                    Alignment { address }
                } else {
                    Read { address }
                }
            }
            Alignment { address } => {
                bus.read(self.registers.pc);
                Read { address }
            }
            Read { address } => {
                let value = bus.read(address);
                bus.apu.dmc_mut().load_sample(value);
                NotRunning
            }
            NotRunning => unreachable!(),
        };

        *bus.dmc_dma_state = next_state;
        self.clock += 1;
    }
}

#[cfg(test)]
mod tests {
    use crate::arch::{arch_tests::setup_tests, system::Output};

    #[test]
    fn test_push_pop_peek() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        cpu.push8(&mut bus, 0xAB);

        assert_eq!(0xAB, cpu.peek8(&mut bus));

        let v = cpu.pop8(&mut bus);

        assert_eq!(0xAB, v);

        cpu.push8(&mut bus, 0xBC);
        cpu.push8(&mut bus, 0xCD);

        assert_eq!(0xCD, cpu.peek8(&mut bus));

        let v = cpu.pop8(&mut bus);

        assert_eq!(0xCD, v);

        assert_eq!(0xBC, cpu.peek8(&mut bus));

        let v = cpu.pop8(&mut bus);

        assert_eq!(0xBC, v);
    }

    #[test]
    fn test_decode_absolute() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        bus.write(cpu.registers.pc + 2, 0xab);
        cpu.registers.pc += 1;

        let addr = cpu.decode_absolute(&mut bus);

        assert_eq!(addr, 0xabcd);
    }

    #[test]
    fn test_decode_immediate() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        cpu.registers.pc += 1;

        let addr = cpu.decode_immediate(&mut bus);

        assert_eq!(addr, 0xcd);
    }

    #[test]
    fn test_decode_zeropage() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        cpu.registers.pc += 1;

        let addr = cpu.decode_zeropage(&mut bus);

        assert_eq!(addr, 0xcd);
    }

    #[test]
    fn test_decode_absolute_indexed() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        bus.write(cpu.registers.pc + 2, 0xab);
        cpu.registers.pc += 1;

        let result = cpu.decode_absolute_indexed(&mut bus, 0x10, false);

        assert_eq!(result.address(), 0xabdd);
    }

    #[test]
    fn test_decode_absolute_indexed_wrapping() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xfe);
        bus.write(cpu.registers.pc + 2, 0xff);
        cpu.registers.pc += 1;

        let result = cpu.decode_absolute_indexed(&mut bus, 0x10, false);

        assert_eq!(result.address(), 0x000e);
    }

    #[test]
    fn test_decode_zeropage_indexed() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        cpu.registers.pc += 1;

        let addr = cpu.decode_zeropage_indexed(&mut bus, 0x10);

        assert_eq!(addr, 0xdd);
    }

    #[test]
    fn test_decode_zeropage_indexed_wrapping() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xfe);
        cpu.registers.pc += 1;

        let addr = cpu.decode_zeropage_indexed(&mut bus, 0x10);

        assert_eq!(addr, 0x0e);
    }

    #[test]
    fn test_decode_indexed_indirect() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        cpu.registers.pc += 1;

        bus.write(0xdd, 0xcd);
        bus.write(0xde, 0xab);

        cpu.registers.x_reg = 0x10;

        let addr = cpu.decode_indexed_indirect(&mut bus);

        assert_eq!(addr, 0xabcd);
    }

    #[test]
    fn test_decode_indexed_indirect_wrapping() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xff);
        cpu.registers.pc += 1;

        bus.write(0x0f, 0xcd);
        bus.write(0x10, 0xab);

        cpu.registers.x_reg = 0x10;

        let addr = cpu.decode_indexed_indirect(&mut bus);

        assert_eq!(addr, 0xabcd);
    }

    #[test]
    fn test_decode_indirect_indexed() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        cpu.registers.pc += 1;

        bus.write(0xcd, 0xcd);
        bus.write(0xce, 0xab);

        cpu.registers.y_reg = 0x10;

        let result = cpu.decode_indirect_indexed(&mut bus, false);

        assert_eq!(result.address(), 0xabdd);
    }

    #[test]
    fn test_decode_indirect_indexed_wrapping() {
        let mut system = setup_tests();
        let mut output = Output::empty();
        let (cpu, mut bus) = system.split_mut(&mut output);

        bus.write(cpu.registers.pc + 1, 0xcd);
        cpu.registers.pc += 1;

        bus.write(0xcd, 0xfe);
        bus.write(0xce, 0xff);

        cpu.registers.y_reg = 0x10;

        let result = cpu.decode_indirect_indexed(&mut bus, false);

        assert_eq!(result.address(), 0x000e);
    }
}
