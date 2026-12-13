//! Clean-room importer for user-provided Zalith Version 8 control-layout data.
use super::{ControlStyle, CustomButton, Placement, Settings};
use serde::{Deserialize, Serialize};

const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
const MAX_BUTTONS: usize = super::custom::MAX_CUSTOM_BUTTONS;
const MAX_EXPR_BYTES: usize = 8192;
const MAX_EXPR_TOKENS: usize = 4096;
const MAX_EXPR_DEPTH: usize = 48;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZalithImportReport {
    pub version: u32,
    pub name: String,
    pub ordinary_buttons: usize,
    pub drawers: usize,
    pub drawer_buttons: usize,
    pub imported_buttons: usize,
    pub mapped_keycodes: usize,
    pub buttons_with_unmapped_keys: usize,
    pub unmapped_keycodes: Vec<i32>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DynamicPosition {
    pub x: String,
    pub y: String,
    pub width: f32,
    pub height: f32,
    pub scaled_at: f32,
}

impl DynamicPosition {
    pub fn evaluate(
        &self,
        screen_width: f32,
        screen_height: f32,
        button_scale: f32,
    ) -> Result<[f32; 4], String> {
        if !screen_width.is_finite()
            || !screen_height.is_finite()
            || screen_width <= 0.0
            || screen_height <= 0.0
            || !button_scale.is_finite()
            || !self.scaled_at.is_finite()
            || self.scaled_at <= 0.0
        {
            return Err("invalid screen or layout scale".into());
        }
        let preferred_scale = self.scaled_at * button_scale.clamp(0.5, 2.0);
        let context = Variables {
            screen_width: f64::from(screen_width),
            screen_height: f64::from(screen_height),
            preferred_scale: f64::from(preferred_scale),
            margin: 0.0,
            width: f64::from(self.width) * f64::from(preferred_scale) / f64::from(self.scaled_at),
            height: f64::from(self.height) * f64::from(preferred_scale) / f64::from(self.scaled_at),
        };
        let x = evaluate_expression(&self.x, context)?;
        let y = evaluate_expression(&self.y, context)?;
        let width = context.width;
        let height = context.height;
        if [x, y, width, height].iter().any(|v| !v.is_finite())
            || width <= 0.0
            || height <= 0.0
            || width > f64::from(screen_width) * 4.0
            || height > f64::from(screen_height) * 4.0
            || x.abs() > f64::from(screen_width) * 8.0
            || y.abs() > f64::from(screen_height) * 8.0
        {
            return Err("layout expression produced an unsafe or out-of-range rectangle".into());
        }
        Ok([x as f32, y as f32, width as f32, height as f32])
    }
}

#[derive(Clone, Copy)]
struct Variables {
    screen_width: f64,
    screen_height: f64,
    preferred_scale: f64,
    margin: f64,
    width: f64,
    height: f64,
}

impl Variables {
    fn get(self, name: &str) -> Option<f64> {
        match name {
            "screen_width" => Some(self.screen_width),
            "screen_height" => Some(self.screen_height),
            "preferred_scale" => Some(self.preferred_scale),
            "margin" => Some(self.margin),
            "width" => Some(self.width),
            "height" => Some(self.height),
            _ => None,
        }
    }
}

struct Expression<'a> {
    bytes: &'a [u8],
    offset: usize,
    tokens: usize,
    depth: usize,
    vars: Variables,
}

fn evaluate_expression(input: &str, vars: Variables) -> Result<f64, String> {
    if input.is_empty() || input.len() > MAX_EXPR_BYTES || !input.is_ascii() {
        return Err("expression is empty, too large, or not ASCII".into());
    }
    let mut parser = Expression {
        bytes: input.as_bytes(),
        offset: 0,
        tokens: 0,
        depth: 0,
        vars,
    };
    let value = parser.expression()?;
    parser.whitespace();
    if parser.offset != parser.bytes.len() {
        return Err(format!("unexpected token at byte {}", parser.offset));
    }
    if !value.is_finite() {
        return Err("expression result is not finite".into());
    }
    Ok(value)
}

