use bytemuck::Zeroable;

use crate::{
    System,
    arch::{
        mappers::mapper_factory::instantiate_mapper,
        rom_structs::{CHR_ROM_BANK_SIZE, HEADER, INesHeader, PRG_ROM_BANK_SIZE},
        system::Output,
    },
};

pub fn setup_tests() -> System {
    let mut header = INesHeader::zeroed();

    header.header = *HEADER;
    header.prg_rom_banks = 1;
    header.chr_rom_banks = 1;

    let mapper =
        instantiate_mapper(&header, vec![0; PRG_ROM_BANK_SIZE + CHR_ROM_BANK_SIZE]).unwrap();

    let mut system = System::new(mapper, false);

    let mut output = Output::empty();
    system.split_mut(&mut output).0.registers.pc = 0x100;

    system
}
