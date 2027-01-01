//! GUI pages for departments, blood bank, referrals/toxicology custody,
//! collection centres, appointments and the pathology courier module.

use crate::collections::*;
use crate::model::*;
use crate::report::esc;
use std::collections::HashMap;

fn opts(items: &[(i64, String)], selected: i64) -> String {
    items
        .iter()
        .map(|(id, label)| {
            format!(
                "<option value=\"{id}\"{}>{}</option>",
                if *id == selected { " selected" } else { "" },
                esc(label)
            )
        })
        .collect()
}
fn patient_opts(st: &State) -> String {
    opts(
        &st.patients.iter().map(|p| (p.id, format!("{} ({})", p.name, p.mrn))).collect::<Vec<_>>(),
        0,
    )
}
fn doctor_opts(st: &State) -> String {
    opts(&st.doctors.iter().map(|d| (d.id, d.name.clone())).collect::<Vec<_>>(), 0)
}
fn centre_opts(st: &State, user: &str, role: &str) -> String {
    let visible = st.visible_centre_ids(user, role);
    opts(
        &st.full
            .centres
            .iter()
            .filter(|c| visible.as_ref().map(|v| v.contains(&c.id)).unwrap_or(true))
            .map(|c| (c.id, format!("{} — {}", c.code, c.name)))
            .collect::<Vec<_>>(),
        0,
    )
}
fn courier_opts(st: &State) -> String {
    opts(&st.full.couriers.iter().map(|c| (c.id, c.name.clone())).collect::<Vec<_>>(), 0)
}
fn vehicle_opts(st: &State) -> String {
    opts(
        &st.full
            .vehicles
            .iter()
            .map(|v| (v.id, format!("{} ({}, {})", v.registration, v.kind, v.temp_capability)))
            .collect::<Vec<_>>(),
        0,
    )
}
fn dept_opts(st: &State) -> String {
    st.full
        .departments
        .iter()
        .map(|d| format!("<option value=\"{}\">{} — {}</option>", esc(&d.code), esc(&d.code), esc(&d.name)))
        .collect()
}
fn f(form: &HashMap<String, String>, k: &str) -> String {
    form.get(k).cloned().unwrap_or_default()
}
fn fi(form: &HashMap<String, String>, k: &str) -> i64 {
    f(form, k).parse().unwrap_or(0)
}
fn split_codes(s: &str) -> Vec<String> {
    s.split([',', ' ', '\n'])
        .map(|c| c.trim().to_ascii_uppercase())
        .filter(|c| !c.is_empty())
        .collect()
}

// ---------------- Departments ----------------

pub fn departments_page(st: &State) -> String {
    let mut rows = String::new();
    for d in &st.full.departments {
        let s = st.department_stats(&d.code);
        rows.push_str(&format!(
            "<tr><td><a href=\"/department?code={}\"><strong>{}</strong></a></td><td>{}</td>\
             <td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}h</td><td>{}</td></tr>",
            esc(&d.code), esc(&d.name), esc(&d.supervisor), s.tests, s.panels, s.pending,
            if s.held > 0 { format!("<span class=\"held\">{}</span>", s.held) } else { "0".into() },
            s.overdue,
            s.avg_turnaround_hours.map(|v| format!("{v:.1}h")).unwrap_or_else(|| "—".into()),
            d.turnaround_hours, s.instruments
        ));
    }
    format!(
        "<div class=\"card\"><h2>Pathology departments ({})</h2>\
         <p><small>Every department is first-class: its own catalogue, panels, specimen types, \
         reference/critical ranges, QC, analyzer mapping, worklist, validation permissions, \
         reporting format and billing codes. Orders route and split by department. \
         Seed catalogues/ranges/prices/codes are starting points each laboratory must validate.</small></p>\
         <table><tr><th>Department</th><th>Supervisor</th><th>Tests</th><th>Panels</th><th>Pending</th>\
         <th>Held</th><th>Overdue orders</th><th>Avg turnaround</th><th>Target</th><th>Instruments</th></tr>{rows}</table></div>",
        st.full.departments.len()
    )
}

