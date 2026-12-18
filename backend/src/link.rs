//! Transports to the ELM327 adapter.
//!
//! USB and classic Bluetooth adapters show up in Windows as COM ports and go
//! through the `serialport` crate. WiFi adapters are TCP servers (usually
//! `192.168.0.10:35000`); [`TcpLink`] wraps one in the same `SerialPort`
//! trait so the rest of the app talks to every adapter the same way.

use serialport::SerialPort;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream, ToSocketAddrs},
    time::Duration,
};

/// Port names that start with this are WiFi adapters: `WIFI 192.168.0.10:35000`.
pub const WIFI_PREFIX: &str = "WIFI ";

/// The address nearly every WiFi ELM327 listens on.
pub const DEFAULT_WIFI_ADDRESS: &str = "192.168.0.10:35000";

/// How an adapter is attached to this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum LinkKind {
    Usb,
    Bluetooth,
    Wifi,
    Serial,
}

/// The TCP address in a WiFi port name, or `None` if it is a COM port.
pub fn wifi_address(port: &str) -> Option<&str> {
    port.strip_prefix(WIFI_PREFIX).map(str::trim)
}

pub fn wifi_port_name(address: &str) -> String {
    format!("{WIFI_PREFIX}{}", address.trim())
}

/// A WiFi ELM327 reached over TCP.
pub struct TcpLink {
    stream: TcpStream,
    address: String,
    timeout: Duration,
}

impl TcpLink {
    pub fn open(address: &str, connect_timeout: Duration) -> std::io::Result<Self> {
        let socket: SocketAddr = address.to_socket_addrs()?.next().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "not a valid address")
        })?;
        let stream = TcpStream::connect_timeout(&socket, connect_timeout)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let timeout = Duration::from_secs(1);
        stream.set_read_timeout(Some(timeout))?;
        Ok(Self {
            stream,
            address: address.to_string(),
            timeout,
        })
    }

    /// Throws away whatever the adapter sent that has not been read yet.
    fn drain(&self) {
        let _ = self.stream.set_nonblocking(true);
        let mut sink = [0u8; 256];
        let mut reader = &self.stream;
        while let Ok(n) = reader.read(&mut sink) {
            if n == 0 {
                break;
            }
        }
        let _ = self.stream.set_nonblocking(false);
    }
}

impl Read for TcpLink {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.stream.read(buf) {
            // The adapter closed the connection (it lost power or WiFi).
            Ok(0) if !buf.is_empty() => Err(std::io::ErrorKind::NotConnected.into()),
            other => other,
        }
    }
}

impl Write for TcpLink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.stream.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

impl SerialPort for TcpLink {
    fn name(&self) -> Option<String> {
        Some(wifi_port_name(&self.address))
    }
    fn baud_rate(&self) -> serialport::Result<u32> {
        // There is no baud rate over TCP; 0 tells the UI to say "WiFi".
        Ok(0)
    }
    fn data_bits(&self) -> serialport::Result<serialport::DataBits> {
        Ok(serialport::DataBits::Eight)
    }
    fn flow_control(&self) -> serialport::Result<serialport::FlowControl> {
        Ok(serialport::FlowControl::None)
    }
    fn parity(&self) -> serialport::Result<serialport::Parity> {
        Ok(serialport::Parity::None)
    }
    fn stop_bits(&self) -> serialport::Result<serialport::StopBits> {
        Ok(serialport::StopBits::One)
    }
    fn timeout(&self) -> Duration {
        self.timeout
    }
    fn set_timeout(&mut self, timeout: Duration) -> serialport::Result<()> {
        let timeout = timeout.max(Duration::from_millis(1));
        self.timeout = timeout;
        self.stream
            .set_read_timeout(Some(timeout))
            .map_err(serialport::Error::from)
    }
    fn write_request_to_send(&mut self, _level: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn write_data_terminal_ready(&mut self, _level: bool) -> serialport::Result<()> {
        Ok(())
    }
    fn read_clear_to_send(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn read_data_set_ready(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn read_ring_indicator(&mut self) -> serialport::Result<bool> {
        Ok(false)
    }
    fn read_carrier_detect(&mut self) -> serialport::Result<bool> {
        Ok(true)
    }
    fn bytes_to_read(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn bytes_to_write(&self) -> serialport::Result<u32> {
        Ok(0)
    }
    fn clear(&self, buffer: serialport::ClearBuffer) -> serialport::Result<()> {
        if matches!(
            buffer,
            serialport::ClearBuffer::Input | serialport::ClearBuffer::All
        ) {
            self.drain();
        }
        Ok(())
    }
    fn try_clone(&self) -> serialport::Result<Box<dyn SerialPort>> {
        let stream = self.stream.try_clone().map_err(serialport::Error::from)?;
        Ok(Box::new(TcpLink {
            stream,
            address: self.address.clone(),
            timeout: self.timeout,
        }))
    }
    fn set_baud_rate(&mut self, _baud_rate: u32) -> serialport::Result<()> {
        Ok(())
    }
    fn set_data_bits(&mut self, _data_bits: serialport::DataBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_flow_control(
        &mut self,
        _flow_control: serialport::FlowControl,
    ) -> serialport::Result<()> {
        Ok(())
    }
    fn set_parity(&mut self, _parity: serialport::Parity) -> serialport::Result<()> {
        Ok(())
    }
    fn set_stop_bits(&mut self, _stop_bits: serialport::StopBits) -> serialport::Result<()> {
        Ok(())
    }
    fn set_break(&self) -> serialport::Result<()> {
        Ok(())
    }
    fn clear_break(&self) -> serialport::Result<()> {
        Ok(())
    }
}

/// Opens any adapter by its port name: a COM port, or `WIFI host:port`.
pub fn open_link(port: &str, baud_rate: u32) -> Option<Box<dyn SerialPort>> {
    if let Some(address) = wifi_address(port) {
        return match TcpLink::open(address, Duration::from_secs(4)) {
            Ok(link) => Some(Box::new(link)),
            Err(err) => {
                println!("could not reach WiFi adapter at {address}: {err}");
                None
            }
        };
    }

    serialport::new(port, baud_rate)
        .timeout(Duration::from_secs(1))
        .open()
        .map_err(|err| println!("could not open {port}: {err}"))
        .ok()
}
