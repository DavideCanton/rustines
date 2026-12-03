# NES Emulator Architecture

This document describes the relationships between the core components of the Rustines NES emulator.

## Component Overview

| Component     | Crate           | Type   | Description                                              |
| ------------- | --------------- | ------ | -------------------------------------------------------- |
| `App`         | `rustines_gui`  | Struct | Main application entry point, manages state transitions  |
| `System`      | `rustines_core` | Struct | Top-level emulation system, owns all hardware components |
| `CPU`         | `rustines_core` | Struct | 6502 CPU emulator, executes instructions                 |
| `Bus`         | `rustines_core` | Struct | System bus connecting all hardware components            |
| `PPU`         | `rustines_core` | Struct | Picture Processing Unit, handles graphics rendering      |
| `APU`         | `rustines_core` | Struct | Audio Processing Unit, handles sound generation          |
| `Mapper`      | `rustines_core` | Trait  | Memory mapper interface for different NES cartridges     |
| `VideoOutput` | `rustines_core` | Trait  | Rendering interface for pixel output                     |
| `AudioOutput` | `rustines_core` | Trait  | Audio output interface for sound playback                |

## Architecture Diagram

```mermaid
graph LR
    subgraph GUI["GUI Layer (rustines_gui)"]
        App["App"]
    end

    subgraph Core["Core Layer (rustines_core)"]
        System["System"]
        CPU["CPU"]
        PPU["PPU"]
        APU["APU"]
        RAM["NES RAM"]
        Ctrl1["Controller 1"]
        Ctrl2["Controller 2"]
    end

    subgraph Traits["Traits"]
        MapperT["Mapper (trait)"]
        VideoOutput["VideoOutput (trait)"]
        AudioOutput["AudioOutput (trait)"]
    end

    subgraph Implementations["Implementations"]
        MapperN["Mapper0..N"]
        PixelsVideoOutput["PixelsVideoOutput"]
        CpalOutput["CpalOutput"]
    end
    
    App -->|"contains"| System

    System -->|"owns"| CPU
    System -->|"owns"| PPU
    System -->|"owns"| APU
    System -->|"owns"| MapperT
    System -->|"owns"| RAM
    System -->|"owns"| Ctrl1
    System -->|"owns"| Ctrl2

    PPU -->|"owns"| VideoOutput
    APU -->|"owns"| AudioOutput

    MapperT -->|"implemented by"| MapperN
    VideoOutput -->|"implemented by"| PixelsVideoOutput
    AudioOutput -->|"implemented by"| CpalOutput

    style App fill:#e1f5fe
    style System fill:#fff9c4
    style CPU fill:#fff9c4
    style PPU fill:#fff9c4
    style APU fill:#fff9c4
    style MapperT fill:#e8f5e9
    style VideoOutput fill:#e8f5e9
    style AudioOutput fill:#e8f5e9
```

## Component Descriptions

### App

The top-level application struct that manages the state machine. It delegates all emulation logic to the `RunningState`, which holds the `System` and manages the emulation loop.

### System

The top-level emulation system that owns all NES hardware components. It encapsulates the complete NES machine:

- **CPU**: The 6502 processor
- **PPU**: The Picture Processing Unit
- **APU**: The Audio Processing Unit
- **Mapper**: Cartridge memory mapper
- **NES RAM**: 2KB of internal RAM
- **Controllers**: Two controller inputs (standard or Zapper)
- **DMA states**: OAM and DMC DMA state machines

The `System` provides a `split_mut()` method that creates a temporary `Bus` reference to all its components, allowing the CPU to execute instructions with full access to the hardware. This design enables safe mutable borrowing by splitting the system into a CPU reference and a Bus reference.

### CPU

The 6502 CPU emulator. Each tick, the CPU:

1. Checks for DMA transfers (OAM and DMC)
2. Handles pending interrupts (NMI, IRQ, Reset)
3. Fetches and executes instructions via the Bus
4. Polls for NMI and IRQ conditions

### Bus

The central interconnect that owns the PPU, APU, and Mapper. It routes all memory and I/O operations:

