//! Embedded web GUI + HTTP server (std-only). One binary, no cloud:
//! the lab opens http://localhost:8080 (or the lab LAN address) and gets
//! reception, orders, analyzer interfacing, validation, billing, QC,
//! reports, catalogue, settings and the audit log.

use crate::analyzer;
use crate::pages;
use crate::model::*;
use crate::report;
use crate::sha256::sha256_hex;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

pub struct App {
    pub state: State,
    pub db_path: String,
    pub sessions: HashMap<String, (String, String)>, // token -> (user, role)
}

pub type Shared = Arc<Mutex<App>>;

fn save_state(st: &State, db_path: &str) {
    if let Err(e) = st.save(db_path) { eprintln!("galen: save failed: {e}"); }
}

impl App {
    pub fn save(&self) {
        if let Err(e) = self.state.save(&self.db_path) {
            eprintln!("galen: save failed: {e}");
        }
    }
}

pub fn serve(app: Shared, addr: &str) -> Result<(), String> {
    let listener = TcpListener::bind(addr).map_err(|e| format!("bind {addr}: {e}"))?;
    println!("Galen GUI listening on http://{addr}");
    for stream in listener.incoming() {
        match stream {
            Ok(s) => {
                let app = Arc::clone(&app);
                std::thread::spawn(move || {
                    let _ = handle(s, app);
                });
            }
            Err(e) => eprintln!("galen: accept error {e}"),
        }
    }
    Ok(())
}

/// Analyzer TCP listener: ASTM (ENQ..EOT) and HL7 MLLP on one port.
/// Replies ACK (0x06) for ASTM, HL7 ACK for ORU.
pub fn serve_analyzer(app: Shared, addr: &str) -> Result<(), String> {
    let listener = TcpListener::bind(addr).map_err(|e| format!("bind {addr}: {e}"))?;
    println!("Galen analyzer interface listening on tcp://{addr} (ASTM + HL7 MLLP)");
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                let app = Arc::clone(&app);
                std::thread::spawn(move || {
                    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    loop {
                        match s.read(&mut chunk) {
                            Ok(0) => break,
                            Ok(n) => {
                                buf.extend_from_slice(&chunk[..n]);
                                if buf.contains(&0x04) || buf.windows(2).any(|w| w == [0x1c, b'\r']) {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    if buf.is_empty() {
                        return;
                    }
                    let raw = String::from_utf8_lossy(&buf).to_string();
                    let is_hl7 = raw.trim_start_matches('\u{000b}').starts_with("MSH");
                    // Bidirectional: analyzer host query -> worklist response.
                    if let Some(acc) = analyzer::astm_query_accession(&raw) {
                        let worklist = {
                            let mut app = app.lock().unwrap();
                            let wl = analyzer::build_astm_worklist(
                                &app.state,
                                if acc.is_empty() { None } else { Some(acc.as_str()) },
                            );
                            app.state.log_message("Outbound", "ASTM", "worklist response to host query", &wl);
                            app.save();
                            wl
                        };
                        println!("galen analyzer: worklist sent for query {acc:?}");
                        let _ = s.write_all(worklist.as_bytes());
                        return;
                    }
                    let report = {
                        let mut app = app.lock().unwrap();
                        let r = analyzer::ingest_raw(&mut app.state, "analyzer-tcp", &raw);
                        app.save();
                        r
                    };
                    println!("galen analyzer: {}", report.summary());
                    if is_hl7 {
                        let _ = s.write_all(analyzer::hl7_ack("GALEN").as_bytes());
                    } else if report.errors.is_empty() {
                        let _ = s.write_all(&[0x06]); // ACK
                    } else {
                        let _ = s.write_all(&[0x15]); // NAK
                    }
                });
            }
            Err(e) => eprintln!("galen analyzer: accept error {e}"),
        }
    }
    Ok(())
}

// ------------------------------------------------------------ HTTP plumbing

struct Request {
    method: String,
    path: String,
    query: HashMap<String, String>,
    form: HashMap<String, String>,
    body: String,
    cookie_token: String,
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                out.push(u8::from_str_radix(hex, 16).unwrap_or(b'%'));
                i += 2;
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_pairs(s: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in s.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        // Multi-value fields (test checkboxes) accumulate with commas.
        let key = url_decode(k);
        let val = url_decode(v);
        map.entry(key)
            .and_modify(|e: &mut String| {
                e.push(',');
                e.push_str(&val);
            })
            .or_insert(val);
    }
    map
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    let header_end;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => return None,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    header_end = pos + 4;
                    break;
                }
                if buf.len() > 1_000_000 {
                    return None;
                }
            }
            Err(_) => return None,
        }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut content_length = 0usize;
    let mut cookie_token = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            match k.trim().to_ascii_lowercase().as_str() {
                "content-length" => content_length = v.trim().parse().unwrap_or(0),
                "cookie" => {
                    for c in v.split(';') {
                        if let Some(tok) = c.trim().strip_prefix("galen_session=") {
                            cookie_token = tok.to_string();
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut body_bytes = buf[header_end..].to_vec();
    while body_bytes.len() < content_length {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => body_bytes.extend_from_slice(&chunk[..n]),
            Err(_) => break,
        }
    }
    body_bytes.truncate(content_length);
    let body = String::from_utf8_lossy(&body_bytes).to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), parse_pairs(q)),
        None => (target, HashMap::new()),
    };
    let form = if method == "POST" && !body.starts_with("MSH") && !body.starts_with("H|") {
        parse_pairs(&body)
    } else {
        HashMap::new()
    };
    Some(Request {
        method,
        path,
        query,
        form,
        body,
        cookie_token,
    })
}

struct Response {
    status: u16,
    content_type: String,
    body: String,
    set_cookie: Option<String>,
    location: Option<String>,
}

impl Response {
    fn html(body: String) -> Response {
        Response {
            status: 200,
            content_type: "text/html; charset=utf-8".into(),
            body,
            set_cookie: None,
            location: None,
        }
    }
    fn text(body: String, content_type: &str) -> Response {
        Response {
            status: 200,
            content_type: content_type.into(),
            body,
            set_cookie: None,
            location: None,
        }
    }
    fn redirect(to: &str) -> Response {
        Response {
            status: 303,
            content_type: "text/html".into(),
            body: String::new(),
            set_cookie: None,
            location: Some(to.into()),
        }
    }
}

fn handle(mut stream: TcpStream, app: Shared) -> std::io::Result<()> {
    let req = match read_request(&mut stream) {
        Some(r) => r,
        None => return Ok(()),
    };
    let resp = route(&app, &req);
    let reason = match resp.status {
        200 => "OK",
        303 => "See Other",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let mut out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        resp.status,
        reason,
        resp.content_type,
        resp.body.len()
    );
    if let Some(c) = &resp.set_cookie {
        out.push_str(&format!("Set-Cookie: {c}\r\n"));
    }
    if let Some(l) = &resp.location {
        out.push_str(&format!("Location: {l}\r\n"));
    }
    out.push_str("\r\n");
    out.push_str(&resp.body);
    stream.write_all(out.as_bytes())
}

// ------------------------------------------------------------ page shell

