//! Toolkit-free motion, state and timing rules for `SendPillMotion.qml`.
//!
//! The module owns the pill step state machine (`current`), the post-sentence hold (`held`), the
//! shell/fade swap decisions, entrance/exit/seal/check timings, geometry windows and ordered QML
//! effect ops. QML keeps the item tree, item geometry reads, animations and their targets, timers,
//! QML object identity, localized text and imperative flow/toast calls.

use std::collections::HashSet;
use std::f64::consts::PI;

use serde_json::{Value, json};

/// The pill's life after "Sent": main window and compose window.
pub const SENT_LIFE_MAIN_MS: f64 = 2400.0;
pub const SENT_LIFE_WINDOW_MS: f64 = 1200.0;
/// The pill's life after "Queued".
pub const QUEUED_LIFE_MS: f64 = 4000.0;
/// Reduced motion cross-fade and the `removed` leave.
pub const CROSSFADE_MS: f64 = 200.0;
/// Departure fade and drop at full motion.
pub const DEPARTURE_MS: f64 = 160.0;
/// Departure fade for a send taken back.
pub const REMOVED_DEPARTURE_MS: f64 = 200.0;
/// Arrival at reduced motion.
pub const ARRIVAL_FALLBACK_MS: f64 = 200.0;
/// The seal's rim light: 96 ms on, then 224 ms off.
pub const SEAL_IN_MS: f64 = 96.0;
pub const SEAL_OUT_MS: f64 = 224.0;
/// The seal's release curve and the departure fade curve.
pub const SEAL_CURVE: [f64; 6] = [0.2, 0.0, 0.0, 1.0, 1.0, 1.0];
pub const DEPARTURE_CURVE: [f64; 6] = [0.3, 0.0, 1.0, 1.0, 1.0, 1.0];

pub fn sent_life(window_mode: bool) -> f64 {
    if window_mode {
        SENT_LIFE_WINDOW_MS
    } else {
        SENT_LIFE_MAIN_MS
    }
}

pub fn queued_life() -> f64 {
    QUEUED_LIFE_MS
}

/// Which jump step a target takes: the countdown pill shows at once, a pill sentence is settled
/// in place, or anything else closes the pill where it is.
pub fn jump_kind(target: &str) -> &'static str {
    match target {
        "pending" => "pending",
        "sending" | "queued" | "failed" | "delivered" => "content",
        _ => "other",
    }
}

/// `Motion.springAt` from `Motion.qml`: the ms at which a spring reaches `share` of its way.
pub fn spring_at(response: f64, damping: f64, duration: f64, share: f64) -> f64 {
    if response <= 0.0 {
        return duration;
    }
    let w = 2.0 * PI / response;
    let z = damping;
    let wd = w * (1.0 - z * z).sqrt();
    let at = |t: f64| -> f64 {
        if z < 1.0 {
            1.0 - (-z * w * t).exp() * ((wd * t).cos() + z * w / wd * (wd * t).sin())
        } else {
            1.0 - (-w * t).exp() * (1.0 + w * t)
        }
    };
    let end = duration / 1000.0;
    let hi_end = if z < 1.0 { (PI / wd).min(end) } else { end };
    if at(hi_end) < share {
        return duration;
    }
    let mut lo = 0.0;
    let mut hi = hi_end;
    for _ in 0..48 {
        let t = (lo + hi) / 2.0;
        if at(t) < share {
            lo = t;
        } else {
            hi = t;
        }
    }
    hi * 1000.0
}

fn parse_value(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_object().and_then(|object| object.get(key))
}

fn field_bool(value: &Value, key: &str, default: bool) -> bool {
    field(value, key)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn field_f64(value: &Value, key: &str, default: f64) -> f64 {
    field(value, key)
        .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|n| n as f64)))
        .unwrap_or(default)
}

fn field_string(value: &Value, key: &str) -> String {
    match field(value, key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

fn js_string(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => {
            if let Some(n) = number.as_i64() {
                n.to_string()
            } else if let Some(n) = number.as_u64() {
                n.to_string()
            } else {
                number.to_string()
            }
        }
        Value::Bool(flag) => flag.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[derive(Clone, Debug, Default)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Rect {
    fn parse(value: Option<&Value>) -> Self {
        let Some(value) = value else {
            return Self::default();
        };
        Self {
            x: field_f64(value, "x", 0.0),
            y: field_f64(value, "y", 0.0),
            width: field_f64(value, "width", 0.0),
            height: field_f64(value, "height", 0.0),
        }
    }

    fn to_value(&self) -> Value {
        json!({
            "x": self.x,
            "y": self.y,
            "width": self.width,
            "height": self.height,
        })
    }
}

#[derive(Clone, Debug, Default)]
struct Size {
    width: f64,
    height: f64,
}

impl Size {
    fn to_value(&self) -> Value {
        json!({"width": self.width, "height": self.height})
    }
}

#[derive(Clone, Debug)]
struct Ctx {
    motion: bool,
    motion_scale: f64,
    dpr: f64,
    quick_response: f64,
    quick_damping: f64,
    quick_duration: f64,
    snappy_duration: f64,
    window_mode: bool,
    acting: bool,
    slot_present: bool,
    toast_visible: bool,
    slot_outbox: f64,
    toast_paused: bool,
    toast_held: bool,
    toast_message: String,
    toast_icon: String,
    toast_action: String,
    toast_tone: String,
    toast_counting: bool,
    pill: Rect,
    layer_width: f64,
    layer_height: f64,
}

impl Ctx {
    fn parse(text: &str) -> Self {
        let value = parse_value(text);
        let motion_scale = field_f64(&value, "motionScale", 1.0);
        let quick = field(&value, "quick").cloned().unwrap_or(Value::Null);
        let snappy = field(&value, "snappy").cloned().unwrap_or(Value::Null);
        let slot_present = field_bool(&value, "slotPresent", true);
        Self {
            motion: field_bool(&value, "motion", motion_scale > 0.0),
            motion_scale,
            dpr: field_f64(&value, "dpr", 1.0),
            quick_response: field_f64(&quick, "response", 0.094),
            quick_damping: field_f64(&quick, "damping", 1.0),
            quick_duration: field_f64(&quick, "duration", 140.0),
            snappy_duration: field_f64(&snappy, "duration", 200.0),
            window_mode: field_bool(&value, "windowMode", false),
            acting: field_bool(&value, "acting", false),
            slot_present,
            toast_visible: field_bool(&value, "toastVisible", false),
            slot_outbox: field_f64(&value, "slotOutbox", -1.0),
            toast_paused: field_bool(&value, "toastPaused", false),
            toast_held: field_bool(&value, "toastHeld", false),
            toast_message: field_string(&value, "toastMessage"),
            toast_icon: field_string(&value, "toastIcon"),
            toast_action: field_string(&value, "toastAction"),
            toast_tone: field_string(&value, "toastTone"),
            toast_counting: field_bool(&value, "toastCounting", false),
            pill: Rect::parse(field(&value, "pill")),
            layer_width: field_f64(&value, "layerWidth", 0.0),
            layer_height: field_f64(&value, "layerHeight", 0.0),
        }
    }

    fn quick_d(&self) -> f64 {
        spring_at(
            self.quick_response,
            self.quick_damping,
            self.quick_duration,
            0.9,
        )
    }
}

#[derive(Clone, Debug)]
struct RecArg {
    token: String,
    key: String,
    outbox: f64,
    slot: Option<String>,
}

impl RecArg {
    fn parse(text: &str) -> Self {
        let value = parse_value(text);
        let slot = match field(&value, "slot") {
            Some(Value::String(token)) if !token.is_empty() && token != "null" => {
                Some(token.clone())
            }
            Some(Value::Number(number)) => Some(number.to_string()),
            Some(Value::String(_)) | None | Some(Value::Null) => None,
            Some(other) => Some(js_string(other)),
        };
        Self {
            token: field_string(&value, "token"),
            key: match field(&value, "key") {
                Some(value) => js_string(value),
                None => String::new(),
            },
            outbox: field_f64(&value, "outbox", -1.0),
            slot,
        }
    }
}

#[derive(Clone, Debug)]
struct ContentArg {
    token: String,
    message: String,
    icon: String,
    action: String,
    tone: String,
}

impl ContentArg {
    fn parse(text: &str) -> Self {
        let value = parse_value(text);
        Self {
            token: field_string(&value, "token"),
            message: field_string(&value, "message"),
            icon: field_string(&value, "icon"),
            action: field_string(&value, "action"),
            tone: field_string(&value, "tone"),
        }
    }
}

#[derive(Clone, Debug)]
struct Step {
    id: u64,
    key: String,
    outbox: f64,
    name: String,
    target: String,
    record: String,
    slot: String,
    toast: String,
    content: Option<String>,
    phase: String,
    since: f64,
    span: f64,
    from: Rect,
    from_size: Size,
    shelled: bool,
    external: bool,
}

impl Step {
    fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "key": self.key,
            "outbox": self.outbox,
            "name": self.name,
            "target": self.target,
            "record": self.record,
            "slot": self.slot,
            "toast": self.toast,
            "content": self.content,
            "phase": self.phase,
            "since": self.since,
            "span": self.span,
            "from": self.from.to_value(),
            "fromSize": self.from_size.to_value(),
            "shelled": self.shelled,
            "external": self.external,
        })
    }
}

#[derive(Clone, Debug)]
struct Held {
    id: u64,
    record: String,
    slot: String,
    toast: String,
    key: String,
    outbox: f64,
}

impl Held {
    fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "record": self.record,
            "slot": self.slot,
            "toast": self.toast,
        })
    }
}

