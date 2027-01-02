//! Galen core model: patients, doctors, orders, samples, results, billing,
//! QC, users and the hash-chained audit log. Persistence is one JSON file,
//! written atomically, so a small lab can back it up by copying one file.
//!
//! Regulatory position (see docs/MARKETS-REGULATIONS.md): Galen is workflow
//! and integration software. It does not diagnose or interpret, and it never
//! auto-releases a result — a named qualified professional validates every
//! result before it can be reported.

use crate::json::Json;
use crate::sha256::sha256_hex;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Civil date from unix seconds (UTC). Returns (year, month, day, hh, mm, ss).
pub fn civil(unix: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = unix.div_euclid(86400);
    let secs = unix.rem_euclid(86400);
    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if m <= 2 { y + 1 } else { y };
    (
        year,
        m,
        d,
        (secs / 3600) as u32,
        ((secs % 3600) / 60) as u32,
        (secs % 60) as u32,
    )
}

pub fn fmt_datetime(unix: i64) -> String {
    let (y, m, d, hh, mm, _) = civil(unix);
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}
pub fn fmt_date(unix: i64) -> String {
    let (y, m, d, ..) = civil(unix);
    format!("{y:04}-{m:02}-{d:02}")
}

// ---------------------------------------------------------------- markets

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Market {
    Au,
    Sg,
    Us,
    Eu,
}

impl Market {
    pub fn parse(s: &str) -> Market {
        match s.to_ascii_uppercase().as_str() {
            "AU" => Market::Au,
            "US" => Market::Us,
            "EU" => Market::Eu,
            _ => Market::Sg,
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Market::Au => "AU",
            Market::Sg => "SG",
            Market::Us => "US",
            Market::Eu => "EU",
        }
    }
    pub fn currency(&self) -> &'static str {
        match self {
            Market::Au => "AUD",
            Market::Sg => "SGD",
            Market::Us => "USD",
            Market::Eu => "EUR",
        }
    }
    pub fn tax_name(&self) -> &'static str {
        match self {
            Market::Au | Market::Sg => "GST",
            Market::Us => "Sales tax",
            Market::Eu => "VAT",
        }
    }
    /// Default tax rate in basis points. The lab can override it; rates
    /// change and private pathology billing treatment varies, so this is a
    /// starting point, never advice.
    pub fn default_tax_bp(&self) -> i64 {
        match self {
            Market::Au => 1000, // GST 10%
            Market::Sg => 900,  // GST 9%
            Market::Us => 0,    // varies by state; lab sets it
            Market::Eu => 2100, // placeholder; set per country
        }
    }
    pub fn patient_id_label(&self) -> &'static str {
        match self {
            Market::Au => "Medicare / IHI",
            Market::Sg => "NRIC / FIN (last 4)",
            Market::Us => "Insurance member ID",
            Market::Eu => "Health card / EHIC",
        }
    }
    pub fn doctor_id_label(&self) -> &'static str {
        match self {
            Market::Au => "Provider number",
            Market::Sg => "MCR number",
            Market::Us => "NPI",
            Market::Eu => "Professional ID",
        }
    }
    pub fn billing_code_label(&self) -> &'static str {
        match self {
            Market::Au => "MBS item",
            Market::Sg => "Lab fee code",
            Market::Us => "CPT",
            Market::Eu => "Tariff code",
        }
    }
    pub fn privacy_law(&self) -> &'static str {
        match self {
            Market::Au => "Privacy Act 1988",
            Market::Sg => "PDPA",
            Market::Us => "HIPAA",
            Market::Eu => "GDPR",
        }
    }
    pub fn accreditation(&self) -> &'static str {
        match self {
            Market::Au => "NATA/RCPA (ISO 15189)",
            Market::Sg => "HCSA licence / ISO 15189",
            Market::Us => "CLIA / CAP",
            Market::Eu => "ISO 15189",
        }
    }
}

// ---------------------------------------------------------------- entities

#[derive(Clone, Debug)]
pub struct Patient {
    pub id: i64,
    pub mrn: String,
    pub name: String,
    pub dob: String,
    pub sex: String,
    pub phone: String,
    pub email: String,
    pub address: String,
    pub national_id: String,
}

#[derive(Clone, Debug)]
pub struct Doctor {
    pub id: i64,
    pub name: String,
    pub provider_no: String,
    pub clinic: String,
    pub email: String,
    pub phone: String,
}

#[derive(Clone, Debug)]
pub struct TestDef {
    pub code: String,
    pub name: String,
    pub loinc: String,
    pub unit: String,
    pub ref_low: f64,
    pub ref_high: f64,
    pub crit_low: f64,
    pub crit_high: f64,
    pub decimals: u32,
    pub specimen: String,
    pub price_cents: i64,
    /// Billing code per market code ("AU"/"SG"/"US"/"EU").
    pub billing_codes: BTreeMap<String, String>,
    /// Analyzer test codes that map to this test (any vendor dialect).
    pub analyzer_codes: Vec<String>,
    /// (from_unit, multiply factor to reach `unit`)
    pub unit_conversions: Vec<(String, f64)>,
    pub department: String,
    pub subsection: String,
    pub result_type: String,
    pub turnaround_hours: i64,
    pub prep_instructions: String,
    pub stability_hours: i64,
    pub send_away_lab: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OrderStatus {
    Received,
    InProgress,
    ResultsPending,
    Validated,
    Reported,
    Cancelled,
}
impl OrderStatus {
    pub fn label(&self) -> &'static str {
        match self {
            OrderStatus::Received => "Received",
            OrderStatus::InProgress => "In progress",
            OrderStatus::ResultsPending => "Results pending review",
            OrderStatus::Validated => "Validated",
            OrderStatus::Reported => "Reported",
            OrderStatus::Cancelled => "Cancelled",
        }
    }
    fn parse(s: &str) -> OrderStatus {
        match s {
            "InProgress" => OrderStatus::InProgress,
            "ResultsPending" => OrderStatus::ResultsPending,
            "Validated" => OrderStatus::Validated,
            "Reported" => OrderStatus::Reported,
            "Cancelled" => OrderStatus::Cancelled,
            _ => OrderStatus::Received,
        }
    }
    fn key(&self) -> &'static str {
        match self {
            OrderStatus::Received => "Received",
            OrderStatus::InProgress => "InProgress",
            OrderStatus::ResultsPending => "ResultsPending",
            OrderStatus::Validated => "Validated",
            OrderStatus::Reported => "Reported",
            OrderStatus::Cancelled => "Cancelled",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Order {
    pub id: i64,
    pub accession: String,
    pub patient_id: i64,
    pub doctor_id: i64,
    pub test_codes: Vec<String>,
    pub status: OrderStatus,
    pub priority: String, // Routine / Urgent / STAT
    pub clinical_notes: String,
    pub created: i64,
    pub collected: i64,
    pub centre_id: i64,
    pub appointment_id: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ResultStatus {
    PendingReview,
    Held,
    Validated,
    Reported,
    Amended,
}
impl ResultStatus {
    pub fn label(&self) -> &'static str {
        match self {
            ResultStatus::PendingReview => "Pending review",
            ResultStatus::Held => "HELD for review",
            ResultStatus::Validated => "Validated",
            ResultStatus::Reported => "Reported",
            ResultStatus::Amended => "Amended",
        }
    }
    fn parse(s: &str) -> ResultStatus {
        match s {
            "Held" => ResultStatus::Held,
            "Validated" => ResultStatus::Validated,
            "Reported" => ResultStatus::Reported,
            "Amended" => ResultStatus::Amended,
            _ => ResultStatus::PendingReview,
        }
    }
    fn key(&self) -> &'static str {
        match self {
            ResultStatus::PendingReview => "PendingReview",
            ResultStatus::Held => "Held",
            ResultStatus::Validated => "Validated",
            ResultStatus::Reported => "Reported",
            ResultStatus::Amended => "Amended",
        }
    }
}

#[derive(Clone, Debug)]
pub struct LabResult {
    pub id: i64,
    pub order_id: i64,
    pub accession: String,
    pub test_code: String,
    pub value: Option<f64>,
    pub text_value: String,
    pub unit: String,
    pub flag: String, // "", "L", "H", "LL", "HH" (critical)
    pub status: ResultStatus,
    pub hold_reasons: Vec<String>,
    pub analyzer: String,
    pub source: String, // ASTM / HL7 / CSV / SIMULATOR / MANUAL
    pub raw_message: String,
    pub received: i64,
    pub validated_by: String,
    pub validated_at: i64,
    pub delta_pct: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct InvoiceLine {
    pub test_code: String,
    pub description: String,
    pub billing_code: String,
    pub price_cents: i64,
}

#[derive(Clone, Debug)]
pub struct Invoice {
    pub id: i64,
    pub number: String,
    pub order_id: i64,
    pub patient_id: i64,
    pub market: String,
    pub currency: String,
    pub lines: Vec<InvoiceLine>,
    pub subtotal_cents: i64,
    pub tax_name: String,
    pub tax_bp: i64,
    pub tax_cents: i64,
    pub total_cents: i64,
    pub paid_cents: i64,
    pub status: String, // Unpaid / Part-paid / Paid / Void
    pub payer: String,  // Patient / Insurer / Medicare / Corporate
    pub created: i64,
}

#[derive(Clone, Debug)]
pub struct QcResult {
    pub id: i64,
    pub test_code: String,
    pub level: String,
    pub value: f64,
    pub mean: f64,
    pub sd: f64,
    pub z: f64,
    pub rule_flags: Vec<String>,
    pub analyzer: String,
    pub received: i64,
}

/// An unresolved QC rejection that locks patient-result validation,
/// reporting and amendment for one test until acceptable QC is recorded
/// at the same control level.
#[derive(Clone, Debug)]
pub struct QcLockout {
    pub test_code: String,
    pub level: String,
    pub rule_flags: Vec<String>,
    pub analyzer: String,
    pub received: i64,
}

#[derive(Clone, Debug)]
pub struct User {
    pub name: String,
    pub role: String, // admin / supervisor / scientist / reception / collector / courier
    pub password_hash: String,
    pub departments: Vec<String>,
    pub centre_id: i64,
    pub courier_id: i64,
}

#[derive(Clone, Debug)]
pub struct AuditEntry {
    pub seq: i64,
    pub ts: i64,
    pub actor: String,
    pub action: String,
    pub detail: String,
    pub prev_hash: String,
    pub hash: String,
}

#[derive(Clone, Debug)]
pub struct OutboxItem {
    pub id: i64,
    pub kind: String, // patient-report / doctor-report / invoice
    pub order_id: i64,
    pub recipient: String,
    pub subject: String,
    pub status: String, // Queued / Sent / Failed: ...
    pub created: i64,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub lab_name: String,
    pub lab_address: String,
    pub lab_phone: String,
    pub lab_email: String,
    pub market: Market,
    pub eu_country: String,
    pub tax_bp_override: Option<i64>,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_from: String,
    pub delta_limit_pct: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            lab_name: "Galen Laboratory".into(),
            lab_address: "".into(),
            lab_phone: "".into(),
            lab_email: "".into(),
            market: Market::Sg,
            eu_country: "".into(),
            tax_bp_override: None,
            smtp_host: "".into(),
            smtp_port: 25,
            smtp_from: "".into(),
            delta_limit_pct: 50.0,
        }
    }
}