- **CPU access**: `read()`, `write()`, `peek()` methods
- **PPU access**: VRAM reads/writes through the Mapper
- **APU access**: Register reads/writes at `$4000`-`$4017`
- **Controller access**: Joypad state at `$4016`-`$4017`
- **Internal cycles**: Burns 3 PPU cycles + 1 APU cycle per CPU cycle

### PPU

The Picture Processing Unit that handles all graphics:

- Renders backgrounds and sprites
- Manages VRAM, OAM, and palettes
- Processes scroll and control registers
- Delegates pixel rendering to the `VideoOutput` trait

### APU

The Audio Processing Unit that generates sound:

- Contains Pulse1, Pulse2, Triangle, Noise, and DMC channels
- Mixes and filters audio output
- Delegates audio samples to the `AudioOutput` trait
- Can trigger IRQs through the DMC channel or frame counter

### Mapper

A trait that handles cartridge-specific memory mapping:

- `fetch_cpu()` / `store_cpu()`: CPU memory access
- `fetch_ppu()` / `store_ppu()`: PPU memory access
- `mirroring_mode()`: Nametable mirroring configuration
- `irq_active()`: IRQ line status

### VideoOutput

A trait for rendering pixels to the display:

- `render_pixel()`: Called by PPU for each pixel
- `draw()`: Present the frame to the window
- `dump_frame()`: Export frame as PPM image

### AudioOutput

A trait for audio output:

- `push_sample()`: Receives audio samples from APU
- `sample_rate()`: Returns the output sample rate

## Data Flow

### Graphics Pipeline

```mermaid
flowchart LR
    PPU["PPU"] -->|"render_pixel()"| VideoOutput["VideoOutput trait"]
    VideoOutput -->|"implemented by"| Pixels["PixelsVideoOutput"]
    Pixels -->|"renders to"| Window["winit Window"]
```

### Audio Pipeline

```mermaid
flowchart LR
    APU["APU"] -->|"push_sample()"| AudioOut["AudioOutput trait"]
    AudioOut -->|"implemented by"| Cpal["CpalOutput"]
    Cpal -->|"plays via"| Speaker["Audio Device"]
```

### CPU Bus Interaction

```mermaid
flowchart TD
    System["System"] -->|"splits into"| CPU
    System["System"] -->|"splits into"| Bus
    CPU["CPU"] -->|"tick()"\nread/write/peek| Bus["Bus"]
    Bus -->|"route to"| PPU2["PPU"]
    Bus -->|"route to"| APU2["APU"]
    Bus -->|"route to"| Mapper2["Mapper"]
    Bus -->|"route to"| RAM["NES RAM"]
    Bus -->|"route to"| Controllers["Controllers"]
```

The `System` struct at every tick splits itself into two mutable parts: a `&mut CPU` and a view of the other fields, named `Bus`, containing all `&mut` references to fields of `System`. Then `cpu.tick(bus)` is invoked, so that the bus view can be used by the cpu as interface for read/write operations, that in turn are dispatched by the bus to the appropriate components.

## Key Interactions

1. **App → System**: The App delegates emulation to the `RunningState`, which owns the `System` and drives the main emulation loop.

2. **System → Bus**: The `System::split_mut()` method creates a temporary `Bus` that provides mutable access to all hardware components. This allows the CPU to tick with full hardware access while maintaining safe borrowing.

3. **CPU ↔ Bus**: The CPU reads instructions and data from, and writes data to, the Bus. Each CPU cycle may burn additional cycles for internal operations.

4. **Bus ↔ PPU**: The Bus routes PPU register accesses (`$2000`-`$3FFF`) and VRAM operations. The PPU also triggers NMIs to the CPU.

5. **Bus ↔ APU**: The Bus routes APU register accesses (`$4000`-`$4017`). The APU can trigger IRQs through the DMC channel or frame counter.

6. **Bus ↔ Mapper**: The Bus delegates all memory accesses above `$6000` to the Mapper. The Mapper handles PRG ROM/RAM banking and CHR ROM/RAM mapping.

7. **PPU → VideoOutput**: The PPU calls the VideoOutput trait for each pixel during the visible scanline period.

8. **APU → AudioOutput**: The APU pushes mixed and filtered audio samples to the AudioOutput trait at the configured sample rate.
