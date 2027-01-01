//! Analyzer interfacing: the bridge between instruments and Galen.
//!
//! Supported inbound formats, all feeding the same `record_result` gate
//! (mapping, unit conversion, flags, holds, human validation):
//! - ASTM E1381/E1394 (CLSI LIS01/LIS02) records: H/P/O/R/L, pipe-delimited,
//!   with or without STX/ETX framing and checksums. This is the dialect
//!   family spoken by Roche cobas, Mindray BS/BC, Beckman AU/DxH, Sysmex,
//!   Abbott and most other analyzers over serial or TCP.
//! - HL7 v2 ORU^R01 (MLLP framing optional): MSH/PID/OBR/OBX.
//! - CSV file-drop: accession,code,value,unit[,analyzer] per line.
//!
//! Galen also ships a simulator so a lab can prove the whole chain with
//! synthetic data before any patient sample touches it.

use crate::model::State;

#[derive(Debug, Clone)]
pub struct InboundResult {
    pub accession: String,
    pub analyzer_code: String,
    pub value: String,
    pub unit: String,
    pub analyzer: String,
}

#[derive(Debug, Default)]
pub struct IngestReport {
    pub accepted: Vec<i64>,
    pub errors: Vec<String>,
}

impl IngestReport {
    pub fn summary(&self) -> String {
        format!(
            "{} result(s) accepted, {} error(s){}",
            self.accepted.len(),
            self.errors.len(),
            if self.errors.is_empty() {
                String::new()
            } else {
                format!(": {}", self.errors.join("; "))
            }
        )
    }
}

/// Strip ASTM E1381 framing: ENQ/ACK/NAK/EOT control bytes, STX..ETX/ETB
/// frames with frame numbers and two-hex-digit checksums. Returns the
/// record text. Checksum mismatches are reported, not silently accepted.
pub fn unframe_astm(raw: &str) -> Result<String, String> {
    let mut out = String::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            0x05 | 0x06 | 0x15 | 0x04 => i += 1, // ENQ ACK NAK EOT
            0x02 => {
                // STX <frame-no> <text> ETX|ETB <checksum2> CR LF
                let start = i + 1;
                let mut j = start;
                while j < bytes.len() && bytes[j] != 0x03 && bytes[j] != 0x17 {
                    j += 1;
                }
                if j >= bytes.len() {
                    return Err("unterminated ASTM frame".into());
                }
                let frame = &raw[start..j];
                // Verify checksum if present: sum of frame-no..ETX inclusive mod 256.
                if j + 2 < bytes.len() {
                    let given = &raw[j + 1..j + 3];
                    if given.chars().all(|c| c.is_ascii_hexdigit()) {
                        let sum: u32 = raw[start..=j].bytes().map(|b| b as u32).sum::<u32>() % 256;
                        let expect = format!("{sum:02X}");
                        if !given.eq_ignore_ascii_case(&expect) {
                            return Err(format!(
                                "ASTM checksum mismatch: got {given}, expected {expect}"
                            ));
                        }
                    }
                }
                // Drop the leading frame-number digit.
                let text = if frame.len() > 1 && frame.as_bytes()[0].is_ascii_digit() {
                    &frame[1..]
                } else {
                    frame
                };
                out.push_str(text);
                if !text.ends_with('\n') {
                    out.push('\n');
                }
                i = j + 1;
                // Consume the two checksum hex digits, then CR LF.
                if i + 1 < bytes.len()
                    && (bytes[i] as char).is_ascii_hexdigit()
                    && (bytes[i + 1] as char).is_ascii_hexdigit()
                {
                    i += 2;
                }
                while i < bytes.len() && matches!(bytes[i], b'\r' | b'\n') {
                    i += 1;
                }
            }
            _ => {
                // Unframed record text.
                let start = i;
                while i < bytes.len() && !matches!(bytes[i], 0x02 | 0x05 | 0x06 | 0x15 | 0x04) {
                    i += 1;
                }
                out.push_str(&raw[start..i]);
            }
        }
    }
    Ok(out)
}