impl Config {
    pub fn tax_bp(&self) -> i64 {
        self.tax_bp_override
            .unwrap_or_else(|| self.market.default_tax_bp())
    }
}

// ---------------------------------------------------------------- state

pub struct State {
    pub config: Config,
    pub patients: Vec<Patient>,
    pub doctors: Vec<Doctor>,
    pub tests: Vec<TestDef>,
    pub orders: Vec<Order>,
    pub results: Vec<LabResult>,
    pub invoices: Vec<Invoice>,
    pub qc: Vec<QcResult>,
    pub users: Vec<User>,
    pub audit: Vec<AuditEntry>,
    pub outbox: Vec<OutboxItem>,
    pub next_id: i64,
    pub accession_seq: i64,
    pub invoice_seq: i64,
    pub full: crate::full::FullData,
}

impl State {
    pub fn new_seeded() -> State {
        let mut st = State {
            config: Config::default(),
            patients: vec![],
            doctors: vec![],
            tests: seed_catalogue(),
            orders: vec![],
            results: vec![],
            invoices: vec![],
            qc: vec![],
            users: vec![User {
                name: "admin".into(),
                role: "admin".into(),
                password_hash: hash_password("admin", "galen"),
                departments: vec!["ALL".into()],
                centre_id: 0,
                courier_id: 0,
            }],
            audit: vec![],
            outbox: vec![],
            next_id: 1,
            accession_seq: 0,
            invoice_seq: 0,
            full: crate::full::FullData::seeded(),
        };
        st.audit("system", "init", "Galen database created with seed catalogue");
        st
    }

    pub fn id(&mut self) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn audit(&mut self, actor: &str, action: &str, detail: &str) {
        let seq = self.audit.len() as i64 + 1;
        let prev = self
            .audit
            .last()
            .map(|a| a.hash.clone())
            .unwrap_or_else(|| "GENESIS".to_string());
        let ts = now_unix();
        let hash = sha256_hex(format!("{seq}|{ts}|{actor}|{action}|{detail}|{prev}").as_bytes());
        self.audit.push(AuditEntry {
            seq,
            ts,
            actor: actor.into(),
            action: action.into(),
            detail: detail.into(),
            prev_hash: prev,
            hash,
        });
    }

    /// Verify the audit hash chain. Returns Err(seq) at the first break.
    pub fn verify_audit(&self) -> Result<usize, i64> {
        let mut prev = "GENESIS".to_string();
        for a in &self.audit {
            if a.prev_hash != prev {
                return Err(a.seq);
            }
            let expect = sha256_hex(
                format!(
                    "{}|{}|{}|{}|{}|{}",
                    a.seq, a.ts, a.actor, a.action, a.detail, a.prev_hash
                )
                .as_bytes(),
            );
            if expect != a.hash {
                return Err(a.seq);
            }
            prev = a.hash.clone();
        }
        Ok(self.audit.len())
    }

    pub fn patient(&self, id: i64) -> Option<&Patient> {
        self.patients.iter().find(|p| p.id == id)
    }
    pub fn doctor(&self, id: i64) -> Option<&Doctor> {
        self.doctors.iter().find(|d| d.id == id)
    }
    pub fn test(&self, code: &str) -> Option<&TestDef> {
        self.tests.iter().find(|t| t.code.eq_ignore_ascii_case(code))
    }
    pub fn order(&self, id: i64) -> Option<&Order> {
        self.orders.iter().find(|o| o.id == id)
    }
    pub fn order_by_accession(&self, accession: &str) -> Option<&Order> {
        self.orders
            .iter()
            .find(|o| o.accession.eq_ignore_ascii_case(accession.trim()))
    }

    pub fn new_accession(&mut self) -> String {
        self.accession_seq += 1;
        let (y, m, d, ..) = civil(now_unix());
        format!("G{:02}{:02}{:02}-{:04}", y % 100, m, d, self.accession_seq)
    }

    pub fn add_patient(
        &mut self,
        actor: &str,
        name: &str,
        dob: &str,
        sex: &str,
        phone: &str,
        email: &str,
        address: &str,
        national_id: &str,
    ) -> i64 {
        let id = self.id();
        let mrn = format!("MRN{:06}", id);
        self.patients.push(Patient {
            id,
            mrn: mrn.clone(),
            name: name.into(),
            dob: dob.into(),
            sex: sex.into(),
            phone: phone.into(),
            email: email.into(),
            address: address.into(),
            national_id: national_id.into(),
        });
        self.audit(actor, "patient.add", &format!("{mrn} {name}"));
        id
    }

    pub fn add_doctor(
        &mut self,
        actor: &str,
        name: &str,
        provider_no: &str,
        clinic: &str,
        email: &str,
        phone: &str,
    ) -> i64 {
        let id = self.id();
        self.doctors.push(Doctor {
            id,
            name: name.into(),
            provider_no: provider_no.into(),
            clinic: clinic.into(),
            email: email.into(),
            phone: phone.into(),
        });
        self.audit(actor, "doctor.add", name);
        id
    }

    pub fn expand_codes(&self, codes: &[String]) -> Vec<String> {
        self.full.expand_panels(codes)
    }

