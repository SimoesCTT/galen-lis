# Free Pathology LIS — Markets & Regulations
Australia · Singapore · United States · Europe
Checked 2027-01-02. General information, not legal advice.

## Verdict
Build it as workflow/integration software, not diagnostic software.
Intended purpose that stays outside device regulation in all four markets:
"automates laboratory workflow, integrates instruments, manages orders/samples,
transfers/stores/displays results, billing and reporting. It does not diagnose,
interpret, or recommend treatment. A qualified laboratory professional validates
every result before release."
Features that can pull it INTO device regulation: diagnostic interpretation,
disease scoring/risk, treatment recommendation, auto-release/autoverification
that replaces professional judgement, driving/controlling an analyzer.
Free supply does not remove regulatory duties where they apply.

Entry order: 1 Singapore (home, English, NEHR deadline Sep 2027, grant money)
2 Australia (English, LIMS explicitly excluded by TGA, Medicare/NATA clear)
3 United States (biggest, fragmented long tail, hardest billing)
4 Europe (biggest lab spend, but country-by-country billing/language/GDPR)

## Market snapshot
Definitions vary wildly between research houses; treat sizes as order-of-magnitude.
- Global LIS software ~US$2.3-3.2B (2025), North America ~40-44%, Europe ~27-30%,
  Asia-Pacific ~19-20%, growing ~8-13%/yr. Services are ~60% of spend.
- Australia: pathology services ~A$5.7B (2027 est.), 516 businesses, but highly
  concentrated: Sonic ~37-40%, Healius ~24-30%, Australian Clinical Labs ~15-18%.
  ACCC blocked ACL+Healius merger Dec 2025. Target = independent/regional labs,
  private hospital labs, specialist labs outside the big three.
- Singapore: diagnostic labs ~US$0.7-2.2B (2023, definition-dependent), hospital
  labs largest share. Players: Parkway Laboratory (7 labs, 9M+ tests/yr),
  Innoquest, Quest Laboratories, Raffles Diagnostics, NHG Diagnostics, Acumen,
  Biomedics, Reste, Pathology Asia. Target = independent private labs/clinics.
- United States: lab testing ~US$80-137B; ~300k CLIA-registered facilities
  (mostly waived/physician-office), ~3,000 regional independents. Quest+Labcorp
  <30% combined; hospital labs ~half. Target = regional independents,
  physician-office and small hospital outreach labs.
- Europe: clinical lab services ~US$68-78B (2023-25); Germany largest
  (~US$19.6B), then France, Italy (~US$7.8B), Spain, UK. Consolidators:
  SYNLAB, Eurofins, Cerba/Biogroup (France), Unilabs, Sonic. Target =
  independent labs in one country at a time, Portugal/Spain first for language.

## Regulations by market

### Australia
- Device: TGA. Laboratory Information Management Systems that automate
  workflows, integrate instruments, manage orders/samples are EXCLUDED software,
  not regulated, no ARTG registration. Diagnosis/screening/monitoring software
  is SaMD Class I-III and needs ARTG + Australian sponsor.
- Lab: National Pathology Accreditation Scheme compulsory for Medicare;
  NATA/RCPA accreditation (ISO 15189 basis); Approved Pathology Authority,
  Approved Pathology Practitioner, Accredited Pathology Laboratory,
  Approved Collection Centre approvals via Services Australia.
- Billing: Medicare MBS Pathology Services Table (Category 6), bulk-billing
  dominant (>99% out-of-hospital). LIS needs MBS item mapping, rule 3
  (same test same day), requester/provider numbers, patient choice statement.
- Reporting: results to requesting doctor; My Health Record upload-by-default
  is government direction (pathology reports), HL7 v2 / CDA, conformance testing.
- Privacy: Privacy Act 1988, health information = sensitive; data breach scheme.

### Singapore
- Device: HSA under Health Products Act. Software intended to diagnose/monitor/
  treat is a medical device (Class A exempt from registration; B/C/D registered).
  Pure administration/workflow/display stays outside. Intended-use wording counts.
- Lab: Healthcare Services Act licence for clinical laboratory service,
  specified services per discipline/test, Clinical Governance Officer,
  proficiency testing (e.g. HbA1c, AFB).
