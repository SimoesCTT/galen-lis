//! Every pathology department as a first-class department: its own test
//! catalogue, panels, specimen types, reference/critical ranges, QC,
//! analyzer/interface mapping, worklist, validation permissions, reporting
//! format and billing codes. Plus blood-bank component traceability,
//! toxicology chain-of-custody and referred/send-away test records.
//!
//! Seed catalogues, ranges, prices and codes are STARTING POINTS each
//! laboratory must replace with its own validated values. Galen remains
//! workflow/integration software: no diagnostic interpretation, no
//! auto-release, named-professional validation only.

use crate::full::{Instrument, Panel};
use crate::json::Json;
use crate::model::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Department {
    pub code: String,
    pub name: String,
    pub description: String,
    pub supervisor: String,
    pub turnaround_hours: i64,
    pub report_format: String,
    pub validation_rule: String,
    pub specimen_types: Vec<String>,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct BloodComponent {
    pub id: i64,
    pub unit_number: String,
    pub component_type: String, // Red cells / Plasma / Platelets / Cryoprecipitate / Whole blood
    pub blood_group: String,
    pub expiry: String,
    pub status: String, // Available / Reserved / Issued / Transfused / Returned / Discarded
    pub patient_id: i64,
    pub order_id: i64,
    pub crossmatch_result: String,
    pub issued_by: String,
    pub issued_at: i64,
    pub issued_to: String,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct Referral {
    pub id: i64,
    pub order_id: i64,
    pub accession: String,
    pub test_code: String,
    pub referral_lab: String,
    pub external_accession: String,
    pub status: String, // Awaiting dispatch / Sent / Received at referral lab / Result received / Reported
    pub sent_at: i64,
    pub expected_at: i64,
    pub received_at: i64,
    pub notes: String,
}

#[derive(Clone, Debug)]
pub struct CustodyRecord {
    pub id: i64,
    pub order_id: i64,
    pub accession: String,
    pub purpose: String, // Workplace / Forensic / Clinical / Occupational
    pub seal_number: String,
    pub identity_checked: bool,
    pub consent_recorded: bool,
    pub collected_by: String,
    pub witness: String,
    pub status: String, // Sealed / In transit / Received / Opened for analysis / Closed
    pub events: Vec<String>,
    pub created: i64,
}

pub fn seed_departments() -> Vec<Department> {
    let d = |code: &str, name: &str, desc: &str, tat: i64, report: &str, specimens: &[&str]| Department {
        code: code.into(),
        name: name.into(),
        description: desc.into(),
        supervisor: String::new(),
        turnaround_hours: tat,
        report_format: report.into(),
        validation_rule: "Named scientist/supervisor for this department validates; held, critical, QC-rejected and delta-flagged results require documented review. No auto-release.".into(),
        specimen_types: specimens.iter().map(|s| s.to_string()).collect(),
        active: true,
    };
    vec![
        d("BIOCHEM", "Biochemistry", "General chemistry, endocrinology/hormones, tumour markers, therapeutic drug monitoring, trace elements, vitamins, cardiac and renal markers.", 24, "Numeric report grouped by subsection with reference intervals and flags.", &["Serum", "Plasma", "EDTA whole blood", "Urine", "CSF", "Fluid"]),
        d("HAEM", "Haematology", "Full blood count, differential, blood film, ESR, reticulocytes, haemoglobinopathy and red-cell investigations.", 24, "Numeric report with film comment authored by a qualified professional.", &["EDTA whole blood", "Citrated plasma"]),
        d("COAG", "Coagulation / Haemostasis", "PT/INR, APTT, fibrinogen, D-dimer, thrombophilia and anticoagulant monitoring.", 12, "Numeric report with critical-value call log.", &["Citrated plasma"]),
        d("BLOODBANK", "Blood Bank / Transfusion Medicine", "ABO/Rh grouping, antibody screen and identification, crossmatch, component issue and full unit traceability.", 6, "Group/antibody report plus component issue record; two-person checks recorded by name.", &["EDTA whole blood", "Serum"]),
        d("IMMUNO", "Immunology & Serology", "Autoimmune, infectious serology, immunoglobulins, complement and protein electrophoresis.", 72, "Qualitative/quantitative report with method and cut-off recorded.", &["Serum", "CSF"]),
        d("ALLERGY", "Allergy", "Total and specific IgE panels by allergen group.", 96, "Allergen table with class and quantitative value; no clinical interpretation by software.", &["Serum"]),
        d("MICRO", "Microbiology", "Bacteriology, mycology and parasitology: culture, identification, sensitivity, microscopy and antigen tests.", 72, "Culture and sensitivity report authored by a qualified professional.", &["Urine", "Swab", "Blood culture", "Faeces", "Sputum", "Fluid", "Tissue"]),
        d("VIRO", "Virology", "Viral serology and molecular viral detection, including hepatitis and HIV screening pathways with confirmatory referral.", 72, "Qualitative report with confirmatory-testing status; reactive screens held for review.", &["Serum", "EDTA plasma", "Swab"]),
        d("MOLECULAR", "Molecular Diagnostics & Genetics", "PCR/NAAT, genotyping, pharmacogenomics and inherited-disease test records, many referred.", 168, "Molecular report with method, target and limitations recorded by the laboratory.", &["EDTA whole blood", "Swab", "Urine", "Tissue", "Saliva"]),
        d("HISTO", "Histopathology", "Surgical pathology, biopsy and resection reporting, special stains and immunohistochemistry records.", 120, "Macroscopic/microscopic/report sections authored by a pathologist.", &["Tissue", "Formalin-fixed tissue"]),
        d("CYTO", "Cytology", "Cervical screening, urine, fluid and fine-needle aspirate cytology.", 120, "Cytology report authored by a qualified professional.", &["Cervical sample", "Urine", "Fluid", "FNA sample"]),
        d("TOXO", "Toxicology", "Drugs of abuse, alcohol, therapeutic and occupational/environmental toxicology, with chain-of-custody for forensic and workplace testing.", 72, "Screen/confirmation report with custody seal and transfer record.", &["Urine", "Serum", "Hair", "Oral fluid"]),
        d("URINALYSIS", "Urinalysis", "Dipstick, microscopy, albumin/creatinine ratio and urine chemistry.", 24, "Numeric and semi-quantitative urine report.", &["Urine"]),
        d("ANDROLOGY", "Andrology / Fertility", "Semen analysis and fertility hormone pathways.", 48, "Semen analysis report with collection-to-analysis time recorded.", &["Semen", "Serum"]),
        d("POCT", "Point-of-Care Testing", "Bedside/clinic devices: glucose, blood gas, coagulation, pregnancy and infectious-disease rapid tests, with operator and device QC records.", 2, "POCT result report identifying device, operator and QC status.", &["Capillary blood", "Urine", "Swab", "Whole blood"]),
        d("NEWBORN", "Newborn & Metabolic Screening", "Dried-blood-spot screening records and follow-up tracking; confirmatory testing referred.", 120, "Screening record report with repeat/referral status; screening is not diagnosis.", &["Dried blood spot"]),
        d("REFERRED", "Referred / Send-Away Tests", "Tests sent to external laboratories with dispatch, expected-return and result-receipt tracking.", 336, "Referred report identifying the performing laboratory.", &["Serum", "EDTA whole blood", "Urine", "Tissue", "Swab"]),
    ]
}

#[allow(clippy::too_many_arguments)]
fn t(
    dept: &str, sub: &str, code: &str, name: &str, loinc: &str, unit: &str,
    lo: f64, hi: f64, clo: f64, chi: f64, dec: u32, specimen: &str,
    price: i64, cpt: &str, analyzer: &[&str], conv: &[(&str, f64)],
    result_type: &str, tat: i64, prep: &str, stability: i64,
) -> TestDef {
    let mut billing = BTreeMap::new();
    if !cpt.is_empty() {
        billing.insert("US".to_string(), cpt.to_string());
    }
    TestDef {
        code: code.into(),
        name: name.into(),
        loinc: loinc.into(),
        unit: unit.into(),
        ref_low: lo,
        ref_high: hi,
        crit_low: clo,
        crit_high: chi,
        decimals: dec,
        specimen: specimen.into(),
        price_cents: price,
        billing_codes: billing,
        analyzer_codes: analyzer.iter().map(|s| s.to_string()).collect(),
        unit_conversions: conv.iter().map(|(u, f)| (u.to_string(), *f)).collect(),
        department: dept.into(),
        subsection: sub.into(),
        result_type: result_type.into(),
        turnaround_hours: tat,
        prep_instructions: prep.into(),
        stability_hours: stability,
        send_away_lab: String::new(),
    }
}

/// Full seed catalogue for every department. Adult starting-point intervals
/// only; the laboratory must validate/replace every value before use.
pub fn department_catalogue() -> Vec<TestDef> {
    let n = "numeric";
    let q = "qualitative";
    vec![
        // ---------------- Biochemistry: general
        t("BIOCHEM","General chemistry","GLU","Glucose (fasting)","1558-6","mmol/L",3.9,5.5,2.2,25.0,1,"Serum",1200,"82947",&["GLUC","GLU-HK","GLUCOSE"],&[("mg/dL",0.0555)],n,24,"Fast 8-12 hours; water is allowed.",48),
        t("BIOCHEM","General chemistry","CREA","Creatinine","14682-9","umol/L",45.0,90.0,20.0,1000.0,0,"Serum",1200,"82565",&["CRE","CREAT","CREA-J"],&[("mg/dL",88.4)],n,24,"No fasting required.",72),
        t("BIOCHEM","General chemistry","UREA","Urea","22664-7","mmol/L",2.5,7.8,0.5,50.0,1,"Serum",1200,"84520",&["URE","BUN"],&[("mg/dL",0.357)],n,24,"No fasting required.",72),
        t("BIOCHEM","General chemistry","NA","Sodium","2951-2","mmol/L",135.0,145.0,115.0,165.0,0,"Serum",1000,"84295",&["NA+","SODIUM"],&[],n,24,"No fasting required.",72),
        t("BIOCHEM","General chemistry","K","Potassium","2823-3","mmol/L",3.5,5.1,2.5,6.5,1,"Serum",1000,"84132",&["K+","POTASSIUM"],&[],n,24,"Avoid fist clenching during collection.",24),
        t("BIOCHEM","General chemistry","CL","Chloride","2075-0","mmol/L",98.0,107.0,70.0,140.0,0,"Serum",1000,"82435",&["CL-","CHLORIDE"],&[],n,24,"No fasting required.",72),
        t("BIOCHEM","General chemistry","BICARB","Bicarbonate","1963-8","mmol/L",22.0,29.0,10.0,45.0,0,"Serum",1000,"82374",&["HCO3","CO2"],&[],n,24,"No fasting required.",24),
        t("BIOCHEM","General chemistry","CA","Calcium (total)","17861-6","mmol/L",2.15,2.55,1.6,3.5,2,"Serum",1200,"82310",&["CA-T","CALCIUM"],&[("mg/dL",0.2495)],n,24,"No fasting required.",72),
        t("BIOCHEM","General chemistry","MG","Magnesium","19123-9","mmol/L",0.7,1.0,0.3,3.0,2,"Serum",1500,"83735",&["MG-S"],&[("mg/dL",0.411)],n,24,"No fasting required.",72),
        t("BIOCHEM","General chemistry","PO4","Phosphate","2777-1","mmol/L",0.8,1.5,0.3,4.0,2,"Serum",1200,"84100",&["PHOS","PO4-S"],&[("mg/dL",0.323)],n,24,"Morning fasting sample preferred.",48),
        t("BIOCHEM","Liver","ALT","Alanine aminotransferase","1742-6","U/L",0.0,41.0,-1.0,2000.0,0,"Serum",1400,"84460",&["GPT","ALT-S"],&[],n,24,"No fasting required.",72),
        t("BIOCHEM","Liver","AST","Aspartate aminotransferase","1920-8","U/L",0.0,40.0,-1.0,2000.0,0,"Serum",1400,"84450",&["GOT","AST-S"],&[],n,24,"No fasting required.",72),
        t("BIOCHEM","Liver","ALP","Alkaline phosphatase","6768-6","U/L",40.0,130.0,-1.0,2000.0,0,"Serum",1400,"84075",&["ALKP"],&[],n,24,"No fasting required.",72),
        t("BIOCHEM","Liver","GGT","Gamma-glutamyl transferase","2324-2","U/L",0.0,60.0,-1.0,2000.0,0,"Serum",1400,"82977",&["GGT-S"],&[],n,24,"Avoid alcohol for 24 hours if advised by your doctor.",72),
        t("BIOCHEM","Liver","BILI","Bilirubin, total","1975-2","umol/L",0.0,21.0,-1.0,500.0,0,"Serum",1400,"82247",&["TBIL","BIL-T"],&[("mg/dL",17.1)],n,24,"Protect sample from light.",48),
        t("BIOCHEM","Liver","ALB","Albumin","1751-7","g/L",35.0,50.0,15.0,70.0,0,"Serum",1200,"82040",&["ALB-S"],&[("g/dL",10.0)],n,24,"No fasting required.",72),
        t("BIOCHEM","Lipids","CHOL","Cholesterol, total","2093-3","mmol/L",0.0,5.2,-1.0,15.0,1,"Serum",1500,"82465",&["CHOL2","TC"],&[("mg/dL",0.02586)],n,24,"Fast 9-12 hours if requested.",72),
        t("BIOCHEM","Lipids","TRIG","Triglycerides","2571-8","mmol/L",0.0,1.7,-1.0,20.0,1,"Serum",1500,"84478",&["TG","TRIGL"],&[("mg/dL",0.01129)],n,24,"Fast 9-12 hours; no alcohol for 24 hours.",72),
        t("BIOCHEM","Lipids","HDL","HDL cholesterol","2085-9","mmol/L",1.0,2.0,0.2,5.0,2,"Serum",1800,"83718",&["HDL-C"],&[("mg/dL",0.02586)],n,24,"Fast 9-12 hours if requested.",72),
        t("BIOCHEM","Lipids","LDL","LDL cholesterol","13457-7","mmol/L",0.0,3.0,-1.0,12.0,2,"Serum",1800,"83721",&["LDL-C"],&[("mg/dL",0.02586)],n,24,"Fast 9-12 hours if requested.",72),
        t("BIOCHEM","Diabetes","HBA1C","HbA1c","4548-4","%",4.0,5.6,2.0,18.0,1,"EDTA whole blood",2500,"83036",&["A1C","HBA1"],&[],n,24,"No fasting required.",72),
        t("BIOCHEM","Cardiac","TROP","Troponin I (high sensitivity)","10839-9","ng/L",0.0,17.0,-1.0,100000.0,0,"Serum",6000,"84484",&["TNI","HS-TNI"],&[],n,4,"Urgent sample; record collection time.",24),
        t("BIOCHEM","Cardiac","BNP","NT-proBNP","33762-6","ng/L",0.0,125.0,-1.0,35000.0,0,"Serum",7000,"83880",&["NTBNP","PROBNP"],&[("pg/mL",1.0)],n,24,"No fasting required.",48),
        t("BIOCHEM","Inflammation","CRP","C-reactive protein","1988-5","mg/L",0.0,5.0,-1.0,500.0,0,"Serum",2000,"86140",&["CRPLX","CRP-S"],&[("mg/dL",10.0)],n,24,"No fasting required.",72),
        t("BIOCHEM","Iron/vitamins","FERR","Ferritin","2276-4","ug/L",30.0,400.0,-1.0,10000.0,0,"Serum",3000,"82728",&["FER","FERR-S"],&[("ng/mL",1.0)],n,48,"Morning sample preferred.",72),
        t("BIOCHEM","Iron/vitamins","IRON","Iron","2498-4","umol/L",10.0,30.0,2.0,80.0,0,"Serum",2000,"83540",&["FE","IRON-S"],&[("ug/dL",0.179)],n,48,"Morning fasting sample; stop iron supplements as advised.",48),
        t("BIOCHEM","Iron/vitamins","B12","Vitamin B12","2132-9","pmol/L",140.0,650.0,50.0,2000.0,0,"Serum",3500,"82607",&["VB12","B12-S"],&[("pg/mL",0.738)],n,48,"No fasting required.",72),
        t("BIOCHEM","Iron/vitamins","FOLATE","Folate","2284-8","nmol/L",7.0,45.0,2.0,100.0,1,"Serum",3500,"82746",&["FOL"],&[("ng/mL",2.266)],n,48,"Fasting sample preferred.",48),
        t("BIOCHEM","Iron/vitamins","VITD","Vitamin D 25-OH","1989-3","nmol/L",50.0,250.0,-1.0,500.0,0,"Serum",4500,"82306",&["VITD-T","25OHD"],&[("ng/mL",2.496)],n,72,"No fasting required.",72),
        // Endocrinology
        t("BIOCHEM","Endocrinology","TSH","Thyroid stimulating hormone","3016-3","mIU/L",0.27,4.2,0.01,100.0,2,"Serum",3500,"84443",&["TSH-S"],&[],n,48,"Morning sample; take thyroid medication after collection if advised.",72),
        t("BIOCHEM","Endocrinology","FT4","Free T4","3024-7","pmol/L",12.0,22.0,2.0,100.0,1,"Serum",3500,"84439",&["FT4-S"],&[("ng/dL",12.87)],n,48,"Morning sample preferred.",72),
        t("BIOCHEM","Endocrinology","FT3","Free T3","3051-0","pmol/L",3.1,6.8,1.0,30.0,1,"Serum",4000,"84481",&["FT3-S"],&[("pg/mL",1.536)],n,48,"Morning sample preferred.",72),
        t("BIOCHEM","Endocrinology","CORT","Cortisol (morning)","2143-6","nmol/L",140.0,690.0,20.0,3000.0,0,"Serum",4500,"82533",&["CORT-S"],&[("ug/dL",27.59)],n,48,"Collect at the time instructed, usually 8-9 am.",48),
        t("BIOCHEM","Endocrinology","TESTO","Testosterone","14913-8","nmol/L",8.0,29.0,0.5,80.0,1,"Serum",5000,"84403",&["TESTO-S"],&[("ng/dL",0.0347)],n,72,"Morning fasting sample preferred.",72),
        t("BIOCHEM","Endocrinology","OEST","Oestradiol","2243-4","pmol/L",70.0,530.0,10.0,10000.0,0,"Serum",5000,"82670",&["E2","OEST-S"],&[("pg/mL",3.671)],n,72,"Record cycle day if applicable.",72),
        t("BIOCHEM","Endocrinology","PROG","Progesterone","2839-9","nmol/L",0.5,60.0,0.1,300.0,1,"Serum",5000,"84144",&["PROG-S"],&[("ng/mL",3.18)],n,72,"Collect on the cycle day instructed.",72),
        t("BIOCHEM","Endocrinology","LH","Luteinising hormone","10501-5","IU/L",1.7,8.6,0.1,200.0,1,"Serum",4500,"83002",&["LH-S"],&[],n,72,"Record cycle day if applicable.",72),
        t("BIOCHEM","Endocrinology","FSH","Follicle stimulating hormone","15067-2","IU/L",1.5,12.4,0.1,300.0,1,"Serum",4500,"83001",&["FSH-S"],&[],n,72,"Record cycle day if applicable.",72),
        t("BIOCHEM","Endocrinology","PROL","Prolactin","2842-3","mIU/L",85.0,500.0,10.0,100000.0,0,"Serum",4500,"84146",&["PRL"],&[("ng/mL",21.2)],n,72,"Rest 20 minutes before collection; morning sample.",48),
        t("BIOCHEM","Endocrinology","PTH","Parathyroid hormone","2731-8","pmol/L",1.6,6.9,0.2,100.0,1,"EDTA plasma",6000,"83970",&["PTH-S"],&[("pg/mL",0.106)],n,72,"Morning fasting sample; keep cold.",24),
        t("BIOCHEM","Endocrinology","INSULIN","Insulin (fasting)","20448-7","mIU/L",2.0,25.0,0.5,300.0,1,"Serum",5000,"83525",&["INS"],&[("pmol/L",0.144)],n,72,"Fast 8-12 hours.",48),
        t("BIOCHEM","Endocrinology","BHCG","Beta hCG (quantitative)","21198-7","IU/L",0.0,5.0,-1.0,500000.0,0,"Serum",4000,"84702",&["BHCG-S","HCG"],&[],n,24,"Record last menstrual period if applicable.",72),
        // Tumour markers
        t("BIOCHEM","Tumour markers","PSA","Prostate specific antigen","2857-1","ug/L",0.0,4.0,-1.0,1000.0,2,"Serum",4000,"84153",&["PSA-T"],&[("ng/mL",1.0)],n,72,"Avoid ejaculation and vigorous cycling for 48 hours.",72),
        t("BIOCHEM","Tumour markers","CEA","Carcinoembryonic antigen","2039-6","ug/L",0.0,5.0,-1.0,10000.0,1,"Serum",6000,"82378",&["CEA-S"],&[("ng/mL",1.0)],n,72,"No fasting required.",72),
        t("BIOCHEM","Tumour markers","AFP","Alpha-fetoprotein","1834-1","kIU/L",0.0,10.0,-1.0,100000.0,1,"Serum",6000,"82105",&["AFP-S"],&[("ng/mL",0.83)],n,72,"No fasting required.",72),
        t("BIOCHEM","Tumour markers","CA125","CA 125","10334-1","kU/L",0.0,35.0,-1.0,100000.0,0,"Serum",7000,"86304",&["CA125-S"],&[("U/mL",1.0)],n,72,"No fasting required.",72),
        t("BIOCHEM","Tumour markers","CA199","CA 19-9","24108-3","kU/L",0.0,37.0,-1.0,100000.0,0,"Serum",7000,"86301",&["CA199-S"],&[("U/mL",1.0)],n,72,"No fasting required.",72),
        t("BIOCHEM","Tumour markers","CA153","CA 15-3","6875-9","kU/L",0.0,30.0,-1.0,10000.0,0,"Serum",7000,"86300",&["CA153-S"],&[("U/mL",1.0)],n,72,"No fasting required.",72),
        // TDM
        t("BIOCHEM","Therapeutic drug monitoring","DIGOXIN","Digoxin","10535-3","ug/L",0.5,2.0,0.1,10.0,2,"Serum",5000,"80162",&["DIG"],&[("ng/mL",1.0)],n,24,"Collect at least 6 hours after dose; record dose time.",72),
        t("BIOCHEM","Therapeutic drug monitoring","LITHIUM","Lithium","14334-7","mmol/L",0.4,1.0,0.1,4.0,2,"Serum",4000,"80178",&["LI","LITH"],&[],n,24,"Collect 12 hours after dose; record dose time.",72),
        t("BIOCHEM","Therapeutic drug monitoring","VALPROATE","Valproate","4086-5","mg/L",50.0,100.0,5.0,300.0,0,"Serum",5000,"80164",&["VPA"],&[("umol/L",0.144)],n,24,"Collect immediately before dose; record dose time.",72),
        t("BIOCHEM","Therapeutic drug monitoring","CARBAMAZ","Carbamazepine","3432-2","mg/L",4.0,12.0,0.5,40.0,1,"Serum",5000,"80156",&["CBZ"],&[("umol/L",0.236)],n,24,"Collect immediately before dose; record dose time.",72),
        t("BIOCHEM","Therapeutic drug monitoring","PHENYTOIN","Phenytoin","3968-5","mg/L",10.0,20.0,1.0,60.0,1,"Serum",5000,"80185",&["PHT"],&[("umol/L",0.253)],n,24,"Collect immediately before dose; record dose time.",72),
        t("BIOCHEM","Therapeutic drug monitoring","VANCO","Vancomycin (trough)","20578-1","mg/L",10.0,20.0,1.0,100.0,1,"Serum",6000,"80202",&["VAN"],&[],n,12,"Collect immediately before dose; record dose and infusion times.",48),
        t("BIOCHEM","Therapeutic drug monitoring","GENTAMICIN","Gentamicin","35668-3","mg/L",0.0,2.0,-1.0,20.0,1,"Serum",6000,"80170",&["GENT"],&[],n,12,"Record dose and collection times exactly.",48),
        t("BIOCHEM","Therapeutic drug monitoring","TACROLIMUS","Tacrolimus","32711-4","ug/L",5.0,15.0,0.5,60.0,1,"EDTA whole blood",9000,"80197",&["TAC","FK506"],&[("ng/mL",1.0)],n,48,"Collect immediately before dose; record dose time.",72),
        // Trace elements
        t("BIOCHEM","Trace elements","LEAD","Blood lead","5671-3","umol/L",0.0,0.24,-1.0,5.0,2,"EDTA whole blood",7000,"83655",&["PB"],&[("ug/dL",0.0483)],n,120,"Trace-element tube; record occupation/exposure.",168),
        t("BIOCHEM","Trace elements","COPPER","Copper","5631-7","umol/L",11.0,22.0,2.0,60.0,1,"Serum",7000,"82525",&["CU"],&[("ug/dL",0.157)],n,120,"Trace-element tube.",168),
        t("BIOCHEM","Trace elements","ZINC","Zinc","5763-8","umol/L",10.0,18.0,2.0,60.0,1,"Serum",7000,"84630",&["ZN"],&[("ug/dL",0.153)],n,120,"Trace-element tube; morning fasting sample.",168),
        t("BIOCHEM","Trace elements","SELENIUM","Selenium","5724-0","umol/L",0.8,2.0,0.2,10.0,2,"Serum",8000,"84255",&["SE"],&[("ug/L",0.0127)],n,168,"Trace-element tube.",168),
        t("BIOCHEM","Trace elements","MERCURY","Mercury (blood)","5685-3","nmol/L",0.0,50.0,-1.0,1000.0,0,"EDTA whole blood",9000,"83825",&["HG"],&[("ug/L",4.985)],n,168,"Trace-element tube; record fish intake/exposure.",168),
        // ---------------- Haematology
        t("HAEM","Full blood count","HB","Haemoglobin","718-7","g/L",130.0,170.0,60.0,220.0,0,"EDTA whole blood",1500,"85018",&["HGB","HGB-A"],&[("g/dL",10.0)],n,24,"No fasting required.",48),
        t("HAEM","Full blood count","WCC","White cell count","6690-2","x10^9/L",4.0,11.0,1.0,100.0,1,"EDTA whole blood",1500,"85048",&["WBC"],&[("x10^3/uL",1.0)],n,24,"No fasting required.",48),
        t("HAEM","Full blood count","PLT","Platelet count","777-3","x10^9/L",150.0,400.0,30.0,1500.0,0,"EDTA whole blood",1500,"85049",&["PLT-A"],&[("x10^3/uL",1.0)],n,24,"No fasting required.",48),
        t("HAEM","Full blood count","RCC","Red cell count","789-8","x10^12/L",4.5,5.5,2.0,8.0,2,"EDTA whole blood",1500,"85041",&["RBC"],&[],n,24,"No fasting required.",48),
        t("HAEM","Full blood count","HCT","Haematocrit","4544-3","L/L",0.40,0.50,0.20,0.65,3,"EDTA whole blood",1500,"85014",&["HCT-A"],&[("%",0.01)],n,24,"No fasting required.",48),
        t("HAEM","Full blood count","MCV","Mean cell volume","787-2","fL",80.0,100.0,50.0,130.0,0,"EDTA whole blood",1500,"85027",&["MCV-A"],&[],n,24,"No fasting required.",48),
        t("HAEM","Differential","NEUT","Neutrophils","751-8","x10^9/L",2.0,7.5,0.5,50.0,1,"EDTA whole blood",1500,"85048",&["NEU","NEUT-A"],&[],n,24,"No fasting required.",48),
        t("HAEM","Differential","LYMPH","Lymphocytes","731-0","x10^9/L",1.0,4.0,0.2,50.0,1,"EDTA whole blood",1500,"85048",&["LYM"],&[],n,24,"No fasting required.",48),
        t("HAEM","Differential","MONO","Monocytes","742-7","x10^9/L",0.2,0.8,0.0,10.0,2,"EDTA whole blood",1500,"85048",&["MON"],&[],n,24,"No fasting required.",48),
        t("HAEM","Differential","EOS","Eosinophils","711-2","x10^9/L",0.0,0.5,-1.0,10.0,2,"EDTA whole blood",1500,"85048",&["EOS-A"],&[],n,24,"No fasting required.",48),
        t("HAEM","Differential","BASO","Basophils","704-7","x10^9/L",0.0,0.1,-1.0,5.0,2,"EDTA whole blood",1500,"85048",&["BAS"],&[],n,24,"No fasting required.",48),
        t("HAEM","Special haematology","ESR","Erythrocyte sedimentation rate","30341-2","mm/h",0.0,20.0,-1.0,150.0,0,"EDTA whole blood",2000,"85652",&["ESR-A"],&[],n,24,"No fasting required.",24),
        t("HAEM","Special haematology","RETIC","Reticulocyte count","17849-5","x10^9/L",25.0,100.0,5.0,500.0,0,"EDTA whole blood",3000,"85045",&["RET"],&[],n,48,"No fasting required.",48),
        t("HAEM","Special haematology","FILM","Blood film examination","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",4000,"85060",&["FILM-A"],&[],"text",48,"Fresh EDTA sample required.",24),
        t("HAEM","Special haematology","HBELECTRO","Haemoglobin electrophoresis","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",9000,"83020",&["HBEP"],&[],"text",168,"Record transfusion history.",72),
        t("HAEM","Special haematology","G6PD","G6PD screen","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",6000,"82960",&["G6PD-A"],&[],q,120,"Record recent transfusion or haemolysis.",72),
        // ---------------- Coagulation
        t("COAG","Routine coagulation","PT","Prothrombin time","5902-2","s",11.0,14.0,5.0,100.0,1,"Citrated plasma",2500,"85610",&["PT-A"],&[],n,12,"Fill citrate tube to the line.",24),
        t("COAG","Routine coagulation","INR","INR","6301-6","ratio",0.9,1.2,0.5,10.0,2,"Citrated plasma",2500,"85610",&["INR-A"],&[],n,12,"Record warfarin dose.",24),
        t("COAG","Routine coagulation","APTT","Activated partial thromboplastin time","14979-9","s",25.0,38.0,10.0,200.0,0,"Citrated plasma",2500,"85730",&["APTT-A"],&[],n,12,"Fill citrate tube to the line; record heparin.",24),
        t("COAG","Routine coagulation","FIBRINOGEN","Fibrinogen","3255-7","g/L",2.0,4.5,0.5,10.0,1,"Citrated plasma",4000,"85384",&["FIB"],&[("mg/dL",0.01)],n,12,"Fill citrate tube to the line.",24),
        t("COAG","Routine coagulation","DDIMER","D-dimer","48065-7","mg/L FEU",0.0,0.5,-1.0,50.0,2,"Citrated plasma",6000,"85379",&["DDI"],&[("ng/mL",0.001)],n,12,"Fill citrate tube to the line.",24),
        t("COAG","Special coagulation","ANTIXA","Anti-Xa activity","3274-4","IU/mL",0.0,0.1,-1.0,3.0,2,"Citrated plasma",8000,"85520",&["AXA"],&[],n,24,"Record anticoagulant dose and time.",24),
        t("COAG","Special coagulation","VWF","von Willebrand factor antigen","6014-5","IU/dL",50.0,150.0,5.0,400.0,0,"Citrated plasma",12000,"85246",&["VWFAG"],&[],n,168,"Avoid collection during acute illness if advised.",24),
        t("COAG","Special coagulation","PROTEINC","Protein C activity","27819-7","%",70.0,140.0,10.0,250.0,0,"Citrated plasma",12000,"85302",&["PROC"],&[],n,336,"Record anticoagulant therapy; specialist timing.",24),
        t("COAG","Special coagulation","PROTEINS","Protein S activity","27822-1","%",60.0,130.0,10.0,250.0,0,"Citrated plasma",12000,"85305",&["PROS"],&[],n,336,"Record anticoagulant therapy; specialist timing.",24),
        t("COAG","Special coagulation","ANTITHROMBIN","Antithrombin activity","27811-4","%",80.0,120.0,20.0,200.0,0,"Citrated plasma",12000,"85300",&["ATIII"],&[],n,336,"Record anticoagulant therapy; specialist timing.",24),
        // ---------------- Blood bank
        t("BLOODBANK","Grouping","ABORH","ABO and Rh(D) group","882-1","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",4000,"86900",&["ABO","GROUP"],&[],q,12,"Two identifiers checked at collection; label at bedside.",72),
        t("BLOODBANK","Antibody investigation","ABSCREEN","Red cell antibody screen","1007-4","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",5000,"86850",&["ABS","ABSCR"],&[],q,24,"Record pregnancy and transfusion history.",72),
        t("BLOODBANK","Antibody investigation","ABID","Red cell antibody identification","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",12000,"86870",&["ABID-A"],&[],"text",72,"Record pregnancy and transfusion history.",72),
        t("BLOODBANK","Compatibility","XMATCH","Crossmatch / compatibility","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",6000,"86920",&["XM"],&[],q,12,"Sample validity window applies; two identifiers checked.",72),
        t("BLOODBANK","Compatibility","DAT","Direct antiglobulin test","1006-6","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",6000,"86880",&["DAT-A","COOMBS"],&[],q,48,"Record recent transfusion.",72),
        t("BLOODBANK","Component issue","COMPONENT","Blood component issue record","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",0,"86927",&["ISSUE"],&[],"text",6,"Component unit number and patient identity double-checked.",72),
        // ---------------- Immunology & serology
        t("IMMUNO","Autoimmune","ANA","Antinuclear antibody","5048-4","titre",0.0,80.0,-1.0,5120.0,0,"Serum",7000,"86038",&["ANA-S"],&[],n,168,"No fasting required.",72),
        t("IMMUNO","Autoimmune","RF","Rheumatoid factor","11572-5","IU/mL",0.0,14.0,-1.0,1000.0,0,"Serum",5000,"86431",&["RF-S"],&[],n,120,"No fasting required.",72),
        t("IMMUNO","Autoimmune","CCP","Anti-CCP antibody","32218-0","U/mL",0.0,17.0,-1.0,1000.0,0,"Serum",9000,"86200",&["CCP-S"],&[],n,168,"No fasting required.",72),
        t("IMMUNO","Autoimmune","ANCA","ANCA screen","","",0.0,0.0,-1.0,1e9,0,"Serum",9000,"86021",&["ANCA-S"],&[],q,168,"No fasting required.",72),
        t("IMMUNO","Autoimmune","COELIAC","Coeliac serology (tTG IgA)","31017-7","U/mL",0.0,20.0,-1.0,1000.0,0,"Serum",8000,"86255",&["TTG"],&[],n,168,"Keep eating gluten unless your doctor advises otherwise.",72),
        t("IMMUNO","Immunoglobulins","IGA","Immunoglobulin A","2458-8","g/L",0.7,4.0,0.05,20.0,2,"Serum",4000,"82784",&["IGA-S"],&[("mg/dL",0.01)],n,120,"No fasting required.",72),
        t("IMMUNO","Immunoglobulins","IGG","Immunoglobulin G","2465-3","g/L",7.0,16.0,1.0,60.0,1,"Serum",4000,"82784",&["IGG-S"],&[("mg/dL",0.01)],n,120,"No fasting required.",72),
        t("IMMUNO","Immunoglobulins","IGM","Immunoglobulin M","2472-9","g/L",0.4,2.3,0.05,20.0,2,"Serum",4000,"82784",&["IGM-S"],&[("mg/dL",0.01)],n,120,"No fasting required.",72),
        t("IMMUNO","Complement","C3","Complement C3","4485-9","g/L",0.9,1.8,0.1,5.0,2,"Serum",6000,"86160",&["C3-S"],&[("mg/dL",0.01)],n,120,"Keep sample cold.",24),
        t("IMMUNO","Complement","C4","Complement C4","4498-2","g/L",0.1,0.4,0.01,2.0,2,"Serum",6000,"86160",&["C4-S"],&[("mg/dL",0.01)],n,120,"Keep sample cold.",24),
        t("IMMUNO","Protein studies","SPEP","Serum protein electrophoresis","","",0.0,0.0,-1.0,1e9,0,"Serum",9000,"84165",&["SPEP-A"],&[],"text",168,"No fasting required.",72),
        t("IMMUNO","Infectious serology","SYPHILIS","Syphilis serology","","",0.0,0.0,-1.0,1e9,0,"Serum",5000,"86780",&["RPR","VDRL","SYPH"],&[],q,72,"Reactive results are held for confirmatory pathway.",72),
        t("IMMUNO","Infectious serology","ASOT","Antistreptolysin O titre","5370-2","IU/mL",0.0,200.0,-1.0,5000.0,0,"Serum",5000,"86060",&["ASO"],&[],n,120,"No fasting required.",72),
        // ---------------- Allergy
        t("ALLERGY","IgE","IGE","Total IgE","19113-0","kIU/L",0.0,100.0,-1.0,10000.0,0,"Serum",6000,"82785",&["IGE-T"],&[("IU/mL",1.0)],n,120,"Antihistamines do not need to be stopped for blood IgE.",72),
        t("ALLERGY","Specific IgE","IGE-FOOD","Specific IgE food panel","","",0.0,0.0,-1.0,1e9,0,"Serum",15000,"86003",&["IGEFOOD"],&[],"text",168,"List foods of concern on the request.",72),
        t("ALLERGY","Specific IgE","IGE-INHALANT","Specific IgE inhalant panel","","",0.0,0.0,-1.0,1e9,0,"Serum",15000,"86003",&["IGEINH"],&[],"text",168,"Record season and exposures.",72),
        t("ALLERGY","Specific IgE","IGE-PEANUT","Peanut specific IgE","6206-8","kUA/L",0.0,0.35,-1.0,100.0,2,"Serum",8000,"86003",&["PEANUT"],&[],n,168,"Do not do a food challenge unless supervised.",72),
        t("ALLERGY","Specific IgE","IGE-DUSTMITE","House dust mite specific IgE","6090-6","kUA/L",0.0,0.35,-1.0,100.0,2,"Serum",8000,"86003",&["HDM"],&[],n,168,"No preparation required.",72),
        t("ALLERGY","Specific IgE","TRYPTASE","Mast cell tryptase","21582-2","ug/L",0.0,11.4,-1.0,500.0,1,"Serum",9000,"83520",&["TRYPT"],&[("ng/mL",1.0)],n,72,"Record time from reaction; baseline sample may be required.",48),
        // ---------------- Microbiology
        t("MICRO","Bacteriology","URINECULT","Urine microscopy, culture and sensitivity","","",0.0,0.0,-1.0,1e9,0,"Urine",4000,"87086",&["UCULT","URC"],&[],"culture",72,"Midstream clean-catch sample; refrigerate if delivery is delayed.",24),
        t("MICRO","Bacteriology","BLOODCULT","Blood culture","","",0.0,0.0,-1.0,1e9,0,"Blood culture",9000,"87040",&["BCULT"],&[],"culture",120,"Collect before antibiotics where possible; do not refrigerate.",12),
        t("MICRO","Bacteriology","WOUNDCULT","Wound swab culture and sensitivity","","",0.0,0.0,-1.0,1e9,0,"Swab",5000,"87070",&["WCULT"],&[],"culture",96,"Record site and antibiotics.",24),
        t("MICRO","Bacteriology","SPUTUMCULT","Sputum culture and sensitivity","","",0.0,0.0,-1.0,1e9,0,"Sputum",5000,"87070",&["SCULT"],&[],"culture",96,"Deep-cough sample, not saliva.",24),
        t("MICRO","Bacteriology","STOOLCULT","Faecal culture","","",0.0,0.0,-1.0,1e9,0,"Faeces",6000,"87045",&["STCULT"],&[],"culture",96,"Record travel and antibiotics.",24),
        t("MICRO","Bacteriology","MRSA","MRSA screen","","",0.0,0.0,-1.0,1e9,0,"Swab",5000,"87641",&["MRSA-S"],&[],q,72,"Nose and other sites as instructed.",24),
        t("MICRO","Bacteriology","CDIFF","Clostridioides difficile toxin/NAAT","","",0.0,0.0,-1.0,1e9,0,"Faeces",9000,"87324",&["CDIF"],&[],q,48,"Unformed stool only.",24),
        t("MICRO","Mycology","FUNGALCULT","Fungal microscopy and culture","","",0.0,0.0,-1.0,1e9,0,"Swab",7000,"87101",&["FUNG"],&[],"culture",504,"Record site and antifungal treatment.",72),
        t("MICRO","Parasitology","STOOLOCP","Faecal ova, cysts and parasites","","",0.0,0.0,-1.0,1e9,0,"Faeces",6000,"87177",&["OCP"],&[],"text",120,"Record travel history.",24),
        t("MICRO","Parasitology","MALARIA","Malaria film and antigen","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",8000,"87207",&["MAL"],&[],q,12,"Urgent: record travel and fever pattern.",12),
        t("MICRO","Bacteriology","TB-AFB","AFB smear and mycobacterial culture","","",0.0,0.0,-1.0,1e9,0,"Sputum",12000,"87116",&["AFB"],&[],"culture",1008,"Early-morning sputum samples as instructed.",24),
        // ---------------- Virology
        t("VIRO","Blood-borne viruses","HIV","HIV antigen/antibody screen","","",0.0,0.0,-1.0,1e9,0,"Serum",6000,"87389",&["HIV-S"],&[],q,72,"Reactive screens are held for confirmatory pathway.",72),
        t("VIRO","Blood-borne viruses","HBSAG","Hepatitis B surface antigen","","",0.0,0.0,-1.0,1e9,0,"Serum",5000,"87340",&["HBSAG-S"],&[],q,72,"Record vaccination history if known.",72),
        t("VIRO","Blood-borne viruses","ANTI-HBS","Hepatitis B surface antibody","16935-9","IU/L",0.0,10.0,-1.0,10000.0,0,"Serum",5000,"86706",&["AHBS"],&[],n,72,"Record vaccination history if known.",72),
        t("VIRO","Blood-borne viruses","HCVAB","Hepatitis C antibody","","",0.0,0.0,-1.0,1e9,0,"Serum",6000,"86803",&["HCV"],&[],q,72,"Reactive results follow confirmatory RNA pathway.",72),
        t("VIRO","Respiratory viruses","RESPPCR","Respiratory virus PCR panel","","",0.0,0.0,-1.0,1e9,0,"Swab",12000,"87633",&["RESP"],&[],q,48,"Nasopharyngeal swab by trained collector.",48),
        t("VIRO","Respiratory viruses","COVIDPCR","SARS-CoV-2 NAAT","","",0.0,0.0,-1.0,1e9,0,"Swab",9000,"87635",&["COVID"],&[],q,48,"Nasopharyngeal swab by trained collector.",48),
        t("VIRO","Herpesviruses","EBV","EBV serology","","",0.0,0.0,-1.0,1e9,0,"Serum",8000,"86665",&["EBV-S"],&[],q,120,"No fasting required.",72),
        t("VIRO","Herpesviruses","CMV","CMV IgG/IgM serology","","",0.0,0.0,-1.0,1e9,0,"Serum",8000,"86644",&["CMV-S"],&[],q,120,"Record pregnancy status if applicable.",72),
        t("VIRO","Arboviruses","DENGUE","Dengue NS1/IgM","","",0.0,0.0,-1.0,1e9,0,"Serum",8000,"86790",&["DENG"],&[],q,48,"Record day of illness and travel.",48),
        t("VIRO","Immunity","RUBELLA","Rubella IgG immunity","","",0.0,0.0,-1.0,1e9,0,"Serum",5000,"86762",&["RUB"],&[],q,120,"Record vaccination history if known.",72),
        t("VIRO","Immunity","MEASLES","Measles IgG immunity","","",0.0,0.0,-1.0,1e9,0,"Serum",6000,"86765",&["MEAS"],&[],q,120,"Record vaccination history if known.",72),
        // ---------------- Molecular / genetics
        t("MOLECULAR","Infectious NAAT","CTNG","Chlamydia/gonorrhoea NAAT","","",0.0,0.0,-1.0,1e9,0,"Urine",9000,"87491",&["CTNG-A"],&[],q,72,"First-catch urine; do not urinate for 1 hour before collection.",72),
        t("MOLECULAR","Infectious NAAT","HPV","HPV NAAT","","",0.0,0.0,-1.0,1e9,0,"Cervical sample",9000,"87624",&["HPV-A"],&[],q,168,"Collected with cervical screening sample.",168),
        t("MOLECULAR","Infectious NAAT","HCVRNA","Hepatitis C RNA viral load","11259-9","IU/mL",0.0,15.0,-1.0,100000000.0,0,"EDTA plasma",18000,"87522",&["HCVVL"],&[],n,168,"EDTA plasma, separated and frozen per laboratory instruction.",24),
        t("MOLECULAR","Infectious NAAT","HIVRNA","HIV RNA viral load","20447-9","copies/mL",0.0,20.0,-1.0,10000000.0,0,"EDTA plasma",18000,"87536",&["HIVVL"],&[],n,168,"EDTA plasma, separated and frozen per laboratory instruction.",24),
        t("MOLECULAR","Genetics","HFE","HFE haemochromatosis genotype","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",15000,"81256",&["HFE-A"],&[],"text",336,"Consent and family history recorded.",168),
        t("MOLECULAR","Genetics","FACTORV","Factor V Leiden genotype","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",15000,"81241",&["FVL"],&[],q,336,"Specialist timing; record anticoagulants.",168),
        t("MOLECULAR","Pharmacogenomics","DPYD","DPYD pharmacogenomic test","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",20000,"81232",&["DPYD-A"],&[],"text",240,"Record planned chemotherapy.",168),
        t("MOLECULAR","Genetics","KARYOTYPE","Chromosome karyotype","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",30000,"88230",&["KARYO"],&[],"text",504,"Heparin sample per referral laboratory instruction; consent recorded.",72),
        // ---------------- Histopathology / cytology
        t("HISTO","Surgical pathology","HISTO-BX","Histopathology biopsy","","",0.0,0.0,-1.0,1e9,0,"Formalin-fixed tissue",25000,"88305",&["HISTO"],&[],"text",120,"Specimen in formalin, labelled with site and laterality.",720),
        t("HISTO","Surgical pathology","HISTO-RESECTION","Histopathology resection","","",0.0,0.0,-1.0,1e9,0,"Formalin-fixed tissue",60000,"88307",&["HISTOR"],&[],"text",168,"Specimen in formalin, labelled with site and laterality.",720),
        t("HISTO","Special studies","IHC","Immunohistochemistry panel","","",0.0,0.0,-1.0,1e9,0,"Formalin-fixed tissue",30000,"88342",&["IHC-A"],&[],"text",240,"Requires histopathology block selection by pathologist.",720),
        t("CYTO","Gynaecological cytology","PAP","Cervical screening cytology","","",0.0,0.0,-1.0,1e9,0,"Cervical sample",6000,"88175",&["PAP-A","CST"],&[],"text",240,"Avoid collection during menstruation if possible.",168),
        t("CYTO","Non-gynaecological cytology","URINECYTO","Urine cytology","","",0.0,0.0,-1.0,1e9,0,"Urine",9000,"88112",&["UCYTO"],&[],"text",168,"Fresh voided urine, delivered promptly.",24),
        t("CYTO","Non-gynaecological cytology","FLUIDCYTO","Fluid cytology","","",0.0,0.0,-1.0,1e9,0,"Fluid",12000,"88112",&["FCYTO"],&[],"text",168,"Record fluid site and volume.",24),
        t("CYTO","Non-gynaecological cytology","FNACYTO","Fine-needle aspirate cytology","","",0.0,0.0,-1.0,1e9,0,"FNA sample",15000,"88173",&["FNA"],&[],"text",168,"Record site and imaging guidance.",72),
        // ---------------- Toxicology
        t("TOXO","Drugs of abuse","UDS","Urine drug screen panel","","",0.0,0.0,-1.0,1e9,0,"Urine",8000,"80307",&["UDS-A","DOA"],&[],q,72,"Chain-of-custody collection for workplace/forensic testing; declare medications.",72),
        t("TOXO","Drugs of abuse","UDS-CONFIRM","Urine drug confirmation (MS)","","",0.0,0.0,-1.0,1e9,0,"Urine",25000,"80307",&["UDSC"],&[],"text",168,"Sealed custody specimen; declare medications.",168),
        t("TOXO","Alcohol","ETHANOL","Blood alcohol","5649-8","mmol/L",0.0,2.0,-1.0,150.0,1,"Serum",5000,"82075",&["ETOH","ALCOHOL"],&[("mg/dL",0.217)],n,12,"No alcohol-based skin preparation; record collection time.",48),
        t("TOXO","Alcohol","CDT","Carbohydrate-deficient transferrin","","",0.0,0.0,-1.0,1e9,0,"Serum",12000,"82373",&["CDT-A"],&[],q,168,"Record alcohol intake history.",72),
        t("TOXO","Occupational","URINE-LEAD","Urine lead (occupational)","","",0.0,0.0,-1.0,1e9,0,"Urine",9000,"83655",&["UPB"],&[],n,240,"Trace-element container; record workplace exposure.",168),
        t("TOXO","Occupational","CHOLINESTERASE","Cholinesterase (organophosphate monitoring)","","",0.0,0.0,-1.0,1e9,0,"Serum",9000,"82480",&["CHE"],&[],n,168,"Record pesticide exposure.",72),
        t("TOXO","Hair testing","HAIR-DRUG","Hair drug testing","","",0.0,0.0,-1.0,1e9,0,"Hair",30000,"80307",&["HAIR"],&[],"text",336,"Chain-of-custody collection; record hair treatments.",720),
        t("TOXO","Oral fluid","ORAL-DRUG","Oral fluid drug screen","","",0.0,0.0,-1.0,1e9,0,"Oral fluid",9000,"80307",&["OFDS"],&[],q,72,"No food, drink or smoking for 10 minutes before collection.",72),
        // ---------------- Urinalysis
        t("URINALYSIS","Dipstick/microscopy","UA-DIP","Urinalysis dipstick","","",0.0,0.0,-1.0,1e9,0,"Urine",2500,"81003",&["UADIP"],&[],"text",24,"Midstream sample; test promptly.",12),
        t("URINALYSIS","Dipstick/microscopy","UA-MICRO","Urine microscopy","","",0.0,0.0,-1.0,1e9,0,"Urine",3000,"81015",&["UAMIC"],&[],"text",24,"Midstream sample; refrigerate if delayed.",12),
        t("URINALYSIS","Urine chemistry","ACR","Urine albumin/creatinine ratio","9318-7","mg/mmol",0.0,3.5,-1.0,500.0,1,"Urine",3500,"82043",&["UACR"],&[("mg/g",0.113)],n,48,"First-morning urine preferred.",48),
        t("URINALYSIS","Urine chemistry","UPCR","Urine protein/creatinine ratio","2890-2","mg/mmol",0.0,15.0,-1.0,1000.0,0,"Urine",3500,"84156",&["UPCR-A"],&[],n,48,"First-morning urine preferred.",48),
        t("URINALYSIS","Urine chemistry","UCREA","Urine creatinine","2161-8","mmol/L",2.5,25.0,0.5,60.0,1,"Urine",2000,"82570",&["UCRE"],&[],n,48,"Record collection type.",48),
        t("URINALYSIS","Pregnancy","UPREG","Urine pregnancy test (hCG)","","",0.0,0.0,-1.0,1e9,0,"Urine",2500,"81025",&["UHCG"],&[],q,12,"First-morning urine preferred.",24),
        // ---------------- Andrology
        t("ANDROLOGY","Semen analysis","SEMEN","Semen analysis","","",0.0,0.0,-1.0,1e9,0,"Semen",12000,"89320",&["SEM"],&[],"text",48,"Abstain 2-7 days; deliver within 1 hour, keep at body temperature.",2),
        t("ANDROLOGY","Semen analysis","SEMEN-AB","Antisperm antibody","","",0.0,0.0,-1.0,1e9,0,"Semen",9000,"89325",&["SEMAB"],&[],q,120,"As for semen analysis.",2),
        t("ANDROLOGY","Fertility hormones","AMH","Anti-Mullerian hormone","38476-8","pmol/L",5.0,35.0,0.5,150.0,1,"Serum",9000,"82172",&["AMH-S"],&[("ng/mL",7.14)],n,120,"Record cycle day if applicable.",72),
        // ---------------- POCT
        t("POCT","Bedside chemistry","POCT-GLU","Point-of-care glucose","2345-7","mmol/L",3.9,7.8,2.2,33.0,1,"Capillary blood",800,"82962",&["PGLU"],&[("mg/dL",0.0555)],n,2,"Record device, strip lot and operator.",1),
        t("POCT","Blood gas","POCT-GAS","Point-of-care blood gas panel","","",0.0,0.0,-1.0,1e9,0,"Whole blood",4000,"82803",&["BGAS"],&[],"text",2,"Analyse immediately; record FiO2.",1),
        t("POCT","Coagulation","POCT-INR","Point-of-care INR","","",0.9,1.2,0.5,8.0,1,"Capillary blood",2500,"85610",&["PINR"],&[],n,2,"Record device and strip lot.",1),
        t("POCT","Rapid infectious disease","POCT-FLU","Influenza A/B rapid antigen","","",0.0,0.0,-1.0,1e9,0,"Swab",3000,"87804",&["PFLU"],&[],q,2,"Nasopharyngeal swab by trained collector.",4),
        t("POCT","Rapid infectious disease","POCT-STREP","Group A strep rapid antigen","","",0.0,0.0,-1.0,1e9,0,"Swab",3000,"87880",&["PSTREP"],&[],q,2,"Throat swab by trained collector.",4),
        t("POCT","Pregnancy","POCT-PREG","Point-of-care pregnancy test","","",0.0,0.0,-1.0,1e9,0,"Urine",1500,"81025",&["PPREG"],&[],q,2,"First-morning urine preferred.",4),
        // ---------------- Newborn / metabolic
        t("NEWBORN","Dried blood spot","NBS-PANEL","Newborn screening panel (dried blood spot)","","",0.0,0.0,-1.0,1e9,0,"Dried blood spot",0,"S3620",&["NBS"],&[],"text",120,"Heel-prick card fully dried before transport; record feeding and transfusion.",336),
        t("NEWBORN","Dried blood spot","NBS-REPEAT","Newborn screening repeat sample","","",0.0,0.0,-1.0,1e9,0,"Dried blood spot",0,"S3620",&["NBSR"],&[],"text",120,"Repeat as instructed by screening programme.",336),
        t("NEWBORN","Metabolic","PLASMA-AA","Plasma amino acids","","",0.0,0.0,-1.0,1e9,0,"EDTA plasma",25000,"82139",&["PAA"],&[],"text",336,"Fasting sample; freeze promptly per referral instruction.",24),
        // ---------------- Referred
        t("REFERRED","Send-away","REF-SPECIAL","Referred special test (specify on request)","","",0.0,0.0,-1.0,1e9,0,"Serum",0,"",&["REF"],&[],"text",336,"Collection requirements confirmed with referral laboratory.",72),
        t("REFERRED","Send-away","REF-GENETIC","Referred genetic test","","",0.0,0.0,-1.0,1e9,0,"EDTA whole blood",0,"",&["REFGEN"],&[],"text",1008,"Consent form required before dispatch.",168),
        t("REFERRED","Send-away","REF-RARE","Referred rare-disease test","","",0.0,0.0,-1.0,1e9,0,"Serum",0,"",&["REFRARE"],&[],"text",672,"Collection requirements confirmed with referral laboratory.",72),
    ]
}

pub fn department_panels() -> Vec<Panel> {
    let p = |code: &str, name: &str, dept: &str, tests: &[&str]| Panel {
        code: code.into(),
        name: name.into(),
        department: dept.into(),
        test_codes: tests.iter().map(|s| s.to_string()).collect(),
    };
    vec![
        p("FBC","Full blood count","HAEM",&["HB","WCC","PLT","RCC","HCT","MCV","NEUT","LYMPH","MONO","EOS","BASO"]),
        p("EUC","Electrolytes, urea, creatinine","BIOCHEM",&["NA","K","CL","BICARB","UREA","CREA"]),
        p("CMP","Calcium/magnesium/phosphate","BIOCHEM",&["CA","MG","PO4","ALB"]),
        p("LFT","Liver function tests","BIOCHEM",&["ALT","AST","ALP","GGT","BILI","ALB"]),
        p("LIPIDS","Lipid profile","BIOCHEM",&["CHOL","TRIG","HDL","LDL"]),
        p("DIABETES","Diabetes screen","BIOCHEM",&["GLU","HBA1C"]),
        p("IRON","Iron studies","BIOCHEM",&["IRON","FERR","HB"]),
        p("THYROID","Thyroid function","BIOCHEM",&["TSH","FT4","FT3"]),
        p("HORMONES-F","Female hormone profile","BIOCHEM",&["OEST","PROG","LH","FSH","PROL"]),
        p("HORMONES-M","Male hormone profile","BIOCHEM",&["TESTO","LH","FSH","PROL"]),
        p("TUMOUR-M","Tumour markers (male)","BIOCHEM",&["PSA","CEA","AFP","CA199"]),
        p("TUMOUR-F","Tumour markers (female)","BIOCHEM",&["CA125","CA153","CEA","AFP","CA199"]),
        p("CARDIAC","Cardiac markers","BIOCHEM",&["TROP","BNP","CRP"]),
        p("TRACE","Trace elements","BIOCHEM",&["LEAD","COPPER","ZINC","SELENIUM","MERCURY"]),
        p("GENERAL","General health screen","BIOCHEM",&["FBC","EUC","LFT","LIPIDS","GLU","CRP"]),
        p("COAG-SCREEN","Coagulation screen","COAG",&["PT","INR","APTT","FIBRINOGEN"]),
        p("THROMBOPHILIA","Thrombophilia screen","COAG",&["PROTEINC","PROTEINS","ANTITHROMBIN","FACTORV"]),
        p("GROUP-SAVE","Group and save","BLOODBANK",&["ABORH","ABSCREEN"]),
        p("CROSSMATCH","Group, screen and crossmatch","BLOODBANK",&["ABORH","ABSCREEN","XMATCH"]),
        p("AUTOIMMUNE","Autoimmune screen","IMMUNO",&["ANA","RF","CCP","ANCA","C3","C4"]),
        p("IMMUNOGLOBULINS","Immunoglobulins","IMMUNO",&["IGA","IGG","IGM","SPEP"]),
        p("ALLERGY-FOOD","Allergy food panel","ALLERGY",&["IGE","IGE-FOOD"]),
        p("ALLERGY-INHALANT","Allergy inhalant panel","ALLERGY",&["IGE","IGE-INHALANT","IGE-DUSTMITE"]),
        p("SEPTIC","Septic screen","MICRO",&["BLOODCULT","URINECULT","FBC","CRP"]),
        p("STI","Sexual health screen","VIRO",&["HIV","HBSAG","HCVAB","SYPHILIS","CTNG"]),
        p("HEPATITIS","Hepatitis screen","VIRO",&["HBSAG","ANTI-HBS","HCVAB"]),
        p("RESP-VIRUS","Respiratory virus panel","VIRO",&["RESPPCR","COVIDPCR"]),
        p("IMMUNITY","Immunity screen","VIRO",&["RUBELLA","MEASLES","ANTI-HBS"]),
        p("DRUG-SCREEN","Workplace drug screen","TOXO",&["UDS","ETHANOL"]),
        p("URINALYSIS-PANEL","Urinalysis panel","URINALYSIS",&["UA-DIP","UA-MICRO","ACR"]),
        p("FERTILITY-F","Fertility profile (female)","ANDROLOGY",&["AMH","FSH","LH","OEST","PROL","TSH"]),
        p("POCT-PANEL","Point-of-care panel","POCT",&["POCT-GLU","POCT-INR","POCT-PREG"]),
        p("NEWBORN-PANEL","Newborn screening","NEWBORN",&["NBS-PANEL"]),
    ]
}

pub fn department_instruments() -> Vec<Instrument> {
    let i = |name: &str, dept: &str, protocol: &str, notes: &str| Instrument {
        id: 0,
        name: name.into(),
        vendor: String::new(),
        model: String::new(),
        discipline: dept.into(),
        department: dept.into(),
        protocol: protocol.into(),
        host: String::new(),
        port: 2575,
        status: "Active".into(),
        last_seen: 0,
        notes: notes.into(),
    };
    vec![
        i("Biochemistry analyzer","BIOCHEM","ASTM","Configure vendor/model and dialect codes in catalogue."),
        i("Immunoassay analyzer","BIOCHEM","HL7","Endocrinology, tumour markers, TDM."),
        i("Haematology analyzer","HAEM","ASTM",""),
        i("Coagulation analyzer","COAG","ASTM",""),
        i("Blood bank analyzer","BLOODBANK","ASTM","Grouping/screening; component traceability in Blood Bank page."),
        i("Immunology analyzer","IMMUNO","HL7",""),
        i("Allergy analyzer","ALLERGY","HL7","Specific IgE platform."),
        i("Microbiology identification/susceptibility system","MICRO","HL7","Culture results may also be entered as cases."),
        i("Virology analyzer","VIRO","HL7","Serology and NAAT platforms."),
        i("Molecular PCR platform","MOLECULAR","HL7",""),
        i("Histopathology stainer/scanner","HISTO","CSV","Case-based reporting; interface for stain/slide records."),
        i("Cytology imaging system","CYTO","CSV","Case-based reporting."),
        i("Toxicology analyzer / LC-MS","TOXO","HL7","Screen and confirmation; custody record required for forensic/workplace."),
        i("Urinalysis analyzer","URINALYSIS","ASTM","Dipstick and sediment platforms."),
        i("Andrology CASA system","ANDROLOGY","CSV","Semen analysis records."),
        i("Point-of-care device fleet","POCT","CSV","Device/operator/QC recorded per result."),
        i("Newborn screening platform","NEWBORN","CSV","Dried-blood-spot screening records."),
        i("Referral laboratory interface","REFERRED","HL7","Send-away dispatch and result receipt tracking."),
    ]
}

impl Department {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("code", Json::s(&self.code)),
            ("name", Json::s(&self.name)),
            ("description", Json::s(&self.description)),
            ("supervisor", Json::s(&self.supervisor)),
            ("turnaround_hours", Json::Num(self.turnaround_hours as f64)),
            ("report_format", Json::s(&self.report_format)),
            ("validation_rule", Json::s(&self.validation_rule)),
            ("specimen_types", Json::Arr(self.specimen_types.iter().map(|s| Json::s(s)).collect())),
            ("active", Json::Bool(self.active)),
        ])
    }
    pub fn from_json(v: &Json) -> Department {
        let g = |k: &str| v.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
        Department {
            code: g("code"),
            name: g("name"),
            description: g("description"),
            supervisor: g("supervisor"),
            turnaround_hours: v.get("turnaround_hours").map(|x| x.as_i64()).unwrap_or(24),
            report_format: g("report_format"),
            validation_rule: g("validation_rule"),
            specimen_types: v.get("specimen_types").map(|a| a.as_arr().iter().map(|i| i.as_str().to_string()).collect()).unwrap_or_default(),
            active: !matches!(v.get("active"), Some(Json::Bool(false))),
        }
    }
}