fn set_edge_op(toast: &str, edge: &str) -> Value {
    json!({"op": "setEdge", "toast": toast, "edge": edge})
}

fn flow_retext_op(step: &Step) -> Value {
    json!({
        "op": "flowRetextSlot",
        "slot": step.slot,
        "record": step.record,
        "content": step.content,
    })
}

fn flow_quiet_close_op(toast: &str) -> Value {
    json!({"op": "flowQuietClose", "toast": toast})
}

fn rest_op(toast: &str) -> Value {
    json!({"op": "rest", "toast": toast})
}

fn glyph_finish_op(toast: &str) -> Value {
    json!({"op": "glyphFinish", "toast": toast})
}

fn reveal_op(toast: &str) -> Value {
    json!({"op": "reveal", "toast": toast})
}

fn landed_op(key: &str, name: &str) -> Value {
    json!({"op": "landed", "key": key, "step": name})
}

fn check_op(step: &Step, ctx: &Ctx) -> Value {
    let d = ctx.quick_d();
    json!({
        "op": "check",
        "toast": step.toast,
        "drawDelay": (d - 80.0) * ctx.motion_scale,
        "popDelay": (d - 40.0) * ctx.motion_scale,
    })
}

fn curve_value(fade: bool) -> Value {
    if fade {
        json!(DEPARTURE_CURVE.to_vec())
    } else {
        json!("linear")
    }
}

/// The pill motion state machine.
#[derive(Debug)]
pub struct PillMotion {
    current: Option<Step>,
    held: Option<Held>,
    held_left: f64,
    held_since: f64,
    taken: u64,
    after_frame: Vec<u64>,
    release_at: Vec<u64>,
    pending_ends: Vec<u64>,
    drawing: bool,
    moving: Option<u64>,
    lit_toast: Option<String>,
    hold_timer_running: bool,
    next_step_id: u64,
    next_held_id: u64,
}

impl Default for PillMotion {
    fn default() -> Self {
        Self {
            current: None,
            held: None,
            held_left: 0.0,
            held_since: 0.0,
            taken: 0,
            after_frame: Vec::new(),
            release_at: Vec::new(),
            pending_ends: Vec::new(),
            drawing: false,
            moving: None,
            lit_toast: None,
            hold_timer_running: false,
            next_step_id: 1,
            next_held_id: 1,
        }
    }
}

impl PillMotion {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> Value {
        json!({
            "current": self.current.as_ref().map(Step::to_value),
            "held": self.held.as_ref().map(Held::to_value),
            "heldLeft": self.held_left,
            "heldSince": self.held_since,
            "taken": self.taken,
            "drawing": self.drawing,
            "moving": self.moving,
            "litToast": self.lit_toast,
            "afterFrameCount": self.after_frame.len(),
            "afterFramePending": self.release_at.len(),
            "pendingEnds": self.pending_ends.len(),
            "holdTimerRunning": self.hold_timer_running,
            "busy": self.current.is_some(),
        })
    }

    fn result(&self, ops: Vec<Value>) -> Value {
        json!({"state": self.state(), "ops": ops})
    }

    pub fn live_tokens(&self) -> Value {
        let mut seen = HashSet::new();
        let mut tokens = Vec::new();
        let mut add = |token: &str| {
            if !token.is_empty() && token != "null" && seen.insert(token.to_string()) {
                tokens.push(Value::String(token.to_string()));
            }
        };
        if let Some(step) = &self.current {
            add(&step.record);
            add(&step.slot);
            add(&step.toast);
            if let Some(content) = &step.content {
                add(content);
            }
        }
        if let Some(held) = &self.held {
            add(&held.record);
            add(&held.slot);
            add(&held.toast);
        }
        if let Some(lit) = &self.lit_toast {
            add(lit);
        }
        Value::Array(tokens)
    }

    fn shows_step(&self, step: &Step, ctx: &Ctx) -> bool {
        ctx.toast_visible && ctx.slot_present && ctx.slot_outbox == step.outbox
    }

    fn shows_record(&self, record: &RecArg, ctx: &Ctx) -> bool {
        ctx.toast_visible && ctx.slot_present && ctx.slot_outbox == record.outbox
    }