/// Frame one ASTM record with STX, frame number, ETX, checksum, CR LF.
pub fn frame_astm(frame_no: u8, record: &str) -> String {
    let body = format!("{}{}\u{0003}", frame_no % 8, record);
    let sum: u32 = body.bytes().map(|b| b as u32).sum::<u32>() % 256;
    format!("\u{0002}{body}{sum:02X}\r\n")
}

/// Parse ASTM E1394 records into inbound results.
/// R record: R|seq|^^^CODE|value|unit|...  (universal test ID in field 3,
/// components separated by ^; code is the last non-empty component, which
/// covers both ^^^GLU and GLU^Glucose dialects)
/// O record: O|seq|accession|...  (specimen ID field 3; some dialects put
/// it in field 2 — both are checked, accession-shaped value wins)
/// H record field 5-ish carries sender/analyzer name in many dialects.
pub fn parse_astm(raw: &str) -> Result<Vec<InboundResult>, String> {
    let text = unframe_astm(raw)?;
    let mut accession = String::new();
    let mut analyzer = String::new();
    let mut results = vec![];
    for line in text.split(['\r', '\n']) {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('|').collect();
        match f[0] {
            "H" => {
                // Sender name is commonly field 5 (index 4) or contains the
                // instrument name in a component.
                if f.len() > 4 && !f[4].is_empty() {
                    analyzer = f[4].split('^').next().unwrap_or("").trim().to_string();
                }
            }
            "O" => {
                for cand in [f.get(2), f.get(3), f.get(1)].into_iter().flatten() {
                    let c = cand.split('^').next().unwrap_or("").trim();
                    if !c.is_empty() && c.chars().any(|ch| ch.is_ascii_digit()) {
                        accession = c.to_string();
                        break;
                    }
                }
            }
            "R" => {
                if f.len() < 4 {
                    continue;
                }
                let code = f[2]
                    .split('^')
                    .filter(|c| !c.trim().is_empty())
                    .last()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let value = f[3].trim().to_string();
                let unit = f.get(4).map(|u| u.trim().to_string()).unwrap_or_default();
                if !code.is_empty() {
                    results.push(InboundResult {
                        accession: accession.clone(),
                        analyzer_code: code,
                        value,
                        unit,
                        analyzer: analyzer.clone(),
                    });
                }
            }
            _ => {}
        }
    }
    if results.is_empty() {
        return Err("no R records found in ASTM message".into());
    }
    Ok(results)
}

/// Parse HL7 v2 ORU^R01. OBR-3 filler order number (or OBR-2) is the
/// accession; OBX-3 is the test code (first component), OBX-5 value,
/// OBX-6 units. MLLP framing (VT ... FS CR) is stripped.
pub fn parse_hl7(raw: &str) -> Result<Vec<InboundResult>, String> {
    let text = raw
        .trim_start_matches('\u{000b}')
        .trim_end_matches(['\u{001c}', '\r', '\n']);
    let mut accession = String::new();
    let mut analyzer = String::new();
    let mut results = vec![];
    for line in text.split(['\r', '\n']) {
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('|').collect();
        match f[0] {
            "MSH" => {
                // MSH-3 sending application (index 2 after MSH-1 separator).
                if f.len() > 2 {
                    analyzer = f[2].trim().to_string();
                }
            }
            "OBR" => {
                for idx in [3usize, 2] {
                    if let Some(v) = f.get(idx) {
                        let c = v.split('^').next().unwrap_or("").trim();
                        if !c.is_empty() {
                            accession = c.to_string();
                            break;
                        }
                    }
                }
            }
            "OBX" => {
                if f.len() < 6 {
                    continue;
                }
                let code = f[3].split('^').next().unwrap_or("").trim().to_string();
                let value = f[5].trim().to_string();
                let unit = f
                    .get(6)
                    .map(|u| u.split('^').next().unwrap_or("").trim().to_string())
                    .unwrap_or_default();
                if !code.is_empty() {
                    results.push(InboundResult {
                        accession: accession.clone(),
                        analyzer_code: code,
                        value,
                        unit,
                        analyzer: analyzer.clone(),
                    });
                }
            }
            _ => {}
        }
    }
    if results.is_empty() {
        return Err("no OBX segments found in HL7 message".into());
    }
    Ok(results)
}