pub fn component_to_json(c: &BloodComponent) -> Json {
    Json::obj(vec![
        ("id", Json::Num(c.id as f64)), ("unit_number", Json::s(&c.unit_number)),
        ("component_type", Json::s(&c.component_type)), ("blood_group", Json::s(&c.blood_group)),
        ("expiry", Json::s(&c.expiry)), ("status", Json::s(&c.status)),
        ("patient_id", Json::Num(c.patient_id as f64)), ("order_id", Json::Num(c.order_id as f64)),
        ("crossmatch_result", Json::s(&c.crossmatch_result)), ("issued_by", Json::s(&c.issued_by)),
        ("issued_at", Json::Num(c.issued_at as f64)), ("issued_to", Json::s(&c.issued_to)),
        ("notes", Json::s(&c.notes)),
    ])
}
pub fn component_from_json(v: &Json) -> BloodComponent {
    let g = |k: &str| v.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
    let gi = |k: &str| v.get(k).map(|x| x.as_i64()).unwrap_or(0);
    BloodComponent { id: gi("id"), unit_number: g("unit_number"), component_type: g("component_type"),
        blood_group: g("blood_group"), expiry: g("expiry"), status: g("status"),
        patient_id: gi("patient_id"), order_id: gi("order_id"), crossmatch_result: g("crossmatch_result"),
        issued_by: g("issued_by"), issued_at: gi("issued_at"), issued_to: g("issued_to"), notes: g("notes") }
}
pub fn referral_to_json(r: &Referral) -> Json {
    Json::obj(vec![
        ("id", Json::Num(r.id as f64)), ("order_id", Json::Num(r.order_id as f64)),
        ("accession", Json::s(&r.accession)), ("test_code", Json::s(&r.test_code)),
        ("referral_lab", Json::s(&r.referral_lab)), ("external_accession", Json::s(&r.external_accession)),
        ("status", Json::s(&r.status)), ("sent_at", Json::Num(r.sent_at as f64)),
        ("expected_at", Json::Num(r.expected_at as f64)), ("received_at", Json::Num(r.received_at as f64)),
        ("notes", Json::s(&r.notes)),
    ])
}
pub fn referral_from_json(v: &Json) -> Referral {
    let g = |k: &str| v.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
    let gi = |k: &str| v.get(k).map(|x| x.as_i64()).unwrap_or(0);
    Referral { id: gi("id"), order_id: gi("order_id"), accession: g("accession"), test_code: g("test_code"),
        referral_lab: g("referral_lab"), external_accession: g("external_accession"), status: g("status"),
        sent_at: gi("sent_at"), expected_at: gi("expected_at"), received_at: gi("received_at"), notes: g("notes") }
}
pub fn custody_to_json(c: &CustodyRecord) -> Json {
    Json::obj(vec![
        ("id", Json::Num(c.id as f64)), ("order_id", Json::Num(c.order_id as f64)),
        ("accession", Json::s(&c.accession)), ("purpose", Json::s(&c.purpose)),
        ("seal_number", Json::s(&c.seal_number)), ("identity_checked", Json::Bool(c.identity_checked)),
        ("consent_recorded", Json::Bool(c.consent_recorded)), ("collected_by", Json::s(&c.collected_by)),
        ("witness", Json::s(&c.witness)), ("status", Json::s(&c.status)),
        ("events", Json::Arr(c.events.iter().map(|e| Json::s(e)).collect())),
        ("created", Json::Num(c.created as f64)),
    ])
}
pub fn custody_from_json(v: &Json) -> CustodyRecord {
    let g = |k: &str| v.get(k).map(|x| x.as_str().to_string()).unwrap_or_default();
    let gi = |k: &str| v.get(k).map(|x| x.as_i64()).unwrap_or(0);
    let gb = |k: &str| matches!(v.get(k), Some(Json::Bool(true)));
    CustodyRecord { id: gi("id"), order_id: gi("order_id"), accession: g("accession"), purpose: g("purpose"),
        seal_number: g("seal_number"), identity_checked: gb("identity_checked"),
        consent_recorded: gb("consent_recorded"), collected_by: g("collected_by"), witness: g("witness"),
        status: g("status"),
        events: v.get("events").map(|a| a.as_arr().iter().map(|i| i.as_str().to_string()).collect()).unwrap_or_default(),
        created: gi("created") }
}