    fn same_content(ctx: &Ctx, content: &ContentArg) -> bool {
        ctx.toast_message == content.message
            && ctx.toast_icon == content.icon
            && ctx.toast_action == content.action
            && ctx.toast_tone == content.tone
            && !ctx.toast_counting
    }

    fn stop_hold_impl(&mut self, ops: &mut Vec<Value>) {
        self.held = None;
        self.hold_timer_running = false;
        ops.push(json!({"op": "holdTimerStop"}));
    }

    fn run_hold_impl(&mut self, ctx: &Ctx, now: f64, ops: &mut Vec<Value>) {
        if self.held.is_none() || ctx.toast_paused {
            return;
        }
        self.held_since = now;
        let interval = self.held_left.max(1.0);
        self.hold_timer_running = true;
        ops.push(json!({"op": "holdTimerRestart", "interval": interval}));
    }

    fn pause_hold_impl(&mut self, now: f64, ops: &mut Vec<Value>) {
        if !self.hold_timer_running {
            return;
        }
        self.hold_timer_running = false;
        ops.push(json!({"op": "holdTimerStop"}));
        self.held_left = (self.held_left - (now - self.held_since)).max(0.0);
    }

    fn hold_impl(
        &mut self,
        record: String,
        slot: String,
        toast: String,
        key: String,
        outbox: f64,
        ms: f64,
        ctx: &Ctx,
        now: f64,
        ops: &mut Vec<Value>,
    ) {
        let id = self.next_held_id;
        self.next_held_id += 1;
        self.held = Some(Held {
            id,
            record,
            slot,
            toast,
            key,
            outbox,
        });
        self.held_left = ms.max(0.0);
        self.run_hold_impl(ctx, now, ops);
    }

    fn set_edge_impl(&mut self, toast: &str, edge: &str, ops: &mut Vec<Value>) {
        self.lit_toast = if edge.is_empty() {
            None
        } else {
            Some(toast.to_string())
        };
        ops.push(set_edge_op(toast, edge));
    }

    fn settle_step_impl(&mut self, step: &Step, ctx: &Ctx, now: f64, ops: &mut Vec<Value>) {
        let edge = match step.target.as_str() {
            "sending" => "sending",
            "queued" => "queued",
            "failed" => "failed",
            _ => "",
        };
        self.set_edge_impl(&step.toast, edge, ops);
        let life = match step.target.as_str() {
            "delivered" => sent_life(ctx.window_mode),
            "queued" => queued_life(),
            _ => 0.0,
        };
        if life > 0.0 {
            let elapsed = (now - step.since).min(step.span);
            let left = life - elapsed;
            self.hold_impl(
                step.record.clone(),
                step.slot.clone(),
                step.toast.clone(),
                step.key.clone(),
                step.outbox,
                left,
                ctx,
                now,
                ops,
            );
        }
    }

    fn settle_jump_impl(
        &mut self,
        record: &RecArg,
        toast: &str,
        target: &str,
        ctx: &Ctx,
        now: f64,
        ops: &mut Vec<Value>,
    ) {
        let edge = match target {
            "sending" => "sending",
            "queued" => "queued",
            "failed" => "failed",
            _ => "",
        };
        self.set_edge_impl(toast, edge, ops);
        let life = match target {
            "delivered" => sent_life(ctx.window_mode),
            "queued" => queued_life(),
            _ => 0.0,
        };
        if life > 0.0 {
            self.hold_impl(
                record.token.clone(),
                record.slot.clone().unwrap_or_default(),
                toast.to_string(),
                record.key.clone(),
                record.outbox,
                life,
                ctx,
                now,
                ops,
            );
        }
    }

    fn reveal_impl(&mut self, toast: &str, ops: &mut Vec<Value>) {
        self.drawing = false;
        ops.push(reveal_op(toast));
    }

    fn stop_step_impl(&mut self, step: &Step, ops: &mut Vec<Value>) {
        self.moving = None;
        ops.push(json!({"op": "stopStepAnimations"}));
        self.reveal_impl(&step.toast, ops);
    }

    fn release_sources_impl(&mut self) {
        self.after_frame.push(self.taken);
    }

    fn end_impl(&mut self, step: &Step, ops: &mut Vec<Value>) {
        if self.current.as_ref().map(|s| s.id) != Some(step.id) {
            return;
        }
        self.current = None;
        self.release_sources_impl();
        if step.external {
            ops.push(landed_op(&step.key, &step.name));
        }
    }

    fn land_soon_impl(&mut self, step_id: u64, ops: &mut Vec<Value>) {
        if let Some(step) = self.current.as_mut() {
            if step.id == step_id {
                step.phase = "done".to_string();
                self.pending_ends.push(step_id);
                ops.push(json!({"op": "deferEnd"}));
            }
        }
    }

    fn cut_step_impl(&mut self, step: &Step, ops: &mut Vec<Value>) {
        if let Some(current) = self.current.as_mut() {
            if current.id == step.id {
                current.phase = "done".to_string();
            }
        }
        self.stop_step_impl(step, ops);
        ops.push(rest_op(&step.toast));
        if step.target == "delivered" {
            ops.push(glyph_finish_op(&step.toast));
        }
        self.end_impl(step, ops);
    }

    fn come_in_impl(&mut self, step: &Step, ctx: &Ctx, now: f64, ops: &mut Vec<Value>) {
        let duration = if ctx.motion {
            ctx.snappy_duration * ctx.motion_scale
        } else {
            ARRIVAL_FALLBACK_MS
        };
        let from = if ctx.motion { 8.0 } else { 0.0 };
        let curve = if ctx.motion { "snappy" } else { "linear" };
        if let Some(current) = self.current.as_mut() {
            if current.id == step.id {
                current.phase = "move".to_string();
                current.since = now;
                current.span = duration;
            }
        }
        self.moving = Some(step.id);
        let check = if step.target == "delivered" {
            let d = ctx.quick_d();
            json!({
                "drawDelay": (d - 80.0) * ctx.motion_scale,
                "popDelay": (d - 40.0) * ctx.motion_scale,
            })
        } else {
            Value::Null
        };
        ops.push(json!({
            "op": "arrival",
            "toast": step.toast,
            "duration": duration,
            "curve": curve,
            "from": from,
            "check": check,
        }));
    }

    fn grab_impl(&mut self, step: &Step, ctx: &Ctx, ops: &mut Vec<Value>) {
        let layer_width = ctx.layer_width;
        let layer_height = ctx.layer_height;
        let from = ctx.pill.clone();
        if let Some(current) = self.current.as_mut() {
            if current.id == step.id {
                current.phase = "grab".to_string();
                current.from = from.clone();
                current.from_size = Size {
                    width: layer_width,
                    height: layer_height,
                };
            }
        }
        self.drawing = true;
        self.taken += 1;
        let d = ctx.quick_d();
        let outgoing = if step.shelled {
            let span = ctx.quick_duration;
            Some(json!([(d - 100.0) / span, d / span]))
        } else {
            None
        };
        ops.push(json!({
            "op": "grab",
            "toast": step.toast,
            "shelled": step.shelled,
            "from": from.to_value(),
            "layerWidth": layer_width,
            "layerHeight": layer_height,
            "textureWidth": (layer_width * ctx.dpr).round(),
            "textureHeight": (layer_height * ctx.dpr).round(),
            "outgoingWindow": outgoing,
        }));
    }

