# NES Emulator Architecture

This document describes the relationships between the core components of the Rustines NES emulator.

## Component Overview

| Component           | Crate           | Type   | Description                                                   |
| ------------------- | --------------- | ------ | ------------------------------------------------------------- |
| `App`               | `rustines_gui`  | Struct | Main application entry point, manages state transitions       |
| `RunningState`      | `rustines_gui`  | Struct | Running state holding the `System`, drives the emulation loop |
| `System`            | `rustines_core` | Struct | Top-level emulation system, owns all hardware components      |
| `Cpu`               | `rustines_core` | Struct | 6502 CPU emulator, executes instructions                      |
| `Bus`               | `rustines_core` | Struct | Borrowed reference bus connecting all hardware components     |
| `Ppu`               | `rustines_core` | Struct | Picture Processing Unit, handles graphics rendering           |
| `Apu`               | `rustines_core` | Struct | Audio Processing Unit, handles sound generation               |
| `Mapper`            | `rustines_core` | Trait  | Memory mapper interface for different NES cartridges          |
| `VideoOutput`       | `rustines_core` | Trait  | Rendering interface for pixel output                          |
| `AudioOutput`       | `rustines_core` | Trait  | Audio output interface for sound playback                     |
| `Output`            | `rustines_core` | Struct | Wraps `VideoOutput` and `AudioOutput` for the running state   |
| `NesController`     | `rustines_core` | Struct | Standard NES controller input                                 |
| `Controller2`       | `rustines_core` | Enum   | Second controller: `NesController` or `Zapper`                |
| `Zapper`            | `rustines_core` | Struct | Light gun input device                                        |
| `OamDmaState`       | `rustines_core` | Enum   | OAM DMA state machine                                         |
| `DmcDmaState`       | `rustines_core` | Enum   | DMC DMA state machine                                         |
| `InstructionTracer` | `rustines_core` | Struct | Traces instruction execution for debugging                    |
| `NesRam`            | `rustines_core` | Type   | Type alias for `[u8; 2048]` — 2 KB of NES internal RAM        |

## Architecture Diagram

```mermaid
graph LR
    subgraph GUI["GUI Layer (rustines_gui)"]
        App["App"]
        RunningState["RunningState"]
    end

    subgraph Core["Core Layer (rustines_core)"]
        System["System"]
        Cpu["Cpu"]
        Ppu["Ppu"]
        Apu["Apu"]
        Ram["NES RAM"]
        Ctrl1["Controller 1"]
        Ctrl2["Controller 2 / Zapper"]
        OamDma["OAM DMA State"]
        DmcDma["DMC DMA State"]
    end

    subgraph BusLayer["Bus Layer"]
        Bus["Bus"]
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

    subgraph OutputLayer["Output Layer"]
        Output["Output"]
    end

    App -->|"contains"| RunningState
    RunningState -->|"contains"| System
    RunningState -->|"contains"| Output

    System -->|"owns"| Cpu
    System -->|"owns"| Ppu
    System -->|"owns"| Apu
    System -->|"owns"| MapperT
    System -->|"owns"| Ram
    System -->|"owns"| Ctrl1
    System -->|"owns"| Ctrl2
    System -->|"owns"| OamDma
    System -->|"owns"| DmcDma

    Output -->|"owns"| VideoOutput
    Output -->|"owns"| AudioOutput

    System -->|"splits into"| Bus
    Bus -->|"routes to"| Ppu
    Bus -->|"routes to"| Apu
    Bus -->|"routes to"| MapperT
    Bus -->|"routes to"| Ram
    Bus -->|"routes to"| Ctrl1
    Bus -->|"routes to"| Ctrl2

    MapperT -->|"implemented by"| MapperN
    VideoOutput -->|"implemented by"| PixelsVideoOutput
    AudioOutput -->|"implemented by"| CpalOutput

    style App fill:#e1f5fe
    style RunningState fill:#e1f5fe
    style System fill:#fff9c4
    style Cpu fill:#fff9c4
    style Ppu fill:#fff9c4
    style Apu fill:#fff9c4
    style MapperT fill:#e8f5e9
    style VideoOutput fill:#e8f5e9
    style AudioOutput fill:#e8f5e9
```

## Component Descriptions

### App

The top-level application struct that manages the state machine. It delegates all emulation logic to the `RunningState`, which holds the `System` and manages the emulation loop. The `App` implements `winit::application::ApplicationHandler<CustomEvents>` to handle window events, user events (pause, resume, save/load), and the event loop lifecycle.

### RunningState

The running state that owns the `System` and drives the main emulation loop. It manages:

- **Emulation timing**: Uses a delta-time accumulator to run frames at the target FPS
- **Input handling**: Maps keyboard, gamepad, and Zapper input to controller signals
- **Rendering**: Calls `VideoOutput::draw()` each frame and reports FPS
- **Save/load**: Handles save states (RMP serialization) and save games (ZSTD-compressed PRG RAM)
- **Debug features**: Pattern table window, debug dumps (nametables, OAM, palette, state), tracing, and Auto-A/B mode
- **Speedup**: Toggleable frame multiplier for fast-forward

### System

The top-level emulation system that owns all NES hardware components. It encapsulates the complete NES machine:

- **Cpu**: The 6502 processor
- **Ppu**: The Picture Processing Unit
- **Apu**: The Audio Processing Unit
- **Mapper**: Cartridge memory mapper
- **NesRam**: 2KB of internal RAM
- **Controller1**: Standard NES controller (8 buttons)
- **Controller2**: Either a standard NES controller or a Zapper light gun
- **OamDmaState**: OAM DMA state machine
- **DmcDmaState**: DMC DMA state machine
- **InstructionTracer**: Debug instruction tracer
- **Open bus value**: Tracks the open bus state