#[derive(Clone, Debug, Default)]
pub struct DepartmentStats {
    pub code: String,
    pub tests: usize,
    pub panels: usize,
    pub pending: usize,
    pub held: usize,
    pub validated: usize,
    pub overdue: usize,
    pub avg_turnaround_hours: Option<f64>,
    pub instruments: usize,
    pub qc_rejects: usize,
}

impl State {
    pub fn department(&self, code: &str) -> Option<&Department> {
        self.full.departments.iter().find(|d| d.code.eq_ignore_ascii_case(code))
    }
    pub fn department_name(&self, code: &str) -> String {
        self.department(code).map(|d| d.name.clone()).unwrap_or_else(|| code.to_string())
    }
    /// Departments an order routes to, in department seed order.
    pub fn order_departments(&self, order: &Order) -> Vec<String> {
        let mut out = vec![];
        for dept in &self.full.departments {
            if order.test_codes.iter().any(|c| {
                self.test(c).map(|t| t.department == dept.code).unwrap_or(false)
            }) {
                out.push(dept.code.clone());
            }
        }
        out
    }
    /// Department worklist: orders with pending tests in this department.
    pub fn department_worklist(&self, dept_code: &str) -> Vec<(Order, Vec<String>)> {
        self.pending_worklist()
            .into_iter()
            .map(|(order, missing)| {
                let dept_missing: Vec<String> = missing
                    .into_iter()
                    .filter(|c| self.test(c).map(|t| t.department == dept_code).unwrap_or(false))
                    .collect();
                (order, dept_missing)
            })
            .filter(|(_, m)| !m.is_empty())
            .collect()
    }
    pub fn department_stats(&self, dept_code: &str) -> DepartmentStats {
        let dept = self.department(dept_code);
        let target = dept.map(|d| d.turnaround_hours).unwrap_or(24);
        let worklist = self.department_worklist(dept_code);
        let pending: usize = worklist.iter().map(|(_, m)| m.len()).sum();
        let now = now_unix();
        let overdue = worklist
            .iter()
            .filter(|(o, _)| now - o.created > target * 3600)
            .count();
        let dept_results: Vec<&LabResult> = self
            .results
            .iter()
            .filter(|r| self.test(&r.test_code).map(|t| t.department == dept_code).unwrap_or(false))
            .collect();
        let held = dept_results.iter().filter(|r| r.status == ResultStatus::Held).count();
        let validated = dept_results
            .iter()
            .filter(|r| matches!(r.status, ResultStatus::Validated | ResultStatus::Reported))
            .count();
        // Turnaround: order created -> validated_at, per validated result.
        let mut tat_sum = 0f64;
        let mut tat_n = 0usize;
        for r in dept_results.iter().filter(|r| r.validated_at > 0) {
            if let Some(o) = self.order(r.order_id) {
                tat_sum += (r.validated_at - o.created) as f64 / 3600.0;
                tat_n += 1;
            }
        }
        DepartmentStats {
            code: dept_code.to_string(),
            tests: self.tests.iter().filter(|t| t.department == dept_code).count(),
            panels: self.full.panels.iter().filter(|p| p.department == dept_code).count(),
            pending,
            held,
            validated,
            overdue,
            avg_turnaround_hours: if tat_n > 0 { Some(tat_sum / tat_n as f64) } else { None },
            instruments: self.full.instruments.iter().filter(|i| i.department == dept_code).count(),
            qc_rejects: self
                .qc
                .iter()
                .filter(|q| {
                    self.test(&q.test_code).map(|t| t.department == dept_code).unwrap_or(false)
                        && q.rule_flags.iter().any(|f| f.contains("REJECT"))
                })
                .count(),
        }
    }

