#![no_std]

//! A platform agnostic Rust driver for the LC709302 battery gauge sensor.
//!
//! # Example usage
//!
//! ```rust
//! // some concrete type implementing I2C access, i.e. the embedded_hal::blocking::i2c::WriteRead
//! // and embedded_hal::blocking::i2c::Write traits
//! let i2c = I2C::new();
//!
//! // create a builder
//! let lc709203 = lc709203::Builder::default()
//!     .with_battery_capacity(2500) // battery capacity (specified in mAh) must be set!
//!     .build(&mut i2c)?; // initialize the lc709203 chip
//! let battery_voltage = lc709203.cell_voltage_v(&mut i2c)?; // query current battery voltage
//! ```

use core::{
    //marker::PhantomData, 
    time::Duration};

use device::Device;
//use embedded_hal::i2c::I2c;
use embedded_hal_async::i2c::I2c as AsyncI2c;

pub use device::ChipError;

pub mod device;

/// Higher level access to the LC709203 chip. Provides interpreted/converted data.
pub struct LC709203<I2C> {
    address: u8,
    //_c: PhantomData<I2C>,
    i2c: I2C // actual I2C instance
}

impl<I2C, E> LC709203<I2C>
where
    I2C: AsyncI2c<Error = E>,
{
    /// Raw device access.
    pub async fn device(&mut self) -> Device<'_, I2C> {
        Device::new(self.address, &mut self.i2c).await
    }

    /// Put chip to sleep. No data will be updated while the chip is asleep.
    pub async fn sleep(&mut self) -> Result<(), ChipError<E>> {
        self.device().await
            .write_power_mode(device::constants::IC_POWER_MODE_SLEEP).await
    }

    /// Wake IC up from sleep mode.
    pub async fn wake_up(&mut self) -> Result<(), ChipError<E>> {
        self.device().await
            .write_power_mode(device::constants::IC_POWER_MODE_OPERATION).await
    }

    pub async fn is_discharging(&mut self) -> Result<bool, ChipError<E>> {
        let status = self.device().await.battery_status().await?;
        Ok((status & device::constants::BATTERY_STATUS_DISCHARGING) != 0)
    }

    pub async fn is_charging(&mut self) -> Result<bool, ChipError<E>> {
        self.is_discharging().await.map(|discharging| !discharging)
    }

    /// Gets current relative state of charge in %.
    pub async fn rsoc(&mut self) -> Result<u8, ChipError<E>> {
        self.device().await.rsoc().await.map(|r| r as u8)
    }

    /// Gets current cell charge in %.
    pub async fn cell_percentage(&mut self) -> Result<f32, ChipError<E>> {
        self.device().await.ite().await.map(|r| (r as f32) * 0.1)
    }

    /// Gets estimated battery health in %.
    pub async fn battery_health(&mut self) -> Result<u8, ChipError<E>> {
        self.device().await.battery_health().await.map(|h| h as u8)
    }

    /// Gets current cell voltage in mV.
    pub async fn cell_voltage_mv(&mut self) -> Result<u16, ChipError<E>> {
        self.device().await.cell_voltage().await
    }

    /// Gets current cell voltage in V.
    pub async fn cell_voltage_v(&mut self) -> Result<f32, ChipError<E>> {
        self.cell_voltage_mv().await.map(|mv| (mv as f32) / 1000.)
    }

    /// Gets IC version number.
    pub async fn ic_version(&mut self) -> Result<u16, ChipError<E>> {
        self.device().await.ic_version().await
    }

    /// Gets estimated time until battery is empty with a precision of 1 minute.
    pub async fn time_to_empty(&mut self) -> Result<Duration, ChipError<E>> {
        self.device().await
            .time_to_empty()
            .await
            .map(|t| Duration::from_secs((t as u64) * 60))
    }

    /// Gets current temperature mode for the cell temperature (TSENSE1).
    pub async fn cell_temperature_mode(&mut self) -> Result<TemperatureMode, ChipError<E>> {
        let status = self.device().await.status_bit().await?;
        if (status & device::constants::STATUS_BIT_TSENSE1) == 0 {
            Ok(TemperatureMode::Measure)
        } else {
            Ok(TemperatureMode::I2C)
        }
    }

    /// Sets temperature mode for the cell temperature (TSENSE1).
    pub async fn set_cell_temperature_mode(
        &mut self,        
        mode: TemperatureMode,
    ) -> Result<(), ChipError<E>> {        
        let mut status = self.device().await.status_bit().await?;
        status &= !device::constants::STATUS_BIT_TSENSE1;
        if mode == TemperatureMode::I2C {
            status |= device::constants::STATUS_BIT_TSENSE1;
        }
        self.device().await.write_status_bit(status).await
    }

    /// Gets B-constant for measuring the cell temperature (TSENSE1).
    pub async fn cell_temperature_thermistor_b(&mut self) -> Result<u16, ChipError<E>> {
        self.device().await.tsense1_thermistor_b().await
    }

    /// Sets B-constant for measuring the cell temperature (TSENSE1).
    pub async fn set_cell_temperature_thermistor_b(
        &mut self,        
        value: u16,
    ) -> Result<(), ChipError<E>> {
        self.device().await.write_tsense1_thermistor_b(value).await
    }

    /// Gets current cell temperature in °C.
    pub async fn cell_temperature(&mut self) -> Result<f32, ChipError<E>> {
        // cell temperature is specified in units of 0.1K
        self.device()
            .await
            .cell_temperature()
            .await
            .map(|t| (t as f32) * 0.1 - 273.2)
            
    }

    /// Sets cell temperature in °C. Only useful when the temperature mode is set to I2C.
    pub async fn set_cell_temperature(
        &mut self,        
        temperature: f32,
    ) -> Result<(), ChipError<E>> {
        let temp = ((temperature + 273.2) * 10.) as u16;
        self.device().await.write_cell_temperature(temp).await
    }

    /// Gets current temperature mode for the ambient temperature (TSENSE2).
    pub async fn ambient_temperature_mode(&mut self) -> Result<TemperatureMode, ChipError<E>> {
        let status = self.device().await.status_bit().await?;
        if (status & device::constants::STATUS_BIT_TSENSE2) == 0 {
            Ok(TemperatureMode::Measure)
        } else {
            Ok(TemperatureMode::I2C)
        }
    }

    /// Sets temperature mode for the ambient temperature (TSENSE2).
    pub async fn set_ambient_temperature_mode(
        &mut self,        
        mode: TemperatureMode,
    ) -> Result<(), ChipError<E>> {        
        let mut status = self.device().await.status_bit().await?;
        status &= !device::constants::STATUS_BIT_TSENSE2;
        if mode == TemperatureMode::I2C {
            status |= device::constants::STATUS_BIT_TSENSE2;
        }
        self.device().await.write_status_bit(status).await
    }

    /// Gets B-constant for measuring the ambient temperature (TSENSE2).
    pub async fn ambient_temperature_thermistor_b(&mut self) -> Result<u16, ChipError<E>> {
        self.device().await.tsense2_thermistor_b().await
    }

    /// Sets B-constant for measuring the ambient temperature (TSENSE2).
    pub async fn set_ambient_temperature_thermistor_b(
        &mut self,        
        value: u16,
    ) -> Result<(), ChipError<E>> {
        self.device().await.write_tsense2_thermistor_b(value).await
    }

    /// Gets current ambient temperature in °C.
    pub async fn ambient_temperature(&mut self) -> Result<f32, ChipError<E>> {
        // ambient temperature is specified in units of 0.1K
        self.device()
            .await
            .ambient_temperature()
            .await
            .map(|t| (t as f32) * 0.1 - 273.2)
    }
}

