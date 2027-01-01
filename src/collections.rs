//! Collection centres, appointment scheduling, home/mobile collection and
//! the dedicated pathology courier module.
//!
//! Collection centres: multiple sites with addresses, opening hours,
//! services, staff/collector rosters, per-centre appointment booking with
//! time slots and capacity, walk-ins and queue management, home/mobile
//! visits with run sheets, fasting/preparation instructions per test,
//! check-in with identity verification and consent, collection recording
//! linked to orders/specimens/barcodes, reminders, rescheduling,
//! cancellation, no-show tracking, workload/waiting-time/turnaround
//! reporting, and per-centre role permissions.
//!
//! Pathology couriers (first-class module): courier/driver registry and
//! rosters, vehicles, routes and runs between collection centres,
//! hospitals, clinics and the central lab, scheduled pickup windows plus
//! urgent/STAT pickup requests, route order optimised by pickup window and
//! specimen stability deadline, barcode scan at every handover, sealed
//! transport bags/boxes with a manifest per bag, temperature condition
//! recording and excursion flags (ambient/refrigerated/frozen/dry ice),
//! specimen stability countdown with late-risk alerts, proof of pickup and
//! delivery with names/times, failed pickup and delay reasons, lost/damaged
//! specimen incidents, courier workload and on-time reporting, and a
//! courier view that only shows that courier's runs and specimens, never
//! patient results. Chain of custody is unbroken and auditable from
//! collection to lab receipt.

use crate::full::Specimen;
use crate::json::Json;
use crate::model::*;