    /// Can this actor validate results in this department? Admin always.
    /// Scientist/supervisor: unrestricted only when no departments are
    /// assigned (legacy users); once assigned, only those departments.
    pub fn can_validate_department(&self, actor: &str, role: &str, dept_code: &str) -> bool {
        if role == "admin" {
            return true;
        }
        if role != "scientist" && role != "supervisor" {
            return false;
        }
        match self.users.iter().find(|u| u.name == actor) {
            Some(u) => {
                u.departments.is_empty()
                    || u.departments.iter().any(|d| d == "ALL" || d.eq_ignore_ascii_case(dept_code))
            }
            None => true, // non-login actor (tests/CLI) with scientist role
        }
    }

    pub fn add_component(
        &mut self, actor: &str, unit_number: &str, component_type: &str,
        blood_group: &str, expiry: &str,
    ) -> Result<i64, String> {
        if unit_number.trim().is_empty() {
            return Err("component unit number is required".into());
        }
        if self.full.components.iter().any(|c| c.unit_number == unit_number && c.status != "Discarded") {
            return Err(format!("unit {unit_number} already registered"));
        }
        let id = self.id();
        self.full.components.push(BloodComponent {
            id, unit_number: unit_number.into(), component_type: component_type.into(),
            blood_group: blood_group.into(), expiry: expiry.into(), status: "Available".into(),
            patient_id: 0, order_id: 0, crossmatch_result: String::new(),
            issued_by: String::new(), issued_at: 0, issued_to: String::new(), notes: String::new(),
        });
        self.audit(actor, "bloodbank.component.add", unit_number);
        Ok(id)
    }

