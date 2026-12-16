//! The trace: the layers from the bottom up, each a name, a fill and its SVG path data, as compact JSON in a
//! frame `width` by `height`. It is the file comic-spec's renderer reads as a version 1 trace, which names no
//! version.

/// One layer of a trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layer {
    /// Its name: plain letters, digits, `-` and `_`, as the settings check, so it is written as it stands.
    pub name: String,
    /// Its colour, `#RRGGBB`.
    pub fill: String,
    /// Its path data, to be filled even-odd.
    pub d: String,
}

/// The paper's path: the whole frame.
pub fn paper(width: u64, height: u64) -> String {
    format!("M0 0h{width}v{height}h-{width}z")
}

/// The trace's text: one line of JSON with no spaces, and a newline after it.
pub fn document(width: u64, height: u64, layers: &[Layer]) -> String {
    let layers: Vec<String> = layers
        .iter()
        .map(|l| {
            debug_assert!(
                [&l.name, &l.fill, &l.d].iter().all(|text| text
                    .bytes()
                    .all(|b| (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\')),
                "a layer's text needs no escaping"
            );
            format!(
                r#"{{"name":"{}","fill":"{}","d":"{}"}}"#,
                l.name, l.fill, l.d
            )
        })
        .collect();
    format!(
        "{{\"width\":{width},\"height\":{height},\"layers\":[{}]}}\n",
        layers.join(",")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paper_is_the_frame() {
        assert_eq!(paper(1200, 800), "M0 0h1200v800h-1200z");
    }

    #[test]
    fn a_trace_is_compact_json_and_a_newline() {
        let layers = [
            Layer {
                name: "paper".into(),
                fill: "#F7E8D0".into(),
                d: paper(6, 4),
            },
            Layer {
                name: "deep-sea".into(),
                fill: "#1B2A4A".into(),
                d: "M1 1h2v2h-2z".into(),
            },
        ];
        let text = document(6, 4, &layers);
        assert_eq!(
            text,
            concat!(
                r##"{"width":6,"height":4,"layers":[{"name":"paper","fill":"#F7E8D0","d":"M0 0h6v4h-6z"},"##,
                r##"{"name":"deep-sea","fill":"#1B2A4A","d":"M1 1h2v2h-2z"}]}"##,
                "\n"
            )
        );
        // and it is JSON a reader takes
        let read: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(read["layers"][1]["name"], "deep-sea");
    }
}