const CSS: &str = r#"
*{box-sizing:border-box}body{font-family:-apple-system,'Segoe UI',Arial,sans-serif;margin:0;background:#f4f1ea;color:#1a2421}
header{background:#0d4f4a;color:#fff;padding:14px 24px;display:flex;justify-content:space-between;align-items:center}
header .brand{font-size:24px;font-weight:700;letter-spacing:1px}
header .brand span{color:#c9a227}
header .sub{font-size:12px;opacity:.85}
nav{background:#093a36;padding:8px 24px}
nav a{color:#e8e2d0;text-decoration:none;margin-right:18px;font-size:14px}
nav a:hover{color:#c9a227}
main{max-width:1180px;margin:24px auto;padding:0 20px 60px}
.card{background:#fff;border:1px solid #ddd6c4;border-radius:10px;padding:18px 22px;margin:0 0 18px;box-shadow:0 1px 3px rgba(0,0,0,.06)}
h2{color:#0d4f4a;margin:4px 0 14px}h3{color:#0d4f4a}
table{width:100%;border-collapse:collapse;font-size:14px}
th{text-align:left;border-bottom:2px solid #0d4f4a;padding:7px 8px;color:#0d4f4a}
td{border-bottom:1px solid #eee;padding:7px 8px;vertical-align:top}
input,select,textarea{padding:8px;border:1px solid #bbb;border-radius:6px;font-size:14px;margin:2px 4px 8px 0}
textarea{width:100%;font-family:monospace}
button,.btn{background:#0d4f4a;color:#fff;border:0;border-radius:6px;padding:9px 16px;font-size:14px;cursor:pointer;text-decoration:none;display:inline-block}
button:hover,.btn:hover{background:#0a3f3b}
.btn.gold{background:#c9a227;color:#1a2421}
.btn.small{padding:5px 10px;font-size:13px}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(200px,1fr));gap:14px}
.stat{font-size:34px;font-weight:700;color:#0d4f4a}
.statlabel{font-size:13px;color:#666}
.flag{font-weight:bold;color:#b00020}.held{color:#b00020;font-weight:bold}
.ok{color:#177245;font-weight:bold}.warn{color:#9a6a00;font-weight:bold}
.msg{background:#e6f4ea;border:1px solid #177245;border-radius:8px;padding:10px 14px;margin:0 0 16px}
.err{background:#fdecea;border:1px solid #b00020;border-radius:8px;padding:10px 14px;margin:0 0 16px}
label{font-size:13px;color:#444;display:block;margin-top:6px}
.checks label{display:inline-block;margin:0 12px 6px 0;font-size:14px;color:#1a2421}
small{color:#666}
"#;

fn page(st: &State, user: &str, title: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Galen — {}</title><style>{CSS}</style></head><body>\
         <header><div><div class=\"brand\">GALEN<span>.</span></div>\
         <div class=\"sub\">Free pathology laboratory system — {}</div></div>\
         <div class=\"sub\">{} &nbsp;|&nbsp; {} &nbsp;|&nbsp; <a style=\"color:#c9a227\" href=\"/logout\">Log out</a></div></header>\
         <nav><a href=\"/\">Dashboard</a><a href=\"/departments\">Departments</a><a href=\"/orders\">Orders</a><a href=\"/patients\">Patients</a>\
         <a href=\"/doctors\">Doctors</a><a href=\"/appointments\">Appointments</a><a href=\"/centres\">Collection centres</a><a href=\"/couriers\">Couriers</a>\
         <a href=\"/analyzer\">Analyzer interface</a><a href=\"/billing\">Billing</a>\
         <a href=\"/specimens\">Specimens</a><a href=\"/bloodbank\">Blood bank</a><a href=\"/referrals\">Referred / custody</a><a href=\"/cases\">Histo/Micro</a><a href=\"/qc\">QC</a><a href=\"/instruments\">Instruments</a><a href=\"/inventory\">Inventory</a><a href=\"/exports\">Exports</a><a href=\"/catalogue\">Test catalogue</a><a href=\"/outbox\">Outbox</a>\
         <a href=\"/audit\">Audit</a><a href=\"/settings\">Settings</a></nav>\
         <main>{body}</main></body></html>",
        report::esc(title),
        report::esc(&st.config.lab_name),
        report::esc(user),
        st.config.market.code(),
    )
}

fn flash(req: &Request) -> String {
    let mut out = String::new();
    if let Some(m) = req.query.get("msg") {
        out.push_str(&format!("<div class=\"msg\">{}</div>", report::esc(m)));
    }
    if let Some(m) = req.query.get("err") {
        out.push_str(&format!("<div class=\"err\">{}</div>", report::esc(m)));
    }
    out
}

fn enc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' => c.to_string(),
            ' ' => "+".to_string(),
            c => format!("%{:02X}", c as u32),
        })
        .collect()
}

fn redirect_msg(to: &str, msg: &str) -> Response {
    let sep = if to.contains('?') { "&" } else { "?" };
    Response::redirect(&format!("{to}{sep}msg={}", enc(msg)))
}
fn redirect_err(to: &str, msg: &str) -> Response {
    let sep = if to.contains('?') { "&" } else { "?" };
    Response::redirect(&format!("{to}{sep}err={}", enc(msg)))
}

// ------------------------------------------------------------ routing

fn route(app: &Shared, req: &Request) -> Response {
    let mut app = app.lock().unwrap();
    let session = app.sessions.get(&req.cookie_token).cloned();

    if req.path == "/login" && req.method == "POST" {
        let name = req.form.get("name").cloned().unwrap_or_default();
        let password = req.form.get("password").cloned().unwrap_or_default();
        return match app.state.check_login(&name, &password) {
            Some(user) => {
                let token = sha256_hex(
                    format!("{}:{}:{}", name, now_unix(), app.sessions.len()).as_bytes(),
                );
                app.sessions
                    .insert(token.clone(), (user.name.clone(), user.role.clone()));
                app.state.audit(&user.name, "login", "");
                app.save();
                let mut r = Response::redirect("/");
                r.set_cookie = Some(format!(
                    "galen_session={token}; Path=/; HttpOnly; SameSite=Lax"
                ));
                r
            }
            None => Response::html(login_page("Wrong name or password.")),
        };
    }
    if req.path == "/logout" {
        app.sessions.remove(&req.cookie_token);
        let mut r = Response::redirect("/login");
        r.set_cookie = Some("galen_session=; Path=/; Max-Age=0".into());
        return r;
    }
    let (user, role) = match session {
        Some(s) => s,
        None => return Response::html(login_page("")),
    };
    // Courier isolation: courier logins only ever see their own runs and
    // specimens, never patient results or the rest of the laboratory.
    if role == "courier"
        && !matches!(
            req.path.as_str(),
            "/courier" | "/run" | "/run-action" | "/scan-pickup" | "/bag" | "/incident"
        )
    {
        return Response::redirect("/courier");
    }
    let db_path = app.db_path.clone();
    let st = &mut app.state;
    let f = &req.form;
    let get = |k: &str| f.get(k).cloned().unwrap_or_default();
    let geti = |k: &str| get(k).parse::<i64>().unwrap_or(0);

    let resp = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => {
            let pending = st
                .results
                .iter()
                .filter(|r| matches!(r.status, ResultStatus::PendingReview | ResultStatus::Held))
                .count();
            let held = st
                .results
                .iter()
                .filter(|r| r.status == ResultStatus::Held)
                .count();
            let unpaid: i64 = st
                .invoices
                .iter()
                .filter(|i| i.status != "Void")
                .map(|i| i.total_cents - i.paid_cents)
                .sum();
            let currency = st.config.market.currency();
            let mut recent = String::new();
            for o in st.orders.iter().rev().take(10) {
                recent.push_str(&format!(
                    "<tr><td><a href=\"/order?id={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    o.id,
                    report::esc(&o.accession),
                    report::esc(st.patient(o.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                    report::esc(&o.test_codes.join(", ")),
                    report::esc(&o.priority),
                    o.status.label()
                ));
            }
            Response::html(page(
                st,
                &user,
                "Dashboard",
                &format!(
                    "{}<div class=\"grid\">\
                     <div class=\"card\"><div class=\"stat\">{}</div><div class=\"statlabel\">Orders</div></div>\
                     <div class=\"card\"><div class=\"stat\">{pending}</div><div class=\"statlabel\">Results awaiting validation ({held} held)</div></div>\
                     <div class=\"card\"><div class=\"stat\">{}</div><div class=\"statlabel\">Patients</div></div>\
                     <div class=\"card\"><div class=\"stat\">{}</div><div class=\"statlabel\">Outstanding billing</div></div></div>{}\
                     <div class=\"card\"><h2>Recent orders</h2><table><tr><th>Accession</th><th>Patient</th><th>Tests</th><th>Priority</th><th>Status</th></tr>{recent}</table>\
                     <p><a class=\"btn gold\" href=\"/orders\">New order</a> <a class=\"btn\" href=\"/analyzer\">Analyzer interface</a></p></div>\
                     <div class=\"card\"><small>Galen is free workflow and integration software. It does not diagnose or interpret, \
                     and no result is released until a named qualified professional validates it. \
                     Market pack: {} — {} · {} · privacy {}. \
                     Reference intervals, prices and billing codes in the seed catalogue must be replaced with this laboratory's validated values before clinical use.</small></div>",
                    flash(req),
                    st.orders.len(),
                    st.patients.len(),
                    money(unpaid, currency),
                    {
                        let mut alerts = String::new();
                        for lock in st.active_qc_lockouts() {
                            alerts.push_str(&format!("<div class=\"err\"><strong>QC lockout: {} {} rejected ({})</strong> — {} results cannot be validated or reported until acceptable QC at level {}. See <a href=\"/qc\">QC</a>.</div>",
                                report::esc(&lock.test_code), report::esc(&lock.level),
                                report::esc(&lock.rule_flags.join(", ")),
                                report::esc(&lock.test_code), report::esc(&lock.level)));
                        }
                        let pending_calls = st.full.critical_calls.iter().filter(|c| c.status == "Pending").count();
                        if pending_calls > 0 {
                            alerts.push_str(&format!("<div class=\"err\"><strong>{pending_calls} critical result(s) awaiting call to doctor</strong> — see <a href=\"/critical\">critical call log</a>.</div>"));
                        }
                        for a in st.reagent_alerts() {
                            alerts.push_str(&format!("<div class=\"err\">{}</div>", report::esc(&a)));
                        }
                        let overdue = st.orders.iter().filter(|o| o.status != OrderStatus::Reported && o.status != OrderStatus::Cancelled && now_unix() - o.created > 86400).count();
                        if overdue > 0 {
                            alerts.push_str(&format!("<div class=\"err\">{overdue} order(s) open more than 24 hours.</div>"));
                        }
                        let stability = st.stability_alerts(2).len();
                        if stability > 0 {
                            alerts.push_str(&format!("<div class=\"err\"><strong>{stability} specimen(s) at stability late-risk</strong> — see <a href=\"/couriers\">couriers</a>.</div>"));
                        }
                        let overdue_ref = st.overdue_referrals().len();
                        if overdue_ref > 0 {
                            alerts.push_str(&format!("<div class=\"err\">{overdue_ref} referred test(s) overdue — see <a href=\"/referrals\">referred / custody</a>.</div>"));
                        }
                        let today_appts = st.full.appointments.iter().filter(|a| a.date == fmt_date(now_unix()) && (a.status == "Booked" || a.status == "Checked in")).count();
                        if today_appts > 0 {
                            alerts.push_str(&format!("<div class=\"msg\">{today_appts} appointment(s) today — see <a href=\"/appointments\">appointments</a>.</div>"));
                        }
                        alerts
                    },
                    st.config.market.code(),
                    st.config.market.accreditation(),
                    st.config.market.billing_code_label(),
                    st.config.market.privacy_law(),
                ),
            ))
        }
        ("GET", "/patients") => {
            let mut rows = String::new();
            for p in &st.patients {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&p.mrn),
                    format!("<a href=\"/patient?id={}\">{}</a>", p.id, report::esc(&p.name)),
                    report::esc(&p.dob),
                    report::esc(&p.sex),
                    report::esc(&p.email),
                    report::esc(&p.phone)
                ));
            }
            Response::html(page(st, &user, "Patients", &format!(
                "{}<div class=\"card\"><h2>Register patient</h2><form method=\"post\" action=\"/patients\">\
                 <label>Full name</label><input name=\"name\" required size=\"34\">\
                 <label>Date of birth</label><input name=\"dob\" type=\"date\">\
                 <label>Sex</label><select name=\"sex\"><option>F</option><option>M</option><option>X</option></select>\
                 <label>Email (for patient report)</label><input name=\"email\" type=\"email\" size=\"34\">\
                 <label>Phone</label><input name=\"phone\">\
                 <label>{}</label><input name=\"national_id\">\
                 <label>Address</label><input name=\"address\" size=\"44\"><br>\
                 <button>Register patient</button></form></div>\
                 <div class=\"card\"><h2>Patients ({})</h2><table><tr><th>MRN</th><th>Name</th><th>DOB</th><th>Sex</th><th>Email</th><th>Phone</th></tr>{rows}</table></div>",
                flash(req),
                st.config.market.patient_id_label(),
                st.patients.len()
            )))
        }
        ("POST", "/patients") => {
            st.add_patient(
                &user,
                &get("name"),
                &get("dob"),
                &get("sex"),
                &get("phone"),
                &get("email"),
                &get("address"),
                &get("national_id"),
            );
            save_state(st, &db_path);
            redirect_msg("/patients", "Patient registered.")
        }
        ("GET", "/doctors") => {
            let mut rows = String::new();
            for d in &st.doctors {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&d.name),
                    report::esc(&d.provider_no),
                    report::esc(&d.clinic),
                    report::esc(&d.email),
                    report::esc(&d.phone)
                ));
            }
            Response::html(page(st, &user, "Doctors", &format!(
                "{}<div class=\"card\"><h2>Add requesting doctor</h2><form method=\"post\" action=\"/doctors\">\
                 <label>Name</label><input name=\"name\" required size=\"34\">\
                 <label>{}</label><input name=\"provider_no\">\
                 <label>Clinic</label><input name=\"clinic\" size=\"34\">\
                 <label>Email (for doctor report)</label><input name=\"email\" type=\"email\" size=\"34\">\
                 <label>Phone</label><input name=\"phone\"><br><button>Add doctor</button></form></div>\
                 <div class=\"card\"><h2>Doctors ({})</h2><table><tr><th>Name</th><th>{}</th><th>Clinic</th><th>Email</th><th>Phone</th></tr>{rows}</table></div>",
                flash(req),
                st.config.market.doctor_id_label(),
                st.doctors.len(),
                st.config.market.doctor_id_label()
            )))
        }
        ("POST", "/doctors") => {
            st.add_doctor(
                &user,
                &get("name"),
                &get("provider_no"),
                &get("clinic"),
                &get("email"),
                &get("phone"),
            );
            save_state(st, &db_path);
            redirect_msg("/doctors", "Doctor added.")
        }
        ("GET", "/orders") => {
            let patient_opts: String = st
                .patients
                .iter()
                .map(|p| format!("<option value=\"{}\">{} ({})</option>", p.id, report::esc(&p.name), report::esc(&p.mrn)))
                .collect();
            let doctor_opts: String = st
                .doctors
                .iter()
                .map(|d| format!("<option value=\"{}\">{}</option>", d.id, report::esc(&d.name)))
                .collect();
            let checks: String = st
                .tests
                .iter()
                .map(|t| {
                    format!(
                        "<label><input type=\"checkbox\" name=\"tests\" value=\"{}\"> {} {}</label>",
                        report::esc(&t.code),
                        report::esc(&t.code),
                        report::esc(&t.name)
                    )
                })
                .collect();
            let mut rows = String::new();
            for o in st.orders.iter().rev() {
                rows.push_str(&format!(
                    "<tr><td><a href=\"/order?id={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    o.id,
                    report::esc(&o.accession),
                    report::esc(st.patient(o.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                    report::esc(st.doctor(o.doctor_id).map(|d| d.name.as_str()).unwrap_or("")),
                    report::esc(&o.test_codes.join(", ")),
                    fmt_date(o.created),
                    o.status.label()
                ));
            }
            Response::html(page(st, &user, "Orders", &format!(
                "{}<div class=\"card\"><h2>New order</h2><form method=\"post\" action=\"/orders\">\
                 <label>Patient</label><select name=\"patient_id\">{patient_opts}</select> \
                 <a href=\"/patients\">register new</a>\
                 <label>Requesting doctor</label><select name=\"doctor_id\"><option value=\"0\">— none —</option>{doctor_opts}</select>\
                 <label>Priority</label><select name=\"priority\"><option>Routine</option><option>Urgent</option><option>STAT</option></select>\
                 <label>Panels</label><div class=\"checks\">{}</div>\
                 <label>Tests</label><div class=\"checks\">{checks}</div>\
                 <label>Clinical notes</label><input name=\"notes\" size=\"60\"><br>\
                 <button>Create order + accession barcode</button></form></div>\
                 <div class=\"card\"><h2>Orders ({})</h2><table><tr><th>Accession</th><th>Patient</th><th>Doctor</th><th>Tests</th><th>Date</th><th>Status</th></tr>{rows}</table></div>",
                flash(req),
                st.full.panels.iter().map(|pn| format!("<label><input type=\"checkbox\" name=\"tests\" value=\"{}\"> <strong>{}</strong> {}</label>", report::esc(&pn.code), report::esc(&pn.code), report::esc(&pn.name))).collect::<String>(),
                st.orders.len()
            )))
        }
        ("POST", "/orders") => {
            let codes: Vec<String> = get("tests")
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            match st.add_order(
                &user,
                geti("patient_id"),
                geti("doctor_id"),
                codes,
                &get("priority"),
                &get("notes"),
            ) {
                Ok(id) => {
                    save_state(st, &db_path);
                    redirect_msg(&format!("/order?id={id}"), "Order created. Print the specimen label.")
                }
                Err(e) => redirect_err("/orders", &e),
            }
        }
        ("GET", "/order") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match st.order(id).cloned() {
                None => Response::html(page(st, &user, "Order", "<div class=\"card\">Unknown order.</div>")),
                Some(o) => {
                    let mut rows = String::new();
                    for code in &o.test_codes {
                        let t = st.test(code).cloned();
                        let results: Vec<&LabResult> = st
                            .results
                            .iter()
                            .filter(|r| r.order_id == id && &r.test_code == code)
                            .collect();
                        if results.is_empty() {
                            rows.push_str(&format!(
                                "<tr><td>{} {}</td><td colspan=\"5\"><em>Awaiting analyzer result</em></td></tr>",
                                report::esc(code),
                                report::esc(t.as_ref().map(|t| t.name.as_str()).unwrap_or(""))
                            ));
                        }
                        for r in results {
                            let value = match r.value {
                                Some(v) => fmt_value(v, t.as_ref().map(|t| t.decimals).unwrap_or(2)),
                                None => report::esc(&r.text_value),
                            };
                            let action = if matches!(
                                r.status,
                                ResultStatus::PendingReview | ResultStatus::Held
                            ) {
                                format!(
                                    "<form method=\"post\" action=\"/validate\" style=\"display:inline\">\
                                     <input type=\"hidden\" name=\"result_id\" value=\"{}\">\
                                     <input type=\"hidden\" name=\"order_id\" value=\"{id}\">\
                                     <button class=\"small\">Validate</button></form>",
                                    r.id
                                )
                            } else if r.status == ResultStatus::Amended {
                                "<small>superseded</small>".to_string()
                            } else {
                                format!(
                                    "<small>{} {}</small><br><form method=\"post\" action=\"/amend\" style=\"display:inline\">\
                                     <input type=\"hidden\" name=\"result_id\" value=\"{}\">\
                                     <input type=\"hidden\" name=\"order_id\" value=\"{id}\">\
                                     <input name=\"new_value\" placeholder=\"corrected\" size=\"8\">\
                                     <input name=\"reason\" placeholder=\"reason (required)\" size=\"14\">\
                                     <button class=\"small\">Amend</button></form>",
                                    report::esc(&r.validated_by),
                                    fmt_date(r.validated_at),
                                    r.id
                                )
                            };
                            rows.push_str(&format!(
                                "<tr><td>{} {}</td><td><strong>{value}</strong> {}</td>\
                                 <td class=\"flag\">{}</td><td class=\"{}\">{}{}</td>\
                                 <td><small>{} via {}</small></td><td>{action}</td></tr>",
                                report::esc(code),
                                report::esc(t.as_ref().map(|t| t.name.as_str()).unwrap_or("")),
                                report::esc(&r.unit),
                                report::esc(&r.flag),
                                if r.status == ResultStatus::Held { "held" } else { "ok" },
                                r.status.label(),
                                if r.hold_reasons.is_empty() {
                                    String::new()
                                } else {
                                    format!("<br><small>{}</small>", report::esc(&r.hold_reasons.join("; ")))
                                },
                                report::esc(&r.analyzer),
                                report::esc(&r.source),
                            ));
                        }
                    }
                    let missing = st.reportable_missing(id);
                    let invoice = st.invoices.iter().find(|i| i.order_id == id && i.status != "Void");
                    Response::html(page(st, &user, "Order", &format!(
                        "{}<div class=\"card\"><h2>Order {}</h2>\
                         <p>Patient: <strong>{}</strong> &nbsp; Doctor: {} &nbsp; Priority: {} &nbsp; Status: <strong>{}</strong></p>\
                         <p><a class=\"btn\" href=\"/label?id={id}\" target=\"_blank\">Print barcode label</a> \
                         <a class=\"btn\" href=\"/report?id={id}&amp;audience=Patient\" target=\"_blank\">Patient report</a> \
                         <a class=\"btn\" href=\"/report?id={id}&amp;audience=Doctor\" target=\"_blank\">Doctor report</a> \
                         <a class=\"btn\" href=\"/hl7?id={id}\">HL7 ORU</a> <a class=\"btn\" href=\"/orm?id={id}\">HL7 ORM order</a> \
                         <a class=\"btn\" href=\"/fhir?id={id}\">FHIR JSON</a></p>\
                         <form method=\"post\" action=\"/simulate\" style=\"display:inline\">\
                         <input type=\"hidden\" name=\"order_id\" value=\"{id}\">\
                         <button class=\"gold\">Run analyzer simulator for this order</button></form> \
                         <form method=\"post\" action=\"/invoice-create\" style=\"display:inline\">\
                         <input type=\"hidden\" name=\"order_id\" value=\"{id}\">\
                         <select name=\"payer\"><option>Patient</option><option>Insurer</option><option>Medicare</option><option>Corporate</option></select>\
                         <button>Create invoice</button></form>\
                         {}</div>\
                         <div class=\"card\"><h2>Results</h2>\
                         <table><tr><th>Test</th><th>Result</th><th>Flag</th><th>Status</th><th>Source</th><th>Action</th></tr>{rows}</table>\
                         <p><small>{}</small></p>\
                         <form method=\"post\" action=\"/send-report\">\
                         <input type=\"hidden\" name=\"order_id\" value=\"{id}\">\
                         <button name=\"audience\" value=\"Patient\">Send report to patient</button> \
                         <button name=\"audience\" value=\"Doctor\">Send report to doctor</button></form>\
                         <h3>Manual result entry (only when no interface exists)</h3>\
                         <form method=\"post\" action=\"/manual-result\">\
                         <input type=\"hidden\" name=\"order_id\" value=\"{id}\">\
                         <select name=\"code\">{}</select>\
                         <input name=\"value\" placeholder=\"value\" required>\
                         <input name=\"unit\" placeholder=\"unit (blank = catalogue)\">\
                         <button>Enter result for validation</button></form></div>",
                        flash(req),
                        report::esc(&o.accession),
                        report::esc(st.patient(o.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                        report::esc(st.doctor(o.doctor_id).map(|d| d.name.as_str()).unwrap_or("—")),
                        report::esc(&o.priority),
                        o.status.label(),
                        match invoice {
                            Some(inv) => format!(
                                "<p>Invoice <a href=\"/invoice?id={}\">{}</a> — {} ({})</p>",
                                inv.id,
                                report::esc(&inv.number),
                                money(inv.total_cents, &inv.currency),
                                report::esc(&inv.status)
                            ),
                            None => String::new(),
                        },
                        if missing.is_empty() {
                            "All ordered tests validated — report can be sent.".to_string()
                        } else {
                            format!("Not reportable yet: no validated result for {}.", missing.join(", "))
                        },
                        o.test_codes
                            .iter()
                            .map(|c| format!("<option>{}</option>", report::esc(c)))
                            .collect::<String>(),
                    )))
                }
            }
        }
        ("POST", "/validate") => {
            let order_id = geti("order_id");
            match st.validate_result(&user, &role, geti("result_id")) {
                Ok(()) => {
                    save_state(st, &db_path);
                    redirect_msg(&format!("/order?id={order_id}"), "Result validated.")
                }
                Err(e) => redirect_err(&format!("/order?id={order_id}"), &e),
            }
        }
        ("POST", "/simulate") => {
            let order_id = geti("order_id");
            match analyzer::simulate_astm(st, order_id) {
                Ok(msg) => {
                    let items = analyzer::parse_astm(&msg).unwrap_or_default();
                    let rep = analyzer::ingest(st, &user, "SIMULATOR", &msg, items);
                    save_state(st, &db_path);
                    redirect_msg(
                        &format!("/order?id={order_id}"),
                        &format!("Simulator: {}", rep.summary()),
                    )
                }
                Err(e) => redirect_err("/orders", &e),
            }
        }
        ("POST", "/manual-result") => {
            let order_id = geti("order_id");
            let accession = st
                .order(order_id)
                .map(|o| o.accession.clone())
                .unwrap_or_default();
            match st.record_result(
                &user,
                &accession,
                &get("code"),
                &get("value"),
                &get("unit"),
                "manual entry",
                "MANUAL",
                "",
            ) {
                Ok(_) => {
                    save_state(st, &db_path);
                    redirect_msg(&format!("/order?id={order_id}"), "Manual result entered for validation.")
                }
                Err(e) => redirect_err(&format!("/order?id={order_id}"), &e),
            }
        }
        ("GET", "/label") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match report::label_html(st, id) {
                Ok(html) => Response::html(html),
                Err(e) => Response::html(page(st, &user, "Label", &report::esc(&e))),
            }
        }
        ("GET", "/report") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            let audience = req.query.get("audience").cloned().unwrap_or_else(|| "Patient".into());
            match report::report_html(st, id, &audience) {
                Ok(html) => Response::html(html),
                Err(e) => Response::html(page(st, &user, "Report", &report::esc(&e))),
            }
        }
        ("GET", "/hl7") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match report::hl7_oru(st, id) {
                Ok(text) => Response::text(text, "text/plain; charset=utf-8"),
                Err(e) => Response::text(e, "text/plain"),
            }
        }
        ("GET", "/fhir") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match report::fhir_bundle(st, id) {
                Ok(json) => Response::text(json.to_string_pretty(), "application/fhir+json"),
                Err(e) => Response::text(e, "text/plain"),
            }
        }
        ("POST", "/send-report") => {
            let order_id = geti("order_id");
            let audience = get("audience");
            match send_report(st, &user, order_id, &audience) {
                Ok(msg) => {
                    save_state(st, &db_path);
                    redirect_msg(&format!("/order?id={order_id}"), &msg)
                }
                Err(e) => redirect_err(&format!("/order?id={order_id}"), &e),
            }
        }
        ("GET", "/analyzer") => {
            let order_opts: String = st
                .orders
                .iter()
                .rev()
                .take(50)
                .map(|o| {
                    format!(
                        "<option value=\"{}\">{} — {}</option>",
                        o.id,
                        report::esc(&o.accession),
                        report::esc(st.patient(o.patient_id).map(|p| p.name.as_str()).unwrap_or(""))
                    )
                })
                .collect();
            let mut mapping_rows = String::new();
            for t in &st.tests {
                mapping_rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&t.code),
                    report::esc(&t.name),
                    report::esc(&t.analyzer_codes.join(", ")),
                    report::esc(&t.unit)
                ));
            }
            Response::html(page(st, &user, "Analyzer interface", &format!(
                "{}<div class=\"card\"><h2>Analyzer interface</h2>\
                 <p>Analyzers connect over TCP to port <strong>2575</strong> (ASTM E1381/E1394 or HL7 v2 MLLP), \
                 or paste / file-drop a message below. Results are mapped, unit-converted, flagged and \
                 <strong>held for human validation</strong> — Galen never auto-releases.</p>\
                 <form method=\"post\" action=\"/ingest\"><label>ASTM / HL7 ORU / CSV message</label>\
                 <textarea name=\"message\" rows=\"10\" placeholder=\"H|\\^&amp;|||Mindray BS-480... or MSH|^~\\&amp;|cobas... or accession,code,value,unit\"></textarea>\
                 <button>Ingest message</button></form></div>\
                 <div class=\"card\"><h2>Analyzer simulator</h2>\
                 <p>Prove the chain with synthetic data before any patient sample: pick an order and Galen \
                 generates an ASTM message exactly as a biochemistry analyzer would send it.</p>\
                 <form method=\"post\" action=\"/simulate\"><select name=\"order_id\">{order_opts}</select> \
                 <button class=\"gold\">Run simulator</button></form></div>\
                 <div class=\"card\"><h2>Analyzer code mapping</h2>\
                 <table><tr><th>Galen code</th><th>Test</th><th>Analyzer codes accepted</th><th>Unit</th></tr>{mapping_rows}</table>\
                 <p><small>Add your instrument's dialect codes in the test catalogue. Unknown codes and unknown \
                 accessions are rejected with an error, never silently dropped.</small></p></div>",
                flash(req)
            )))
        }
        ("POST", "/ingest") => {
            let raw = get("message");
            let rep = analyzer::ingest_raw(st, &user, &raw);
            save_state(st, &db_path);
            if rep.errors.is_empty() {
                redirect_msg("/analyzer", &format!("Ingest: {}", rep.summary()))
            } else {
                redirect_err("/analyzer", &format!("Ingest: {}", rep.summary()))
            }
        }
        ("POST", "/api/ingest") => {
            let rep = analyzer::ingest_raw(st, &user, &req.body);
            save_state(st, &db_path);
            Response::text(
                format!(
                    "{{\"accepted\":{},\"errors\":{:?}}}",
                    rep.accepted.len(),
                    rep.errors
                ),
                "application/json",
            )
        }
        ("GET", "/billing") => {
            let mut rows = String::new();
            for inv in st.invoices.iter().rev() {
                rows.push_str(&format!(
                    "<tr><td><a href=\"/invoice?id={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td>\
                     <td>{}</td><td>{}</td>\
                     <td><form method=\"post\" action=\"/payment\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"invoice_id\" value=\"{}\">\
                     <input name=\"amount\" size=\"7\" placeholder=\"0.00\">\
                     <button class=\"small\">Record payment</button></form></td></tr>",
                    inv.id,
                    report::esc(&inv.number),
                    report::esc(st.patient(inv.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                    report::esc(&inv.payer),
                    money(inv.total_cents, &inv.currency),
                    money(inv.paid_cents, &inv.currency),
                    report::esc(&inv.status),
                    inv.id
                ));
            }
            Response::html(page(st, &user, "Billing", &format!(
                "{}<div class=\"card\"><h2>Invoices ({})</h2>\
                 <p><small>Market pack {} — {} billing codes, {} tax. Create invoices from the order page.</small></p>\
                 <table><tr><th>Invoice</th><th>Patient</th><th>Payer</th><th>Total</th><th>Paid</th><th>Status</th><th>Payment</th></tr>{rows}</table></div>",
                flash(req),
                st.invoices.len(),
                st.config.market.code(),
                st.config.market.billing_code_label(),
                st.config.market.tax_name()
            )))
        }
        ("POST", "/invoice-create") => {
            let order_id = geti("order_id");
            match st.create_invoice(&user, order_id, &get("payer")) {
                Ok(id) => {
                    save_state(st, &db_path);
                    Response::redirect(&format!("/invoice?id={id}"))
                }
                Err(e) => redirect_err(&format!("/order?id={order_id}"), &e),
            }
        }
        ("GET", "/invoice") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match report::invoice_html(st, id) {
                Ok(html) => Response::html(html),
                Err(e) => Response::html(page(st, &user, "Invoice", &report::esc(&e))),
            }
        }
        ("POST", "/payment") => {
            if role == "scientist" {
                redirect_err("/billing", "Payments are recorded by reception or admin.")
            } else {
            let amount: f64 = get("amount").parse().unwrap_or(0.0);
            match st.record_payment(&user, geti("invoice_id"), (amount * 100.0).round() as i64) {
                Ok(()) => {
                    save_state(st, &db_path);
                    redirect_msg("/billing", "Payment recorded.")
                }
                Err(e) => redirect_err("/billing", &e),
            }
            }
        }
        ("GET", "/qc") => {
            let test_opts: String = st
                .tests
                .iter()
                .map(|t| format!("<option>{}</option>", report::esc(&t.code)))
                .collect();
            let mut rows = String::new();
            for q in st.qc.iter().rev().take(50) {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.3}</td><td>{:.2}</td><td class=\"{}\">{}</td><td>{}</td></tr>",
                    fmt_datetime(q.received),
                    report::esc(&q.test_code),
                    report::esc(&q.level),
                    q.value,
                    q.z,
                    if q.rule_flags.iter().any(|f| f.contains("REJECT")) { "held" } else { "ok" },
                    report::esc(&q.rule_flags.join(", ")),
                    report::esc(&q.analyzer)
                ));
            }
            let lockouts = st.active_qc_lockouts();
            let lockout_card = if lockouts.is_empty() {
                "<div class=\"card\"><h2>QC lockouts</h2><p>No active QC lockouts. Every test's latest QC at each level is acceptable.</p></div>".to_string()
            } else {
                let items: String = lockouts.iter().map(|l| format!(
                    "<li><strong>{} {}</strong> rejected ({}) on {}{} — {} patient results cannot be validated, reported or amended until acceptable QC is recorded at level {} after corrective action.</li>",
                    report::esc(&l.test_code), report::esc(&l.level),
                    report::esc(&l.rule_flags.join(", ")), fmt_datetime(l.received),
                    if l.analyzer.is_empty() { String::new() } else { format!(" on {}", report::esc(&l.analyzer)) },
                    report::esc(&l.test_code), report::esc(&l.level))).collect();
                format!("<div class=\"card\"><h2>Active QC lockouts ({})</h2><ul>{items}</ul></div>", lockouts.len())
            };
            Response::html(page(st, &user, "QC", &format!(
                "{}{lockout_card}<div class=\"card\"><h2>Record QC control</h2>\
                 <p><small>Westgard-style flags: 1-2s warning, 1-3s / 2-2s / R-4s reject. \
                 A rejection locks that test: its patient results cannot be validated, reported or amended \
                 until acceptable QC is recorded at the same control level after corrective action. \
                 Acceptable QC at a different level does not clear the lockout.</small></p>\
                 <form method=\"post\" action=\"/qc\"><select name=\"code\">{test_opts}</select>\
                 <input name=\"level\" placeholder=\"Level (L1/L2)\" value=\"L1\">\
                 <input name=\"value\" placeholder=\"Value\" required>\
                 <input name=\"mean\" placeholder=\"Target mean\" required>\
                 <input name=\"sd\" placeholder=\"SD\" required>\
                 <input name=\"analyzer\" placeholder=\"Analyzer\">\
                 <button>Record QC</button></form></div>\
                 <div class=\"card\"><h2>Recent QC</h2><table><tr><th>Time</th><th>Test</th><th>Level</th><th>Value</th><th>z</th><th>Rules</th><th>Analyzer</th></tr>{rows}</table></div>",
                flash(req)
            )))
        }
        ("POST", "/qc") => {
            if role == "reception" {
                redirect_err("/qc", "QC is recorded by a scientist or admin.")
            } else {
            let parse = |k: &str| get(k).parse::<f64>().unwrap_or(0.0);
            match st.record_qc(
                &user,
                &get("code"),
                &get("level"),
                parse("value"),
                parse("mean"),
                parse("sd"),
                &get("analyzer"),
            ) {
                Ok(id) => {
                    save_state(st, &db_path);
                    let q = st.qc.iter().find(|q| q.id == id).cloned();
                    match q {
                        Some(q) if q.rule_flags.iter().any(|f| f.contains("REJECT")) => {
                            redirect_err("/qc", &format!(
                                "QC REJECTED for {} {} ({}). {} patient results are now locked against validation, reporting and amendment until acceptable QC at level {}.",
                                q.test_code, q.level, q.rule_flags.join(", "), q.test_code, q.level))
                        }
                        Some(q) => redirect_msg("/qc", &format!(
                            "QC recorded for {} {} — acceptable, no lockout for that level.",
                            q.test_code, q.level)),
                        None => redirect_msg("/qc", "QC recorded."),
                    }
                }
                Err(e) => redirect_err("/qc", &e),
            }
            }
        }
        ("GET", "/catalogue") => {
            let dept_filter = req.query.get("department").cloned().unwrap_or_default();
            let mut rows = String::new();
            for t in st.tests.iter().filter(|t| dept_filter.is_empty() || t.department == dept_filter) {
                rows.push_str(&format!(
                    "<tr><td><strong>{}</strong></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\
                     <td>{} - {}</td><td>{} / {}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&t.code),
                    report::esc(&t.department),
                    report::esc(&t.name),
                    report::esc(&t.loinc),
                    report::esc(&t.unit),
                    t.ref_low,
                    t.ref_high,
                    t.crit_low,
                    t.crit_high,
                    report::esc(&t.specimen),
                    money(t.price_cents, st.config.market.currency()),
                    report::esc(
                        t.billing_codes
                            .get(st.config.market.code())
                            .map(|s| s.as_str())
                            .unwrap_or("— set —")
                    )
                ));
            }
            Response::html(page(st, &user, "Test catalogue", &format!(
                "{}<div class=\"card\"><h2>Test catalogue ({})</h2>\
                 <p><small>Seed intervals/prices are starting points. Replace with this laboratory's validated \
                 reference intervals, prices and {} codes before clinical use.</small></p>\
                 <table><tr><th>Code</th><th>Department</th><th>Test</th><th>LOINC</th><th>Unit</th><th>Reference</th><th>Critical</th><th>Specimen</th><th>Price</th><th>{}</th></tr>{rows}</table></div>\
                 <div class=\"card\"><h2>Add / update test</h2><form method=\"post\" action=\"/catalogue\">\
                 <label>Code</label><input name=\"code\" required> <label>Name</label><input name=\"name\" required size=\"36\">\
                 <label>LOINC</label><input name=\"loinc\"> <label>Unit</label><input name=\"unit\" required>\
                 <label>Reference low / high</label><input name=\"ref_low\" required><input name=\"ref_high\" required>\
                 <label>Critical low / high</label><input name=\"crit_low\" required><input name=\"crit_high\" required>\
                 <label>Specimen</label><input name=\"specimen\" value=\"Serum\">\
                 <label>Price (major currency units)</label><input name=\"price\" value=\"0\">\
                 <label>{} code for {}</label><input name=\"billing_code\">\
                 <label>Analyzer codes (comma separated)</label><input name=\"analyzer_codes\" size=\"44\">\
                 <label>Department</label><select name=\"department\">{}</select>\
                 <label>Subsection</label><input name=\"subsection\">\
                 <label>Result type</label><select name=\"result_type\"><option>numeric</option><option>qualitative</option><option>text</option><option>culture</option></select>\
                 <label>Turnaround hours / stability hours</label><input name=\"turnaround_hours\" value=\"24\" size=\"5\"><input name=\"stability_hours\" value=\"72\" size=\"5\">\
                 <label>Preparation / fasting instructions</label><input name=\"prep_instructions\" size=\"50\">\
                 <label>Send-away laboratory (blank = in-house)</label><input name=\"send_away_lab\" size=\"36\"><br>\
                 <button>Save test</button></form></div>",
                flash(req),
                st.tests.len(),
                st.config.market.billing_code_label(),
                st.config.market.billing_code_label(),
                st.config.market.billing_code_label(),
                st.config.market.code(),
                pages::dept_select_options(st)
            )))
        }
        ("POST", "/catalogue") => {
            if role != "admin" && role != "scientist" {
                redirect_err("/catalogue", "Only admin/scientist can edit the catalogue.")
            } else {
                let parse = |k: &str| get(k).parse::<f64>().unwrap_or(0.0);
                let code = get("code").to_ascii_uppercase();
                let market = st.config.market.code().to_string();
                let existing = st.tests.iter().position(|t| t.code == code);
                let mut billing = existing
                    .map(|i| st.tests[i].billing_codes.clone())
                    .unwrap_or_default();
                if !get("billing_code").is_empty() {
                    billing.insert(market, get("billing_code"));
                }
                let conversions = existing
                    .map(|i| st.tests[i].unit_conversions.clone())
                    .unwrap_or_default();
                let test = TestDef {
                    code: code.clone(),
                    name: get("name"),
                    loinc: get("loinc"),
                    unit: get("unit"),
                    ref_low: parse("ref_low"),
                    ref_high: parse("ref_high"),
                    crit_low: parse("crit_low"),
                    crit_high: parse("crit_high"),
                    decimals: 2,
                    specimen: get("specimen"),
                    price_cents: (parse("price") * 100.0).round() as i64,
                    billing_codes: billing,
                    analyzer_codes: get("analyzer_codes")
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect(),
                    unit_conversions: conversions,
                    department: {
                        let d = get("department");
                        if d.is_empty() { "BIOCHEM".into() } else { d }
                    },
                    subsection: get("subsection"),
                    result_type: {
                        let r = get("result_type");
                        if r.is_empty() { "numeric".into() } else { r }
                    },
                    turnaround_hours: geti("turnaround_hours").max(1),
                    prep_instructions: get("prep_instructions"),
                    stability_hours: geti("stability_hours").max(1),
                    send_away_lab: get("send_away_lab"),
                };
                match existing {
                    Some(i) => st.tests[i] = test,
                    None => st.tests.push(test),
                }
                st.audit(&user, "catalogue.save", &code);
                save_state(st, &db_path);
                redirect_msg("/catalogue", "Test saved.")
            }
        }
        ("GET", "/outbox") => {
            let mut rows = String::new();
            for o in st.outbox.iter().rev() {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    fmt_datetime(o.created),
                    report::esc(&o.kind),
                    report::esc(&o.recipient),
                    report::esc(&o.subject),
                    report::esc(&o.status)
                ));
            }
            Response::html(page(st, &user, "Outbox", &format!(
                "{}<div class=\"card\"><h2>Report outbox</h2>\
                 <p><small>Reports send through the laboratory's own SMTP relay when configured in Settings; \
                 otherwise they queue here and the printable report can be handed over or emailed manually. \
                 Galen never sends patient data to a third-party cloud.</small></p>\
                 <table><tr><th>Time</th><th>Kind</th><th>Recipient</th><th>Subject</th><th>Status</th></tr>{rows}</table></div>",
                flash(req)
            )))
        }
        ("GET", "/audit") => {
            let verdict = match st.verify_audit() {
                Ok(n) => format!("<span class=\"ok\">Hash chain verified — {n} entries, no tampering detected.</span>"),
                Err(seq) => format!("<span class=\"held\">HASH CHAIN BROKEN at entry {seq} — investigate before trusting records.</span>"),
            };
            let mut rows = String::new();
            for a in st.audit.iter().rev().take(200) {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td><small>{}</small></td></tr>",
                    a.seq,
                    fmt_datetime(a.ts),
                    report::esc(&a.actor),
                    report::esc(&a.action),
                    report::esc(&a.detail),
                    &a.hash[..12.min(a.hash.len())]
                ));
            }
            Response::html(page(st, &user, "Audit", &format!(
                "{}<div class=\"card\"><h2>Audit log</h2><p>{verdict}</p>\
                 <table><tr><th>#</th><th>Time</th><th>Actor</th><th>Action</th><th>Detail</th><th>Hash</th></tr>{rows}</table></div>",
                flash(req)
            )))
        }
        ("GET", "/settings") => {
            let c = &st.config;
            let sel = |m: Market| if c.market == m { " selected" } else { "" };
            let mut user_rows = String::new();
            for u in &st.users {
                user_rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&u.name),
                    report::esc(&u.role),
                    report::esc(&u.departments.join(", ")),
                    if u.centre_id > 0 { st.centre_name(u.centre_id) } else { "all centres".into() },
                    if u.courier_id > 0 { st.courier_name(u.courier_id) } else { String::new() }
                ));
            }
            Response::html(page(st, &user, "Settings", &format!(
                "{}<div class=\"card\"><h2>Laboratory settings</h2>\
                 <form method=\"post\" action=\"/settings\">\
                 <label>Lab name</label><input name=\"lab_name\" value=\"{}\" size=\"44\">\
                 <label>Address</label><input name=\"lab_address\" value=\"{}\" size=\"44\">\
                 <label>Phone</label><input name=\"lab_phone\" value=\"{}\">\
                 <label>Email</label><input name=\"lab_email\" value=\"{}\" size=\"34\">\
                 <label>Market pack</label><select name=\"market\">\
                 <option value=\"SG\"{}>Singapore (SGD, GST, NEHR)</option>\
                 <option value=\"AU\"{}>Australia (AUD, GST, MBS)</option>\
                 <option value=\"US\"{}>United States (USD, CPT, CLIA/HIPAA)</option>\
                 <option value=\"EU\"{}>Europe (EUR, VAT, GDPR — set country)</option></select>\
                 <label>EU country (if Europe)</label><input name=\"eu_country\" value=\"{}\">\
                 <label>Tax rate override % (blank = market default)</label><input name=\"tax_pct\" value=\"{}\">\
                 <label>Delta-check limit %</label><input name=\"delta_limit\" value=\"{}\">\
                 <h3>Report email (lab's own SMTP relay)</h3>\
                 <label>SMTP host (blank = queue only)</label><input name=\"smtp_host\" value=\"{}\">\
                 <label>SMTP port</label><input name=\"smtp_port\" value=\"{}\">\
                 <label>From address</label><input name=\"smtp_from\" value=\"{}\" size=\"34\"><br>\
                 <button>Save settings</button></form>\
                 <p><small>Plain SMTP to a local relay. For authenticated/TLS submission, point Galen at the \
                 lab mail server's internal relay — patient data stays inside the lab network.</small></p></div>\
                 <div class=\"card\"><h2>Users</h2><table><tr><th>Name</th><th>Role</th><th>Departments</th><th>Centre</th><th>Courier</th></tr>{user_rows}</table>\
                 <form method=\"post\" action=\"/users\">\
                 <label>Name</label><input name=\"name\" required>\
                 <label>Role</label><select name=\"role\"><option>scientist</option><option>supervisor</option><option>reception</option><option>collector</option><option>courier</option><option>admin</option></select>\
                 <label>Password</label><input name=\"password\" type=\"password\" required>\
                 <label>Departments (comma separated codes; blank = all for scientist, ALL = all)</label><input name=\"departments\" size=\"44\" placeholder=\"BIOCHEM,HAEM\">\
                 <label>Collection centre id (0 = all centres; centre staff see only their site)</label><input name=\"centre_id\" value=\"0\" size=\"5\">\
                 <label>Courier id (courier role only; sees only own runs)</label><input name=\"courier_id\" value=\"0\" size=\"5\">\
                 <button>Add / reset user</button></form>\
                 <p><small>Department assignments restrict validation to those departments. Centre assignment restricts patients/appointments/specimens to that site. Courier logins only see their own runs and specimens, never results.</small></p>\
                 <p><small>Default login is admin / galen — change it immediately by resetting the admin password here.</small></p></div>",
                flash(req),
                report::esc(&c.lab_name),
                report::esc(&c.lab_address),
                report::esc(&c.lab_phone),
                report::esc(&c.lab_email),
                sel(Market::Sg),
                sel(Market::Au),
                sel(Market::Us),
                sel(Market::Eu),
                report::esc(&c.eu_country),
                c.tax_bp_override.map(|v| format!("{:.2}", v as f64 / 100.0)).unwrap_or_default(),
                c.delta_limit_pct,
                report::esc(&c.smtp_host),
                c.smtp_port,
                report::esc(&c.smtp_from),
            )))
        }
        ("POST", "/settings") => {
            if role != "admin" {
                redirect_err("/settings", "Only admin can change settings.")
            } else {
                st.config.lab_name = get("lab_name");
                st.config.lab_address = get("lab_address");
                st.config.lab_phone = get("lab_phone");
                st.config.lab_email = get("lab_email");
                st.config.market = Market::parse(&get("market"));
                st.config.eu_country = get("eu_country");
                st.config.tax_bp_override = get("tax_pct")
                    .parse::<f64>()
                    .ok()
                    .map(|v| (v * 100.0).round() as i64);
                if let Ok(v) = get("delta_limit").parse::<f64>() {
                    st.config.delta_limit_pct = v;
                }
                st.config.smtp_host = get("smtp_host");
                st.config.smtp_port = get("smtp_port").parse().unwrap_or(25);
                st.config.smtp_from = get("smtp_from");
                st.audit(&user, "settings.save", st.config.market.code());
                save_state(st, &db_path);
                redirect_msg("/settings", "Settings saved.")
            }
        }
        ("POST", "/users") => {
            if role != "admin" {
                redirect_err("/settings", "Only admin can manage users.")
            } else {
                let name = get("name");
                let hash = hash_password(&name, &get("password"));
                let departments: Vec<String> = get("departments")
                    .split(',')
                    .map(|s| s.trim().to_ascii_uppercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                match st.users.iter_mut().find(|u| u.name == name) {
                    Some(u) => {
                        u.role = get("role");
                        u.password_hash = hash;
                        u.departments = departments;
                        u.centre_id = geti("centre_id");
                        u.courier_id = geti("courier_id");
                    }
                    None => st.users.push(User {
                        name: name.clone(),
                        role: get("role"),
                        password_hash: hash,
                        departments,
                        centre_id: geti("centre_id"),
                        courier_id: geti("courier_id"),
                    }),
                }
                st.audit(&user, "user.save", &name);
                save_state(st, &db_path);
                redirect_msg("/settings", "User saved.")
            }
        }
        ("GET", "/specimens") => {
            let visible = st.visible_centre_ids(&user, &role);
            let mut rows = String::new();
            for sp in st.full.specimens.iter().rev()
                .filter(|sp| visible.as_ref().map(|v| v.contains(&sp.centre_id)).unwrap_or(true))
                .take(200) {
                rows.push_str(&format!(
                    "<tr><td><a href=\"/order?id={}\">{}</a><br><small>{}</small></td><td>{}</td><td>{}</td><td>{}</td><td><strong>{}</strong></td><td>{}</td><td>{}</td>\
                     <td><form method=\"post\" action=\"/specimen-action\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"specimen_id\" value=\"{}\">\
                     <select name=\"action\"><option value=\"receive\">Receive</option><option value=\"inlab\">In laboratory</option>\
                     <option value=\"store\">Store</option><option value=\"reject\">Reject</option><option value=\"dispose\">Dispose</option></select>\
                     <input name=\"detail\" placeholder=\"location / rejection reason\" size=\"18\">\
                     <button class=\"small\">Apply</button></form> \
                     <form method=\"post\" action=\"/aliquot\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"specimen_id\" value=\"{}\">\
                     <input name=\"location\" placeholder=\"aliquot location\" size=\"14\">\
                     <button class=\"small\">Aliquot</button></form></td></tr>",
                    sp.order_id,
                    report::esc(&sp.accession),
                    report::esc(&sp.barcode),
                    report::esc(&sp.department),
                    report::esc(&sp.specimen_type),
                    report::esc(&sp.container),
                    report::esc(&sp.status),
                    report::esc(&sp.location),
                    if sp.parent_id > 0 { "aliquot" } else { "primary" },
                    sp.id,
                    sp.id
                ));
            }
            Response::html(page(st, &user, "Specimens", &format!(
                "{}<div class=\"card\"><h2>Specimens &amp; chain of custody ({})</h2>\
                 <p><small>One specimen per department + specimen type is created with every order, routed to its department. Receive, store, reject \
                 (reason required), aliquot and dispose with a full audit trail.</small></p>\
                 <table><tr><th>Accession / barcode</th><th>Department</th><th>Type</th><th>Container</th><th>Status</th><th>Location</th><th></th><th>Action</th></tr>{rows}</table></div>",
                flash(req),
                st.full.specimens.len()
            )))
        }
        ("POST", "/specimen-action") => {
            match st.specimen_action(&user, geti("specimen_id"), &get("action"), &get("detail")) {
                Ok(()) => { save_state(st, &db_path); redirect_msg("/specimens", "Specimen updated.") }
                Err(e) => redirect_err("/specimens", &e),
            }
        }
        ("POST", "/aliquot") => {
            match st.aliquot(&user, geti("specimen_id"), &get("location")) {
                Ok(_) => { save_state(st, &db_path); redirect_msg("/specimens", "Aliquot created.") }
                Err(e) => redirect_err("/specimens", &e),
            }
        }
        ("GET", "/patient") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match st.patient(id).cloned() {
                None => Response::html(page(st, &user, "Patient", "<div class=\"card\">Unknown patient.</div>")),
                Some(p) => {
                    let mut rows = String::new();
                    for r in st.results.iter().filter(|r| {
                        st.order(r.order_id).map(|o| o.patient_id == id).unwrap_or(false)
                            && matches!(r.status, ResultStatus::Validated | ResultStatus::Reported)
                    }) {
                        rows.push_str(&format!(
                            "<tr><td>{}</td><td>{}</td><td>{}</td><td><strong>{}</strong> {}</td><td class=\"flag\">{}</td><td>{}</td></tr>",
                            fmt_date(r.received),
                            report::esc(&r.accession),
                            report::esc(&r.test_code),
                            r.value.map(|v| v.to_string()).unwrap_or_else(|| report::esc(&r.text_value)),
                            report::esc(&r.unit),
                            report::esc(&r.flag),
                            report::esc(&r.validated_by)
                        ));
                    }
                    let mut order_rows = String::new();
                    for o in st.orders.iter().filter(|o| o.patient_id == id).rev() {
                        order_rows.push_str(&format!(
                            "<tr><td><a href=\"/order?id={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td></tr>",
                            o.id, report::esc(&o.accession), report::esc(&o.test_codes.join(", ")),
                            fmt_date(o.created), o.status.label()
                        ));
                    }
                    Response::html(page(st, &user, "Patient", &format!(
                        "{}<div class=\"card\"><h2>{} ({})</h2><p>DOB {} &nbsp; {} &nbsp; {} &nbsp; {}</p></div>\
                         <div class=\"card\"><h2>Cumulative validated results</h2>\
                         <table><tr><th>Date</th><th>Accession</th><th>Test</th><th>Result</th><th>Flag</th><th>Validated by</th></tr>{rows}</table></div>\
                         <div class=\"card\"><h2>Orders</h2><table><tr><th>Accession</th><th>Tests</th><th>Date</th><th>Status</th></tr>{order_rows}</table></div>",
                        flash(req), report::esc(&p.name), report::esc(&p.mrn), report::esc(&p.dob),
                        report::esc(&p.sex), report::esc(&p.email), report::esc(&p.phone)
                    )))
                }
            }
        }
        ("GET", "/cases") => {
            let patient_opts: String = st.patients.iter().map(|p| format!("<option value=\"{}\">{} ({})</option>", p.id, report::esc(&p.name), report::esc(&p.mrn))).collect();
            let doctor_opts: String = st.doctors.iter().map(|d| format!("<option value=\"{}\">{}</option>", d.id, report::esc(&d.name))).collect();
            let mut rows = String::new();
            for c in st.full.cases.iter().rev() {
                rows.push_str(&format!(
                    "<tr><td><a href=\"/case?id={}\">{}</a></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    c.id, report::esc(&c.accession), report::esc(&c.discipline),
                    report::esc(st.patient(c.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                    report::esc(&c.specimen_description), report::esc(&c.status)
                ));
            }
            Response::html(page(st, &user, "Cases", &format!(
                "{}<div class=\"card\"><h2>New histopathology / microbiology / cytology case</h2>\
                 <form method=\"post\" action=\"/cases\">\
                 <label>Patient</label><select name=\"patient_id\">{patient_opts}</select>\
                 <label>Doctor</label><select name=\"doctor_id\"><option value=\"0\">— none —</option>{doctor_opts}</select>\
                 <label>Discipline</label><select name=\"discipline\"><option>Histopathology</option><option>Microbiology</option><option>Cytology</option></select>\
                 <label>Specimen description</label><input name=\"specimen\" size=\"50\" required>\
                 <label>Clinical history</label><input name=\"history\" size=\"50\"><br>\
                 <button>Create case</button></form></div>\
                 <div class=\"card\"><h2>Cases ({})</h2><table><tr><th>Accession</th><th>Discipline</th><th>Patient</th><th>Specimen</th><th>Status</th></tr>{rows}</table></div>",
                flash(req), st.full.cases.len()
            )))
        }
        ("POST", "/cases") => {
            match st.add_case(&user, geti("patient_id"), geti("doctor_id"), &get("discipline"), &get("specimen"), &get("history")) {
                Ok(id) => { save_state(st, &db_path); redirect_msg(&format!("/case?id={id}"), "Case created.") }
                Err(e) => redirect_err("/cases", &e),
            }
        }
        ("GET", "/case") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match st.full.cases.iter().find(|c| c.id == id).cloned() {
                None => Response::html(page(st, &user, "Case", "<div class=\"card\">Unknown case.</div>")),
                Some(c) => Response::html(page(st, &user, "Case", &format!(
                    "{}<div class=\"card\"><h2>{} — {}</h2>\
                     <p>Patient: <strong>{}</strong> &nbsp; Specimen: {} &nbsp; Status: <strong>{}</strong></p>\
                     <p><a class=\"btn\" href=\"/case-report?id={id}\" target=\"_blank\">Printable report</a></p>\
                     <form method=\"post\" action=\"/case-update\">\
                     <input type=\"hidden\" name=\"case_id\" value=\"{id}\">\
                     <label>Macroscopic</label><textarea name=\"macroscopic\" rows=\"3\">{}</textarea>\
                     <label>Microscopic</label><textarea name=\"microscopic\" rows=\"3\">{}</textarea>\
                     <label>Culture</label><textarea name=\"culture\" rows=\"2\">{}</textarea>\
                     <label>Sensitivity</label><textarea name=\"sensitivity\" rows=\"2\">{}</textarea>\
                     <label>Report (authored by qualified professional)</label><textarea name=\"report_text\" rows=\"4\">{}</textarea>\
                     <button name=\"report\" value=\"0\">Save draft</button> \
                     <button class=\"gold\" name=\"report\" value=\"1\">Report case</button></form></div>",
                    flash(req), report::esc(&c.accession), report::esc(&c.discipline),
                    report::esc(st.patient(c.patient_id).map(|p| p.name.as_str()).unwrap_or("")),
                    report::esc(&c.specimen_description), report::esc(&c.status),
                    report::esc(&c.macroscopic), report::esc(&c.microscopic),
                    report::esc(&c.culture), report::esc(&c.sensitivity), report::esc(&c.report_text)
                ))),
            }
        }
        ("POST", "/case-update") => {
            match st.update_case(&user, &role, geti("case_id"), &get("macroscopic"), &get("microscopic"), &get("culture"), &get("sensitivity"), &get("report_text"), get("report") == "1") {
                Ok(()) => { save_state(st, &db_path); redirect_msg(&format!("/case?id={}", geti("case_id")), "Case saved.") }
                Err(e) => redirect_err(&format!("/case?id={}", geti("case_id")), &e),
            }
        }
        ("GET", "/case-report") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match report::case_report_html(st, id) {
                Ok(html) => Response::html(html),
                Err(e) => Response::html(page(st, &user, "Case report", &report::esc(&e))),
            }
        }
        ("GET", "/instruments") => {
            let mut rows = String::new();
            for i in &st.full.instruments {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{} {}</td><td>{}</td><td>{}</td><td>{}:{}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&i.name), report::esc(&i.vendor), report::esc(&i.model),
                    report::esc(&i.discipline), report::esc(&i.protocol),
                    report::esc(&i.host), i.port, report::esc(&i.status),
                    if i.last_seen > 0 { fmt_datetime(i.last_seen) } else { "—".into() }
                ));
            }
            let mut msg_rows = String::new();
            for m in st.full.messages.iter().rev().take(50) {
                msg_rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    fmt_datetime(m.ts), report::esc(&m.direction), report::esc(&m.protocol), report::esc(&m.summary)
                ));
            }
            Response::html(page(st, &user, "Instruments", &format!(
                "{}<div class=\"card\"><h2>Instruments</h2>\
                 <table><tr><th>Name</th><th>Vendor / model</th><th>Discipline</th><th>Protocol</th><th>Host</th><th>Status</th><th>Last message</th></tr>{rows}</table>\
                 <h3>Add / update instrument</h3><form method=\"post\" action=\"/instruments\">\
                 <input name=\"name\" placeholder=\"Name\" required> <input name=\"vendor\" placeholder=\"Vendor\"> \
                 <input name=\"model\" placeholder=\"Model\">\
                 <input name=\"discipline\" placeholder=\"Discipline\">\
                 <label>Department</label><select name=\"department\">{}</select>\
                 <select name=\"protocol\"><option>ASTM</option><option>HL7</option><option>CSV</option><option>Serial-TCP bridge</option></select>\
                 <input name=\"host\" placeholder=\"Host/IP\"> <input name=\"port\" placeholder=\"Port\" value=\"2575\" size=\"6\">\
                 <select name=\"status\"><option>Active</option><option>Maintenance</option><option>Offline</option></select>\
                 <button>Save instrument</button></form>\
                 <p><small>Analyzers connect to Galen TCP 2575, or Galen answers their ASTM host query with a \
                 bidirectional worklist so orders are never re-keyed at the instrument. \
                 Download pending worklist: <a href=\"/worklist\">ASTM worklist</a>.</small></p></div>\
                 <div class=\"card\"><h2>Interface message log</h2>\
                 <table><tr><th>Time</th><th>Direction</th><th>Protocol</th><th>Summary</th></tr>{msg_rows}</table></div>",
                flash(req),
                pages::dept_select_options(st)
            )))
        }
        ("POST", "/instruments") => {
            let name = get("name");
            let inst = crate::full::Instrument {
                id: 0,
                name: name.clone(),
                vendor: get("vendor"),
                model: get("model"),
                discipline: get("discipline"),
                department: {
                    let d = get("department");
                    if d.is_empty() { get("discipline") } else { d }
                },
                protocol: get("protocol"),
                host: get("host"),
                port: get("port").parse().unwrap_or(2575),
                status: get("status"),
                last_seen: 0,
                notes: String::new(),
            };
            match st.full.instruments.iter_mut().find(|i| i.name == name) {
                Some(existing) => {
                    let id = existing.id;
                    let last = existing.last_seen;
                    *existing = inst;
                    existing.id = id;
                    existing.last_seen = last;
                }
                None => {
                    let mut inst = inst;
                    inst.id = st.id();
                    st.full.instruments.push(inst);
                }
            }
            st.audit(&user, "instrument.save", &name);
            save_state(st, &db_path);
            redirect_msg("/instruments", "Instrument saved.")
        }
        ("GET", "/worklist") => {
            let dept = req.query.get("department").cloned();
            let wl = analyzer::build_astm_worklist_filtered(st, None, dept.as_deref());
            st.log_message("Outbound", "ASTM", "worklist download", &wl);
            save_state(st, &db_path);
            Response::text(wl.replace('\u{0005}', "").replace('\u{0004}', ""), "text/plain; charset=utf-8")
        }
        ("GET", "/orm") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            match analyzer::build_hl7_orm(st, id) {
                Ok(text) => Response::text(text, "text/plain; charset=utf-8"),
                Err(e) => Response::text(e, "text/plain"),
            }
        }
        ("GET", "/inventory") => {
            let mut rows = String::new();
            for r in &st.full.reagents {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} {}</td><td>{}</td><td>{}</td></tr>",
                    report::esc(&r.name), report::esc(&r.lot), report::esc(&r.expiry),
                    r.quantity, report::esc(&r.unit), report::esc(&r.storage), report::esc(&r.supplier)
                ));
            }
            let mut cal_rows = String::new();
            for c in st.full.calibrations.iter().rev().take(50) {
                cal_rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"{}\">{}</td><td>{}</td><td>{}</td></tr>",
                    fmt_date(c.performed_at), report::esc(&c.instrument), report::esc(&c.test_code),
                    report::esc(&c.calibrator_lot),
                    if c.result == "Pass" { "ok" } else { "held" }, report::esc(&c.result),
                    report::esc(&c.performed_by), report::esc(&c.due_date)
                ));
            }
            let alerts: String = st.reagent_alerts().iter().map(|a| format!("<div class=\"err\">{}</div>", report::esc(a))).collect();
            Response::html(page(st, &user, "Inventory", &format!(
                "{}{alerts}<div class=\"card\"><h2>Reagents &amp; consumables</h2>\
                 <table><tr><th>Name</th><th>Lot</th><th>Expiry</th><th>Quantity</th><th>Storage</th><th>Supplier</th></tr>{rows}</table>\
                 <h3>Add reagent lot</h3><form method=\"post\" action=\"/reagents\">\
                 <input name=\"name\" placeholder=\"Name\" required> <input name=\"lot\" placeholder=\"Lot\" required>\
                 <input name=\"expiry\" type=\"date\"> <input name=\"quantity\" placeholder=\"Qty\" size=\"6\">\
                 <input name=\"unit\" placeholder=\"Unit\" size=\"8\"> <input name=\"reorder\" placeholder=\"Reorder at\" size=\"8\">\
                 <input name=\"storage\" placeholder=\"Storage\"> <input name=\"supplier\" placeholder=\"Supplier\">\
                 <button>Add lot</button></form></div>\
                 <div class=\"card\"><h2>Calibration records</h2>\
                 <table><tr><th>Date</th><th>Instrument</th><th>Test</th><th>Calibrator lot</th><th>Result</th><th>By</th><th>Due</th></tr>{cal_rows}</table>\
                 <h3>Record calibration</h3><form method=\"post\" action=\"/calibrations\">\
                 <input name=\"instrument\" placeholder=\"Instrument\" required> <input name=\"code\" placeholder=\"Test code\" required size=\"8\">\
                 <input name=\"lot\" placeholder=\"Calibrator lot\">\
                 <select name=\"result\"><option>Pass</option><option>Fail</option></select>\
                 <input name=\"due\" type=\"date\"> <button>Record</button></form></div>",
                flash(req)
            )))
        }
        ("POST", "/reagents") => {
            let id = st.id();
            st.full.reagents.push(crate::full::Reagent {
                id,
                name: get("name"),
                lot: get("lot"),
                expiry: get("expiry"),
                quantity: get("quantity").parse().unwrap_or(0.0),
                unit: get("unit"),
                reorder_level: get("reorder").parse().unwrap_or(0.0),
                storage: get("storage"),
                supplier: get("supplier"),
            });
            st.audit(&user, "reagent.add", &get("name"));
            save_state(st, &db_path);
            redirect_msg("/inventory", "Reagent lot added.")
        }
        ("POST", "/calibrations") => {
            let id = st.id();
            st.full.calibrations.push(crate::full::Calibration {
                id,
                instrument: get("instrument"),
                test_code: get("code"),
                calibrator_lot: get("lot"),
                result: get("result"),
                performed_by: user.clone(),
                performed_at: now_unix(),
                due_date: get("due"),
            });
            st.audit(&user, "calibration.record", &get("code"));
            save_state(st, &db_path);
            redirect_msg("/inventory", "Calibration recorded.")
        }
        ("GET", "/critical") => {
            let mut rows = String::new();
            for c in st.full.critical_calls.iter().rev() {
                rows.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td><strong>{}</strong></td><td>{}</td><td class=\"{}\">{}</td>\
                     <td><form method=\"post\" action=\"/critical-call\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"call_id\" value=\"{}\">\
                     <input name=\"acknowledged_by\" placeholder=\"acknowledged by\" size=\"16\">\
                     <input name=\"notes\" placeholder=\"notes\" size=\"16\">\
                     <button class=\"small\">Record call</button></form></td></tr>",
                    report::esc(&c.accession), report::esc(&c.test_code), report::esc(&c.value),
                    report::esc(&c.called_to),
                    if c.status == "Pending" { "held" } else { "ok" }, report::esc(&c.status),
                    c.id
                ));
            }
            Response::html(page(st, &user, "Critical calls", &format!(
                "{}<div class=\"card\"><h2>Critical result call log</h2>\
                 <p><small>Every critical (HH/LL) result enters this log automatically. Record who was called \
                 and who acknowledged — assessors ask for exactly this.</small></p>\
                 <table><tr><th>Accession</th><th>Test</th><th>Value</th><th>Call to</th><th>Status</th><th>Record</th></tr>{rows}</table></div>",
                flash(req)
            )))
        }
        ("POST", "/critical-call") => {
            let call_id = geti("call_id");
            if let Some(c) = st.full.critical_calls.iter_mut().find(|c| c.id == call_id) {
                c.called_by = user.clone();
                c.called_at = now_unix();
                c.acknowledged_by = get("acknowledged_by");
                c.notes = get("notes");
                c.status = if c.acknowledged_by.is_empty() { "Called".into() } else { "Acknowledged".into() };
                let acc = c.accession.clone();
                st.audit(&user, "critical.call", &acc);
            }
            save_state(st, &db_path);
            redirect_msg("/critical", "Critical call recorded.")
        }
        ("POST", "/amend") => {
            let order_id = geti("order_id");
            match st.amend_result(&user, &role, geti("result_id"), &get("new_value"), &get("reason")) {
                Ok(_) => { save_state(st, &db_path); redirect_msg(&format!("/order?id={order_id}"), "Result amended; original kept.") }
                Err(e) => redirect_err(&format!("/order?id={order_id}"), &e),
            }
        }
        ("GET", "/exports") => {
            Response::html(page(st, &user, "Exports", &format!(
                "{}<div class=\"card\"><h2>Backup &amp; export</h2>\
                 <p><a class=\"btn gold\" href=\"/backup\">Download full backup (JSON)</a></p>\
                 <p>CSV exports: <a href=\"/export?kind=patients\">patients</a> · \
                 <a href=\"/export?kind=orders\">orders</a> · <a href=\"/export?kind=results\">results</a> · \
                 <a href=\"/export?kind=invoices\">invoices</a> · <a href=\"/export?kind=specimens\">specimens</a> · \
                 <a href=\"/export?kind=audit\">audit</a> · <a href=\"/export?kind=departments\">departments</a> ·\
                 <a href=\"/export?kind=components\">blood components</a> · <a href=\"/export?kind=referrals\">referrals</a> ·\
                 <a href=\"/export?kind=custody\">toxicology custody</a> · <a href=\"/export?kind=centres\">collection centres</a> ·\
                 <a href=\"/export?kind=appointments\">appointments</a> · <a href=\"/export?kind=manifests\">transport manifests</a> ·\
                 <a href=\"/export?kind=runs\">courier runs</a> · <a href=\"/export?kind=incidents\">transport incidents</a></p>\
                 <p>Payer claim export ({}): <a href=\"/claims\">download claim file</a></p>\
                 <p><small>The whole laboratory database is one JSON file. Back it up by copying it; \
                 restore by replacing it while Galen is stopped. No cloud, no lock-in — your data is yours.</small></p></div>",
                flash(req), st.config.market.code()
            )))
        }
        ("GET", "/backup") => {
            Response::text(st.to_json().to_string_pretty(), "application/json")
        }
        ("GET", "/export") => {
            let kind = req.query.get("kind").cloned().unwrap_or_default();
            match report::export_csv(st, &kind) {
                Ok(csv) => Response::text(csv, "text/csv; charset=utf-8"),
                Err(e) => Response::text(e, "text/plain"),
            }
        }
        ("GET", "/claims") => {
            Response::text(report::claim_export(st), "text/plain; charset=utf-8")
        }
        ("GET", "/departments") => Response::html(page(st, &user, "Departments",
            &format!("{}{}", flash(req), pages::departments_page(st)))),
        ("GET", "/department") => {
            let code = req.query.get("code").cloned().unwrap_or_default();
            Response::html(page(st, &user, "Department",
                &format!("{}{}", flash(req), pages::department_page(st, &code))))
        }
        ("GET", "/bloodbank") => Response::html(page(st, &user, "Blood bank",
            &format!("{}{}", flash(req), pages::bloodbank_page(st)))),
        ("GET", "/referrals") => Response::html(page(st, &user, "Referred / custody",
            &format!("{}{}", flash(req), pages::referrals_page(st)))),
        ("GET", "/centres") => Response::html(page(st, &user, "Collection centres",
            &format!("{}{}", flash(req), pages::centres_page(st, &user, &role)))),
        ("GET", "/appointments") => {
            let date = req.query.get("date").cloned().unwrap_or_default();
            Response::html(page(st, &user, "Appointments",
                &format!("{}{}", flash(req), pages::appointments_page(st, &user, &role, &date))))
        }
        ("GET", "/couriers") => Response::html(page(st, &user, "Couriers",
            &format!("{}{}", flash(req), pages::couriers_page(st)))),
        ("GET", "/courier") => Response::html(page(st, &user, "My courier runs",
            &format!("{}{}", flash(req), pages::courier_home_page(st, &user)))),
        ("GET", "/run") => {
            let id: i64 = req.query.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
            Response::html(page(st, &user, "Courier run",
                &format!("{}{}", flash(req), pages::run_page(st, &user, &role, id))))
        }
        ("POST", "/department-supervisor") | ("POST", "/bloodbank")
        | ("POST", "/referral-action") | ("POST", "/custody") | ("POST", "/custody-transfer")
        | ("POST", "/centres") | ("POST", "/appointments") | ("POST", "/walkin")
        | ("POST", "/appointment-action") | ("POST", "/couriers") | ("POST", "/run-action")
        | ("POST", "/bag") | ("POST", "/scan-pickup") | ("POST", "/scan-delivery")
        | ("POST", "/incident") => {
            match pages::handle_post(st, &user, &role, &req.path, f) {
                Ok((to, msg)) => {
                    save_state(st, &db_path);
                    if to.contains('?') {
                        Response::redirect(&format!("{to}&msg={}", enc(&msg)))
                    } else {
                        redirect_msg(&to, &msg)
                    }
                }
                Err(e) => redirect_err(
                    match req.path.as_str() {
                        "/bloodbank" => "/bloodbank",
                        "/referral-action" | "/custody" | "/custody-transfer" => "/referrals",
                        "/centres" => "/centres",
                        "/appointments" | "/walkin" | "/appointment-action" => "/appointments",
                        "/couriers" => "/couriers",
                        _ if role == "courier" => "/courier",
                        _ => "/couriers",
                    },
                    &e,
                ),
            }
        }
        _ => {
            let mut r = Response::html(page(
                st,
                &user,
                "Not found",
                "<div class=\"card\"><h2>Not found</h2><p><a href=\"/\">Dashboard</a></p></div>",
            ));
            r.status = 404;
            r
        }
    };
    resp
}