    pub fn add_order(
        &mut self,
        actor: &str,
        patient_id: i64,
        doctor_id: i64,
        test_codes: Vec<String>,
        priority: &str,
        notes: &str,
    ) -> Result<i64, String> {
        self.add_order_at_centre(actor, patient_id, doctor_id, test_codes, priority, notes, 0, 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_order_at_centre(
        &mut self,
        actor: &str,
        patient_id: i64,
        doctor_id: i64,
        test_codes: Vec<String>,
        priority: &str,
        notes: &str,
        centre_id: i64,
        appointment_id: i64,
    ) -> Result<i64, String> {
        if self.patient(patient_id).is_none() {
            return Err("unknown patient".into());
        }
        let test_codes = self.full.expand_panels(&test_codes);
        if test_codes.is_empty() {
            return Err("order has no tests".into());
        }
        for c in &test_codes {
            if self.test(c).is_none() {
                return Err(format!("unknown test code {c}"));
            }
        }
        let id = self.id();
        let accession = self.new_accession();
        self.orders.push(Order {
            id,
            accession: accession.clone(),
            patient_id,
            doctor_id,
            test_codes,
            status: OrderStatus::Received,
            priority: if priority.is_empty() { "Routine" } else { priority }.into(),
            clinical_notes: notes.into(),
            created: now_unix(),
            collected: now_unix(),
            centre_id,
            appointment_id,
        });
        // Chain of custody: one specimen per department + specimen type,
        // so each department receives its own routed specimen/work item.
        let order_codes = self.orders.last().unwrap().test_codes.clone();
        let mut specimen_defs: Vec<(String, String)> = vec![];
        for code in &order_codes {
            if let Some(t) = self.test(code) {
                let key = (t.department.clone(), t.specimen.clone());
                if !specimen_defs.contains(&key) {
                    specimen_defs.push(key);
                }
            }
        }
        for (department, specimen_type) in specimen_defs {
            let sid = self.id();
            self.full.specimens.push(crate::full::Specimen {
                id: sid,
                order_id: id,
                accession: accession.clone(),
                barcode: format!("{}-{}", accession, sid % 1000),
                specimen_type: specimen_type.clone(),
                container: container_for(&specimen_type).into(),
                department,
                centre_id,
                status: if appointment_id > 0 { "Expected".into() } else { "Collected".into() },
                location: String::new(),
                collected_by: actor.into(),
                collected_at: now_unix(),
                received_by: String::new(),
                received_at: 0,
                rejection_reason: String::new(),
                condition_on_arrival: String::new(),
                temperature_on_arrival: String::new(),
                parent_id: 0,
                custody: vec![format!("{} order created by {}", fmt_datetime(now_unix()), actor)],
                created: now_unix(),
            });
        }
        // Referred/send-away tests auto-create dispatch tracking records.
        for code in &order_codes {
            if let Some(t) = self.test(code).cloned() {
                if t.department == "REFERRED" || !t.send_away_lab.is_empty() {
                    let rid = self.id();
                    self.full.referrals.push(crate::departments::Referral {
                        id: rid,
                        order_id: id,
                        accession: accession.clone(),
                        test_code: code.clone(),
                        referral_lab: t.send_away_lab.clone(),
                        external_accession: String::new(),
                        status: "Awaiting dispatch".into(),
                        sent_at: 0,
                        expected_at: 0,
                        received_at: 0,
                        notes: String::new(),
                    });
                }
            }
        }
        self.audit(actor, "order.add", &accession);
        Ok(id)
    }

    /// Record one result arriving from an analyzer (or manual entry).
    /// Applies code mapping, unit conversion, reference/critical flags,
    /// delta check against the patient's previous validated result, and
    /// hold rules. NEVER auto-releases: status is PendingReview or Held.
    pub fn record_result(
        &mut self,
        actor: &str,
        accession: &str,
        analyzer_code: &str,
        raw_value: &str,
        raw_unit: &str,
        analyzer: &str,
        source: &str,
        raw_message: &str,
    ) -> Result<i64, String> {
        let order = self
            .order_by_accession(accession)
            .ok_or_else(|| format!("unknown accession {accession}"))?
            .clone();
        let test = self
            .tests
            .iter()
            .find(|t| {
                t.code.eq_ignore_ascii_case(analyzer_code)
                    || t.analyzer_codes
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(analyzer_code))
            })
            .cloned()
            .ok_or_else(|| format!("unmapped analyzer code {analyzer_code}"))?;

        let mut holds: Vec<String> = vec![];
        let mut value: Option<f64> = raw_value.trim().parse::<f64>().ok();
        let mut unit = if raw_unit.trim().is_empty() {
            test.unit.clone()
        } else {
            raw_unit.trim().to_string()
        };
        if let Some(v) = value {
            if !unit.eq_ignore_ascii_case(&test.unit) {
                match test
                    .unit_conversions
                    .iter()
                    .find(|(u, _)| u.eq_ignore_ascii_case(&unit))
                {
                    Some((_, factor)) => {
                        value = Some(v * factor);
                        unit = test.unit.clone();
                    }
                    None => holds.push(format!(
                        "unit {unit} does not match catalogue unit {} and no conversion is configured",
                        test.unit
                    )),
                }
            }
        } else if raw_value.trim().is_empty() {
            holds.push("empty result value".into());
        }

        let mut flag = String::new();
        if let Some(v) = value {
            if v <= test.crit_low {
                flag = "LL".into();
                holds.push(format!("critical low (<= {})", test.crit_low));
            } else if v >= test.crit_high {
                flag = "HH".into();
                holds.push(format!("critical high (>= {})", test.crit_high));
            } else if v < test.ref_low {
                flag = "L".into();
            } else if v > test.ref_high {
                flag = "H".into();
            }
        }

        // Delta check vs previous validated/reported result for this patient+test.
        let mut delta_pct = None;
        if let Some(v) = value {
            let prev = self
                .results
                .iter()
                .filter(|r| {
                    r.test_code == test.code
                        && matches!(r.status, ResultStatus::Validated | ResultStatus::Reported)
                        && self
                            .order(r.order_id)
                            .map(|o| o.patient_id == order.patient_id)
                            .unwrap_or(false)
                })
                .last()
                .and_then(|r| r.value);
            if let Some(p) = prev {
                if p != 0.0 {
                    let d = ((v - p) / p * 100.0).abs();
                    delta_pct = Some(d);
                    if d > self.config.delta_limit_pct {
                        holds.push(format!(
                            "delta check: {d:.0}% change from previous validated result (limit {:.0}%)",
                            self.config.delta_limit_pct
                        ));
                    }
                }
            }
        }

        // Qualitative positive/detected/reactive results are held for
        // professional review as a workflow rule. Galen does not interpret
        // them; a named professional reviews and validates.
        if test.result_type == "qualitative" {
            let v = raw_value.trim().to_lowercase();
            if (["positive", "detected", "reactive", "present"]
                .iter()
                .any(|k| v.starts_with(k))
                || v.contains("reactive")
                || v.contains("detected"))
                && !v.contains("not detected")
                && !v.contains("non-reactive")
                && !v.contains("nonreactive")
            {
                holds.push(
                    "qualitative positive/detected/reactive: professional review required".into(),
                );
            }
        }
        if !order.test_codes.iter().any(|c| c == &test.code) {
            holds.push("result received for a test that was not ordered".into());
        }

        let id = self.id();
        let status = if holds.is_empty() {
            ResultStatus::PendingReview
        } else {
            ResultStatus::Held
        };
        self.results.push(LabResult {
            id,
            order_id: order.id,
            accession: order.accession.clone(),
            test_code: test.code.clone(),
            value,
            text_value: if value.is_none() {
                raw_value.trim().to_string()
            } else {
                String::new()
            },
            unit,
            flag,
            status,
            hold_reasons: holds,
            analyzer: analyzer.into(),
            source: source.into(),
            raw_message: raw_message.chars().take(4000).collect(),
            received: now_unix(),
            validated_by: String::new(),
            validated_at: 0,
            delta_pct,
        });
        // Critical results enter the call log immediately.
        let (flag_now, value_now) = {
            let r = self.results.last().unwrap();
            (r.flag.clone(), r.value)
        };
        if flag_now == "HH" || flag_now == "LL" {
            let cid = self.id();
            let doctor_name = self
                .doctor(order.doctor_id)
                .map(|d| d.name.clone())
                .unwrap_or_default();
            self.full.critical_calls.push(crate::full::CriticalCall {
                id: cid,
                result_id: id,
                accession: order.accession.clone(),
                test_code: test.code.clone(),
                value: value_now.map(|v| format!("{v} {}", test.unit)).unwrap_or_default(),
                called_to: doctor_name,
                called_by: String::new(),
                called_at: 0,
                acknowledged_by: String::new(),
                status: "Pending".into(),
                notes: String::new(),
            });
        }
        if let Some(o) = self.orders.iter_mut().find(|o| o.id == order.id) {
            if o.status == OrderStatus::Received || o.status == OrderStatus::InProgress {
                o.status = OrderStatus::ResultsPending;
            }
        }
        self.audit(
            actor,
            "result.received",
            &format!("{} {} = {} via {}", order.accession, test.code, raw_value, source),
        );
        Ok(id)
    }

    /// Validate one result. Only scientist/admin roles. This is the human
    /// gate that keeps Galen non-diagnostic workflow software.
    pub fn validate_result(&mut self, actor: &str, role: &str, result_id: i64) -> Result<(), String> {
        if role != "scientist" && role != "supervisor" && role != "admin" {
            return Err("only a scientist, department supervisor or admin can validate results".into());
        }
        let dept = self
            .results
            .iter()
            .find(|r| r.id == result_id)
            .and_then(|r| self.test(&r.test_code))
            .map(|t| t.department.clone())
            .unwrap_or_default();
        if !dept.is_empty() && !self.can_validate_department(actor, role, &dept) {
            return Err(format!(
                "you are not assigned to the {dept} department and cannot validate its results"
            ));
        }
        let test_code = self
            .results
            .iter()
            .find(|r| r.id == result_id)
            .map(|r| r.test_code.clone())
            .ok_or("unknown result")?;
        if let Some(lock) = self.qc_lockout_for(&test_code) {
            return Err(Self::qc_lockout_message(&lock, "validated"));
        }
        let r = self
            .results
            .iter_mut()
            .find(|r| r.id == result_id)
            .ok_or("unknown result")?;
        if matches!(r.status, ResultStatus::Validated | ResultStatus::Reported) {
            return Err("result already validated".into());
        }
        r.status = ResultStatus::Validated;
        r.validated_by = actor.into();
        r.validated_at = now_unix();
        let (acc, code, order_id) = (r.accession.clone(), r.test_code.clone(), r.order_id);
        self.refresh_order_status(order_id);
        self.audit(actor, "result.validated", &format!("{acc} {code}"));
        Ok(())
    }

    pub fn refresh_order_status(&mut self, order_id: i64) {
        let order = match self.order(order_id) {
            Some(o) => o.clone(),
            None => return,
        };
        if order.status == OrderStatus::Cancelled || order.status == OrderStatus::Reported {
            return;
        }
        let validated_codes: Vec<&str> = self
            .results
            .iter()
            .filter(|r| {
                r.order_id == order_id
                    && matches!(r.status, ResultStatus::Validated | ResultStatus::Reported)
            })
            .map(|r| r.test_code.as_str())
            .collect();
        let all = order
            .test_codes
            .iter()
            .all(|c| validated_codes.contains(&c.as_str()));
        if let Some(o) = self.orders.iter_mut().find(|o| o.id == order_id) {
            o.status = if all {
                OrderStatus::Validated
            } else if self.results.iter().any(|r| r.order_id == order_id) {
                OrderStatus::ResultsPending
            } else {
                o.status.clone()
            };
        }
    }

    /// An order can only be reported when every ordered test has a
    /// validated result. Returns the missing test codes otherwise.
    pub fn reportable_missing(&self, order_id: i64) -> Vec<String> {
        let order = match self.order(order_id) {
            Some(o) => o,
            None => return vec!["unknown order".into()],
        };
        order
            .test_codes
            .iter()
            .filter(|c| {
                !self.results.iter().any(|r| {
                    r.order_id == order_id
                        && &r.test_code == *c
                        && matches!(
                            r.status,
                            ResultStatus::Validated | ResultStatus::Reported
                        )
                })
            })
            .cloned()
            .collect()
    }

    pub fn mark_reported(&mut self, actor: &str, order_id: i64) -> Result<(), String> {
        // A QC rejection recorded after validation still stops the report
        // leaving the lab until acceptable QC clears the lockout.
        if let Some(order) = self.order(order_id).cloned() {
            for code in &order.test_codes {
                if let Some(lock) = self.qc_lockout_for(code) {
                    return Err(Self::qc_lockout_message(&lock, "reported"));
                }
            }
        }
        let missing = self.reportable_missing(order_id);
        if !missing.is_empty() {
            return Err(format!(
                "cannot report: no validated result for {}",
                missing.join(", ")
            ));
        }
        for r in self.results.iter_mut().filter(|r| r.order_id == order_id) {
            if r.status == ResultStatus::Validated {
                r.status = ResultStatus::Reported;
            }
        }
        if let Some(o) = self.orders.iter_mut().find(|o| o.id == order_id) {
            o.status = OrderStatus::Reported;
            let acc = o.accession.clone();
            self.audit(actor, "order.reported", &acc);
        }
        Ok(())
    }

    pub fn create_invoice(&mut self, actor: &str, order_id: i64, payer: &str) -> Result<i64, String> {
        if let Some(inv) = self
            .invoices
            .iter()
            .find(|i| i.order_id == order_id && i.status != "Void")
        {
            return Ok(inv.id);
        }
        let order = self.order(order_id).cloned().ok_or("unknown order")?;
        let market = self.config.market;
        let mut lines = vec![];
        let mut subtotal: i64 = 0;
        for code in &order.test_codes {
            let t = self.test(code).cloned().ok_or("unknown test")?;
            subtotal += t.price_cents;
            lines.push(InvoiceLine {
                test_code: t.code.clone(),
                description: t.name.clone(),
                billing_code: t
                    .billing_codes
                    .get(market.code())
                    .cloned()
                    .unwrap_or_default(),
                price_cents: t.price_cents,
            });
        }
        let tax_bp = self.config.tax_bp();
        let tax = (subtotal * tax_bp + 5000) / 10000;
        self.invoice_seq += 1;
        let id = self.id();
        let number = format!("INV-{:06}", self.invoice_seq);
        self.invoices.push(Invoice {
            id,
            number: number.clone(),
            order_id,
            patient_id: order.patient_id,
            market: market.code().into(),
            currency: market.currency().into(),
            lines,
            subtotal_cents: subtotal,
            tax_name: market.tax_name().into(),
            tax_bp,
            tax_cents: tax,
            total_cents: subtotal + tax,
            paid_cents: 0,
            status: "Unpaid".into(),
            payer: if payer.is_empty() { "Patient" } else { payer }.into(),
            created: now_unix(),
        });
        self.audit(actor, "invoice.created", &number);
        Ok(id)
    }

    pub fn record_payment(
        &mut self,
        actor: &str,
        invoice_id: i64,
        amount_cents: i64,
    ) -> Result<(), String> {
        let inv = self
            .invoices
            .iter_mut()
            .find(|i| i.id == invoice_id)
            .ok_or("unknown invoice")?;
        if amount_cents <= 0 {
            return Err("payment must be positive".into());
        }
        inv.paid_cents += amount_cents;
        inv.status = if inv.paid_cents >= inv.total_cents {
            "Paid".into()
        } else {
            "Part-paid".into()
        };
        let detail = format!("{} paid {}", inv.number, money(amount_cents, &inv.currency));
        self.audit(actor, "invoice.payment", &detail);
        Ok(())
    }

    /// Record a QC control result with simplified Westgard-style flags:
    /// 1-3s reject, 1-2s warning, 2-2s (two consecutive beyond 2s same side).
    pub fn record_qc(
        &mut self,
        actor: &str,
        test_code: &str,
        level: &str,
        value: f64,
        mean: f64,
        sd: f64,
        analyzer: &str,
    ) -> Result<i64, String> {
        if sd <= 0.0 {
            return Err("QC SD must be positive".into());
        }
        let z = (value - mean) / sd;
        let mut flags = vec![];
        if z.abs() > 3.0 {
            flags.push("1-3s REJECT".into());
        } else if z.abs() > 2.0 {
            flags.push("1-2s warning".into());
        }
        let prev_z = self
            .qc
            .iter()
            .filter(|q| q.test_code == test_code && q.level == level)
            .last()
            .map(|q| q.z);
        if let Some(pz) = prev_z {
            if z.abs() > 2.0 && pz.abs() > 2.0 && z.signum() == pz.signum() {
                flags.push("2-2s REJECT".into());
            }
            // R-4s is a within-run range rule: one control beyond +2s and
            // the other beyond -2s. A large swing back toward the mean on
            // a repeat control after corrective action is recovery, not a
            // fresh rejection, so it must not trap the QC lockout shut.
            if z.abs() > 2.0 && pz.abs() > 2.0 && z.signum() != pz.signum() {
                flags.push("R-4s REJECT".into());
            }
        }
        let id = self.id();
        self.qc.push(QcResult {
            id,
            test_code: test_code.into(),
            level: level.into(),
            value,
            mean,
            sd,
            z,
            rule_flags: flags.clone(),
            analyzer: analyzer.into(),
            received: now_unix(),
        });
        self.audit(
            actor,
            "qc.recorded",
            &format!("{test_code} {level} z={z:.2} {}", flags.join(" ")),
        );
        Ok(id)
    }

    /// Active QC lockouts: for each test and control level, the most
    /// recent QC result decides. If it carries a REJECT rule, patient
    /// results for that test cannot be validated, reported or amended
    /// until acceptable QC (no REJECT rule; a 1-2s warning does not lock)
    /// is recorded at the same level. Acceptable QC at a different level
    /// does not clear another level's rejection.
    pub fn active_qc_lockouts(&self) -> Vec<QcLockout> {
        let mut latest: BTreeMap<(String, String), &QcResult> = BTreeMap::new();
        for q in &self.qc {
            latest.insert((q.test_code.clone(), q.level.clone()), q);
        }
        latest
            .values()
            .filter(|q| q.rule_flags.iter().any(|f| f.contains("REJECT")))
            .map(|q| QcLockout {
                test_code: q.test_code.clone(),
                level: q.level.clone(),
                rule_flags: q.rule_flags.clone(),
                analyzer: q.analyzer.clone(),
                received: q.received,
            })
            .collect()
    }

    pub fn qc_lockout_for(&self, test_code: &str) -> Option<QcLockout> {
        self.active_qc_lockouts()
            .into_iter()
            .find(|l| l.test_code == test_code)
    }

    pub fn qc_lockout_message(lock: &QcLockout, action: &str) -> String {
        format!(
            "QC lockout: {} {} QC was rejected ({}) on {} — patient results for {} cannot be {} until acceptable QC is recorded at level {} after corrective action.",
            lock.test_code,
            lock.level,
            lock.rule_flags.join(", "),
            fmt_datetime(lock.received),
            lock.test_code,
            action,
            lock.level
        )
    }

    pub fn check_login(&self, name: &str, password: &str) -> Option<User> {
        self.users
            .iter()
            .find(|u| u.name == name && u.password_hash == hash_password(name, password))
            .cloned()
    }

    // ------------------------------------------------------------ persistence

    pub fn to_json(&self) -> Json {
        let c = &self.config;
        Json::obj(vec![
            ("galen_version", Json::s("3.1.0")),
            ("full", self.full.to_json()),
            (
                "config",
                Json::obj(vec![
                    ("lab_name", Json::s(&c.lab_name)),
                    ("lab_address", Json::s(&c.lab_address)),
                    ("lab_phone", Json::s(&c.lab_phone)),
                    ("lab_email", Json::s(&c.lab_email)),
                    ("market", Json::s(c.market.code())),
                    ("eu_country", Json::s(&c.eu_country)),
                    (
                        "tax_bp_override",
                        c.tax_bp_override.map(|v| Json::Num(v as f64)).unwrap_or(Json::Null),
                    ),
                    ("smtp_host", Json::s(&c.smtp_host)),
                    ("smtp_port", Json::Num(c.smtp_port as f64)),
                    ("smtp_from", Json::s(&c.smtp_from)),
                    ("delta_limit_pct", Json::Num(c.delta_limit_pct)),
                ]),
            ),
            ("next_id", Json::Num(self.next_id as f64)),
            ("accession_seq", Json::Num(self.accession_seq as f64)),
            ("invoice_seq", Json::Num(self.invoice_seq as f64)),
            (
                "patients",
                Json::Arr(
                    self.patients
                        .iter()
                        .map(|p| {
                            Json::obj(vec![
                                ("id", Json::Num(p.id as f64)),
                                ("mrn", Json::s(&p.mrn)),
                                ("name", Json::s(&p.name)),
                                ("dob", Json::s(&p.dob)),
                                ("sex", Json::s(&p.sex)),
                                ("phone", Json::s(&p.phone)),
                                ("email", Json::s(&p.email)),
                                ("address", Json::s(&p.address)),
                                ("national_id", Json::s(&p.national_id)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "doctors",
                Json::Arr(
                    self.doctors
                        .iter()
                        .map(|d| {
                            Json::obj(vec![
                                ("id", Json::Num(d.id as f64)),
                                ("name", Json::s(&d.name)),
                                ("provider_no", Json::s(&d.provider_no)),
                                ("clinic", Json::s(&d.clinic)),
                                ("email", Json::s(&d.email)),
                                ("phone", Json::s(&d.phone)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "tests",
                Json::Arr(self.tests.iter().map(test_to_json).collect()),
            ),
            (
                "orders",
                Json::Arr(
                    self.orders
                        .iter()
                        .map(|o| {
                            Json::obj(vec![
                                ("id", Json::Num(o.id as f64)),
                                ("accession", Json::s(&o.accession)),
                                ("patient_id", Json::Num(o.patient_id as f64)),
                                ("doctor_id", Json::Num(o.doctor_id as f64)),
                                (
                                    "test_codes",
                                    Json::Arr(o.test_codes.iter().map(|c| Json::s(c)).collect()),
                                ),
                                ("status", Json::s(o.status.key())),
                                ("priority", Json::s(&o.priority)),
                                ("clinical_notes", Json::s(&o.clinical_notes)),
                                ("created", Json::Num(o.created as f64)),
                                ("collected", Json::Num(o.collected as f64)),
                                ("centre_id", Json::Num(o.centre_id as f64)),
                                ("appointment_id", Json::Num(o.appointment_id as f64)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "results",
                Json::Arr(
                    self.results
                        .iter()
                        .map(|r| {
                            Json::obj(vec![
                                ("id", Json::Num(r.id as f64)),
                                ("order_id", Json::Num(r.order_id as f64)),
                                ("accession", Json::s(&r.accession)),
                                ("test_code", Json::s(&r.test_code)),
                                (
                                    "value",
                                    r.value.map(Json::Num).unwrap_or(Json::Null),
                                ),
                                ("text_value", Json::s(&r.text_value)),
                                ("unit", Json::s(&r.unit)),
                                ("flag", Json::s(&r.flag)),
                                ("status", Json::s(r.status.key())),
                                (
                                    "hold_reasons",
                                    Json::Arr(
                                        r.hold_reasons.iter().map(|h| Json::s(h)).collect(),
                                    ),
                                ),
                                ("analyzer", Json::s(&r.analyzer)),
                                ("source", Json::s(&r.source)),
                                ("raw_message", Json::s(&r.raw_message)),
                                ("received", Json::Num(r.received as f64)),
                                ("validated_by", Json::s(&r.validated_by)),
                                ("validated_at", Json::Num(r.validated_at as f64)),
                                (
                                    "delta_pct",
                                    r.delta_pct.map(Json::Num).unwrap_or(Json::Null),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "invoices",
                Json::Arr(
                    self.invoices
                        .iter()
                        .map(|i| {
                            Json::obj(vec![
                                ("id", Json::Num(i.id as f64)),
                                ("number", Json::s(&i.number)),
                                ("order_id", Json::Num(i.order_id as f64)),
                                ("patient_id", Json::Num(i.patient_id as f64)),
                                ("market", Json::s(&i.market)),
                                ("currency", Json::s(&i.currency)),
                                (
                                    "lines",
                                    Json::Arr(
                                        i.lines
                                            .iter()
                                            .map(|l| {
                                                Json::obj(vec![
                                                    ("test_code", Json::s(&l.test_code)),
                                                    ("description", Json::s(&l.description)),
                                                    ("billing_code", Json::s(&l.billing_code)),
                                                    (
                                                        "price_cents",
                                                        Json::Num(l.price_cents as f64),
                                                    ),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                                ("subtotal_cents", Json::Num(i.subtotal_cents as f64)),
                                ("tax_name", Json::s(&i.tax_name)),
                                ("tax_bp", Json::Num(i.tax_bp as f64)),
                                ("tax_cents", Json::Num(i.tax_cents as f64)),
                                ("total_cents", Json::Num(i.total_cents as f64)),
                                ("paid_cents", Json::Num(i.paid_cents as f64)),
                                ("status", Json::s(&i.status)),
                                ("payer", Json::s(&i.payer)),
                                ("created", Json::Num(i.created as f64)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "qc",
                Json::Arr(
                    self.qc
                        .iter()
                        .map(|q| {
                            Json::obj(vec![
                                ("id", Json::Num(q.id as f64)),
                                ("test_code", Json::s(&q.test_code)),
                                ("level", Json::s(&q.level)),
                                ("value", Json::Num(q.value)),
                                ("mean", Json::Num(q.mean)),
                                ("sd", Json::Num(q.sd)),
                                ("z", Json::Num(q.z)),
                                (
                                    "rule_flags",
                                    Json::Arr(q.rule_flags.iter().map(|f| Json::s(f)).collect()),
                                ),
                                ("analyzer", Json::s(&q.analyzer)),
                                ("received", Json::Num(q.received as f64)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "users",
                Json::Arr(
                    self.users
                        .iter()
                        .map(|u| {
                            Json::obj(vec![
                                ("name", Json::s(&u.name)),
                                ("role", Json::s(&u.role)),
                                ("password_hash", Json::s(&u.password_hash)),
                                ("departments", Json::Arr(u.departments.iter().map(|d| Json::s(d)).collect())),
                                ("centre_id", Json::Num(u.centre_id as f64)),
                                ("courier_id", Json::Num(u.courier_id as f64)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "audit",
                Json::Arr(
                    self.audit
                        .iter()
                        .map(|a| {
                            Json::obj(vec![
                                ("seq", Json::Num(a.seq as f64)),
                                ("ts", Json::Num(a.ts as f64)),
                                ("actor", Json::s(&a.actor)),
                                ("action", Json::s(&a.action)),
                                ("detail", Json::s(&a.detail)),
                                ("prev_hash", Json::s(&a.prev_hash)),
                                ("hash", Json::s(&a.hash)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "outbox",
                Json::Arr(
                    self.outbox
                        .iter()
                        .map(|o| {
                            Json::obj(vec![
                                ("id", Json::Num(o.id as f64)),
                                ("kind", Json::s(&o.kind)),
                                ("order_id", Json::Num(o.order_id as f64)),
                                ("recipient", Json::s(&o.recipient)),
                                ("subject", Json::s(&o.subject)),
                                ("status", Json::s(&o.status)),
                                ("created", Json::Num(o.created as f64)),
                            ])
                        })
                        .collect(),
                ),
            ),
        ])
    }

    pub fn from_json(v: &Json) -> Result<State, String> {
        let cfg = v.get("config").cloned().unwrap_or(Json::Null);
        let mut config = Config {
            lab_name: cfg.get("lab_name").map(|x| x.as_str().into()).unwrap_or_else(|| "Galen Laboratory".into()),
            lab_address: cfg.get("lab_address").map(|x| x.as_str().into()).unwrap_or_default(),
            lab_phone: cfg.get("lab_phone").map(|x| x.as_str().into()).unwrap_or_default(),
            lab_email: cfg.get("lab_email").map(|x| x.as_str().into()).unwrap_or_default(),
            market: Market::parse(cfg.get("market").map(|x| x.as_str()).unwrap_or("SG")),
            eu_country: cfg.get("eu_country").map(|x| x.as_str().into()).unwrap_or_default(),
            tax_bp_override: match cfg.get("tax_bp_override") {
                Some(Json::Num(n)) => Some(*n as i64),
                _ => None,
            },
            smtp_host: cfg.get("smtp_host").map(|x| x.as_str().into()).unwrap_or_default(),
            smtp_port: cfg.get("smtp_port").map(|x| x.as_i64() as u16).unwrap_or(25),
            smtp_from: cfg.get("smtp_from").map(|x| x.as_str().into()).unwrap_or_default(),
            delta_limit_pct: cfg.get("delta_limit_pct").map(|x| x.as_f64()).unwrap_or(50.0),
        };
        if config.smtp_port == 0 {
            config.smtp_port = 25;
        }
        let g = |o: &Json, k: &str| o.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
        let gi = |o: &Json, k: &str| o.get(k).map(|x| x.as_i64()).unwrap_or(0);
        let gf = |o: &Json, k: &str| o.get(k).map(|x| x.as_f64()).unwrap_or(0.0);
        let garr = |o: &Json, k: &str| -> Vec<String> {
            o.get(k)
                .map(|x| x.as_arr().iter().map(|i| i.as_str().to_string()).collect())
                .unwrap_or_default()
        };
        let mut st = State {
            config,
            next_id: gi(v, "next_id").max(1),
            accession_seq: gi(v, "accession_seq"),
            invoice_seq: gi(v, "invoice_seq"),
            patients: v
                .get("patients")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|p| Patient {
                            id: gi(p, "id"),
                            mrn: g(p, "mrn"),
                            name: g(p, "name"),
                            dob: g(p, "dob"),
                            sex: g(p, "sex"),
                            phone: g(p, "phone"),
                            email: g(p, "email"),
                            address: g(p, "address"),
                            national_id: g(p, "national_id"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            doctors: v
                .get("doctors")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|d| Doctor {
                            id: gi(d, "id"),
                            name: g(d, "name"),
                            provider_no: g(d, "provider_no"),
                            clinic: g(d, "clinic"),
                            email: g(d, "email"),
                            phone: g(d, "phone"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            tests: v
                .get("tests")
                .map(|a| a.as_arr().iter().map(test_from_json).collect())
                .unwrap_or_else(seed_catalogue),
            orders: v
                .get("orders")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|o| Order {
                            id: gi(o, "id"),
                            accession: g(o, "accession"),
                            patient_id: gi(o, "patient_id"),
                            doctor_id: gi(o, "doctor_id"),
                            test_codes: garr(o, "test_codes"),
                            status: OrderStatus::parse(&g(o, "status")),
                            priority: g(o, "priority"),
                            clinical_notes: g(o, "clinical_notes"),
                            created: gi(o, "created"),
                            collected: gi(o, "collected"),
                            centre_id: gi(o, "centre_id"),
                            appointment_id: gi(o, "appointment_id"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            results: v
                .get("results")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|r| LabResult {
                            id: gi(r, "id"),
                            order_id: gi(r, "order_id"),
                            accession: g(r, "accession"),
                            test_code: g(r, "test_code"),
                            value: match r.get("value") {
                                Some(Json::Num(n)) => Some(*n),
                                _ => None,
                            },
                            text_value: g(r, "text_value"),
                            unit: g(r, "unit"),
                            flag: g(r, "flag"),
                            status: ResultStatus::parse(&g(r, "status")),
                            hold_reasons: garr(r, "hold_reasons"),
                            analyzer: g(r, "analyzer"),
                            source: g(r, "source"),
                            raw_message: g(r, "raw_message"),
                            received: gi(r, "received"),
                            validated_by: g(r, "validated_by"),
                            validated_at: gi(r, "validated_at"),
                            delta_pct: match r.get("delta_pct") {
                                Some(Json::Num(n)) => Some(*n),
                                _ => None,
                            },
                        })
                        .collect()
                })
                .unwrap_or_default(),
            invoices: v
                .get("invoices")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|i| Invoice {
                            id: gi(i, "id"),
                            number: g(i, "number"),
                            order_id: gi(i, "order_id"),
                            patient_id: gi(i, "patient_id"),
                            market: g(i, "market"),
                            currency: g(i, "currency"),
                            lines: i
                                .get("lines")
                                .map(|l| {
                                    l.as_arr()
                                        .iter()
                                        .map(|x| InvoiceLine {
                                            test_code: g(x, "test_code"),
                                            description: g(x, "description"),
                                            billing_code: g(x, "billing_code"),
                                            price_cents: gi(x, "price_cents"),
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                            subtotal_cents: gi(i, "subtotal_cents"),
                            tax_name: g(i, "tax_name"),
                            tax_bp: gi(i, "tax_bp"),
                            tax_cents: gi(i, "tax_cents"),
                            total_cents: gi(i, "total_cents"),
                            paid_cents: gi(i, "paid_cents"),
                            status: g(i, "status"),
                            payer: g(i, "payer"),
                            created: gi(i, "created"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            qc: v
                .get("qc")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|q| QcResult {
                            id: gi(q, "id"),
                            test_code: g(q, "test_code"),
                            level: g(q, "level"),
                            value: gf(q, "value"),
                            mean: gf(q, "mean"),
                            sd: gf(q, "sd"),
                            z: gf(q, "z"),
                            rule_flags: garr(q, "rule_flags"),
                            analyzer: g(q, "analyzer"),
                            received: gi(q, "received"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            users: v
                .get("users")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|u| User {
                            name: g(u, "name"),
                            role: g(u, "role"),
                            password_hash: g(u, "password_hash"),
                            departments: garr(u, "departments"),
                            centre_id: gi(u, "centre_id"),
                            courier_id: gi(u, "courier_id"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            audit: v
                .get("audit")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|x| AuditEntry {
                            seq: gi(x, "seq"),
                            ts: gi(x, "ts"),
                            actor: g(x, "actor"),
                            action: g(x, "action"),
                            detail: g(x, "detail"),
                            prev_hash: g(x, "prev_hash"),
                            hash: g(x, "hash"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            outbox: v
                .get("outbox")
                .map(|a| {
                    a.as_arr()
                        .iter()
                        .map(|o| OutboxItem {
                            id: gi(o, "id"),
                            kind: g(o, "kind"),
                            order_id: gi(o, "order_id"),
                            recipient: g(o, "recipient"),
                            subject: g(o, "subject"),
                            status: g(o, "status"),
                            created: gi(o, "created"),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            full: crate::full::FullData::from_json(
                v.get("full").cloned().as_ref().unwrap_or(&Json::Null),
            ),
        };
        // Migration: merge missing seed departments/tests/panels/instruments/
        // centres into older databases without overwriting lab-edited values.
        for dept in crate::departments::seed_departments() {
            if !st.full.departments.iter().any(|d| d.code == dept.code) {
                st.full.departments.push(dept);
            }
        }
        for test in seed_catalogue() {
            if !st.tests.iter().any(|t| t.code == test.code) {
                st.tests.push(test);
            }
        }
        for panel in crate::departments::department_panels() {
            if !st.full.panels.iter().any(|p| p.code == panel.code) {
                st.full.panels.push(panel);
            }
        }
        for inst in crate::departments::department_instruments() {
            if !st.full.instruments.iter().any(|i| i.department == inst.department) {
                let mut inst = inst;
                inst.id = st.id();
                st.full.instruments.push(inst);
            }
        }
        if st.full.centres.is_empty() {
            st.full.centres = crate::collections::seed_centres();
        }
        if st.users.is_empty() {
            st.users.push(User {
                name: "admin".into(),
                role: "admin".into(),
                password_hash: hash_password("admin", "galen"),
                departments: vec!["ALL".into()],
                centre_id: 0,
                courier_id: 0,
            });
        }
        Ok(st)
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        let tmp = format!("{path}.tmp");
        let bak = format!("{path}.bak");
        std::fs::write(&tmp, self.to_json().to_string_pretty())
            .map_err(|e| format!("write {tmp}: {e}"))?;
        if std::path::Path::new(path).exists() {
            let _ = std::fs::copy(path, &bak);
        }
        std::fs::rename(&tmp, path).map_err(|e| format!("rename to {path}: {e}"))
    }

    pub fn load(path: &str) -> Result<State, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let v = crate::json::parse(&text)?;
                State::from_json(&v)
            }
            Err(_) => Ok(State::new_seeded()),
        }
    }
}

fn test_to_json(t: &TestDef) -> Json {
    Json::obj(vec![
        ("code", Json::s(&t.code)),
        ("name", Json::s(&t.name)),
        ("loinc", Json::s(&t.loinc)),
        ("unit", Json::s(&t.unit)),
        ("ref_low", Json::Num(t.ref_low)),
        ("ref_high", Json::Num(t.ref_high)),
        ("crit_low", Json::Num(t.crit_low)),
        ("crit_high", Json::Num(t.crit_high)),
        ("decimals", Json::Num(t.decimals as f64)),
        ("specimen", Json::s(&t.specimen)),
        ("price_cents", Json::Num(t.price_cents as f64)),
        (
            "billing_codes",
            Json::Obj(
                t.billing_codes
                    .iter()
                    .map(|(k, v)| (k.clone(), Json::s(v)))
                    .collect(),
            ),
        ),
        (
            "analyzer_codes",
            Json::Arr(t.analyzer_codes.iter().map(|c| Json::s(c)).collect()),
        ),
        (
            "unit_conversions",
            Json::Arr(
                t.unit_conversions
                    .iter()
                    .map(|(u, f)| Json::Arr(vec![Json::s(u), Json::Num(*f)]))
                    .collect(),
            ),
        ),
        ("department", Json::s(&t.department)),
        ("subsection", Json::s(&t.subsection)),
        ("result_type", Json::s(&t.result_type)),
        ("turnaround_hours", Json::Num(t.turnaround_hours as f64)),
        ("prep_instructions", Json::s(&t.prep_instructions)),
        ("stability_hours", Json::Num(t.stability_hours as f64)),
        ("send_away_lab", Json::s(&t.send_away_lab)),
    ])
}

fn test_from_json(v: &Json) -> TestDef {
    let g = |k: &str| v.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
    let gf = |k: &str| v.get(k).map(|x| x.as_f64()).unwrap_or(0.0);
    let mut billing = BTreeMap::new();
    if let Some(Json::Obj(m)) = v.get("billing_codes") {
        for (k, val) in m {
            billing.insert(k.clone(), val.as_str().to_string());
        }
    }
    TestDef {
        code: g("code"),
        name: g("name"),
        loinc: g("loinc"),
        unit: g("unit"),
        ref_low: gf("ref_low"),
        ref_high: gf("ref_high"),
        crit_low: gf("crit_low"),
        crit_high: gf("crit_high"),
        decimals: v.get("decimals").map(|x| x.as_i64() as u32).unwrap_or(2),
        specimen: g("specimen"),
        price_cents: v.get("price_cents").map(|x| x.as_i64()).unwrap_or(0),
        billing_codes: billing,
        analyzer_codes: v
            .get("analyzer_codes")
            .map(|a| a.as_arr().iter().map(|i| i.as_str().to_string()).collect())
            .unwrap_or_default(),
        unit_conversions: v
            .get("unit_conversions")
            .map(|a| {
                a.as_arr()
                    .iter()
                    .filter_map(|pair| {
                        let p = pair.as_arr();
                        if p.len() == 2 {
                            Some((p[0].as_str().to_string(), p[1].as_f64()))
                        } else {
                            None
                        }
                    })
                    .collect()
            })
            .unwrap_or_default(),
        department: {
            let d = g("department");
            if d.is_empty() { "BIOCHEM".into() } else { d }
        },
        subsection: g("subsection"),
        result_type: {
            let r = g("result_type");
            if r.is_empty() { "numeric".into() } else { r }
        },
        turnaround_hours: {
            let t = v.get("turnaround_hours").map(|x| x.as_i64()).unwrap_or(0);
            if t == 0 { 24 } else { t }
        },
        prep_instructions: g("prep_instructions"),
        stability_hours: {
            let s = v.get("stability_hours").map(|x| x.as_i64()).unwrap_or(0);
            if s == 0 { 72 } else { s }
        },
        send_away_lab: g("send_away_lab"),
    }
}

pub fn hash_password(user: &str, password: &str) -> String {
    // Salted, iterated SHA-256. Adequate for a local lab appliance login;
    // network exposure should still sit behind the lab LAN / reverse proxy.
    let mut h = format!("galen:{user}:{password}");
    for _ in 0..10_000 {
        h = sha256_hex(h.as_bytes());
    }
    h
}

pub fn money(cents: i64, currency: &str) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let c = cents.abs();
    format!("{sign}{currency} {}.{:02}", c / 100, c % 100)
}

pub fn fmt_value(v: f64, decimals: u32) -> String {
    format!("{:.*}", decimals as usize, v)
}

pub fn container_for(specimen: &str) -> &'static str {
    match specimen {
        "EDTA whole blood" => "EDTA tube (purple)",
        "Serum" => "Serum separator tube (gold/red)",
        "Plasma" | "EDTA plasma" => "EDTA plasma tube",
        "Citrated plasma" => "Citrate tube (blue)",
        "Urine" => "Sterile urine container",
        "Swab" => "Transport swab",
        "Blood culture" => "Blood culture bottles",
        "Faeces" => "Faeces pot",
        "Sputum" => "Sputum pot",
        "Formalin-fixed tissue" | "Tissue" => "Formalin pot",
        "Cervical sample" => "Liquid-based cytology vial",
        "Fluid" => "Sterile fluid pot",
        "FNA sample" => "Cytology vial/slides",
        "Semen" => "Sterile semen pot",
        "Hair" => "Hair custody envelope",
        "Oral fluid" => "Oral fluid collector",
        "Dried blood spot" => "Newborn screening card",
        "Capillary blood" => "Capillary/POCT device",
        "Whole blood" => "Heparin syringe/tube",
        "Saliva" => "Saliva collector",
        "CSF" => "CSF tubes",
        _ => "Specimen container",
    }
}

/// Seed catalogue for every pathology department. Reference intervals,
/// prices and billing codes are common adult starting points — every
/// laboratory MUST replace them with its own validated intervals, prices
/// and codes before clinical use. US CPT codes are examples to verify
/// against the current fee schedule; AU MBS / SG lab-fee / EU tariff items
/// are left for the lab to enter because item choice depends on the request.
pub fn seed_catalogue() -> Vec<TestDef> {
    crate::departments::department_catalogue()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_state() -> (State, i64, i64) {
        let mut st = State::new_seeded();
        let p = st.add_patient("admin", "Test Patient", "1980-01-01", "F", "", "p@example.com", "", "");
        let d = st.add_doctor("admin", "Dr Test", "123", "Clinic", "d@example.com", "");
        (st, p, d)
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0).0, 1970);
        assert_eq!(fmt_date(0), "1970-01-01");
        // 2027-01-02 00:00 UTC
        assert_eq!(fmt_date(1798848000), "2027-01-02");
    }

    #[test]
    fn result_flow_never_auto_releases() {
        let (mut st, p, d) = demo_state();
        let oid = st.add_order("admin", p, d, vec!["GLU".into(), "K".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        // Analyzer sends glucose in mg/dL: 90 mg/dL = 4.995 mmol/L.
        let rid = st
            .record_result("analyzer", &acc, "GLUC", "90", "mg/dL", "Mindray BS-480", "ASTM", "raw")
            .unwrap();
        let r = st.results.iter().find(|r| r.id == rid).unwrap();
        assert!((r.value.unwrap() - 4.995).abs() < 0.01);
        assert_eq!(r.status, ResultStatus::PendingReview);
        // Cannot report before validation of every test.
        assert_eq!(st.reportable_missing(oid), vec!["GLU", "K"]);
        assert!(st.mark_reported("admin", oid).is_err());
        // Reception cannot validate.
        assert!(st.validate_result("rec", "reception", rid).is_err());
        st.validate_result("sci", "scientist", rid).unwrap();
        assert_eq!(st.reportable_missing(oid), vec!["K"]);
    }

    #[test]
    fn critical_and_delta_hold() {
        let (mut st, p, d) = demo_state();
        let o1 = st.add_order("admin", p, d, vec!["K".into()], "Routine", "").unwrap();
        let a1 = st.order(o1).unwrap().accession.clone();
        let r1 = st.record_result("an", &a1, "K+", "4.0", "mmol/L", "cobas", "ASTM", "").unwrap();
        st.validate_result("sci", "scientist", r1).unwrap();
        let o2 = st.add_order("admin", p, d, vec!["K".into()], "Urgent", "").unwrap();
        let a2 = st.order(o2).unwrap().accession.clone();
        let r2 = st.record_result("an", &a2, "K+", "7.1", "mmol/L", "cobas", "ASTM", "").unwrap();
        let r = st.results.iter().find(|r| r.id == r2).unwrap();
        assert_eq!(r.flag, "HH");
        assert_eq!(r.status, ResultStatus::Held);
        assert!(r.hold_reasons.iter().any(|h| h.contains("critical")));
        assert!(r.hold_reasons.iter().any(|h| h.contains("delta")));
    }

    #[test]
    fn billing_markets() {
        for (market, expect_tax) in [(Market::Sg, 216), (Market::Au, 240), (Market::Us, 0)] {
            let (mut st, p, d) = demo_state();
            st.config.market = market;
            let oid = st.add_order("admin", p, d, vec!["GLU".into(), "CREA".into()], "Routine", "").unwrap();
            let inv_id = st.create_invoice("admin", oid, "Patient").unwrap();
            let inv = st.invoices.iter().find(|i| i.id == inv_id).unwrap().clone();
            assert_eq!(inv.subtotal_cents, 2400);
            assert_eq!(inv.tax_cents, expect_tax, "market {}", market.code());
            assert_eq!(inv.total_cents, 2400 + expect_tax);
            st.record_payment("admin", inv_id, inv.total_cents).unwrap();
            assert_eq!(st.invoices[0].status, "Paid");
        }
    }

    #[test]
    fn audit_chain_detects_tamper() {
        let (mut st, p, _d) = demo_state();
        assert!(st.verify_audit().is_ok());
        st.audit[1].detail = "tampered".into();
        assert!(st.verify_audit().is_err());
        let _ = p;
    }

    #[test]
    fn qc_westgard() {
        let mut st = State::new_seeded();
        st.record_qc("sci", "GLU", "L1", 5.0, 5.0, 0.2, "cobas").unwrap();
        let id = st.record_qc("sci", "GLU", "L1", 5.7, 5.0, 0.2, "cobas").unwrap();
        let q = st.qc.iter().find(|q| q.id == id).unwrap();
        assert!(q.rule_flags.iter().any(|f| f.contains("1-3s")));
    }

    #[test]
    fn qc_rejection_locks_validation_until_same_level_passes() {
        let (mut st, p, d) = demo_state();
        let oid = st.add_order("admin", p, d, vec!["GLU".into(), "K".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        let glu = st.record_result("an", &acc, "GLU", "5.1", "mmol/L", "sim", "SIMULATOR", "raw").unwrap();
        let k = st.record_result("an", &acc, "K", "4.2", "mmol/L", "sim", "SIMULATOR", "raw").unwrap();
        // Glucose L1 QC rejects (z = +3.5): GLU validation locks, K does not.
        st.record_qc("sci", "GLU", "L1", 5.7, 5.0, 0.2, "cobas").unwrap();
        assert_eq!(st.active_qc_lockouts().len(), 1);
        let err = st.validate_result("sci", "scientist", glu).unwrap_err();
        assert!(err.contains("QC lockout") && err.contains("GLU"), "{err}");
        st.validate_result("sci", "scientist", k).unwrap();
        // Acceptable QC at a different level does not clear L1's rejection.
        st.record_qc("sci", "GLU", "L2", 5.0, 5.0, 0.2, "cobas").unwrap();
        assert!(st.qc_lockout_for("GLU").is_some());
        assert!(st.validate_result("sci", "scientist", glu).is_err());
        // Acceptable repeat QC at the same level clears the lockout; the
        // swing back to the mean is recovery, not an R-4s rejection.
        st.record_qc("sci", "GLU", "L1", 5.0, 5.0, 0.2, "cobas").unwrap();
        assert!(st.active_qc_lockouts().is_empty());
        st.validate_result("sci", "scientist", glu).unwrap();
    }

    #[test]
    fn qc_rejection_after_validation_blocks_reporting_and_amendment() {
        let (mut st, p, d) = demo_state();
        let oid = st.add_order("admin", p, d, vec!["GLU".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        let rid = st.record_result("an", &acc, "GLU", "5.1", "mmol/L", "sim", "SIMULATOR", "raw").unwrap();
        st.validate_result("sci", "scientist", rid).unwrap();
        // QC rejects after validation: the report must not leave the lab,
        // and an amendment (which enters validated) is locked too.
        st.record_qc("sci", "GLU", "L1", 5.7, 5.0, 0.2, "cobas").unwrap();
        let err = st.mark_reported("admin", oid).unwrap_err();
        assert!(err.contains("QC lockout"), "{err}");
        assert!(st.amend_result("sci", "scientist", rid, "5.2", "transcription").is_err());
        // Acceptable repeat QC at the same level clears the lockout.
        st.record_qc("sci", "GLU", "L1", 5.1, 5.0, 0.2, "cobas").unwrap();
        assert!(st.active_qc_lockouts().is_empty());
        // A lone 1-2s warning is not a rejection and never locks.
        st.record_qc("sci", "K", "L1", 5.5, 5.0, 0.2, "cobas").unwrap();
        assert!(st.qc_lockout_for("K").is_none());
        st.mark_reported("admin", oid).unwrap();
    }

    #[test]
    fn persistence_roundtrip() {
        let (mut st, p, d) = demo_state();
        let oid = st.add_order("admin", p, d, vec!["GLU".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        st.record_result("an", &acc, "GLU", "5.1", "mmol/L", "sim", "SIMULATOR", "raw").unwrap();
        let json = st.to_json().to_string();
        let back = State::from_json(&crate::json::parse(&json).unwrap()).unwrap();
        assert_eq!(back.patients.len(), 1);
        assert_eq!(back.results.len(), 1);
        assert!(back.verify_audit().is_ok());
        assert!(back.tests.len() > 150);
    }
}
