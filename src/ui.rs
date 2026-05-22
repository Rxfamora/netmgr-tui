use crate::app::{App, InputField, InputMode, Tab};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{
    Block, BorderType, Borders, Cell, Clear, Paragraph, Row, Table, Tabs,
};
use ratatui::Frame;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let [header_area, content_area, footer_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(1),
        Constraint::Length(4),
    ])
    .areas(area);

    render_header(frame, header_area, app);
    render_content(frame, content_area, app);
    render_footer(frame, footer_area, app);

    if app.is_input_mode() {
        render_input_popup(frame, area, app);
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let [title_area, tabs_area] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);

    let title = Line::from(Span::styled(
        " NetMgr TUI",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(Paragraph::new(title), title_area);

    let tab_titles = vec![" WiFi ", " Bluetooth "];
    let selected = match app.tab {
        Tab::Wifi => 0,
        Tab::Bluetooth => 1,
    };
    let tabs = Tabs::new(tab_titles)
        .select(selected)
        .block(Block::default().borders(Borders::NONE))
        .style(Style::default().fg(Color::White))
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(tabs, tabs_area);
}

fn render_content(frame: &mut Frame, area: Rect, app: &App) {
    match app.tab {
        Tab::Wifi => render_wifi_table(frame, area, app),
        Tab::Bluetooth => render_bt_table(frame, area, app),
    }
}

fn render_wifi_table(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" WiFi Networks ")
        .border_type(BorderType::Rounded);

    if app.wifi_networks.is_empty() {
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let text = Text::from(Line::from(Span::styled(
            " No networks found. Press 's' to scan.",
            Style::default().fg(Color::DarkGray),
        )));
        frame.render_widget(Paragraph::new(text), inner);
        return;
    }

    let widths = [
        Constraint::Percentage(50),
        Constraint::Percentage(20),
        Constraint::Percentage(30),
    ];

    let header = Row::new(vec![
        Cell::from(Line::from(Span::styled("SSID", Style::default().add_modifier(Modifier::BOLD)))),
        Cell::from(Line::from(Span::styled("Signal", Style::default().add_modifier(Modifier::BOLD)))),
        Cell::from(Line::from(Span::styled("Security", Style::default().add_modifier(Modifier::BOLD)))),
    ])
    .style(Style::default().fg(Color::Cyan));

    let rows: Vec<Row> = app
        .wifi_networks
        .iter()
        .map(|net| {
            let signal_bar = signal_bar(net.signal);
            let is_connected = app
                .wifi_status
                .connected
                .as_ref()
                .map(|c| c == &net.ssid)
                .unwrap_or(false);
            let style = if is_connected {
                Style::default().fg(Color::Green)
            } else {
                Style::default()
            };

            Row::new(vec![
                Cell::from(Line::from(Span::styled(&net.ssid, style))),
                Cell::from(Line::from(Span::styled(
                    format!("{} {:>3}%", signal_bar, net.signal),
                    Style::default().fg(signal_color(net.signal)),
                ))),
                Cell::from(Line::from(Span::styled(&net.security, Style::default()))),
            ])
            .style(style)
        })
        .collect();

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    let mut state = ratatui::widgets::TableState::default().with_selected(Some(app.selected_wifi));
    frame.render_stateful_widget(table, area, &mut state);
}

fn render_bt_table(frame: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Bluetooth Devices ")
        .border_type(BorderType::Rounded);

    if app.bt_devices.is_empty() {
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let text = Text::from(Line::from(Span::styled(
            " No devices found. Press 's' to scan.",
            Style::default().fg(Color::DarkGray),
        )));
        frame.render_widget(Paragraph::new(text), inner);
        return;
    }

    let widths = [
        Constraint::Percentage(35),
        Constraint::Percentage(35),
        Constraint::Percentage(15),
        Constraint::Percentage(15),
    ];

    let header = Row::new(vec![
        Cell::from(Line::from(Span::styled("Name", Style::default().add_modifier(Modifier::BOLD)))),
        Cell::from(Line::from(Span::styled("MAC", Style::default().add_modifier(Modifier::BOLD)))),
        Cell::from(Line::from(Span::styled("Paired", Style::default().add_modifier(Modifier::BOLD)))),
        Cell::from(Line::from(Span::styled("Conn.", Style::default().add_modifier(Modifier::BOLD)))),
    ])
    .style(Style::default().fg(Color::Cyan));

    let rows: Vec<Row> = app
        .bt_devices
        .iter()
        .map(|dev| {
            Row::new(vec![
                Cell::from(Line::from(Span::styled(&dev.name, Style::default()))),
                Cell::from(Line::from(Span::styled(
                    &dev.mac,
                    Style::default().fg(Color::DarkGray),
                ))),
                Cell::from(Line::from(Span::styled(
                    if dev.paired { "Yes" } else { "No" },
                    Style::default().fg(if dev.paired { Color::Green } else { Color::Red }),
                ))),
                Cell::from(Line::from(Span::styled(
                    if dev.connected { "Yes" } else { "No" },
                    Style::default().fg(if dev.connected { Color::Green } else { Color::DarkGray }),
                ))),
            ])
        })
        .collect();

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    let mut state = ratatui::widgets::TableState::default().with_selected(Some(app.selected_bt));
    frame.render_stateful_widget(table, area, &mut state);
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App) {
    let [status_area, keys_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(3)]).areas(area);

    let status_style = if app.status_is_error {
        Style::default().fg(Color::Red)
    } else {
        Style::default().fg(Color::Green)
    };
    let status = Line::from(Span::styled(&app.status_message, status_style));
    frame.render_widget(Paragraph::new(status), status_area);

    let keys = match app.tab {
        Tab::Wifi => vec![
            " [s] Scan  ",
            " [c] Connect  ",
            " [h] Hidden  ",
            " [f] Forget  ",
            " [o] On/Off  ",
            " [q] Quit  ",
        ],
        Tab::Bluetooth => vec![
            " [s] Scan  ",
            " [p] Pair  ",
            " [k] Connect/Disconnect  ",
            " [o] On/Off  ",
            " [q] Quit  ",
        ],
    };

    let spans: Vec<Span> = keys
        .iter()
        .flat_map(|k| {
            vec![
                Span::styled(*k, Style::default().fg(Color::White)),
            ]
        })
        .collect();

    let keys_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" Keys ");

    let inner = keys_block.inner(keys_area);
    frame.render_widget(keys_block, keys_area);
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

