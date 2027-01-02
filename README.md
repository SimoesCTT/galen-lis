<p align="center"><img src="branding/galen-banner.png" alt="Galen — completely free pathology laboratory system" width="100%"></p>

# Galen — free pathology laboratory system

**Completely free. One Rust binary. No cloud, no licence fees, no per-analyzer fees.**

**Website:** <https://simoesctt.github.io/galen-lis/> ·
**Beta testing path:** <https://simoesctt.github.io/galen-lis/beta.html> —
download, run the demo, work the checklist, report feedback. Beta is
evaluation only with synthetic data; never real patient data until your lab
has validated Galen locally.

Named for Galen of Pergamon, the Greek physician. Galen is a full pathology
laboratory information system (LIS) for small and independent labs that
cannot pay enterprise middleware prices:

- **Every pathology department, full stack** — 17 first-class departments,
  each with its own test catalogue (178 seed tests), panels (33), specimen
  types/containers, reference/critical ranges or qualitative rules, QC,
  analyzer/interface mapping, department worklist/queue, supervisor and
  validation permissions, reporting format, turnaround target/reporting and
  billing codes: **biochemistry** (general, endocrinology/hormones, tumour
  markers, therapeutic drug monitoring, trace elements), **haematology**,
  **coagulation/haemostasis**, **blood bank/transfusion** (ABO/Rh grouping,
  antibody screen/identification, crossmatch, component issue and unit
  traceability), **immunology & serology**, **allergy**, **microbiology**
  (bacteriology, mycology, parasitology), **virology**, **molecular
  diagnostics/genetics**, **histopathology**, **cytology**, **toxicology**
  (drugs of abuse, alcohol, occupational/environmental, forensic/workplace
  chain-of-custody), **urinalysis**, **andrology/fertility**,
  **point-of-care testing**, **newborn/metabolic screening** records and
  **referred/send-away tests** with dispatch/return tracking. Orders route
  and split by department; reports group by department
- **Collection centres & scheduling** — multiple sites with addresses,
  opening hours/days, services per site, collector rosters; appointment
  booking with time slots and capacity, double-booking prevention, walk-ins
  and queue management, home/mobile visits with run sheets,
  fasting/preparation instructions per test, check-in with identity
  verification and consent, collection linked to orders/specimens/barcodes,
  reminders, rescheduling, cancellation, no-show tracking, centre workload,
  waiting-time and turnaround reporting, and per-centre permissions so
  centre staff only see their site's patients/appointments/specimens
- **Pathology couriers (dedicated module)** — courier/driver registry and
  rosters, vehicles, routes and runs between collection centres, hospitals,
  clinics and the central lab, scheduled pickup windows plus urgent/STAT
  pickup requests, route order optimised by pickup window and specimen
  stability deadline, **barcode scan at every handover** (centre → courier
  → lab reception), sealed transport bags/boxes with a manifest per bag,
  temperature recording and excursion flags (ambient/refrigerated/frozen/dry
  ice), specimen stability countdown with late-risk alerts, proof of pickup
  and delivery with names/times, failed-pickup/delay reasons, lost/damaged
  specimen incidents, courier workload and on-time reporting, and a courier
  view that only shows that courier's runs and specimens, never patient
  results. Chain of custody is unbroken and auditable from collection to
  lab receipt
- **Patients, doctors/referrers, orders and test panels** (recursive
  panels) with accession numbers and **Code 128 barcode specimen labels**,
  one label per routed department specimen
- **Specimens & chain of custody** — one specimen per department + type per
  order, expected/collected/in-transit/received/in-lab/stored/rejected
  (reason required)/disposed, aliquots with locations, condition and
  temperature on arrival
- **Histopathology, microbiology and cytology cases** — macroscopic,
  microscopic, culture, sensitivity, professional-authored reports
- **Analyzer interfacing, bidirectional** — results arrive from the
  equipment, never typed by hand, and orders go out as worklists so nobody
  re-keys at the instrument: **ASTM E1381/E1394** including host-query
  worklist response (Roche cobas, Mindray, Beckman, Sysmex, Abbott
  dialects), **HL7 v2 ORU^R01** in and **ORM^O01** out (MLLP), and **CSV
  file-drop**, over a built-in TCP listener (port 2575) or paste/file ingest.
  Instrument registry and a full interface message log are built in
- **Analyzer simulator** — prove the whole chain with synthetic data before
  any patient sample touches it
- Code mapping, unit conversion (e.g. glucose mg/dL → mmol/L), reference and
  critical flags, delta checks, hold-for-review rules
- **Human validation gate** — Galen never auto-releases. A named qualified
  professional validates every result before it can be reported
