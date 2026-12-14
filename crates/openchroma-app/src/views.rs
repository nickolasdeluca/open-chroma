//! Turns the service's status and config into the UI's models.
//!
//! Status arrives about ten times a second. LED colors are written into
//! long-lived models in place, so the UI repaints the dots instead of
//! rebuilding elements (which would also reset hover and focus).

use std::rc::Rc;

use openchroma::config::{ArgbChannel, Config, GameSource};
use openchroma::effects::Effect;
use serde_json::Value;
use slint::{Color, Model, ModelRc, SharedString, VecModel};

use crate::state::{self, State, EFFECT_LABELS, MAPPING_OPTIONS, MAPPING_SOURCES, ZONE_OPTIONS};
use crate::{
    AppRow, AppWindow, ChannelPreview, CheckRow, ColorRow, DeviceRow, EffectOption, EffectRow, MappingRow, PortEdit, PortRow, ProfileItem,
    SetupView, ZoneItem,
};

fn rgb(hex: &str) -> Color {
    let v = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn to_slint(c: openchroma::color::Color) -> Color {
    Color::from_rgb_u8(c.0.r, c.0.g, c.0.b)
}

pub fn from_slint(c: Color) -> openchroma::color::Color {
    openchroma::color::Color(openchroma::color::Rgb::new(c.red(), c.green(), c.blue()))
}

/// Sample a gradient through `colors` into slices for a `Swatch`.
fn gradient(colors: &[Color]) -> ModelRc<Color> {
    const SLICES: usize = 16;
    let slices: Vec<Color> = match colors.len() {
        0 => vec![Color::from_rgb_u8(0x1e, 0x22, 0x28)],
        1 => vec![colors[0]],
        n => (0..SLICES)
            .map(|i| {
                let pos = i as f32 / (SLICES - 1) as f32 * (n - 1) as f32;
                let k = (pos as usize).min(n - 2);
                let t = pos - k as f32;
                let (a, b) = (colors[k], colors[k + 1]);
                let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
                Color::from_rgb_u8(mix(a.red(), b.red()), mix(a.green(), b.green()), mix(a.blue(), b.blue()))
            })
            .collect(),
    };
    ModelRc::new(VecModel::from(slices))
}

fn swatch(e: &Effect) -> ModelRc<Color> {
    let rainbow = ["#ff4d4d", "#ffd34d", "#5EE6A8", "#4dc3ff", "#9b6bff"].map(rgb);
    match e {
        Effect::Off => gradient(&[]),
        Effect::Spectrum { .. } => gradient(&[rgb("#4dc3ff"), rgb("#9b6bff")]),
        Effect::Wave { .. } => gradient(&rainbow),
        Effect::Breathing { colors, .. } => {
            let mut c = vec![rgb("#0b0d10")];
            c.extend(colors.iter().map(|&c| to_slint(c)));
            c.push(rgb("#0b0d10"));
            gradient(&c)
        }
        Effect::Starlight { colors, background, .. } => {
            let mut c = vec![to_slint(*background)];
            c.extend(colors.iter().map(|&c| to_slint(c)));
            c.push(to_slint(*background));
            gradient(&c)
        }
        other => gradient(&state::effect_colors(other).unwrap_or_default().into_iter().map(to_slint).collect::<Vec<_>>()),
    }
}

/// Update a model in place, touching only rows that changed.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, items: Vec<T>) {
    if model.row_count() != items.len() {
        model.set_vec(items);
        return;
    }
    for (i, item) in items.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&item) {
            model.set_row_data(i, item);
        }
    }
}

/// Rows of LED colors backed by persistent models.
struct Leds {
    outer: Rc<VecModel<ColorRow>>,
    inner: Vec<Rc<VecModel<Color>>>,
}

impl Leds {
    fn new() -> Leds {
        Leds { outer: Rc::new(VecModel::default()), inner: Vec::new() }
    }

    fn model(&self) -> ModelRc<ColorRow> {
        ModelRc::from(self.outer.clone())
    }

