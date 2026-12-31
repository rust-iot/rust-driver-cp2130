//! Test ssd1306 with cp2130 usb to spi bridge.

use std::{thread, time::Duration};

use driver_cp2130::prelude::*;

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::BinaryColor,
    prelude::*,
    text::Text,
};
use embedded_hal::delay::DelayNs;
use ssd1306::{Ssd1306, prelude::*};

/// Blocking delay using the host OS
struct Delay;

impl DelayNs for Delay {
    fn delay_ns(&mut self, ns: u32) {
        thread::sleep(Duration::from_nanos(ns as u64));
    }
}

fn main() {
    // Find matching devices
    let (device, descriptor) = Manager::device(Filter::default(), 0).unwrap();

    // Create CP2130 connection
    let cp2130 = Cp2130::new(device, descriptor, UsbOptions::default()).unwrap();

    // Display CS is expected to be tied low, so no CS pin is managed here
    let spi = cp2130.spi(1, SpiConfig::default(), None).unwrap();

    let dc = cp2130
        .gpio_out(0, GpioMode::PushPull, GpioLevel::Low)
        .unwrap();

    let mut rst = cp2130
        .gpio_out(1, GpioMode::PushPull, GpioLevel::Low)
        .unwrap();

    let mut delay = Delay;

    let interface = SPIInterface::new(spi, dc);
    let mut disp = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();

    disp.reset(&mut rst, &mut delay).unwrap();
    disp.init().unwrap();

    let text_style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);

    Text::new("Hello world!", Point::zero(), text_style)
        .draw(&mut disp)
        .unwrap();

    Text::new("Hello Rust!", Point::new(0, 16), text_style)
        .draw(&mut disp)
        .unwrap();

    disp.flush().unwrap();

    loop {
        thread::sleep(Duration::from_secs(1));
    }
}