- **Billing** with market packs for **Australia, Singapore, United States
  and Europe**: currency, GST/VAT/sales tax, MBS / lab fee / CPT / tariff
  billing codes, invoices, payments, balances
- **Reporting to patients and doctors**: printable reports (Print → PDF),
  email through the lab's own SMTP relay, HL7 ORU and **FHIR R4**
  DiagnosticReport export
- **QC lockout** — Westgard-style flags (1-2s warning, 1-3s / 2-2s / R-4s
  reject); a rejection locks that test so its patient results cannot be
  validated, reported or amended until acceptable QC is recorded at the
  same control level after corrective action (acceptable QC at a different
  level does not clear it), with active lockouts on the dashboard and QC
  page; **reagent lots** with expiry/low-stock alerts, **calibration records**
- **Critical-result call log** — every HH/LL result enters automatically;
  who was called and who acknowledged is recorded
- **Amended results** — original kept and marked superseded, corrected
  value validated with a required reason
- **Cumulative patient history**, dashboard alerts (critical calls, reagent
  expiry/stock, orders open >24h), role permissions (admin / supervisor / scientist /
  reception / collector / courier, department, centre and courier
  assignments enforced per action)
- **Backup & export** — full JSON backup download, CSV exports (patients,
  orders, results, invoices, specimens, audit, departments, blood
  components, referrals, toxicology custody, collection centres,
  appointments, transport manifests, courier runs, incidents), payer claim export per
  market (US 837P-style segments, AU/SG/EU claim CSV)
- **Hash-chained audit log** — tamper-evident record of every action
- Roles (admin / supervisor / scientist / reception / collector / courier),
  one JSON data file, atomic saves; older Galen databases migrate in place
  (missing departments/tests/panels/instruments/centres are merged without
  overwriting lab-edited values)
  with backup — back up by copying one file

## Regulatory position

Galen is **workflow and integration software**: it automates laboratory
workflow, integrates instruments, manages orders/samples, and
transfers/stores/displays results, billing and reporting. **It does not
diagnose, interpret, or recommend treatment**, and a qualified professional
validates every result before release. That intended purpose is what keeps
LIS/LIMS software outside medical-device regulation in Australia (TGA
excluded software), Singapore (HSA), the United States (FDA Cures Act
exclusion) and Europe (MDR/IVDR storage/communication). See
[docs/MARKETS-REGULATIONS.md](docs/MARKETS-REGULATIONS.md) — general
information, not legal advice. Accreditation (NATA/RCPA, HCSA, CLIA/CAP,
ISO 15189) attaches to the laboratory; Galen's audit log, simulator and
validation protocol ([docs/VALIDATION.md](docs/VALIDATION.md)) exist so
assessors can inspect the records.

## Run it

```sh
cargo build --release
./target/release/galen demo --db galen-demo.json   # synthetic demo data
./target/release/galen serve --db galen.json       # GUI + analyzer listener
```

Open <http://127.0.0.1:8080> — first login `admin` / `galen`
(change it immediately in Settings).

Analyzers connect to TCP port **2575** (ASTM or HL7 MLLP). For serial
(RS-232) instruments, use any serial-to-TCP bridge on the lab PC, or paste /
file-drop messages in the Analyzer interface page.

Other commands:

```sh
galen ingest message.astm --db galen.json   # ingest ASTM/HL7/CSV file
galen check --db galen.json                 # verify audit chain + counts
```

## Before clinical use

The seed catalogue (178 tests across all 17 departments, with LOINC codes
where applicable) ships with starting-point adult reference intervals,
example prices and example US CPT codes. **Every laboratory must replace these with its own
validated reference intervals, prices and billing codes**, add its
instruments' analyzer dialect codes, run the simulator, then validate with
its own QC material and parallel testing before reporting patient results.
No driver can be claimed validated against a physical analyzer until it has
been tested on that analyzer — Galen's parser, mapping and hold rules are
tested (45 tests), and the simulator proves the chain, but commissioning on
the real instrument is the lab's validation step.

## Markets

Entry order and rationale in [docs/MARKETS-REGULATIONS.md](docs/MARKETS-REGULATIONS.md):
Singapore first (NEHR contribution deadline 1 Sep 2027 for clinical labs),
then Australia (TGA explicitly excludes LIMS), then the United States
(biggest, hardest billing), then Europe country by country.

## Licence

Completely free for any laboratory to use, forever — see [LICENSE](LICENSE).
Distributions/app stores may not package or sell it without written
permission; direct users to the official release.

© 2026 Americo Simoes (OLYSSIPO).
