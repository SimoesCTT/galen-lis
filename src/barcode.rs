//! Code 128 (subset B) barcode generation as SVG, for specimen tube labels.
//! Width table is the standard ISO/IEC 15417 pattern table; every symbol
//! except Stop sums to 11 modules, Stop sums to 13 (asserted in tests).

const WIDTHS: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212",
    "221213", "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221",
    "223211", "221132", "221231", "213212", "223112", "312131", "311222", "321122", "321221",
    "312212", "322112", "322211", "212123", "212321", "232121", "111323", "131123", "131321",
    "112313", "132113", "132311", "211313", "231113", "231311", "112133", "112331", "132131",
    "113123", "113321", "133121", "313121", "211331", "231131", "213113", "213311", "213131",
    "311123", "311321", "331121", "312113", "312311", "332111", "314111", "221411", "431111",
    "111224", "111422", "121124", "121421", "141122", "141221", "112214", "112412", "122114",
    "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111", "111242",
    "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311",
    "113141", "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];

const START_B: usize = 104;
const STOP: usize = 106;

/// Symbol values for `text` in subset B: [Start B, data..., checksum, Stop].
/// Characters outside printable ASCII 32..=126 are replaced with '?'.
pub fn code128b_values(text: &str) -> Vec<usize> {
    let mut values = vec![START_B];
    let mut checksum = START_B as u64;
    for (i, ch) in text.chars().enumerate() {
        let code = if (' '..='~').contains(&ch) { ch as usize - 32 } else { '?' as usize - 32 };
        checksum += code as u64 * (i as u64 + 1);
        values.push(code);
    }
    values.push((checksum % 103) as usize);
    values.push(STOP);
    values
}

/// Render an SVG barcode. `module` = width of one module in px.
pub fn code128b_svg(text: &str, module: u32, height: u32) -> String {
    let values = code128b_values(text);
    let modules: u32 = values
        .iter()
        .map(|v| WIDTHS[*v].chars().map(|c| c.to_digit(10).unwrap()).sum::<u32>())
        .sum();
    let quiet = 10 * module;
    let width = modules * module + quiet * 2;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{}\" viewBox=\"0 0 {width} {}\">\
         <rect width=\"{width}\" height=\"{}\" fill=\"white\"/>",
        height + 18,
        height + 18,
        height + 18
    );
    let mut x = quiet;
    for v in &values {
        let mut bar = true;
        for c in WIDTHS[*v].chars() {
            let w = c.to_digit(10).unwrap() * module;
            if bar {
                svg.push_str(&format!(
                    "<rect x=\"{x}\" y=\"0\" width=\"{w}\" height=\"{height}\" fill=\"black\"/>"
                ));
            }
            x += w;
            bar = !bar;
        }
    }
    svg.push_str(&format!(
        "<text x=\"{}\" y=\"{}\" font-family=\"monospace\" font-size=\"13\" text-anchor=\"middle\">{}</text></svg>",
        width / 2,
        height + 15,
        escape_xml(text)
    ));
    svg
}

pub fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn width_table_sums() {
        for (i, w) in WIDTHS.iter().enumerate() {
            let sum: u32 = w.chars().map(|c| c.to_digit(10).unwrap()).sum();
            if i == STOP {
                assert_eq!(sum, 13, "stop");
            } else {
                assert_eq!(sum, 11, "symbol {i}");
            }
        }
    }
    #[test]
    fn checksum_known() {
        // "A" = value 33; checksum = (104 + 33*1) % 103 = 34
        assert_eq!(code128b_values("A"), vec![104, 33, 34, 106]);
        // "GALEN-1": G=39 A=33 L=44 E=37 N=46 -=13 1=17
        // 104+39+66+132+148+230+78+119 = 916; 916%103 = 92
        let v = code128b_values("GALEN-1");
        assert_eq!(v, vec![104, 39, 33, 44, 37, 46, 13, 17, 92, 106]);
    }
    #[test]
    fn svg_renders() {
        let svg = code128b_svg("G260102-0001", 2, 50);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("G260102-0001"));
    }
}