    /// Issue a component: traceability record only. Galen never decides
    /// compatibility — a qualified professional records the crossmatch
    /// result and issues by name. Expired/discarded units cannot be issued.
    pub fn issue_component(
        &mut self, actor: &str, role: &str, component_id: i64, patient_id: i64,
        order_id: i64, crossmatch_result: &str, issued_to: &str,
    ) -> Result<(), String> {
        if !self.can_validate_department(actor, role, "BLOODBANK") {
            return Err("only blood bank staff/supervisor or admin can issue components".into());
        }
        if self.patient(patient_id).is_none() {
            return Err("unknown patient for component issue".into());
        }
        if crossmatch_result.trim().is_empty() {
            return Err("crossmatch/compatibility result must be recorded before issue".into());
        }
        let today = fmt_date(now_unix());
        let c = self.full.components.iter_mut().find(|c| c.id == component_id).ok_or("unknown component")?;
        if c.status != "Available" && c.status != "Reserved" {
            return Err(format!("component is {}, cannot issue", c.status));
        }
        if !c.expiry.is_empty() && c.expiry.as_str() < today.as_str() {
            return Err(format!("component {} expired {}", c.unit_number, c.expiry));
        }
        c.status = "Issued".into();
        c.patient_id = patient_id;
        c.order_id = order_id;
        c.crossmatch_result = crossmatch_result.into();
        c.issued_by = actor.into();
        c.issued_at = now_unix();
        c.issued_to = issued_to.into();
        let unit = c.unit_number.clone();
        self.audit(actor, "bloodbank.component.issue", &format!("{unit} to patient {patient_id}"));
        Ok(())
    }

