//! Module scan: talks to each control module (engine, transmission, ABS/ESP,
//! airbag, body, steering, cluster, camera...) directly over CAN with UDS
//! (ISO 14229) and KWP2000 (ISO 14230 on CAN), reads its own fault codes and
//! can clear them.
//!
//! Standard OBD-II (modes 03/07/0A) only sees emissions-related codes from the
//! engine and transmission. Brake, stability, airbag and body faults live in
//! the modules themselves, at addresses that differ per manufacturer, so the
//! scan tries the known address pairs and keeps the ones that answer.
//!
//! Only CAN vehicles (protocols 6 to 9, all cars sold since about 2008) can be
//! scanned this way through an ELM327.

use crate::{diagnostics::TroubleCode, Error, OBD};
use serde::Serialize;

/// A module address pair: request ID and response ID.
struct Target {
    tx: &'static str,
    rx: &'static str,
    system: &'static str,
}

const fn t(tx: &'static str, rx: &'static str, system: &'static str) -> Target {
    Target { tx, rx, system }
}

/// 11 bit CAN addresses (ISO 15765-4 standard ones first, then the common
/// manufacturer ones).
const TARGETS_11BIT: &[Target] = &[
    t("7E0", "7E8", "Engine (ECM / PCM)"),
    t("7E1", "7E9", "Transmission (TCM)"),
    t("7E2", "7EA", "Transmission / hybrid control"),
    t("7E3", "7EB", "Hybrid / EV control"),
    t("7E4", "7EC", "Battery management"),
    t("7E5", "7ED", "Drivetrain / 4WD"),
    t("7E6", "7EE", "Auxiliary emissions module"),
    t("7E7", "7EF", "Auxiliary emissions module"),
    t("760", "768", "ABS / ESP (Ford, Mazda, Volvo)"),
    t("7B0", "7B8", "ABS / VSC / ESP (Toyota, Lexus)"),
    t("713", "77D", "ABS / ESP brakes (VW, Audi, Skoda, Seat)"),
    t("7D1", "7D9", "ABS / ESC (Hyundai, Kia)"),
    t("740", "760", "ABS / VDC (Nissan, Renault)"),
    t("241", "641", "EBCM ABS / ESC (GM, Opel, Chevrolet)"),
    t("737", "73F", "Airbag / restraints (Ford, Mazda)"),
    t("715", "77F", "Airbag (VW, Audi, Skoda, Seat)"),
    t("7B6", "7BE", "Airbag (Toyota, Lexus)"),
    t("7D2", "7DA", "Airbag (Hyundai, Kia)"),
    t("726", "72E", "Body control (Ford, Mazda)"),
    t("70E", "778", "Central electrics / BCM (VW group)"),
    t("730", "738", "Power steering (Ford, Mazda)"),
    t("712", "77C", "Steering assist (VW group)"),
    t("7D4", "7DC", "Power steering MDPS (Hyundai, Kia)"),
    t("7A1", "7A9", "Power steering (Toyota, Lexus)"),
    t("720", "728", "Instrument cluster (Ford, Mazda)"),
    t("714", "77E", "Instrument cluster (VW group)"),
    t("7C0", "7C8", "Instrument cluster (Toyota, Lexus)"),
    t("706", "70E", "Front camera / IPMA (Ford, Mazda)"),
    t("764", "76C", "Adaptive cruise radar (Ford, Mazda)"),
    t("7C4", "7CC", "Front camera / lane assist (Hyundai, Kia)"),
    t("710", "77A", "Gateway (VW group)"),
];

