//! CP2130 Driver CLI
//!
//!
//! Copyright 2019 Ryan Kurte

use clap::{Args, Parser, Subcommand};
use embedded_hal::spi::SpiDevice;
use tracing::{Level, debug, error, info};
use tracing_subscriber::{FmtSubscriber, filter::EnvFilter};

use driver_cp2130::prelude::*;

#[derive(Debug, Parser)]
#[command(name = "cp2130-util")]
/// CP2130 Utility
pub struct Options {
    #[command(subcommand)]
    pub command: Command,

    #[command(flatten)]
    pub filter: Filter,

    #[command(flatten)]
    pub options: UsbOptions,

    #[arg(long, default_value = "0")]
    /// Device index (to select from multiple devices)
    pub index: usize,

    #[arg(long = "log-level", default_value = "info")]
    /// Log level (error, warn, info, debug, trace)
    pub level: Level,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Fetch the chip version
    Version,
    /// Fetch chip info
    Info,
    /// Set a GPIO output
    SetOutput {
        #[arg(long, default_value = "6")]
        /// GPIO pin index
        pin: u8,

        #[arg(long, default_value = "push-pull")]
        /// GPIO pin mode to set (input, open drain, push-pull)
        mode: GpioMode,

        #[arg(default_value = "high")]
        /// GPIO pin state (high, low)
        state: GpioLevel,
    },
    /// Read a GPIO input
    ReadInput {
        #[arg(long, default_value = "6")]
        /// GPIO pin index
        pin: u8,

        #[arg(long)]
        /// GPIO pin mode to set
        mode: Option<GpioMode>,
    },
    /// Transfer (write-read) to an attached SPI device
    SpiTransfer {
        #[arg(value_parser = parse_hex_str)]
        /// Data to write (in hex)
        data: Data,

        #[command(flatten)]
        spi_opts: SpiOpts,
    },
    /// Write to an attached SPI device
    SpiWrite {
        #[arg(value_parser = parse_hex_str)]
        /// Data to write (in hex)
        data: Data,

        #[command(flatten)]
        spi_opts: SpiOpts,
    },
    /// Test interaction with the CP2130 device
    Test(TestOpts),
}

#[derive(Clone, Debug, PartialEq, Args)]
pub struct SpiOpts {
    #[arg(long, default_value = "0")]
    /// SPI Channel
    channel: u8,

    #[arg(long, default_value = "0")]
    /// SPI CS gpio index
    cs_pin: u8,
}

#[derive(Debug, Args)]
pub struct TestOpts {
    #[arg(long, default_value = "0")]
    /// Pin for GPIO write
    write_pin: u8,

    #[arg(long, default_value = "1")]
    /// Pin for GPIO read
    read_pin: u8,
}

type Data = Vec<u8>;

fn parse_hex_str(src: &str) -> Result<Vec<u8>, hex::FromHexError> {
    hex::decode(src)
}

fn main() {
    let opts = Options::parse();

    // Setup logging, `RUST_LOG` directives apply on top of the requested level
    let filter = EnvFilter::from_default_env()
        .add_directive(format!("driver_cp2130={}", opts.level).parse().unwrap())
        .add_directive(format!("cp2130_util={}", opts.level).parse().unwrap());

    let _ = FmtSubscriber::builder()
        .with_env_filter(filter)
        .without_time()
        .try_init();

    // Find matching devices
    let (device, descriptor) = Manager::device(opts.filter, opts.index).unwrap();

    // Create CP2130 connection
    let mut cp2130 = Cp2130::new(device, descriptor, opts.options).unwrap();

    debug!("Device connected");

    match opts.command {
        Command::Info => {
            let i = cp2130.info();
            info!("Device info: {:?}", i);
        }
        Command::Version => {
            let v = cp2130.version().unwrap();
            info!("Device version: {}", v);
        }
        Command::SetOutput { pin, mode, state } => {
            cp2130.set_gpio_mode_level(pin, mode, state).unwrap()
        }
        Command::ReadInput { pin, mode } => {
            if let Some(m) = mode {
                cp2130.set_gpio_mode_level(pin, m, GpioLevel::Low).unwrap();
            }
            let v = cp2130.get_gpio_level(pin).unwrap();
            info!("Pin: {} value: {}", pin, v);
        }
        Command::SpiTransfer { data, spi_opts } => {
            info!("Transmit: {}", hex::encode(&data));

            let mut spi = cp2130
                .spi(
                    spi_opts.channel,
                    SpiConfig::default(),
                    Some(spi_opts.cs_pin),
                )
                .unwrap();

            let mut buff = data.clone();

            spi.transfer_in_place(&mut buff).unwrap();

            info!("Received: {}", hex::encode(buff));
        }
        Command::SpiWrite { data, spi_opts } => {
            info!("Transmit: {}", hex::encode(&data));

            let mut spi = cp2130
                .spi(
                    spi_opts.channel,
                    SpiConfig::default(),
                    Some(spi_opts.cs_pin),
                )
                .unwrap();

            spi.write(&data).unwrap();
        }
        Command::Test(opts) => {
            run_tests(&mut cp2130, &opts);
        }
    }
}

fn run_tests(cp2130: &mut Cp2130, opts: &TestOpts) {
    info!("Testing GPIO read/write");

    cp2130
        .set_gpio_mode_level(opts.read_pin, GpioMode::Input, GpioLevel::Low)
        .unwrap();

    cp2130
        .set_gpio_mode_level(opts.write_pin, GpioMode::PushPull, GpioLevel::Low)
        .unwrap();
    let v = cp2130.get_gpio_level(opts.read_pin).unwrap();
    if v {
        error!("GPIO read error");
    }

    cp2130
        .set_gpio_mode_level(opts.write_pin, GpioMode::PushPull, GpioLevel::High)
        .unwrap();
    let v = cp2130.get_gpio_level(opts.read_pin).unwrap();
    if !v {
        error!("GPIO read error");
    }

    info!("GPIO read/write okay");

    info!("Testing SPI write (short)");

    let data: Vec<u8> = (0..34).map(|_| rand::random()).collect();

    cp2130.spi_write(&data).unwrap();

    info!("SPI write (short) okay");

    info!("Testing SPI write (long)");

    let data: Vec<u8> = (0..300).map(|_| rand::random()).collect();

    cp2130.spi_write(&data).unwrap();

    info!("SPI write (long) okay");

    info!("Testing SPI transfer (short)");

    let data: Vec<u8> = (0..34).map(|_| rand::random()).collect();
    let mut buff = vec![0u8; data.len()];

    cp2130.spi_write_read(&data, &mut buff).unwrap();

    if data != buff {
        error!("SPI transfer (short) error ({:?} vs. {:?})", data, buff);
    }

    info!("SPI transfer (short) okay");

    info!("Testing SPI transfer (long)");

    let data: Vec<u8> = (0..300).map(|_| rand::random()).collect();
    let mut buff = vec![0u8; data.len()];

    cp2130.spi_write_read(&data, &mut buff).unwrap();

    if data != buff {
        error!("SPI transfer (long) error ({:?} vs. {:?})", data, buff);
    }

    info!("SPI transfer (long) okay");
}
