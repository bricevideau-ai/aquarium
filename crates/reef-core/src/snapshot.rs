//! Versioned `.reef` binary checkpoint save/load for headless restarts and Godot replay.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use crate::config::TankConfig;
use crate::world::ReefWorld;

const MAGIC: &[u8; 4] = b"REEF";
const FORMAT_VERSION: u32 = 1;

fn write_f32_slice<W: Write>(w: &mut W, data: &[f32]) -> io::Result<()> {
    w.write_all(&(data.len() as u64).to_le_bytes())?;
    for &v in data {
        w.write_all(&v.to_le_bytes())?;
    }
    Ok(())
}

fn read_f32_vec<R: Read>(r: &mut R) -> io::Result<Vec<f32>> {
    let mut len_b = [0u8; 8];
    r.read_exact(&mut len_b)?;
    let len = u64::from_le_bytes(len_b) as usize;
    let mut out = vec![0.0_f32; len];
    let mut buf = [0u8; 4];
    for slot in &mut out {
        r.read_exact(&mut buf)?;
        *slot = f32::from_le_bytes(buf);
    }
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct ReefSnapshot {
    pub format_version: u32,
    pub sim_time_s: f64,
    pub config: TankConfig,
    pub bulk_temp_c: Vec<f32>,
    pub sand_temp_c: Vec<f32>,
    pub peak_patch_par: Vec<f32>,
    pub patch_flow_speed_ms: Vec<f32>,
    pub bed_pressure_pa: Vec<f32>,
}

pub fn save_snapshot(world: &ReefWorld, path: impl AsRef<Path>) -> io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::new(file);
    w.write_all(MAGIC)?;
    w.write_all(&FORMAT_VERSION.to_le_bytes())?;
    w.write_all(&world.sim_time_s.to_le_bytes())?;

    let cfg_json = serde_json::to_vec(&world.config)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    w.write_all(&(cfg_json.len() as u64).to_le_bytes())?;
    w.write_all(&cfg_json)?;

    write_f32_slice(&mut w, &world.thermal.temp_c)?;
    write_f32_slice(&mut w, &world.thermal.sand_temp_c)?;
    write_f32_slice(&mut w, &world.light.peak_patch_par)?;
    write_f32_slice(&mut w, &world.flow.patch_flow_speed_ms)?;
    write_f32_slice(&mut w, &world.flow.bed_pressure_pa)?;
    w.flush()
}

pub fn load_snapshot(path: impl AsRef<Path>) -> io::Result<ReefSnapshot> {
    let file = File::open(path)?;
    let mut r = BufReader::new(file);

    let mut magic = [0u8; 4];
    r.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid .reef snapshot magic header",
        ));
    }

    let mut ver_b = [0u8; 4];
    r.read_exact(&mut ver_b)?;
    let format_version = u32::from_le_bytes(ver_b);
    if format_version != FORMAT_VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unsupported .reef format version {}", format_version),
        ));
    }

    let mut time_b = [0u8; 8];
    r.read_exact(&mut time_b)?;
    let sim_time_s = f64::from_le_bytes(time_b);

    let mut cfg_len_b = [0u8; 8];
    r.read_exact(&mut cfg_len_b)?;
    let cfg_len = u64::from_le_bytes(cfg_len_b) as usize;
    let mut cfg_bytes = vec![0u8; cfg_len];
    r.read_exact(&mut cfg_bytes)?;
    let config: TankConfig = serde_json::from_slice(&cfg_bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    let bulk_temp_c = read_f32_vec(&mut r)?;
    let sand_temp_c = read_f32_vec(&mut r)?;
    let peak_patch_par = read_f32_vec(&mut r)?;
    let patch_flow_speed_ms = read_f32_vec(&mut r)?;
    let bed_pressure_pa = read_f32_vec(&mut r)?;

    Ok(ReefSnapshot {
        format_version,
        sim_time_s,
        config,
        bulk_temp_c,
        sand_temp_c,
        peak_patch_par,
        patch_flow_speed_ms,
        bed_pressure_pa,
    })
}