pub fn department_page(st: &State, code: &str) -> String {
    let Some(d) = st.department(code).cloned() else {
        return "<div class=\"card\">Unknown department.</div>".into();
    };
    let s = st.department_stats(&d.code);
    let mut work_rows = String::new();
    for (order, missing) in st.department_worklist(&d.code) {
        let overdue = now_unix() - order.created > d.turnaround_hours * 3600;
        work_rows.push_str(&format!(
            "<tr><td><a href=\"/order?id={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            order.id, esc(&order.accession),
            esc(st.patient(order.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
            esc(&missing.join(", ")), esc(&order.priority),
            if overdue { "<span class=\"held\">OVERDUE</span>" } else { "within target" }
        ));
    }
    let mut test_rows = String::new();
    for t in st.tests.iter().filter(|t| t.department == d.code) {
        test_rows.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{} - {} {}</td>\
             <td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&t.code), esc(&t.name), esc(&t.subsection), esc(&t.result_type),
            t.ref_low, t.ref_high, esc(&t.unit), esc(&t.specimen),
            esc(&t.analyzer_codes.join(", ")),
            money(t.price_cents, st.config.market.currency()),
            esc(t.billing_codes.get(st.config.market.code()).map(|x| x.as_str()).unwrap_or("— set —"))
        ));
    }
    let panels: String = st
        .full
        .panels
        .iter()
        .filter(|p| p.department == d.code)
        .map(|p| format!("<li><strong>{}</strong> {} — {}</li>", esc(&p.code), esc(&p.name), esc(&p.test_codes.join(", "))))
        .collect();
    let instruments: String = st
        .full
        .instruments
        .iter()
        .filter(|i| i.department == d.code)
        .map(|i| format!("<li>{} {} {} — {} ({})</li>", esc(&i.name), esc(&i.vendor), esc(&i.model), esc(&i.protocol), esc(&i.status)))
        .collect();
    let qc_rows: String = st
        .qc
        .iter()
        .filter(|q| st.test(&q.test_code).map(|t| t.department == d.code).unwrap_or(false))
        .rev()
        .take(20)
        .map(|q| format!("<tr><td>{}</td><td>{}</td><td>{:.2}</td><td>{}</td></tr>",
            esc(&q.test_code), esc(&q.level), q.z, esc(&q.rule_flags.join(" "))))
        .collect();
    format!(
        "<div class=\"card\"><h2>{} ({})</h2><p>{}</p>\
         <p>Supervisor: <strong>{}</strong> · Turnaround target: {}h · Avg turnaround: {} · \
         Pending: {} · Held: {} · Validated: {} · QC rejects: {}</p>\
         <p><small>Specimen types: {}. Reporting: {} Validation: {}</small></p>\
         <form method=\"post\" action=\"/department-supervisor\">\
         <input type=\"hidden\" name=\"code\" value=\"{}\">\
         <label>Department supervisor (named professional)</label><input name=\"supervisor\" value=\"{}\">\
         <button class=\"small\">Save supervisor</button></form></div>\
         <div class=\"card\"><h2>Department worklist / queue</h2>\
         <table><tr><th>Accession</th><th>Patient</th><th>Pending tests</th><th>Priority</th><th>Turnaround</th></tr>{work_rows}</table>\
         <p><a href=\"/worklist?department={}\">Download department ASTM worklist</a></p></div>\
         <div class=\"card\"><h2>Panels</h2><ul>{panels}</ul><h2>Instruments / interface mapping</h2><ul>{instruments}</ul></div>\
         <div class=\"card\"><h2>Test catalogue — {}</h2>\
         <table><tr><th>Code</th><th>Test</th><th>Subsection</th><th>Type</th><th>Reference</th><th>Specimen</th><th>Analyzer codes</th><th>Price</th><th>Billing</th></tr>{test_rows}</table></div>\
         <div class=\"card\"><h2>Recent QC</h2><table><tr><th>Test</th><th>Level</th><th>z</th><th>Westgard flags</th></tr>{qc_rows}</table></div>",
        esc(&d.name), esc(&d.code), esc(&d.description), esc(&d.supervisor),
        d.turnaround_hours,
        s.avg_turnaround_hours.map(|v| format!("{v:.1}h")).unwrap_or_else(|| "—".into()),
        s.pending, s.held, s.validated, s.qc_rejects,
        esc(&d.specimen_types.join(", ")), esc(&d.report_format), esc(&d.validation_rule),
        esc(&d.code), esc(&d.supervisor), esc(&d.code), esc(&d.name)
    )
}

// ---------------- Blood bank / referrals / custody ----------------

pub fn bloodbank_page(st: &State) -> String {
    let mut rows = String::new();
    for c in st.full.components.iter().rev() {
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/bloodbank\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"component_id\" value=\"{}\">\
             <select name=\"action\"><option value=\"reserve\">Reserve</option><option value=\"available\">Available</option>\
             <option value=\"transfused\">Transfused</option><option value=\"returned\">Returned</option>\
             <option value=\"discard\">Discard</option></select><button class=\"small\">Apply</button></form></td></tr>",
            esc(&c.unit_number), esc(&c.component_type), esc(&c.blood_group), esc(&c.expiry),
            esc(&c.status),
            esc(st.patient(c.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
            esc(&c.crossmatch_result),
            if c.issued_at > 0 { format!("{} by {} to {}", fmt_datetime(c.issued_at), esc(&c.issued_by), esc(&c.issued_to)) } else { String::new() },
            c.id
        ));
    }
    let comp_opts = opts(
        &st.full.components.iter().filter(|c| c.status == "Available" || c.status == "Reserved")
            .map(|c| (c.id, format!("{} {} {}", c.unit_number, c.component_type, c.blood_group))).collect::<Vec<_>>(),
        0,
    );
    format!(
        "<div class=\"card\"><h2>Blood bank / transfusion medicine</h2>\
         <p><small>Grouping, antibody screen/identification and crossmatch are catalogue tests \
         (ABORH, ABSCREEN, ABID, XMATCH, DAT). Component issue below is a traceability record: \
         Galen never decides compatibility — a qualified professional records the crossmatch \
         result and issues by name. Expired units cannot be issued.</small></p>\
         <table><tr><th>Unit</th><th>Component</th><th>Group</th><th>Expiry</th><th>Status</th>\
         <th>Patient</th><th>Crossmatch</th><th>Issue record</th><th>Action</th></tr>{rows}</table></div>\
         <div class=\"card\"><h2>Register component</h2><form method=\"post\" action=\"/bloodbank\">\
         <input type=\"hidden\" name=\"action\" value=\"add\">\
         <label>Unit number</label><input name=\"unit_number\" required>\
         <label>Component</label><select name=\"component_type\"><option>Red cells</option><option>Plasma</option>\
         <option>Platelets</option><option>Cryoprecipitate</option><option>Whole blood</option></select>\
         <label>Blood group</label><input name=\"blood_group\" placeholder=\"O RhD negative\">\
         <label>Expiry</label><input name=\"expiry\" type=\"date\"><br><button>Register unit</button></form></div>\
         <div class=\"card\"><h2>Issue component</h2><form method=\"post\" action=\"/bloodbank\">\
         <input type=\"hidden\" name=\"action\" value=\"issue\">\
         <label>Component</label><select name=\"component_id\">{comp_opts}</select>\
         <label>Patient</label><select name=\"patient_id\">{}</select>\
         <label>Order id (optional)</label><input name=\"order_id\" value=\"0\">\
         <label>Crossmatch / compatibility result (recorded by qualified professional)</label>\
         <input name=\"crossmatch\" required placeholder=\"Compatible\">\
         <label>Issued to (ward/theatre/person)</label><input name=\"issued_to\"><br>\
         <button class=\"gold\">Issue component</button></form></div>",
        patient_opts(st)
    )
}