- Reporting/interop: Health Information Act enacted 3 Feb 2026. Clinical labs
  are Batch 1: NEHR contribution + cybersecurity/data-security measures by
  1 Sep 2027. HIMS must pass Synapxe NEHR connectivity certification + Cyber
  Essentials. NEHR Connect Grant for clinical labs: 40% of cost capped S$140,000.
  Patients view via HealthHub. This deadline is the sales hook even for free software.
- Privacy: PDPA, healthcare advisory guidelines, breach notification.
- Billing: private/insurance/corporate + MediSave/MediShield contexts;
  itemised invoicing, GST. No single national fee schedule like MBS/CPT.

### United States
- Device: FDA. LIS/LIMS administrative functions and transferring/storing/
  converting/displaying lab data are excluded from device definition
  (21st Century Cures Act s3060). Software that analyses/interprets is a device.
- Lab: CLIA certificate by test complexity (42 CFR 493); CAP accreditation
  deemed status; state licences (NY, CA etc. stricter).
- Privacy/interop: HIPAA safeguards + BAA if hosting; HL7 v2.5.1 ORU^R01/OML,
  LOINC; information-blocking rules and patient access to results;
  ONC certification only if selling as certified health IT.
- Billing: hardest of the four. CPT/HCPCS/PLA + ICD-10-CM medical necessity,
  NCD/LCD edits, ABN (GA/GZ), CLIA number on claim, 837P/837I + 835 remittance,
  Medicare Clinical Laboratory Fee Schedule (PAMA), MolDX Z-Codes for molecular.
  Free LIS without a billing module/clearinghouse partner will not be adopted.

### Europe
- Device: MDR 2017/745 + IVDR 2017/746, MDCG 2019-11. Storage/archival/
  communication/simple search without modification = generally not a device.
  Software generating diagnostic information from in-vitro examination = IVD
  software, classified A-D by purpose; driving a device takes its class.
  Notified Body needed above low classes; EU authorised representative if
  manufacturer outside EU; EUDAMED registration.
- Lab: ISO 15189 accreditation (national bodies, e.g. UKAS, DAkkS, Cofrac,
  IPAC Portugal); national licensing varies.
- Privacy: GDPR Art 9 health data, Art 28 processor contracts, DPIA,
  data-residency expectations, national additions. EHDS will mandate
  cross-border lab result interoperability over coming years.
- Billing: no single Europe. Germany EBM (outpatient) / GOÄ (private) / DRG
  (hospital); France NABM points x tariff, convention with Assurance Maladie;
  Italy regional tariffs; Spain regional; Portugal SNS convention + private.
  One country pack at a time. Language localisation is mandatory, not optional.

## Design consequences (build once, configure per market)
1. Core stays non-diagnostic: orders, barcodes, analyzer ASTM/HL7/file-drop
   ingestion, mapping, QC/delta/critical FLAGS for human review, validation
   by named professional, reports, billing, audit hash-chain.
2. No auto-release in v1. "Hold for review" only. Keeps AU/US/EU exclusion.
3. Country packs: AU MBS+My Health Record; SG NEHR+PDPA+GST;
   US CPT/ICD-10/837/CLIA/HIPAA; EU per-country tariff+GDPR+language.
4. Standards: ASTM E1381/E1394, HL7 v2 ORU/ORM, FHIR R4 DiagnosticReport,
   LOINC, UCUM units, Code 128 barcodes, PDF/A reports.
5. Evidence pack per lab: validation protocol, simulator, audit log,
   ISO 15189/CLIA/CAP/NATA assessor exports. Accreditation attaches to the
   lab, but assessors inspect the software's records.
6. Free model: software free; money, if any, from commissioning per analyzer,
   support, NEHR/My Health Record certification work, training. In Singapore
   the NEHR grant can fund the lab's adoption costs.

## Sources (selected)
- ACCC ACL-Healius assessment 16 Dec 2025; IBISWorld Pathology Services AU.
- BlueWeave/Spherical Singapore Diagnostic Labs; Parkway Laboratory profile.
- GMI Clinical Laboratory Services; CMS CLIA counts via Statpit/Gitnux.
- NSW CEC TGA software factsheet (LIMS excluded); Dept of Health pathology.
- HSA/CMS Singapore digital health guide; MOH HCSA clinical lab FAQs;
  Health Information Act/NEHR Batch 1 Sep 2027 reporting.
- FDA Cures Act s3060 LIS exclusion summaries; CMS lab billing/CLFS guides.
- MDCG 2019-11 via VDE/QAreMed; CMS Portugal guide; EBM/NABM reimbursement.
