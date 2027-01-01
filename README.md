# Galen — free pathology laboratory system

**Completely free. One Rust binary. No cloud, no licence fees, no per-analyzer fees.**

Named for Galen of Pergamon, the Greek physician. Galen is a full pathology
laboratory information system (LIS) for small and independent labs that
cannot pay enterprise middleware prices:

- **Patients, doctors, orders** with accession numbers and **Code 128 barcode
  specimen labels** (printable, one per specimen type)
- **Analyzer interfacing** — results arrive from the equipment, never typed
  by hand: **ASTM E1381/E1394** (Roche cobas, Mindray, Beckman, Sysmex,
  Abbott dialects), **HL7 v2 ORU^R01** (MLLP), and **CSV file-drop**, over a
  built-in TCP listener (port 2575) or paste/file ingest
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
- **QC** with Westgard-style flags (1-2s, 1-3s, 2-2s, R-4s)
- **Hash-chained audit log** — tamper-evident record of every action
- Roles (admin / scientist / reception), one JSON data file, atomic saves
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

The seed catalogue (20 common biochemistry/haematology tests with LOINC
codes) ships with starting-point adult reference intervals, example prices
and example US CPT codes. **Every laboratory must replace these with its own
validated reference intervals, prices and billing codes**, add its
instruments' analyzer dialect codes, run the simulator, then validate with
its own QC material and parallel testing before reporting patient results.
No driver can be claimed validated against a physical analyzer until it has
been tested on that analyzer — Galen's parser, mapping and hold rules are
tested (23 tests), and the simulator proves the chain, but commissioning on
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