fn login_page(error: &str) -> String {
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Galen login</title>\
         <style>{CSS}main{{max-width:420px}}</style></head><body>\
         <header><div><div class=\"brand\">GALEN<span>.</span></div>\
         <div class=\"sub\">Free pathology laboratory system</div></div></header>\
         <main><div class=\"card\"><h2>Log in</h2>{}\
         <form method=\"post\" action=\"/login\">\
         <label>Name</label><input name=\"name\" required autofocus>\
         <label>Password</label><input name=\"password\" type=\"password\" required><br>\
         <button>Log in</button></form>\
         <p><small>First run: admin / galen — change it in Settings immediately.</small></p></div></main></body></html>",
        if error.is_empty() {
            String::new()
        } else {
            format!("<div class=\"err\">{}</div>", report::esc(error))
        }
    )
}

/// Send (or queue) a validated report to patient/doctor. Refuses when the
/// order is not fully validated — no partial silent release.
fn send_report(st: &mut State, actor: &str, order_id: i64, audience: &str) -> Result<String, String> {
    let missing = st.reportable_missing(order_id);
    if !missing.is_empty() {
        return Err(format!(
            "report not sent: no validated result for {}",
            missing.join(", ")
        ));
    }
    let order = st.order(order_id).cloned().ok_or("unknown order")?;
    let recipient = if audience == "Doctor" {
        st.doctor(order.doctor_id).map(|d| d.email.clone()).unwrap_or_default()
    } else {
        st.patient(order.patient_id).map(|p| p.email.clone()).unwrap_or_default()
    };
    if recipient.is_empty() {
        return Err(format!("no email address on file for {audience}"));
    }
    let html = report::report_html(st, order_id, audience)?;
    let subject = format!("Pathology report {} — {}", order.accession, st.config.lab_name);
    let status = if st.config.smtp_host.is_empty() {
        "Queued (no SMTP relay configured)".to_string()
    } else {
        match smtp_send(
            &st.config.smtp_host,
            st.config.smtp_port,
            &st.config.smtp_from,
            &recipient,
            &subject,
            &html,
        ) {
            Ok(()) => "Sent".to_string(),
            Err(e) => format!("Failed: {e}"),
        }
    };
    let id = st.id();
    st.outbox.push(OutboxItem {
        id,
        kind: format!("{}-report", audience.to_ascii_lowercase()),
        order_id,
        recipient: recipient.clone(),
        subject,
        status: status.clone(),
        created: now_unix(),
    });
    if status == "Sent" || status.starts_with("Queued") {
        st.mark_reported(actor, order_id)?;
    }
    st.audit(actor, "report.send", &format!("{} to {recipient}: {status}", order.accession));
    Ok(format!("Report to {recipient}: {status}"))
}

