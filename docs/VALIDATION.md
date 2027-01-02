# Galen validation & commissioning protocol

For the laboratory's accreditation file (ISO 15189 / NATA-RCPA / HCSA /
CLIA-CAP assessors inspect software records). Galen is workflow software;
the laboratory validates it in its own environment.

## 1. Installation check
- [ ] Binary version recorded (`galen version`)
- [ ] Database file location and backup procedure documented
- [ ] Default admin password changed; named users created per role
- [ ] Market pack, tax rate, lab details set in Settings

## 2. Catalogue verification
- [ ] Every test's reference interval replaced with the lab's validated
      interval (source document referenced)
- [ ] Critical limits approved by laboratory director
- [ ] Prices and billing codes (MBS / fee schedule / CPT / tariff) verified
- [ ] Analyzer dialect codes entered for each instrument model

## 3. Interface proof (no patient samples)
- [ ] Analyzer simulator run for a synthetic order; results held for
      validation, none auto-released
- [ ] Unknown accession and unknown analyzer code rejected with errors
- [ ] Unit conversion checked (e.g. glucose mg/dL → mmol/L)
- [ ] Critical value and delta-check holds demonstrated

## 4. Instrument commissioning (per analyzer)
- [ ] Host connection specification obtained from vendor
- [ ] QC material run through the physical analyzer; Galen values match
      instrument printout exactly (attach both)
- [ ] Patient-sample parallel run: Galen vs current system for an agreed
      number of samples; discrepancies resolved and signed off
- [ ] Barcode labels scan correctly on the instrument
- [ ] Downtime procedure documented (manual entry + validation, or revert)

## 5. Departments, collection centres & couriers
- [ ] Department supervisors named; scientist/supervisor department
      assignments checked (a scientist cannot validate another
      department's results)
- [ ] Blood-bank component issue procedure verified: crossmatch recorded
      by a qualified professional, expired units blocked, traceability
      report reviewed
- [ ] Toxicology chain-of-custody procedure verified (identity, consent,
      seal, witness, every transfer recorded)
- [ ] Referred-test dispatch/expected-return/overdue procedure verified
- [ ] Collection centres: hours, services, slot capacity and collector
      rosters verified; centre staff logins see only their site
- [ ] Appointment double-booking and capacity limits demonstrated;
      fasting/preparation instructions approved per test
- [ ] Courier procedure verified end to end: sealed bag manifest, barcode
      scan at pickup and delivery, temperature band and excursion flag,
      stability deadline alerts, proof of pickup/delivery, failed-pickup
      and lost/damaged incident recording
- [ ] Courier login sees only its own runs/specimens and no patient results

## 6. Reporting & billing
- [ ] Patient and doctor report formats approved by laboratory director
- [ ] Email relay tested; no patient data leaves lab-controlled systems
      except to the intended recipient
- [ ] Invoice tax treatment and billing codes verified with accountant /
      payer rules

## 7. Ongoing
- [ ] Audit hash chain checked (`galen check`) on a schedule
- [ ] QC rules reviewed; a rejected QC level is demonstrated to block
      validation, reporting and amendment for that test until acceptable
      QC at the same level is recorded after corrective action, and
      acceptable QC at a different level is shown not to clear it
- [ ] Backups tested by restore

Sign-off: Laboratory director ______________ Date __________