impl Expression<'_> {
    fn token(&mut self) -> Result<(), String> {
        self.tokens += 1;
        if self.tokens > MAX_EXPR_TOKENS {
            Err("expression contains too many operations".into())
        } else {
            Ok(())
        }
    }

    fn whitespace(&mut self) {
        while self
            .bytes
            .get(self.offset)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.offset += 1;
        }
    }

    fn expression(&mut self) -> Result<f64, String> {
        let mut value = self.term()?;
        loop {
            self.whitespace();
            match self.bytes.get(self.offset) {
                Some(b'+') => {
                    self.token()?;
                    self.offset += 1;
                    value += self.term()?;
                }
                Some(b'-') => {
                    self.token()?;
                    self.offset += 1;
                    value -= self.term()?;
                }
                _ => return Ok(value),
            }
            if !value.is_finite() {
                return Err("expression result is not finite".into());
            }
        }
    }

    fn term(&mut self) -> Result<f64, String> {
        let mut value = self.unary()?;
        loop {
            self.whitespace();
            match self.bytes.get(self.offset) {
                Some(b'*') => {
                    self.token()?;
                    self.offset += 1;
                    value *= self.unary()?;
                }
                Some(b'/') => {
                    self.token()?;
                    self.offset += 1;
                    let divisor = self.unary()?;
                    if divisor == 0.0 {
                        return Err("division by zero".into());
                    }
                    value /= divisor;
                }
                _ => return Ok(value),
            }
            if !value.is_finite() {
                return Err("expression result is not finite".into());
            }
        }
    }

    fn unary(&mut self) -> Result<f64, String> {
        self.whitespace();
        match self.bytes.get(self.offset) {
            Some(b'+') => {
                self.token()?;
                self.enter()?;
                self.offset += 1;
                let value = self.unary();
                self.leave();
                value
            }
            Some(b'-') => {
                self.token()?;
                self.enter()?;
                self.offset += 1;
                let value = self.unary();
                self.leave();
                Ok(-value?)
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Result<f64, String> {
        self.whitespace();
        match self.bytes.get(self.offset).copied() {
            Some(b'(') => {
                self.token()?;
                self.enter()?;
                self.offset += 1;
                let value = self.expression()?;
                self.whitespace();
                if self.bytes.get(self.offset) != Some(&b')') {
                    return Err("unclosed parenthesis".into());
                }
                self.offset += 1;
                self.leave();
                Ok(value)
            }
            Some(b'$') => self.variable(),
            Some(byte) if byte.is_ascii_digit() || byte == b'.' => self.number(),
            Some(byte) if byte.is_ascii_alphabetic() || byte == b'_' => self.function(),
            _ => Err(format!(
                "expected a number, variable, or '(' at byte {}",
                self.offset
            )),
        }
    }

    fn variable(&mut self) -> Result<f64, String> {
        self.token()?;
        if self.bytes.get(self.offset..self.offset + 2) != Some(b"${") {
            return Err("variables must use ${name} syntax".into());
        }
        self.offset += 2;
        let start = self.offset;
        while self
            .bytes
            .get(self.offset)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            self.offset += 1;
        }
        if self.bytes.get(self.offset) != Some(&b'}') {
            return Err("unclosed variable reference".into());
        }
        let name = std::str::from_utf8(&self.bytes[start..self.offset])
            .map_err(|_| "invalid variable name")?;
        self.offset += 1;
        self.vars
            .get(name)
            .ok_or_else(|| format!("unsupported variable ${{{name}}}"))
    }

    fn function(&mut self) -> Result<f64, String> {
        self.token()?;
        let start = self.offset;
        while self
            .bytes
            .get(self.offset)
            .is_some_and(u8::is_ascii_alphabetic)
        {
            self.offset += 1;
        }
        let name = std::str::from_utf8(&self.bytes[start..self.offset])
            .map_err(|_| "invalid function name")?;
        if name != "px" {
            return Err(format!("unsupported function '{name}'"));
        }
        self.whitespace();
        if self.bytes.get(self.offset) != Some(&b'(') {
            return Err("px requires parentheses".into());
        }
        self.enter()?;
        self.offset += 1;
        let value = self.expression()?;
        self.whitespace();
        if self.bytes.get(self.offset) != Some(&b')') {
            return Err("unclosed px() call".into());
        }
        self.offset += 1;
        self.leave();
        Ok(value)
    }

    fn number(&mut self) -> Result<f64, String> {
        self.token()?;
        let start = self.offset;
        while self
            .bytes
            .get(self.offset)
            .is_some_and(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
        {
            if matches!(self.bytes[self.offset], b'+' | b'-')
                && self.offset > start
                && !matches!(self.bytes[self.offset - 1], b'e' | b'E')
            {
                break;
            }
            self.offset += 1;
        }
        let number = std::str::from_utf8(&self.bytes[start..self.offset])
            .map_err(|_| "invalid numeric literal")?
            .parse::<f64>()
            .map_err(|_| format!("invalid number at byte {start}"))?;
        if number.is_finite() {
            Ok(number)
        } else {
            Err("numeric literal is not finite".into())
        }
    }

    fn enter(&mut self) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_EXPR_DEPTH {
            self.depth -= 1;
            Err("expression nesting is too deep".into())
        } else {
            Ok(())
        }
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }
}

#[derive(Deserialize)]
struct SourceLayout {
    #[serde(rename = "mControlDataList")]
    controls: Vec<serde_json::Value>,
    #[serde(rename = "mDrawerDataList")]
    drawers: Vec<serde_json::Value>,
    #[serde(rename = "mJoystickDataList")]
    joysticks: Vec<serde_json::Value>,
    #[serde(rename = "mControlInfoDataList")]
    info: serde_json::Value,
    #[serde(rename = "scaledAt")]
    scaled_at: f32,
    #[serde(flatten)]
    extra: std::collections::BTreeMap<String, serde_json::Value>,
}

pub fn looks_like_zalith(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(bytes)
        .ok()
        .is_some_and(|v| v.get("mControlDataList").is_some())
}

pub fn convert_v8(
    bytes: &[u8],
    fallback_name: &str,
) -> Result<(Settings, ZalithImportReport), String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err("Zalith layout exceeds the 2 MiB import limit".into());
    }
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|e| format!("Invalid Zalith JSON: {e}"))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or("Zalith layout has no valid version; only Version 8 is supported")?;
    if version != 8 {
        return Err(format!(
            "Unsupported Zalith layout version {version}; only Version 8 is supported"
        ));
    }
    let source: SourceLayout = serde_json::from_value(value)
        .map_err(|e| format!("Invalid Zalith Version 8 layout: {e}"))?;
    if source.controls.len() > MAX_BUTTONS || source.drawers.len() > MAX_BUTTONS {
        return Err("Zalith layout contains too many controls".into());
    }
    if !source.scaled_at.is_finite() || !(1.0..=1000.0).contains(&source.scaled_at) {
        return Err("Zalith scaledAt must be finite and between 1 and 1000".into());
    }
    if !source.info.is_object() {
        return Err("Zalith mControlInfoDataList must be an object".into());
    }
    if let Some(key) = source.extra.keys().find(|key| key.as_str() != "version") {
        return Err(format!(
            "Unsupported top-level Zalith Version 8 property '{key}'; import was not saved"
        ));
    }

    let mut report = ZalithImportReport {
        version: 8,
        name: source_name(&source.info, fallback_name),
        ordinary_buttons: source.controls.len(),
        drawers: source.drawers.len(),
        ..ZalithImportReport::default()
    };
    if !source.joysticks.is_empty() {
        report.warnings.push(format!(
            "{} joystick element(s) are outside this importer’s scope and were not imported",
            source.joysticks.len()
        ));
    }
    if source
        .controls
        .iter()
        .chain(source.drawers.iter())
        .any(|control| {
            let visit = |button: &serde_json::Value| {
                ["dynamicX", "dynamicY"].iter().any(|key| {
                    button
                        .get(key)
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|expr| expr.contains("${margin}"))
                })
            };
            visit(control)
                || control
                    .get("buttonProperties")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|buttons| buttons.iter().any(visit))
        })
    {
        report
            .warnings
            .push("The source does not define a margin value; ${margin} was evaluated as 0".into());
    }
    let mut settings = Settings::default_goycontrol();
    settings.custom_buttons.clear();
    settings.control_style = ControlStyle::GoyControl;
    if let Some(info) = source.info.as_object() {
        for key in info
            .keys()
            .filter(|key| !matches!(key.as_str(), "author" | "desc" | "name" | "version"))
        {
            report.warnings.push(format!(
                "Layout metadata property '{key}' was not interpreted"
            ));
        }
    }
    let total_drawer_buttons: usize = source
        .drawers
        .iter()
        .map(|drawer| {
            drawer
                .get("buttonProperties")
                .and_then(serde_json::Value::as_array)
                .map_or(0, Vec::len)
        })
        .sum();
    if source.controls.len() + source.drawers.len() + total_drawer_buttons > MAX_BUTTONS {
        return Err(format!(
            "Zalith layout exceeds the {}-control Horizon limit",
            MAX_BUTTONS
        ));
    }

    for (index, value) in source.controls.iter().enumerate() {
        let button = convert_button(value, source.scaled_at, index, None, false, &mut report)?;
        settings.custom_buttons.push(button);
    }
    for (group, drawer) in source.drawers.iter().enumerate() {
        let orientation = drawer
            .get("orientation")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| format!("Drawer {group} has no string orientation"))?;
        if orientation != "FREE" {
            return Err(format!(
                "Drawer {group} uses unsupported orientation '{orientation}'"
            ));
        }
        let parent = drawer
            .get("properties")
            .ok_or_else(|| format!("Drawer {group} is missing properties"))?;
        let mut trigger = convert_button(
            parent,
            source.scaled_at,
            settings.custom_buttons.len(),
            Some(group as u16),
            true,
            &mut report,
        )?;
        if let Some(drawer_object) = drawer.as_object() {
            for (key, value) in drawer_object {
                if !matches!(
                    key.as_str(),
                    "orientation" | "properties" | "buttonProperties"
                ) {
                    report.warnings.push(format!(
                        "Drawer {group} has unsupported property '{key}'; raw value retained"
                    ));
                    trigger
                        .source_extra_properties
                        .insert(format!("drawer:{key}"), value.clone());
                }
            }
        }
        settings.custom_buttons.push(trigger);
        let children = drawer
            .get("buttonProperties")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("Drawer {group} buttonProperties must be an array"))?;
        if children.len() > MAX_BUTTONS {
            return Err(format!("Drawer {group} contains too many buttons"));
        }
        for child in children {
            let button = convert_button(
                child,
                source.scaled_at,
                settings.custom_buttons.len(),
                Some(group as u16),
                false,
                &mut report,
            )?;
            settings.custom_buttons.push(button);
            report.drawer_buttons += 1;
        }
    }
    if !report.unmapped_keycodes.is_empty() {
        report.warnings.push(format!(
            "Unmapped Zalith keycodes {:?} are preserved raw and emit no Horizon input",
            report.unmapped_keycodes
        ));
    }
    report.imported_buttons = settings.custom_buttons.len();
    settings.preset_name = report.name.clone();
    settings.preset_description = format!("Imported Zalith Version 8 layout");
    settings.sanitize();
    Ok((settings, report))
}