/// Minimal plain SMTP client for a lab-internal relay (no TLS/auth).
fn smtp_send(
    host: &str,
    port: u16,
    from: &str,
    to: &str,
    subject: &str,
    html: &str,
) -> Result<(), String> {
    let mut stream = TcpStream::connect((host, port)).map_err(|e| format!("connect {host}:{port}: {e}"))?;
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let read_reply = |stream: &mut TcpStream| -> Result<String, String> {
        let mut buf = [0u8; 1024];
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&buf[..n]).to_string())
    };
    let cmd = |stream: &mut TcpStream, line: &str, expect: &str| -> Result<(), String> {
        stream
            .write_all(format!("{line}\r\n").as_bytes())
            .map_err(|e| e.to_string())?;
        let reply = read_reply(stream)?;
        if reply.starts_with(expect) {
            Ok(())
        } else {
            Err(format!("SMTP {line} -> {}", reply.trim()))
        }
    };
    let greeting = read_reply(&mut stream)?;
    if !greeting.starts_with("220") {
        return Err(format!("SMTP greeting: {}", greeting.trim()));
    }
    cmd(&mut stream, "HELO galen", "250")?;
    cmd(&mut stream, &format!("MAIL FROM:<{from}>"), "250")?;
    cmd(&mut stream, &format!("RCPT TO:<{to}>"), "250")?;
    cmd(&mut stream, "DATA", "354")?;
    let message = format!(
        "From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\nContent-Type: text/html; charset=utf-8\r\n\r\n{}\r\n.\r\n",
        html.replace("\n.", "\n..")
    );
    stream.write_all(message.as_bytes()).map_err(|e| e.to_string())?;
    let reply = read_reply(&mut stream)?;
    if !reply.starts_with("250") {
        return Err(format!("SMTP DATA -> {}", reply.trim()));
    }
    let _ = stream.write_all(b"QUIT\r\n");
    Ok(())
}