    fn go_out_impl(&mut self, step: &Step, removed: bool, ctx: &Ctx, ops: &mut Vec<Value>) {
        if let Some(current) = self.current.as_mut() {
            if current.id == step.id {
                current.phase = "out".to_string();
            }
        }
        let fade = ctx.motion && !removed;
        let duration = if fade {
            DEPARTURE_MS
        } else {
            REMOVED_DEPARTURE_MS
        };
        let drop_to = if fade { 4.0 } else { 0.0 };
        self.moving = Some(step.id);
        ops.push(json!({
            "op": "departure",
            "toast": step.toast,
            "duration": duration,
            "curve": curve_value(fade),
            "dropTo": drop_to,
        }));
    }

    fn seal_op(step: &Step, ctx: &Ctx) -> Value {
        json!({
            "op": "seal",
            "from": step.from.to_value(),
            "inDuration": SEAL_IN_MS * ctx.motion_scale,
            "outDuration": SEAL_OUT_MS * ctx.motion_scale,
            "curve": SEAL_CURVE.to_vec(),
        })
    }

    pub fn finish(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(step) = self.current.clone() else {
            return self.result(ops);
        };
        let phase = step.phase.clone();
        if let Some(current) = self.current.as_mut() {
            current.phase = "done".to_string();
        }
        self.stop_step_impl(&step, &mut ops);
        let shows = self.shows_step(&step, &ctx);
        let mut settled = step.clone();
        if phase == "grab" && shows {
            ops.push(flow_retext_op(&step));
            if let Some(current) = self.current.as_mut() {
                current.since = now;
            }
            settled.since = now;
        }
        if phase == "out" && shows {
            ops.push(flow_quiet_close_op(&step.toast));
        } else if phase != "out" && phase != "done" && shows {
            if step.target == "delivered" {
                ops.push(glyph_finish_op(&step.toast));
            }
            let mut settle_ctx = ctx.clone();
            if phase == "grab" && ctx.toast_held {
                // retextSlot cleared the toast's quit-question hold before settle.
                settle_ctx.toast_paused = ctx.toast_paused && !ctx.toast_held;
            }
            self.settle_step_impl(&settled, &settle_ctx, now, &mut ops);
        }
        ops.push(rest_op(&step.toast));
        self.end_impl(&step, &mut ops);
        self.result(ops)
    }

    pub fn stop_hold(&mut self) -> Value {
        let mut ops = Vec::new();
        self.stop_hold_impl(&mut ops);
        self.result(ops)
    }

    pub fn begin(
        &mut self,
        record_json: &str,
        toast: &str,
        name: &str,
        target: &str,
        ctx_json: &str,
        now: f64,
    ) -> Value {
        let record = RecArg::parse(record_json);
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        self.stop_hold_impl(&mut ops);
        let id = self.next_step_id;
        self.next_step_id += 1;
        self.current = Some(Step {
            id,
            key: record.key,
            outbox: record.outbox,
            name: name.to_string(),
            target: target.to_string(),
            record: record.token,
            slot: record.slot.unwrap_or_default(),
            toast: toast.to_string(),
            content: None,
            phase: "move".to_string(),
            since: now,
            span: 0.0,
            from: Rect::default(),
            from_size: Size::default(),
            shelled: ctx.motion,
            external: true,
        });
        self.result(ops)
    }

    pub fn say_content(&mut self, content_json: &str, ctx_json: &str, now: f64) -> Value {
        let content = ContentArg::parse(content_json);
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(mut step) = self.current.clone() else {
            return self.result(ops);
        };
        step.content = Some(content.token.clone());
        if let Some(current) = self.current.as_mut() {
            current.content = Some(content.token.clone());
        }
        if ctx.toast_visible && !self.shows_step(&step, &ctx) {
            self.land_soon_impl(step.id, &mut ops);
            return self.result(ops);
        }
        if !ctx.toast_visible {
            ops.push(flow_retext_op(&step));
            self.come_in_impl(&step, &ctx, now, &mut ops);
            return self.result(ops);
        }
        if Self::same_content(&ctx, &content) {
            self.settle_step_impl(&step, &ctx, now, &mut ops);
            self.land_soon_impl(step.id, &mut ops);
            return self.result(ops);
        }
        self.grab_impl(&step, &ctx, &mut ops);
        self.result(ops)
    }

    pub fn enter_continue(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(step) = self.current.clone() else {
            return self.result(ops);
        };
        if !self.shows_step(&step, &ctx) {
            self.land_soon_impl(step.id, &mut ops);
        } else {
            self.come_in_impl(&step, &ctx, now, &mut ops);
        }
        self.result(ops)
    }

    pub fn leave_continue(&mut self, removed: bool, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(step) = self.current.clone() else {
            return self.result(ops);
        };
        if !self.shows_step(&step, &ctx) {
            self.land_soon_impl(step.id, &mut ops);
        } else {
            self.go_out_impl(&step, removed, &ctx, &mut ops);
        }
        let _ = now;
        self.result(ops)
    }

    pub fn jump_pending_after_show(
        &mut self,
        record_json: &str,
        toast: &str,
        ctx_json: &str,
        _now: f64,
    ) -> Value {
        let record = RecArg::parse(record_json);
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if self.shows_record(&record, &ctx) {
            self.set_edge_impl(toast, "", &mut ops);
        }
        ops.push(rest_op(toast));
        self.result(ops)
    }

    pub fn jump_needs_retext(&self, record_json: &str, content_json: &str, ctx_json: &str) -> bool {
        let record = RecArg::parse(record_json);
        let content = ContentArg::parse(content_json);
        let ctx = Ctx::parse(ctx_json);
        let shows = self.shows_record(&record, &ctx);
        !(shows && Self::same_content(&ctx, &content))
    }

    pub fn jump_settle(
        &mut self,
        record_json: &str,
        toast: &str,
        target: &str,
        ctx_json: &str,
        now: f64,
    ) -> Value {
        let record = RecArg::parse(record_json);
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        self.settle_jump_impl(&record, toast, target, &ctx, now, &mut ops);
        ops.push(rest_op(toast));
        self.result(ops)
    }

    pub fn jump_other(
        &mut self,
        record_json: &str,
        toast: &str,
        ctx_json: &str,
        _now: f64,
    ) -> Value {
        let record = RecArg::parse(record_json);
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if self.shows_record(&record, &ctx) {
            ops.push(flow_quiet_close_op(toast));
        }
        ops.push(rest_op(toast));
        self.result(ops)
    }

