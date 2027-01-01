//! Reports and documents: specimen labels (Code 128), patient/doctor
//! result reports, invoices, HL7 ORU export and FHIR R4 DiagnosticReport.
//! All are printable HTML (browser Print -> PDF) or plain interchange text.

use crate::barcode::{code128b_svg, escape_xml};
use crate::json::Json;
use crate::model::*;

pub fn esc(s: &str) -> String {
    escape_xml(s)
}

const DOC_CSS: &str = r#"
body{font-family:Georgia,'Times New Roman',serif;color:#1a2421;margin:40px auto;max-width:820px;padding:0 24px}
h1{font-size:26px;margin:0;color:#0d4f4a;letter-spacing:.5px}
h2{font-size:16px;color:#0d4f4a;border-bottom:2px solid #c9a227;padding-bottom:4px}
.meta{color:#444;font-size:13px;line-height:1.6}
table{width:100%;border-collapse:collapse;margin:16px 0;font-size:14px}
th{text-align:left;border-bottom:2px solid #0d4f4a;padding:6px 8px;color:#0d4f4a}
td{border-bottom:1px solid #ddd;padding:6px 8px}
.flag{font-weight:bold;color:#b00020}
.crit{background:#fdecea}
.foot{margin-top:28px;font-size:12px;color:#555;border-top:1px solid #ccc;padding-top:10px;line-height:1.6}
.tot td{font-weight:bold;border-top:2px solid #0d4f4a}
.right{text-align:right}
@media print{body{margin:0}.noprint{display:none}}
"#;

fn lab_header(st: &State) -> String {
    format!(
        "<h1>{}</h1><div class=\"meta\">{}{}{}</div>",
        esc(&st.config.lab_name),
        if st.config.lab_address.is_empty() {
            String::new()
        } else {
            format!("{}<br>", esc(&st.config.lab_address))
        },
        if st.config.lab_phone.is_empty() {
            String::new()
        } else {
            format!("{} &nbsp;", esc(&st.config.lab_phone))
        },
        esc(&st.config.lab_email),
    )
}

/// Printable specimen label(s) for an order: one per specimen type among
/// the ordered tests, each with Code 128 accession barcode.
pub fn label_html(st: &State, order_id: i64) -> Result<String, String> {
    let order = st.order(order_id).ok_or("unknown order")?;
    let patient = st.patient(order.patient_id).cloned().unwrap_or(Patient {
        id: 0,
        mrn: String::new(),
        name: "Unknown".into(),
        dob: String::new(),
        sex: String::new(),
        phone: String::new(),
        email: String::new(),
        address: String::new(),
        national_id: String::new(),
    });
    let mut specimens: Vec<String> = vec![];
    for code in &order.test_codes {
        if let Some(t) = st.test(code) {
            if !specimens.contains(&t.specimen) {
                specimens.push(t.specimen.clone());
            }
        }
    }
    if specimens.is_empty() {
        specimens.push("Specimen".into());
    }
    let mut labels = String::new();
    for spec in &specimens {
        labels.push_str(&format!(
            "<div class=\"label\"><div class=\"lname\">{}</div>\
             <div class=\"lmeta\">{} &nbsp; DOB {} &nbsp; {}</div>\
             <div class=\"lmeta\">{} &nbsp; {} &nbsp; {}</div>{}\
             <div class=\"lmeta\">Tests: {}</div></div>",
            esc(&patient.name),
            esc(&patient.mrn),
            esc(&patient.dob),
            esc(&patient.sex),
            esc(&order.accession),
            esc(spec),
            esc(&order.priority),
            code128b_svg(&order.accession, 2, 46),
            esc(&order.test_codes.join(" "))
        ));
    }
    Ok(format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Labels {}</title>\
         <style>body{{font-family:Arial,sans-serif;margin:20px}}\
         .label{{border:1px solid #333;border-radius:6px;padding:10px 14px;margin:0 0 14px;width:380px}}\
         .lname{{font-weight:bold;font-size:16px}}.lmeta{{font-size:12px;color:#333;margin:2px 0}}\
         @media print{{.noprint{{display:none}}}}</style></head><body>\
         <p class=\"noprint\"><button onclick=\"window.print()\">Print labels</button></p>{labels}</body></html>",
        esc(&order.accession)
    ))
}

/// Result report for patient or doctor. Only validated/reported results
/// appear; unvalidated tests are listed as pending, never with values.
pub fn report_html(st: &State, order_id: i64, audience: &str) -> Result<String, String> {
    let order = st.order(order_id).ok_or("unknown order")?.clone();
    let patient = st.patient(order.patient_id).cloned();
    let doctor = st.doctor(order.doctor_id).cloned();
    let mut rows = String::new();
    let mut validators: Vec<String> = vec![];
    for code in &order.test_codes {
        let t = match st.test(code) {
            Some(t) => t.clone(),
            None => continue,
        };
        let result = st.results.iter().rev().find(|r| {
            r.order_id == order_id
                && r.test_code == t.code
                && matches!(r.status, ResultStatus::Validated | ResultStatus::Reported)
        });
        match result {
            Some(r) => {
                if !r.validated_by.is_empty() && !validators.contains(&r.validated_by) {
                    validators.push(r.validated_by.clone());
                }
                let value = match r.value {
                    Some(v) => fmt_value(v, t.decimals),
                    None => esc(&r.text_value),
                };
                let crit = r.flag == "HH" || r.flag == "LL";
                rows.push_str(&format!(
                    "<tr{}><td>{}</td><td><strong>{}</strong></td><td>{}</td>\
                     <td class=\"flag\">{}</td><td>{} - {}</td></tr>",
                    if crit { " class=\"crit\"" } else { "" },
                    esc(&t.name),
                    value,
                    esc(&r.unit),
                    esc(&r.flag),
                    fmt_value(t.ref_low, t.decimals),
                    fmt_value(t.ref_high, t.decimals)
                ));
            }
            None => {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td colspan=\"4\"><em>Pending — not yet validated</em></td></tr>",
                    esc(&t.name)
                ));
            }
        }
    }
    let missing = st.reportable_missing(order_id);
    Ok(format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Report {}</title>\
         <style>{DOC_CSS}</style></head><body>{}\
         <h2>Pathology Report — {}</h2>\
         <div class=\"meta\">Patient: <strong>{}</strong> ({}) &nbsp; DOB {} &nbsp; {}<br>\
         Requesting doctor: {} {}<br>Accession: <strong>{}</strong> &nbsp; Collected: {} &nbsp; Priority: {}{}</div>\
         <table><tr><th>Test</th><th>Result</th><th>Unit</th><th>Flag</th><th>Reference interval</th></tr>{rows}</table>\
         <div class=\"foot\">Validated by: {}<br>{}\
         Reference intervals are this laboratory's configured intervals. \
         Flags: L/H outside reference interval, LL/HH critical. \
         This report contains laboratory results validated by a qualified professional; \
         it is not a diagnosis. Please discuss results with your doctor.<br>\
         {} accreditation. Generated by Galen (free pathology LIS).</div>\
         <p class=\"noprint\"><button onclick=\"window.print()\">Print / save PDF</button></p>\
         </body></html>",
        esc(&order.accession),
        lab_header(st),
        esc(audience),
        esc(patient.as_ref().map(|p| p.name.as_str()).unwrap_or("")),
        esc(patient.as_ref().map(|p| p.mrn.as_str()).unwrap_or("")),
        esc(patient.as_ref().map(|p| p.dob.as_str()).unwrap_or("")),
        esc(patient.as_ref().map(|p| p.sex.as_str()).unwrap_or("")),
        esc(doctor.as_ref().map(|d| d.name.as_str()).unwrap_or("")),
        esc(doctor.as_ref().map(|d| d.clinic.as_str()).unwrap_or("")),
        esc(&order.accession),
        fmt_datetime(order.collected),
        esc(&order.priority),
        if order.clinical_notes.is_empty() {
            String::new()
        } else {
            format!("<br>Clinical notes: {}", esc(&order.clinical_notes))
        },
        if validators.is_empty() {
            "—".to_string()
        } else {
            esc(&validators.join(", "))
        },
        if missing.is_empty() {
            String::new()
        } else {
            format!(
                "<strong>Interim report:</strong> {} test(s) still pending validation.<br>",
                missing.len()
            )
        },
        st.config.market.accreditation(),
    ))
}

pub fn invoice_html(st: &State, invoice_id: i64) -> Result<String, String> {
    let inv = st
        .invoices
        .iter()
        .find(|i| i.id == invoice_id)
        .ok_or("unknown invoice")?
        .clone();
    let patient = st.patient(inv.patient_id).cloned();
    let order = st.order(inv.order_id).cloned();
    let mut rows = String::new();
    for l in &inv.lines {
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"right\">{}</td></tr>",
            esc(&l.description),
            esc(&l.test_code),
            esc(&l.billing_code),
            money(l.price_cents, &inv.currency)
        ));
    }
    let balance = inv.total_cents - inv.paid_cents;
    Ok(format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{}</title>\
         <style>{DOC_CSS}</style></head><body>{}\
         <h2>Tax Invoice {}</h2>\
         <div class=\"meta\">Billed to: <strong>{}</strong> ({}) &nbsp; Payer: {}<br>\
         Accession: {} &nbsp; Date: {} &nbsp; Status: <strong>{}</strong></div>\
         <table><tr><th>Test</th><th>Code</th><th>{}</th><th class=\"right\">Amount</th></tr>{rows}\
         <tr><td colspan=\"3\">Subtotal</td><td class=\"right\">{}</td></tr>\
         <tr><td colspan=\"3\">{} ({:.2}%)</td><td class=\"right\">{}</td></tr>\
         <tr class=\"tot\"><td colspan=\"3\">Total</td><td class=\"right\">{}</td></tr>\
         <tr><td colspan=\"3\">Paid</td><td class=\"right\">{}</td></tr>\
         <tr class=\"tot\"><td colspan=\"3\">Balance due</td><td class=\"right\">{}</td></tr></table>\
         <div class=\"foot\">Market: {} &nbsp; Currency: {}. Billing codes and tax treatment \
         must be verified by the laboratory for its jurisdiction and payer contracts.</div>\
         <p class=\"noprint\"><button onclick=\"window.print()\">Print / save PDF</button></p>\
         </body></html>",
        esc(&inv.number),
        lab_header(st),
        esc(&inv.number),
        esc(patient.as_ref().map(|p| p.name.as_str()).unwrap_or("")),
        esc(patient.as_ref().map(|p| p.mrn.as_str()).unwrap_or("")),
        esc(&inv.payer),
        esc(order.as_ref().map(|o| o.accession.as_str()).unwrap_or("")),
        fmt_date(inv.created),
        esc(&inv.status),
        st.config.market.billing_code_label(),
        money(inv.subtotal_cents, &inv.currency),
        esc(&inv.tax_name),
        inv.tax_bp as f64 / 100.0,
        money(inv.tax_cents, &inv.currency),
        money(inv.total_cents, &inv.currency),
        money(inv.paid_cents, &inv.currency),
        money(balance, &inv.currency),
        esc(&inv.market),
        esc(&inv.currency),
    ))
}

/// HL7 v2 ORU^R01 export of validated results (doctor/EHR delivery).
pub fn hl7_oru(st: &State, order_id: i64) -> Result<String, String> {
    let order = st.order(order_id).ok_or("unknown order")?;
    let patient = st.patient(order.patient_id);
    let doctor = st.doctor(order.doctor_id);
    let (y, m, d, hh, mm, ss) = civil(now_unix());
    let ts = format!("{y:04}{m:02}{d:02}{hh:02}{mm:02}{ss:02}");
    let mut out = format!(
        "MSH|^~\\&|GALEN|{}|EHR|CLINIC|{ts}||ORU^R01|{}|P|2.5.1\r",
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
    out.push_str(&format!(
        "OBR|1||{}|LAB^Pathology|||{ts}|||||||||{}\r",
        order.accession,
        doctor.map(|d| d.name.replace(' ', "^")).unwrap_or_default()
    ));
    let mut seq = 0;
    for code in &order.test_codes {
        if let (Some(t), Some(r)) = (
            st.test(code),
            st.results.iter().rev().find(|r| {
                r.order_id == order_id
                    && &r.test_code == code
                    && matches!(r.status, ResultStatus::Validated | ResultStatus::Reported)
            }),
        ) {
            seq += 1;
            let value = match r.value {
                Some(v) => fmt_value(v, t.decimals),
                None => r.text_value.clone(),
            };
            out.push_str(&format!(
                "OBX|{seq}|NM|{}^{}^LN||{value}|{}|{}-{}|{}|||F\r",
                if t.loinc.is_empty() { t.code.as_str() } else { t.loinc.as_str() },
                t.name,
                r.unit,
                fmt_value(t.ref_low, t.decimals),
                fmt_value(t.ref_high, t.decimals),
                r.flag
            ));
        }
    }
    Ok(out)
}

/// FHIR R4 Bundle: DiagnosticReport + Observations (validated only).
pub fn fhir_bundle(st: &State, order_id: i64) -> Result<Json, String> {
    let order = st.order(order_id).ok_or("unknown order")?;
    let patient = st.patient(order.patient_id);
    let mut entries: Vec<Json> = vec![];
    let mut result_refs: Vec<Json> = vec![];
    for code in &order.test_codes {
        if let (Some(t), Some(r)) = (
            st.test(code),
            st.results.iter().rev().find(|r| {
                r.order_id == order_id
                    && &r.test_code == code
                    && matches!(r.status, ResultStatus::Validated | ResultStatus::Reported)
            }),
        ) {
            let obs_id = format!("obs-{}", r.id);
            result_refs.push(Json::obj(vec![(
                "reference",
                Json::s(&format!("Observation/{obs_id}")),
            )]));
            let mut obs = vec![
                ("resourceType", Json::s("Observation")),
                ("id", Json::s(&obs_id)),
                ("status", Json::s("final")),
                (
                    "code",
                    Json::obj(vec![(
                        "coding",
                        Json::Arr(vec![Json::obj(vec![
                            ("system", Json::s("http://loinc.org")),
                            ("code", Json::s(if t.loinc.is_empty() { &t.code } else { &t.loinc })),
                            ("display", Json::s(&t.name)),
                        ])]),
                    )]),
                ),
                (
                    "subject",
                    Json::obj(vec![(
                        "reference",
                        Json::s(&format!(
                            "Patient/{}",
                            patient.map(|p| p.mrn.as_str()).unwrap_or("unknown")
                        )),
                    )]),
                ),
                (
                    "referenceRange",
                    Json::Arr(vec![Json::obj(vec![
                        (
                            "low",
                            Json::obj(vec![
                                ("value", Json::Num(t.ref_low)),
                                ("unit", Json::s(&t.unit)),
                            ]),
                        ),
                        (
                            "high",
                            Json::obj(vec![
                                ("value", Json::Num(t.ref_high)),
                                ("unit", Json::s(&t.unit)),
                            ]),
                        ),
                    ])]),
                ),
            ];
            if let Some(v) = r.value {
                obs.push((
                    "valueQuantity",
                    Json::obj(vec![
                        ("value", Json::Num(v)),
                        ("unit", Json::s(&r.unit)),
                        ("system", Json::s("http://unitsofmeasure.org")),
                    ]),
                ));
            } else {
                obs.push(("valueString", Json::s(&r.text_value)));
            }
            if !r.flag.is_empty() {
                obs.push((
                    "interpretation",
                    Json::Arr(vec![Json::obj(vec![(
                        "coding",
                        Json::Arr(vec![Json::obj(vec![
                            (
                                "system",
                                Json::s(
                                    "http://terminology.hl7.org/CodeSystem/v3-ObservationInterpretation",
                                ),
                            ),
                            ("code", Json::s(&r.flag)),
                        ])]),
                    )])]),
                ));
            }
            entries.push(Json::obj(vec![("resource", Json::obj(obs))]));
        }
    }
    let report = Json::obj(vec![
        ("resourceType", Json::s("DiagnosticReport")),
        ("id", Json::s(&order.accession)),
        (
            "status",
            Json::s(if st.reportable_missing(order_id).is_empty() {
                "final"
            } else {
                "partial"
            }),
        ),
        (
            "code",
            Json::obj(vec![("text", Json::s("Pathology laboratory report"))]),
        ),
        (
            "subject",
            Json::obj(vec![(
                "reference",
                Json::s(&format!(
                    "Patient/{}",
                    patient.map(|p| p.mrn.as_str()).unwrap_or("unknown")
                )),
            )]),
        ),
        ("result", Json::Arr(result_refs)),
        (
            "performer",
            Json::Arr(vec![Json::obj(vec![(
                "display",
                Json::s(&st.config.lab_name),
            )])]),
        ),
    ]);
    entries.insert(0, Json::obj(vec![("resource", report)]));
    Ok(Json::obj(vec![
        ("resourceType", Json::s("Bundle")),
        ("type", Json::s("collection")),
        ("entry", Json::Arr(entries)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validated_state() -> (State, i64) {
        let mut st = State::new_seeded();
        let p = st.add_patient("admin", "Report Patient", "1985-03-04", "F", "", "r@example.com", "", "");
        let d = st.add_doctor("admin", "Dr Report", "9", "Clinic", "d@example.com", "");
        let oid = st.add_order("admin", p, d, vec!["GLU".into(), "K".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        let r = st.record_result("an", &acc, "GLU", "6.2", "mmol/L", "cobas", "ASTM", "").unwrap();
        st.validate_result("Dr Scientist", "scientist", r).unwrap();
        (st, oid)
    }

    #[test]
    fn report_hides_unvalidated_values() {
        let (st, oid) = validated_state();
        let html = report_html(&st, oid, "Patient").unwrap();
        assert!(html.contains("6.2"));
        assert!(html.contains("Pending — not yet validated")); // potassium
        assert!(html.contains("Interim report"));
        assert!(html.contains("not a diagnosis"));
    }

    #[test]
    fn label_has_barcode_and_accession() {
        let (st, oid) = validated_state();
        let html = label_html(&st, oid).unwrap();
        assert!(html.contains("<svg"));
        assert!(html.contains(&st.order(oid).unwrap().accession));
    }

    #[test]
    fn fhir_and_hl7_exports() {
        let (st, oid) = validated_state();
        let fhir = fhir_bundle(&st, oid).unwrap().to_string();
        assert!(fhir.contains("DiagnosticReport"));
        assert!(fhir.contains("1558-6")); // glucose LOINC
        assert!(fhir.contains("\"partial\""));
        let hl7 = hl7_oru(&st, oid).unwrap();
        assert!(hl7.starts_with("MSH|"));
        assert!(hl7.contains("OBX|1|NM|1558-6"));
    }

    #[test]
    fn invoice_document() {
        let (mut st, oid) = validated_state();
        let inv = st.create_invoice("admin", oid, "Patient").unwrap();
        let html = invoice_html(&st, inv).unwrap();
        assert!(html.contains("INV-000001"));
        assert!(html.contains("SGD"));
    }
}

// ------------------------------------------------------------ exports

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
fn csv_row(cells: &[String]) -> String {
    cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(",") + "\n"
}

pub fn export_csv(st: &State, kind: &str) -> Result<String, String> {
    let mut out = String::new();
    match kind {
        "patients" => {
            out.push_str("mrn,name,dob,sex,phone,email,address,national_id\n");
            for p in &st.patients {
                out.push_str(&csv_row(&[
                    p.mrn.clone(), p.name.clone(), p.dob.clone(), p.sex.clone(),
                    p.phone.clone(), p.email.clone(), p.address.clone(), p.national_id.clone(),
                ]));
            }
        }
        "orders" => {
            out.push_str("accession,patient_mrn,patient,doctor,tests,priority,status,created\n");
            for o in &st.orders {
                out.push_str(&csv_row(&[
                    o.accession.clone(),
                    st.patient(o.patient_id).map(|p| p.mrn.clone()).unwrap_or_default(),
                    st.patient(o.patient_id).map(|p| p.name.clone()).unwrap_or_default(),
                    st.doctor(o.doctor_id).map(|d| d.name.clone()).unwrap_or_default(),
                    o.test_codes.join(" "),
                    o.priority.clone(),
                    o.status.label().into(),
                    fmt_datetime(o.created),
                ]));
            }
        }
        "results" => {
            out.push_str("accession,patient,test,value,unit,flag,status,analyzer,source,received,validated_by\n");
            for r in &st.results {
                let patient = st
                    .order(r.order_id)
                    .and_then(|o| st.patient(o.patient_id))
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                out.push_str(&csv_row(&[
                    r.accession.clone(),
                    patient,
                    r.test_code.clone(),
                    r.value.map(|v| v.to_string()).unwrap_or_else(|| r.text_value.clone()),
                    r.unit.clone(),
                    r.flag.clone(),
                    r.status.label().into(),
                    r.analyzer.clone(),
                    r.source.clone(),
                    fmt_datetime(r.received),
                    r.validated_by.clone(),
                ]));
            }
        }
        "invoices" => {
            out.push_str("number,patient,payer,market,currency,subtotal,tax,total,paid,balance,status,created\n");
            for i in &st.invoices {
                out.push_str(&csv_row(&[
                    i.number.clone(),
                    st.patient(i.patient_id).map(|p| p.name.clone()).unwrap_or_default(),
                    i.payer.clone(),
                    i.market.clone(),
                    i.currency.clone(),
                    format!("{:.2}", i.subtotal_cents as f64 / 100.0),
                    format!("{:.2}", i.tax_cents as f64 / 100.0),
                    format!("{:.2}", i.total_cents as f64 / 100.0),
                    format!("{:.2}", i.paid_cents as f64 / 100.0),
                    format!("{:.2}", (i.total_cents - i.paid_cents) as f64 / 100.0),
                    i.status.clone(),
                    fmt_date(i.created),
                ]));
            }
        }
        "audit" => {
            out.push_str("seq,time,actor,action,detail,hash\n");
            for a in &st.audit {
                out.push_str(&csv_row(&[
                    a.seq.to_string(),
                    fmt_datetime(a.ts),
                    a.actor.clone(),
                    a.action.clone(),
                    a.detail.clone(),
                    a.hash.clone(),
                ]));
            }
        }
        "specimens" => {
            out.push_str("accession,specimen_type,container,status,location,collected_by,received_by,rejection_reason\n");
            for s in &st.full.specimens {
                out.push_str(&csv_row(&[
                    s.accession.clone(),
                    s.specimen_type.clone(),
                    s.container.clone(),
                    s.status.clone(),
                    s.location.clone(),
                    s.collected_by.clone(),
                    s.received_by.clone(),
                    s.rejection_reason.clone(),
                ]));
            }
        }
        _ => return Err(format!("unknown export {kind}")),
    }
    Ok(out)
}

/// Payer claim export per market pack. US produces an 837P-style segment
/// file for the lab's clearinghouse to map; AU/SG/EU produce claim CSVs
/// with the market billing codes. Galen does not submit claims itself and
/// does not certify payer compliance — the lab verifies before submission.
pub fn claim_export(st: &State) -> String {
    let market = st.config.market;
    let mut out = String::new();
    match market {
        Market::Us => {
            out.push_str("ISA*00*          *00*          *ZZ*GALEN          *ZZ*CLEARINGHOUSE   *260102*0900*^*00501*000000001*0*P*:~\n");
            out.push_str("GS*HC*GALEN*CLEARINGHOUSE*20260102*0900*1*X*005010X222A1~\n");
            out.push_str("ST*837*0001*005010X222A1~\n");
            for inv in st.invoices.iter().filter(|i| i.status != "Void") {
                let patient = st.patient(inv.patient_id);
                let order = st.order(inv.order_id);
                let doctor = order.and_then(|o| st.doctor(o.doctor_id));
                out.push_str(&format!(
                    "CLM*{}*{:.2}***11:B:1*Y*A*Y*I~\n",
                    inv.number,
                    inv.total_cents as f64 / 100.0
                ));
                out.push_str(&format!(
                    "NM1*QC*1*{}****MI*{}~\n",
                    patient.map(|p| p.name.replace(' ', "*")).unwrap_or_default(),
                    patient.map(|p| p.national_id.clone()).unwrap_or_default()
                ));
                if let Some(d) = doctor {
                    out.push_str(&format!("NM1*DN*2*{}*****XX*{}~\n", d.name, d.provider_no));
                }
                for (n, line) in inv.lines.iter().enumerate() {
                    out.push_str(&format!(
                        "LX*{}~\nSV1*HC:{}*{:.2}*UN*1***1~\n",
                        n + 1,
                        if line.billing_code.is_empty() { line.test_code.as_str() } else { line.billing_code.as_str() },
                        line.price_cents as f64 / 100.0
                    ));
                }
            }
            out.push_str("SE*999*0001~\nGE*1*1~\nIEA*1*000000001~\n");
        }
        _ => {
            out.push_str(&format!(
                "# Galen claim export market={} billing_code={} tax={}\n",
                market.code(),
                market.billing_code_label(),
                market.tax_name()
            ));
            out.push_str("invoice,accession,patient,patient_id,doctor,doctor_id,test,billing_code,amount,currency,payer\n");
            for inv in st.invoices.iter().filter(|i| i.status != "Void") {
                let patient = st.patient(inv.patient_id);
                let order = st.order(inv.order_id);
                let doctor = order.and_then(|o| st.doctor(o.doctor_id));
                for line in &inv.lines {
                    out.push_str(&csv_row(&[
                        inv.number.clone(),
                        order.map(|o| o.accession.clone()).unwrap_or_default(),
                        patient.map(|p| p.name.clone()).unwrap_or_default(),
                        patient.map(|p| p.national_id.clone()).unwrap_or_default(),
                        doctor.map(|d| d.name.clone()).unwrap_or_default(),
                        doctor.map(|d| d.provider_no.clone()).unwrap_or_default(),
                        line.test_code.clone(),
                        line.billing_code.clone(),
                        format!("{:.2}", line.price_cents as f64 / 100.0),
                        inv.currency.clone(),
                        inv.payer.clone(),
                    ]));
                }
            }
        }
    }
    out
}

/// Histopathology / microbiology / cytology case report.
pub fn case_report_html(st: &State, case_id: i64) -> Result<String, String> {
    let case = st
        .full
        .cases
        .iter()
        .find(|c| c.id == case_id)
        .ok_or("unknown case")?
        .clone();
    let patient = st.patient(case.patient_id).cloned();
    let doctor = st.doctor(case.doctor_id).cloned();
    let section = |title: &str, body: &str| -> String {
        if body.trim().is_empty() {
            String::new()
        } else {
            format!("<h2>{title}</h2><p>{}</p>", esc(body).replace('\n', "<br>"))
        }
    };
    Ok(format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>{} {}</title>\
         <style>{DOC_CSS}</style></head><body>{}\
         <h2>{} Report</h2>\
         <div class=\"meta\">Patient: <strong>{}</strong> ({}) DOB {}<br>\
         Requesting doctor: {}<br>Accession: <strong>{}</strong> Status: {}<br>\
         Specimen: {}<br>Clinical history: {}</div>\
         {}{}{}{}{}\
         <div class=\"foot\">Reported by: {} {}<br>\
         This report was authored and validated by a qualified professional. \
         Galen is workflow software and does not diagnose or interpret.<br>\
         {} accreditation. Generated by Galen (free pathology LIS).</div>\
         <p class=\"noprint\"><button onclick=\"window.print()\">Print / save PDF</button></p>\
         </body></html>",
        esc(&case.discipline),
        esc(&case.accession),
        lab_header(st),
        esc(&case.discipline),
        esc(patient.as_ref().map(|p| p.name.as_str()).unwrap_or("")),
        esc(patient.as_ref().map(|p| p.mrn.as_str()).unwrap_or("")),
        esc(patient.as_ref().map(|p| p.dob.as_str()).unwrap_or("")),
        esc(doctor.as_ref().map(|d| d.name.as_str()).unwrap_or("")),
        esc(&case.accession),
        esc(&case.status),
        esc(&case.specimen_description),
        esc(&case.clinical_history),
        section("Macroscopic", &case.macroscopic),
        section("Microscopic", &case.microscopic),
        section("Culture", &case.culture),
        section("Sensitivity", &case.sensitivity),
        section("Report", &case.report_text),
        esc(&case.reported_by),
        if case.reported_at > 0 { fmt_datetime(case.reported_at) } else { String::new() },
        st.config.market.accreditation(),
    ))
}

#[cfg(test)]
mod export_tests {
    use super::*;

    #[test]
    fn exports_and_claims() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P, Test", "1990-01-01", "F", "", "", "", "ID1");
        let d = st.add_doctor("a", "D", "NPI1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["GLU".into()], "Routine", "").unwrap();
        st.create_invoice("a", oid, "Insurer").unwrap();
        assert!(export_csv(&st, "patients").unwrap().contains("\"P, Test\""));
        assert!(export_csv(&st, "specimens").unwrap().contains("Serum"));
        // SG claim CSV
        assert!(claim_export(&st).contains("market=SG"));
        // US 837P-style
        st.config.market = Market::Us;
        // recreate invoice under US pack
        st.invoices.clear();
        st.create_invoice("a", oid, "Insurer").unwrap();
        let claim = claim_export(&st);
        assert!(claim.contains("SV1*HC:82947"), "{claim}");
    }
}