    fn sync(&mut self, rows: Vec<Vec<Color>>) {
        let same_shape = rows.len() == self.inner.len() && rows.iter().zip(&self.inner).all(|(r, m)| r.len() == m.row_count());
        if !same_shape {
            self.inner = rows.into_iter().map(|r| Rc::new(VecModel::from(r))).collect();
            self.outer.set_vec(self.inner.iter().map(|m| ColorRow { c: ModelRc::from(m.clone()) }).collect::<Vec<_>>());
            return;
        }
        for (m, row) in self.inner.iter().zip(rows) {
            sync(m, row);
        }
    }
}

/// One ARGB channel drawn as fans or as a strip.
struct Channel {
    fans: Leds,
    strip: Rc<VecModel<Color>>,
}

impl Channel {
    fn new() -> Channel {
        Channel { fans: Leds::new(), strip: Rc::new(VecModel::default()) }
    }

    fn sync(&mut self, cfg: &ArgbChannel, leds: &[Color]) {
        if cfg.fans.is_empty() {
            sync(&self.strip, leds.to_vec());
            self.fans.sync(Vec::new());
        } else {
            let mut rest = leds;
            let fans = cfg
                .fans
                .iter()
                .map(|&n| {
                    let (fan, tail) = rest.split_at((n as usize).min(rest.len()));
                    rest = tail;
                    fan.to_vec()
                })
                .collect();
            self.fans.sync(fans);
            sync(&self.strip, Vec::new());
        }
    }

    fn preview(&self, index: usize, name: &str, is_fans: bool) -> ChannelPreview {
        ChannelPreview {
            index: index as i32,
            name: name.into(),
            is_fans,
            fans: self.fans.model(),
            strip: ModelRc::from(self.strip.clone()),
        }
    }
}

/// LED colors per device id, rows as in the service's status.
type Previews = std::collections::BTreeMap<String, Vec<Vec<Color>>>;

/// The models behind one `SetupPreview`.
struct Setup {
    keyboard: Leds,
    case_strips: Leds,
    motherboard: Leds,
    channels: Vec<Channel>,
    channels_left: Rc<VecModel<ChannelPreview>>,
    channels_right: Rc<VecModel<ChannelPreview>>,
    mouse: Rc<VecModel<Color>>,
    pad: Rc<VecModel<Color>>,
}

impl Setup {
    fn new() -> Setup {
        Setup {
            keyboard: Leds::new(),
            case_strips: Leds::new(),
            motherboard: Leds::new(),
            channels: (0..6).map(|_| Channel::new()).collect(),
            channels_left: Rc::new(VecModel::default()),
            channels_right: Rc::new(VecModel::default()),
            mouse: Rc::new(VecModel::default()),
            pad: Rc::new(VecModel::default()),
        }
    }

    fn view(&self) -> SetupView {
        SetupView {
            keyboard: self.keyboard.model(),
            case_strips: self.case_strips.model(),
            motherboard: self.motherboard.model(),
            channels_left: ModelRc::from(self.channels_left.clone()),
            channels_right: ModelRc::from(self.channels_right.clone()),
            mouse: ModelRc::from(self.mouse.clone()),
            pad: ModelRc::from(self.pad.clone()),
        }
    }

    fn sync(&mut self, config: &Config, previews: &Previews) {
        let device = |id: &str| previews.get(id).cloned().unwrap_or_default();
        self.keyboard.sync(device("keyboard"));
        self.case_strips.sync(device("case"));

        let argb = device("argb");
        let used = used_channels(config);
        for &i in &used {
            let leds = argb.get(i).cloned().unwrap_or_default();
            self.channels[i].sync(&config.argb_channels[i], &leds);
        }
        let channels: Vec<ChannelPreview> = used
            .iter()
            .map(|&i| self.channels[i].preview(i, &config.argb_channels[i].name, !config.argb_channels[i].fans.is_empty()))
            .collect();
        let (left, right) = channels.split_at(channels.len().min(1));
        sync(&self.channels_left, left.to_vec());
        sync(&self.channels_right, right.to_vec());

        // Headers without a configured length have empty rows; leave them out.
        self.motherboard.sync(device("motherboard").into_iter().filter(|r| !r.is_empty()).collect());

        let m = device("mouse").into_iter().next().unwrap_or_default();
        if m.len() >= 2 {
            sync(&self.mouse, vec![m[0], m[1], m.get(m.len() / 2 + 1).copied().unwrap_or(m[0])]);
        }
        if let Some(&c) = device("mousepad").first().and_then(|r| r.first()) {
            sync(&self.pad, vec![c]);
        }
    }
}