/// Mode for the temperature registers (cell temperature and ambient temperature).
#[derive(Debug, PartialEq, Eq)]
pub enum TemperatureMode {
    /// Temperature is measured from a connected thermistor.
    Measure,
    /// Temperature must be provided via I2C.
    I2C,
}

/// Error during initialization.
#[derive(Debug)]
pub enum BuildError<E> {
    /// I2C Error
    I2CError(E),
    /// No battery capacity was specified.
    MissingBatteryCapacity,
    /// Battery capacity out of range for the given battery type.
    BatteryCapacityOutOfRange,
}

impl<E> From<E> for BuildError<E> {
    fn from(e: E) -> Self {
        Self::I2CError(e)
    }
}

impl<E> From<ChipError<E>> for BuildError<E> {
    fn from(e: ChipError<E>) -> Self {
        match e {
            ChipError::I2CError(e) => Self::I2CError(e),
            ChipError::CrcMismatch(_) => {
                // no read happens during build -> cannot happen
                unreachable!("");
            }
        }
    }
}

/// Determines which battery voltage should be used to initializes RSOC measurements.
#[derive(Debug, Clone, Copy)]
pub enum InitTime {
    /// Use voltage measured 10ms after power on reset.
    PowerOn10ms,
    /// Use voltage measured 20ms after power on reset.
    PowerOn20ms,
    /// Use voltage measured 30ms after power on reset.
    PowerOn30ms,
    /// Use voltage measured 40ms after power on reset.
    PowerOn40ms,
    /// Use voltage measured now.
    Now,
}