    pub fn component_action(&mut self, actor: &str, component_id: i64, action: &str) -> Result<(), String> {
        let c = self.full.components.iter_mut().find(|c| c.id == component_id).ok_or("unknown component")?;
        c.status = match action {
            "reserve" => "Reserved",
            "transfused" => "Transfused",
            "returned" => "Returned",
            "discard" => "Discarded",
            "available" => "Available",
            _ => return Err(format!("unknown component action {action}")),
        }
        .into();
        let unit = c.unit_number.clone();
        self.audit(actor, "bloodbank.component.action", &format!("{unit} {action}"));
        Ok(())
    }

    pub fn add_custody(
        &mut self, actor: &str, order_id: i64, purpose: &str, seal_number: &str,
        identity_checked: bool, consent_recorded: bool, witness: &str,
    ) -> Result<i64, String> {
        let order = self.order(order_id).cloned().ok_or("unknown order")?;
        if seal_number.trim().is_empty() {
            return Err("custody seal number is required".into());
        }
        if (purpose == "Workplace" || purpose == "Forensic") && (!identity_checked || !consent_recorded) {
            return Err("workplace/forensic custody requires identity check and consent recorded".into());
        }
        let id = self.id();
        self.full.custody.push(CustodyRecord {
            id, order_id, accession: order.accession.clone(), purpose: purpose.into(),
            seal_number: seal_number.into(), identity_checked, consent_recorded,
            collected_by: actor.into(), witness: witness.into(), status: "Sealed".into(),
            events: vec![format!("{} sealed by {} witness {}", fmt_datetime(now_unix()), actor, witness)],
            created: now_unix(),
        });
        self.audit(actor, "toxo.custody.sealed", &format!("{} seal {seal_number}", order.accession));
        Ok(id)
    }

