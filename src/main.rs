//! Galen — free pathology laboratory information system.
//! Named for Galen of Pergamon, the Greek physician.
//!
//! One Rust binary, completely free, offline:
//! - GUI: patients, doctors, orders, Code 128 specimen labels
//! - Analyzer interface: ASTM E1381/E1394 + HL7 v2 ORU + CSV file-drop,
//!   TCP listener, code mapping, unit conversion, simulator
//! - Results held for named-professional validation — never auto-released
//! - Billing with AU/SG/US/EU market packs, patient + doctor reports,
//!   HL7/FHIR export, QC Westgard flags, hash-chained audit log
//!
//! Galen is workflow/integration software. It does not diagnose or
//! interpret. See docs/MARKETS-REGULATIONS.md.

mod analyzer;
mod collections;
mod departments;
mod barcode;
mod full;
mod gui;
mod json;
mod model;
mod pages;
mod report;
mod sha256;

use model::State;
use std::sync::{Arc, Mutex};

fn usage() {
    println!(
        "Galen 3.1.0 — free pathology LIS\n\n\
         USAGE:\n  galen serve [--db galen.json] [--addr 127.0.0.1:8080] [--analyzer-addr 0.0.0.0:2575]\n  \
         galen demo [--db galen-demo.json]     seed synthetic demo data and print a walkthrough\n  \
         galen ingest <file> [--db galen.json] ingest ASTM/HL7/CSV analyzer message file\n  \
         galen check [--db galen.json]         verify audit hash chain and counts\n  \
         galen version\n\n\
         First GUI login: admin / galen (change it in Settings immediately)."
    );
}

fn arg_value(args: &[String], flag: &str, default: &str) -> String {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
        .unwrap_or_else(|| default.to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("serve");
    let db = arg_value(&args, "--db", "galen.json");
    match cmd {
        "version" | "--version" | "-V" => println!("galen 3.1.0"),
        "help" | "--help" | "-h" => usage(),
        "serve" => {
            let addr = arg_value(&args, "--addr", "127.0.0.1:8080");
            let analyzer_addr = arg_value(&args, "--analyzer-addr", "0.0.0.0:2575");
            let state = State::load(&db).unwrap_or_else(|e| {
                eprintln!("galen: cannot load {db}: {e}");
                std::process::exit(1);
            });
            let app = Arc::new(Mutex::new(gui::App {
                state,
                db_path: db.clone(),
                sessions: Default::default(),
            }));
            {
                let app2 = Arc::clone(&app);
                std::thread::spawn(move || {
                    if let Err(e) = gui::serve_analyzer(app2, &analyzer_addr) {
                        eprintln!("galen analyzer: {e}");
                    }
                });
            }
            println!("Galen database: {db}");
            if let Err(e) = gui::serve(app, &addr) {
                eprintln!("galen: {e}");
                std::process::exit(1);
            }
        }
        "demo" => {
            let mut st = State::new_seeded();
            let p = st.add_patient(
                "demo",
                "DEMO Patient (synthetic)",
                "1980-01-01",
                "F",
                "+65 9000 0000",
                "demo.patient@example.com",
                "1 Demo Street",
                "",
            );
            let d = st.add_doctor(
                "demo",
                "Dr Demo (synthetic)",
                "DEMO-1",
                "Demo Clinic",
                "demo.doctor@example.com",
                "",
            );
            let oid = st
                .add_order(
                    "demo",
                    p,
                    d,
                    vec!["GLU".into(), "CREA".into(), "K".into(), "HBA1C".into()],
                    "Routine",
                    "Synthetic demo order — not a real patient.",
                )
                .unwrap();
            let msg = analyzer::simulate_astm(&st, oid).unwrap();
            let items = analyzer::parse_astm(&msg).unwrap();
            let rep = analyzer::ingest(&mut st, "demo", "SIMULATOR", &msg, items);
            let inv = st.create_invoice("demo", oid, "Patient").unwrap();
            st.save(&db).unwrap();
            let order = st.order(oid).unwrap();
            println!("Galen demo database written to {db}");
            println!("  Order {} with {} simulated analyzer results awaiting validation", order.accession, rep.accepted.len());
            println!("  Invoice {} created", st.invoices.iter().find(|i| i.id == inv).unwrap().number);
            println!("  Run: galen serve --db {db}");
            println!("  Open http://127.0.0.1:8080  login admin / galen");
            println!("  Then: Orders -> {} -> validate results -> patient/doctor report", order.accession);
        }
        "ingest" => {
            let file = args.get(2).cloned().unwrap_or_default();
            if file.is_empty() {
                eprintln!("usage: galen ingest <file> [--db galen.json]");
                std::process::exit(2);
            }
            let raw = std::fs::read_to_string(&file).unwrap_or_else(|e| {
                eprintln!("galen: read {file}: {e}");
                std::process::exit(1);
            });
            let mut st = State::load(&db).unwrap();
            let rep = analyzer::ingest_raw(&mut st, "cli-ingest", &raw);
            st.save(&db).unwrap();
            println!("Ingest {file}: {}", rep.summary());
            if !rep.errors.is_empty() {
                std::process::exit(1);
            }
        }
        "check" => {
            let st = State::load(&db).unwrap();
            match st.verify_audit() {
                Ok(n) => println!("Audit hash chain OK ({n} entries)"),
                Err(seq) => {
                    println!("AUDIT HASH CHAIN BROKEN at entry {seq}");
                    std::process::exit(1);
                }
            }
            println!(
                "Patients {} · Doctors {} · Orders {} · Results {} · Invoices {} · QC {} · Tests {}",
                st.patients.len(),
                st.doctors.len(),
                st.orders.len(),
                st.results.len(),
                st.invoices.len(),
                st.qc.len(),
                st.tests.len()
            );
            println!(
                "Market {} · {} · tax {} {:.2}%",
                st.config.market.code(),
                st.config.market.currency(),
                st.config.market.tax_name(),
                st.config.tax_bp() as f64 / 100.0
            );
        }
        other => {
            eprintln!("galen: unknown command {other}\n");
            usage();
            std::process::exit(2);
        }
    }
}
