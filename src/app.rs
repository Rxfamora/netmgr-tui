use crate::{bluetooth, wifi};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, PartialEq)]
pub enum Tab {
    Wifi,
    Bluetooth,
}

#[derive(Clone, PartialEq)]
pub enum InputField {
    Ssid,
    Password,
}

#[derive(Clone, PartialEq)]
pub enum InputMode {
    Normal,
    Connecting {
        ssid: String,
        password: String,
        field: InputField,
    },
    HiddenConnect {
        ssid: String,
        password: String,
        field: InputField,
    },
}

pub struct App {
    pub tab: Tab,
    pub input_mode: InputMode,
    pub wifi_networks: Vec<wifi::WifiNetwork>,
    pub bt_devices: Vec<bluetooth::BtDevice>,
    pub wifi_status: wifi::WifiStatus,
    pub bt_status: bluetooth::BtStatus,
    pub selected_wifi: usize,
    pub selected_bt: usize,
    pub status_message: String,
    pub status_is_error: bool,
    pub running: bool,
}

impl App {
    pub fn new() -> Self {
        let wifi_status = wifi::get_status().unwrap_or(wifi::WifiStatus {
            on: false,
            connected: None,
        });
        let bt_status = bluetooth::get_status().unwrap_or(bluetooth::BtStatus { on: false });

        Self {
            tab: Tab::Wifi,
            input_mode: InputMode::Normal,
            wifi_networks: Vec::new(),
            bt_devices: Vec::new(),
            wifi_status,
            bt_status,
            selected_wifi: 0,
            selected_bt: 0,
            status_message: String::new(),
            status_is_error: false,
            running: true,
        }
    }