/// CSV file-drop: accession,code,value,unit[,analyzer] — header optional.
pub fn parse_csv(raw: &str) -> Result<Vec<InboundResult>, String> {
    let mut results = vec![];
    for (n, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if n == 0 && f[0].eq_ignore_ascii_case("accession") {
            continue;
        }
        if f.len() < 3 {
            return Err(format!("CSV line {} has fewer than 3 fields", n + 1));
        }
        results.push(InboundResult {
            accession: f[0].into(),
            analyzer_code: f[1].into(),
            value: f[2].into(),
            unit: f.get(3).map(|s| s.to_string()).unwrap_or_default(),
            analyzer: f.get(4).map(|s| s.to_string()).unwrap_or_default(),
        });
    }
    if results.is_empty() {
        return Err("no rows in CSV".into());
    }
    Ok(results)
}

pub fn detect_and_parse(raw: &str) -> Result<(&'static str, Vec<InboundResult>), String> {
    let trimmed = raw.trim_start_matches(['\u{000b}', '\u{0005}', '\u{0002}', ' ', '\r', '\n']);
    if trimmed.starts_with("MSH") {
        Ok(("HL7", parse_hl7(raw)?))
    } else if trimmed.starts_with("H|") || trimmed.starts_with("H\\") || raw.contains("\nR|") || raw.contains("\rR|") {
        Ok(("ASTM", parse_astm(raw)?))
    } else {
        Ok(("CSV", parse_csv(raw)?))
    }
}

/// Ingest parsed results into the state through the validation gate.
pub fn ingest(
    st: &mut State,
    actor: &str,
    source: &str,
    raw: &str,
    items: Vec<InboundResult>,
) -> IngestReport {
    let mut report = IngestReport::default();
    for item in items {
        match st.record_result(
            actor,
            &item.accession,
            &item.analyzer_code,
            &item.value,
            &item.unit,
            if item.analyzer.is_empty() { "analyzer" } else { &item.analyzer },
            source,
            raw,
        ) {
            Ok(id) => report.accepted.push(id),
            Err(e) => report.errors.push(e),
        }
    }
    report
}

pub fn ingest_raw(st: &mut State, actor: &str, raw: &str) -> IngestReport {
    let report = match detect_and_parse(raw) {
        Ok((source, items)) => {
            let r = ingest(st, actor, source, raw, items);
            st.log_message("Inbound", source, &r.summary(), raw);
            r
        }
        Err(e) => {
            st.log_message("Inbound", "UNKNOWN", &format!("parse error: {e}"), raw);
            IngestReport {
                accepted: vec![],
                errors: vec![e],
            }
        }
    };
    report
}

/// Build a synthetic ASTM message for an order, as a biochemistry analyzer
/// would send it. Values are mid-reference-range with small deterministic
/// variation. Clearly a simulator: source is recorded as SIMULATOR.
pub fn simulate_astm(st: &State, order_id: i64) -> Result<String, String> {
    let order = st.order(order_id).ok_or("unknown order")?;
    let patient = st.patient(order.patient_id);
    let mut msg = String::new();
    msg.push_str("\u{0005}"); // ENQ
    let mut frame = 1u8;
    let mut push = |msg: &mut String, rec: &str| {
        msg.push_str(&frame_astm(frame, rec));
        frame += 1;
    };
    push(
        &mut msg,
        "H|\\^&|||GALEN-SIMULATOR|||||LIS||P|1|20270102000000",
    );
    push(
        &mut msg,
        &format!(
            "P|1||{}||{}",
            patient.map(|p| p.mrn.as_str()).unwrap_or(""),
            patient.map(|p| p.name.replace(' ', "^")).unwrap_or_default()
        ),
    );
    push(&mut msg, &format!("O|1|{}||^^^ALL|R", order.accession));
    for (i, code) in order.test_codes.iter().enumerate() {
        if let Some(t) = st.test(code) {
            // Qualitative/text/culture tests simulate as text, never as an
            // invented numeric mid-range value.
            let value = if t.result_type == "numeric" && t.ref_high > t.ref_low {
                let mid = (t.ref_low + t.ref_high) / 2.0;
                let wobble = 1.0 + ((order.id + i as i64) % 5 - 2) as f64 * 0.02;
                format!("{:.*}", t.decimals as usize, mid * wobble)
            } else if t.result_type == "qualitative" {
                "Negative".to_string()
            } else if t.result_type == "culture" {
                "No growth to date (simulated)".to_string()
            } else {
                "Simulated text result".to_string()
            };
            push(
                &mut msg,
                &format!(
                    "R|{}|^^^{}|{}|{}|{}-{}|N||F",
                    i + 1,
                    t.analyzer_codes.first().cloned().unwrap_or_else(|| t.code.clone()),
                    value,
                    t.unit,
                    t.ref_low,
                    t.ref_high
                ),
            );
        }
    }
    push(&mut msg, "L|1|N");
    msg.push('\u{0004}'); // EOT
    Ok(msg)
}

