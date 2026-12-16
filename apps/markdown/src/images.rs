//! Local Markdown image destinations and GPUI's asynchronous image loader.
use std::path::{Path, PathBuf};

use gpui::{
    App, ImageAssetLoader, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Resource, Role, SMOOTH_SVG_SCALE_FACTOR, StatefulInteractiveElement as _, Styled as _, Window,
    div, img, px,
};
use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

pub const FORMATS: &[&str] = &[
    #[cfg(feature = "png")]
    "png",
    #[cfg(feature = "jpeg")]
    "jpg",
    #[cfg(feature = "jpeg")]
    "jpeg",
    #[cfg(feature = "gif")]
    "gif",
    #[cfg(feature = "webp")]
    "webp",
    #[cfg(feature = "svg")]
    "svg",
];

fn supported(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| FORMATS.iter().any(|f| f.eq_ignore_ascii_case(ext)))
}

pub fn resolve(document: Option<&Path>, url: &str) -> Option<PathBuf> {
    let url = url.split(['#', '?']).next()?;
    let decoded = percent_decode_str(url).decode_utf8().ok()?;
    let path = Path::new(decoded.as_ref());
    // Never turn a Markdown destination into a network request or a UNC path.
    let drive = cfg!(windows) && path.is_absolute() && decoded.as_bytes().get(1) == Some(&b':');
    let rest = if drive { decoded.get(2..)? } else { &decoded };
    if rest.contains([':', '\0'])
        || rest.starts_with(['/', '\\']) && rest[1..].starts_with(['/', '\\'])
        || !supported(path)
    {
        return None;
    }
    if path.is_absolute() {
        Some(path.to_owned())
    } else {
        Some(document?.parent()?.join(path))
    }
}

// Keep paths portable when the picture travels with the document. An unsaved
// tab has no base directory, so its destination must stand on its own.
pub fn destination(document: Option<&Path>, file: &Path) -> Option<String> {
    const ESCAPE: &AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'%')
        .add(b'#')
        .add(b'?')
        .add(b'(')
        .add(b')')
        .add(b'<')
        .add(b'>')
        .add(b'&');
    let file = dunce::simplified(file);
    let path = document
        .and_then(Path::parent)
        .and_then(|dir| file.strip_prefix(dunce::simplified(dir)).ok())
        .unwrap_or(file);
    let name = path.to_str()?.replace(std::path::MAIN_SEPARATOR, "/");
    let encoded = utf8_percent_encode(&name, ESCAPE).to_string();
    resolve(document, &encoded).map(|_| encoded)
}

#[derive(IntoElement)]
pub struct Picture {
    pub offset: usize,
    pub path: PathBuf,
    pub alt: String,
    pub zoom: f32,
}

impl RenderOnce for Picture {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let svg = self
            .path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
        let resource = Resource::Path(self.path.into());
        let Some(Ok(data)) = window.use_asset::<ImageAssetLoader>(&resource, cx) else {
            return div().child(self.alt).into_any_element();
        };
        let pixels = data.size(0);
        if pixels.width.0 == 0 || pixels.height.0 == 0 {
            return div().child(self.alt).into_any_element();
        }
        let width = pixels.width.0 as f32;
        let scale = if svg { SMOOTH_SVG_SCALE_FACTOR } else { 1. };
        // Let the containing column constrain the width, including in tables.
        let mut frame = div()
            .id(("md-picture", self.offset))
            .relative()
            .flex_none()
            .w_full()
            .max_w(px(width * self.zoom / scale))
            .child(div().w_full().aspect_ratio(width / pixels.height.0 as f32))
            .child(
                img(data)
                    .id(("md-image", self.offset))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            );
        if !self.alt.is_empty() {
            frame = frame.role(Role::Image).aria_label(self.alt);
        }
        frame.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_enabled_image_destinations() {
        let doc = Some(Path::new("notes/test.md"));
        for (extension, enabled) in [
            ("PNG", cfg!(feature = "png")),
            ("Jpg", cfg!(feature = "jpeg")),
            ("jpeg", cfg!(feature = "jpeg")),
            ("gif", cfg!(feature = "gif")),
            ("webp", cfg!(feature = "webp")),
            ("svg", cfg!(feature = "svg")),
            ("txt", false),
        ] {
            assert_eq!(resolve(doc, &format!("pic.{extension}")).is_some(), enabled);
        }
        for path in [
            "https://example.org/photo.png",
            "//server/photo.png",
            r"\\server\photo.png",
            "data:image/png;base64,foo.png",
            "file:///photo.png",
            "%2f%2fserver/photo.png",
            "%2f%5cserver/photo.png",
            "a%00.png",
        ] {
            assert_eq!(resolve(doc, path), None);
        }
        assert_eq!(resolve(None, "relative.png"), None);
    }

    #[test]
    #[cfg(feature = "png")]
    fn destinations_round_trip_spaces_unicode_and_url_syntax() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("doc.md");
        let path = dir.path().join("photos").join("雨 #5 (50%).PNG");
        let target = destination(Some(&doc), &path).unwrap();
        assert_eq!(target, "photos/%E9%9B%A8%20%235%20%2850%25%29.PNG");
        assert_eq!(
            resolve(Some(&doc), &format!("{target}?v=2#test")).unwrap(),
            path
        );
        assert_eq!(
            resolve(None, &destination(None, &path).unwrap()).unwrap(),
            path
        );
    }
}
