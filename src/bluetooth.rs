use anyhow::{Context, Result};
use std::process::Command;
use std::time::Duration;
use std::thread;

#[derive(Debug, Clone)]
pub struct BtDevice {
    pub mac: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
}

#[derive(Debug, Clone)]
pub struct BtStatus {
    pub on: bool,
}

pub fn scan_discover() -> Result<Vec<String>> {
    let output = Command::new("bluetoothctl")
        .args(["--timeout", "8", "scan", "on"])
        .output()
        .context("Failed to run bluetoothctl scan")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{}\n{}", stdout, stderr);
    let mut devices = Vec::new();

    for line in combined.lines() {
        if let Some(rest) = line.strip_prefix("[NEW] Device ") {
            if let Some((mac, _name)) = rest.split_once(' ') {
                let mac = mac.trim().to_string();
                if !devices.contains(&mac) {
                    devices.push(mac);
                }
            }
        }
    }

    Ok(devices)
}

pub fn list_devices() -> Result<Vec<BtDevice>> {
    let mut devices = Vec::new();

    let paired_output = Command::new("bluetoothctl")
        .args(["devices", "Paired"])
        .output()
        .context("Failed to list paired devices")?;
    let paired_stdout = String::from_utf8_lossy(&paired_output.stdout);
    let paired_macs: Vec<String> = paired_stdout
        .lines()
        .filter_map(|l| l.strip_prefix("Device "))
        .filter_map(|rest| rest.split_once(' '))
        .map(|(mac, _)| mac.to_string())
        .collect();

    let all_output = Command::new("bluetoothctl")
        .args(["devices"])
        .output()
        .context("Failed to list devices")?;
    let all_stdout = String::from_utf8_lossy(&all_output.stdout);

    for line in all_stdout.lines() {
        if let Some(rest) = line.strip_prefix("Device ") {
            if let Some((mac, name)) = rest.split_once(' ') {
                let mac = mac.to_string();
                let name = name.to_string();
                let paired = paired_macs.contains(&mac);
                let connected = is_connected(&mac);
                devices.push(BtDevice { mac, name, paired, connected });
            }
        }
    }

    Ok(devices)
}

fn is_connected(mac: &str) -> bool {
    let output = Command::new("bluetoothctl")
        .args(["info", mac])
        .output();
    if let Ok(output) = output {
        let stdout = String::from_utf8_lossy(&output.stdout);
        stdout.contains("Connected: yes")
    } else {
        false
    }
}

pub fn pair(mac: &str) -> Result<()> {
    let output = Command::new("bluetoothctl")
        .args(["pair", mac])
        .output()
        .context("Failed to pair")?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Pairing failed: {}", stderr.trim());
    }
}

pub fn connect(mac: &str) -> Result<()> {
    let output = Command::new("bluetoothctl")
        .args(["connect", mac])
        .output()
        .context("Failed to connect bluetooth")?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("BT connect failed: {}", stderr.trim());
    }
}

pub fn disconnect(mac: &str) -> Result<()> {
    let output = Command::new("bluetoothctl")
        .args(["disconnect", mac])
        .output()
        .context("Failed to disconnect bluetooth")?;

    if output.status.success() {
        thread::sleep(Duration::from_millis(500));
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("BT disconnect failed: {}", stderr.trim());
    }
}

pub fn set_power(on: bool) -> Result<()> {
    let state = if on { "on" } else { "off" };
    let output = Command::new("bluetoothctl")
        .args(["power", state])
        .output()
        .context("Failed to toggle bluetooth")?;

    if output.status.success() {
        thread::sleep(Duration::from_millis(500));
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Failed to turn bluetooth {}: {}", state, stderr.trim());
    }
}

pub fn get_status() -> Result<BtStatus> {
    let output = Command::new("bluetoothctl")
        .args(["show"])
        .output()
        .context("Failed to get bt status")?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let on = stdout.contains("Powered: yes");
    Ok(BtStatus { on })
}