    pub fn custody_transfer(&mut self, actor: &str, custody_id: i64, to: &str, status: &str) -> Result<(), String> {
        let c = self.full.custody.iter_mut().find(|c| c.id == custody_id).ok_or("unknown custody record")?;
        if c.status == "Closed" {
            return Err("custody record is closed".into());
        }
        c.events.push(format!("{} transferred to {} by {} ({})", fmt_datetime(now_unix()), to, actor, status));
        c.status = status.into();
        let acc = c.accession.clone();
        self.audit(actor, "toxo.custody.transfer", &format!("{acc} to {to} {status}"));
        Ok(())
    }

    pub fn referral_action(
        &mut self, actor: &str, referral_id: i64, action: &str,
        referral_lab: &str, external_accession: &str,
    ) -> Result<(), String> {
        let tat = self
            .full
            .referrals
            .iter()
            .find(|r| r.id == referral_id)
            .and_then(|r| self.test(&r.test_code))
            .map(|t| t.turnaround_hours)
            .unwrap_or(336);
        let r = self.full.referrals.iter_mut().find(|r| r.id == referral_id).ok_or("unknown referral")?;
        if !referral_lab.is_empty() {
            r.referral_lab = referral_lab.into();
        }
        if !external_accession.is_empty() {
            r.external_accession = external_accession.into();
        }
        match action {
            "send" => {
                if r.referral_lab.trim().is_empty() {
                    return Err("referral laboratory must be named before dispatch".into());
                }
                r.status = "Sent".into();
                r.sent_at = now_unix();
                r.expected_at = now_unix() + tat * 3600;
            }
            "received-lab" => r.status = "Received at referral lab".into(),
            "result-received" => {
                r.status = "Result received".into();
                r.received_at = now_unix();
            }
            "reported" => r.status = "Reported".into(),
            _ => return Err(format!("unknown referral action {action}")),
        }
        let detail = format!("{} {} {}", r.accession, r.test_code, r.status);
        self.audit(actor, "referral.action", &detail);
        Ok(())
    }