/// ARGB channels with LEDs set up, which are the ones the preview draws.
fn used_channels(config: &Config) -> Vec<usize> {
    (0..config.argb_channels.len().min(6)).filter(|&i| config.argb_channels[i].leds > 0).collect()
}

pub struct Views {
    setup: Setup,
    /// The setup with the edited profile's paint on top.
    paint: Setup,
    /// Row lengths per device, as last reported by the service.
    shapes: Previews,
    profiles: Rc<VecModel<ProfileItem>>,
    preview_strip: Rc<VecModel<Color>>,
    editor_colors: Rc<VecModel<Color>>,
    zones: Rc<VecModel<ZoneItem>>,
    port_previews: Vec<Leds>,
    port_rows: [Rc<VecModel<PortEdit>>; 2],
    mapping: Rc<VecModel<MappingRow>>,
    checks: Rc<VecModel<CheckRow>>,
    health: Rc<VecModel<CheckRow>>,
    apps: Rc<VecModel<AppRow>>,
    game_devices: Rc<VecModel<SharedString>>,
    device_rows: Rc<VecModel<DeviceRow>>,
    editor_shown: String,
}

fn strings(items: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>()))
}

impl Views {
    /// Create the models and attach them to the window once.
    pub fn new(ui: &AppWindow) -> Views {
        let v = Views {
            setup: Setup::new(),
            paint: Setup::new(),
            shapes: Previews::new(),
            profiles: Rc::new(VecModel::default()),
            preview_strip: Rc::new(VecModel::default()),
            editor_colors: Rc::new(VecModel::default()),
            zones: Rc::new(VecModel::default()),
            port_previews: (0..6).map(|_| Leds::new()).collect(),
            port_rows: [Rc::new(VecModel::default()), Rc::new(VecModel::default())],
            mapping: Rc::new(VecModel::default()),
            checks: Rc::new(VecModel::default()),
            health: Rc::new(VecModel::default()),
            apps: Rc::new(VecModel::default()),
            game_devices: Rc::new(VecModel::default()),
            device_rows: Rc::new(VecModel::default()),
            editor_shown: String::new(),
        };
        ui.set_setup(v.setup.view());
        ui.set_paint_setup(v.paint.view());
        ui.set_profiles(ModelRc::from(v.profiles.clone()));
        ui.set_preview_strip(ModelRc::from(v.preview_strip.clone()));
        ui.set_editor_colors(ModelRc::from(v.editor_colors.clone()));
        ui.set_zones(ModelRc::from(v.zones.clone()));
        ui.set_port_rows(ModelRc::new(VecModel::from(
            v.port_rows.iter().map(|m| PortRow { ports: ModelRc::from(m.clone()) }).collect::<Vec<_>>(),
        )));
        ui.set_mapping(ModelRc::from(v.mapping.clone()));
        ui.set_checks(ModelRc::from(v.checks.clone()));
        ui.set_health(ModelRc::from(v.health.clone()));
        ui.set_apps(ModelRc::from(v.apps.clone()));
        ui.set_game_devices(ModelRc::from(v.game_devices.clone()));
        ui.set_device_rows(ModelRc::from(v.device_rows.clone()));
        ui.set_zone_options(strings(&ZONE_OPTIONS));
        ui.set_mapping_options(strings(&MAPPING_OPTIONS));
        ui.set_link_options(strings(&[
            "Auto",
            "Chroma Link LED 0",
            "Chroma Link LED 1",
            "Chroma Link LED 2",
            "Chroma Link LED 3",
            "Chroma Link LED 4",
        ]));

        // Effect cards never change; their swatches show the effect, not the
        // profile's colors.
        let sample = |i: usize| -> ModelRc<Color> {
            let c = |s: &[&str]| s.iter().map(|h| rgb(h)).collect::<Vec<_>>();
            match i {
                0 => gradient(&c(&["#00c8ff"])),
                1 => gradient(&c(&["#0b0d10", "#00c8ff", "#0b0d10"])),
                2 => gradient(&c(&["#4dc3ff", "#9b6bff"])),
                3 => gradient(&c(&["#ff4d4d", "#ffd34d", "#5EE6A8", "#4dc3ff", "#9b6bff"])),
                4 => gradient(&c(&["#0010ff", "#00ffa0"])),
                5 => gradient(&c(&["#0010ff", "#00c8ff", "#00ffa0", "#00c8ff", "#0010ff"])),
                6 => gradient(&c(&["#0b0d2a", "#ffffff", "#0b0d2a", "#40a0ff", "#0b0d2a"])),
                _ => gradient(&[]),
            }
        };
        let rows: Vec<EffectRow> = (0..2)
            .map(|r| EffectRow {
                items: ModelRc::new(VecModel::from(
                    (r * 4..r * 4 + 4)
                        .map(|i| EffectOption { index: i as i32, label: EFFECT_LABELS[i].into(), swatch: sample(i) })
                        .collect::<Vec<_>>(),
                )),
            })
            .collect();
        ui.set_effect_rows(ModelRc::new(VecModel::from(rows)));
        v
    }