/// HL7 ACK for an inbound ORU (AA = application accept).
pub fn hl7_ack(control_id: &str) -> String {
    format!(
        "\u{000b}MSH|^~\\&|GALEN|LIS|ANALYZER|LAB|20270102000000||ACK^R01|{control_id}|P|2.5.1\rMSA|AA|{control_id}\r\u{001c}\r"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::State;

    fn state_with_order() -> (State, String) {
        let mut st = State::new_seeded();
        let p = st.add_patient("admin", "Sim Patient", "1990-05-05", "M", "", "", "", "");
        let d = st.add_doctor("admin", "Dr Sim", "1", "", "", "");
        let oid = st
            .add_order("admin", p, d, vec!["GLU".into(), "K".into(), "CREA".into()], "Routine", "")
            .unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        (st, acc)
    }

    #[test]
    fn astm_unframed() {
        let (mut st, acc) = state_with_order();
        let raw = format!(
            "H|\\^&|||Mindray BS-480|||||LIS||P|1\nP|1||MRN1||Sim^Patient\nO|1|{acc}||^^^ALL|R\nR|1|^^^GLUC|5.4|mmol/L|3.9-5.5|N||F\nR|2|^^^K+|4.2|mmol/L|3.5-5.1|N||F\nL|1|N\n"
        );
        let report = ingest_raw(&mut st, "analyzer", &raw);
        assert_eq!(report.accepted.len(), 2, "{}", report.summary());
        assert!(report.errors.is_empty(), "{}", report.summary());
        assert_eq!(st.results[0].analyzer, "Mindray BS-480");
    }

    #[test]
    fn astm_framed_checksum() {
        let rec = "R|1|^^^GLU|5.0|mmol/L";
        let framed = frame_astm(1, rec);
        let text = unframe_astm(&framed).unwrap();
        assert!(text.contains("R|1|^^^GLU|5.0|mmol/L"), "got {text:?}");
        // Corrupt the checksum.
        let mut bad = framed.clone();
        bad.replace_range(bad.len() - 4..bad.len() - 2, "00");
        if framed[framed.len() - 4..framed.len() - 2] != *"00" {
            assert!(unframe_astm(&bad).is_err());
        }
    }

    #[test]
    fn simulator_roundtrip() {
        let (mut st, _acc) = state_with_order();
        let oid = st.orders[0].id;
        let msg = simulate_astm(&st, oid).unwrap();
        let report = ingest(&mut st, "simulator", "SIMULATOR", &msg, parse_astm(&msg).unwrap());
        assert_eq!(report.accepted.len(), 3, "{}", report.summary());
        assert!(st.results.iter().all(|r| r.source == "SIMULATOR"));
    }

    #[test]
    fn hl7_oru() {
        let (mut st, acc) = state_with_order();
        let raw = format!(
            "\u{000b}MSH|^~\\&|cobas|LIS|GALEN|LAB|20270102||ORU^R01|MSG1|P|2.5.1\rPID|1||MRN1||Sim^Patient\rOBR|1||{acc}|LAB\rOBX|1|NM|GLU^Glucose|1|108|mg/dL|70-99|H|||F\rOBX|2|NM|K^Potassium|1|4.4|mmol/L|3.5-5.1|N|||F\r\u{001c}\r"
        );
        let report = ingest_raw(&mut st, "analyzer", &raw);
        assert_eq!(report.accepted.len(), 2, "{}", report.summary());
        // 108 mg/dL glucose converts to ~6.0 mmol/L, flagged H.
        assert!((st.results[0].value.unwrap() - 5.994).abs() < 0.01);
        assert_eq!(st.results[0].flag, "H");
    }

    #[test]
    fn astm_cr_only_records() {
        // Real analyzers separate ASTM records with CR, not LF.
        let (mut st, acc) = state_with_order();
        let raw = format!(
            "H|\\^&|||Mindray BS-480|||||LIS||P|1\rO|1|{acc}||^^^ALL|R\rR|1|^^^K+|7.4|mmol/L|3.5-5.1|HH||F\rL|1|N\r"
        );
        let report = ingest_raw(&mut st, "analyzer", &raw);
        assert_eq!(report.accepted.len(), 1, "{}", report.summary());
        assert_eq!(st.results[0].flag, "HH");
        assert_eq!(st.results[0].status, crate::model::ResultStatus::Held);
    }

    #[test]
    fn csv_drop() {
        let (mut st, acc) = state_with_order();
        let raw = format!("accession,code,value,unit,analyzer\n{acc},CREAT,72,umol/L,Sysmex\n");
        let report = ingest_raw(&mut st, "file-drop", &raw);
        assert_eq!(report.accepted.len(), 1, "{}", report.summary());
        assert_eq!(st.results[0].test_code, "CREA");
    }

    #[test]
    fn unknown_accession_and_code_are_errors_not_silent() {
        let (mut st, acc) = state_with_order();
        let raw = format!("{acc},NOPE,1,mmol/L\nG000000-9999,GLU,5,mmol/L\n");
        let report = ingest_raw(&mut st, "analyzer", &raw);
        assert_eq!(report.accepted.len(), 0);
        assert_eq!(report.errors.len(), 2);
    }
}

/// Extract accession from an ASTM host-query Q record, if present.
/// Q|1|^ACCESSION||...  (query range in field 3 in most dialects)
pub fn astm_query_accession(raw: &str) -> Option<String> {
    let text = unframe_astm(raw).ok()?;
    for line in text.split(['\r', '\n']) {
        let f: Vec<&str> = line.trim().split('|').collect();
        if f.first() == Some(&"Q") {
            for field in f.iter().skip(1) {
                for comp in field.split('^') {
                    let c = comp.trim();
                    if c.len() >= 6 && c.chars().any(|ch| ch.is_ascii_digit()) && c.contains('-') {
                        return Some(c.to_string());
                    }
                }
            }
            return Some(String::new()); // query for all pending
        }
    }
    None
}

/// Build an ASTM worklist response: H/P/O records for pending tests,
/// framed with checksums, ENQ..EOT. This is the bidirectional half of
/// analyzer interfacing — the instrument asks, Galen tells it what to run,
/// so nobody re-keys orders at the analyzer.
pub fn build_astm_worklist(st: &State, only_accession: Option<&str>) -> String {
    build_astm_worklist_filtered(st, only_accession, None)
}

/// Department-filtered worklist: an analyzer/bench only receives its own
/// department's routed pending tests.
pub fn build_astm_worklist_filtered(
    st: &State,
    only_accession: Option<&str>,
    only_department: Option<&str>,
) -> String {
    let mut msg = String::from("\u{0005}");
    let mut frame = 1u8;
    let mut push = |msg: &mut String, rec: &str| {
        msg.push_str(&frame_astm(frame, rec));
        frame = frame % 8 + 1;
    };
    push(&mut msg, "H|\\^&|||GALEN|||||ANALYZER||P|1");
    let mut seq = 0;
    for (order, missing_all) in st.pending_worklist() {
        let missing: Vec<String> = match only_department {
            Some(dept) => missing_all
                .into_iter()
                .filter(|c| st.test(c).map(|t| t.department == dept).unwrap_or(false))
                .collect(),
            None => missing_all,
        };
        if missing.is_empty() {
            continue;
        }
        if let Some(acc) = only_accession {
            if !acc.is_empty() && !order.accession.eq_ignore_ascii_case(acc) {
                continue;
            }
        }
        seq += 1;
        let patient = st.patient(order.patient_id);
        push(
            &mut msg,
            &format!(
                "P|{seq}||{}||{}",
                patient.map(|p| p.mrn.as_str()).unwrap_or(""),
                patient.map(|p| p.name.replace(' ', "^")).unwrap_or_default()
            ),
        );
        let tests = missing
            .iter()
            .map(|c| {
                let code = st
                    .test(c)
                    .and_then(|t| t.analyzer_codes.first().cloned())
                    .unwrap_or_else(|| c.clone());
                format!("^^^{code}")
            })
            .collect::<Vec<_>>()
            .join("\\");
        push(
            &mut msg,
            &format!(
                "O|{seq}|{}||{}|{}",
                order.accession,
                tests,
                if order.priority == "STAT" { "S" } else { "R" }
            ),
        );
    }
    push(&mut msg, "L|1|N");
    msg.push('\u{0004}');
    msg
}

/// HL7 ORM^O01 order message for one order (outbound to analyzer/EHR).
pub fn build_hl7_orm(st: &State, order_id: i64) -> Result<String, String> {
    let order = st.order(order_id).ok_or("unknown order")?;
    let patient = st.patient(order.patient_id);
    let (y, m, d, hh, mm, ss) = crate::model::civil(crate::model::now_unix());
    let ts = format!("{y:04}{m:02}{d:02}{hh:02}{mm:02}{ss:02}");
    let mut out = format!(
        "MSH|^~\\&|GALEN|{}|ANALYZER|LAB|{ts}||ORM^O01|{}|P|2.5.1\r",
        st.config.lab_name.replace('|', " "),
        order.accession
    );
    if let Some(p) = patient {
        out.push_str(&format!(
            "PID|1||{}||{}||{}|{}\r",
            p.mrn,
            p.name.replace(' ', "^"),
            p.dob.replace('-', ""),
            p.sex
        ));
    }
    out.push_str(&format!("ORC|NW|{}|||||{}^^^^{ts}\r", order.accession, order.priority));
    for (i, code) in order.test_codes.iter().enumerate() {
        if let Some(t) = st.test(code) {
            out.push_str(&format!(
                "OBR|{}||{}|{}^{}^LN\r",
                i + 1,
                order.accession,
                if t.loinc.is_empty() { t.code.as_str() } else { t.loinc.as_str() },
                t.name
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod worklist_tests {
    use super::*;

    #[test]
    fn bidirectional_worklist() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st
            .add_order("a", p, d, vec!["GLU".into(), "K".into()], "STAT", "")
            .unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        // Analyzer asks for this accession.
        let query = format!("H|\\^&|||cobas|||||LIS||P|1\rQ|1|^{acc}||ALL\rL|1|N\r");
        assert_eq!(astm_query_accession(&query).as_deref(), Some(acc.as_str()));
        let worklist = build_astm_worklist(&st, Some(&acc));
        let text = unframe_astm(&worklist).unwrap();
        assert!(text.contains(&acc), "{text}");
        assert!(text.contains("^^^GLUC"), "{text}");
        assert!(text.contains("^^^K+"), "{text}");
        // Once validated, tests leave the worklist.
        let rid = st
            .record_result("an", &acc, "GLU", "5.0", "mmol/L", "cobas", "ASTM", "")
            .unwrap();
        st.validate_result("sci", "scientist", rid).unwrap();
        let text2 = unframe_astm(&build_astm_worklist(&st, Some(&acc))).unwrap();
        assert!(!text2.contains("GLUC"), "{text2}");
        assert!(text2.contains("K+"), "{text2}");
        // HL7 ORM outbound.
        let orm = build_hl7_orm(&st, oid).unwrap();
        assert!(orm.contains("ORM^O01"));
        assert!(orm.contains("1558-6"));
    }
}