/// Battery type to use.
#[derive(Debug, Clone, Copy)]
pub enum BatteryType {
    /// Battery with a nominal voltage of 3.7V and a charging voltage of 4.2V. Capacity must be between 50 and 6000mAh.
    Type01,
    /// Panasonic UR18650ZY battery. Capacity must be exactly 2600mAh.
    Type04,
    /// Samsung ICR18650-26H battery. Capacity must be exactly 2600mAh.
    Type05,
    /// Battery with a nominal voltage of 3.8V and a charging voltage of 4.35V. Capacity must be between 50 and 6000mAh.
    Type06,
    /// Battery with a nominal voltage of 3.85V and a charging voltage of 4.4V. Capacity must be between 50 and 3000mAh.
    Type07,
}

/// Builder to configure a LC709203 instance.
pub struct Builder {
    address: u8,
    init_time: InitTime,
    battery_type: BatteryType,
    battery_capacity: Option<u16>,
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            address: device::DEFAULT_I2C_ADDRESS,
            init_time: InitTime::Now,
            battery_type: BatteryType::Type01,
            battery_capacity: None,
        }
    }
}

impl Builder {
    /// Initialize the chip according to configuration.
    pub async fn build<I2C, E>(self, i2c: I2C) -> Result<LC709203<I2C>, BuildError<E>>
    where
        I2C: AsyncI2c<Error = E>,
    {
        if self.battery_capacity.is_none() {
            return Err(BuildError::MissingBatteryCapacity);
        }

        //#[cfg(feature = "log")]
        //log::debug!("Initializing device");

        let mut result = LC709203 {
            address: self.address,
            //_c: PhantomData,
            i2c: i2c
        };
        //let mut device = result.device(i2c);

        //#[cfg(feature = "log")]
        //log::debug!("Waking up chip");
        result.device().await.write_power_mode(device::constants::IC_POWER_MODE_OPERATION).await?;

        //#[cfg(feature = "log")]
        //log::debug!("Writing battery configuration");
        let apa = Self::calc_apa(self.battery_type, self.battery_capacity.unwrap())? as u16;
        let apa = (apa << 8) | apa;
        //#[cfg(feature = "log")]
        //log::trace!("calculated battery APA: {:x}", apa);
        result.device().await.write_apa(apa).await?;
        let type_value = match self.battery_type {
            BatteryType::Type01 => device::constants::BATTERY_TYPE01,
            BatteryType::Type04 => device::constants::BATTERY_TYPE04,
            BatteryType::Type05 => device::constants::BATTERY_TYPE05,
            BatteryType::Type06 => device::constants::BATTERY_TYPE06,
            BatteryType::Type07 => device::constants::BATTERY_TYPE07,
        };
        result.device().await.write_battery_type(type_value).await?;

        // clear status bits
        result.device().await.write_battery_status(0).await?;
        match self.init_time {
            InitTime::Now => result.device().await.write_init_rsoc(device::constants::INIT_RSOC).await?,
            InitTime::PowerOn10ms => {
                result.device().await.write_before_rsoc(device::constants::BEFORE_RSOC_1ST_SAMPLE).await?
            }
            InitTime::PowerOn20ms => {
                result.device().await.write_before_rsoc(device::constants::BEFORE_RSOC_2ND_SAMPLE).await?
            }
            InitTime::PowerOn30ms => {
                result.device().await.write_before_rsoc(device::constants::BEFORE_RSOC_3RD_SAMPLE).await?
            }
            InitTime::PowerOn40ms => {
                result.device().await.write_before_rsoc(device::constants::BEFORE_RSOC_4TH_SAMPLE).await?
            }
        }
        //#[cfg(feature = "log")]
        //log::info!("Device initialized");

        Ok(result)
    }