fn render_input_popup(frame: &mut Frame, area: Rect, app: &App) {
    let popup_area = centered_rect(60, 40, area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Thick)
        .title(match &app.input_mode {
            InputMode::Connecting { .. } => " Connect to Network ",
            InputMode::HiddenConnect { .. } => " Connect to Hidden Network ",
            _ => " Input ",
        })
        .style(Style::default().bg(Color::Black));

    frame.render_widget(Clear, popup_area);
    frame.render_widget(block, popup_area);

    let inner = Block::default()
        .borders(Borders::NONE)
        .inner(popup_area);

    let (ssid, password, field) = match &app.input_mode {
        InputMode::Connecting { ssid, password, field }
        | InputMode::HiddenConnect { ssid, password, field } => (ssid, password, field),
        _ => return,
    };

    let [ssid_row, pass_row] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(3)]).areas(inner);

    let ssid_style = if *field == InputField::Ssid {
        Style::default().bg(Color::DarkGray)
    } else {
        Style::default()
    };
    let pass_style = if *field == InputField::Password {
        Style::default().bg(Color::DarkGray)
    } else {
        Style::default()
    };

    let ssid_input = Paragraph::new(Text::from(Line::from(Span::raw(ssid.as_str()))))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" SSID ")
                .style(ssid_style),
        );
    frame.render_widget(ssid_input, ssid_row);

    let password_dots: String = password.chars().map(|_| '*').collect();
    let pass_input = Paragraph::new(Text::from(Line::from(Span::raw(password_dots))))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Password ")
                .style(pass_style),
        );
    frame.render_widget(pass_input, pass_row);

    let hint = match &app.input_mode {
        InputMode::Connecting { .. } => "Tab: switch field  Enter: connect  Esc: cancel",
        InputMode::HiddenConnect { .. } => {
            "Tab: switch field  Enter: connect hidden  Esc: cancel"
        }
        _ => "",
    };
    let hint_area = Rect::new(inner.x, inner.y + 6, inner.width, 1);
    frame.render_widget(
        Paragraph::new(Text::from(Line::from(Span::styled(
            hint,
            Style::default().fg(Color::DarkGray),
        )))),
        hint_area,
    );
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup = Layout::vertical([
        Constraint::Length((r.height * (100 - percent_y)) / 200),
        Constraint::Length((r.height * percent_y) / 100),
        Constraint::Length((r.height * (100 - percent_y)) / 200),
    ])
    .split(r)[1];

    Layout::horizontal([
        Constraint::Length((r.width * (100 - percent_x)) / 200),
        Constraint::Length((r.width * percent_x) / 100),
        Constraint::Length((r.width * (100 - percent_x)) / 200),
    ])
    .split(popup)[1]
}

fn signal_bar(signal: u8) -> String {
    let bars = match signal {
        0..=20 => "\u{2581}",
        21..=40 => "\u{2584}",
        41..=60 => "\u{2586}",
        61..=80 => "\u{2588}\u{2588}",
        _ => "\u{2588}\u{2588}\u{2588}",
    };
    bars.to_string()
}

fn signal_color(signal: u8) -> Color {
    match signal {
        0..=20 => Color::Red,
        21..=40 => Color::Yellow,
        41..=60 => Color::Yellow,
        61..=80 => Color::Green,
        _ => Color::Green,
    }
}