    pub fn is_input_mode(&self) -> bool {
        !matches!(self.input_mode, InputMode::Normal)
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        if let InputMode::Normal = &self.input_mode {
            self.handle_normal_key(key)
        } else {
            self.handle_input_key(key)
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.running = false;
                true
            }
            KeyCode::Tab | KeyCode::Right => {
                self.tab = match self.tab {
                    Tab::Wifi => Tab::Bluetooth,
                    Tab::Bluetooth => Tab::Wifi,
                };
                self.status_message.clear();
                true
            }
            KeyCode::Left => {
                self.tab = match self.tab {
                    Tab::Wifi => Tab::Bluetooth,
                    Tab::Bluetooth => Tab::Wifi,
                };
                self.status_message.clear();
                true
            }
            KeyCode::Up => {
                match self.tab {
                    Tab::Wifi => {
                        self.selected_wifi = self.selected_wifi.saturating_sub(1);
                    }
                    Tab::Bluetooth => {
                        self.selected_bt = self.selected_bt.saturating_sub(1);
                    }
                }
                true
            }
            KeyCode::Down => {
                match self.tab {
                    Tab::Wifi => {
                        let max = self.wifi_networks.len().saturating_sub(1);
                        self.selected_wifi = self.selected_wifi.saturating_add(1).min(max);
                    }
                    Tab::Bluetooth => {
                        let max = self.bt_devices.len().saturating_sub(1);
                        self.selected_bt = self.selected_bt.saturating_add(1).min(max);
                    }
                }
                true
            }
            KeyCode::Char('s') => {
                self.status_message.clear();
                match self.tab {
                    Tab::Wifi => self.scan_wifi(),
                    Tab::Bluetooth => self.scan_bluetooth(),
                }
                true
            }
            KeyCode::Char('c') => {
                if self.tab == Tab::Wifi {
                    self.input_mode = InputMode::Connecting {
                        ssid: String::new(),
                        password: String::new(),
                        field: InputField::Ssid,
                    };
                }
                true
            }
            KeyCode::Char('h') => {
                if self.tab == Tab::Wifi {
                    self.input_mode = InputMode::HiddenConnect {
                        ssid: String::new(),
                        password: String::new(),
                        field: InputField::Ssid,
                    };
                }
                true
            }
            KeyCode::Char('f') => {
                if self.tab == Tab::Wifi && !self.wifi_networks.is_empty() {
                    let idx = self.selected_wifi.min(self.wifi_networks.len() - 1);
                    let ssid = self.wifi_networks[idx].ssid.clone();
                    match wifi::forget(&ssid) {
                        Ok(_) => {
                            self.set_status(format!("Forgot network: {}", ssid), false);
                            self.scan_wifi();
                        }
                        Err(e) => self.set_status(format!("{}", e), true),
                    }
                }
                true
            }
            KeyCode::Char('o') => {
                match self.tab {
                    Tab::Wifi => {
                        let new_state = !self.wifi_status.on;
                        match wifi::set_power(new_state) {
                            Ok(_) => {
                                self.wifi_status.on = new_state;
                                self.set_status(
                                    format!("WiFi {}", if new_state { "ON" } else { "OFF" }),
                                    false,
                                );
                            }
                            Err(e) => self.set_status(format!("{}", e), true),
                        }
                    }
                    Tab::Bluetooth => {
                        let new_state = !self.bt_status.on;
                        match bluetooth::set_power(new_state) {
                            Ok(_) => {
                                self.bt_status.on = new_state;
                                self.set_status(
                                    format!("Bluetooth {}", if new_state { "ON" } else { "OFF" }),
                                    false,
                                );
                            }
                            Err(e) => self.set_status(format!("{}", e), true),
                        }
                    }
                }
                true
            }
            KeyCode::Char('p') => {
                if self.tab == Tab::Bluetooth && !self.bt_devices.is_empty() {
                    let idx = self.selected_bt.min(self.bt_devices.len() - 1);
                    let mac = self.bt_devices[idx].mac.clone();
                    match bluetooth::pair(&mac) {
                        Ok(_) => {
                            self.set_status(format!("Paired with {}", mac), false);
                            let _ = self.refresh_bt_devices();
                        }
                        Err(e) => self.set_status(format!("{}", e), true),
                    }
                }
                true
            }
            KeyCode::Char('k') => {
                if self.tab == Tab::Bluetooth && !self.bt_devices.is_empty() {
                    let idx = self.selected_bt.min(self.bt_devices.len() - 1);
                    let mac = self.bt_devices[idx].mac.clone();
                    let is_connected = self.bt_devices[idx].connected;
                    if is_connected {
                        match bluetooth::disconnect(&mac) {
                            Ok(_) => {
                                self.set_status(format!("Disconnected from {}", mac), false);
                                let _ = self.refresh_bt_devices();
                            }
                            Err(e) => self.set_status(format!("{}", e), true),
                        }
                    } else {
                        match bluetooth::connect(&mac) {
                            Ok(_) => {
                                self.set_status(format!("Connected to {}", mac), false);
                                let _ = self.refresh_bt_devices();
                            }
                            Err(e) => self.set_status(format!("{}", e), true),
                        }
                    }
                }
                true
            }
            _ => true,
        }
    }

    fn handle_input_key(&mut self, key: KeyEvent) -> bool {
        match &mut self.input_mode {
            InputMode::Connecting { ssid, password, field }
            | InputMode::HiddenConnect { ssid, password, field } => {
                match key.code {
                    KeyCode::Esc => {
                        self.input_mode = InputMode::Normal;
                        self.status_message.clear();
                    }
                    KeyCode::Enter => {
                        let mode = self.input_mode.clone();
                        self.input_mode = InputMode::Normal;
                        match mode {
                            InputMode::Connecting { ssid, password, .. } => {
                                if ssid.is_empty() {
                                    self.set_status("SSID cannot be empty".to_string(), true);
                                } else {
                                    let res = if password.is_empty() {
                                        wifi::connect(&ssid, "")
                                    } else {
                                        wifi::connect(&ssid, &password)
                                    };
                                    match res {
                                        Ok(_) => {
                                            self.set_status(format!("Connected to {}", ssid), false);
                                            self.scan_wifi();
                                        }
                                        Err(e) => self.set_status(format!("{}", e), true),
                                    }
                                }
                            }
                            InputMode::HiddenConnect { ssid, password, .. } => {
                                if ssid.is_empty() {
                                    self.set_status("SSID cannot be empty".to_string(), true);
                                } else {
                                    let res = wifi::connect_hidden(&ssid, &password);
                                    match res {
                                        Ok(_) => {
                                            self.set_status(
                                                format!("Connected to hidden network {}", ssid),
                                                false,
                                            );
                                            self.scan_wifi();
                                        }
                                        Err(e) => self.set_status(format!("{}", e), true),
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    KeyCode::Tab => {
                        *field = match field {
                            InputField::Ssid => InputField::Password,
                            InputField::Password => InputField::Ssid,
                        };
                    }
                    KeyCode::Backspace => {
                        match field {
                            InputField::Ssid => { ssid.pop(); }
                            InputField::Password => { password.pop(); }
                        }
                    }
                    KeyCode::Char(ch) => {
                        if key.modifiers == KeyModifiers::NONE || key.modifiers == KeyModifiers::SHIFT {
                            match field {
                                InputField::Ssid => ssid.push(ch),
                                InputField::Password => password.push(ch),
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        true
    }

    fn scan_wifi(&mut self) {
        self.status_message = "Scanning WiFi...".to_string();
        self.status_is_error = false;
        match wifi::scan() {
            Ok(networks) => {
                self.wifi_networks = networks;
                self.selected_wifi = 0;
                if let Ok(status) = wifi::get_status() {
                    self.wifi_status = status;
                }
                self.set_status(
                    format!("Found {} networks", self.wifi_networks.len()),
                    false,
                );
            }
            Err(e) => self.set_status(format!("{}", e), true),
        }
    }

    fn scan_bluetooth(&mut self) {
        self.status_message = "Scanning Bluetooth...".to_string();
        self.status_is_error = false;
        let _ = bluetooth::scan_discover();
        let _ = self.refresh_bt_devices();
    }

    fn refresh_bt_devices(&mut self) -> Result<(), ()> {
        match bluetooth::list_devices() {
            Ok(devices) => {
                self.bt_devices = devices;
                self.selected_bt = 0;
                if let Ok(status) = bluetooth::get_status() {
                    self.bt_status = status;
                }
                self.set_status(
                    format!("Found {} Bluetooth devices", self.bt_devices.len()),
                    false,
                );
                Ok(())
            }
            Err(e) => {
                self.set_status(format!("{}", e), true);
                Err(())
            }
        }
    }

    fn set_status(&mut self, msg: String, is_error: bool) {
        self.status_message = msg;
        self.status_is_error = is_error;
    }
}
