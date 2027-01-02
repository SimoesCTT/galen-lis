//! Galen full laboratory operations: specimens and chain of custody,
//! test panels, instruments, interface message log, reagents, calibration,
//! critical-result call log, histopathology/microbiology/cytology cases,
//! amended results, and export/claims data.
//!
//! This is the full system, not a base: reception through collection,
//! analysis, validation, reporting, billing and audit, for biochemistry,
//! haematology, immunoassay, histopathology, microbiology and cytology
//! workflows. Still workflow software — no diagnosis, no auto-release.

use crate::json::Json;
use crate::model::*;

#[derive(Clone, Debug)]
pub struct Specimen {
    pub id: i64,
    pub order_id: i64,
    pub accession: String,
    pub barcode: String,
    pub specimen_type: String,
    pub container: String,
    pub department: String,
    pub centre_id: i64,
    pub status: String, // Expected / Collected / In transit / Received / In laboratory / Stored / Rejected / Disposed / Lost in transit
    pub location: String,
    pub collected_by: String,
    pub collected_at: i64,
    pub received_by: String,
    pub received_at: i64,
    pub rejection_reason: String,
    pub condition_on_arrival: String,
    pub temperature_on_arrival: String,
    pub parent_id: i64, // aliquot of specimen id, 0 = primary
    pub custody: Vec<String>,
    pub created: i64,
}