pub fn import_v8(
    game_home: &std::path::Path,
    bytes: &[u8],
    file_name: &str,
) -> Result<ZalithImportReport, String> {
    let (mut imported, mut report) = convert_v8(bytes, file_name)?;
    let previous = Settings::load_from(&game_home.join("horizon-touch.json"));
    let raw_id = Settings::sanitize_profile_name(&report.name);
    let dir = Settings::system_dir(game_home, ControlStyle::GoyControl);
    Settings::ensure_system_storage(game_home, ControlStyle::GoyControl);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create preset directory: {e}"))?;
    let mut id = raw_id.clone();
    let mut suffix = 2u32;
    while dir.join(format!("{id}.json")).exists() {
        id = format!("{raw_id}-{suffix}");
        suffix += 1;
    }
    imported.preset_id = id.clone();
    imported.active_profile = id.clone();
    imported.active_goy_preset = id.clone();
    imported.active_mcpe_preset = previous.active_mcpe_preset;
    imported.sanitize();
    imported
        .save_to(&dir.join(format!("{id}.json")))
        .map_err(|e| format!("Could not save imported preset: {e}"))?;
    imported
        .save_to(&game_home.join("horizon-touch.json"))
        .map_err(|e| format!("Could not activate imported preset: {e}"))?;
    report.name = imported.preset_name;
    Ok(report)
}