    pub fn refresh(&mut self, ui: &AppWindow, state: &State, status: &Value) {
        let Some(config) = state.config.as_ref() else { return };
        let devices: Vec<&Value> = status["devices"].as_array().map(|d| d.iter().collect()).unwrap_or_default();
        let preview = |d: &Value| -> Vec<Vec<Color>> {
            d["preview"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|row| row.as_array().into_iter().flatten().filter_map(Value::as_str).map(rgb).collect())
                .collect()
        };

        ui.set_devices_total(devices.len() as i32);
        ui.set_devices_connected(devices.iter().filter(|d| d["connected"] == true).count() as i32);

        // ---- settings
        ui.set_active_profile(config.active_profile.as_str().into());
        ui.set_brightness(config.brightness as f32 / 100.0);
        ui.set_games_allowed(config.sdk_enabled);

        // ---- setup preview
        let previews: Previews = devices.iter().filter_map(|d| Some((d["id"].as_str()?.to_string(), preview(d)))).collect();
        let has = |id: &str| previews.get(id).is_some_and(|rows| rows.iter().any(|r| !r.is_empty()));
        self.setup.sync(config, &previews);
        if let Some(profile) = state.profile() {
            let mut painted = previews.clone();
            for (id, rows) in painted.iter_mut() {
                for (r, row) in rows.iter_mut().enumerate() {
                    for (c, led) in row.iter_mut().enumerate() {
                        if let Some(color) = profile.painted(id, r, c) {
                            *led = to_slint(color);
                        }
                    }
                }
            }
            self.paint.sync(config, &painted);
            ui.set_has_paint(!profile.paint.is_empty());
        }
        let used = used_channels(config);
        ui.set_has_keyboard(has("keyboard"));
        ui.set_has_mouse(has("mouse"));
        ui.set_has_pad(has("mousepad"));
        ui.set_has_case(has("case") || !used.is_empty());
        let mut caption = Vec::new();
        if has("case") {
            caption.push("Lian Li O11 Dynamic".to_string());
        }
        caption.extend(used.iter().map(|&i| config.argb_channels[i].name.clone()));
        ui.set_case_caption(caption.join(" · ").into());
        let keyboard = previews.get("keyboard").cloned().unwrap_or_default();
        let case = previews.get("case").cloned().unwrap_or_default();
        let argb = previews.get("argb").cloned().unwrap_or_default();
        self.shapes = previews;

        // ---- profiles
        sync(
            &self.profiles,
            config
                .profiles
                .iter()
                .map(|p| ProfileItem {
                    name: p.name.as_str().into(),
                    effect: EFFECT_LABELS[state::effect_index(&p.effect)].into(),
                    swatch: swatch(&p.effect),
                    active: p.name == config.active_profile,
                })
                .collect(),
        );

        self.refresh_editor(ui, state, config, &keyboard, &case, &devices);
        self.refresh_ports(ui, state, status, &argb);
        self.refresh_games(ui, config, status, &devices);
        self.refresh_checks(ui, config, status, &devices);
        self.refresh_devices(config, &devices);
    }

