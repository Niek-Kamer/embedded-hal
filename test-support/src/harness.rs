//! Compile-time assertions that workspace blanket impls remain wired up.
//!
//! Each function has an empty body and is never called at runtime. Its job is
//! to type-check: if `&mut T: Trait` no longer holds because someone removed a
//! blanket impl, the workspace `cargo check` breaks immediately.
//!
//! `embedded-can` has no `&mut T` blanket for the `Can` traits — no
//! corresponding assertions are exposed here.

// ---- embedded-hal (sync) ----

pub fn assert_input_pin_blanket<T>()
where
    T: embedded_hal::digital::InputPin,
    for<'a> &'a mut T: embedded_hal::digital::InputPin,
{
}

pub fn assert_output_pin_blanket<T>()
where
    T: embedded_hal::digital::OutputPin,
    for<'a> &'a mut T: embedded_hal::digital::OutputPin,
{
}

pub fn assert_stateful_output_pin_blanket<T>()
where
    T: embedded_hal::digital::StatefulOutputPin,
    for<'a> &'a mut T: embedded_hal::digital::StatefulOutputPin,
{
}

pub fn assert_delay_ns_blanket<T>()
where
    T: embedded_hal::delay::DelayNs,
    for<'a> &'a mut T: embedded_hal::delay::DelayNs,
{
}

pub fn assert_i2c_blanket<T, A>()
where
    A: embedded_hal::i2c::AddressMode,
    T: embedded_hal::i2c::I2c<A>,
    for<'a> &'a mut T: embedded_hal::i2c::I2c<A>,
{
}

pub fn assert_spi_bus_blanket<T, Word>()
where
    Word: Copy + 'static,
    T: embedded_hal::spi::SpiBus<Word>,
    for<'a> &'a mut T: embedded_hal::spi::SpiBus<Word>,
{
}

pub fn assert_spi_device_blanket<T, Word>()
where
    Word: Copy + 'static,
    T: embedded_hal::spi::SpiDevice<Word>,
    for<'a> &'a mut T: embedded_hal::spi::SpiDevice<Word>,
{
}

pub fn assert_set_duty_cycle_blanket<T>()
where
    T: embedded_hal::pwm::SetDutyCycle,
    for<'a> &'a mut T: embedded_hal::pwm::SetDutyCycle,
{
}

// ---- embedded-hal-async ----

pub fn assert_input_pin_async_blanket<T>()
where
    T: embedded_hal_async::digital::InputPin,
    for<'a> &'a mut T: embedded_hal_async::digital::InputPin,
{
}

pub fn assert_output_pin_async_blanket<T>()
where
    T: embedded_hal_async::digital::OutputPin,
    for<'a> &'a mut T: embedded_hal_async::digital::OutputPin,
{
}

pub fn assert_stateful_output_pin_async_blanket<T>()
where
    T: embedded_hal_async::digital::StatefulOutputPin,
    for<'a> &'a mut T: embedded_hal_async::digital::StatefulOutputPin,
{
}

pub fn assert_wait_blanket<T>()
where
    T: embedded_hal_async::digital::Wait,
    for<'a> &'a mut T: embedded_hal_async::digital::Wait,
{
}

pub fn assert_delay_ns_async_blanket<T>()
where
    T: embedded_hal_async::delay::DelayNs,
    for<'a> &'a mut T: embedded_hal_async::delay::DelayNs,
{
}

pub fn assert_i2c_async_blanket<T, A>()
where
    A: embedded_hal::i2c::AddressMode,
    T: embedded_hal_async::i2c::I2c<A>,
    for<'a> &'a mut T: embedded_hal_async::i2c::I2c<A>,
{
}

pub fn assert_spi_bus_async_blanket<T, Word>()
where
    Word: Copy + 'static,
    T: embedded_hal_async::spi::SpiBus<Word>,
    for<'a> &'a mut T: embedded_hal_async::spi::SpiBus<Word>,
{
}

pub fn assert_spi_device_async_blanket<T, Word>()
where
    Word: Copy + 'static,
    T: embedded_hal_async::spi::SpiDevice<Word>,
    for<'a> &'a mut T: embedded_hal_async::spi::SpiDevice<Word>,
{
}

// ---- embedded-hal-nb ----

pub fn assert_serial_read_blanket<T, Word>()
where
    Word: Copy,
    T: embedded_hal_nb::serial::Read<Word>,
    for<'a> &'a mut T: embedded_hal_nb::serial::Read<Word>,
{
}

pub fn assert_serial_write_blanket<T, Word>()
where
    Word: Copy,
    T: embedded_hal_nb::serial::Write<Word>,
    for<'a> &'a mut T: embedded_hal_nb::serial::Write<Word>,
{
}

pub fn assert_full_duplex_blanket<T, Word>()
where
    Word: Copy,
    T: embedded_hal_nb::spi::FullDuplex<Word>,
    for<'a> &'a mut T: embedded_hal_nb::spi::FullDuplex<Word>,
{
}

// ---- embedded-io (sync) ----

pub fn assert_read_blanket<T>()
where
    T: embedded_io::Read,
    for<'a> &'a mut T: embedded_io::Read,
{
}

pub fn assert_write_blanket<T>()
where
    T: embedded_io::Write,
    for<'a> &'a mut T: embedded_io::Write,
{
}

pub fn assert_buf_read_blanket<T>()
where
    T: embedded_io::BufRead,
    for<'a> &'a mut T: embedded_io::BufRead,
{
}

pub fn assert_seek_blanket<T>()
where
    T: embedded_io::Seek,
    for<'a> &'a mut T: embedded_io::Seek,
{
}

// ---- embedded-io-async ----

pub fn assert_read_async_blanket<T>()
where
    T: embedded_io_async::Read,
    for<'a> &'a mut T: embedded_io_async::Read,
{
}

pub fn assert_write_async_blanket<T>()
where
    T: embedded_io_async::Write,
    for<'a> &'a mut T: embedded_io_async::Write,
{
}

pub fn assert_buf_read_async_blanket<T>()
where
    T: embedded_io_async::BufRead,
    for<'a> &'a mut T: embedded_io_async::BufRead,
{
}

pub fn assert_seek_async_blanket<T>()
where
    T: embedded_io_async::Seek,
    for<'a> &'a mut T: embedded_io_async::Seek,
{
}