    pub fn overdue_referrals(&self) -> Vec<&Referral> {
        let now = now_unix();
        self.full
            .referrals
            .iter()
            .filter(|r| r.expected_at > 0 && r.expected_at < now && r.received_at == 0)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_department_has_catalogue_panels_instrument() {
        let st = State::new_seeded();
        assert_eq!(st.full.departments.len(), 17);
        for dept in &st.full.departments {
            let stats = st.department_stats(&dept.code);
            assert!(stats.tests >= 2, "{} has {} tests", dept.code, stats.tests);
            assert!(stats.instruments >= 1, "{} has no instrument", dept.code);
            assert!(!dept.specimen_types.is_empty());
            assert!(!dept.report_format.is_empty());
        }
        // Panels exist for the major departments.
        for code in ["BIOCHEM", "HAEM", "COAG", "BLOODBANK", "MICRO", "VIRO", "TOXO", "URINALYSIS", "POCT", "NEWBORN"] {
            assert!(st.department_stats(code).panels >= 1, "{code} has no panel");
        }
        assert!(st.tests.len() > 150, "catalogue too small: {}", st.tests.len());
        // No duplicate test codes.
        let mut codes: Vec<&str> = st.tests.iter().map(|t| t.code.as_str()).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), st.tests.len());
    }

    #[test]
    fn order_routes_by_department() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st
            .add_order("a", p, d, vec!["GLU".into(), "HB".into(), "INR".into(), "UDS".into(), "URINECULT".into()], "Routine", "")
            .unwrap();
        let order = st.order(oid).unwrap().clone();
        let depts = st.order_departments(&order);
        for expect in ["BIOCHEM", "HAEM", "COAG", "TOXO", "MICRO"] {
            assert!(depts.contains(&expect.to_string()), "missing {expect} in {depts:?}");
        }
        assert_eq!(st.department_worklist("BIOCHEM").len(), 1);
        assert_eq!(st.department_worklist("HAEM")[0].1, vec!["HB"]);
        assert!(st.department_worklist("ALLERGY").is_empty());
        // Specimens split by department+type.
        assert!(st.full.specimens.len() >= 5, "specimens: {}", st.full.specimens.len());
        assert!(st.full.specimens.iter().any(|s| s.department == "TOXO"));
        // Toxicology order auto-creates custody requirement record? No:
        // custody is created at collection; referred tests auto-create.
        let oid2 = st.add_order("a", p, d, vec!["REF-SPECIAL".into()], "Routine", "").unwrap();
        assert_eq!(st.full.referrals.len(), 1);
        assert_eq!(st.full.referrals[0].order_id, oid2);
    }

    #[test]
    fn department_validation_permissions() {
        let mut st = State::new_seeded();
        st.users.push(User {
            name: "biochem-sci".into(), role: "scientist".into(),
            password_hash: String::new(), departments: vec!["BIOCHEM".into()],
            centre_id: 0, courier_id: 0,
        });
        st.users.push(User {
            name: "haem-sup".into(), role: "supervisor".into(),
            password_hash: String::new(), departments: vec!["HAEM".into()],
            centre_id: 0, courier_id: 0,
        });
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["GLU".into(), "HB".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        let r_glu = st.record_result("an", &acc, "GLU", "5.0", "mmol/L", "cobas", "ASTM", "").unwrap();
        let r_hb = st.record_result("an", &acc, "HB", "140", "g/L", "sysmex", "ASTM", "").unwrap();
        // Biochem scientist can validate glucose, not haemoglobin.
        assert!(st.validate_result("biochem-sci", "scientist", r_glu).is_ok());
        assert!(st.validate_result("biochem-sci", "scientist", r_hb).is_err());
        // Haematology supervisor can validate haemoglobin.
        assert!(st.validate_result("haem-sup", "supervisor", r_hb).is_ok());
        // Reception never.
        let oid2 = st.add_order("a", p, d, vec!["GLU".into()], "Routine", "").unwrap();
        let acc2 = st.order(oid2).unwrap().accession.clone();
        let r2 = st.record_result("an", &acc2, "GLU", "5.0", "mmol/L", "cobas", "ASTM", "").unwrap();
        assert!(st.validate_result("rec", "reception", r2).is_err());
    }

    #[test]
    fn blood_bank_traceability_and_expiry() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["CROSSMATCH".into()], "Urgent", "").unwrap();
        let unit = st.add_component("sci", "UNIT-001", "Red cells", "O RhD negative", "2999-01-01").unwrap();
        assert!(st.add_component("sci", "UNIT-001", "Red cells", "O", "2999-01-01").is_err());
        // No crossmatch recorded -> cannot issue.
        assert!(st.issue_component("sci", "scientist", unit, p, oid, "", "Ward 4").is_err());
        st.issue_component("sci", "scientist", unit, p, oid, "Compatible", "Ward 4").unwrap();
        assert_eq!(st.full.components[0].status, "Issued");
        assert_eq!(st.full.components[0].patient_id, p);
        // Expired unit cannot be issued.
        let expired = st.add_component("sci", "UNIT-002", "Plasma", "AB", "2020-01-01").unwrap();
        assert!(st.issue_component("sci", "scientist", expired, p, oid, "Compatible", "Ward 4").is_err());
        st.component_action("sci", unit, "transfused").unwrap();
        assert_eq!(st.full.components[0].status, "Transfused");
    }

    #[test]
    fn toxicology_custody_chain() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "M", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["UDS".into()], "Routine", "").unwrap();
        // Workplace custody without identity/consent is refused.
        assert!(st.add_custody("collector", oid, "Workplace", "SEAL-1", false, false, "Witness").is_err());
        let cid = st.add_custody("collector", oid, "Workplace", "SEAL-1", true, true, "Witness").unwrap();
        st.custody_transfer("collector", cid, "Courier", "In transit").unwrap();
        st.custody_transfer("reception", cid, "Toxicology bench", "Received").unwrap();
        let c = &st.full.custody[0];
        assert_eq!(c.events.len(), 3);
        assert_eq!(c.status, "Received");
    }

    #[test]
    fn qualitative_positive_held_for_review() {
        let mut st = State::new_seeded();
        let p = st.add_patient("a", "P", "1990-01-01", "F", "", "", "", "");
        let d = st.add_doctor("a", "D", "1", "", "", "");
        let oid = st.add_order("a", p, d, vec!["HIV".into(), "ABORH".into()], "Routine", "").unwrap();
        let acc = st.order(oid).unwrap().accession.clone();
        let r = st.record_result("an", &acc, "HIV", "Reactive", "", "analyzer", "HL7", "").unwrap();
        let res = st.results.iter().find(|x| x.id == r).unwrap();
        assert_eq!(res.status, ResultStatus::Held);
        let r2 = st.record_result("an", &acc, "ABO", "O RhD positive", "", "analyzer", "ASTM", "").unwrap();
        let res2 = st.results.iter().find(|x| x.id == r2).unwrap();
        assert_eq!(res2.status, ResultStatus::PendingReview);
        assert_eq!(res2.text_value, "O RhD positive");
    }
}