    fn refresh_devices(&mut self, config: &Config, devices: &[&Value]) {
        sync(
            &self.device_rows,
            ordered(devices)
                .iter()
                .filter_map(|d| {
                    let id = d["id"].as_str()?;
                    let mut detail = vec![d["name"].as_str().map(friendly).unwrap_or_default()];
                    detail.push(match (d["restarting"] == true, d["connected"] == true) {
                        (true, _) => "restarting".into(),
                        (false, true) => d["firmware"].as_str().map_or("connected".into(), |f| format!("firmware {f}")),
                        (false, false) => "not connected".into(),
                    });
                    Some(DeviceRow {
                        id: id.into(),
                        name: device_kind(id).into(),
                        detail: detail.join(" · ").into(),
                        problem: d["restart_error"].as_str().map(|e| format!("Couldn't restart: {e}")).unwrap_or_default().into(),
                        restart_at_startup: config.restart_at_startup.contains(id),
                        restarting: d["restarting"] == true,
                    })
                })
                .collect(),
        );
    }

    fn refresh_editor(
        &mut self,
        ui: &AppWindow,
        state: &State,
        config: &Config,
        keyboard: &[Vec<Color>],
        case: &[Vec<Color>],
        devices: &[&Value],
    ) {
        let Some(profile) = state.profile() else { return };
        // The name field is the user's while they type; only reset it when a
        // different profile is opened.
        if self.editor_shown != state.editing {
            self.editor_shown = state.editing.clone();
            ui.set_editor_name(profile.name.as_str().into());
        }
        let e = &profile.effect;
        ui.set_editor_effect(state::effect_index(e) as i32);
        let colors = state::effect_colors(e).unwrap_or_default();
        sync(&self.editor_colors, colors.iter().map(|&c| to_slint(c)).collect());
        let period = state::effect_period(e);
        ui.set_show_colors(!colors.is_empty());
        ui.set_show_speed(period.is_some());
        ui.set_editor_speed(period.map(state::period_to_speed).unwrap_or(0.5));
        ui.set_editor_speed_label(period.map(|p| format!("{p:.1} s per cycle")).unwrap_or_default().into());
        ui.set_show_direction(state::effect_reverse(e).is_some());
        ui.set_editor_reverse(state::effect_reverse(e).unwrap_or(false));
        match e {
            Effect::Starlight { background, .. } => {
                ui.set_show_background(true);
                ui.set_editor_background(to_slint(*background));
            }
            _ => ui.set_show_background(false),
        }

        let mut strip: Vec<Color> = keyboard.get(2).cloned().unwrap_or_default();
        strip.extend(case.first().cloned().unwrap_or_default());
        sync(&self.preview_strip, strip);

        let has = |id: &str| devices.iter().any(|d| d["id"] == id);
        let mut zones = Vec::new();
        let mut zone = |key: &str, name: &str, device: &str| {
            let choice = state::zone_choice(profile.overrides.get(key));
            zones.push(ZoneItem {
                key: key.into(),
                name: name.into(),
                device: device.into(),
                choice: choice as i32,
                overridden: choice != 0,
            });
        };
        if has("keyboard") {
            zone("keyboard", "Keyboard", "BlackWidow Chroma V2");
        }
        if has("mouse") {
            zone("mouse", "Mouse", "Basilisk V3");
        }
        if has("mousepad") {
            zone("mousepad", "Mousepad", "Goliathus Chroma Extended");
        }
        if has("case") {
            zone("case", "Case strips", "Lian Li O11 Dynamic");
        }
        if has("argb") {
            for (i, ch) in config.argb_channels.iter().enumerate().filter(|(_, c)| c.leds > 0) {
                let detail = if ch.fans.is_empty() {
                    format!("ARGB channel {} · {} LEDs", i + 1, ch.leds)
                } else {
                    format!("ARGB channel {} · {} fans", i + 1, ch.fans.len())
                };
                zone(&format!("argb:{}", i + 1), &ch.name, &detail);
            }
        }
        if has("motherboard") {
            zone("motherboard", "Motherboard", "ASUS Aura");
        }
        sync(&self.zones, zones);
    }