#[derive(Clone, Debug)]
pub struct Panel {
    pub code: String,
    pub name: String,
    pub department: String,
    pub test_codes: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Instrument {
    pub id: i64,
    pub name: String,
    pub vendor: String,
    pub model: String,
    pub discipline: String,
    pub department: String,
    pub protocol: String, // ASTM / HL7 / CSV / Serial-TCP bridge
    pub host: String,
    pub port: u16,
    pub status: String, // Active / Maintenance / Offline
    pub last_seen: i64,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct MessageLog {
    pub id: i64,
    pub ts: i64,
    pub direction: String, // Inbound / Outbound
    pub protocol: String,
    pub summary: String,
    pub raw: String,
}

#[derive(Clone, Debug)]
pub struct Reagent {
    pub id: i64,
    pub name: String,
    pub lot: String,
    pub expiry: String,
    pub quantity: f64,
    pub unit: String,
    pub reorder_level: f64,
    pub storage: String,
    pub supplier: String,
}

#[derive(Clone, Debug)]
pub struct Calibration {
    pub id: i64,
    pub instrument: String,
    pub test_code: String,
    pub calibrator_lot: String,
    pub result: String, // Pass / Fail
    pub performed_by: String,
    pub performed_at: i64,
    pub due_date: String,
}

#[derive(Clone, Debug)]
pub struct CriticalCall {
    pub id: i64,
    pub result_id: i64,
    pub accession: String,
    pub test_code: String,
    pub value: String,
    pub called_to: String,
    pub called_by: String,
    pub called_at: i64,
    pub acknowledged_by: String,
    pub status: String, // Pending / Called / Acknowledged
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct LabCase {
    pub id: i64,
    pub accession: String,
    pub patient_id: i64,
    pub doctor_id: i64,
    pub discipline: String, // Histopathology / Microbiology / Cytology
    pub specimen_description: String,
    pub clinical_history: String,
    pub macroscopic: String,
    pub microscopic: String,
    pub culture: String,
    pub sensitivity: String,
    pub report_text: String,
    pub status: String, // Received / In progress / Reported
    pub reported_by: String,
    pub created: i64,
    pub reported_at: i64,
}

#[derive(Clone, Debug, Default)]
pub struct FullData {
    pub specimens: Vec<Specimen>,
    pub panels: Vec<Panel>,
    pub instruments: Vec<Instrument>,
    pub messages: Vec<MessageLog>,
    pub reagents: Vec<Reagent>,
    pub calibrations: Vec<Calibration>,
    pub critical_calls: Vec<CriticalCall>,
    pub cases: Vec<LabCase>,
    pub case_seq: i64,
    pub departments: Vec<crate::departments::Department>,
    pub components: Vec<crate::departments::BloodComponent>,
    pub referrals: Vec<crate::departments::Referral>,
    pub custody: Vec<crate::departments::CustodyRecord>,
    pub centres: Vec<crate::collections::CollectionCentre>,
    pub appointments: Vec<crate::collections::Appointment>,
    pub couriers: Vec<crate::collections::Courier>,
    pub vehicles: Vec<crate::collections::Vehicle>,
    pub runs: Vec<crate::collections::CourierRun>,
    pub bags: Vec<crate::collections::TransportBag>,
    pub incidents: Vec<crate::collections::TransportIncident>,
}

impl FullData {
    pub fn seeded() -> FullData {
        FullData {
            panels: crate::departments::department_panels(),
            instruments: crate::departments::department_instruments(),
            departments: crate::departments::seed_departments(),
            centres: crate::collections::seed_centres(),
            ..Default::default()
        }
    }

    /// Expand panel codes (recursively) into individual test codes.
    pub fn expand_panels(&self, codes: &[String]) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for code in codes {
            match self.panels.iter().find(|p| p.code.eq_ignore_ascii_case(code)) {
                Some(panel) => {
                    for c in self.expand_panels(&panel.test_codes) {
                        if !out.contains(&c) {
                            out.push(c);
                        }
                    }
                }
                None => {
                    let c = code.to_ascii_uppercase();
                    if !out.contains(&c) {
                        out.push(c);
                    }
                }
            }
        }
        out
    }

    pub fn to_json(&self) -> Json {
        let s = |v: &str| Json::s(v);
        let n = |v: i64| Json::Num(v as f64);
        Json::obj(vec![
            ("case_seq", n(self.case_seq)),
            (
                "specimens",
                Json::Arr(
                    self.specimens
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("order_id", n(x.order_id)),
                                ("accession", s(&x.accession)),
                                ("barcode", s(&x.barcode)),
                                ("specimen_type", s(&x.specimen_type)),
                                ("container", s(&x.container)),
                                ("department", s(&x.department)),
                                ("centre_id", n(x.centre_id)),
                                ("status", s(&x.status)),
                                ("location", s(&x.location)),
                                ("collected_by", s(&x.collected_by)),
                                ("collected_at", n(x.collected_at)),
                                ("received_by", s(&x.received_by)),
                                ("received_at", n(x.received_at)),
                                ("rejection_reason", s(&x.rejection_reason)),
                                ("condition_on_arrival", s(&x.condition_on_arrival)),
                                ("temperature_on_arrival", s(&x.temperature_on_arrival)),
                                ("parent_id", n(x.parent_id)),
                                ("custody", Json::Arr(x.custody.iter().map(|c| s(c)).collect())),
                                ("created", n(x.created)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "panels",
                Json::Arr(
                    self.panels
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("code", s(&x.code)),
                                ("name", s(&x.name)),
                                ("department", s(&x.department)),
                                (
                                    "test_codes",
                                    Json::Arr(x.test_codes.iter().map(|c| s(c)).collect()),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "instruments",
                Json::Arr(
                    self.instruments
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("name", s(&x.name)),
                                ("vendor", s(&x.vendor)),
                                ("model", s(&x.model)),
                                ("discipline", s(&x.discipline)),
                                ("department", s(&x.department)),
                                ("protocol", s(&x.protocol)),
                                ("host", s(&x.host)),
                                ("port", n(x.port as i64)),
                                ("status", s(&x.status)),
                                ("last_seen", n(x.last_seen)),
                                ("notes", s(&x.notes)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "messages",
                Json::Arr(
                    self.messages
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("ts", n(x.ts)),
                                ("direction", s(&x.direction)),
                                ("protocol", s(&x.protocol)),
                                ("summary", s(&x.summary)),
                                ("raw", s(&x.raw)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "reagents",
                Json::Arr(
                    self.reagents
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("name", s(&x.name)),
                                ("lot", s(&x.lot)),
                                ("expiry", s(&x.expiry)),
                                ("quantity", Json::Num(x.quantity)),
                                ("unit", s(&x.unit)),
                                ("reorder_level", Json::Num(x.reorder_level)),
                                ("storage", s(&x.storage)),
                                ("supplier", s(&x.supplier)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "calibrations",
                Json::Arr(
                    self.calibrations
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("instrument", s(&x.instrument)),
                                ("test_code", s(&x.test_code)),
                                ("calibrator_lot", s(&x.calibrator_lot)),
                                ("result", s(&x.result)),
                                ("performed_by", s(&x.performed_by)),
                                ("performed_at", n(x.performed_at)),
                                ("due_date", s(&x.due_date)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "critical_calls",
                Json::Arr(
                    self.critical_calls
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("result_id", n(x.result_id)),
                                ("accession", s(&x.accession)),
                                ("test_code", s(&x.test_code)),
                                ("value", s(&x.value)),
                                ("called_to", s(&x.called_to)),
                                ("called_by", s(&x.called_by)),
                                ("called_at", n(x.called_at)),
                                ("acknowledged_by", s(&x.acknowledged_by)),
                                ("status", s(&x.status)),
                                ("notes", s(&x.notes)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "cases",
                Json::Arr(
                    self.cases
                        .iter()
                        .map(|x| {
                            Json::obj(vec![
                                ("id", n(x.id)),
                                ("accession", s(&x.accession)),
                                ("patient_id", n(x.patient_id)),
                                ("doctor_id", n(x.doctor_id)),
                                ("discipline", s(&x.discipline)),
                                ("specimen_description", s(&x.specimen_description)),
                                ("clinical_history", s(&x.clinical_history)),
                                ("macroscopic", s(&x.macroscopic)),
                                ("microscopic", s(&x.microscopic)),
                                ("culture", s(&x.culture)),
                                ("sensitivity", s(&x.sensitivity)),
                                ("report_text", s(&x.report_text)),
                                ("status", s(&x.status)),
                                ("reported_by", s(&x.reported_by)),
                                ("created", n(x.created)),
                                ("reported_at", n(x.reported_at)),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("departments", Json::Arr(self.departments.iter().map(|d| d.to_json()).collect())),
            ("components", Json::Arr(self.components.iter().map(crate::departments::component_to_json).collect())),
            ("referrals", Json::Arr(self.referrals.iter().map(crate::departments::referral_to_json).collect())),
            ("custody", Json::Arr(self.custody.iter().map(crate::departments::custody_to_json).collect())),
            ("centres", Json::Arr(self.centres.iter().map(crate::collections::centre_to_json).collect())),
            ("appointments", Json::Arr(self.appointments.iter().map(crate::collections::appointment_to_json).collect())),
            ("couriers", Json::Arr(self.couriers.iter().map(crate::collections::courier_to_json).collect())),
            ("vehicles", Json::Arr(self.vehicles.iter().map(crate::collections::vehicle_to_json).collect())),
            ("runs", Json::Arr(self.runs.iter().map(crate::collections::run_to_json).collect())),
            ("bags", Json::Arr(self.bags.iter().map(crate::collections::bag_to_json).collect())),
            ("incidents", Json::Arr(self.incidents.iter().map(crate::collections::incident_to_json).collect())),
        ])
    }

    pub fn from_json(v: &Json) -> FullData {
        if matches!(v, Json::Null) {
            return FullData::seeded();
        }
        let g = |o: &Json, k: &str| o.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
        let gi = |o: &Json, k: &str| o.get(k).map(|x| x.as_i64()).unwrap_or(0);
        let gf = |o: &Json, k: &str| o.get(k).map(|x| x.as_f64()).unwrap_or(0.0);
        let arr = |k: &str| -> Vec<Json> {
            v.get(k).map(|a| a.as_arr().to_vec()).unwrap_or_default()
        };
        let mut fd = FullData {
            case_seq: gi(v, "case_seq"),
            specimens: arr("specimens")
                .iter()
                .map(|x| Specimen {
                    id: gi(x, "id"),
                    order_id: gi(x, "order_id"),
                    accession: g(x, "accession"),
                    barcode: g(x, "barcode"),
                    specimen_type: g(x, "specimen_type"),
                    container: g(x, "container"),
                    department: {
                        let d = g(x, "department");
                        if d.is_empty() { "BIOCHEM".into() } else { d }
                    },
                    centre_id: gi(x, "centre_id"),
                    status: g(x, "status"),
                    location: g(x, "location"),
                    collected_by: g(x, "collected_by"),
                    collected_at: gi(x, "collected_at"),
                    received_by: g(x, "received_by"),
                    received_at: gi(x, "received_at"),
                    rejection_reason: g(x, "rejection_reason"),
                    condition_on_arrival: g(x, "condition_on_arrival"),
                    temperature_on_arrival: g(x, "temperature_on_arrival"),
                    parent_id: gi(x, "parent_id"),
                    custody: x.get("custody").map(|a| a.as_arr().iter().map(|i| i.as_str().to_string()).collect()).unwrap_or_default(),
                    created: gi(x, "created"),
                })
                .collect(),
            panels: arr("panels")
                .iter()
                .map(|x| Panel {
                    code: g(x, "code"),
                    name: g(x, "name"),
                    department: g(x, "department"),
                    test_codes: x
                        .get("test_codes")
                        .map(|a| a.as_arr().iter().map(|i| i.as_str().to_string()).collect())
                        .unwrap_or_default(),
                })
                .collect(),
            instruments: arr("instruments")
                .iter()
                .map(|x| Instrument {
                    id: gi(x, "id"),
                    name: g(x, "name"),
                    vendor: g(x, "vendor"),
                    model: g(x, "model"),
                    discipline: g(x, "discipline"),
                    department: {
                        let d = g(x, "department");
                        if d.is_empty() { g(x, "discipline") } else { d }
                    },
                    protocol: g(x, "protocol"),
                    host: g(x, "host"),
                    port: gi(x, "port") as u16,
                    status: g(x, "status"),
                    last_seen: gi(x, "last_seen"),
                    notes: g(x, "notes"),
                })
                .collect(),
            messages: arr("messages")
                .iter()
                .map(|x| MessageLog {
                    id: gi(x, "id"),
                    ts: gi(x, "ts"),
                    direction: g(x, "direction"),
                    protocol: g(x, "protocol"),
                    summary: g(x, "summary"),
                    raw: g(x, "raw"),
                })
                .collect(),
            reagents: arr("reagents")
                .iter()
                .map(|x| Reagent {
                    id: gi(x, "id"),
                    name: g(x, "name"),
                    lot: g(x, "lot"),
                    expiry: g(x, "expiry"),
                    quantity: gf(x, "quantity"),
                    unit: g(x, "unit"),
                    reorder_level: gf(x, "reorder_level"),
                    storage: g(x, "storage"),
                    supplier: g(x, "supplier"),
                })
                .collect(),
            calibrations: arr("calibrations")
                .iter()
                .map(|x| Calibration {
                    id: gi(x, "id"),
                    instrument: g(x, "instrument"),
                    test_code: g(x, "test_code"),
                    calibrator_lot: g(x, "calibrator_lot"),
                    result: g(x, "result"),
                    performed_by: g(x, "performed_by"),
                    performed_at: gi(x, "performed_at"),
                    due_date: g(x, "due_date"),
                })
                .collect(),
            critical_calls: arr("critical_calls")
                .iter()
                .map(|x| CriticalCall {
                    id: gi(x, "id"),
                    result_id: gi(x, "result_id"),
                    accession: g(x, "accession"),
                    test_code: g(x, "test_code"),
                    value: g(x, "value"),
                    called_to: g(x, "called_to"),
                    called_by: g(x, "called_by"),
                    called_at: gi(x, "called_at"),
                    acknowledged_by: g(x, "acknowledged_by"),
                    status: g(x, "status"),
                    notes: g(x, "notes"),
                })
                .collect(),
            cases: arr("cases")
                .iter()
                .map(|x| LabCase {
                    id: gi(x, "id"),
                    accession: g(x, "accession"),
                    patient_id: gi(x, "patient_id"),
                    doctor_id: gi(x, "doctor_id"),
                    discipline: g(x, "discipline"),
                    specimen_description: g(x, "specimen_description"),
                    clinical_history: g(x, "clinical_history"),
                    macroscopic: g(x, "macroscopic"),
                    microscopic: g(x, "microscopic"),
                    culture: g(x, "culture"),
                    sensitivity: g(x, "sensitivity"),
                    report_text: g(x, "report_text"),
                    status: g(x, "status"),
                    reported_by: g(x, "reported_by"),
                    created: gi(x, "created"),
                    reported_at: gi(x, "reported_at"),
                })
                .collect(),
            departments: arr("departments").iter().map(crate::departments::Department::from_json).collect(),
            components: arr("components").iter().map(crate::departments::component_from_json).collect(),
            referrals: arr("referrals").iter().map(crate::departments::referral_from_json).collect(),
            custody: arr("custody").iter().map(crate::departments::custody_from_json).collect(),
            centres: arr("centres").iter().map(crate::collections::centre_from_json).collect(),
            appointments: arr("appointments").iter().map(crate::collections::appointment_from_json).collect(),
            couriers: arr("couriers").iter().map(crate::collections::courier_from_json).collect(),
            vehicles: arr("vehicles").iter().map(crate::collections::vehicle_from_json).collect(),
            runs: arr("runs").iter().map(crate::collections::run_from_json).collect(),
            bags: arr("bags").iter().map(crate::collections::bag_from_json).collect(),
            incidents: arr("incidents").iter().map(crate::collections::incident_from_json).collect(),
        };
        if fd.panels.is_empty() {
            fd.panels = FullData::seeded().panels;
        }
        fd
    }
}

impl State {
    pub fn log_message(&mut self, direction: &str, protocol: &str, summary: &str, raw: &str) {
        let id = self.id();
        self.full.messages.push(MessageLog {
            id,
            ts: now_unix(),
            direction: direction.into(),
            protocol: protocol.into(),
            summary: summary.into(),
            raw: raw.chars().take(4000).collect(),
        });
        // Keep the interface log bounded; audit log is the permanent record.
        if self.full.messages.len() > 1000 {
            self.full.messages.drain(0..200);
        }
    }

    pub fn specimen_action(
        &mut self,
        actor: &str,
        specimen_id: i64,
        action: &str,
        detail: &str,
    ) -> Result<(), String> {
        let spec = self
            .full
            .specimens
            .iter_mut()
            .find(|s| s.id == specimen_id)
            .ok_or("unknown specimen")?;
        match action {
            "receive" => {
                spec.status = "Received".into();
                spec.received_by = actor.into();
                spec.received_at = now_unix();
                if !detail.is_empty() {
                    spec.location = detail.into();
                }
            }
            "inlab" => spec.status = "In laboratory".into(),
            "store" => {
                spec.status = "Stored".into();
                spec.location = detail.into();
            }
            "reject" => {
                if detail.trim().is_empty() {
                    return Err("rejection reason is required".into());
                }
                spec.status = "Rejected".into();
                spec.rejection_reason = detail.into();
            }
            "dispose" => spec.status = "Disposed".into(),
            _ => return Err(format!("unknown specimen action {action}")),
        }
        spec.custody.push(format!(
            "{} {} by {} {}",
            fmt_datetime(now_unix()),
            action,
            actor,
            detail
        ));
        let acc = spec.accession.clone();
        self.audit(actor, "specimen.action", &format!("{acc} {action} {detail}"));
        Ok(())
    }

    pub fn aliquot(&mut self, actor: &str, specimen_id: i64, location: &str) -> Result<i64, String> {
        let parent = self
            .full
            .specimens
            .iter()
            .find(|s| s.id == specimen_id)
            .cloned()
            .ok_or("unknown specimen")?;
        let id = self.id();
        self.full.specimens.push(Specimen {
            id,
            status: "Stored".into(),
            location: location.into(),
            parent_id: parent.id,
            received_by: actor.into(),
            received_at: now_unix(),
            ..parent.clone()
        });
        self.audit(actor, "specimen.aliquot", &parent.accession);
        Ok(id)
    }

    /// Amend a validated/reported result: original is marked Amended and
    /// kept, corrected value enters as a new validated result with reason.
    pub fn amend_result(
        &mut self,
        actor: &str,
        role: &str,
        result_id: i64,
        new_value: &str,
        reason: &str,
    ) -> Result<i64, String> {
        if role != "scientist" && role != "supervisor" && role != "admin" {
            return Err("only a scientist, department supervisor or admin can amend results".into());
        }
        let amend_dept = self
            .results
            .iter()
            .find(|r| r.id == result_id)
            .and_then(|r| self.test(&r.test_code))
            .map(|t| t.department.clone())
            .unwrap_or_default();
        if !amend_dept.is_empty() && !self.can_validate_department(actor, role, &amend_dept) {
            return Err(format!(
                "you are not assigned to the {amend_dept} department and cannot amend its results"
            ));
        }
        if reason.trim().is_empty() {
            return Err("amendment reason is required".into());
        }
        let old = self
            .results
            .iter()
            .find(|r| r.id == result_id)
            .cloned()
            .ok_or("unknown result")?;
        if !matches!(old.status, ResultStatus::Validated | ResultStatus::Reported) {
            return Err("only validated/reported results can be amended".into());
        }
        // An amendment enters as a validated result, so an unresolved QC
        // rejection for the test locks it exactly as it locks validation.
        if let Some(lock) = self.qc_lockout_for(&old.test_code) {
            return Err(State::qc_lockout_message(&lock, "amended"));
        }
        for r in self.results.iter_mut().filter(|r| r.id == result_id) {
            r.status = ResultStatus::Amended;
        }
        let id = self.id();
        let value = new_value.trim().parse::<f64>().ok();
        let test = self.test(&old.test_code).cloned();
        let mut flag = String::new();
        if let (Some(v), Some(t)) = (value, &test) {
            flag = if v <= t.crit_low {
                "LL".into()
            } else if v >= t.crit_high {
                "HH".into()
            } else if v < t.ref_low {
                "L".into()
            } else if v > t.ref_high {
                "H".into()
            } else {
                String::new()
            };
        }
        self.results.push(LabResult {
            id,
            order_id: old.order_id,
            accession: old.accession.clone(),
            test_code: old.test_code.clone(),
            value,
            text_value: if value.is_none() {
                new_value.trim().to_string()
            } else {
                String::new()
            },
            unit: old.unit.clone(),
            flag,
            status: ResultStatus::Validated,
            hold_reasons: vec![format!("AMENDED result: {reason}")],
            analyzer: old.analyzer.clone(),
            source: "AMENDMENT".into(),
            raw_message: format!("amends result {} reason: {}", old.id, reason),
            received: now_unix(),
            validated_by: actor.into(),
            validated_at: now_unix(),
            delta_pct: None,
        });
        self.audit(
            actor,
            "result.amended",
            &format!("{} {} -> {} ({})", old.accession, old.test_code, new_value, reason),
        );
        Ok(id)
    }

    pub fn add_case(
        &mut self,
        actor: &str,
        patient_id: i64,
        doctor_id: i64,
        discipline: &str,
        specimen_description: &str,
        clinical_history: &str,
    ) -> Result<i64, String> {
        if self.patient(patient_id).is_none() {
            return Err("unknown patient".into());
        }
        self.full.case_seq += 1;
        let prefix = match discipline {
            "Microbiology" => "M",
            "Cytology" => "C",
            _ => "H",
        };
        let (y, m, d, ..) = civil(now_unix());
        let accession = format!("{prefix}{:02}{:02}{:02}-{:04}", y % 100, m, d, self.full.case_seq);
        let id = self.id();
        self.full.cases.push(LabCase {
            id,
            accession: accession.clone(),
            patient_id,
            doctor_id,
            discipline: discipline.into(),
            specimen_description: specimen_description.into(),
            clinical_history: clinical_history.into(),
            macroscopic: String::new(),
            microscopic: String::new(),
            culture: String::new(),
            sensitivity: String::new(),
            report_text: String::new(),
            status: "Received".into(),
            reported_by: String::new(),
            created: now_unix(),
            reported_at: 0,
        });
        self.audit(actor, "case.add", &format!("{accession} {discipline}"));
        Ok(id)
    }

    pub fn update_case(
        &mut self,
        actor: &str,
        role: &str,
        case_id: i64,
        macroscopic: &str,
        microscopic: &str,
        culture: &str,
        sensitivity: &str,
        report_text: &str,
        report: bool,
    ) -> Result<(), String> {
        if report {
            let discipline = self
                .full
                .cases
                .iter()
                .find(|c| c.id == case_id)
                .map(|c| c.discipline.clone())
                .ok_or("unknown case")?;
            let dept = match discipline.as_str() {
                "Microbiology" => "MICRO",
                "Cytology" => "CYTO",
                _ => "HISTO",
            };
            if !self.can_validate_department(actor, role, dept) {
                return Err(format!(
                    "you are not assigned to the {dept} department and cannot report its cases"
                ));
            }
        }
        let case = self
            .full
            .cases
            .iter_mut()
            .find(|c| c.id == case_id)
            .ok_or("unknown case")?;
        case.macroscopic = macroscopic.into();
        case.microscopic = microscopic.into();
        case.culture = culture.into();
        case.sensitivity = sensitivity.into();
        case.report_text = report_text.into();
        if report {
            if role != "scientist" && role != "supervisor" && role != "admin" {
                return Err("only a scientist, department supervisor or admin can report a case".into());
            }
            if report_text.trim().is_empty() {
                return Err("report text is required before reporting".into());
            }
            case.status = "Reported".into();
            case.reported_by = actor.into();
            case.reported_at = now_unix();
        } else if case.status == "Received" {
            case.status = "In progress".into();
        }
        let acc = case.accession.clone();
        self.audit(actor, "case.update", &acc);
        Ok(())
    }

    /// Pending worklist: ordered tests with no validated result yet.
    pub fn pending_worklist(&self) -> Vec<(Order, Vec<String>)> {
        self.orders
            .iter()
            .filter(|o| o.status != OrderStatus::Cancelled && o.status != OrderStatus::Reported)
            .map(|o| {
                let missing = self.reportable_missing(o.id);
                (o.clone(), missing)
            })
            .filter(|(_, missing)| !missing.is_empty())
            .collect()
    }

    pub fn reagent_alerts(&self) -> Vec<String> {
        let today = fmt_date(now_unix());
        let mut alerts = vec![];
        for r in &self.full.reagents {
            if !r.expiry.is_empty() && r.expiry.as_str() < today.as_str() {
                alerts.push(format!("EXPIRED reagent {} lot {} (expired {})", r.name, r.lot, r.expiry));
            } else if r.quantity <= r.reorder_level {
                alerts.push(format!(
                    "Low stock: {} lot {} — {} {} left (reorder at {})",
                    r.name, r.lot, r.quantity, r.unit, r.reorder_level
                ));
            }
        }
        alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_expand_recursively() {
        let fd = FullData::seeded();
        let codes = fd.expand_panels(&["GENERAL".into(), "GLU".into()]);
        for expect in ["HB", "WCC", "PLT", "NA", "K", "UREA", "CREA", "ALT", "CHOL", "GLU"] {
            assert!(codes.contains(&expect.to_string()), "missing {expect}");
        }
        assert_eq!(codes.iter().filter(|c| *c == "GLU").count(), 1);
    }

    #[test]
    fn specimens_created_with_order_and_chain_of_custody() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st
            .add_order("a", p, d, vec!["GLU".into(), "HB".into()], "Routine", "")
            .unwrap();
        // Serum + EDTA whole blood = two specimens.
        assert_eq!(st.full.specimens.len(), 2);
        let sid = st.full.specimens[0].id;
        st.specimen_action("sci", sid, "receive", "Bench 1").unwrap();
        assert_eq!(st.full.specimens[0].status, "Received");
        assert!(st.specimen_action("sci", sid, "reject", "").is_err());
        let aliquot = st.aliquot("sci", sid, "Freezer A").unwrap();
        assert_eq!(st.full.specimens.len(), 3);
        assert!(st.full.specimens.iter().any(|s| s.id == aliquot && s.parent_id == sid));
        let _ = oid;
    }

    #[test]
    fn critical_result_creates_call_log() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "Dr Who", "1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["K".into()], "STAT", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        st.record_result("an", &acc, "K", "7.4", "mmol/L", "cobas", "ASTM", "").unwrap();
        assert_eq!(st.full.critical_calls.len(), 1);
        assert_eq!(st.full.critical_calls[0].status, "Pending");
        assert_eq!(st.full.critical_calls[0].called_to, "Dr Who");
    }

    #[test]
    fn amendment_keeps_original() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["GLU".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        let rid = st.record_result("an", &acc, "GLU", "5.0", "mmol/L", "cobas", "ASTM", "").unwrap();
        st.validate_result("sci", "scientist", rid).unwrap();
        let new_id = st.amend_result("sci", "scientist", rid, "5.6", "transcription check vs analyzer").unwrap();
        let old = st.results.iter().find(|r| r.id == rid).unwrap();
        let new = st.results.iter().find(|r| r.id == new_id).unwrap();
        assert_eq!(old.status, ResultStatus::Amended);
        assert_eq!(new.value, Some(5.6));
        assert!(st.reportable_missing(oid).is_empty());
    }

    #[test]
    fn case_workflow() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let cid = st.add_case("a", p, d, "Microbiology", "Urine", "Dysuria").unwrap();
        assert!(st.full.cases[0].accession.starts_with('M'));
        st.update_case("sci", "scientist", cid, "", "", "E. coli >100,000 CFU/mL", "Sensitive: nitrofurantoin", "Significant growth.", true)
            .unwrap();
        assert_eq!(st.full.cases[0].status, "Reported");
    }
}
