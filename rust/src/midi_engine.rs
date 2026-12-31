use crate::midi_map::{parse_raw_midi, IncomingMidiMsg, MidiMsgKind};
use midir::{MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use std::sync::{mpsc, Arc};

pub struct MidiEngine {
    pub in_ports: Vec<String>,
    pub out_ports: Vec<String>,
    pub active_in_port: Option<String>,
    pub active_out_port: Option<String>,
    pub last_error: Option<String>,
    conn_in: Option<MidiInputConnection<()>>,
    conn_out: Option<MidiOutputConnection>,
    tx: mpsc::Sender<IncomingMidiMsg>,
    rx: mpsc::Receiver<IncomingMidiMsg>,
    ui_waker: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for MidiEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiEngine {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let mut engine = Self {
            in_ports: Vec::new(),
            out_ports: Vec::new(),
            active_in_port: None,
            active_out_port: None,
            last_error: None,
            conn_in: None,
            conn_out: None,
            tx,
            rx,
            ui_waker: None,
        };
        engine.refresh_ports();
        engine
    }

    pub fn set_ui_waker(&mut self, waker: Arc<dyn Fn() + Send + Sync>) {
        self.ui_waker = Some(waker);
    }

    pub fn refresh_ports(&mut self) {
        self.in_ports.clear();
        self.out_ports.clear();
        if let Ok(midi_in) = MidiInput::new("escenadmx-scan-in") {
            for p in midi_in.ports() {
                if let Ok(name) = midi_in.port_name(&p) {
                    self.in_ports.push(name);
                }
            }
        }
        if let Ok(midi_out) = MidiOutput::new("escenadmx-scan-out") {
            for p in midi_out.ports() {
                if let Ok(name) = midi_out.port_name(&p) {
                    self.out_ports.push(name);
                }
            }
        }
    }

    pub fn is_input_connected(&self) -> bool {
        self.conn_in.is_some()
    }

    pub fn is_output_connected(&self) -> bool {
        self.conn_out.is_some()
    }

    pub fn disconnect_input(&mut self) {
        self.conn_in = None;
        self.active_in_port = None;
    }

    pub fn disconnect_output(&mut self) {
        self.conn_out = None;
        self.active_out_port = None;
    }

    pub fn connect_input(&mut self, target_port_name: &str) -> Result<(), String> {
        self.disconnect_input();
        let midi_in = MidiInput::new("escenadmx-midi-in")
            .map_err(|e| format!("No se pudo iniciar entrada MIDI: {e}"))?;
        let ports = midi_in.ports();
        let found = ports.into_iter().find(|p| {
            midi_in
                .port_name(p)
                .map(|n| n == target_port_name)
                .unwrap_or(false)
        });
        let Some(port) = found else {
            let msg = format!("Puerto MIDI de entrada no encontrado: {target_port_name}");
            self.last_error = Some(msg.clone());
            return Err(msg);
        };
        let tx = self.tx.clone();
        let waker = self.ui_waker.clone();
        let conn = midi_in
            .connect(
                &port,
                "escenadmx-in-conn",
                move |_stamp, bytes, _| {
                    if let Some(msg) = parse_raw_midi(bytes) {
                        let _ = tx.send(msg);
                        if let Some(ref wake) = waker {
                            wake();
                        }
                    }
                },
                (),
            )
            .map_err(|e| {
                let msg = format!("Error conectando entrada '{target_port_name}': {e}");
                self.last_error = Some(msg.clone());
                msg
            })?;
        self.conn_in = Some(conn);
        self.active_in_port = Some(target_port_name.to_string());
        self.last_error = None;
        Ok(())
    }

    pub fn connect_output(&mut self, target_port_name: &str) -> Result<(), String> {
        self.disconnect_output();
        let midi_out = MidiOutput::new("escenadmx-midi-out")
            .map_err(|e| format!("No se pudo iniciar salida MIDI: {e}"))?;
        let ports = midi_out.ports();
        let found = ports.into_iter().find(|p| {
            midi_out
                .port_name(p)
                .map(|n| n == target_port_name)
                .unwrap_or(false)
        });
        let Some(port) = found else {
            let msg = format!("Puerto MIDI de salida no encontrado: {target_port_name}");
            self.last_error = Some(msg.clone());
            return Err(msg);
        };
        let conn = midi_out.connect(&port, "escenadmx-out-conn").map_err(|e| {
            let msg = format!("Error conectando salida '{target_port_name}': {e}");
            self.last_error = Some(msg.clone());
            msg
        })?;
        self.conn_out = Some(conn);
        self.active_out_port = Some(target_port_name.to_string());
        self.last_error = None;
        Ok(())
    }

    pub fn drain_events(&self) -> Vec<IncomingMidiMsg> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn send_bytes(&mut self, bytes: &[u8]) -> Result<(), String> {
        let Some(ref mut conn) = self.conn_out else {
            return Err("No hay puerto MIDI de salida conectado.".to_string());
        };
        conn.send(bytes)
            .map_err(|e| format!("Error enviando MIDI: {e}"))
    }

    pub fn send_feedback(&mut self, channel: u8, msg_kind: MidiMsgKind, number: u8, value: u8) {
        let ch = channel & 0x0F;
        let bytes = match msg_kind {
            MidiMsgKind::Note => [0x90 | ch, number & 0x7F, value & 0x7F],
            MidiMsgKind::Cc => [0xB0 | ch, number & 0x7F, value & 0x7F],
            MidiMsgKind::PitchBend => [0xE0 | ch, 0, value & 0x7F],
        };
        let _ = self.send_bytes(&bytes);
    }

    /// Tries to find a connected port name containing `hint` (case-insensitive).
    pub fn find_port_by_hint(ports: &[String], hint: &str) -> Option<String> {
        let needle = hint.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        ports
            .iter()
            .find(|p| p.to_lowercase().contains(&needle))
            .cloned()
    }
}
