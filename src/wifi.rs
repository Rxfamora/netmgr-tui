use anyhow::{Context, Result};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    #[allow(dead_code)]
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub struct WifiStatus {
    pub on: bool,
    pub connected: Option<String>,
}

fn run_iwctl(args: &[&str]) -> Result<String> {
    let output = Command::new("iwctl")
        .args(args)
        .output()
        .context("Failed to run iwctl")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        let msg = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        anyhow::bail!("iwctl {} failed: {}", args.join(" "), msg);
    }

    Ok(stdout.to_string())
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.next() == Some('[') {
                while let Some(&c) = chars.peek() {
                    if c.is_ascii_alphabetic() || c == '~' {
                        chars.next();
                        break;
                    }
                    chars.next();
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn get_device_name() -> Result<String> {
    let output = run_iwctl(&["station", "list"])?;
    for line in output.lines() {
        let cleaned = strip_ansi(line);
        let parts: Vec<&str> = cleaned.split_whitespace().collect();
        if parts.is_empty() || parts[0] == "Name" {
            continue;
        }
        if parts[0].contains("wlan") || parts[0].contains("wlp") || parts[0].contains("wlx") {
            return Ok(parts[0].to_string());
        }
    }
    Ok("wlan0".to_string())
}

fn get_adapter_name() -> Result<String> {
    let output = run_iwctl(&["device", "list"])?;
    for line in output.lines() {
        let cleaned = strip_ansi(line);
        let parts: Vec<&str> = cleaned.split_whitespace().collect();
        if parts.len() >= 4 && (parts[0].contains("wlan") || parts[0].contains("wlp") || parts[0].contains("wlx")) {
            return Ok(parts[3].to_string());
        }
    }
    Ok("phy0".to_string())
}

pub fn scan() -> Result<Vec<WifiNetwork>> {
    let dev = get_device_name()?;
    let _ = run_iwctl(&["station", &dev, "scan"]);

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let status = run_iwctl(&["station", &dev, "show"])?;
        let cleaned = strip_ansi(&status);
        if cleaned.contains("Scanning              no") || cleaned.contains("Scanning              yes") == false {
            break;
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }

    let output = run_iwctl(&["station", &dev, "get-networks"])?;
    let cleaned = strip_ansi(&output);
    let mut networks = Vec::new();

    for line in cleaned.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Available")
            || trimmed.starts_with("Network")
            || trimmed.starts_with("--")
            || trimmed.starts_with("No networks")
        {
            continue;
        }

        let selected = line.contains('>');
        let normalized = line.replace('>', " ");
        let parts: Vec<&str> = normalized
            .split(|c: char| c.is_whitespace() && c != '\t')
            .filter(|s| !s.is_empty())
            .collect();

        if parts.len() < 3 {
            continue;
        }

        let ssid = parts[0].to_string();
        if ssid.eq_ignore_ascii_case("Name") || ssid.eq_ignore_ascii_case("Settable") {
            continue;
        }

        let security = parts[parts.len() - 2].to_string();
        let signal_str = parts[parts.len() - 1];
        let bar_count = signal_str.chars().filter(|&c| c == '*').count();
        let signal = (bar_count.min(4) as u8) * 25;

        networks.push(WifiNetwork {
            ssid,
            signal,
            security,
            selected,
        });
    }

    networks.sort_by(|a, b| b.signal.cmp(&a.signal));
    Ok(networks)
}

pub fn connect(ssid: &str, password: &str) -> Result<()> {
    let dev = get_device_name()?;
    let mut args = vec!["--passphrase", password, "station", &dev, "connect", ssid];
    if password.is_empty() {
        args = vec!["station", &dev, "connect", ssid];
    }
    let args_refs: Vec<&str> = args.iter().map(|s| *s).collect();
    run_iwctl(&args_refs)?;
    Ok(())
}

pub fn connect_hidden(ssid: &str, password: &str) -> Result<()> {
    let dev = get_device_name()?;
    let mut args = vec!["--passphrase", password, "station", &dev, "connect-hidden", ssid];
    if password.is_empty() {
        args = vec!["station", &dev, "connect-hidden", ssid];
    }
    let args_refs: Vec<&str> = args.iter().map(|s| *s).collect();
    run_iwctl(&args_refs)?;
    Ok(())
}

pub fn forget(ssid: &str) -> Result<()> {
    run_iwctl(&["known-networks", ssid, "forget"])?;
    Ok(())
}

pub fn set_power(on: bool) -> Result<()> {
    let adapter = get_adapter_name()?;
    let state = if on { "on" } else { "off" };
    run_iwctl(&["adapter", &adapter, "set-property", "Powered", state])?;
    Ok(())
}

pub fn get_status() -> Result<WifiStatus> {
    let dev = get_device_name()?;

    let device_output = run_iwctl(&["device", "list"])?;
    let cleaned = strip_ansi(&device_output);
    let on = cleaned.contains(&format!("{}                on", dev))
        || cleaned.contains(&format!("{}              on", dev));

    let station_output = run_iwctl(&["station", &dev, "show"])?;
    let cleaned_station = strip_ansi(&station_output);

    let connected = cleaned_station
        .lines()
        .find(|l| l.contains("Connected network"))
        .and_then(|l| {
            let parts: Vec<&str> = l.split_whitespace().collect();
            if parts.len() >= 3 {
                Some(parts[2..].join(" "))
            } else {
                None
            }
        });

    Ok(WifiStatus { on, connected })
}
