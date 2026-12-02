use roxmltree::{Document, Node};
use std::{fs, path::Path};

// This app's icons are monochrome strokes in a 24-unit view box. Fail the build if a
// future SVG uses geometry/paint we do not convert, instead of silently dropping it.
const SVG: &str = "http://www.w3.org/2000/svg";
const ANDROID: &str = "http://schemas.android.com/apk/res/android";

fn attributes(node: Node<'_, '_>, names: &[&str]) {
    assert_eq!(
        node.attributes().len(),
        names.len(),
        "unsupported attributes on {}",
        node.tag_name().name()
    );
    for name in names {
        assert!(
            node.attribute(*name).is_some(),
            "missing {name} on {}",
            node.tag_name().name()
        );
    }
}

fn number(node: Node<'_, '_>, key: &str) -> f64 {
    let value: f64 = node
        .attribute(key)
        .unwrap()
        .parse()
        .expect("numerical SVG coordinate");
    assert!(value.is_finite());
    value
}

fn geometry(node: Node<'_, '_>) -> String {
    assert_eq!(node.tag_name().namespace(), Some(SVG));
    assert!(
        !node.children().any(|n| n.is_element()),
        "nested icon geometry"
    );
    match node.tag_name().name() {
        "path" => {
            attributes(node, &["d"]);
            let path = node.attribute("d").unwrap();
            assert!(
                !path.is_empty()
                    && path
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b" .,+-\n\r\t".contains(&b)),
                "unsupported SVG path data"
            );
            path.to_owned()
        }
        "circle" => {
            attributes(node, &["cx", "cy", "r"]);
            let (x, y, r) = (number(node, "cx"), number(node, "cy"), number(node, "r"));
            assert!(r > 0.);
            format!(
                "M{} {y}A{r} {r} 0 1 1 {} {y}A{r} {r} 0 1 1 {} {y}Z",
                x + r,
                x - r,
                x + r
            )
        }
        "rect" => {
            attributes(node, &["x", "y", "width", "height", "rx"]);
            let (x, y, w, h) = (
                number(node, "x"),
                number(node, "y"),
                number(node, "width"),
                number(node, "height"),
            );
            assert!(w > 0. && h > 0.);
            let r = number(node, "rx");
            assert!(r >= 0.);
            // SVG copies rx to ry and clamps them against each axis separately.
            let (rx, ry) = (r.min(w / 2.), r.min(h / 2.));
            let (right, bottom) = (x + w, y + h);
            format!(
                "M{} {y}H{}A{rx} {ry} 0 0 1 {right} {}V{}A{rx} {ry} 0 0 1 {} {bottom}H{}A{rx} {ry} 0 0 1 {x} {}V{}A{rx} {ry} 0 0 1 {} {y}Z",
                x + rx,
                right - rx,
                y + ry,
                bottom - ry,
                right - rx,
                x + rx,
                bottom - ry,
                y + ry,
                x + rx
            )
        }
        tag => panic!("unsupported SVG icon element {tag}"),
    }
}

fn vector(svg: &str) -> String {
    let document = Document::parse(svg).expect("valid icon SVG");
    let root = document.root_element();
    assert_eq!(
        (root.tag_name().namespace(), root.tag_name().name()),
        (Some(SVG), "svg")
    );
    attributes(
        root,
        &[
            "width",
            "height",
            "viewBox",
            "fill",
            "stroke",
            "stroke-width",
            "stroke-linecap",
            "stroke-linejoin",
        ],
    );
    for (name, value) in [
        ("viewBox", "0 0 24 24"),
        ("width", "24"),
        ("height", "24"),
        ("fill", "none"),
        ("stroke", "#000000"),
        ("stroke-linecap", "round"),
        ("stroke-linejoin", "round"),
    ] {
        assert_eq!(root.attribute(name), Some(value), "unsupported icon {name}");
    }
    let width = number(root, "stroke-width");
    assert!(width > 0.);
    let mut out = format!(
        r#"<vector xmlns:android="{ANDROID}" android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24">"#
    );
    assert!(root.children().any(|n| n.is_element()), "empty icon");
    for shape in root.children().filter(|n| n.is_element()) {
        let path = geometry(shape);
        out.push_str(&format!(r##"
  <path android:pathData="{path}" android:strokeColor="#ff000000" android:fillColor="#00000000" android:strokeWidth="{width}" android:strokeLineCap="round" android:strokeLineJoin="round"/>"##));
    }
    out.push_str("\n</vector>\n");
    out
}

/// Return precisely the current resources for the AAR. Deleted/renamed icons cannot
/// leak in from an earlier invocation of Cargo's persistent OUT_DIR.
pub fn generate(source: &Path, out: &Path) -> Vec<String> {
    let drawings = out.join("res/drawable");
    fs::create_dir_all(&drawings).expect("create Android icon resource directory");
    let mut resources = Vec::new();
    for entry in fs::read_dir(source).expect("read canonical icon directory") {
        let file = entry.unwrap().path();
        if file.extension().is_none_or(|ext| ext != "svg") {
            continue;
        }
        let name = file.file_stem().unwrap().to_str().expect("UTF-8 icon name");
        assert!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
            "unsupported icon name {name}"
        );
        let resource = format!("res/drawable/pixeval_icon_{}.xml", name.replace('-', "_"));
        let svg = fs::read_to_string(&file).unwrap();
        fs::write(out.join(&resource), vector(&svg)).unwrap();
        resources.push(resource);
    }
    assert!(!resources.is_empty(), "no Android icon resources");
    resources.sort_unstable();
    resources
}