The `System` provides a `split_mut()` method that creates a temporary `Bus` reference to all its components, allowing the CPU to execute instructions with full access to the hardware. This design enables safe mutable borrowing by splitting the system into a CPU reference and a Bus reference. The split also borrows from `Output`, so that internal ticks that advance the PPU and APU can produce pixels and audio samples.

### Cpu

The 6502 CPU emulator. Each tick, the CPU:

1. Checks for OAM DMA transfers (if running)
2. Checks for DMC DMA transfers (if running)
3. Handles pending interrupts (NMI, IRQ, Reset)
4. Fetches and executes instructions via the Bus
5. Polls for NMI and IRQ conditions

The CPU maintains a clock counter and supports instruction tracing for debugging. It handles stack operations (push/pop), address mode decoding, and interrupt vector fetching.

### Bus

A borrowed-reference interconnect created by `System::split_mut()`. It provides mutable access to all hardware components except the CPU. The Bus routes all memory and I/O operations:

- **CPU access**: `read()`, `write()`, `peek()` methods
- **PPU access**: VRAM reads/writes through the Mapper
- **APU access**: Register reads/writes at `$4000`-`$4017`
- **Controller access**: Joypad state at `$4016`-`$4017`
- **Internal cycles**: Burns 3 PPU cycles + 1 APU cycle per CPU cycle
- **Open bus**: Tracks the open bus value on reads/writes
- **DMA states**: OAM and DMC DMA state machines
- **Dummy reads**: Handles page boundary crossing for indexed addressing modes

### Ppu

The Picture Processing Unit that handles all graphics:

- Renders backgrounds and sprites
- Manages VRAM, OAM, and palettes
- Processes scroll and control registers
- Delegates pixel rendering to the `VideoOutput` trait
- Supports Zapper light gun position detection
- Triggers NMIs to the CPU
- Provides debug dumps (nametables, attribute tables, OAM, palette)

### Apu

The Audio Processing Unit that generates sound:

- Contains Pulse1, Pulse2, Triangle, Noise, and DMC channels
- Each channel can be individually toggled via debug keys
- Mixes and filters audio output
- Delegates audio samples to the `AudioOutput` trait
- Can trigger IRQs through the DMC channel or frame counter
- Supports DMC DMA state machine for sample fetching

## Data Flow

### Graphics Pipeline

```mermaid
flowchart LR
    Ppu["Ppu"] -->|"render_pixel()"| VideoOutput["VideoOutput trait"]
    VideoOutput -->|"implemented by"| Pixels["PixelsVideoOutput"]
    Pixels -->|"renders to"| Window["winit Window"]
```

### Audio Pipeline

```mermaid
flowchart LR
    Apu["Apu"] -->|"push_sample()"| AudioOut["AudioOutput trait"]
    AudioOut -->|"implemented by"| Cpal["CpalOutput"]
    Cpal -->|"plays via"| Speaker["Audio Device"]
```

### CPU Bus Interaction

```mermaid
flowchart TD
    System["System"] -->|"splits into"| Cpu2["Cpu"]
    System["System"] -->|"splits into"| Bus2["Bus"]
    Cpu2["Cpu"] -->|"tick()\nread/write/peek"| Bus2["Bus"]
    Bus2 -->|"route to"| Ppu3["Ppu"]
    Bus2 -->|"route to"| Apu3["Apu"]
    Bus2 -->|"route to"| Mapper2["Mapper"]
    Bus2 -->|"route to"| Ram2["NES RAM"]
    Bus2 -->|"route to"| Controllers2["Controllers"]
```

The `System` struct at every tick splits itself into two mutable parts: a `&mut Cpu` and a view of the other fields, named `Bus`, containing all `&mut` references to fields of `System`. Then `cpu.tick(bus)` is invoked, so that the bus view can be used by the cpu as interface for read/write operations, that in turn are dispatched by the bus to the appropriate components.

## Key Interactions

1. **App → RunningState**: The App delegates emulation to the `RunningState`, which owns the `System` and drives the main emulation loop.

2. **RunningState → System**: The `RunningState` calls `System::tick()` each frame, passing an `Output` reference. The tick method splits the system into CPU and Bus, then calls `cpu.tick(bus)`.

3. **System → Bus**: The `System::split_mut()` method creates a temporary `Bus` that provides mutable access to all hardware components. This allows the CPU to tick with full hardware access while maintaining safe borrowing.

4. **CPU ↔ Bus**: The CPU reads instructions and data from, and writes data to, the Bus. Each CPU cycle may burn additional cycles for internal operations. The CPU also handles OAM and DMC DMA state machines.

5. **Bus ↔ Ppu**: The Bus routes Ppu register accesses (`$2000`-`$3FFF`) and VRAM operations. The Ppu also triggers NMIs to the CPU.

6. **Bus ↔ Apu**: The Bus routes Apu register accesses (`$4000`-`$4017`). The Apu can trigger IRQs through the DMC channel or frame counter.

7. **Bus ↔ Mapper**: The Bus delegates all memory accesses above `$6000` to the Mapper. The Mapper handles PRG ROM/RAM banking and CHR ROM/RAM mapping.

8. **Ppu → VideoOutput**: The Ppu calls the VideoOutput trait for each pixel during the visible scanline period.

9. **Apu → AudioOutput**: The Apu pushes mixed and filtered audio samples to the AudioOutput trait at the configured sample rate.

10. **RunningState → Save/Load**: Save states use RMP serialization of the entire `System`. Save games use ZSTD-compressed PRG RAM data. Both are communicated via `AppEventLoopProxy` custom events.

11. **Controller2**: The second controller slot can hold either a standard `NesController` or a `Zapper` light gun. The Zapper tracks cursor position and trigger state, and the Ppu uses Zapper position for light detection.
