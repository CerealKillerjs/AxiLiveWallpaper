//! Motherboards, strips and graphics cards, through an OpenRGB server on this computer. L-Connect
//! of Lian Li brings one. It does the writing to the hardware; this only says the colours.
//! The protocol is in Documentation/OpenRGBSDK.md of OpenRGB.

use std::{
    io::{Error, ErrorKind, Read, Result, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::{Duration, Instant},
};

use super::{Scene, aura, byte};

const PORT: u16 = 6742;
/// The version of the protocol that this file reads.
const PROTOCOL: u32 = 3;
const MAX_PACKET: u32 = 4 << 20;

const CONTROLLER_COUNT: u32 = 0;
const CONTROLLER_DATA: u32 = 1;
const PROTOCOL_VERSION: u32 = 40;
const CLIENT_NAME: u32 = 50;
const LIST_UPDATED: u32 = 100;
const RESIZE_ZONE: u32 = 1000;
const UPDATE_LEDS: u32 = 1050;
const UPDATE_MODE: u32 = 1101;

/// Kinds of device. Memory goes by the same bus as delicate parts of the computer, so it is left
/// alone.
const MEMORY: u32 = 1;
const GRAPHICS: u32 = 2;
/// The bus of a graphics card is slow, and its light is a single colour.
const SLOW: Duration = Duration::from_millis(250);

pub struct Server {
    stream: TcpStream,
    devices: Vec<Device>,
    /// Connectors that had no length until now: device, zone and length before.
    resized: Vec<(String, u32, u32)>,
    /// Bytes of an unfinished packet.
    inbox: Vec<u8>,
    /// What `aura::taken` said when the devices got ready.
    taken: u32,
}

#[derive(Debug, PartialEq)]
struct Device {
    index: u32,
    kind: u32,
    name: String,
    vendor: String,
    /// The mode where a program sets each light: its number and the bytes that describe it.
    direct: Option<(u32, Vec<u8>)>,
    zones: Vec<Zone>,
    shown: Vec<u8>,
    next: Option<Instant>,
}

#[derive(Debug, PartialEq)]
struct Zone {
    lights: u32,
    max: u32,
}

impl Server {
    pub fn open() -> Option<Self> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
        let stream = TcpStream::connect_timeout(&address, Duration::from_millis(300)).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
        stream.set_write_timeout(Some(Duration::from_secs(1))).ok()?;
        let _ = stream.set_nodelay(true);
        let mut server = Self {
            stream,
            devices: Vec::new(),
            resized: Vec::new(),
            inbox: Vec::new(),
            taken: 0,
        };
        server.start().ok()?;
        Some(server)
    }

    fn start(&mut self) -> Result<()> {
        self.send(0, PROTOCOL_VERSION, &PROTOCOL.to_le_bytes())?;
        let version = Reader::new(&self.answer(PROTOCOL_VERSION)?).u32()?;
        if version < PROTOCOL {
            return Err(ErrorKind::Unsupported.into());
        }
        self.send(0, CLIENT_NAME, b"AXI Live Wallpaper\0")?;
        self.find()
    }

    /// Asks for the devices and gets them ready.
    fn find(&mut self) -> Result<()> {
        self.devices.clear();
        self.taken = aura::taken();
        self.send(0, CONTROLLER_COUNT, &[])?;
        let count = Reader::new(&self.answer(CONTROLLER_COUNT)?).u32()?;
        for index in 0..count.min(64) {
            self.send(index, CONTROLLER_DATA, &PROTOCOL.to_le_bytes())?;
            let device = Device::read(index, &self.answer(CONTROLLER_DATA)?)?;
            // Logitech goes by its own way.
            if device.kind != MEMORY && device.direct.is_some() && !device.vendor.contains("Logitech") {
                self.devices.push(device);
            }
        }
        let mut devices = std::mem::take(&mut self.devices);
        for device in &mut devices {
            for (number, zone) in device.zones.iter_mut().enumerate() {
                // The server cannot know how many lights hang from a connector. Those that are
                // told and do not exist are ignored.
                let known = |r: &(String, u32, u32)| r.0 == device.name && r.1 == number as u32;
                if zone.lights == 0 && zone.max > 0 && !self.resized.iter().any(known) {
                    self.resize(device.index, number as u32, zone.max)?;
                    self.resized.push((device.name.clone(), number as u32, 0));
                    zone.lights = zone.max;
                }
            }
            if let Some((number, mode)) = &device.direct {
                let mut data = number.to_le_bytes().to_vec();
                data.extend(mode);
                self.send(device.index, UPDATE_MODE, &sized(&data))?;
            }
        }
        self.devices = devices;
        Ok(())
    }

    fn resize(&mut self, device: u32, zone: u32, lights: u32) -> Result<()> {
        let data = [zone.to_le_bytes(), lights.to_le_bytes()].concat();
        self.send(device, RESIZE_ZONE, &data)
    }

    pub fn show(&mut self, scene: &Scene) -> Result<()> {
        // The numbers of the devices may be others now, or Armoury Crate has just let go of them.
        if self.list_changed()? || self.taken != aura::taken() {
            self.find()?;
        }
        let now = Instant::now();
        let mut devices = std::mem::take(&mut self.devices);
        for device in &mut devices {
            if device.next.is_some_and(|next| now < next) {
                continue;
            }
            let colors = device.colors(scene);
            if colors != device.shown {
                self.send(device.index, UPDATE_LEDS, &sized(&colors))?;
                device.shown = colors;
                device.next = (device.kind == GRAPHICS).then(|| now + SLOW);
            }
        }
        self.devices = devices;
        Ok(())
    }

    fn send(&mut self, device: u32, kind: u32, data: &[u8]) -> Result<()> {
        let mut packet = b"ORGB".to_vec();
        for n in [device, kind, data.len() as u32] {
            packet.extend(n.to_le_bytes());
        }
        packet.extend(data);
        self.stream.write_all(&packet)
    }

    /// Waits for a packet of that kind.
    fn answer(&mut self, kind: u32) -> Result<Vec<u8>> {
        loop {
            while let Some((found, data)) = self.packet()? {
                if found == kind {
                    return Ok(data);
                }
            }
            let mut buffer = [0; 16384];
            match self.stream.read(&mut buffer)? {
                0 => return Err(ErrorKind::UnexpectedEof.into()),
                n => self.inbox.extend(&buffer[..n]),
            }
        }
    }

    /// Takes a whole packet out of the inbox.
    fn packet(&mut self) -> Result<Option<(u32, Vec<u8>)>> {
        if self.inbox.len() < 16 {
            return Ok(None);
        }
        let mut header = Reader::new(&self.inbox);
        if header.bytes(4)? != b"ORGB" {
            return Err(ErrorKind::InvalidData.into());
        }
        let (_, kind, size) = (header.u32()?, header.u32()?, header.u32()?);
        if size > MAX_PACKET {
            return Err(ErrorKind::InvalidData.into());
        }
        let end = 16 + size as usize;
        if self.inbox.len() < end {
            return Ok(None);
        }
        let data = self.inbox[16..end].to_vec();
        self.inbox.drain(..end);
        Ok(Some((kind, data)))
    }

    /// Reads what the server has said by itself, without waiting.
    fn list_changed(&mut self) -> Result<bool> {
        self.stream.set_nonblocking(true)?;
        let mut buffer = [0; 1024];
        let read = loop {
            match self.stream.read(&mut buffer) {
                Ok(0) => break Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.inbox.extend(&buffer[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break Ok(()),
                Err(e) => break Err(e),
            }
        };
        self.stream.set_nonblocking(false)?;
        read?;
        let mut changed = false;
        while let Some((kind, _)) = self.packet()? {
            changed |= kind == LIST_UPDATED;
        }
        Ok(changed)
    }
}

impl Drop for Server {
    /// Leaves the connectors as they were in the server. The lights keep their last colour.
    fn drop(&mut self) {
        for (name, zone, lights) in std::mem::take(&mut self.resized) {
            if let Some(index) = self.devices.iter().find(|d| d.name == name).map(|d| d.index) {
                let _ = self.resize(index, zone, lights);
            }
        }
    }
}

impl Device {
    fn read(index: u32, data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        r.u32()?; // Size of all this.
        let kind = r.u32()?;
        let (name, vendor) = (r.text()?, r.text()?);
        for _ in 0..4 {
            r.text()?; // Description, version, serial number and location.
        }
        let modes = r.u16()?;
        r.u32()?; // The active one.
        let mut direct = None;
        for number in 0..modes as u32 {
            let start = r.at;
            let name = r.text()?;
            // Value, flags, and limits and current values of speed, brightness and colours,
            // direction and colour mode.
            r.bytes(12 * 4)?;
            let colors = r.u16()? as usize;
            r.bytes(colors * 4)?;
            if name == "Direct" {
                direct = Some((number, data[start..r.at].to_vec()));
            }
        }
        let mut zones = Vec::new();
        for _ in 0..r.u16()? {
            r.text()?;
            let (_kind, _min, max, lights) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
            let matrix = r.u16()? as usize;
            r.bytes(matrix)?;
            zones.push(Zone { lights, max });
        }
        Ok(Self {
            index,
            kind,
            name,
            vendor,
            direct,
            zones,
            shown: Vec::new(),
            next: None,
        })
    }

    /// How many lights, and the colour of each one.
    fn colors(&self, scene: &Scene) -> Vec<u8> {
        let count: u32 = self.zones.iter().map(|z| z.lights).sum();
        let mut data = (count as u16).to_le_bytes().to_vec();
        for zone in &self.zones {
            for i in 0..zone.lights as usize {
                let color = if zone.lights == 1 {
                    scene.whole()
                } else {
                    scene.strip(i)
                };
                let [r, g, b] = color.map(byte);
                data.extend([r, g, b, 0]);
            }
        }
        data
    }
}

/// Data that begins with its own size, which counts too.
fn sized(data: &[u8]) -> Vec<u8> {
    let mut all = (data.len() as u32 + 4).to_le_bytes().to_vec();
    all.extend(data);
    all
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0 }
    }

    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let data = self.data.get(self.at..self.at + n);
        self.at += n;
        data.ok_or_else(|| Error::from(ErrorKind::InvalidData))
    }

    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    fn text(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        let text = String::from_utf8_lossy(self.bytes(n)?);
        Ok(text.trim_end_matches('\0').to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        let mut data = (s.len() as u16 + 1).to_le_bytes().to_vec();
        data.extend(s.as_bytes());
        data.push(0);
        data
    }

    fn controller() -> (Vec<u8>, Vec<u8>) {
        let mut mode = text("Direct");
        mode.extend([0; 48]);
        mode.extend(1u16.to_le_bytes());
        mode.extend([9, 8, 7, 0]);
        let mut data = vec![0; 4];
        data.extend(4u32.to_le_bytes());
        for s in ["Board", "ASUS", "d", "v", "s", "l"] {
            data.extend(text(s));
        }
        data.extend(1u16.to_le_bytes());
        data.extend(0u32.to_le_bytes());
        data.extend(&mode);
        data.extend(2u16.to_le_bytes());
        for (max, lights) in [(120u32, 0u32), (1, 1)] {
            data.extend(text("zone"));
            for n in [1, 0, max, lights] {
                data.extend(n.to_le_bytes());
            }
            data.extend(0u16.to_le_bytes());
        }
        (data, mode)
    }

    #[test]
    fn reads_a_controller() {
        let (data, mode) = controller();
        let device = Device::read(3, &data).unwrap();
        assert_eq!((device.index, device.kind), (3, 4));
        assert_eq!((device.name.as_str(), device.vendor.as_str()), ("Board", "ASUS"));
        assert_eq!(device.direct, Some((0, mode)));
        assert_eq!(device.zones, [Zone { lights: 0, max: 120 }, Zone { lights: 1, max: 1 }]);
        // One light: two bytes for how many, and four for the colour.
        assert_eq!(device.colors(&Scene::default()), [1, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn refuses_data_that_ends_early() {
        let (data, _) = controller();
        for n in 0..data.len() {
            assert!(Device::read(0, &data[..n]).is_err());
        }
    }
}