    /// The LEDs (row, column) behind a click in the setup preview; see
    /// `paint` in `SetupPreview`.
    pub fn cells(&self, config: &Config, device: &str, row: usize, fan: usize, led: usize) -> Vec<(usize, usize)> {
        let rows = self.shapes.get(device).map(Vec::as_slice).unwrap_or_default();
        let cells = match device {
            "argb" => {
                let fans = config.argb_channels.get(row).map(|c| c.fans.as_slice()).unwrap_or_default();
                let offset: usize = fans.iter().take(fan).map(|&n| n as usize).sum();
                vec![(row, offset + led)]
            }
            // The preview leaves out headers without LEDs.
            "motherboard" => match rows.iter().enumerate().filter(|(_, r)| !r.is_empty()).nth(row) {
                Some((r, _)) => vec![(r, led)],
                None => Vec::new(),
            },
            // Logo, scroll wheel, then the underglow is drawn as one.
            "mouse" if led >= 2 => (2..rows.first().map_or(0, Vec::len)).map(|c| (0, c)).collect(),
            _ => vec![(row, led)],
        };
        cells.into_iter().filter(|&(r, c)| rows.get(r).is_some_and(|row| c < row.len())).collect()
    }

    /// Every LED of a device.
    pub fn device_cells(&self, device: &str) -> Vec<(usize, usize)> {
        let rows = self.shapes.get(device).map(Vec::as_slice).unwrap_or_default();
        rows.iter().enumerate().flat_map(|(r, row)| (0..row.len()).map(move |c| (r, c))).collect()
    }

    fn refresh_ports(&mut self, ui: &AppWindow, state: &State, status: &Value, argb: &[Vec<Color>]) {
        let ports = state.ports();
        let flashing = status["identify"].as_str().unwrap_or("");
        let mut edits = Vec::new();
        for (i, p) in ports.iter().enumerate().take(6) {
            let leds = argb.get(i).cloned().unwrap_or_default();
            // Preview the draft's shape with whatever colors are live.
            let shaped: Vec<Color> = (0..p.leds as usize).map(|k| leds.get(k).copied().unwrap_or(rgb("#262a31"))).collect();
            let rows = if p.fans.is_empty() {
                shaped.chunks(16).map(<[Color]>::to_vec).collect()
            } else {
                let mut rest = shaped.as_slice();
                p.fans
                    .iter()
                    .map(|&n| {
                        let (fan, tail) = rest.split_at((n as usize).min(rest.len()));
                        rest = tail;
                        fan.to_vec()
                    })
                    .collect()
            };
            self.port_previews[i].sync(rows);
            edits.push(PortEdit {
                index: i as i32,
                name: p.name.as_str().into(),
                is_fans: !p.fans.is_empty(),
                fans: p.fans.len().max(1) as i32,
                fan_leds: p.fans.first().copied().unwrap_or(8) as i32,
                leds: p.leds as i32,
                link: p.chroma_link_led.map_or(0, |l| l as i32 + 1),
                used: p.leds > 0,
                flashing: flashing == format!("argb:{}", i + 1),
                preview: self.port_previews[i].model(),
            });
        }
        let (a, b) = edits.split_at(edits.len().min(3));
        sync(&self.port_rows[0], a.to_vec());
        sync(&self.port_rows[1], b.to_vec());
        ui.set_ports_dirty(state.port_draft.is_some());
    }