pub fn referrals_page(st: &State) -> String {
    let mut rows = String::new();
    for r in st.full.referrals.iter().rev() {
        let overdue = r.expected_at > 0 && r.expected_at < now_unix() && r.received_at == 0;
        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/referral-action\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"referral_id\" value=\"{}\">\
             <input name=\"referral_lab\" placeholder=\"referral lab\" size=\"14\">\
             <input name=\"external_accession\" placeholder=\"external accession\" size=\"14\">\
             <select name=\"action\"><option value=\"send\">Dispatch</option>\
             <option value=\"received-lab\">Received at referral lab</option>\
             <option value=\"result-received\">Result received</option>\
             <option value=\"reported\">Reported</option></select>\
             <button class=\"small\">Apply</button></form></td></tr>",
            esc(&r.accession), esc(&r.test_code), esc(&r.referral_lab), esc(&r.external_accession),
            esc(&r.status), if overdue { " <span class=\"held\">OVERDUE</span>" } else { "" },
            if r.expected_at > 0 { fmt_date(r.expected_at) } else { "—".into() }, r.id
        ));
    }
    let mut custody_rows = String::new();
    for c in st.full.custody.iter().rev() {
        custody_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><small>{}</small></td>\
             <td><form method=\"post\" action=\"/custody-transfer\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"custody_id\" value=\"{}\">\
             <input name=\"to\" placeholder=\"transfer to\" size=\"12\">\
             <select name=\"status\"><option>In transit</option><option>Received</option>\
             <option>Opened for analysis</option><option>Closed</option></select>\
             <button class=\"small\">Transfer</button></form></td></tr>",
            esc(&c.accession), esc(&c.purpose), esc(&c.seal_number), esc(&c.status),
            esc(&c.collected_by), esc(&c.events.join(" | ")), c.id
        ));
    }
    let order_opts = opts(
        &st.orders.iter().rev().take(100).map(|o| (o.id, o.accession.clone())).collect::<Vec<_>>(), 0);
    format!(
        "<div class=\"card\"><h2>Referred / send-away tests</h2>\
         <p><small>Referred tests auto-create a dispatch record when ordered. Track dispatch, \
         expected return, result receipt and reporting; overdue referrals flag automatically.</small></p>\
         <table><tr><th>Accession</th><th>Test</th><th>Referral lab</th><th>External accession</th>\
         <th>Status</th><th>Expected</th><th>Action</th></tr>{rows}</table></div>\
         <div class=\"card\"><h2>Toxicology chain of custody</h2>\
         <p><small>Forensic/workplace custody requires identity check, consent, seal number and witness. \
         Every transfer is recorded; the chain must be unbroken from collection to analysis.</small></p>\
         <table><tr><th>Accession</th><th>Purpose</th><th>Seal</th><th>Status</th><th>Collected by</th><th>Events</th><th>Transfer</th></tr>{custody_rows}</table>\
         <h3>Seal a custody specimen</h3><form method=\"post\" action=\"/custody\">\
         <label>Order</label><select name=\"order_id\">{order_opts}</select>\
         <label>Purpose</label><select name=\"purpose\"><option>Workplace</option><option>Forensic</option>\
         <option>Clinical</option><option>Occupational</option></select>\
         <label>Seal number</label><input name=\"seal_number\" required>\
         <label>Witness</label><input name=\"witness\">\
         <label><input type=\"checkbox\" name=\"identity_checked\" value=\"1\"> Identity verified</label>\
         <label><input type=\"checkbox\" name=\"consent_recorded\" value=\"1\"> Consent recorded</label><br>\
         <button>Seal custody specimen</button></form></div>"
    )
}

// ---------------- Collection centres & appointments ----------------

pub fn centres_page(st: &State, user: &str, role: &str) -> String {
    let visible = st.visible_centre_ids(user, role);
    let mut rows = String::new();
    for c in st.full.centres.iter().filter(|c| visible.as_ref().map(|v| v.contains(&c.id)).unwrap_or(true)) {
        let s = st.centre_stats(c.id);
        rows.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{}-{} {}</td>\
             <td>{} min / cap {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&c.code), esc(&c.name), esc(&c.kind), esc(&c.address),
            esc(&c.open_time), esc(&c.close_time), esc(&c.open_days),
            c.slot_minutes, c.slot_capacity, esc(&c.services.join(", ")),
            esc(&c.staff.join(", ")), esc(&c.pickup_times.join(", ")),
            format!("booked {} · collected {} · no-show {} · walk-in {} · home {}",
                s.booked, s.collected, s.no_shows, s.walk_ins, s.home_visits),
            format!("wait {} · TAT {}",
                s.avg_wait_minutes.map(|v| format!("{v:.0} min")).unwrap_or_else(|| "—".into()),
                s.avg_turnaround_hours.map(|v| format!("{v:.1}h")).unwrap_or_else(|| "—".into()))
        ));
    }
    format!(
        "<div class=\"card\"><h2>Collection centres ({})</h2>\
         <p><small>Multiple sites with addresses, opening hours, services per site, collector rosters, \
         scheduled courier pickups, workload, waiting-time and turnaround reporting. \
         Centre staff logins only see their own site.</small></p>\
         <table><tr><th>Code</th><th>Centre</th><th>Type</th><th>Address</th><th>Hours</th><th>Slots</th>\
         <th>Services (departments)</th><th>Collector roster</th><th>Courier pickups</th><th>Workload</th><th>Wait / TAT</th></tr>{rows}</table></div>\
         <div class=\"card\"><h2>Add collection centre / hospital / clinic site</h2>\
         <form method=\"post\" action=\"/centres\">\
         <label>Code</label><input name=\"code\" required> <label>Name</label><input name=\"name\" required size=\"36\">\
         <label>Type</label><select name=\"kind\"><option>Collection centre</option><option>Central lab</option>\
         <option>Hospital</option><option>Clinic</option></select>\
         <label>Address</label><input name=\"address\" size=\"50\">\
         <label>Phone</label><input name=\"phone\"> <label>Email</label><input name=\"email\" size=\"30\">\
         <label>Open / close (HH:MM)</label><input name=\"open_time\" value=\"08:00\" size=\"6\"><input name=\"close_time\" value=\"17:00\" size=\"6\">\
         <label>Open days</label><input name=\"open_days\" value=\"Mon,Tue,Wed,Thu,Fri\" size=\"34\">\
         <label>Slot minutes / capacity per slot</label><input name=\"slot_minutes\" value=\"15\" size=\"4\"><input name=\"slot_capacity\" value=\"3\" size=\"4\">\
         <label>Services (department codes, comma separated; blank = all)</label><input name=\"services\" size=\"60\" placeholder=\"BIOCHEM,HAEM,COAG\">\
         <label>Collector roster (names, comma separated)</label><input name=\"staff\" size=\"50\">\
         <label>Courier pickup times (HH:MM, comma separated)</label><input name=\"pickup_times\" size=\"30\" placeholder=\"10:00,13:00,16:30\">\
         <label><input type=\"checkbox\" name=\"home_collection\" value=\"1\" checked> Home/mobile collection offered</label><br>\
         <button>Add centre</button></form></div>",
        st.full.centres.len()
    )
}