fn source_name(info: &serde_json::Value, fallback: &str) -> String {
    let name = info
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let name = name.trim();
    let candidate = if name.is_empty() || name.eq_ignore_ascii_case("null") {
        std::path::Path::new(fallback)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported Zalith")
    } else {
        name
    };
    candidate.chars().take(48).collect()
}

fn convert_button(
    value: &serde_json::Value,
    scaled_at: f32,
    index: usize,
    drawer_group: Option<u16>,
    drawer_trigger: bool,
    report: &mut ZalithImportReport,
) -> Result<CustomButton, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("Control {index} must be an object"))?;
    let name = string(object, "name", index)?;
    let width = finite_number(object, "width", index)?;
    let height = finite_number(object, "height", index)?;
    if !(1.0..=4096.0).contains(&width) || !(1.0..=4096.0).contains(&height) {
        return Err(format!("Control {index} has out-of-range dimensions"));
    }
    let x = string(object, "dynamicX", index)?.to_owned();
    let y = string(object, "dynamicY", index)?.to_owned();
    let dynamic = DynamicPosition {
        x,
        y,
        width,
        height,
        scaled_at,
    };
    dynamic
        .evaluate(1920.0, 1080.0, 1.0)
        .map_err(|e| format!("Control {index} ({name}) has invalid position: {e}"))?;

    let keycodes = object
        .get("keycodes")
        .and_then(serde_json::Value::as_array)
        .filter(|codes| codes.len() == 4)
        .ok_or_else(|| format!("Control {index} keycodes must contain four integers"))?;
    let mut raw = [0i32; 4];
    let mut converted = Vec::new();
    let mut has_unmapped_key = false;
    for (slot, value) in keycodes.iter().enumerate() {
        let code = value
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(|| format!("Control {index} keycodes[{slot}] is not an i32"))?;
        raw[slot] = code;
        if code == 0 {
            continue;
        }
        if let Some(token) = glfw_token(code) {
            report.mapped_keycodes += 1;
            if !converted.contains(&token) {
                converted.push(token);
            }
        } else {
            has_unmapped_key = true;
            if !report.unmapped_keycodes.contains(&code) {
                report.unmapped_keycodes.push(code);
            }
        }
    }
    if has_unmapped_key {
        report.buttons_with_unmapped_keys += 1;
    }
    let mut button = CustomButton::new(
        converted
            .first()
            .cloned()
            .unwrap_or_else(|| "key.keyboard.unknown".into()),
        index,
    );
    button.set_event_slot(1, converted.get(1).cloned().unwrap_or_default());
    button.set_event_slot(2, converted.get(2).cloned().unwrap_or_default());
    button.set_event_slot(3, converted.get(3).cloned().unwrap_or_default());
    button.raw_keycodes = Some(raw);
    button.custom_label = name.to_owned();
    button.zalith_position = Some(dynamic);
    button.drawer_group = drawer_group;
    button.drawer_trigger = drawer_trigger;
    let known = [
        "bgColor",
        "cornerRadius",
        "displayInGame",
        "displayInMenu",
        "dynamicX",
        "dynamicY",
        "height",
        "isSwipeable",
        "isToggle",
        "keycodes",
        "name",
        "opacity",
        "passThruEnabled",
        "strokeColor",
        "strokeWidth",
        "width",
    ];
    for (key, value) in object {
        if !known.contains(&key.as_str()) {
            report.warnings.push(format!(
                "Control {index} ({name}) has unsupported property '{key}'; raw value retained"
            ));
            button
                .source_extra_properties
                .insert(key.clone(), value.clone());
        }
    }
    if drawer_trigger {
        button.drawer_orientation = Some("FREE".into());
    }

    let bg = integer(object, "bgColor", index)? as u32;
    let stroke = integer(object, "strokeColor", index)? as u32;
    let mut placement = Placement::new(0.5, 0.5, height / 1080.0);
    placement.use_goy_style = true;
    placement.opacity = bounded_number(object, "opacity", 0.0, 1.0, index)?;
    placement.button_color = bg;
    placement.stroke_color = stroke;
    placement.stroke_size = bounded_number(object, "strokeWidth", 0.0, 32.0, index)?;
    let radius = bounded_number(object, "cornerRadius", 0.0, 2048.0, index)?;
    placement.roundness = (radius / width.min(height) * 100.0).clamp(0.0, 50.0);
    placement.stroke_roundness = placement.roundness;
    placement.toggleable = boolean(object, "isToggle", index)?;
    placement.swipeable = boolean(object, "isSwipeable", index)?;
    placement.passthrough = boolean(object, "passThruEnabled", index)?;
    placement.visible_in_game = boolean(object, "displayInGame", index)?;
    placement.visible_in_menu = boolean(object, "displayInMenu", index)?;
    button.layouts = [placement; 3];
    Ok(button)
}