    pub fn land(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(step) = self.current.clone() else {
            return self.result(ops);
        };
        if step.phase != "move" || self.moving != Some(step.id) {
            return self.result(ops);
        }
        self.moving = None;
        if let Some(current) = self.current.as_mut() {
            current.phase = "done".to_string();
        }
        self.reveal_impl(&step.toast, &mut ops);
        self.settle_step_impl(&step, &ctx, now, &mut ops);
        self.end_impl(&step, &mut ops);
        self.result(ops)
    }

    pub fn gone(&mut self, ctx_json: &str, _now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(step) = self.current.clone() else {
            return self.result(ops);
        };
        if step.phase != "out" || self.moving != Some(step.id) {
            return self.result(ops);
        }
        self.moving = None;
        if let Some(current) = self.current.as_mut() {
            current.phase = "done".to_string();
        }
        self.current = None;
        if self.shows_step(&step, &ctx) {
            ops.push(flow_quiet_close_op(&step.toast));
        }
        ops.push(rest_op(&step.toast));
        self.release_sources_impl();
        if step.external {
            ops.push(landed_op(&step.key, &step.name));
        }
        self.result(ops)
    }

    pub fn swap(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        let Some(step) = self.current.clone() else {
            return self.result(ops);
        };
        if step.phase != "grab" {
            return self.result(ops);
        }
        if !self.shows_step(&step, &ctx) {
            self.cut_step_impl(&step, &mut ops);
            return self.result(ops);
        }
        ops.push(flow_retext_op(&step));
        self.set_edge_impl(&step.toast, "", &mut ops);
        ops.push(json!({"op": "setAfterSource", "toast": step.toast}));
        let span = if step.shelled {
            ctx.quick_duration * ctx.motion_scale
        } else {
            CROSSFADE_MS
        };
        if let Some(current) = self.current.as_mut() {
            if current.id == step.id {
                current.phase = "move".to_string();
                current.since = now;
                current.span = span;
            }
        }
        if step.shelled {
            let d = ctx.quick_d();
            let quick_span = ctx.quick_duration;
            ops.push(json!({
                "op": "shellIncoming",
                "toast": step.toast,
                "window": [(d - 80.0) / quick_span, (d + 80.0) / quick_span],
            }));
            if step.target == "delivered" {
                ops.push(Self::seal_op(&step, &ctx));
            }
            self.moving = Some(step.id);
            ops.push(json!({"op": "shellStart"}));
        } else {
            self.moving = Some(step.id);
            ops.push(json!({"op": "crossfadeStart"}));
        }
        if step.target == "delivered" {
            ops.push(check_op(&step, &ctx));
        }
        self.result(ops)
    }

    pub fn hold_over(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        self.hold_timer_running = false;
        let Some(held) = self.held.clone() else {
            return self.result(ops);
        };
        self.held = None;
        let shows = ctx.toast_visible && ctx.slot_present && ctx.slot_outbox == held.outbox;
        if self.current.is_some() || !shows {
            return self.result(ops);
        }
        if ctx.window_mode {
            ops.push(json!({"op": "flowFinishSent", "slot": held.slot}));
            return self.result(ops);
        }
        let id = self.next_step_id;
        self.next_step_id += 1;
        let step = Step {
            id,
            key: held.key,
            outbox: held.outbox,
            name: "leave".to_string(),
            target: "gone".to_string(),
            record: held.record,
            slot: held.slot,
            toast: held.toast,
            content: None,
            phase: "move".to_string(),
            since: now,
            span: 0.0,
            from: Rect::default(),
            from_size: Size::default(),
            shelled: ctx.motion,
            external: false,
        };
        self.current = Some(step.clone());
        self.go_out_impl(&step, false, &ctx, &mut ops);
        self.result(ops)
    }

    pub fn held_paused_changed(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if self.held.is_some() {
            if ctx.toast_paused {
                self.pause_hold_impl(now, &mut ops);
            } else {
                self.run_hold_impl(&ctx, now, &mut ops);
            }
        }
        self.result(ops)
    }

