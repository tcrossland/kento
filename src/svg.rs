//! A trace as a standalone SVG: each layer a path with its fill, filled even-odd over the ones below it, in a
//! view box of the trace's width and height. The bytes are those comic-spec's `svg` wrote, so the one can stand in
//! for the other.
//!
//! A `Trace` is always in the form `schema/trace.schema.json` defines. `svg_json` reads a trace's JSON as untrusted,
//! to that form, its path data included, as `kento draw` reads it, and refuses it otherwise. In that form a fill is
//! `#` and six capital hex digits and path data holds only `M`, `c`, `l`, `h`, `v`, `z`, digits, `.`, `-` and
//! spaces, so neither needs escaping; names are not written. Nothing is drawn, so no work limit applies beyond
//! `draw::MOST_TRACE_FILE`, which bounds the file.

use crate::error::Error;
use crate::trace::Trace;

/// The trace whose JSON is `text` as an SVG document, ending in a newline: [`svg`] of [`Trace::from_json`].
///
/// # Errors
///
/// `Error::Trace` if the trace can't be read or isn't in form.
pub fn svg_json(text: &[u8]) -> Result<String, Error> {
    Ok(svg(&Trace::from_json(text)?))
}

/// The trace as an SVG document, ending in a newline.
pub fn svg(trace: &Trace) -> String {
    let around: usize = trace.layers.iter().map(|l| l.d.len() + 64).sum();
    let mut out = String::with_capacity(around + 128);
    out += &format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">"#,
        trace.width, trace.height
    );
    for layer in &trace.layers {
        out += r#"<path d=""#;
        out += &layer.d;
        out += r#"" fill=""#;
        out += &layer.fill;
        out += r#"" fill-rule="evenodd"/>"#;
    }
    out += "</svg>\n";
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trace_is_written_a_path_a_layer_in_order() {
        let text = r##"{"width":4,"height":3,"layers":[
            {"name":"paper","fill":"#FFFFFF","d":"M0 0h4v3h-4z"},
            {"name":"ink","fill":"#1B2A4A","d":"M1 1l1 0 .5 1-1.5-1zM0 0c1 0 1 1 0 1z"}]}"##;
        assert_eq!(
            svg_json(text.as_bytes()).unwrap(),
            concat!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 3">"#,
                r##"<path d="M0 0h4v3h-4z" fill="#FFFFFF" fill-rule="evenodd"/>"##,
                r##"<path d="M1 1l1 0 .5 1-1.5-1zM0 0c1 0 1 1 0 1z" fill="#1B2A4A" fill-rule="evenodd"/>"##,
                "</svg>\n"
            )
        );
    }

    #[test]
    fn nothing_that_needs_escaping_gets_through() {
        // each byte XML would need escaped, or that ends an attribute, in a name, a fill and path data
        for bad in ['"', '<', '>', '&', '\''] {
            for (name, fill, d) in [
                (
                    format!("a{bad}"),
                    "#000000".to_string(),
                    "M0 0h1z".to_string(),
                ),
                ("a".into(), format!("#00000{bad}"), "M0 0h1z".into()),
                ("a".into(), "#000000".into(), format!("M0 0h1{bad}z")),
            ] {
                let text = serde_json::json!({
                    "width": 4, "height": 4,
                    "layers": [{"name": name, "fill": fill, "d": d}],
                });
                let refused = svg_json(text.to_string().as_bytes());
                assert!(refused.is_err(), "{bad:?} in {name} {fill} {d}");
            }
        }
    }
}