fn string<'a>(
    object: &'a serde_json::Map<String, serde_json::Value>,
    key: &str,
    index: usize,
) -> Result<&'a str, String> {
    object
        .get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("Control {index} is missing string '{key}'"))
}

fn finite_number(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    index: usize,
) -> Result<f32, String> {
    let value = object
        .get(key)
        .and_then(serde_json::Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("Control {index} is missing finite number '{key}'"))?;
    Ok(value as f32)
}

fn bounded_number(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    min: f32,
    max: f32,
    index: usize,
) -> Result<f32, String> {
    let value = finite_number(object, key, index)?;
    if !(min..=max).contains(&value) {
        return Err(format!("Control {index} has out-of-range '{key}'"));
    }
    Ok(value)
}

fn integer(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    index: usize,
) -> Result<i32, String> {
    object
        .get(key)
        .and_then(serde_json::Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| format!("Control {index} is missing i32 '{key}'"))
}

fn boolean(
    object: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    index: usize,
) -> Result<bool, String> {
    object
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .ok_or_else(|| format!("Control {index} is missing boolean '{key}'"))
}

/// GLFW key values use GLFW's published key table; unsupported negative values are retained raw.
pub fn glfw_token(code: i32) -> Option<String> {
    let token = match code {
        32 => "space",
        39 => "apostrophe",
        44 => "comma",
        45 => "minus",
        46 => "period",
        47 => "slash",
        48..=57 => {
            return Some(format!(
                "key.keyboard.{}",
                char::from(b'0' + (code - 48) as u8)
            ));
        }
        59 => "semicolon",
        61 => "equal",
        65..=90 => {
            return Some(format!(
                "key.keyboard.{}",
                char::from(b'a' + (code - 65) as u8)
            ));
        }
        91 => "left.bracket",
        92 => "backslash",
        93 => "right.bracket",
        96 => "grave.accent",
        256 => "escape",
        257 => "enter",
        258 => "tab",
        259 => "backspace",
        260 => "insert",
        261 => "delete",
        262 => "right",
        263 => "left",
        264 => "down",
        265 => "up",
        266 => "page.up",
        267 => "page.down",
        268 => "home",
        269 => "end",
        280 => "caps.lock",
        281 => "scroll.lock",
        282 => "num.lock",
        283 => "print.screen",
        284 => "pause",
        290..=314 => {
            return Some(format!("key.keyboard.f{}", code - 290 + 1));
        }
        320..=329 => {
            return Some(format!("key.keyboard.keypad.{}", code - 320));
        }
        330 => "keypad.period",
        331 => "keypad.divide",
        332 => "keypad.multiply",
        333 => "keypad.subtract",
        334 => "keypad.add",
        335 => "keypad.enter",
        336 => "keypad.equal",
        340 => "left.shift",
        341 => "left.control",
        342 => "left.alt",
        343 => "left.super",
        344 => "right.shift",
        345 => "right.control",
        346 => "right.alt",
        347 => "right.super",
        348 => "menu",
        _ => return None,
    };
    Some(format!("key.keyboard.{token}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        include_bytes!("../../../../tests/fixtures/zalith_v8_mods.json").to_vec()
    }

    #[test]
    fn imports_v8_buttons_properties_keys_and_both_drawers_without_loss() {
        let bytes = fixture();
        let (settings, report) = convert_v8(&bytes, "Mods.json").unwrap();
        assert_eq!(report.version, 8);
        assert_eq!(report.ordinary_buttons, 67);
        assert_eq!(report.drawers, 2);
        assert_eq!(report.drawer_buttons, 24);
        assert_eq!(report.imported_buttons, 93);
        assert_eq!(settings.custom_buttons.len(), 93);

        let source: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let mut source_buttons: Vec<&serde_json::Value> = source["mControlDataList"]
            .as_array()
            .unwrap()
            .iter()
            .collect();
        for drawer in source["mDrawerDataList"].as_array().unwrap() {
            source_buttons.push(&drawer["properties"]);
            source_buttons.extend(drawer["buttonProperties"].as_array().unwrap().iter());
        }
        assert_eq!(source_buttons.len(), settings.custom_buttons.len());
        for (index, source_button) in source_buttons.into_iter().enumerate() {
            let button = &settings.custom_buttons[index];
            assert_eq!(button.custom_label, source_button["name"].as_str().unwrap());
            assert_eq!(
                button.raw_keycodes,
                Some(
                    source_button["keycodes"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|value| value.as_i64().unwrap() as i32)
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap()
                )
            );
            for code in source_button["keycodes"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(serde_json::Value::as_i64)
                .map(|code| code as i32)
                .filter_map(glfw_token)
            {
                assert!(
                    button
                        .active_token_slices()
                        .any(|token| token == code.as_str()),
                    "mapped key missing for button {}: {code}",
                    source_button["name"]
                );
            }
            let placement = button.layouts[0];
            assert_eq!(
                placement.toggleable,
                source_button["isToggle"].as_bool().unwrap()
            );
            assert_eq!(
                placement.swipeable,
                source_button["isSwipeable"].as_bool().unwrap()
            );
            assert_eq!(
                placement.passthrough,
                source_button["passThruEnabled"].as_bool().unwrap()
            );
            assert_eq!(
                placement.button_color,
                source_button["bgColor"].as_i64().unwrap() as u32
            );
            assert_eq!(
                placement.stroke_color,
                source_button["strokeColor"].as_i64().unwrap() as u32
            );
            assert_eq!(
                placement.opacity,
                source_button["opacity"].as_f64().unwrap() as f32
            );
            assert_eq!(
                placement.stroke_size,
                source_button["strokeWidth"].as_f64().unwrap() as f32
            );
            assert_eq!(
                placement.visible_in_game,
                source_button["displayInGame"].as_bool().unwrap()
            );
            assert_eq!(
                placement.visible_in_menu,
                source_button["displayInMenu"].as_bool().unwrap()
            );
            let dynamic = button.zalith_position.as_ref().unwrap();
            assert_eq!(dynamic.x, source_button["dynamicX"].as_str().unwrap());
            assert_eq!(dynamic.y, source_button["dynamicY"].as_str().unwrap());
            assert_eq!(
                dynamic.width,
                source_button["width"].as_f64().unwrap() as f32
            );
            assert_eq!(
                dynamic.height,
                source_button["height"].as_f64().unwrap() as f32
            );
            assert!((button.layouts[0].size - dynamic.height / 1080.0).abs() < 0.000001);
            assert!(button.zalith_position.is_some());
        }
        assert!(settings.custom_buttons[9].layouts[0].toggleable);
        assert!(settings.custom_buttons[50].layouts[0].swipeable);
        assert!(settings.custom_buttons[21].layouts[0].passthrough);
        assert_eq!(settings.custom_buttons[67].drawer_group, Some(0));
        assert!(settings.custom_buttons[67].drawer_trigger);
        assert_eq!(settings.custom_buttons[68].drawer_group, Some(0));
        assert!(!report.unmapped_keycodes.is_empty());
        assert!(report.unmapped_keycodes.iter().all(|code| *code < 0));
        assert_eq!(
            report
                .unmapped_keycodes
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>(),
            (-8..=-1).collect()
        );
        assert_eq!(report.buttons_with_unmapped_keys, 11);
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.contains("preserved raw and emit no Horizon input"))
        );
        for keycode in -8..=-1 {
            assert_eq!(glfw_token(keycode), None);
        }
    }

    #[test]
    fn evaluates_sample_expressions_across_screen_shapes() {
        let (settings, _) = convert_v8(&fixture(), "Mods.json").unwrap();
        for (width, height) in [(1920.0, 1080.0), (1080.0, 1920.0), (2560.0, 1080.0)] {
            for button in &settings.custom_buttons {
                let rect = button
                    .zalith_position
                    .as_ref()
                    .unwrap()
                    .evaluate(width, height, 1.0)
                    .unwrap();
                assert!(rect.iter().all(|v| v.is_finite()));
                assert!(rect[2] > 0.0 && rect[3] > 0.0);
            }
        }
        let first = settings.custom_buttons[1].zalith_position.as_ref().unwrap();
        let expected_height = first.height;
        let expected_width_ratio = first.width / first.height;
        let rect = first.evaluate(1920.0, 1080.0, 1.0).unwrap();
        assert!((rect[0] - (0.84375 * 1920.0 - 58.0)).abs() < 0.01);
        assert!((rect[1] - (0.01724718 * 1080.0)).abs() < 0.01);
        assert_eq!(rect[2], 58.0);
        assert!((rect[3] - 32.333332).abs() < 0.001);
        let portrait = first.evaluate(1080.0, 1920.0, 1.0).unwrap();
        assert!((portrait[0] - (0.84375 * 1080.0 - 58.0)).abs() < 0.01);

        let mut touch = super::super::TouchControls::default();
        touch.settings = settings;
        touch.viewport(1920, 1080);
        let normal_center = touch.custom_placement(1).center;
        assert!((normal_center[0] - (rect[0] + rect[2] * 0.5) / 1920.0).abs() < 0.0001);
        touch.settings.left_handed = true;
        assert!((touch.custom_placement(1).center[0] - (1.0 - normal_center[0])).abs() < 0.0001);
        touch.open_editor();
        assert!(touch.settings.custom_buttons[1].zalith_position.is_none());
        assert!((touch.custom_placement(1).center[0] - (1.0 - normal_center[0])).abs() < 0.0001);
        assert!(
            (touch.settings.custom_buttons[1].layouts[0].size - expected_height / 1080.0).abs()
                < 0.000001
        );
        assert!(
            (touch.settings.custom_buttons[1].layouts[0].width_ratio - expected_width_ratio).abs()
                < 0.000001
        );
        touch.settings.sanitize();
        assert!(
            (touch.settings.custom_buttons[1].layouts[0].size - expected_height / 1080.0).abs()
                < 0.000001
        );
    }

    #[test]
    fn drawer_trigger_opens_and_closes_all_children_and_buttons_emit_mapped_keys() {
        let (settings, _) = convert_v8(&fixture(), "Mods.json").unwrap();
        let mut touch = super::super::TouchControls::default();
        touch.settings = settings;
        touch.viewport(1920, 1080);

        assert!(!touch.custom_visible_for_state(68, false));
        let trigger = touch.custom_placement(67).center;
        assert!(touch.custom_update(1, trigger, true, false));
        assert!(touch.custom_visible_for_state(68, false));
        assert!(touch.custom_button_toggled(67));
        assert!(touch.custom_update(1, trigger, false, true));

        let child = touch.custom_placement(68).center;
        assert!(touch.custom_update(2, child, true, false));
        assert_eq!(
            touch.key_events(),
            [
                ("key.keyboard.m".into(), true),
                ("key.keyboard.r".into(), true)
            ]
        );
        assert!(touch.custom_update(2, child, false, true));
        assert_eq!(
            touch.key_events(),
            [
                ("key.keyboard.r".into(), false),
                ("key.keyboard.m".into(), false)
            ]
        );
        assert!(touch.custom_update(1, trigger, true, false));
        assert!(!touch.custom_visible_for_state(68, false));

        assert!(!touch.custom_visible_for_state(83, false));
        let second_trigger = touch.custom_placement(82).center;
        assert!(touch.custom_update(3, second_trigger, true, false));
        assert!(touch.custom_visible_for_state(83, false));
        assert!(touch.custom_update(3, second_trigger, false, true));
        assert!(touch.custom_update(3, second_trigger, true, false));
        assert!(!touch.custom_visible_for_state(83, false));
    }

    #[test]
    fn imported_toggle_swipe_and_passthrough_drive_real_touch_behavior() {
        let (settings, _) = convert_v8(&fixture(), "Mods.json").unwrap();
        let mut touch = super::super::TouchControls::default();
        touch.settings = settings;
        touch.viewport(1920, 1080);

        let unknown = touch
            .settings
            .custom_buttons
            .iter()
            .position(|button| {
                button.raw_keycodes.is_some_and(|codes| {
                    codes.iter().any(|code| *code < 0) && codes.iter().all(|code| *code <= 0)
                })
            })
            .unwrap();
        assert!(
            touch.settings.custom_buttons[unknown]
                .active_tokens()
                .is_empty()
        );
        let unknown_center = touch.custom_placement(unknown).center;
        assert!(touch.custom_update(40, unknown_center, true, false));
        assert!(touch.custom_update(40, unknown_center, false, true));
        assert!(touch.key_events().is_empty());

        let toggle = touch.custom_placement(9).center;
        assert!(touch.custom_update(10, toggle, true, false));
        assert_eq!(
            touch.key_events(),
            [("key.keyboard.left.shift".into(), true)]
        );
        assert!(touch.custom_button_toggled(9));
        assert!(touch.custom_update(10, toggle, false, true));
        assert!(touch.custom_button_toggled(9));
        assert!(touch.custom_update(11, toggle, true, false));
        assert_eq!(
            touch.key_events(),
            [("key.keyboard.left.shift".into(), false)]
        );
        assert!(!touch.custom_button_toggled(9));
        assert!(touch.custom_update(11, toggle, false, true));

        let passthrough = touch.custom_placement(21).center;
        assert!(touch.custom_update(20, passthrough, true, false));
        assert!(touch.passthrough_fingers.contains(&20));
        assert_eq!(touch.key_events(), [("key.keyboard.escape".into(), true)]);
        assert!(touch.custom_update(20, passthrough, false, true));
        assert!(!touch.passthrough_fingers.contains(&20));
        assert_eq!(touch.key_events(), [("key.keyboard.escape".into(), false)]);

        let swipe = touch.custom_placement(50).center;
        let swipe_rect = touch.custom_placement(50).rect(touch.aspect());
        let outside = [swipe_rect[0] - 0.02, swipe[1]];
        assert!(!touch.custom_update(30, outside, true, false));
        let _ = touch.custom_update(30, swipe, false, false);
        assert!(touch.custom_button_held(50));
        assert!(touch.passthrough_fingers.contains(&30));
        let mut pressed = touch.key_events();
        pressed.sort();
        assert_eq!(
            pressed,
            [
                ("key.keyboard.1".into(), true),
                ("key.keyboard.f3".into(), true)
            ]
        );
        assert!(touch.custom_update(30, swipe, false, true));
        assert!(!touch.passthrough_fingers.contains(&30));
    }

    #[test]
    fn expression_parser_rejects_code_and_bad_math() {
        let vars = Variables {
            screen_width: 1920.0,
            screen_height: 1080.0,
            preferred_scale: 100.0,
            margin: 0.0,
            width: 50.0,
            height: 30.0,
        };
        assert_eq!(
            evaluate_expression(
                "0.5 * ${screen_width} - px(20) / 100 * ${preferred_scale}",
                vars
            )
            .unwrap(),
            940.0
        );
        for invalid in ["1 / 0", "${unknown}", "system(1)", "1; 2", "1e999"] {
            assert!(evaluate_expression(invalid, vars).is_err(), "{invalid}");
        }
    }

    #[test]
    fn only_v8_is_supported_and_glfw_codes_are_not_guessed() {
        let mut value: serde_json::Value = serde_json::from_slice(&fixture()).unwrap();
        value["version"] = serde_json::json!(7);
        assert!(
            convert_v8(&serde_json::to_vec(&value).unwrap(), "Mods.json")
                .unwrap_err()
                .contains("only Version 8")
        );
        assert_eq!(glfw_token(292).as_deref(), Some("key.keyboard.f3"));
        assert_eq!(
            glfw_token(341).as_deref(),
            Some("key.keyboard.left.control")
        );
        assert_eq!(glfw_token(-5), None);
        assert_eq!(glfw_token(400), None);
    }

    #[test]
    fn rejects_corrupt_oversized_and_invalid_layout_data() {
        assert!(convert_v8(b"{not json}", "bad.json").is_err());
        assert!(
            convert_v8(&vec![b' '; MAX_FILE_BYTES + 1], "large.json")
                .unwrap_err()
                .contains("2 MiB")
        );
        let mut value: serde_json::Value = serde_json::from_slice(&fixture()).unwrap();
        value["mControlDataList"][0]["dynamicX"] = serde_json::json!("${unknown}");
        assert!(
            convert_v8(&serde_json::to_vec(&value).unwrap(), "Mods.json")
                .unwrap_err()
                .contains("unsupported variable")
        );
        let mut value: serde_json::Value = serde_json::from_slice(&fixture()).unwrap();
        value["mControlDataList"][0]["width"] = serde_json::json!(0.0);
        assert!(
            convert_v8(&serde_json::to_vec(&value).unwrap(), "Mods.json")
                .unwrap_err()
                .contains("out-of-range dimensions")
        );
    }

    #[test]
    fn saves_import_as_independent_profile_and_round_trips() {
        let dir =
            std::env::temp_dir().join(format!("horizon-zalith-v8-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let bytes = fixture();
        let (expected, _) = convert_v8(&bytes, "Mods.json").unwrap();
        let report = import_v8(&dir, &bytes, "Mods.json").unwrap();
        assert_eq!(report.imported_buttons, 93);
        let first = Settings::load_from(&dir.join("horizon-touch.json"));
        assert_eq!(first.custom_buttons, expected.custom_buttons);
        let first_path = Settings::system_dir(&dir, ControlStyle::GoyControl)
            .join(format!("{}.json", first.preset_id));
        let first_bytes = std::fs::read(&first_path).unwrap();
        let second_report = import_v8(&dir, &bytes, "Mods.json").unwrap();
        assert_eq!(second_report.imported_buttons, 93);
        assert!(first_path.is_file());
        assert_eq!(std::fs::read(&first_path).unwrap(), first_bytes);
        let active = Settings::load_from(&dir.join("horizon-touch.json"));
        assert_ne!(active.preset_id, first.preset_id);
        assert_ne!(active.active_goy_preset, first.active_goy_preset);
        assert!(
            Settings::system_dir(&dir, ControlStyle::GoyControl)
                .join(format!("{}.json", active.preset_id))
                .is_file()
        );
        assert_eq!(active.custom_buttons.len(), 93);
        assert_eq!(active.control_style, ControlStyle::GoyControl);
        assert!(
            active
                .custom_buttons
                .iter()
                .all(|button| button.zalith_position.is_some())
        );
        assert_eq!(
            active.custom_buttons[67].drawer_orientation.as_deref(),
            Some("FREE")
        );
        assert!(
            Settings::system_dir(&dir, ControlStyle::GoyControl)
                .join(format!(
                    "{}.json",
                    Settings::sanitize_profile_name(&report.name)
                ))
                .is_file()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