    fn refresh_games(&mut self, ui: &AppWindow, config: &Config, status: &Value, devices: &[&Value]) {
        let category_name = |c: &str| match c {
            "keyboard" => "Keyboard",
            "mouse" => "Mouse",
            "mousepad" => "Mousepad",
            "chromalink" => "Chroma Link",
            "headset" => "Headset",
            "keypad" => "Keypad",
            _ => "Device",
        };

        let sessions = status["sessions"].as_array().cloned().unwrap_or_default();
        match sessions.iter().find(|s| s["active"] == true) {
            Some(s) => {
                let title = s["title"].as_str().unwrap_or("A game").to_string();
                let cats: Vec<String> =
                    s["categories"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect();
                // Which of the user's devices show what the game draws.
                let shown: Vec<String> = devices
                    .iter()
                    .filter(|d| d["game"].as_str().is_some_and(|g| cats.iter().any(|c| c == g)))
                    .filter_map(|d| d["name"].as_str().map(friendly))
                    .collect();
                let kind = if s["client"]["kind"] == "rest" { "REST API" } else { "Native SDK" };
                let minutes = s["seconds"].as_u64().unwrap_or(0) / 60;
                ui.set_game_title(title.as_str().into());
                ui.set_game_detail(format!("{kind} · controlling the lights for {minutes} min").into());
                ui.set_game_banner(if shown.is_empty() {
                    format!("{title} is connected but hasn't drawn on your devices yet.").into()
                } else {
                    format!("{title} is controlling the {}. Your profile keeps running on everything else.", join_and(&shown)).into()
                });
                sync(&self.game_devices, cats.iter().map(|c| SharedString::from(category_name(c))).collect());
            }
            None => {
                ui.set_game_title("".into());
                sync(&self.game_devices, Vec::new());
            }
        }

        sync(
            &self.mapping,
            ordered(devices)
                .iter()
                .filter_map(|d| {
                    let id = d["id"].as_str()?;
                    let natural = match id {
                        "keyboard" => GameSource::Keyboard,
                        "mouse" => GameSource::Mouse,
                        "mousepad" => GameSource::Mousepad,
                        _ => GameSource::ChromaLink,
                    };
                    let current = config.game_mapping.get(id).copied().unwrap_or(natural);
                    Some(MappingRow {
                        id: id.into(),
                        name: device_kind(id).into(),
                        detail: d["name"].as_str().map(friendly).unwrap_or_default().into(),
                        choice: MAPPING_SOURCES.iter().position(|s| *s == current).unwrap_or(0) as i32,
                    })
                })
                .collect(),
        );

        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let live: Vec<&str> = sessions.iter().filter_map(|s| s["title"].as_str()).collect();
        sync(
            &self.apps,
            status["apps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| {
                    let title = a["title"].as_str().unwrap_or("?");
                    let kind = if a["client"] == "rest" { "REST API" } else { "Native SDK" };
                    let when = if live.contains(&title) {
                        "connected now".to_string()
                    } else {
                        ago(now.saturating_sub(a["last_seen"].as_u64().unwrap_or(0)))
                    };
                    AppRow { title: title.into(), detail: format!("{kind} · {when}").into(), allowed: a["allowed"] != false }
                })
                .collect(),
        );
    }
    /// The setup check, and the game connection checks the Games page shows
    /// from it. Each problem names the fix the app can apply (see `fix` in
    /// main.rs), or none.
    fn refresh_checks(&mut self, ui: &AppWindow, config: &Config, status: &Value, devices: &[&Value]) {
        let row = |label: &str, ok: bool, detail: String, action: &str, fix: &str| CheckRow {
            label: label.into(),
            ok,
            detail: detail.into(),
            action: if ok { "".into() } else { action.into() },
            fix: fix.into(),
        };
        let conflict = |name: &str| status["conflicts"].as_array().is_some_and(|c| c.iter().any(|v| v == name));
        let razer = conflict("razer");
        let connected = |id: &str| devices.iter().any(|d| d["id"] == id && d["connected"] == true);

        // Keep details to one line on the Games page; its card can't grow.
        let dll = |name: &str, label: &str, folder: &str| {
            let state = status["sdk_dlls"][name].as_str();
            let detail = match state {
                Some("openchroma") => format!("OpenChroma's {name} is in {folder}"),
                Some("razer") => "Razer's version is installed, so games talk to Razer".to_string(),
                Some(_) => format!("{name} is missing from {folder}"),
                None => "Unknown; update the service".to_string(),
            };
            row(label, state == Some("openchroma"), detail, if state.is_some() { "Install OpenChroma's" } else { "" }, "sdk_dlls")
        };
        let port = status["sdk_port"].as_u64().unwrap_or(54235);
        let bound = status["sdk_port_bound"] == true;
        let rest = row(
            "Web and Unity games",
            bound,
            if bound {
                format!("Listening for games on port {port}")
            } else if razer {
                format!("Razer's SDK service is using port {port}")
            } else {
                format!("Another program is using port {port}")
            },
            if razer { "Stop Razer's services" } else { "" },
            "razer",
        );
        let games = vec![
            dll("RzChromaSDK64.dll", "Native games (64-bit)", "System32"),
            dll("RzChromaSDK.dll", "Native games (32-bit)", "SysWOW64"),
            rest,
        ];

        let found = devices.iter().filter(|d| d["connected"] == true).count();
        let mut health = vec![
            row(
                "Devices",
                found > 0,
                if found > 0 {
                    format!("{found} connected")
                } else {
                    "No supported device is connected. Check the list of supported devices.".into()
                },
                "Supported devices",
                "devices",
            ),
            row(
                "Razer Synapse",
                !razer,
                if razer {
                    "Razer's lighting services are running and compete with OpenChroma for your devices and games.".into()
                } else {
                    "Not running".into()
                },
                "Stop and disable them",
                "razer",
            ),
        ];
        if connected("motherboard") {
            let armoury = conflict("armoury_crate");
            health.push(row(
                "Armoury Crate",
                !armoury,
                if armoury {
                    "Its lighting service (LightingService) can take your motherboard back. Stop it in Windows Services, or uninstall Armoury Crate.".into()
                } else {
                    "Not running".into()
                },
                "",
                "",
            ));
        }
        if connected("argb") {
            let set_up = config.argb_channels.iter().any(|c| c.leds > 0);
            health.push(row(
                "ARGB ports",
                set_up,
                if set_up {
                    "Set up".into()
                } else {
                    "The controller can't tell what's plugged in, so your fans stay dark until you set how many LEDs each port drives."
                        .into()
                },
                "Set up ports",
                "argb",
            ));
        }
        health.extend(games.iter().cloned());
        ui.set_problems(health.iter().filter(|c| !c.ok).count() as i32);
        sync(&self.health, health);
        sync(&self.checks, games);
    }
}

