# NES Emulator Architecture

This document describes the relationships between the core components of the Rustines NES emulator.

## Component Overview

| Component     | Crate           | Type   | Description                                             |
| ------------- | --------------- | ------ | ------------------------------------------------------- |
| `App`         | `rustines_gui`  | Struct | Main application entry point, manages state transitions |
| `CPU`         | `rustines_core` | Struct | 6502 CPU emulator, executes instructions                |
| `Bus`         | `rustines_core` | Struct | System bus connecting all hardware components           |
| `PPU`         | `rustines_core` | Struct | Picture Processing Unit, handles graphics rendering     |
| `APU`         | `rustines_core` | Struct | Audio Processing Unit, handles sound generation         |
| `Mapper`      | `rustines_core` | Trait  | Memory mapper interface for different NES cartridges    |
| `Renderer`    | `rustines_core` | Trait  | Rendering interface for pixel output                    |
| `AudioOutput` | `rustines_core` | Trait  | Audio output interface for sound playback               |

## Architecture Diagram

```mermaid
graph LR
    subgraph GUI["GUI Layer (rustines_gui)"]
        App["App"]
    end

    subgraph Core["Core Layer (rustines_core)"]
        CPU["CPU"]
        Bus["Bus"]
        PPU["PPU"]
        APU["APU"]
    end

    subgraph Traits["Traits"]
        Mapper["Mapper (trait)"]
        Renderer["Renderer (trait)"]
        AudioOutput["AudioOutput (trait)"]
    end

    subgraph Implementations["Implementations"]
        MapperN["Mapper0..N"]
        PixelsRenderer["PixelsRenderer"]
        CpalOutput["CpalOutput"]
    end
    
    App -->|"contains"| CPU
    App -->|"contains"| Bus

    Bus -->|"owns"| PPU
    Bus -->|"owns"| APU
    Bus -->|"owns"| Mapper

    CPU -->|"reads/writes"| Bus
    CPU -->|"polls IRQ from"| APU
    CPU -->|"polls IRQ from"| Mapper

    PPU -->|"owns"| Renderer
    PPU -->|"calls"| Mapper
    APU -->|"owns"| AudioOutput    

    Mapper -->|"implemented by"| MapperN

    Renderer -->|"implemented by"| PixelsRenderer

    AudioOutput -->|"implemented by"| CpalOutput

    style App fill:#e1f5fe
    style CPU fill:#fff9c4
    style Bus fill:#fff9c4
    style PPU fill:#fff9c4
    style APU fill:#fff9c4
    style Mapper fill:#e8f5e9
    style Renderer fill:#e8f5e9
    style AudioOutput fill:#e8f5e9
```

## Component Descriptions

### App

The top-level application struct that manages the state machine. It delegates all emulation logic to the `RunningState`, which holds the `CPU`, `Bus`, and all other hardware components.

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
- **APU access**: Register reads/writes at $4000-$4017
- **Controller access**: Joypad state at $4016-$4017
- **Internal cycles**: Burns 3 PPU cycles + 1 APU cycle per CPU cycle

### PPU

The Picture Processing Unit that handles all graphics:

- Renders backgrounds and sprites
- Manages VRAM, OAM, and palettes
- Processes scroll and control registers
- Delegates pixel rendering to the `Renderer` trait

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

### Renderer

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
    PPU["PPU"] -->|"render_pixel()"| Renderer["Renderer trait"]
    Renderer -->|"implemented by"| Pixels["PixelsRenderer"]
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
    CPU["CPU"] -->|"tick()"\nread/write/peek| Bus["Bus"]
    Bus -->|"route to"| PPU2["PPU"]
    Bus -->|"route to"| APU2["APU"]
    Bus -->|"route to"| Mapper2["Mapper"]
    Bus -->|"route to"| RAM["NES RAM"]
    Bus -->|"route to"| Controllers["Controllers"]
```

## Key Interactions

1. **CPU ↔ Bus**: The CPU reads instructions and data from, and writes data to, the Bus. Each CPU cycle may burn additional cycles for internal operations.

2. **Bus ↔ PPU**: The Bus routes PPU register accesses ($2000-$3FFF) and VRAM operations. The PPU also triggers NMIs to the CPU.

3. **Bus ↔ APU**: The Bus routes APU register accesses ($4000-$4017). The APU can trigger IRQs through the DMC channel or frame counter.

4. **Bus ↔ Mapper**: The Bus delegates all memory accesses above $6000 to the Mapper. The Mapper handles PRG ROM/RAM banking and CHR ROM/RAM mapping.

5. **PPU → Renderer**: The PPU calls the Renderer trait for each pixel during the visible scanline period.

6. **APU → AudioOutput**: The APU pushes mixed and filtered audio samples to the AudioOutput trait at the configured sample rate.