#[derive(Clone, Debug)]
pub struct CollectionCentre {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub kind: String, // Central lab / Collection centre / Hospital / Clinic
    pub address: String,
    pub phone: String,
    pub email: String,
    pub open_time: String,  // HH:MM
    pub close_time: String, // HH:MM
    pub open_days: String,  // e.g. Mon-Fri or Mon,Tue,Wed,Thu,Fri,Sat
    pub slot_minutes: i64,
    pub slot_capacity: i64,
    pub services: Vec<String>, // department codes offered
    pub staff: Vec<String>,    // collector roster names
    pub home_collection: bool,
    pub pickup_times: Vec<String>, // scheduled courier pickup HH:MM
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Appointment {
    pub id: i64,
    pub patient_id: i64,
    pub centre_id: i64,
    pub date: String, // YYYY-MM-DD
    pub time: String, // HH:MM
    pub kind: String, // Centre / Home visit / Walk-in
    pub status: String, // Booked / Checked in / Collected / Cancelled / No-show
    pub test_codes: Vec<String>,
    pub collector: String,
    pub address: String, // home visit address
    pub queue_number: i64,
    pub priority: String, // Routine / Urgent / STAT
    pub identity_verified: bool,
    pub consent_recorded: bool,
    pub prep_instructions: String,
    pub reminder_status: String, // Not sent / Queued / Sent
    pub created: i64,
    pub checked_in_at: i64,
    pub collected_at: i64,
    pub order_id: i64,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct Courier {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub licence: String,
    pub roster: String, // shift pattern text
    pub status: String, // Available / On run / Off duty
}

#[derive(Clone, Debug)]
pub struct Vehicle {
    pub id: i64,
    pub registration: String,
    pub kind: String, // Motorbike / Car / Van
    pub temp_capability: String, // Ambient / Refrigerated / Frozen / Dry ice
    pub status: String,
}

#[derive(Clone, Debug)]
pub struct RunStop {
    pub seq: i64,
    pub centre_id: i64,
    pub location_name: String,
    pub address: String,
    pub window_start: String, // HH:MM
    pub window_end: String,
    pub stability_deadline: i64, // unix; 0 = none
    pub priority: String,        // Routine / Urgent / STAT
    pub status: String,          // Pending / Picked up / Delivered / Failed
    pub arrived_at: i64,
    pub proof_name: String,
    pub fail_reason: String,
}

#[derive(Clone, Debug)]
pub struct TransportBag {
    pub id: i64,
    pub run_id: i64,
    pub seal_number: String,
    pub barcode: String,
    pub temp_requirement: String, // Ambient / Refrigerated / Frozen / Dry ice
    pub temp_recorded: Option<f64>,
    pub excursion: bool,
    pub status: String, // Sealed / With courier / Delivered / Opened at lab
    pub specimen_accessions: Vec<String>,
    pub expected_accessions: Vec<String>,
    pub picked_up_by: String,
    pub picked_up_at: i64,
    pub delivered_by: String,
    pub delivered_at: i64,
    pub received_by: String,
    pub condition_on_arrival: String,
    pub events: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct CourierRun {
    pub id: i64,
    pub courier_id: i64,
    pub vehicle_id: i64,
    pub date: String,
    pub route_name: String,
    pub status: String, // Scheduled / En route / Completed / Failed
    pub stops: Vec<RunStop>,
    pub created: i64,
    pub started_at: i64,
    pub completed_at: i64,
}

#[derive(Clone, Debug)]
pub struct TransportIncident {
    pub id: i64,
    pub run_id: i64,
    pub bag_id: i64,
    pub accession: String,
    pub kind: String, // Lost / Damaged / Delayed / Failed pickup / Temperature excursion
    pub reason: String,
    pub reported_by: String,
    pub created: i64,
    pub resolved: bool,
}

pub fn seed_centres() -> Vec<CollectionCentre> {
    let all: Vec<String> = crate::departments::seed_departments()
        .iter()
        .map(|d| d.code.clone())
        .collect();
    vec![
        CollectionCentre {
            id: 1, code: "CENTRAL".into(), name: "Central Laboratory".into(),
            kind: "Central lab".into(),
            address: "Replace with laboratory address".into(), phone: String::new(),
            email: String::new(), open_time: "07:00".into(), close_time: "19:00".into(),
            open_days: "Mon,Tue,Wed,Thu,Fri,Sat".into(), slot_minutes: 15, slot_capacity: 6,
            services: all, staff: vec![], home_collection: true,
            pickup_times: vec![], active: true,
        },
        CollectionCentre {
            id: 2, code: "CC-EXAMPLE".into(),
            name: "Example Collection Centre (replace with your site)".into(),
            kind: "Collection centre".into(),
            address: "Replace with centre address".into(), phone: String::new(),
            email: String::new(), open_time: "08:00".into(), close_time: "17:00".into(),
            open_days: "Mon,Tue,Wed,Thu,Fri".into(), slot_minutes: 15, slot_capacity: 3,
            services: vec!["BIOCHEM".into(), "HAEM".into(), "COAG".into(), "BLOODBANK".into(),
                           "URINALYSIS".into(), "TOXO".into(), "POCT".into()],
            staff: vec![], home_collection: true,
            pickup_times: vec!["10:00".into(), "13:00".into(), "16:30".into()],
            active: true,
        },
    ]
}

// ---------------- JSON ----------------

fn sj(v: &[String]) -> Json {
    Json::Arr(v.iter().map(|s| Json::s(s)).collect())
}
fn js(v: &Json, k: &str) -> Vec<String> {
    v.get(k).map(|a| a.as_arr().iter().map(|i| i.as_str().to_string()).collect()).unwrap_or_default()
}
fn g(v: &Json, k: &str) -> String {
    v.get(k).map(|x| x.as_str().to_string()).unwrap_or_default()
}
fn gi(v: &Json, k: &str) -> i64 {
    v.get(k).map(|x| x.as_i64()).unwrap_or(0)
}
fn gb(v: &Json, k: &str) -> bool {
    matches!(v.get(k), Some(Json::Bool(true)))
}

pub fn centre_to_json(c: &CollectionCentre) -> Json {
    Json::obj(vec![
        ("id", Json::Num(c.id as f64)), ("code", Json::s(&c.code)), ("name", Json::s(&c.name)),
        ("kind", Json::s(&c.kind)), ("address", Json::s(&c.address)), ("phone", Json::s(&c.phone)),
        ("email", Json::s(&c.email)), ("open_time", Json::s(&c.open_time)),
        ("close_time", Json::s(&c.close_time)), ("open_days", Json::s(&c.open_days)),
        ("slot_minutes", Json::Num(c.slot_minutes as f64)),
        ("slot_capacity", Json::Num(c.slot_capacity as f64)),
        ("services", sj(&c.services)), ("staff", sj(&c.staff)),
        ("home_collection", Json::Bool(c.home_collection)),
        ("pickup_times", sj(&c.pickup_times)), ("active", Json::Bool(c.active)),
    ])
}
pub fn centre_from_json(v: &Json) -> CollectionCentre {
    CollectionCentre {
        id: gi(v, "id"), code: g(v, "code"), name: g(v, "name"), kind: g(v, "kind"),
        address: g(v, "address"), phone: g(v, "phone"), email: g(v, "email"),
        open_time: g(v, "open_time"), close_time: g(v, "close_time"), open_days: g(v, "open_days"),
        slot_minutes: if gi(v, "slot_minutes") == 0 { 15 } else { gi(v, "slot_minutes") },
        slot_capacity: if gi(v, "slot_capacity") == 0 { 3 } else { gi(v, "slot_capacity") },
        services: js(v, "services"), staff: js(v, "staff"),
        home_collection: gb(v, "home_collection"), pickup_times: js(v, "pickup_times"),
        active: !matches!(v.get("active"), Some(Json::Bool(false))),
    }
}
pub fn appointment_to_json(a: &Appointment) -> Json {
    Json::obj(vec![
        ("id", Json::Num(a.id as f64)), ("patient_id", Json::Num(a.patient_id as f64)),
        ("centre_id", Json::Num(a.centre_id as f64)), ("date", Json::s(&a.date)),
        ("time", Json::s(&a.time)), ("kind", Json::s(&a.kind)), ("status", Json::s(&a.status)),
        ("test_codes", sj(&a.test_codes)), ("collector", Json::s(&a.collector)),
        ("address", Json::s(&a.address)), ("queue_number", Json::Num(a.queue_number as f64)),
        ("priority", Json::s(&a.priority)), ("identity_verified", Json::Bool(a.identity_verified)),
        ("consent_recorded", Json::Bool(a.consent_recorded)),
        ("prep_instructions", Json::s(&a.prep_instructions)),
        ("reminder_status", Json::s(&a.reminder_status)),
        ("created", Json::Num(a.created as f64)),
        ("checked_in_at", Json::Num(a.checked_in_at as f64)),
        ("collected_at", Json::Num(a.collected_at as f64)),
        ("order_id", Json::Num(a.order_id as f64)), ("notes", Json::s(&a.notes)),
    ])
}
pub fn appointment_from_json(v: &Json) -> Appointment {
    Appointment {
        id: gi(v, "id"), patient_id: gi(v, "patient_id"), centre_id: gi(v, "centre_id"),
        date: g(v, "date"), time: g(v, "time"), kind: g(v, "kind"), status: g(v, "status"),
        test_codes: js(v, "test_codes"), collector: g(v, "collector"), address: g(v, "address"),
        queue_number: gi(v, "queue_number"), priority: g(v, "priority"),
        identity_verified: gb(v, "identity_verified"), consent_recorded: gb(v, "consent_recorded"),
        prep_instructions: g(v, "prep_instructions"), reminder_status: g(v, "reminder_status"),
        created: gi(v, "created"), checked_in_at: gi(v, "checked_in_at"),
        collected_at: gi(v, "collected_at"), order_id: gi(v, "order_id"), notes: g(v, "notes"),
    }
}
pub fn courier_to_json(c: &Courier) -> Json {
    Json::obj(vec![
        ("id", Json::Num(c.id as f64)), ("name", Json::s(&c.name)), ("phone", Json::s(&c.phone)),
        ("licence", Json::s(&c.licence)), ("roster", Json::s(&c.roster)), ("status", Json::s(&c.status)),
    ])
}
pub fn courier_from_json(v: &Json) -> Courier {
    Courier { id: gi(v, "id"), name: g(v, "name"), phone: g(v, "phone"),
        licence: g(v, "licence"), roster: g(v, "roster"), status: g(v, "status") }
}
pub fn vehicle_to_json(c: &Vehicle) -> Json {
    Json::obj(vec![
        ("id", Json::Num(c.id as f64)), ("registration", Json::s(&c.registration)),
        ("kind", Json::s(&c.kind)), ("temp_capability", Json::s(&c.temp_capability)),
        ("status", Json::s(&c.status)),
    ])
}
pub fn vehicle_from_json(v: &Json) -> Vehicle {
    Vehicle { id: gi(v, "id"), registration: g(v, "registration"), kind: g(v, "kind"),
        temp_capability: g(v, "temp_capability"), status: g(v, "status") }
}
pub fn stop_to_json(s: &RunStop) -> Json {
    Json::obj(vec![
        ("seq", Json::Num(s.seq as f64)), ("centre_id", Json::Num(s.centre_id as f64)),
        ("location_name", Json::s(&s.location_name)), ("address", Json::s(&s.address)),
        ("window_start", Json::s(&s.window_start)), ("window_end", Json::s(&s.window_end)),
        ("stability_deadline", Json::Num(s.stability_deadline as f64)),
        ("priority", Json::s(&s.priority)), ("status", Json::s(&s.status)),
        ("arrived_at", Json::Num(s.arrived_at as f64)), ("proof_name", Json::s(&s.proof_name)),
        ("fail_reason", Json::s(&s.fail_reason)),
    ])
}
pub fn stop_from_json(v: &Json) -> RunStop {
    RunStop { seq: gi(v, "seq"), centre_id: gi(v, "centre_id"), location_name: g(v, "location_name"),
        address: g(v, "address"), window_start: g(v, "window_start"), window_end: g(v, "window_end"),
        stability_deadline: gi(v, "stability_deadline"), priority: g(v, "priority"),
        status: g(v, "status"), arrived_at: gi(v, "arrived_at"), proof_name: g(v, "proof_name"),
        fail_reason: g(v, "fail_reason") }
}
pub fn run_to_json(r: &CourierRun) -> Json {
    Json::obj(vec![
        ("id", Json::Num(r.id as f64)), ("courier_id", Json::Num(r.courier_id as f64)),
        ("vehicle_id", Json::Num(r.vehicle_id as f64)), ("date", Json::s(&r.date)),
        ("route_name", Json::s(&r.route_name)), ("status", Json::s(&r.status)),
        ("stops", Json::Arr(r.stops.iter().map(stop_to_json).collect())),
        ("created", Json::Num(r.created as f64)), ("started_at", Json::Num(r.started_at as f64)),
        ("completed_at", Json::Num(r.completed_at as f64)),
    ])
}
pub fn run_from_json(v: &Json) -> CourierRun {
    CourierRun { id: gi(v, "id"), courier_id: gi(v, "courier_id"), vehicle_id: gi(v, "vehicle_id"),
        date: g(v, "date"), route_name: g(v, "route_name"), status: g(v, "status"),
        stops: v.get("stops").map(|a| a.as_arr().iter().map(stop_from_json).collect()).unwrap_or_default(),
        created: gi(v, "created"), started_at: gi(v, "started_at"), completed_at: gi(v, "completed_at") }
}
pub fn bag_to_json(b: &TransportBag) -> Json {
    Json::obj(vec![
        ("id", Json::Num(b.id as f64)), ("run_id", Json::Num(b.run_id as f64)),
        ("seal_number", Json::s(&b.seal_number)), ("barcode", Json::s(&b.barcode)),
        ("temp_requirement", Json::s(&b.temp_requirement)),
        ("temp_recorded", b.temp_recorded.map(Json::Num).unwrap_or(Json::Null)),
        ("excursion", Json::Bool(b.excursion)), ("status", Json::s(&b.status)),
        ("specimen_accessions", sj(&b.specimen_accessions)),
        ("expected_accessions", sj(&b.expected_accessions)),
        ("picked_up_by", Json::s(&b.picked_up_by)),
        ("picked_up_at", Json::Num(b.picked_up_at as f64)),
        ("delivered_by", Json::s(&b.delivered_by)),
        ("delivered_at", Json::Num(b.delivered_at as f64)),
        ("received_by", Json::s(&b.received_by)),
        ("condition_on_arrival", Json::s(&b.condition_on_arrival)),
        ("events", sj(&b.events)),
    ])
}
pub fn bag_from_json(v: &Json) -> TransportBag {
    TransportBag { id: gi(v, "id"), run_id: gi(v, "run_id"), seal_number: g(v, "seal_number"),
        barcode: g(v, "barcode"), temp_requirement: g(v, "temp_requirement"),
        temp_recorded: match v.get("temp_recorded") { Some(Json::Num(n)) => Some(*n), _ => None },
        excursion: gb(v, "excursion"), status: g(v, "status"),
        specimen_accessions: js(v, "specimen_accessions"),
        expected_accessions: js(v, "expected_accessions"),
        picked_up_by: g(v, "picked_up_by"), picked_up_at: gi(v, "picked_up_at"),
        delivered_by: g(v, "delivered_by"), delivered_at: gi(v, "delivered_at"),
        received_by: g(v, "received_by"), condition_on_arrival: g(v, "condition_on_arrival"),
        events: js(v, "events") }
}
pub fn incident_to_json(i: &TransportIncident) -> Json {
    Json::obj(vec![
        ("id", Json::Num(i.id as f64)), ("run_id", Json::Num(i.run_id as f64)),
        ("bag_id", Json::Num(i.bag_id as f64)), ("accession", Json::s(&i.accession)),
        ("kind", Json::s(&i.kind)), ("reason", Json::s(&i.reason)),
        ("reported_by", Json::s(&i.reported_by)), ("created", Json::Num(i.created as f64)),
        ("resolved", Json::Bool(i.resolved)),
    ])
}
pub fn incident_from_json(v: &Json) -> TransportIncident {
    TransportIncident { id: gi(v, "id"), run_id: gi(v, "run_id"), bag_id: gi(v, "bag_id"),
        accession: g(v, "accession"), kind: g(v, "kind"), reason: g(v, "reason"),
        reported_by: g(v, "reported_by"), created: gi(v, "created"), resolved: gb(v, "resolved") }
}

// ---------------- helpers ----------------

pub fn parse_hm(s: &str) -> Option<i64> {
    let mut it = s.split(':');
    let h: i64 = it.next()?.trim().parse().ok()?;
    let m: i64 = it.next()?.trim().parse().ok()?;
    if (0..24).contains(&h) && (0..60).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}
pub fn fmt_hm(minutes: i64) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
/// Weekday name for a YYYY-MM-DD date (proleptic Gregorian, days-from-civil).
pub fn weekday_name(date: &str) -> Option<&'static str> {
    let mut it = date.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    let yy = if m <= 2 { y - 1 } else { y };
    let era = if yy >= 0 { yy } else { yy - 399 } / 400;
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468; // days since 1970-01-01 (Thu)
    let idx = ((days % 7) + 7) % 7;
    Some(["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][idx as usize])
}

#[derive(Clone, Debug, Default)]
pub struct CentreStats {
    pub booked: usize,
    pub checked_in: usize,
    pub collected: usize,
    pub cancelled: usize,
    pub no_shows: usize,
    pub walk_ins: usize,
    pub home_visits: usize,
    pub avg_wait_minutes: Option<f64>,
    pub avg_turnaround_hours: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct CourierStats {
    pub runs: usize,
    pub completed_runs: usize,
    pub stops: usize,
    pub picked_up: usize,
    pub failed: usize,
    pub on_time_pct: Option<f64>,
    pub incidents: usize,
}

impl State {
    pub fn centre(&self, id: i64) -> Option<&CollectionCentre> {
        self.full.centres.iter().find(|c| c.id == id)
    }
    pub fn centre_name(&self, id: i64) -> String {
        if id == 0 {
            return "Central Laboratory".into();
        }
        self.centre(id).map(|c| c.name.clone()).unwrap_or_else(|| format!("Centre {id}"))
    }
    /// Per-centre permission: admin and unrestricted (legacy, centre_id 0)
    /// see all; centre staff with an assigned centre see only their site.
    pub fn can_access_centre(&self, actor: &str, role: &str, centre_id: i64) -> bool {
        if role == "admin" {
            return true;
        }
        match self.users.iter().find(|u| u.name == actor) {
            Some(u) => u.centre_id == 0 || u.centre_id == centre_id,
            None => true,
        }
    }
    pub fn visible_centre_ids(&self, actor: &str, role: &str) -> Option<Vec<i64>> {
        if role == "admin" {
            return None;
        }
        match self.users.iter().find(|u| u.name == actor) {
            Some(u) if u.centre_id != 0 => Some(vec![u.centre_id]),
            _ => None,
        }
    }

    pub fn add_centre(&mut self, actor: &str, centre: CollectionCentre) -> Result<i64, String> {
        if centre.name.trim().is_empty() || centre.code.trim().is_empty() {
            return Err("centre code and name are required".into());
        }
        if parse_hm(&centre.open_time).is_none() || parse_hm(&centre.close_time).is_none() {
            return Err("opening hours must be HH:MM".into());
        }
        let mut centre = centre;
        centre.id = self.id();
        let id = centre.id;
        self.audit(actor, "centre.add", &centre.code);
        self.full.centres.push(centre);
        Ok(id)
    }

    pub fn prep_instructions_for(&self, test_codes: &[String]) -> String {
        let mut lines = vec![];
        for code in test_codes {
            for expanded in self.expand_codes(&[code.clone()]) {
                if let Some(t) = self.test(&expanded) {
                    if !t.prep_instructions.is_empty() {
                        lines.push(format!("{}: {}", t.name, t.prep_instructions));
                    }
                }
            }
        }
        lines.sort();
        lines.dedup();
        lines.join("\n")
    }

    /// Book an appointment. Enforces centre open day/hours, slot alignment,
    /// slot capacity, no double-booking the same patient in the same slot,
    /// and that the centre offers the departments for the tests booked.
    #[allow(clippy::too_many_arguments)]
    pub fn book_appointment(
        &mut self, actor: &str, role: &str, patient_id: i64, centre_id: i64,
        date: &str, time: &str, kind: &str, test_codes: Vec<String>,
        collector: &str, address: &str, priority: &str,
    ) -> Result<i64, String> {
        if self.patient(patient_id).is_none() {
            return Err("unknown patient".into());
        }
        if !self.can_access_centre(actor, role, centre_id) {
            return Err("you can only book appointments for your own collection centre".into());
        }
        let centre = self.centre(centre_id).cloned().ok_or("unknown collection centre")?;
        if !centre.active {
            return Err("collection centre is not active".into());
        }
        if kind == "Home visit" && !centre.home_collection {
            return Err("this centre does not offer home collection".into());
        }
        if kind == "Home visit" && address.trim().is_empty() {
            return Err("home visit address is required".into());
        }
        let slot = parse_hm(time).ok_or("appointment time must be HH:MM")?;
        let open = parse_hm(&centre.open_time).unwrap_or(0);
        let close = parse_hm(&centre.close_time).unwrap_or(24 * 60);
        if slot < open || slot >= close {
            return Err(format!(
                "outside opening hours {}-{}",
                centre.open_time, centre.close_time
            ));
        }
        if (slot - open) % centre.slot_minutes.max(1) != 0 {
            return Err(format!(
                "appointment must align to {}-minute slots from {}",
                centre.slot_minutes, centre.open_time
            ));
        }
        if let Some(day) = weekday_name(date) {
            let days: Vec<&str> = centre.open_days.split(',').map(|s| s.trim()).collect();
            if !days.is_empty() && !days.contains(&day) {
                return Err(format!("centre is closed on {day}"));
            }
        } else {
            return Err("appointment date must be YYYY-MM-DD".into());
        }
        // Services offered per site.
        if !centre.services.is_empty() {
            for code in self.expand_codes(&test_codes) {
                if let Some(t) = self.test(&code) {
                    if !centre.services.iter().any(|s| s == &t.department) {
                        return Err(format!(
                            "{} ({}) is not offered at {}",
                            t.name, t.department, centre.name
                        ));
                    }
                }
            }
        }
        // Double-booking prevention: same patient, same centre/date/time.
        let active = |a: &Appointment| a.status == "Booked" || a.status == "Checked in";
        if self.full.appointments.iter().any(|a| {
            active(a) && a.patient_id == patient_id && a.centre_id == centre_id
                && a.date == date && a.time == time
        }) {
            return Err("patient already has an appointment in this slot (double-booking prevented)".into());
        }
        // Capacity per slot.
        let in_slot = self
            .full
            .appointments
            .iter()
            .filter(|a| active(a) && a.centre_id == centre_id && a.date == date && a.time == time)
            .count();
        if in_slot as i64 >= centre.slot_capacity {
            return Err(format!(
                "slot {date} {time} at {} is full (capacity {})",
                centre.name, centre.slot_capacity
            ));
        }
        let prep = self.prep_instructions_for(&test_codes);
        let id = self.id();
        self.full.appointments.push(Appointment {
            id, patient_id, centre_id, date: date.into(), time: time.into(),
            kind: kind.into(), status: "Booked".into(), test_codes,
            collector: collector.into(), address: address.into(), queue_number: 0,
            priority: if priority.is_empty() { "Routine".into() } else { priority.into() },
            identity_verified: false, consent_recorded: false, prep_instructions: prep,
            reminder_status: "Not sent".into(), created: now_unix(), checked_in_at: 0,
            collected_at: 0, order_id: 0, notes: String::new(),
        });
        self.audit(actor, "appointment.book", &format!("{date} {time} centre {centre_id}"));
        Ok(id)
    }

    pub fn walk_in(
        &mut self, actor: &str, role: &str, patient_id: i64, centre_id: i64,
        test_codes: Vec<String>, priority: &str,
    ) -> Result<i64, String> {
        let now = now_unix();
        let date = fmt_date(now);
        // Walk-ins join today's queue immediately; slot is the current time
        // rounded down to the centre slot so capacity rules still apply.
        let centre = self.centre(centre_id).cloned().ok_or("unknown collection centre")?;
        let mins = ((now % 86400) / 60) as i64;
        let open = parse_hm(&centre.open_time).unwrap_or(0);
        let slot = open + ((mins - open).max(0) / centre.slot_minutes.max(1)) * centre.slot_minutes.max(1);
        let time = fmt_hm(slot.min(23 * 60 + 59));
        let id = self.book_appointment(
            actor, role, patient_id, centre_id, &date, &time, "Walk-in", test_codes, "", "", priority,
        )?;
        let queue = self
            .full
            .appointments
            .iter()
            .filter(|a| a.centre_id == centre_id && a.date == date)
            .map(|a| a.queue_number)
            .max()
            .unwrap_or(0)
            + 1;
        if let Some(a) = self.full.appointments.iter_mut().find(|a| a.id == id) {
            a.queue_number = queue;
            a.status = "Checked in".into();
            a.checked_in_at = now;
        }
        Ok(id)
    }

    /// Queue for a centre/date: checked-in first by priority then queue
    /// number/time; then booked by time.
    pub fn centre_queue(&self, centre_id: i64, date: &str) -> Vec<&Appointment> {
        let prio = |p: &str| match p { "STAT" => 0, "Urgent" => 1, _ => 2 };
        let mut q: Vec<&Appointment> = self
            .full
            .appointments
            .iter()
            .filter(|a| a.centre_id == centre_id && a.date == date
                && (a.status == "Checked in" || a.status == "Booked"))
            .collect();
        q.sort_by_key(|a| {
            (
                if a.status == "Checked in" { 0 } else { 1 },
                prio(&a.priority),
                a.queue_number,
                a.time.clone(),
            )
        });
        q
    }

    pub fn appointment_action(
        &mut self, actor: &str, role: &str, appointment_id: i64, action: &str,
        new_date: &str, new_time: &str, identity_verified: bool, consent_recorded: bool,
        doctor_id: i64,
    ) -> Result<String, String> {
        let appt = self
            .full
            .appointments
            .iter()
            .find(|a| a.id == appointment_id)
            .cloned()
            .ok_or("unknown appointment")?;
        if !self.can_access_centre(actor, role, appt.centre_id) {
            return Err("you can only manage appointments for your own collection centre".into());
        }
        match action {
            "check-in" => {
                let a = self.full.appointments.iter_mut().find(|a| a.id == appointment_id).unwrap();
                a.status = "Checked in".into();
                a.checked_in_at = now_unix();
                if identity_verified {
                    a.identity_verified = true;
                }
                if consent_recorded {
                    a.consent_recorded = true;
                }
                if a.queue_number == 0 {
                    a.queue_number = 1000 + a.id % 9000;
                }
                self.audit(actor, "appointment.checkin", &appointment_id.to_string());
                Ok("Checked in".into())
            }
            "cancel" => {
                let a = self.full.appointments.iter_mut().find(|a| a.id == appointment_id).unwrap();
                a.status = "Cancelled".into();
                self.audit(actor, "appointment.cancel", &appointment_id.to_string());
                Ok("Cancelled".into())
            }
            "no-show" => {
                let a = self.full.appointments.iter_mut().find(|a| a.id == appointment_id).unwrap();
                a.status = "No-show".into();
                self.audit(actor, "appointment.noshow", &appointment_id.to_string());
                Ok("No-show recorded".into())
            }
            "reschedule" => {
                // Re-book through the same capacity/double-booking gate, then
                // cancel the original so the slot is freed.
                let new_id = self.book_appointment(
                    actor, role, appt.patient_id, appt.centre_id, new_date, new_time,
                    &appt.kind, appt.test_codes.clone(), &appt.collector, &appt.address,
                    &appt.priority,
                )?;
                if let Some(a) = self.full.appointments.iter_mut().find(|a| a.id == appointment_id) {
                    a.status = "Cancelled".into();
                    a.notes = format!("Rescheduled to {new_date} {new_time} (appointment {new_id})");
                }
                self.audit(actor, "appointment.reschedule", &format!("{appointment_id} -> {new_id}"));
                Ok(format!("Rescheduled to {new_date} {new_time}"))
            }
            "remind" => {
                let patient = self.patient(appt.patient_id).cloned().ok_or("unknown patient")?;
                let centre_name = self.centre_name(appt.centre_id);
                let body = format!(
                    "Reminder: pathology appointment {} {} at {}. Preparation:\n{}",
                    appt.date, appt.time, centre_name,
                    if appt.prep_instructions.is_empty() { "No special preparation." } else { &appt.prep_instructions }
                );
                let oid = self.id();
                self.outbox.push(OutboxItem {
                    id: oid,
                    kind: "appointment-reminder".into(),
                    order_id: 0,
                    recipient: patient.email.clone(),
                    subject: format!("Pathology appointment reminder: {body}"),
                    status: "Queued".into(),
                    created: now_unix(),
                });
                self.audit(actor, "appointment.reminder", &appt.id.to_string());
                let a = self.full.appointments.iter_mut().find(|a| a.id == appointment_id).unwrap();
                a.reminder_status = "Queued".into();
                Ok("Reminder queued".into())
            }
            "collect" => {
                if !identity_verified && !appt.identity_verified {
                    return Err("identity must be verified before collection".into());
                }
                if !consent_recorded && !appt.consent_recorded {
                    return Err("consent must be recorded before collection".into());
                }
                if appt.test_codes.is_empty() {
                    return Err("appointment has no tests to collect".into());
                }
                let doctor = if doctor_id > 0 { doctor_id } else { self.doctors.first().map(|d| d.id).unwrap_or(0) };
                if doctor == 0 {
                    return Err("a requesting doctor is required to create the order".into());
                }
                let order_id = self.add_order_at_centre(
                    actor, appt.patient_id, doctor, appt.test_codes.clone(),
                    &appt.priority, &format!("Collected at {} ({})", self.centre_name(appt.centre_id), appt.kind),
                    appt.centre_id, appt.id,
                )?;
                // Mark specimens collected by this collector.
                for s in self.full.specimens.iter_mut().filter(|s| s.order_id == order_id) {
                    s.status = "Collected".into();
                    s.collected_by = if appt.collector.is_empty() { actor.to_string() } else { appt.collector.clone() };
                    s.collected_at = now_unix();
                    s.centre_id = appt.centre_id;
                }
                let accession = self.order(order_id).map(|o| o.accession.clone()).unwrap_or_default();
                let a = self.full.appointments.iter_mut().find(|a| a.id == appointment_id).unwrap();
                a.status = "Collected".into();
                a.collected_at = now_unix();
                a.order_id = order_id;
                a.identity_verified = true;
                a.consent_recorded = true;
                self.audit(actor, "appointment.collect", &accession);
                Ok(format!("Collected; order {accession} created with barcoded specimens"))
            }
            _ => Err(format!("unknown appointment action {action}")),
        }
    }

    pub fn centre_stats(&self, centre_id: i64) -> CentreStats {
        let appts: Vec<&Appointment> = self
            .full
            .appointments
            .iter()
            .filter(|a| a.centre_id == centre_id)
            .collect();
        let mut wait_sum = 0f64;
        let mut wait_n = 0usize;
        for a in &appts {
            if a.checked_in_at > 0 && a.collected_at > 0 {
                wait_sum += (a.collected_at - a.checked_in_at) as f64 / 60.0;
                wait_n += 1;
            }
        }
        let mut tat_sum = 0f64;
        let mut tat_n = 0usize;
        for a in appts.iter().filter(|a| a.order_id > 0) {
            if let Some(o) = self.order(a.order_id) {
                for r in self.results.iter().filter(|r| r.order_id == o.id && r.validated_at > 0) {
                    tat_sum += (r.validated_at - o.created) as f64 / 3600.0;
                    tat_n += 1;
                }
            }
        }
        CentreStats {
            booked: appts.iter().filter(|a| a.status == "Booked").count(),
            checked_in: appts.iter().filter(|a| a.status == "Checked in").count(),
            collected: appts.iter().filter(|a| a.status == "Collected").count(),
            cancelled: appts.iter().filter(|a| a.status == "Cancelled").count(),
            no_shows: appts.iter().filter(|a| a.status == "No-show").count(),
            walk_ins: appts.iter().filter(|a| a.kind == "Walk-in").count(),
            home_visits: appts.iter().filter(|a| a.kind == "Home visit").count(),
            avg_wait_minutes: if wait_n > 0 { Some(wait_sum / wait_n as f64) } else { None },
            avg_turnaround_hours: if tat_n > 0 { Some(tat_sum / tat_n as f64) } else { None },
        }
    }

    /// Home/mobile run sheet: home visits for a date (and collector).
    pub fn home_run_sheet(&self, date: &str, collector: &str) -> Vec<&Appointment> {
        let mut v: Vec<&Appointment> = self
            .full
            .appointments
            .iter()
            .filter(|a| a.kind == "Home visit" && a.date == date
                && (collector.is_empty() || a.collector == collector)
                && a.status != "Cancelled")
            .collect();
        v.sort_by_key(|a| a.time.clone());
        v
    }

    // ---------------- Couriers ----------------

    pub fn add_courier(&mut self, actor: &str, name: &str, phone: &str, licence: &str, roster: &str) -> Result<i64, String> {
        if name.trim().is_empty() {
            return Err("courier name is required".into());
        }
        let id = self.id();
        self.full.couriers.push(Courier {
            id, name: name.into(), phone: phone.into(), licence: licence.into(),
            roster: roster.into(), status: "Available".into(),
        });
        self.audit(actor, "courier.add", name);
        Ok(id)
    }
    pub fn add_vehicle(&mut self, actor: &str, registration: &str, kind: &str, temp_capability: &str) -> Result<i64, String> {
        if registration.trim().is_empty() {
            return Err("vehicle registration is required".into());
        }
        let id = self.id();
        self.full.vehicles.push(Vehicle {
            id, registration: registration.into(), kind: kind.into(),
            temp_capability: temp_capability.into(), status: "Available".into(),
        });
        self.audit(actor, "vehicle.add", registration);
        Ok(id)
    }
    pub fn courier(&self, id: i64) -> Option<&Courier> {
        self.full.couriers.iter().find(|c| c.id == id)
    }
    pub fn courier_name(&self, id: i64) -> String {
        self.courier(id).map(|c| c.name.clone()).unwrap_or_else(|| format!("Courier {id}"))
    }

    /// Specimen stability deadline: collection time + shortest stability
    /// window among the tests routed to that specimen's department/type.
    pub fn specimen_stability_deadline(&self, specimen: &Specimen) -> i64 {
        let collected = if specimen.collected_at > 0 { specimen.collected_at } else { specimen.created };
        let mut hours = 72i64;
        if let Some(order) = self.order(specimen.order_id) {
            for code in &order.test_codes {
                if let Some(t) = self.test(code) {
                    if t.department == specimen.department && t.specimen == specimen.specimen_type {
                        hours = hours.min(t.stability_hours.max(1));
                    }
                }
            }
        }
        collected + hours * 3600
    }
    /// Specimens at late risk: collected, not received, deadline within
    /// `within_hours` or passed.
    pub fn stability_alerts(&self, within_hours: i64) -> Vec<(&Specimen, i64)> {
        let now = now_unix();
        self.full
            .specimens
            .iter()
            .filter(|s| matches!(s.status.as_str(), "Collected" | "In transit"))
            .map(|s| (s, self.specimen_stability_deadline(s)))
            .filter(|(_, deadline)| *deadline - now <= within_hours * 3600)
            .collect()
    }

    /// Optimise stop order: STAT first, then earliest stability deadline,
    /// then earliest pickup window end.
    pub fn optimise_stops(stops: &mut [RunStop]) {
        let prio = |p: &str| match p { "STAT" => 0, "Urgent" => 1, _ => 2 };
        stops.sort_by_key(|s| {
            (
                prio(&s.priority),
                if s.stability_deadline > 0 { s.stability_deadline } else { i64::MAX },
                parse_hm(&s.window_end).unwrap_or(24 * 60),
                parse_hm(&s.window_start).unwrap_or(0),
            )
        });
        for (i, s) in stops.iter_mut().enumerate() {
            s.seq = i as i64 + 1;
        }
    }

    pub fn create_run(
        &mut self, actor: &str, courier_id: i64, vehicle_id: i64, date: &str,
        route_name: &str, mut stops: Vec<RunStop>,
    ) -> Result<i64, String> {
        if self.courier(courier_id).is_none() {
            return Err("unknown courier".into());
        }
        if stops.is_empty() {
            return Err("a run needs at least one stop".into());
        }
        Self::optimise_stops(&mut stops);
        let id = self.id();
        self.full.runs.push(CourierRun {
            id, courier_id, vehicle_id, date: date.into(), route_name: route_name.into(),
            status: "Scheduled".into(), stops, created: now_unix(), started_at: 0, completed_at: 0,
        });
        self.audit(actor, "courier.run.create", &format!("run {id} {route_name}"));
        Ok(id)
    }

    /// Scheduled runs from centres' pickup times for a date.
    pub fn schedule_centre_pickups(
        &mut self, actor: &str, courier_id: i64, vehicle_id: i64, date: &str,
    ) -> Result<Vec<i64>, String> {
        let centres: Vec<CollectionCentre> = self
            .full
            .centres
            .iter()
            .filter(|c| c.active && !c.pickup_times.is_empty())
            .cloned()
            .collect();
        let mut run_ids = vec![];
        // One run per pickup time across centres.
        let mut times: Vec<String> = centres.iter().flat_map(|c| c.pickup_times.clone()).collect();
        times.sort();
        times.dedup();
        for time in times {
            let stops: Vec<RunStop> = centres
                .iter()
                .filter(|c| c.pickup_times.contains(&time))
                .map(|c| RunStop {
                    seq: 0, centre_id: c.id, location_name: c.name.clone(),
                    address: c.address.clone(), window_start: time.clone(),
                    window_end: fmt_hm(parse_hm(&time).unwrap_or(0) + 30),
                    stability_deadline: self
                        .full
                        .specimens
                        .iter()
                        .filter(|s| s.centre_id == c.id && s.status == "Collected")
                        .map(|s| self.specimen_stability_deadline(s))
                        .min()
                        .unwrap_or(0),
                    priority: "Routine".into(), status: "Pending".into(),
                    arrived_at: 0, proof_name: String::new(), fail_reason: String::new(),
                })
                .collect();
            if !stops.is_empty() {
                run_ids.push(self.create_run(
                    actor, courier_id, vehicle_id, date,
                    &format!("Scheduled pickups {time}"), stops,
                )?);
            }
        }
        Ok(run_ids)
    }

    /// Urgent/STAT pickup request: a dedicated run to one location now.
    pub fn stat_pickup(
        &mut self, actor: &str, courier_id: i64, vehicle_id: i64, centre_id: i64,
        location_name: &str, address: &str, priority: &str,
    ) -> Result<i64, String> {
        let now = now_unix();
        let date = fmt_date(now);
        let mins = ((now % 86400) / 60) as i64;
        let deadline = self
            .full
            .specimens
            .iter()
            .filter(|s| s.centre_id == centre_id && s.status == "Collected")
            .map(|s| self.specimen_stability_deadline(s))
            .min()
            .unwrap_or(0);
        let stop = RunStop {
            seq: 1, centre_id,
            location_name: if location_name.is_empty() { self.centre_name(centre_id) } else { location_name.into() },
            address: address.into(), window_start: fmt_hm(mins),
            window_end: fmt_hm((mins + 30).min(23 * 60 + 59)),
            stability_deadline: deadline,
            priority: if priority.is_empty() { "STAT".into() } else { priority.into() },
            status: "Pending".into(), arrived_at: 0, proof_name: String::new(),
            fail_reason: String::new(),
        };
        self.create_run(actor, courier_id, vehicle_id, &date, "Urgent/STAT pickup", vec![stop])
    }

    pub fn run_action(
        &mut self, actor: &str, role: &str, run_id: i64, action: &str,
        stop_seq: i64, proof_name: &str, fail_reason: &str,
    ) -> Result<(), String> {
        // Courier isolation: a courier login only acts on its own runs.
        if role == "courier" {
            let my = self.users.iter().find(|u| u.name == actor).map(|u| u.courier_id).unwrap_or(0);
            let run = self.full.runs.iter().find(|r| r.id == run_id).ok_or("unknown run")?;
            if my == 0 || run.courier_id != my {
                return Err("couriers can only see and act on their own runs".into());
            }
        }
        let run = self.full.runs.iter_mut().find(|r| r.id == run_id).ok_or("unknown run")?;
        match action {
            "start" => {
                run.status = "En route".into();
                run.started_at = now_unix();
            }
            "complete" => {
                run.status = "Completed".into();
                run.completed_at = now_unix();
            }
            "stop-picked" | "stop-delivered" | "stop-failed" => {
                let stop = run.stops.iter_mut().find(|s| s.seq == stop_seq).ok_or("unknown stop")?;
                stop.arrived_at = now_unix();
                stop.proof_name = proof_name.into();
                match action {
                    "stop-picked" => stop.status = "Picked up".into(),
                    "stop-delivered" => stop.status = "Delivered".into(),
                    _ => {
                        if fail_reason.trim().is_empty() {
                            return Err("failed pickup/delivery reason is required".into());
                        }
                        stop.status = "Failed".into();
                        stop.fail_reason = fail_reason.into();
                    }
                }
            }
            _ => return Err(format!("unknown run action {action}")),
        }
        self.audit(actor, "courier.run.action", &format!("run {run_id} {action}"));
        if action == "stop-failed" {
            let id = self.id();
            self.full.incidents.push(TransportIncident {
                id, run_id, bag_id: 0, accession: String::new(), kind: "Failed pickup".into(),
                reason: fail_reason.into(), reported_by: actor.into(), created: now_unix(),
                resolved: false,
            });
        }
        Ok(())
    }

    pub fn create_bag(
        &mut self, actor: &str, run_id: i64, seal_number: &str,
        temp_requirement: &str, expected_accessions: Vec<String>,
    ) -> Result<i64, String> {
        if seal_number.trim().is_empty() {
            return Err("sealed bag/box seal number is required".into());
        }
        if !self.full.runs.iter().any(|r| r.id == run_id) {
            return Err("unknown courier run".into());
        }
        let id = self.id();
        let barcode = format!("BAG-{id:06}");
        self.full.bags.push(TransportBag {
            id, run_id, seal_number: seal_number.into(), barcode: barcode.clone(),
            temp_requirement: if temp_requirement.is_empty() { "Ambient".into() } else { temp_requirement.into() },
            temp_recorded: None, excursion: false, status: "Sealed".into(),
            specimen_accessions: vec![], expected_accessions,
            picked_up_by: String::new(), picked_up_at: 0, delivered_by: String::new(),
            delivered_at: 0, received_by: String::new(), condition_on_arrival: String::new(),
            events: vec![format!("{} sealed by {} seal {}", fmt_datetime(now_unix()), actor, seal_number)],
        });
        self.audit(actor, "courier.bag.sealed", &barcode);
        Ok(id)
    }

    /// Barcode handover scan, centre -> courier: specimen accession scanned
    /// into a sealed bag manifest. Specimen moves to In transit with an
    /// unbroken custody event.
    pub fn scan_pickup(
        &mut self, actor: &str, role: &str, bag_id: i64, accession: &str, proof_name: &str,
    ) -> Result<(), String> {
        let bag = self.full.bags.iter().find(|b| b.id == bag_id).cloned().ok_or("unknown bag")?;
        if role == "courier" {
            let my = self.users.iter().find(|u| u.name == actor).map(|u| u.courier_id).unwrap_or(0);
            let run = self.full.runs.iter().find(|r| r.id == bag.run_id).ok_or("unknown run")?;
            if my == 0 || run.courier_id != my {
                return Err("couriers can only scan specimens on their own runs".into());
            }
        }
        let specimens: Vec<usize> = self
            .full
            .specimens
            .iter()
            .enumerate()
            .filter(|(_, s)| s.accession == accession || s.barcode == accession)
            .map(|(i, _)| i)
            .collect();
        if specimens.is_empty() {
            return Err(format!("no specimen with accession/barcode {accession}"));
        }
        for idx in &specimens {
            let s = &mut self.full.specimens[*idx];
            if s.status == "Received" || s.status == "Disposed" {
                return Err(format!("specimen {accession} is already {}", s.status));
            }
            s.status = "In transit".into();
            s.custody.push(format!(
                "{} scanned to courier bag {} by {} (proof: {})",
                fmt_datetime(now_unix()), bag.barcode, actor, proof_name
            ));
        }
        let b = self.full.bags.iter_mut().find(|b| b.id == bag_id).unwrap();
        if !b.specimen_accessions.contains(&accession.to_string()) {
            b.specimen_accessions.push(accession.to_string());
        }
        b.status = "With courier".into();
        if b.picked_up_at == 0 {
            b.picked_up_at = now_unix();
            b.picked_up_by = actor.into();
        }
        b.events.push(format!(
            "{} pickup scan {} by {} proof {}",
            fmt_datetime(now_unix()), accession, actor, proof_name
        ));
        self.audit(actor, "courier.scan.pickup", &format!("{} {accession}", bag.barcode));
        Ok(())
    }

    /// Barcode handover scan, courier -> lab reception: temperature and
    /// condition recorded, excursion flagged by requirement band, specimens
    /// received, manifest completeness checked.
    pub fn scan_delivery(
        &mut self, actor: &str, bag_id: i64, received_by: &str,
        temp_c: Option<f64>, condition: &str,
    ) -> Result<String, String> {
        let bag = self.full.bags.iter().find(|b| b.id == bag_id).cloned().ok_or("unknown bag")?;
        if bag.specimen_accessions.is_empty() {
            return Err("bag manifest is empty; nothing was scanned at pickup".into());
        }
        let excursion = match (bag.temp_requirement.as_str(), temp_c) {
            ("Refrigerated", Some(t)) => !(2.0..=8.0).contains(&t),
            ("Frozen", Some(t)) => t > -15.0,
            ("Dry ice", Some(t)) => t > -60.0,
            ("Ambient", Some(t)) => !(15.0..=30.0).contains(&t),
            _ => false,
        };
        for accession in &bag.specimen_accessions {
            for s in self.full.specimens.iter_mut().filter(|s| &s.accession == accession || &s.barcode == accession) {
                s.status = "Received".into();
                s.received_by = received_by.into();
                s.received_at = now_unix();
                s.condition_on_arrival = condition.into();
                s.temperature_on_arrival = temp_c.map(|t| format!("{t} C")).unwrap_or_default();
                s.custody.push(format!(
                    "{} delivered to lab reception, received by {}, condition {}, temperature {}",
                    fmt_datetime(now_unix()), received_by, condition,
                    temp_c.map(|t| format!("{t} C")).unwrap_or_else(|| "not recorded".into())
                ));
            }
        }
        let missing: Vec<String> = bag
            .expected_accessions
            .iter()
            .filter(|a| !bag.specimen_accessions.contains(a))
            .cloned()
            .collect();
        let b = self.full.bags.iter_mut().find(|b| b.id == bag_id).unwrap();
        b.status = "Delivered".into();
        b.delivered_at = now_unix();
        b.delivered_by = actor.into();
        b.received_by = received_by.into();
        b.temp_recorded = temp_c;
        b.excursion = excursion;
        b.condition_on_arrival = condition.into();
        b.events.push(format!(
            "{} delivered, received by {}, condition {}, temperature {}, excursion {}",
            fmt_datetime(now_unix()), received_by, condition,
            temp_c.map(|t| format!("{t} C")).unwrap_or_else(|| "not recorded".into()),
            excursion
        ));
        self.audit(actor, "courier.scan.delivery", &bag.barcode);
        if excursion {
            let id = self.id();
            self.full.incidents.push(TransportIncident {
                id, run_id: bag.run_id, bag_id, accession: String::new(),
                kind: "Temperature excursion".into(),
                reason: format!(
                    "{} bag recorded {} C",
                    bag.temp_requirement,
                    temp_c.map(|t| t.to_string()).unwrap_or_default()
                ),
                reported_by: actor.into(), created: now_unix(), resolved: false,
            });
        }
        if missing.is_empty() {
            Ok(format!("Manifest complete: {} specimen(s) received", bag.specimen_accessions.len()))
        } else {
            Ok(format!(
                "Manifest INCOMPLETE: {} received, missing {}",
                bag.specimen_accessions.len(),
                missing.join(", ")
            ))
        }
    }

    pub fn add_incident(
        &mut self, actor: &str, run_id: i64, bag_id: i64, accession: &str,
        kind: &str, reason: &str,
    ) -> Result<i64, String> {
        if reason.trim().is_empty() {
            return Err("incident reason is required".into());
        }
        let id = self.id();
        self.full.incidents.push(TransportIncident {
            id, run_id, bag_id, accession: accession.into(), kind: kind.into(),
            reason: reason.into(), reported_by: actor.into(), created: now_unix(), resolved: false,
        });
        if kind == "Lost" || kind == "Damaged" {
            for s in self.full.specimens.iter_mut().filter(|s| s.accession == accession) {
                s.status = if kind == "Lost" { "Lost in transit".into() } else { "Rejected".into() };
                s.rejection_reason = format!("{kind} in transport: {reason}");
                s.custody.push(format!("{} incident {}: {}", fmt_datetime(now_unix()), kind, reason));
            }
        }
        self.audit(actor, "courier.incident", &format!("{kind} {accession}"));
        Ok(id)
    }

    pub fn courier_stats(&self, courier_id: i64) -> CourierStats {
        let runs: Vec<&CourierRun> = self.full.runs.iter().filter(|r| r.courier_id == courier_id).collect();
        let mut stops = 0;
        let mut picked = 0;
        let mut failed = 0;
        let mut on_time = 0;
        let mut timed = 0;
        for run in &runs {
            for stop in &run.stops {
                stops += 1;
                if stop.status == "Picked up" || stop.status == "Delivered" {
                    picked += 1;
                }
                if stop.status == "Failed" {
                    failed += 1;
                }
                if stop.arrived_at > 0 {
                    timed += 1;
                    let mins = ((stop.arrived_at % 86400) / 60) as i64;
                    let end = parse_hm(&stop.window_end).unwrap_or(24 * 60);
                    if mins <= end {
                        on_time += 1;
                    }
                }
            }
        }
        CourierStats {
            runs: runs.len(),
            completed_runs: runs.iter().filter(|r| r.status == "Completed").count(),
            stops,
            picked_up: picked,
            failed,
            on_time_pct: if timed > 0 { Some(on_time as f64 * 100.0 / timed as f64) } else { None },
            incidents: self
                .full
                .incidents
                .iter()
                .filter(|i| runs.iter().any(|r| r.id == i.run_id))
                .count(),
        }
    }

    /// Courier isolation: runs visible to this actor. Courier logins only
    /// ever see their own runs and specimens, never patient results.
    pub fn visible_runs(&self, actor: &str, role: &str) -> Vec<&CourierRun> {
        if role == "courier" {
            let my = self.users.iter().find(|u| u.name == actor).map(|u| u.courier_id).unwrap_or(-1);
            return self.full.runs.iter().filter(|r| r.courier_id == my).collect();
        }
        self.full.runs.iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (State, i64, i64) {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "Pat One", "1990-01-01", "F", "", "p@example.com", "", "");
        let d = st.add_doctor("a", "Dr One", "1", "", "", "");
        (st, p, d)
    }
    // 2027-01-04 is a Monday.
    const MON: &str = "2027-01-04";

    #[test]
    fn booking_capacity_and_double_booking() {
        let (mut st, p, _d) = setup();
        let centre = 2; // example centre, capacity 3, Mon-Fri 08:00-17:00
        let p2 = st.add_patient("a", "Pat Two", "1991-01-01", "M", "", "", "", "");
        let p3 = st.add_patient("a", "Pat Three", "1992-01-01", "F", "", "", "", "");
        let p4 = st.add_patient("a", "Pat Four", "1993-01-01", "M", "", "", "", "");
        st.book_appointment("rec", "reception", p, centre, MON, "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").unwrap();
        // Double-booking same patient/slot refused.
        assert!(st.book_appointment("rec", "reception", p, centre, MON, "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").is_err());
        st.book_appointment("rec", "reception", p2, centre, MON, "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").unwrap();
        st.book_appointment("rec", "reception", p3, centre, MON, "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").unwrap();
        // Capacity 3 reached.
        assert!(st.book_appointment("rec", "reception", p4, centre, MON, "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").is_err());
        // Next slot works; outside hours and closed day refused.
        st.book_appointment("rec", "reception", p4, centre, MON, "09:15", "Centre", vec!["GLU".into()], "", "", "Routine").unwrap();
        assert!(st.book_appointment("rec", "reception", p4, centre, MON, "07:00", "Centre", vec!["GLU".into()], "", "", "Routine").is_err());
        assert!(st.book_appointment("rec", "reception", p4, centre, "2027-01-03", "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").is_err()); // Sunday
        // Prep instructions carried (fasting glucose).
        assert!(st.full.appointments[0].prep_instructions.contains("Fast"));
        // Service not offered at example centre (histopathology).
        assert!(st.book_appointment("rec", "reception", p4, centre, MON, "10:00", "Centre", vec!["HISTO-BX".into()], "", "", "Routine").is_err());
    }

    #[test]
    fn centre_permission_isolation_and_collection_flow() {
        let (mut st, p, d) = setup();
        st.users.push(User {
            name: "cc-staff".into(), role: "reception".into(), password_hash: String::new(),
            departments: vec![], centre_id: 2, courier_id: 0,
        });
        // Centre staff cannot book/manage at central lab (centre 1).
        assert!(st.book_appointment("cc-staff", "reception", p, 1, MON, "09:00", "Centre", vec!["GLU".into()], "", "", "Routine").is_err());
        let appt = st.book_appointment("cc-staff", "reception", p, 2, MON, "09:00", "Centre", vec!["GLU".into(), "HB".into()], "Collector A", "", "Routine").unwrap();
        // Collection requires identity + consent.
        assert!(st.appointment_action("cc-staff", "reception", appt, "collect", "", "", false, false, d).is_err());
        st.appointment_action("cc-staff", "reception", appt, "check-in", "", "", true, true, d).unwrap();
        let msg = st.appointment_action("cc-staff", "reception", appt, "collect", "", "", true, true, d).unwrap();
        assert!(msg.contains("Collected"));
        let a = st.full.appointments.iter().find(|a| a.id == appt).unwrap();
        assert_eq!(a.status, "Collected");
        assert!(a.order_id > 0);
        // Specimens linked to centre, collected, barcoded.
        let specs: Vec<_> = st.full.specimens.iter().filter(|s| s.order_id == a.order_id).collect();
        assert_eq!(specs.len(), 2);
        assert!(specs.iter().all(|s| s.centre_id == 2 && s.status == "Collected" && !s.barcode.is_empty()));
        // Reschedule/cancel/no-show/reminder.
        let a2 = st.book_appointment("cc-staff", "reception", p, 2, MON, "10:00", "Centre", vec!["GLU".into()], "", "", "Routine").unwrap();
        st.appointment_action("cc-staff", "reception", a2, "remind", "", "", false, false, d).unwrap();
        assert_eq!(st.outbox.len(), 1);
        st.appointment_action("cc-staff", "reception", a2, "reschedule", MON, "11:00", false, false, d).unwrap();
        assert_eq!(st.full.appointments.iter().find(|a| a.id == a2).unwrap().status, "Cancelled");
        let a3 = st.book_appointment("cc-staff", "reception", p, 2, MON, "12:00", "Centre", vec!["GLU".into()], "", "", "Routine").unwrap();
        st.appointment_action("cc-staff", "reception", a3, "no-show", "", "", false, false, d).unwrap();
        let stats = st.centre_stats(2);
        assert_eq!(stats.collected, 1);
        assert_eq!(stats.no_shows, 1);
    }

    #[test]
    fn home_visit_run_sheet_and_walk_in_queue() {
        let (mut st, p, _d) = setup();
        let h = st.book_appointment("rec", "reception", p, 2, MON, "08:00", "Home visit", vec!["GLU".into()], "Collector A", "1 Example Street", "Routine").unwrap();
        assert!(h > 0);
        assert!(st.book_appointment("rec", "reception", p, 2, MON, "08:30", "Home visit", vec!["GLU".into()], "Collector A", "", "Routine").is_err());
        assert_eq!(st.home_run_sheet(MON, "Collector A").len(), 1);
        assert_eq!(st.home_run_sheet(MON, "Collector B").len(), 0);
    }

    #[test]
    fn courier_handover_manifest_stability_and_isolation() {
        let (mut st, p, d) = setup();
        // Collect specimens at centre 2.
        let appt = st.book_appointment("rec", "reception", p, 2, MON, "09:00", "Centre", vec!["GLU".into(), "K".into()], "Collector A", "", "Routine").unwrap();
        st.appointment_action("rec", "reception", appt, "check-in", "", "", true, true, d).unwrap();
        st.appointment_action("rec", "reception", appt, "collect", "", "", true, true, d).unwrap();
        let accession = st.full.specimens[0].accession.clone();
        // Age the specimen so stability alert fires (K stability 24h).
        for s in st.full.specimens.iter_mut() {
            s.collected_at = now_unix() - 30 * 3600;
        }
        assert!(!st.stability_alerts(2).is_empty(), "stability alert expected");
        let courier = st.add_courier("admin", "Courier One", "0400", "LIC1", "Mon-Fri 07:00-15:00").unwrap();
        let other = st.add_courier("admin", "Courier Two", "", "", "").unwrap();
        let vehicle = st.add_vehicle("admin", "ABC-123", "Van", "Refrigerated").unwrap();
        st.users.push(User {
            name: "courier-one".into(), role: "courier".into(), password_hash: String::new(),
            departments: vec![], centre_id: 0, courier_id: courier,
        });
        let run = st.stat_pickup("admin", courier, vehicle, 2, "", "", "STAT").unwrap();
        // Isolation: courier sees only own runs.
        assert_eq!(st.visible_runs("courier-one", "courier").len(), 1);
        let other_run = st.stat_pickup("admin", other, vehicle, 2, "", "", "STAT").unwrap();
        assert_eq!(st.visible_runs("courier-one", "courier").len(), 1);
        assert!(st.run_action("courier-one", "courier", other_run, "start", 0, "", "").is_err());
        st.run_action("courier-one", "courier", run, "start", 0, "", "").unwrap();
        // Sealed bag + manifest + pickup scan.
        let bag = st.create_bag("collector", run, "SEAL-99", "Refrigerated", vec![accession.clone(), "MISSING-1".into()]).unwrap();
        st.scan_pickup("courier-one", "courier", bag, &accession, "Collector A").unwrap();
        assert!(st.full.specimens.iter().all(|s| s.status == "In transit"));
        assert!(st.full.specimens[0].custody.iter().any(|c| c.contains("scanned to courier")));
        // Delivery with temperature excursion (refrigerated at 15C).
        let msg = st.scan_delivery("reception", bag, "Lab Reception", Some(15.0), "Sealed, intact").unwrap();
        assert!(msg.contains("INCOMPLETE"), "{msg}");
        assert!(st.full.bags[0].excursion);
        assert!(st.full.specimens.iter().all(|s| s.status == "Received"));
        assert!(st.full.incidents.iter().any(|i| i.kind == "Temperature excursion"));
        // Failed pickup requires reason and creates incident.
        assert!(st.run_action("courier-one", "courier", run, "stop-failed", 1, "", "").is_err());
        st.run_action("courier-one", "courier", run, "stop-failed", 1, "", "Centre closed").unwrap();
        assert!(st.full.incidents.iter().any(|i| i.kind == "Failed pickup"));
        // Lost specimen incident.
        st.add_incident("reception", run, bag, &accession, "Lost", "Not in bag on opening").unwrap();
        assert!(st.full.specimens.iter().all(|s| s.status == "Lost in transit"));
        let stats = st.courier_stats(courier);
        assert_eq!(stats.runs, 1);
        assert!(stats.incidents >= 2);
    }

    #[test]
    fn route_optimisation_order() {
        let stop = |name: &str, prio: &str, deadline: i64, end: &str| RunStop {
            seq: 0, centre_id: 0, location_name: name.into(), address: String::new(),
            window_start: "08:00".into(), window_end: end.into(),
            stability_deadline: deadline, priority: prio.into(), status: "Pending".into(),
            arrived_at: 0, proof_name: String::new(), fail_reason: String::new(),
        };
        let mut stops = vec![
            stop("Routine late", "Routine", 0, "16:00"),
            stop("STAT", "STAT", 0, "17:00"),
            stop("Stability soon", "Routine", 1000, "15:00"),
            stop("Urgent", "Urgent", 0, "12:00"),
        ];
        State::optimise_stops(&mut stops);
        assert_eq!(stops[0].location_name, "STAT");
        assert_eq!(stops[1].location_name, "Urgent");
        assert_eq!(stops[2].location_name, "Stability soon");
        assert_eq!(stops[3].location_name, "Routine late");
        assert_eq!(stops[0].seq, 1);
    }

    #[test]
    fn scheduled_pickups_from_centre_times() {
        let (mut st, _p, _d) = setup();
        let courier = st.add_courier("admin", "Courier One", "", "", "").unwrap();
        let runs = st.schedule_centre_pickups("admin", courier, 0, MON).unwrap();
        assert_eq!(runs.len(), 3); // 10:00, 13:00, 16:30 at example centre
        assert!(st.full.runs.iter().all(|r| r.stops.len() == 1));
    }
}