/// Devices in the order the pages list them.
fn ordered<'a>(devices: &[&'a Value]) -> Vec<&'a Value> {
    const ORDER: [&str; 6] = ["keyboard", "mouse", "mousepad", "case", "argb", "motherboard"];
    let mut ordered = devices.to_vec();
    ordered.sort_by_key(|d| ORDER.iter().position(|id| d["id"] == *id).unwrap_or(ORDER.len()));
    ordered
}

/// What a device is to the user, by its id.
fn device_kind(id: &str) -> &'static str {
    match id {
        "keyboard" => "Keyboard",
        "mouse" => "Mouse",
        "mousepad" => "Mousepad",
        "case" => "Case strips",
        "motherboard" => "Motherboard",
        _ => "ARGB fans",
    }
}

/// "Razer BlackWidow Chroma V2" -> "BlackWidow Chroma V2".
fn friendly(name: &str) -> String {
    name.strip_prefix("Razer ").unwrap_or(name).to_string()
}

fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

fn ago(secs: u64) -> String {
    match secs {
        0..=89 => "just now".into(),
        90..=3599 => format!("{} min ago", secs / 60),
        3600..=86399 => format!("{} h ago", secs / 3600),
        _ => format!("{} days ago", secs / 86400),
    }
}

/// The sidebar's update card, from `GET /api/update`.
pub fn show_update(ui: &AppWindow, update: &Value) {
    let available = update["available"] == true;
    ui.set_update_version(if available { update["latest"].as_str().unwrap_or_default().into() } else { "".into() });
    let progress = match update["state"].as_str() {
        Some("downloading") => "Downloading the update…",
        Some("installing") => "Installing. OpenChroma will restart in a moment.",
        _ => "",
    };
    ui.set_update_progress(progress.into());
    ui.set_update_error(update["error"].as_str().unwrap_or_default().into());
}