    fn calc_apa<E>(battery_type: BatteryType, battery_capacity: u16) -> Result<u8, BuildError<E>> {
        let apa_table = match (battery_type, battery_capacity) {
            (BatteryType::Type04, 2600) => return Ok(0x10),
            (BatteryType::Type05, 2600) => return Ok(0x06),
            (BatteryType::Type01, cap) if cap >= 50 && cap < 6000 => {
                [0x13, 0x15, 0x18, 0x21, 0x2d, 0x3a, 0x3f, 0x42, 0x44, 0x45]
            }
            (BatteryType::Type01, 6000) => return Ok(0x45),
            (BatteryType::Type06, cap) if cap >= 50 && cap < 6000 => {
                [0x0c, 0x0e, 0x11, 0x17, 0x1e, 0x28, 0x30, 0x34, 0x36, 0x37]
            }
            (BatteryType::Type06, 6000) => return Ok(0x37),
            (BatteryType::Type07, cap) if cap >= 50 && cap < 3000 => {
                [0x03, 0x05, 0x07, 0x02, 0x13, 0x19, 0x1c, 0x00, 0x00, 0x00]
            }
            (BatteryType::Type07, 3000) => return Ok(0x1c),
            _ => return Err(BuildError::BatteryCapacityOutOfRange),
        };
        const CAP_TABLE: [u16; 10] = [50, 100, 200, 500, 1000, 2000, 3000, 4000, 5000, 6000];

        for i in 0..apa_table.len() - 1 {
            if CAP_TABLE[i] == battery_capacity {
                return Ok(apa_table[i]);
            }
            if CAP_TABLE[i] < battery_capacity && CAP_TABLE[i + 1] > battery_capacity {
                let apa0 = apa_table[i];
                let apa1 = apa_table[i + 1];
                let cap0 = CAP_TABLE[i];
                let cap1 = CAP_TABLE[i + 1];
                let apa = apa0 + (apa1 - apa0) * ((battery_capacity - cap0) / (cap1 - cap0)) as u8;
                return Ok(apa);
            }
        }

        unreachable!();
    }

    /// Set I2C address to a non-default address.
    pub fn with_address(mut self, address: u8) -> Self {
        self.address = address;
        self
    }

    /// Change which voltage measurement should be used for RSOC initialization.
    pub fn with_init_time(mut self, init_time: InitTime) -> Self {
        self.init_time = init_time;
        self
    }

    /// Change the battery type to use.
    pub fn with_battery_type(mut self, battery_type: BatteryType) -> Self {
        self.battery_type = battery_type;
        self
    }

    /// Set the design capacity of the used battery in mAh. Must be changed!
    pub fn with_battery_capacity(mut self, battery_capacity: u16) -> Self {
        self.battery_capacity = Some(battery_capacity);
        self
    }
}