pub fn appointments_page(st: &State, user: &str, role: &str, date: &str) -> String {
    let visible = st.visible_centre_ids(user, role);
    let today = if date.is_empty() { fmt_date(now_unix()) } else { date.to_string() };
    let mut rows = String::new();
    let mut appts: Vec<&Appointment> = st
        .full
        .appointments
        .iter()
        .filter(|a| visible.as_ref().map(|v| v.contains(&a.centre_id)).unwrap_or(true))
        .collect();
    appts.sort_by_key(|a| (a.date.clone(), a.time.clone(), a.queue_number));
    for a in appts.iter().rev().take(200) {
        rows.push_str(&format!(
            "<tr><td>{} {}</td><td>{}</td><td>{}</td><td>{}</td><td><strong>{}</strong></td>\
             <td>{}</td><td><small>{}</small></td>\
             <td><form method=\"post\" action=\"/appointment-action\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"appointment_id\" value=\"{}\">\
             <select name=\"action\"><option value=\"check-in\">Check in</option><option value=\"collect\">Collect</option>\
             <option value=\"remind\">Send reminder</option><option value=\"reschedule\">Reschedule</option>\
             <option value=\"cancel\">Cancel</option><option value=\"no-show\">No-show</option></select>\
             <input name=\"new_date\" type=\"date\"> <input name=\"new_time\" type=\"time\">\
             <label><input type=\"checkbox\" name=\"identity_verified\" value=\"1\"> ID verified</label>\
             <label><input type=\"checkbox\" name=\"consent_recorded\" value=\"1\"> Consent</label>\
             <select name=\"doctor_id\"><option value=\"0\">— doctor —</option>{}</select>\
             <button class=\"small\">Apply</button></form></td></tr>",
            esc(&a.date), esc(&a.time), esc(&st.centre_name(a.centre_id)),
            esc(st.patient(a.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
            esc(&a.kind), esc(&a.status), esc(&a.test_codes.join(", ")),
            esc(&a.prep_instructions.replace('\n', "; ")), a.id, doctor_opts(st)
        ));
    }
    // Queue + home run sheet for the selected date.
    let mut queue_html = String::new();
    for c in st.full.centres.iter().filter(|c| visible.as_ref().map(|v| v.contains(&c.id)).unwrap_or(true)) {
        let q = st.centre_queue(c.id, &today);
        if !q.is_empty() {
            queue_html.push_str(&format!("<h3>Queue — {} ({today})</h3><ol>", esc(&c.name)));
            for a in q {
                queue_html.push_str(&format!(
                    "<li>{} {} — {} ({}, {})</li>",
                    esc(&a.time),
                    esc(st.patient(a.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                    esc(&a.status), esc(&a.priority), esc(&a.kind)
                ));
            }
            queue_html.push_str("</ol>");
        }
    }
    let home: String = st
        .home_run_sheet(&today, "")
        .iter()
        .map(|a| format!(
            "<li>{} {} — {} at {} (collector {}) tests {}</li>",
            esc(&a.time),
            esc(st.patient(a.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
            esc(&a.status), esc(&a.address), esc(&a.collector), esc(&a.test_codes.join(", "))
        ))
        .collect();
    format!(
        "<div class=\"card\"><h2>Appointments &amp; scheduling</h2>\
         <p><small>Booking enforces opening hours/days, slot alignment, slot capacity, \
         double-booking prevention and services offered per site. Fasting/preparation \
         instructions are generated per test. Check-in records identity verification and \
         consent; collection creates the order and barcoded specimens.</small></p>\
         <form method=\"get\" action=\"/appointments\"><label>Date for queue / home run sheet</label>\
         <input name=\"date\" type=\"date\" value=\"{today}\"><button class=\"small\">Show</button></form>\
         {queue_html}<h3>Home/mobile collection run sheet ({today})</h3><ol>{home}</ol></div>\
         <div class=\"card\"><h2>Book appointment / home visit</h2>\
         <form method=\"post\" action=\"/appointments\">\
         <label>Patient</label><select name=\"patient_id\">{}</select>\
         <label>Centre</label><select name=\"centre_id\">{}</select>\
         <label>Date</label><input name=\"date\" type=\"date\" required>\
         <label>Time</label><input name=\"time\" type=\"time\" required>\
         <label>Type</label><select name=\"kind\"><option>Centre</option><option>Home visit</option></select>\
         <label>Tests / panels (codes, comma separated)</label><input name=\"test_codes\" size=\"44\" placeholder=\"FBC,EUC\" required>\
         <label>Collector</label><input name=\"collector\">\
         <label>Home visit address</label><input name=\"address\" size=\"50\">\
         <label>Priority</label><select name=\"priority\"><option>Routine</option><option>Urgent</option><option>STAT</option></select><br>\
         <button class=\"gold\">Book appointment</button></form>\
         <h3>Walk-in</h3><form method=\"post\" action=\"/walkin\">\
         <label>Patient</label><select name=\"patient_id\">{}</select>\
         <label>Centre</label><select name=\"centre_id\">{}</select>\
         <label>Tests / panels</label><input name=\"test_codes\" size=\"36\" required>\
         <label>Priority</label><select name=\"priority\"><option>Routine</option><option>Urgent</option><option>STAT</option></select>\
         <button>Register walk-in (joins queue)</button></form></div>\
         <div class=\"card\"><h2>Appointments</h2>\
         <table><tr><th>When</th><th>Centre</th><th>Patient</th><th>Type</th><th>Status</th><th>Tests</th><th>Preparation</th><th>Action</th></tr>{rows}</table></div>",
        patient_opts(st), centre_opts(st, user, role), patient_opts(st), centre_opts(st, user, role)
    )
}

// ---------------- Couriers ----------------

pub fn couriers_page(st: &State) -> String {
    let mut courier_rows = String::new();
    for c in &st.full.couriers {
        let s = st.courier_stats(c.id);
        courier_rows.push_str(&format!(
            "<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td>{} runs ({} completed), {} stops, {} picked/delivered, {} failed, on-time {}, {} incidents</td></tr>",
            esc(&c.name), esc(&c.phone), esc(&c.licence), esc(&c.roster), esc(&c.status),
            s.runs, s.completed_runs, s.stops, s.picked_up, s.failed,
            s.on_time_pct.map(|v| format!("{v:.0}%")).unwrap_or_else(|| "—".into()), s.incidents
        ));
    }
    let vehicle_rows: String = st
        .full
        .vehicles
        .iter()
        .map(|v| format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(&v.registration), esc(&v.kind), esc(&v.temp_capability), esc(&v.status)))
        .collect();
    let mut run_rows = String::new();
    for r in st.full.runs.iter().rev().take(100) {
        run_rows.push_str(&format!(
            "<tr><td><a href=\"/run?id={}\">Run {}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{} stops</td></tr>",
            r.id, r.id, esc(&r.date), esc(&r.route_name), esc(&st.courier_name(r.courier_id)),
            esc(&r.status), r.stops.len()
        ));
    }
    let alerts: String = st
        .stability_alerts(2)
        .iter()
        .map(|(s, deadline)| format!(
            "<div class=\"err\">Stability late-risk: specimen {} ({}, {}) deadline {} — status {}</div>",
            esc(&s.accession), esc(&s.department), esc(&s.specimen_type),
            fmt_datetime(*deadline), esc(&s.status)
        ))
        .collect();
    let incidents: String = st
        .full
        .incidents
        .iter()
        .rev()
        .take(50)
        .map(|i| format!("<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            fmt_datetime(i.created), esc(&i.kind), esc(&i.accession), esc(&i.reason), esc(&i.reported_by)))
        .collect();
    format!(
        "{alerts}<div class=\"card\"><h2>Pathology couriers</h2>\
         <p><small>Dedicated courier module: driver registry and rosters, vehicles, routes and runs \
         between collection centres, hospitals, clinics and the central lab, scheduled pickup windows \
         plus urgent/STAT requests, route order by pickup window and specimen stability deadline, \
         barcode scan at every handover, sealed-bag manifests, temperature excursion flags, \
         proof of pickup/delivery, incidents and on-time reporting. Courier logins only see \
         their own runs and specimens, never patient results.</small></p>\
         <table><tr><th>Courier</th><th>Phone</th><th>Licence</th><th>Roster</th><th>Status</th><th>Workload / on-time</th></tr>{courier_rows}</table>\
         <h3>Add courier</h3><form method=\"post\" action=\"/couriers\">\
         <input type=\"hidden\" name=\"action\" value=\"add-courier\">\
         <input name=\"name\" placeholder=\"Name\" required> <input name=\"phone\" placeholder=\"Phone\">\
         <input name=\"licence\" placeholder=\"Licence\"> <input name=\"roster\" placeholder=\"Roster e.g. Mon-Fri 07:00-15:00\" size=\"30\">\
         <button>Add courier</button></form>\
         <h3>Vehicles</h3><table><tr><th>Registration</th><th>Type</th><th>Temperature capability</th><th>Status</th></tr>{vehicle_rows}</table>\
         <form method=\"post\" action=\"/couriers\"><input type=\"hidden\" name=\"action\" value=\"add-vehicle\">\
         <input name=\"registration\" placeholder=\"Registration\" required>\
         <select name=\"kind\"><option>Motorbike</option><option>Car</option><option>Van</option></select>\
         <select name=\"temp_capability\"><option>Ambient</option><option>Refrigerated</option><option>Frozen</option><option>Dry ice</option></select>\
         <button>Add vehicle</button></form></div>\
         <div class=\"card\"><h2>Courier runs</h2>\
         <table><tr><th>Run</th><th>Date</th><th>Route</th><th>Courier</th><th>Status</th><th>Stops</th></tr>{run_rows}</table>\
         <h3>Schedule today's centre pickups</h3><form method=\"post\" action=\"/couriers\">\
         <input type=\"hidden\" name=\"action\" value=\"schedule\">\
         <label>Courier</label><select name=\"courier_id\">{}</select>\
         <label>Vehicle</label><select name=\"vehicle_id\"><option value=\"0\">— none —</option>{}</select>\
         <label>Date</label><input name=\"date\" type=\"date\" value=\"{}\">\
         <button>Create scheduled pickup runs</button></form>\
         <h3>Urgent / STAT pickup request</h3><form method=\"post\" action=\"/couriers\">\
         <input type=\"hidden\" name=\"action\" value=\"stat\">\
         <label>Courier</label><select name=\"courier_id\">{}</select>\
         <label>Vehicle</label><select name=\"vehicle_id\"><option value=\"0\">— none —</option>{}</select>\
         <label>Pickup site</label><select name=\"centre_id\">{}</select>\
         <label>Location name (hospital/clinic if not a centre)</label><input name=\"location_name\" size=\"36\">\
         <label>Address</label><input name=\"address\" size=\"44\">\
         <label>Priority</label><select name=\"priority\"><option>STAT</option><option>Urgent</option></select>\
         <button class=\"gold\">Request urgent pickup</button></form>\
         <h3>Custom route run</h3><form method=\"post\" action=\"/couriers\">\
         <input type=\"hidden\" name=\"action\" value=\"run\">\
         <label>Courier</label><select name=\"courier_id\">{}</select>\
         <label>Vehicle</label><select name=\"vehicle_id\"><option value=\"0\">— none —</option>{}</select>\
         <label>Date</label><input name=\"date\" type=\"date\" value=\"{}\">\
         <label>Route name</label><input name=\"route_name\" size=\"36\">\
         <label>Stops, one per line: location | address | window start HH:MM | window end HH:MM | priority</label>\
         <textarea name=\"stops\" rows=\"4\" placeholder=\"Example Hospital | 1 Road | 09:00 | 09:30 | Routine\"></textarea><br>\
         <button>Create run (stops auto-ordered by priority, stability, window)</button></form></div>\
         <div class=\"card\"><h2>Transport incidents</h2>\
         <table><tr><th>Time</th><th>Kind</th><th>Accession</th><th>Reason</th><th>Reported by</th></tr>{incidents}</table></div>",
        courier_opts(st), vehicle_opts(st), fmt_date(now_unix()),
        courier_opts(st), vehicle_opts(st), centre_opts(st, "", "admin"),
        courier_opts(st), vehicle_opts(st), fmt_date(now_unix())
    )
}

pub fn run_page(st: &State, user: &str, role: &str, run_id: i64) -> String {
    let Some(run) = st.full.runs.iter().find(|r| r.id == run_id).cloned() else {
        return "<div class=\"card\">Unknown run.</div>".into();
    };
    if role == "courier" && !st.visible_runs(user, role).iter().any(|r| r.id == run_id) {
        return "<div class=\"card\">Couriers can only see their own runs.</div>".into();
    }
    let mut stop_rows = String::new();
    for s in &run.stops {
        stop_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}-{}{}</td><td>{}</td><td>{}</td><td>{}</td>\
             <td><form method=\"post\" action=\"/run-action\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"run_id\" value=\"{}\"><input type=\"hidden\" name=\"stop_seq\" value=\"{}\">\
             <select name=\"action\"><option value=\"stop-picked\">Picked up</option>\
             <option value=\"stop-delivered\">Delivered</option><option value=\"stop-failed\">Failed</option></select>\
             <input name=\"proof_name\" placeholder=\"proof: name\" size=\"14\">\
             <input name=\"fail_reason\" placeholder=\"delay/failure reason\" size=\"16\">\
             <button class=\"small\">Record</button></form></td></tr>",
            s.seq, esc(&s.location_name), esc(&s.address), esc(&s.window_start), esc(&s.window_end),
            if s.stability_deadline > 0 {
                format!("<br><small>stability by {}</small>", fmt_datetime(s.stability_deadline))
            } else { String::new() },
            esc(&s.priority), esc(&s.status),
            if s.arrived_at > 0 {
                format!("{} proof {}{}", fmt_datetime(s.arrived_at), esc(&s.proof_name),
                    if s.fail_reason.is_empty() { String::new() } else { format!(" — {}", esc(&s.fail_reason)) })
            } else { String::new() },
            run.id, s.seq
        ));
    }
    let mut bag_html = String::new();
    for b in st.full.bags.iter().filter(|b| b.run_id == run.id) {
        let missing: Vec<&String> = b.expected_accessions.iter()
            .filter(|a| !b.specimen_accessions.contains(a)).collect();
        bag_html.push_str(&format!(
            "<div class=\"card\"><h3>Bag {} — seal {} — {} — {}{}</h3>\
             <p>Manifest (scanned): {}<br>Expected: {}{}<br>\
             Pickup: {} {} · Delivery: {} received by {} · Condition: {} · Temperature: {}</p>\
             <p><small>{}</small></p>\
             <form method=\"post\" action=\"/scan-pickup\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"bag_id\" value=\"{}\">\
             <input name=\"accession\" placeholder=\"scan specimen accession/barcode\" size=\"30\" required>\
             <input name=\"proof_name\" placeholder=\"handed over by\" size=\"16\">\
             <button class=\"small\">Scan pickup (centre → courier)</button></form> \
             <form method=\"post\" action=\"/scan-delivery\" style=\"display:inline\">\
             <input type=\"hidden\" name=\"bag_id\" value=\"{}\">\
             <input name=\"received_by\" placeholder=\"received by (lab)\" size=\"16\" required>\
             <input name=\"temp_c\" placeholder=\"temp °C\" size=\"8\">\
             <input name=\"condition\" placeholder=\"condition on arrival\" size=\"18\">\
             <button class=\"small gold\">Scan delivery (courier → lab)</button></form></div>",
            esc(&b.barcode), esc(&b.seal_number), esc(&b.temp_requirement), esc(&b.status),
            if b.excursion { " <span class=\"held\">TEMPERATURE EXCURSION</span>" } else { "" },
            esc(&b.specimen_accessions.join(", ")), esc(&b.expected_accessions.join(", ")),
            if missing.is_empty() { String::new() } else {
                format!("<br><span class=\"held\">Missing from manifest: {}</span>",
                    esc(&missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")))
            },
            if b.picked_up_at > 0 { fmt_datetime(b.picked_up_at) } else { "—".into() }, esc(&b.picked_up_by),
            if b.delivered_at > 0 { fmt_datetime(b.delivered_at) } else { "—".into() }, esc(&b.received_by),
            esc(&b.condition_on_arrival),
            b.temp_recorded.map(|t| format!("{t} °C")).unwrap_or_else(|| "not recorded".into()),
            esc(&b.events.join(" | ")), b.id, b.id
        ));
    }
    format!(
        "<div class=\"card\"><h2>Run {} — {} ({})</h2>\
         <p>Courier: <strong>{}</strong> · Status: <strong>{}</strong></p>\
         <form method=\"post\" action=\"/run-action\" style=\"display:inline\">\
         <input type=\"hidden\" name=\"run_id\" value=\"{}\">\
         <button name=\"action\" value=\"start\">Start run</button> \
         <button class=\"gold\" name=\"action\" value=\"complete\">Complete run</button></form>\
         <table><tr><th>#</th><th>Stop</th><th>Address</th><th>Pickup window</th><th>Priority</th><th>Status</th><th>Proof</th><th>Record</th></tr>{stop_rows}</table></div>\
         {bag_html}\
         <div class=\"card\"><h2>Seal a transport bag/box for this run</h2>\
         <form method=\"post\" action=\"/bag\">\
         <input type=\"hidden\" name=\"run_id\" value=\"{}\">\
         <label>Seal number</label><input name=\"seal_number\" required>\
         <label>Temperature requirement</label><select name=\"temp_requirement\">\
         <option>Ambient</option><option>Refrigerated</option><option>Frozen</option><option>Dry ice</option></select>\
         <label>Expected specimen accessions (comma separated)</label><input name=\"expected\" size=\"50\"><br>\
         <button>Seal bag</button></form>\
         <h3>Record transport incident</h3><form method=\"post\" action=\"/incident\">\
         <input type=\"hidden\" name=\"run_id\" value=\"{}\">\
         <label>Kind</label><select name=\"kind\"><option>Lost</option><option>Damaged</option>\
         <option>Delayed</option><option>Failed pickup</option><option>Temperature excursion</option></select>\
         <label>Specimen accession</label><input name=\"accession\">\
         <label>Reason</label><input name=\"reason\" size=\"50\" required>\
         <button>Record incident</button></form></div>",
        run.id, esc(&run.route_name), esc(&run.date), esc(&st.courier_name(run.courier_id)),
        esc(&run.status), run.id, run.id, run.id
    )
}

pub fn courier_home_page(st: &State, user: &str) -> String {
    let runs = st.visible_runs(user, "courier");
    let mut rows = String::new();
    for r in &runs {
        let bags: Vec<String> = st.full.bags.iter().filter(|b| b.run_id == r.id)
            .map(|b| format!("{}: {}", b.barcode, b.specimen_accessions.join(", "))).collect();
        rows.push_str(&format!(
            "<tr><td><a href=\"/run?id={}\">Run {}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            r.id, r.id, esc(&r.date), esc(&r.route_name), esc(&r.status), esc(&bags.join(" | "))
        ));
    }
    let alerts: String = st.stability_alerts(2).iter()
        .map(|(s, d)| format!("<div class=\"err\">Stability late-risk: {} deadline {}</div>",
            esc(&s.accession), fmt_datetime(*d)))
        .collect();
    format!(
        "{alerts}<div class=\"card\"><h2>My courier runs</h2>\
         <p><small>You only see your own runs and specimens. Patient results are never shown to couriers.</small></p>\
         <table><tr><th>Run</th><th>Date</th><th>Route</th><th>Status</th><th>Bags / specimens</th></tr>{rows}</table></div>"
    )
}

// ---------------- POST handlers ----------------

pub fn handle_post(
    st: &mut State, user: &str, role: &str, path: &str,
    form: &HashMap<String, String>,
) -> Result<(String, String), String> {
    // Returns (redirect_to, message)
    match path {
        "/department-supervisor" => {
            if role != "admin" {
                return Err("Only admin can set department supervisors.".into());
            }
            let code = f(form, "code");
            let d = st.full.departments.iter_mut().find(|d| d.code == code).ok_or("unknown department")?;
            d.supervisor = f(form, "supervisor");
            st.audit(user, "department.supervisor", &code);
            Ok((format!("/department?code={code}"), "Supervisor saved.".into()))
        }
        "/bloodbank" => {
            match f(form, "action").as_str() {
                "add" => {
                    st.add_component(user, &f(form, "unit_number"), &f(form, "component_type"),
                        &f(form, "blood_group"), &f(form, "expiry"))?;
                    Ok(("/bloodbank".into(), "Component registered.".into()))
                }
                "issue" => {
                    st.issue_component(user, role, fi(form, "component_id"), fi(form, "patient_id"),
                        fi(form, "order_id"), &f(form, "crossmatch"), &f(form, "issued_to"))?;
                    Ok(("/bloodbank".into(), "Component issued with traceability record.".into()))
                }
                action => {
                    st.component_action(user, fi(form, "component_id"), action)?;
                    Ok(("/bloodbank".into(), "Component updated.".into()))
                }
            }
        }
        "/referral-action" => {
            st.referral_action(user, fi(form, "referral_id"), &f(form, "action"),
                &f(form, "referral_lab"), &f(form, "external_accession"))?;
            Ok(("/referrals".into(), "Referral updated.".into()))
        }
        "/custody" => {
            st.add_custody(user, fi(form, "order_id"), &f(form, "purpose"), &f(form, "seal_number"),
                f(form, "identity_checked") == "1", f(form, "consent_recorded") == "1", &f(form, "witness"))?;
            Ok(("/referrals".into(), "Custody specimen sealed.".into()))
        }
        "/custody-transfer" => {
            st.custody_transfer(user, fi(form, "custody_id"), &f(form, "to"), &f(form, "status"))?;
            Ok(("/referrals".into(), "Custody transfer recorded.".into()))
        }
        "/centres" => {
            let services = split_codes(&f(form, "services"));
            let centre = CollectionCentre {
                id: 0, code: f(form, "code").to_ascii_uppercase(), name: f(form, "name"),
                kind: f(form, "kind"), address: f(form, "address"), phone: f(form, "phone"),
                email: f(form, "email"), open_time: f(form, "open_time"), close_time: f(form, "close_time"),
                open_days: f(form, "open_days"),
                slot_minutes: fi(form, "slot_minutes").max(1),
                slot_capacity: fi(form, "slot_capacity").max(1),
                services,
                staff: f(form, "staff").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                home_collection: f(form, "home_collection") == "1",
                pickup_times: f(form, "pickup_times").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                active: true,
            };
            st.add_centre(user, centre)?;
            Ok(("/centres".into(), "Collection centre added.".into()))
        }
        "/appointments" => {
            let id = st.book_appointment(user, role, fi(form, "patient_id"), fi(form, "centre_id"),
                &f(form, "date"), &f(form, "time"), &f(form, "kind"),
                split_codes(&f(form, "test_codes")), &f(form, "collector"),
                &f(form, "address"), &f(form, "priority"))?;
            let prep = st.full.appointments.iter().find(|a| a.id == id)
                .map(|a| a.prep_instructions.clone()).unwrap_or_default();
            Ok(("/appointments".into(), format!("Appointment booked. Preparation: {}", prep.replace('\n', "; "))))
        }
        "/walkin" => {
            st.walk_in(user, role, fi(form, "patient_id"), fi(form, "centre_id"),
                split_codes(&f(form, "test_codes")), &f(form, "priority"))?;
            Ok(("/appointments".into(), "Walk-in registered and queued.".into()))
        }
        "/appointment-action" => {
            let msg = st.appointment_action(user, role, fi(form, "appointment_id"), &f(form, "action"),
                &f(form, "new_date"), &f(form, "new_time"),
                f(form, "identity_verified") == "1", f(form, "consent_recorded") == "1",
                fi(form, "doctor_id"))?;
            Ok(("/appointments".into(), msg))
        }
        "/couriers" => {
            match f(form, "action").as_str() {
                "add-courier" => {
                    st.add_courier(user, &f(form, "name"), &f(form, "phone"), &f(form, "licence"), &f(form, "roster"))?;
                    Ok(("/couriers".into(), "Courier added. Create their login in Settings with role courier and their courier id.".into()))
                }
                "add-vehicle" => {
                    st.add_vehicle(user, &f(form, "registration"), &f(form, "kind"), &f(form, "temp_capability"))?;
                    Ok(("/couriers".into(), "Vehicle added.".into()))
                }
                "schedule" => {
                    let runs = st.schedule_centre_pickups(user, fi(form, "courier_id"),
                        fi(form, "vehicle_id"), &f(form, "date"))?;
                    Ok(("/couriers".into(), format!("{} scheduled pickup run(s) created.", runs.len())))
                }
                "stat" => {
                    let id = st.stat_pickup(user, fi(form, "courier_id"), fi(form, "vehicle_id"),
                        fi(form, "centre_id"), &f(form, "location_name"), &f(form, "address"),
                        &f(form, "priority"))?;
                    Ok((format!("/run?id={id}"), "Urgent pickup run created.".into()))
                }
                "run" => {
                    let mut stops = vec![];
                    for line in f(form, "stops").lines() {
                        let parts: Vec<&str> = line.split('|').map(|s| s.trim()).collect();
                        if parts.is_empty() || parts[0].is_empty() {
                            continue;
                        }
                        stops.push(RunStop {
                            seq: 0, centre_id: 0,
                            location_name: parts[0].to_string(),
                            address: parts.get(1).unwrap_or(&"").to_string(),
                            window_start: parts.get(2).unwrap_or(&"08:00").to_string(),
                            window_end: parts.get(3).unwrap_or(&"17:00").to_string(),
                            stability_deadline: 0,
                            priority: parts.get(4).unwrap_or(&"Routine").to_string(),
                            status: "Pending".into(), arrived_at: 0,
                            proof_name: String::new(), fail_reason: String::new(),
                        });
                    }
                    let id = st.create_run(user, fi(form, "courier_id"), fi(form, "vehicle_id"),
                        &f(form, "date"), &f(form, "route_name"), stops)?;
                    Ok((format!("/run?id={id}"), "Run created; stops ordered by priority, stability and window.".into()))
                }
                _ => Err("unknown courier action".into()),
            }
        }
        "/run-action" => {
            let run_id = fi(form, "run_id");
            st.run_action(user, role, run_id, &f(form, "action"), fi(form, "stop_seq"),
                &f(form, "proof_name"), &f(form, "fail_reason"))?;
            Ok((format!("/run?id={run_id}"), "Run updated.".into()))
        }
        "/bag" => {
            let run_id = fi(form, "run_id");
            st.create_bag(user, run_id, &f(form, "seal_number"), &f(form, "temp_requirement"),
                split_codes(&f(form, "expected")))?;
            Ok((format!("/run?id={run_id}"), "Bag sealed.".into()))
        }
        "/scan-pickup" => {
            let bag_id = fi(form, "bag_id");
            let run_id = st.full.bags.iter().find(|b| b.id == bag_id).map(|b| b.run_id).unwrap_or(0);
            st.scan_pickup(user, role, bag_id, &f(form, "accession"), &f(form, "proof_name"))?;
            Ok((format!("/run?id={run_id}"), "Pickup scan recorded; specimen in transit.".into()))
        }
        "/scan-delivery" => {
            let bag_id = fi(form, "bag_id");
            let run_id = st.full.bags.iter().find(|b| b.id == bag_id).map(|b| b.run_id).unwrap_or(0);
            let temp = f(form, "temp_c").parse::<f64>().ok();
            let msg = st.scan_delivery(user, bag_id, &f(form, "received_by"), temp, &f(form, "condition"))?;
            Ok((format!("/run?id={run_id}"), msg))
        }
        "/incident" => {
            let run_id = fi(form, "run_id");
            st.add_incident(user, run_id, fi(form, "bag_id"), &f(form, "accession"),
                &f(form, "kind"), &f(form, "reason"))?;
            Ok((format!("/run?id={run_id}"), "Incident recorded.".into()))
        }
        _ => Err("unknown action".into()),
    }
}

pub fn dept_select_options(st: &State) -> String {
    dept_opts(st)
}