    pub fn held_visible_changed(&mut self, ctx_json: &str) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if self.held.is_some() && !ctx.toast_visible {
            self.stop_hold_impl(&mut ops);
        }
        self.result(ops)
    }

    pub fn held_slot_outbox_changed(&mut self, ctx_json: &str) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if !ctx.acting {
            if let Some(held) = self.held.clone() {
                if !ctx.slot_present || ctx.slot_outbox != held.outbox {
                    self.stop_hold_impl(&mut ops);
                }
            }
        }
        self.result(ops)
    }

    pub fn current_slot_outbox_changed(&mut self, ctx_json: &str) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if !ctx.acting {
            if let Some(step) = self.current.clone() {
                if !self.shows_step(&step, &ctx) {
                    self.cut_step_impl(&step, &mut ops);
                }
            }
        }
        self.result(ops)
    }

    pub fn current_toast_visible_changed(&mut self, ctx_json: &str) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if !ctx.acting {
            if let Some(step) = self.current.clone() {
                if !ctx.toast_visible {
                    self.cut_step_impl(&step, &mut ops);
                }
            }
        }
        self.result(ops)
    }

    pub fn current_toast_parent_changed(&mut self, ctx_json: &str, now: f64) -> Value {
        let ctx = Ctx::parse(ctx_json);
        if ctx.acting {
            return self.result(Vec::new());
        }
        self.finish(ctx_json, now)
    }

    pub fn window_changed(&mut self, ctx_json: &str, now: f64) -> Value {
        self.finish(ctx_json, now)
    }

    pub fn lit_toast_closed(&mut self, ctx_json: &str) -> Value {
        let ctx = Ctx::parse(ctx_json);
        let mut ops = Vec::new();
        if let Some(token) = self.lit_toast.clone() {
            if !ctx.toast_visible {
                self.lit_toast = None;
                ops.push(set_edge_op(&token, ""));
            }
        }
        self.result(ops)
    }

    pub fn frame_swapped(&mut self) -> Value {
        let mut ops = Vec::new();
        if !self.after_frame.is_empty() {
            let drained: Vec<u64> = self.after_frame.drain(..).collect();
            self.release_at.extend(drained);
            ops.push(json!({"op": "deferRelease"}));
        }
        self.result(ops)
    }

    pub fn deferred_release(&mut self) -> Value {
        let entries: Vec<u64> = self.release_at.drain(..).collect();
        let mut ops = Vec::new();
        for at in entries {
            if self.taken == at {
                ops.push(json!({"op": "clearSources"}));
            }
        }
        self.result(ops)
    }

    pub fn deferred_end(&mut self) -> Value {
        let ids: Vec<u64> = self.pending_ends.drain(..).collect();
        let mut ops = Vec::new();
        for id in ids {
            let Some(step) = self.current.clone() else {
                continue;
            };
            if step.id == id {
                self.end_impl(&step, &mut ops);
            }
        }
        self.result(ops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(motion: bool) -> String {
        json!({
            "motion": motion,
            "motionScale": if motion { 1.0 } else { 0.0 },
            "dpr": 1.0,
            "quick": {"response": 0.094, "damping": 1.0, "duration": 140.0},
            "snappy": {"duration": 200.0},
            "windowMode": false,
            "acting": false,
            "slotPresent": true,
            "toastVisible": true,
            "slotOutbox": 7.0,
            "toastPaused": false,
            "toastHeld": false,
            "toastMessage": "",
            "toastIcon": "",
            "toastAction": "",
            "toastTone": "",
            "toastCounting": false,
            "pill": {"x": 10.0, "y": 20.0, "width": 200.0, "height": 40.0},
            "layerWidth": 200.0,
            "layerHeight": 40.0,
        })
        .to_string()
    }

    fn record() -> String {
        json!({"token": "r0", "key": "5", "outbox": 7, "slot": "s0"}).to_string()
    }

    fn content(message: &str, icon: &str) -> String {
        json!({"token": "c0", "message": message, "icon": icon, "action": "Undo", "tone": ""})
            .to_string()
    }

    fn begin(m: &mut PillMotion, motion: bool, name: &str, target: &str) -> Value {
        m.begin(&record(), "t0", name, target, &ctx(motion), 100.0)
    }

    #[test]
    fn spring_at_matches_motion_qml() {
        let d = spring_at(0.094, 1.0, 140.0, 0.9);
        assert!((d - 58.19241007419329).abs() < 1e-9, "d = {d}");
    }

    #[test]
    fn lives_and_sent_life_by_window_mode() {
        assert_eq!(sent_life(false), 2400.0);
        assert_eq!(sent_life(true), 1200.0);
        assert_eq!(queued_life(), 4000.0);
    }

    #[test]
    fn jump_kinds_are_classified_in_core() {
        assert_eq!(jump_kind("pending"), "pending");
        for target in ["sending", "queued", "failed", "delivered"] {
            assert_eq!(jump_kind(target), "content");
        }
        assert_eq!(jump_kind("gone"), "other");
        assert_eq!(jump_kind("removed"), "other");
        assert_eq!(jump_kind(""), "other");
    }

    #[test]
    fn closed_pill_enters_with_arrival_and_sets_shelled() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastVisible"] = json!(false);
        let c = c.to_string();
        let b = m.begin(&record(), "t0", "enter", "pending", &c, 100.0);
        assert_eq!(b["state"]["current"]["shelled"], json!(true));
        assert_eq!(b["state"]["current"]["phase"], json!("move"));
        let d = m.enter_continue(&c, 110.0);
        // flow.showPill did not open the toast: land soon, no motion.
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "deferEnd")
        );
        assert_eq!(d["state"]["current"]["phase"], json!("done"));
        assert!(d["state"]["current"]["content"].is_null());
        assert_eq!(d["state"]["current"]["shelled"], json!(true));
    }

    #[test]
    fn say_content_sets_new_sentence_and_grabs() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastVisible"] = json!(true);
        c["slotOutbox"] = json!(7.0);
        c["toastMessage"] = json!("Old");
        c["toastIcon"] = json!("send");
        let cjson = c.to_string();
        begin(&mut m, true, "retext", "sending");
        let d = m.say_content(&content("New", "send"), &cjson, 120.0);
        let ops = d["ops"].as_array().unwrap();
        let grab = ops.iter().find(|op| op["op"] == "grab").unwrap();
        assert_eq!(grab["shelled"], json!(true));
        assert_eq!(grab["textureWidth"], json!(200.0));
        assert_eq!(grab["textureHeight"], json!(40.0));
        let window = grab["outgoingWindow"].as_array().unwrap();
        let dval = spring_at(0.094, 1.0, 140.0, 0.9);
        assert!((window[0].as_f64().unwrap() - (dval - 100.0) / 140.0).abs() < 1e-9);
        assert!((window[1].as_f64().unwrap() - dval / 140.0).abs() < 1e-9);
        assert_eq!(d["state"]["taken"], json!(1));
        assert_eq!(d["state"]["current"]["phase"], json!("grab"));
        assert_eq!(d["state"]["drawing"], json!(true));
        assert_eq!(d["state"]["current"]["from"]["x"], json!(10.0));
    }

    #[test]
    fn say_content_closed_pill_uses_retext_and_arrival() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastVisible"] = json!(false);
        let cjson = c.to_string();
        begin(&mut m, true, "sentPill", "delivered");
        let d = m.say_content(&content("Sent", "check"), &cjson, 120.0);
        let ops = d["ops"].as_array().unwrap();
        assert_eq!(ops[0]["op"], json!("flowRetextSlot"));
        let arrival = ops.iter().find(|op| op["op"] == "arrival").unwrap();
        assert_eq!(arrival["duration"], json!(200.0));
        assert_eq!(arrival["curve"], json!("snappy"));
        assert_eq!(arrival["from"], json!(8.0));
        assert!(arrival["check"]["drawDelay"].as_f64().unwrap() < 0.0);
        assert_eq!(d["state"]["current"]["span"], json!(200.0));
    }

    #[test]
    fn same_sentence_settles_and_defers_end() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(false)).unwrap();
        c["toastMessage"] = json!("Sending “x”");
        c["toastIcon"] = json!("send");
        c["toastAction"] = json!("");
        c["toastTone"] = json!("");
        let cjson = c.to_string();
        begin(&mut m, false, "retext", "sending");
        let content = json!({"token": "c0", "message": "Sending “x”", "icon": "send", "action": "", "tone": ""}).to_string();
        let d = m.say_content(&content, &cjson, 150.0);
        let ops = d["ops"].as_array().unwrap();
        assert!(
            ops.iter()
                .any(|op| op["op"] == "setEdge" && op["edge"] == "sending")
        );
        assert!(ops.iter().any(|op| op["op"] == "deferEnd"));
        assert!(ops.iter().all(|op| op["op"] != "grab"));
        assert_eq!(d["state"]["current"]["phase"], json!("done"));
    }

    #[test]
    fn swap_shell_windows_seal_and_check() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastMessage"] = json!("Old");
        c["toastIcon"] = json!("send");
        let cjson = c.to_string();
        begin(&mut m, true, "sentPill", "delivered");
        let d = m.say_content(&content("Sent “x”", "check"), &cjson, 120.0);
        let grab_state = d["state"]["current"]["from"].clone();
        let d = m.swap(&cjson, 200.0);
        let ops = d["ops"].as_array().unwrap();
        let names: Vec<&str> = ops.iter().map(|op| op["op"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec![
                "flowRetextSlot",
                "setEdge",
                "setAfterSource",
                "shellIncoming",
                "seal",
                "shellStart",
                "check"
            ]
        );
        let incoming = ops.iter().find(|op| op["op"] == "shellIncoming").unwrap();
        let dval = spring_at(0.094, 1.0, 140.0, 0.9);
        assert!((incoming["window"][0].as_f64().unwrap() - (dval - 80.0) / 140.0).abs() < 1e-9);
        assert!((incoming["window"][1].as_f64().unwrap() - (dval + 80.0) / 140.0).abs() < 1e-9);
        let seal = ops.iter().find(|op| op["op"] == "seal").unwrap();
        assert_eq!(seal["from"], grab_state);
        assert_eq!(seal["inDuration"], json!(96.0));
        assert_eq!(seal["outDuration"], json!(224.0));
        assert_eq!(seal["curve"], json!(SEAL_CURVE.to_vec()));
        assert_eq!(d["state"]["current"]["phase"], json!("move"));
        assert_eq!(d["state"]["current"]["span"], json!(140.0));
        assert_eq!(d["state"]["moving"], d["state"]["current"]["id"]);
    }

    #[test]
    fn swap_without_motion_crossfades() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(false)).unwrap();
        c["toastMessage"] = json!("Old");
        c["toastIcon"] = json!("send");
        let cjson = c.to_string();
        begin(&mut m, false, "retext", "sending");
        let d = m.say_content(&content("New", "send"), &cjson, 120.0);
        let grab = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["op"] == "grab")
            .unwrap();
        assert_eq!(grab["shelled"], json!(false));
        assert!(grab["outgoingWindow"].is_null());
        let d = m.swap(&cjson, 200.0);
        let names: Vec<&str> = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .map(|op| op["op"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                "flowRetextSlot",
                "setEdge",
                "setAfterSource",
                "crossfadeStart"
            ]
        );
        assert_eq!(d["state"]["current"]["span"], json!(200.0));
    }

    #[test]
    fn arrival_then_land_settles_delivered_hold() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(false)).unwrap();
        c["toastVisible"] = json!(false);
        let closed = c.to_string();
        begin(&mut m, false, "sentPill", "delivered");
        let d = m.say_content(&content("Sent “x”", "check"), &closed, 100.0);
        let arrival = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["op"] == "arrival")
            .unwrap();
        assert_eq!(arrival["duration"], json!(200.0));
        assert_eq!(arrival["curve"], json!("linear"));
        assert_eq!(arrival["from"], json!(0.0));
        let opened = ctx(false);
        let d = m.land(&opened, 300.0);
        let ops = d["ops"].as_array().unwrap();
        let restart = ops
            .iter()
            .find(|op| op["op"] == "holdTimerRestart")
            .unwrap();
        // span 200; delivered at 100, land at 300: 200 ms elapsed = full span; 2400 - 200.
        assert_eq!(restart["interval"], json!(2200.0));
        assert_eq!(d["state"]["current"], Value::Null);
        assert!(
            ops.iter()
                .any(|op| op["op"] == "landed" && op["key"] == "5" && op["step"] == "sentPill")
        );
        assert_eq!(d["state"]["heldLeft"], json!(2200.0));
        assert_eq!(d["state"]["afterFrameCount"], json!(1));
        let d = m.deferred_end();
        assert_eq!(d["state"]["current"], Value::Null);
    }

    #[test]
    fn departure_timings_and_removed_fade() {
        let mut m = PillMotion::new();
        let motion_ctx = ctx(true);
        begin(&mut m, true, "leave", "gone");
        let d = m.leave_continue(false, &motion_ctx, 100.0);
        let dep = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["op"] == "departure")
            .unwrap();
        assert_eq!(dep["duration"], json!(160.0));
        assert_eq!(dep["dropTo"], json!(4.0));
        assert_eq!(dep["curve"], json!(DEPARTURE_CURVE.to_vec()));
        assert_eq!(d["state"]["current"]["phase"], json!("out"));
        let d = m.gone(&motion_ctx, 300.0);
        assert_eq!(d["state"]["current"], Value::Null);
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "landed")
        );
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "flowQuietClose")
        );

        let mut m = PillMotion::new();
        begin(&mut m, true, "leave", "removed");
        let d = m.leave_continue(true, &motion_ctx, 100.0);
        let dep = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["op"] == "departure")
            .unwrap();
        assert_eq!(dep["duration"], json!(200.0));
        assert_eq!(dep["dropTo"], json!(0.0));
        assert_eq!(dep["curve"], json!("linear"));

        let mut m = PillMotion::new();
        let off = ctx(false);
        begin(&mut m, false, "leave", "gone");
        let d = m.leave_continue(false, &off, 100.0);
        let dep = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["op"] == "departure")
            .unwrap();
        assert_eq!(dep["duration"], json!(200.0));
        assert_eq!(dep["dropTo"], json!(0.0));
    }

    #[test]
    fn jump_pending_and_content_steps() {
        let mut m = PillMotion::new();
        let motion_ctx = ctx(true);
        let d = m.jump_pending_after_show(&record(), "t0", &motion_ctx, 100.0);
        let ops = d["ops"].as_array().unwrap();
        assert!(
            ops.iter()
                .any(|op| op["op"] == "setEdge" && op["edge"] == "")
        );
        assert!(ops.iter().any(|op| op["op"] == "rest"));
        assert!(d["state"]["litToast"].is_null());

        let content = content("Sent “x”", "check");
        // wrong sentence: needs retext
        assert!(m.jump_needs_retext(&record(), &content, &ctx(true)));
        let d = m.jump_settle(&record(), "t0", "delivered", &motion_ctx, 200.0);
        let ops = d["ops"].as_array().unwrap();
        assert!(
            ops.iter()
                .any(|op| op["op"] == "setEdge" && op["edge"] == "")
        );
        assert!(ops.iter().any(|op| op["op"] == "rest"));
        assert_eq!(d["state"]["heldLeft"], json!(2400.0));
        assert_eq!(d["state"]["held"]["toast"], json!("t0"));

        let d = m.jump_other(&record(), "t0", &motion_ctx, 300.0);
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "flowQuietClose"));
        assert!(ops.iter().any(|op| op["op"] == "rest"));
    }

    #[test]
    fn jump_same_delivered_does_not_retext() {
        let m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastMessage"] = json!("Sent “x”");
        c["toastIcon"] = json!("check");
        c["toastAction"] = json!("View");
        c["toastTone"] = json!("");
        c["toastCounting"] = json!(false);
        let cjson = c.to_string();
        let content =
            json!({"token":"c0","message":"Sent “x”","icon":"check","action":"View","tone":""})
                .to_string();
        assert!(!m.jump_needs_retext(&record(), &content, &cjson));
        // Counting toast is never the same words.
        let mut counting: Value = serde_json::from_str(&cjson).unwrap();
        counting["toastCounting"] = json!(true);
        assert!(m.jump_needs_retext(&record(), &content, &counting.to_string()));
    }

    #[test]
    fn hold_pause_resume_and_window_finish() {
        let mut m = PillMotion::new();
        // jump_settle starts the hold directly; the jump would have cleared current first.
        let mut c2: Value = serde_json::from_str(&ctx(false)).unwrap();
        c2["toastPaused"] = json!(true);
        let d = m.jump_settle(&record(), "t0", "queued", &c2.to_string(), 1000.0);
        assert_eq!(d["state"]["heldLeft"], json!(4000.0));
        assert!(
            !d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "holdTimerRestart")
        );

        let unpaused = ctx(false);
        let d = m.held_paused_changed(&unpaused, 1500.0);
        let restart = d["ops"]
            .as_array()
            .unwrap()
            .iter()
            .find(|op| op["op"] == "holdTimerRestart")
            .unwrap();
        assert_eq!(restart["interval"], json!(4000.0));
        let mut paused: Value = serde_json::from_str(&unpaused).unwrap();
        paused["toastPaused"] = json!(true);
        let d = m.held_paused_changed(&paused.to_string(), 2000.0);
        assert_eq!(d["state"]["heldLeft"], json!(3500.0));

        // Let the timer run out in a window: finishSent.
        let mut win: Value = serde_json::from_str(&unpaused).unwrap();
        win["windowMode"] = json!(true);
        let d = m.hold_over(&win.to_string(), 2500.0);
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "flowFinishSent" && op["slot"] == "s0")
        );
        assert_eq!(d["state"]["held"], Value::Null);
        assert_eq!(d["state"]["current"], Value::Null);

        // Main window: the held pill leaves where it is, external false.
        let mut m = PillMotion::new();
        let d = m.jump_settle(&record(), "t0", "delivered", &ctx(true), 100.0);
        assert_eq!(d["state"]["heldLeft"], json!(2400.0));
        let d = m.hold_over(&ctx(true), 2500.0);
        let ops = d["ops"].as_array().unwrap();
        assert!(
            ops.iter()
                .any(|op| op["op"] == "departure" && op["duration"] == 160.0)
        );
        assert_eq!(d["state"]["current"]["name"], json!("leave"));
        assert_eq!(d["state"]["current"]["target"], json!("gone"));
        assert_eq!(d["state"]["current"]["external"], json!(false));
    }

    #[test]
    fn finish_grab_retext_and_settle() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastMessage"] = json!("Old");
        c["toastIcon"] = json!("send");
        let cjson = c.to_string();
        begin(&mut m, true, "retext", "sending");
        m.say_content(&content("New", "send"), &cjson, 120.0);
        let d = m.finish(&cjson, 150.0);
        let ops = d["ops"].as_array().unwrap();
        let names: Vec<&str> = ops.iter().map(|op| op["op"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec![
                "stopStepAnimations",
                "reveal",
                "flowRetextSlot",
                "setEdge",
                "rest",
                "landed"
            ]
        );
        assert_eq!(d["state"]["current"], Value::Null);
        assert_eq!(d["state"]["afterFrameCount"], json!(1));
    }

    #[test]
    fn cut_on_slot_change_reveals_and_rests() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastMessage"] = json!("Old");
        c["toastIcon"] = json!("send");
        let cjson = c.to_string();
        begin(&mut m, true, "retext", "sending");
        m.say_content(&content("New", "send"), &cjson, 120.0);
        let mut changed: Value = serde_json::from_str(&cjson).unwrap();
        changed["slotOutbox"] = json!(99.0);
        let d = m.current_slot_outbox_changed(&changed.to_string());
        let ops = d["ops"].as_array().unwrap();
        assert!(ops.iter().any(|op| op["op"] == "stopStepAnimations"));
        assert!(ops.iter().any(|op| op["op"] == "reveal"));
        assert!(ops.iter().any(|op| op["op"] == "rest"));
        assert!(ops.iter().any(|op| op["op"] == "landed"));
        assert_eq!(d["state"]["current"], Value::Null);
        assert_eq!(d["state"]["drawing"], json!(false));
    }

    #[test]
    fn deferred_end_and_release_honor_taken_counter() {
        let mut m = PillMotion::new();
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastVisible"] = json!(false);
        let closed = c.to_string();
        m.begin(&record(), "t0", "leave", "gone", &closed, 100.0);
        let d = m.leave_continue(false, &closed, 110.0);
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "deferEnd")
        );
        assert_eq!(d["state"]["current"]["phase"], json!("done"));
        let d = m.deferred_end();
        assert_eq!(d["state"]["current"], Value::Null);
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "landed")
        );
        assert_eq!(d["state"]["afterFrameCount"], json!(1));
        let d = m.frame_swapped();
        assert_eq!(d["state"]["afterFrameCount"], json!(0));
        assert_eq!(d["state"]["afterFramePending"], json!(1));
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "deferRelease")
        );
        let d = m.deferred_release();
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "clearSources")
        );

        // A new grab (taken changes) suppresses the stale release.
        let mut m = PillMotion::new();
        m.taken = 1;
        let mut c: Value = serde_json::from_str(&ctx(true)).unwrap();
        c["toastVisible"] = json!(false);
        m.finish(&c.to_string(), 100.0); // no step: no release
        // Directly schedule a release and bump taken before the deferred turn.
        m.release_sources_impl();
        m.taken = 2;
        m.frame_swapped();
        let d = m.deferred_release();
        assert!(d["ops"].as_array().unwrap().is_empty());
    }

    #[test]
    fn reveal_lit_toast_cleared_on_close() {
        let mut m = PillMotion::new();
        let mut open: Value = serde_json::from_str(&ctx(true)).unwrap();
        // A sending pill lights its rim and remembers the toast.
        let d = m.jump_settle(&record(), "t0", "sending", &open.to_string(), 100.0);
        assert_eq!(d["state"]["litToast"], json!("t0"));
        open["toastVisible"] = json!(true);
        let d = m.lit_toast_closed(&open.to_string());
        assert!(d["ops"].as_array().unwrap().is_empty());
        open["toastVisible"] = json!(false);
        let d = m.lit_toast_closed(&open.to_string());
        assert!(
            d["ops"]
                .as_array()
                .unwrap()
                .iter()
                .any(|op| op["op"] == "setEdge" && op["edge"] == "")
        );
        assert!(d["state"]["litToast"].is_null());
    }

    #[test]
    fn live_tokens_tracks_current_held_and_lit() {
        let mut m = PillMotion::new();
        let c = ctx(false);
        m.begin(&record(), "t0", "enter", "pending", &c, 100.0);
        let tokens: Vec<String> = serde_json::from_value(m.live_tokens()).unwrap();
        assert_eq!(tokens, vec!["r0", "s0", "t0"]);
        m.finish(&c, 110.0);
        let tokens: Vec<String> = serde_json::from_value(m.live_tokens()).unwrap();
        assert!(tokens.is_empty());
    }
}