/// 29 bit CAN target addresses (normal fixed addressing, tester F1).
const TARGETS_29BIT: &[(&str, &str)] = &[
    ("10", "Engine (ECM / PCM)"),
    ("11", "Engine, second controller"),
    ("17", "Fuel / emissions module"),
    ("18", "Transmission (TCM)"),
    ("19", "Transmission, second controller"),
    ("28", "ABS / ESP brakes"),
    ("29", "Stability / brake assist"),
    ("30", "Steering"),
    ("40", "Body control"),
    ("58", "Airbag / restraints"),
    ("60", "Instrument cluster"),
    ("A5", "Front camera / driver assist"),
];

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleCode {
    /// e.g. `C0035`
    pub code: String,
    /// UDS failure type byte as hex, e.g. `1C` (empty for KWP codes).
    pub failure_type: String,
    pub description: String,
    /// Failing right now.
    pub active: bool,
    pub pending: bool,
    /// Confirmed and stored in memory.
    pub stored: bool,
    /// The module asks for the warning light.
    pub warning_light: bool,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleReport {
    pub tx: String,
    pub rx: String,
    pub bits29: bool,
    pub system: String,
    /// The name the module gives itself (UDS DID F197), if it does.
    pub ecu_name: String,
    /// `UDS` or `KWP2000`, or empty if the module answered but would not
    /// give its codes.
    pub service: String,
    pub codes: Vec<ModuleCode>,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleScan {
    pub supported: bool,
    pub message: String,
    pub modules: Vec<ModuleReport>,
}

fn status_text(status: u8) -> String {
    let mut parts = Vec::new();
    if status & 0x01 != 0 {
        parts.push("active");
    }
    if status & 0x04 != 0 {
        parts.push("pending");
    }
    if status & 0x08 != 0 {
        parts.push("stored");
    }
    if status & 0x80 != 0 {
        parts.push("warning light on");
    }
    if parts.is_empty() {
        parts.push("history");
    }
    parts.join(", ")
}

/// The ECU payloads (ISO-TP framing removed) in a raw ELM327 reply.
fn payloads(raw: &str) -> Vec<Vec<u8>> {
    crate::diagnostics::reassemble_iso_tp(raw)
        .into_iter()
        .map(|(_, bytes, _)| bytes)
        .filter(|bytes| !bytes.is_empty())
        .collect()
}

/// The positive reply to `service` in a raw reply, skipping "response
/// pending" (7F xx 78) messages.
fn positive(raw: &str, service: u8) -> Option<Vec<u8>> {
    payloads(raw)
        .into_iter()
        .find(|p| p.first() == Some(&(service + 0x40)))
}

/// The negative response code for `service`, if the module refused it.
fn negative(raw: &str, service: u8) -> Option<u8> {
    payloads(raw).into_iter().find_map(|p| {
        if p.len() >= 3 && p[0] == 0x7F && p[1] == service && p[2] != 0x78 {
            Some(p[2])
        } else {
            None
        }
    })
}

fn answered(raw: &str) -> bool {
    !payloads(raw).is_empty()
}

fn decode_uds_dtcs(payload: &[u8]) -> Vec<ModuleCode> {
    // 59 02 <availability mask> then 4 bytes per code: 3 DTC bytes + status
    payload
        .get(3..)
        .unwrap_or_default()
        .chunks_exact(4)
        .filter_map(|record| {
            let status = record[3];
            if status & 0x8D == 0 {
                return None; // nothing currently relevant (tests not failed)
            }
            let base = TroubleCode::from_bytes(record[0], record[1], false)?;
            Some(ModuleCode {
                code: base.dtc,
                failure_type: format!("{:02X}", record[2]),
                description: if base.description == "none" {
                    String::new()
                } else {
                    base.description
                },
                active: status & 0x01 != 0,
                pending: status & 0x04 != 0,
                stored: status & 0x08 != 0,
                warning_light: status & 0x80 != 0,
                status: status_text(status),
            })
        })
        .collect()
}

fn decode_kwp_dtcs(payload: &[u8]) -> Vec<ModuleCode> {
    // 58 <count> then 3 bytes per code: 2 DTC bytes + status
    payload
        .get(2..)
        .unwrap_or_default()
        .chunks_exact(3)
        .filter_map(|record| {
            let base = TroubleCode::from_bytes(record[0], record[1], false)?;
            let status = record[2];
            let active = status & 0x20 != 0 || status & 0x01 != 0;
            Some(ModuleCode {
                code: base.dtc,
                failure_type: String::new(),
                description: if base.description == "none" {
                    String::new()
                } else {
                    base.description
                },
                active,
                pending: false,
                stored: true,
                warning_light: status & 0x80 != 0,
                status: if active { "active, stored" } else { "stored" }.into(),
            })
        })
        .collect()
}

impl OBD {
    /// Points the adapter at one module, flow control included, so
    /// multi-frame replies from manufacturer addresses come through.
    fn address_module(&mut self, tx: &str, rx: &str, bits29: bool) -> Result<(), Error> {
        let commands: Vec<String> = if bits29 {
            vec![
                "ATCP18".into(),
                format!("ATSHDA{tx}F1"),
                format!("ATCRA18DAF1{tx}"),
                format!("ATFCSH18DA{tx}F1"),
                "ATFCSD300000".into(),
                "ATFCSM1".into(),
            ]
        } else {
            vec![
                format!("ATSH{tx}"),
                format!("ATCRA{rx}"),
                format!("ATFCSH{tx}"),
                "ATFCSD300000".into(),
                "ATFCSM1".into(),
            ]
        };
        for command in commands {
            self.raw_request(&command)?;
        }
        Ok(())
    }

    /// Puts the adapter back to talking to every ECU (OBD-II broadcast).
    fn restore_broadcast(&mut self) {
        let commands: &[&str] = if self.is_can_29bit() {
            &["ATCRA", "ATFCSM0", "ATCP18", "ATSHDB33F1"]
        } else {
            &["ATCRA", "ATFCSM0", "ATSH7DF"]
        };
        for command in commands {
            let _ = self.raw_request(command);
        }
    }

    /// Reads the codes of the addressed module. `None` if nothing answered.
    fn read_module(&mut self, report: &mut ModuleReport) -> Option<()> {
        let mut raw = self.raw_request("1902FF").ok()?;
        if !answered(&raw) {
            // Nothing at this address.
            return None;
        }

        // Some modules want an extended diagnostic session, or a narrower
        // status mask, before they hand over their codes.
        if positive(&raw, 0x19).is_none() {
            if let Some(nrc) = negative(&raw, 0x19) {
                if matches!(nrc, 0x11 | 0x7F | 0x22 | 0x33) {
                    let _ = self.raw_request("1003");
                    raw = self.raw_request("1902FF").unwrap_or_default();
                }
                if positive(&raw, 0x19).is_none() {
                    for mask in ["AF", "0D", "08"] {
                        raw = self.raw_request(&format!("1902{mask}")).unwrap_or_default();
                        if positive(&raw, 0x19).is_some() {
                            break;
                        }
                    }
                }
            }
        }

        if let Some(payload) = positive(&raw, 0x19) {
            report.service = "UDS".into();
            report.codes = decode_uds_dtcs(&payload);
        } else {
            // KWP2000 on CAN: read DTC by status, all groups.
            let raw = self.raw_request("1800FF00").unwrap_or_default();
            if let Some(payload) = positive(&raw, 0x18) {
                report.service = "KWP2000".into();
                report.codes = decode_kwp_dtcs(&payload);
            } else {
                report.note =
                    "The module answers but would not hand over its codes to a generic tool."
                        .into();
            }
        }

        // The module's own name, if it shares it.
        if let Ok(raw) = self.raw_request("22F197") {
            if let Some(p) = positive(&raw, 0x22) {
                let name: String = p
                    .get(3..)
                    .unwrap_or_default()
                    .iter()
                    .filter(|b| b.is_ascii_graphic() || **b == b' ')
                    .map(|b| *b as char)
                    .collect();
                report.ecu_name = name.trim().to_string();
            }
        }

        // Back to the default session.
        let _ = self.raw_request("1001");
        Some(())
    }

    /// Scans every known module address and reads each module's codes.
    /// `progress(done, total, system)` is called before each address.
    pub fn scan_modules(&mut self, mut progress: impl FnMut(usize, usize, &str)) -> ModuleScan {
        if !self.is_can() {
            if let Some(p) = self.detected_protocol() {
                self.protocol = p;
            }
        }
        if !self.is_can() {
            return ModuleScan {
                supported: false,
                message: "This vehicle does not use CAN, so its modules can only be read through standard OBD-II. Use the Trouble Codes screen.".into(),
                modules: Vec::new(),
            };
        }

        let bits29 = self.is_can_29bit();
        let targets: Vec<(String, String, String)> = if bits29 {
            TARGETS_29BIT
                .iter()
                .map(|(addr, system)| (addr.to_string(), format!("18DAF1{addr}"), system.to_string()))
                .collect()
        } else {
            TARGETS_11BIT
                .iter()
                .map(|t| (t.tx.to_string(), t.rx.to_string(), t.system.to_string()))
                .collect()
        };

        let total = targets.len();
        let mut modules = Vec::new();
        for (i, (tx, rx, system)) in targets.into_iter().enumerate() {
            progress(i, total, &system);
            if !self.is_connected() {
                break;
            }
            if self.address_module(&tx, &rx, bits29).is_err() {
                continue;
            }
            let mut report = ModuleReport {
                tx: tx.clone(),
                rx: rx.clone(),
                bits29,
                system,
                ..Default::default()
            };
            if self.read_module(&mut report).is_some() {
                modules.push(report);
            }
        }
        progress(total, total, "done");
        self.restore_broadcast();

        let count: usize = modules.iter().map(|m| m.codes.len()).sum();
        ModuleScan {
            supported: true,
            message: format!(
                "{} module{} answered, {} code{} found.",
                modules.len(),
                if modules.len() == 1 { "" } else { "s" },
                count,
                if count == 1 { "" } else { "s" }
            ),
            modules,
        }
    }

    /// Clears the fault memory of one module.
    pub fn clear_module_codes(&mut self, tx: &str, rx: &str, bits29: bool) -> Result<(), Error> {
        let result = (|| {
            self.address_module(tx, rx, bits29)?;
            let mut raw = self.raw_request("14FFFFFF")?;
            if positive(&raw, 0x14).is_some() {
                return Ok(());
            }
            if negative(&raw, 0x14).is_some() {
                let _ = self.raw_request("1003");
                raw = self.raw_request("14FFFFFF")?;
                if positive(&raw, 0x14).is_some() {
                    return Ok(());
                }
            }
            // KWP2000: clear all groups.
            let raw2 = self.raw_request("14FF00")?;
            if positive(&raw2, 0x14).is_some() {
                return Ok(());
            }
            let nrc = negative(&raw, 0x14).or(negative(&raw2, 0x14));
            Err(Error::Other(match nrc {
                Some(0x22) => "the module refused: conditions not correct (engine running or vehicle moving?)".into(),
                Some(0x33) => "the module refused: security access required".into(),
                Some(code) => format!("the module refused (code {code:02X})"),
                None => "the module did not answer".into(),
            }))
        })();
        let _ = self.raw_request("1001");
        self.restore_broadcast();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_uds_dtc_records() {
        // 59 02 FF | C0035-1C active+stored | U0100-00 stored
        let payload = [0x59, 0x02, 0xFF, 0x40, 0x35, 0x1C, 0x09, 0xC1, 0x00, 0x00, 0x08];
        let codes = decode_uds_dtcs(&payload);
        assert_eq!(codes.len(), 2);
        assert_eq!(codes[0].code, "C0035");
        assert_eq!(codes[0].failure_type, "1C");
        assert!(codes[0].active && codes[0].stored);
        assert_eq!(codes[1].code, "U0100");
    }

    #[test]
    fn finds_positive_reply_in_multiframe_text() {
        let raw = "77D 10 0B 59 02 FF 40 35 1C\r77D 21 09 C1 00 00 08 AA AA\r";
        let p = positive(raw, 0x19).unwrap();
        assert_eq!(p.len(), 11);
    }

    #[test]
    fn negative_reply_code() {
        assert_eq!(negative("7E9 03 7F 19 11\r", 0x19), Some(0x11));
        assert_eq!(negative("7E9 03 7F 19 78\r", 0x19), None);
    }
}
