#!/usr/bin/env python3
"""Generate `crates/fluent-tokens/src/generated.rs` from the vendored Fluent 2 token dump.

Run from anywhere:

    python3 -I tools/fluent-tokens-gen/generate.py

Inputs (both next to this script, both vendored so regeneration needs no network):

* `fluent-tokens.json`   - resolved theme objects, dumped by `dump-tokens.mjs`.
* `brand-slots.json`     - which colour roles derive from which brand ramp slot,
                           discovered empirically by `dump-brand-slots.mjs`.

The script fails loudly on anything it cannot parse or on a field-name collision;
it never guesses a value.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
TOKENS_JSON = HERE / "fluent-tokens.json"
BRAND_JSON = HERE / "brand-slots.json"
OUT = REPO / "crates" / "fluent-tokens" / "src" / "generated.rs"

UPSTREAM_PACKAGE = "@fluentui/tokens"
UPSTREAM_VERSION = "1.0.0-alpha.25"

# Theme key in the dump -> constructor name on the theme-dependent structs.
THEMES = [
    ("webLight", "web_light", "Fluent 2 web light theme"),
    ("webDark", "web_dark", "Fluent 2 web dark theme"),
    ("teamsHighContrast", "teams_high_contrast", "Teams high contrast theme"),
]

# Brand appearance in `brand-slots.json` -> `Appearance` variant.
APPEARANCES = [
    ("light", "Light"),
    ("dark", "Dark"),
    ("highContrast", "HighContrast"),
]

BRAND_SLOTS = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160]


class TokenError(Exception):
    """A token value or name the generator refuses to guess at."""


def fail(message: str) -> None:
    raise TokenError(message)


# ---------------------------------------------------------------------------
# Naming
# ---------------------------------------------------------------------------


def snake(name: str) -> str:
    """CamelCase -> snake_case, with each run of digits as its own segment.

    `NeutralBackground1Hover` -> `neutral_background_1_hover`,
    `fontSizeBase300` -> `font_size_base_300` (digit runs stay whole).
    """
    s = re.sub(r"(?<=[a-z0-9])([A-Z])", r"_\1", name)
    s = re.sub(r"(?<=[A-Z])([A-Z][a-z])", r"_\1", s)
    s = re.sub(r"(?<=[A-Za-z])(\d)", r"_\1", s)
    s = re.sub(r"(?<=\d)([A-Za-z])", r"_\1", s)
    return s.lower()


def color_field(token: str) -> str:
    """`colorNeutralBackground1Hover` -> `neutral_background_1_hover`."""
    if not token.startswith("color"):
        fail(f"colour token {token!r} does not start with `color`")
    return snake(token[len("color") :])


# Scales whose Rust field names are fixed by the crate's public API rather than
# derived mechanically: the Fluent size/radius/spacing ladders spell their steps
# in ways (`2XLarge`, `SNudge`, `XXXL`) that no single rule renders idiomatically.
# Each map is checked against the upstream token set, so a renamed or added
# upstream token is an error rather than a silent omission.
BORDER_RADIUS = {
    "borderRadiusNone": ("none", "No rounding: a square corner."),
    "borderRadiusSmall": ("small", "2px. Badges, small indicators."),
    "borderRadiusMedium": ("medium", "4px. The default control corner: buttons, inputs, menu items."),
    "borderRadiusLarge": ("large", "6px. Cards and surfaces that sit on a background."),
    "borderRadiusXLarge": ("xlarge", "8px. Dialogs and popovers."),
    "borderRadius2XLarge": ("xxlarge", "12px."),
    "borderRadius3XLarge": ("xxxlarge", "16px."),
    "borderRadius4XLarge": ("x4large", "24px."),
    "borderRadius5XLarge": ("x5large", "32px."),
    "borderRadius6XLarge": ("x6large", "40px."),
    "borderRadiusCircular": (
        "circular",
        "A radius larger than any control, so corners read as semicircles (pills, avatars).",
    ),
}

FONT_SIZE = {
    "fontSizeBase100": ("base_100", "10px. The smallest legible step; annotations only."),
    "fontSizeBase200": ("base_200", "12px. Captions and secondary labels."),
    "fontSizeBase300": ("base_300", "14px. Body text, and the size most controls use."),
    "fontSizeBase400": ("base_400", "16px. Emphasised body text."),
    "fontSizeBase500": ("base_500", "20px. Subtitles."),
    "fontSizeBase600": ("base_600", "24px. Section titles."),
    "fontSizeHero700": ("hero_700", "28px."),
    "fontSizeHero800": ("hero_800", "32px."),
    "fontSizeHero900": ("hero_900", "40px. Large page titles."),
    "fontSizeHero1000": ("hero_1000", "68px. Display text."),
}

LINE_HEIGHT = {
    "lineHeight" + key[len("fontSize") :]: (field, doc)
    for key, (field, doc) in {
        "fontSizeBase100": ("base_100", "14px. Pairs with [`FontSizeTokens::base_100`]."),
        "fontSizeBase200": ("base_200", "16px. Pairs with [`FontSizeTokens::base_200`]."),
        "fontSizeBase300": ("base_300", "20px. Pairs with [`FontSizeTokens::base_300`]."),
        "fontSizeBase400": ("base_400", "22px. Pairs with [`FontSizeTokens::base_400`]."),
        "fontSizeBase500": ("base_500", "28px. Pairs with [`FontSizeTokens::base_500`]."),
        "fontSizeBase600": ("base_600", "32px. Pairs with [`FontSizeTokens::base_600`]."),
        "fontSizeHero700": ("hero_700", "36px. Pairs with [`FontSizeTokens::hero_700`]."),
        "fontSizeHero800": ("hero_800", "40px. Pairs with [`FontSizeTokens::hero_800`]."),
        "fontSizeHero900": ("hero_900", "52px. Pairs with [`FontSizeTokens::hero_900`]."),
        "fontSizeHero1000": ("hero_1000", "92px. Pairs with [`FontSizeTokens::hero_1000`]."),
    }.items()
}

FONT_WEIGHT = {
    "fontWeightRegular": ("regular", "Body text."),
    "fontWeightMedium": ("medium", "Slight emphasis, used by some Teams surfaces."),
    "fontWeightSemibold": ("semibold", "The Fluent emphasis weight: titles, strong body text."),
    "fontWeightBold": ("bold", "Reserved for the strongest emphasis."),
}

STROKE_WIDTH = {
    "strokeWidthThin": ("thin", "1px. Resting control borders and dividers."),
    "strokeWidthThick": ("thick", "2px. Focus and selection indicators."),
    "strokeWidthThicker": ("thicker", "3px."),
    "strokeWidthThickest": ("thickest", "4px."),
}

SPACING_STEPS = {
    "None": ("none", "No gap."),
    "XXS": ("xxs", "2px."),
    "XS": ("xs", "4px."),
    "SNudge": ("s_nudge", "6px. A half step below `s`, for optical alignment."),
    "S": ("s", "8px."),
    "MNudge": ("m_nudge", "10px. A half step below `m`, for optical alignment."),
    "M": ("m", "12px. The default gap inside a control."),
    "L": ("l", "16px. The default gap between controls."),
    "XL": ("xl", "20px."),
    "XXL": ("xxl", "24px."),
    "XXXL": ("xxxl", "32px."),
}

DURATION = {
    "durationUltraFast": ("ultra_fast", "50ms. Hover and press feedback that must feel instant."),
    "durationFaster": ("faster", "100ms."),
    "durationFast": ("fast", "150ms. Small state changes on a control."),
    "durationNormal": ("normal", "200ms. The default transition."),
    "durationGentle": ("gentle", "250ms."),
    "durationSlow": ("slow", "300ms. Surfaces entering or leaving."),
    "durationSlower": ("slower", "400ms."),
    "durationUltraSlow": ("ultra_slow", "500ms. Full-screen or multi-step motion."),
}

CURVE = {
    "curveAccelerateMax": ("accelerate_max", "Strongest ease-in; elements leaving the screen."),
    "curveAccelerateMid": ("accelerate_mid", "Ease-in."),
    "curveAccelerateMin": ("accelerate_min", "Gentlest ease-in."),
    "curveDecelerateMax": ("decelerate_max", "Strongest ease-out; elements entering the screen."),
    "curveDecelerateMid": ("decelerate_mid", "Ease-out."),
    "curveDecelerateMin": ("decelerate_min", "Gentlest ease-out."),
    "curveEasyEaseMax": ("easy_ease_max", "Strong ease-in-out."),
    "curveEasyEase": ("easy_ease", "The default ease-in-out, for changes that stay on screen."),
    "curveLinear": ("linear", "No easing."),
}

SHADOW = {
    "shadow2": ("shadow_2", "Elevation 2: a control resting just above the surface."),
    "shadow4": ("shadow_4", "Elevation 4: cards, raised list items."),
    "shadow8": ("shadow_8", "Elevation 8: menus and popovers."),
    "shadow16": ("shadow_16", "Elevation 16: dialogs and panels."),
    "shadow28": ("shadow_28", "Elevation 28: modal dialogs."),
    "shadow64": ("shadow_64", "Elevation 64: the top of the stack, such as a teaching callout."),
}
SHADOW.update(
    {
        key + "Brand": (field + "_brand", doc.split(":")[0] + ", brand tinted: used behind brand-coloured surfaces.")
        for key, (field, doc) in list(SHADOW.items())
    }
)

TYPOGRAPHY_DOCS = {
    "body_1": "Body text, and the ramp step most interface text uses.",
    "body_1_strong": "Body text with semibold emphasis.",
    "body_1_stronger": "Body text with bold emphasis.",
    "body_2": "Larger body text, for primary reading surfaces.",
    "caption_1": "Secondary text: hints, metadata, column headers.",
    "caption_1_strong": "Secondary text with semibold emphasis.",
    "caption_1_stronger": "Secondary text with bold emphasis.",
    "caption_2": "The smallest step: dense annotations.",
    "caption_2_strong": "The smallest step with semibold emphasis.",
    "subtitle_1": "A subtitle above a group of content.",
    "subtitle_2": "A smaller subtitle, such as a card heading.",
    "subtitle_2_stronger": "A smaller subtitle with bold emphasis.",
    "title_1": "A page or panel title.",
    "title_2": "A section title.",
    "title_3": "A subsection title.",
    "large_title": "A prominent page title.",
    "display": "Display text, for a single focal statement.",
}


# ---------------------------------------------------------------------------
# Value parsing
# ---------------------------------------------------------------------------


def split_top_level(text: str, separator: str) -> list[str]:
    """Split on `separator`, ignoring separators nested inside parentheses."""
    parts: list[str] = []
    depth = 0
    current = ""
    for char in text:
        if char == "(":
            depth += 1
        elif char == ")":
            depth -= 1
        if char == separator and depth == 0:
            parts.append(current)
            current = ""
        else:
            current += char
    parts.append(current)
    return [part.strip() for part in parts if part.strip()]


def parse_color(value: object, token: str, theme: dict[str, object]) -> int:
    """Normalise a CSS colour to `0xRRGGBBAA`.

    Alpha is quantised to 8 bits, matching the `u32` that `gpui_kit::rgba` takes;
    `rgba(..., 0.4)` therefore becomes `0x66` rather than exactly 40%.
    """
    if not isinstance(value, str):
        fail(f"{token}: expected a colour string, found {value!r}")
    # Matched case-insensitively, but never lowercased: a nested
    # `var(--someToken)` reference has to keep its camelCase spelling.
    text = value.strip()

    if text.lower() == "transparent":
        return 0x00000000

    match = re.fullmatch(r"#([0-9a-fA-F]{3})", text)
    if match:
        r, g, b = (int(char * 2, 16) for char in match.group(1))
        return (r << 24) | (g << 16) | (b << 8) | 0xFF

    match = re.fullmatch(r"#([0-9a-fA-F]{6})([0-9a-fA-F]{2})?", text)
    if match:
        rgb = int(match.group(1), 16)
        alpha = 0xFF if match.group(2) is None else int(match.group(2), 16)
        return (rgb << 8) | alpha

    match = re.fullmatch(r"rgba?\((.*)\)", text, re.IGNORECASE)
    if match:
        args = split_top_level(match.group(1), ",")
        if len(args) == 2 and args[0].lower().startswith("var("):
            # `rgba(var(--someToken), 0.5)`: a brand or neutral token reused at a
            # different opacity. Resolve the reference in the same theme.
            base = parse_color(resolve_var(args[0], theme, token), token, theme)
            return (base & 0xFFFFFF00) | alpha_byte(args[1], token)
        if len(args) in (3, 4):
            channels = []
            for arg in args[:3]:
                if not re.fullmatch(r"\d{1,3}", arg):
                    fail(f"{token}: unsupported colour channel {arg!r} in {value!r}")
                channel = int(arg)
                if channel > 255:
                    fail(f"{token}: colour channel {channel} out of range in {value!r}")
                channels.append(channel)
            alpha = 0xFF if len(args) == 3 else alpha_byte(args[3], token)
            return (channels[0] << 24) | (channels[1] << 16) | (channels[2] << 8) | alpha

    fail(f"{token}: cannot parse colour {value!r}")
    raise AssertionError("unreachable")


def alpha_byte(text: str, token: str) -> int:
    try:
        alpha = float(text)
    except ValueError:
        fail(f"{token}: cannot parse alpha {text!r}")
    if not 0.0 <= alpha <= 1.0:
        fail(f"{token}: alpha {alpha} out of range")
    return round(alpha * 255)


def resolve_var(text: str, theme: dict[str, object], token: str) -> object:
    match = re.fullmatch(r"var\(--([A-Za-z0-9]+)\)", text.strip())
    if not match:
        fail(f"{token}: cannot parse variable reference {text!r}")
    name = match.group(1)
    if name not in theme:
        fail(f"{token}: variable reference --{name} is not a token in this theme")
    return theme[name]


def parse_px(value: object, token: str) -> float:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        fail(f"{token}: expected a CSS length string, found the bare number {value!r}")
    if not isinstance(value, str):
        fail(f"{token}: expected a CSS length, found {value!r}")
    text = value.strip()
    if text == "0":
        return 0.0
    match = re.fullmatch(r"(-?\d+(?:\.\d+)?)px", text)
    if not match:
        fail(f"{token}: cannot parse length {value!r}")
    return float(match.group(1))


def parse_ms(value: object, token: str) -> int:
    if not isinstance(value, str):
        fail(f"{token}: expected a CSS duration, found {value!r}")
    match = re.fullmatch(r"(\d+)ms", value.strip())
    if not match:
        fail(f"{token}: cannot parse duration {value!r}")
    return int(match.group(1))


def parse_weight(value: object, token: str) -> int:
    if not isinstance(value, int) or isinstance(value, bool):
        fail(f"{token}: expected a numeric font weight, found {value!r}")
    if not 1 <= value <= 1000:
        fail(f"{token}: font weight {value} out of range")
    return value


def parse_bezier(value: object, token: str) -> tuple[float, float, float, float]:
    if not isinstance(value, str):
        fail(f"{token}: expected a cubic-bezier string, found {value!r}")
    match = re.fullmatch(r"cubic-bezier\((.*)\)", value.strip())
    if not match:
        fail(f"{token}: cannot parse curve {value!r}")
    args = split_top_level(match.group(1), ",")
    if len(args) != 4:
        fail(f"{token}: cubic-bezier needs 4 arguments, found {len(args)} in {value!r}")
    try:
        x1, y1, x2, y2 = (float(arg) for arg in args)
    except ValueError:
        fail(f"{token}: cannot parse curve arguments in {value!r}")
    return x1, y1, x2, y2


def parse_shadow(value: object, token: str, theme: dict[str, object]) -> list[dict[str, object]]:
    """Parse a CSS `box-shadow` list into layers, outermost first."""
    if not isinstance(value, str):
        fail(f"{token}: expected a CSS shadow list, found {value!r}")
    layers = []
    for layer in split_top_level(value, ","):
        parts = split_top_level(layer, " ")
        lengths: list[float] = []
        color: str | None = None
        for part in parts:
            if color is not None:
                fail(f"{token}: unexpected trailing {part!r} in shadow layer {layer!r}")
            if part == "0" or part.endswith("px"):
                lengths.append(parse_px(part, token))
            else:
                color = part
        if color is None:
            fail(f"{token}: shadow layer {layer!r} has no colour")
        if not 2 <= len(lengths) <= 4:
            fail(f"{token}: shadow layer {layer!r} has {len(lengths)} lengths, expected 2 to 4")
        lengths += [0.0] * (4 - len(lengths))
        layers.append(
            {
                "x": lengths[0],
                "y": lengths[1],
                "blur": lengths[2],
                "spread": lengths[3],
                "color": parse_color(color, token, theme),
            }
        )
    return layers


# ---------------------------------------------------------------------------
# Rust literal helpers
# ---------------------------------------------------------------------------


def f32(value: float) -> str:
    if value == int(value):
        return f"{int(value)}."
    text = repr(round(value, 6))
    return text.rstrip("0") if "." in text else text


def px(value: float) -> str:
    return f"px({f32(value)})"


def px_text(value: float) -> str:
    """The same length, written for prose rather than as a Rust literal."""
    return str(int(value)) if value == int(value) else str(round(value, 6))


def hsla(rgba: int) -> str:
    return f"rgba(0x{rgba:08x}).into()"


# ---------------------------------------------------------------------------
# Emission
# ---------------------------------------------------------------------------


def scale_struct(
    out: list[str],
    name: str,
    doc: list[str],
    rust_type: str,
    fields: list[tuple[str, str, str]],
    constructor_doc: str,
) -> None:
    """Emit a theme-independent scale: struct, `new`, and `Default`."""
    out += doc
    out.append("#[derive(Debug, Clone, Copy, PartialEq)]")
    out.append("#[non_exhaustive]")
    out.append(f"pub struct {name} {{")
    for field, field_doc, _ in fields:
        out.append(f"    /// {field_doc}")
        out.append(f"    pub {field}: {rust_type},")
    out.append("}")
    out.append("")
    out.append(f"impl {name} {{")
    out.append(f"    /// {constructor_doc}")
    out.append("    pub fn new() -> Self {")
    out.append("        Self {")
    for field, _, value in fields:
        out.append(f"            {field}: {value},")
    out.append("        }")
    out.append("    }")
    if name in ("FontSizeTokens", "LineHeightTokens"):
        out += [
            "",
            "    /// Multiply every step by a text scale factor.",
            "    /// Pass a finite, positive multiplier (1.0 keeps the current sizes).",
            "    #[must_use]",
            "    pub fn scaled(mut self, factor: f32) -> Self {",
        ]
        for field, _, _ in fields:
            out.append(f"        self.{field} *= factor;")
        out += ["        self", "    }"]
    out.append("}")
    out.append("")
    out.append(f"impl Default for {name} {{")
    out.append("    fn default() -> Self {")
    out.append("        Self::new()")
    out.append("    }")
    out.append("}")
    out.append("")


def check_token_set(label: str, mapping: dict, available: set[str], prefix: str) -> None:
    """Refuse to emit a scale whose upstream token family has changed shape."""
    expected = {token for token in available if token.startswith(prefix)}
    if set(mapping) != expected:
        missing = sorted(expected - set(mapping))
        unknown = sorted(set(mapping) - expected)
        fail(
            f"{label}: upstream token set changed. "
            f"Not mapped: {missing}. Mapped but absent upstream: {unknown}."
        )


def main() -> int:
    data = json.loads(TOKENS_JSON.read_text())
    brand = json.loads(BRAND_JSON.read_text())

    themes = {key: data["themes"][key] for key, _, _ in THEMES}
    light = themes["webLight"]
    token_names = set(light)
    for key, theme in themes.items():
        if set(theme) != token_names:
            fail(f"theme {key} does not carry the same token set as webLight")

    if brand["upstream"]["version"] != UPSTREAM_VERSION:
        fail(
            f"brand-slots.json was dumped from {brand['upstream']['version']}, "
            f"this script expects {UPSTREAM_VERSION}"
        )

    # Field names for the 366 colour roles, derived mechanically and checked for
    # collisions before anything is written.
    color_tokens = sorted(token for token in token_names if token.startswith("color"))
    fields: dict[str, str] = {}
    for token in color_tokens:
        field = color_field(token)
        if field in fields:
            fail(f"field name collision: {token!r} and {fields[field]!r} both map to {field!r}")
        fields[field] = token

    # Fixed scales: every upstream token in each family must be accounted for.
    check_token_set("BorderRadiusTokens", BORDER_RADIUS, token_names, "borderRadius")
    check_token_set("FontSizeTokens", FONT_SIZE, token_names, "fontSize")
    check_token_set("LineHeightTokens", LINE_HEIGHT, token_names, "lineHeight")
    check_token_set("FontWeightTokens", FONT_WEIGHT, token_names, "fontWeight")
    check_token_set("StrokeWidthTokens", STROKE_WIDTH, token_names, "strokeWidth")
    check_token_set("DurationTokens", DURATION, token_names, "duration")
    check_token_set("CurveTokens", CURVE, token_names, "curve")
    check_token_set("ShadowTokens", SHADOW, token_names, "shadow")
    spacing = {
        f"spacing{axis}{step}": (field, doc)
        for axis in ("Horizontal", "Vertical")
        for step, (field, doc) in SPACING_STEPS.items()
    }
    check_token_set("SpacingTokens", spacing, token_names, "spacing")

    out: list[str] = []
    out.append("// @generated - do not hand-edit.")
    out.append("//")
    out.append(f"// Generated by `tools/fluent-tokens-gen/generate.py` from {UPSTREAM_PACKAGE}")
    out.append(f"// {UPSTREAM_VERSION}, the token source for Fluent UI React v9, via the vendored")
    out.append("// `tools/fluent-tokens-gen/fluent-tokens.json` and `brand-slots.json` dumps.")
    out.append("//")
    out.append("// Edit the generator or refresh the dumps and re-run it; see")
    out.append("// `tools/fluent-tokens-gen/README.md`. Hand edits are lost on the next run.")
    out.append("")
    out.append("use std::iter::FusedIterator;")
    out.append("use std::time::Duration;")
    out.append("")
    out.append("use gpui_kit::{BoxShadow, FontWeight, Hsla, Pixels, point, px, rgba};")
    out.append("")

    emit_cubic_bezier(out)
    emit_colors(out, fields, themes, brand)
    emit_brand(out, fields, themes, brand)
    emit_shadows(out, themes)
    emit_scales(out, light)
    emit_typography(out, data, themes)

    OUT.write_text("\n".join(out).rstrip("\n") + "\n")
    print(f"wrote {OUT.relative_to(REPO)}: {len(out)} lines, {len(fields)} colour roles")
    return 0


def emit_cubic_bezier(out: list[str]) -> None:
    out += [
        "/// A CSS `cubic-bezier` easing curve, as the Fluent 2 motion tokens define it.",
        "///",
        "/// The two control points are given in the unit square: `(x1, y1)` leaves the",
        "/// start and `(x2, y2)` arrives at the end. GPUI's animations take an easing",
        "/// function rather than a curve, so a consumer turns this into one.",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct CubicBezier {",
        "    /// Horizontal coordinate of the first control point.",
        "    pub x1: f32,",
        "    /// Vertical coordinate of the first control point.",
        "    pub y1: f32,",
        "    /// Horizontal coordinate of the second control point.",
        "    pub x2: f32,",
        "    /// Vertical coordinate of the second control point.",
        "    pub y2: f32,",
        "}",
        "",
        "impl CubicBezier {",
        "    /// A curve through the two control points `(x1, y1)` and `(x2, y2)`.",
        "    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {",
        "        Self { x1, y1, x2, y2 }",
        "    }",
        "}",
        "",
    ]


def color_doc(token: str, light_value: object, slots: dict) -> list[str]:
    doc = [f"/// Upstream `{token}`; web light `{light_value}`."]
    derived = {
        appearance: slots[appearance]["derived"][token]["slot"]
        for appearance, _ in APPEARANCES
        if token in slots[appearance]["derived"]
    }
    if derived:
        where = ", ".join(f"{appearance} slot {slot}" for appearance, slot in derived.items())
        doc.append("///")
        doc.append(f"/// Brand derived: {where}. See [`ColorTokens::apply_brand`].")
    return doc


def emit_colors(out: list[str], fields: dict[str, str], themes: dict, brand: dict) -> None:
    slots = brand["appearances"]
    # Store the palettes in struct field order, but enumerate roles in upstream order.
    ordered = sorted(fields.items())
    by_token = {token: field for field, token in ordered}
    roles = [token for token in themes["webLight"] if token in by_token]
    out += [
        "/// Every Fluent 2 colour role, as raw values for one theme.",
        "///",
        "/// The field names are the upstream token names with the `color` prefix",
        "/// dropped, so `colorNeutralBackground1Hover` is `neutral_background_1_hover`.",
        "/// Roles are *raw*: nothing here says which role a control should use. That",
        "/// mapping lives in `fluent-theme`.",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct ColorTokens {",
    ]
    for field, token in ordered:
        out += ["    " + line for line in color_doc(token, themes["webLight"][token], slots)]
        out.append(f"    pub {field}: Hsla,")
    out.append("}")
    out.append("")
    out.append("// RGBA tables follow the fields above. Convert each palette in one shared loop.")
    for theme_key, ctor, _ in THEMES:
        out.append(f"const {ctor.upper()}_RGBA: [u32; ColorTokens::ROLE_COUNT] = [")
        for _, token in ordered:
            value = parse_color(themes[theme_key][token], token, themes[theme_key])
            out.append(f"    0x{value:08x},")
        out += ["];", ""]

    out += [
        "impl ColorTokens {",
        "    #[inline(never)]",
        "    fn from_rgba(values: &[u32; Self::ROLE_COUNT]) -> Self {",
        "        Self::from_colors(std::array::from_fn(|i| rgba(values[i]).into()))",
        "    }",
        "",
        "    /// Map the Teams palette's packed `0xRRGGBBAA` values to application colours.",
        "    pub fn map_high_contrast(map: impl Fn(u32) -> Hsla) -> Self {",
        "        Self::from_colors(TEAMS_HIGH_CONTRAST_RGBA.map(map))",
        "    }",
        "",
        "    #[inline(never)]",
        "    fn from_colors(colors: [Hsla; Self::ROLE_COUNT]) -> Self {",
        "        Self {",
    ]
    for i, (field, _) in enumerate(ordered):
        out.append(f"            {field}: colors[{i}],")
    out += ["        }", "    }", ""]
    for _, ctor, label in THEMES:
        out.append(f"    /// The {label} palette.")
        out.append(f"    pub fn {ctor}() -> Self {{")
        out.append(f"        Self::from_rgba(&{ctor.upper()}_RGBA)")
        out += ["    }", ""]
    out += [
        "    // How many colour roles a palette holds.",
        f"    const ROLE_COUNT: usize = {len(fields)};",
        "",
        "    #[inline(never)]",
        "    fn role_value(&self, index: usize) -> Hsla {",
        "        match index {",
    ]
    out.extend(
        f"            {i} => self.{by_token[token]}," for i, token in enumerate(roles)
    )
    out += [
        '            _ => unreachable!("role index out of bounds"),',
        "        }",
        "    }",
        "",
        "    /// Every role's value in this palette, with its upstream token name, in the",
        "    /// order the upstream theme declares them, which keeps a role next to its",
        "    /// hover, pressed and selected variants.",
        "    ///",
        "    /// This is the one way to walk the palette: the fields are the way to read",
        "    /// a role. It exists for tooling that shows or checks every role, such as a",
        "    /// token gallery.",
        "    pub fn roles(",
        "        &self,",
        "    ) -> impl ExactSizeIterator<Item = (&'static str, Hsla)> + DoubleEndedIterator + FusedIterator + '_",
        "    {",
        "        // Preserve upstream order while reading the caller's current field values.",
        "        const NAMES: [&str; ColorTokens::ROLE_COUNT] = [",
    ]
    out.extend(f'            "{token}",' for token in roles)
    out += [
        "        ];",
        "        (0..Self::ROLE_COUNT).map(|i| (NAMES[i], self.role_value(i)))",
        "    }",
    ]
    out.append("}")
    out.append("")
    out += [
        "impl Default for ColorTokens {",
        "    fn default() -> Self {",
        "        Self::web_light()",
        "    }",
        "}",
        "",
    ]


def emit_brand(out: list[str], fields: dict[str, str], themes: dict, brand: dict) -> None:
    ramp = brand["brandRamps"]["web"]
    by_field = {token: field for field, token in fields.items()}

    out += [
        "/// A 16 step brand colour ramp, the input Fluent 2 derives its brand roles from.",
        "///",
        "/// Slot 10 is the darkest step and slot 160 the lightest, matching the upstream",
        "/// `brandColors` keys. Swap a ramp into a palette with",
        "/// [`ColorTokens::apply_brand`].",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct BrandRamp {",
    ]
    for slot in BRAND_SLOTS:
        out.append(f"    /// Brand ramp step {slot}.")
        out.append(f"    pub slot_{slot}: Hsla,")
    out.append("}")
    out.append("")
    out += [
        "impl BrandRamp {",
        "    /// Microsoft's communication blue, the ramp the Fluent 2 web themes ship with.",
        "    pub fn web() -> Self {",
        "        Self {",
    ]
    for slot in BRAND_SLOTS:
        value = parse_color(ramp[str(slot)], f"brandWeb[{slot}]", {})
        out.append(f"            slot_{slot}: {hsla(value)},")
    out += ["        }", "    }", "}", ""]
    out += [
        "impl Default for BrandRamp {",
        "    fn default() -> Self {",
        "        Self::web()",
        "    }",
        "}",
        "",
    ]

    out += [
        "/// Which Fluent 2 derivation rules a palette was built with.",
        "///",
        "/// Light and dark read different steps of the brand ramp for the same role.",
        "/// High contrast reads none of it: that palette comes from the operating",
        "/// system's high contrast colours, so re-deriving it is a no-op.",
        "#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]",
        "#[non_exhaustive]",
        "pub enum Appearance {",
        "    /// The light derivation rules, as in [`ColorTokens::web_light`].",
        "    #[default]",
        "    Light,",
        "    /// The dark derivation rules, as in [`ColorTokens::web_dark`].",
        "    Dark,",
        "    /// The high contrast rules, as in [`ColorTokens::teams_high_contrast`].",
        "    HighContrast,",
        "}",
        "",
    ]

    counts = {name: len(slots["derived"]) for name, slots in brand["appearances"].items()}
    out += [
        "impl ColorTokens {",
        "    /// Re-derives every brand-derived colour role from `ramp`, leaving neutral",
        "    /// roles untouched.",
        "    ///",
        f"    /// `appearance` selects the derivation rules: {counts['light']} roles for light,",
        f"    /// {counts['dark']} for dark, {counts['highContrast']} for high contrast. Pass the palette's actual",
        "    /// appearance, especially for high contrast where branding must do nothing.",
        "    /// The role to slot mapping was recovered from the upstream theme factories",
        "    /// by rebuilding each theme with a sentinel ramp; see",
        "    /// `tools/fluent-tokens-gen/dump-brand-slots.mjs`. Applying",
        "    /// [`BrandRamp::web`] to a palette built by [`ColorTokens::web_light`] or",
        "    /// [`ColorTokens::web_dark`] leaves it unchanged.",
        "    pub fn apply_brand(&mut self, ramp: &BrandRamp, appearance: Appearance) {",
        "        match appearance {",
    ]
    for appearance, variant in APPEARANCES:
        derived = brand["appearances"][appearance]["derived"]
        if not derived:
            out.append(f"            // The high contrast palette is fixed by the system; nothing to re-derive.")
            out.append(f"            Appearance::{variant} => {{}}")
            continue
        out.append(f"            Appearance::{variant} => {{")
        for token in sorted(derived):
            if token not in by_field:
                fail(f"brand-derived token {token!r} is not a colour token in the theme dump")
            field = by_field[token]
            slot = derived[token]["slot"]
            alpha = derived[token]["alpha"]
            source = f"ramp.slot_{slot}"
            if abs(alpha - 1.0) > 1e-6:
                # A role that applies transparency to the brand colour; keep it.
                source = f"{source}.alpha({f32(alpha)})"
            out.append(f"                self.{field} = {source};")
            # Round-trip check: the shipped palette must equal the shipped ramp.
            theme_key = {"light": "webLight", "dark": "webDark"}[appearance]
            expected = parse_color(themes[theme_key][token], token, themes[theme_key])
            ramp_value = parse_color(ramp[str(slot)], f"brandWeb[{slot}]", {})
            want = (ramp_value & 0xFFFFFF00) | round(alpha * 255)
            if expected != want:
                fail(
                    f"{token} in {appearance}: palette has 0x{expected:08x} but brand slot "
                    f"{slot} at alpha {alpha} gives 0x{want:08x}"
                )
        out.append("            }")
    out += ["        }", "    }", "}", ""]


def emit_shadows(out: list[str], themes: dict) -> None:
    out += [
        "/// The Fluent 2 elevation shadows, as GPUI box shadow lists.",
        "///",
        "/// Each elevation is two layers: a tight ambient shadow and an offset key",
        "/// shadow, outermost first, with spread 0 and `inset` false.",
        "///",
        "/// A `blur_radius` here is half the blur Fluent's CSS states. CSS gives a",
        "/// shadow's blur as twice the standard deviation of its Gaussian; GPUI's",
        "/// renderers take `blur_radius` as the standard deviation itself (gpui-pre",
        "/// 0.3.16 `src/window.rs:5309` hands it to `prepare_blurred_rounded_rect` as",
        "/// `sigma`, the same in the wgpu, Metal and Direct3D shaders). `shadow4`'s",
        "/// `0 2px 4px` key layer is therefore `blur_radius: px(2.)`, and draws the",
        "/// shadow a browser draws for the token.",
        "#[derive(Debug, Clone, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct ShadowTokens {",
    ]
    for token, (field, doc) in SHADOW.items():
        out.append(f"    /// {doc}")
        out.append(f"    pub {field}: Vec<BoxShadow>,")
    out.append("}")
    out.append("")
    out += [
        "impl ShadowTokens {",
        "    #[inline(never)]",
        "    fn layers(specs: &[(u32, f32, f32, f32, f32)]) -> Vec<BoxShadow> {",
        "        specs.iter().map(|&(color, x, y, blur, spread)| BoxShadow {",
        "            color: rgba(color).into(),",
        "            offset: point(px(x), px(y)),",
        "            blur_radius: px(blur),",
        "            spread_radius: px(spread),",
        "            inset: false,",
        "        }).collect()",
        "    }",
        "",
    ]
    first = True
    for theme_key, ctor, label in THEMES:
        if not first:
            out.append("")
        first = False
        out.append(f"    /// The {label} elevation shadows.")
        out.append(f"    pub fn {ctor}() -> Self {{")
        out.append("        Self {")
        for token, (field, _) in SHADOW.items():
            layers = parse_shadow(themes[theme_key][token], token, themes[theme_key])
            out.append(f"            {field}: Self::layers(&[")
            for layer in layers:
                out.append(
                    f"                (0x{layer['color']:08x}, {f32(layer['x'])}, {f32(layer['y'])}, "
                    f"{f32(layer['blur'] / 2)}, {f32(layer['spread'])}),"
                )
            out.append("            ]),")
        out.append("        }")
        out.append("    }")
    out += [
        "",
        "    /// Every elevation empty, clearing token-based elevation shadows.",
        "    ///",
        "    /// Apply to the active theme with",
        "    /// `FluentTheme::update(|t| t.shadows = ShadowTokens::none(), cx)`.",
        "    /// Switching appearances with `FluentTheme::change` rebuilds the palette",
        "    /// and its shadows, so apply it again after an appearance change.",
        "    pub fn none() -> Self {",
        "        Self {",
    ]
    for token, (field, _) in SHADOW.items():
        out.append(f"            {field}: Vec::new(),")
    out += [
        "        }",
        "    }",
        "}",
    ]
    out.append("")
    out += [
        "impl Default for ShadowTokens {",
        "    fn default() -> Self {",
        "        Self::web_light()",
        "    }",
        "}",
        "",
    ]


def emit_scales(out: list[str], light: dict) -> None:
    scale_struct(
        out,
        "BorderRadiusTokens",
        [
            "/// The Fluent 2 corner radius scale.",
            "///",
            "/// Absolute pixels, because the Fluent 2 specification is written in px.",
        ],
        "Pixels",
        [
            (field, doc, px(parse_px(light[token], token)))
            for token, (field, doc) in BORDER_RADIUS.items()
        ],
        "The Fluent 2 radius scale.",
    )
    scale_struct(
        out,
        "FontSizeTokens",
        [
            "/// The Fluent 2 type size ramp.",
            "///",
            "/// `base_*` steps carry interface text; `hero_*` steps carry display text.",
            "/// Pair each with the [`LineHeightTokens`] field of the same name.",
        ],
        "Pixels",
        [
            (field, doc, px(parse_px(light[token], token)))
            for token, (field, doc) in FONT_SIZE.items()
        ],
        "The Fluent 2 type size ramp.",
    )
    scale_struct(
        out,
        "LineHeightTokens",
        [
            "/// The line height that belongs with each [`FontSizeTokens`] step.",
            "///",
            "/// Fluent 2 states line height as an absolute px value rather than a ratio,",
            "/// so the two scales are read together.",
        ],
        "Pixels",
        [
            (field, doc, px(parse_px(light[token], token)))
            for token, (field, doc) in LINE_HEIGHT.items()
        ],
        "The Fluent 2 line height ramp.",
    )
    scale_struct(
        out,
        "FontWeightTokens",
        ["/// The four weights Fluent 2 draws text in."],
        "FontWeight",
        [
            (field, doc, f"FontWeight({f32(parse_weight(light[token], token))})")
            for token, (field, doc) in FONT_WEIGHT.items()
        ],
        "The Fluent 2 weights.",
    )
    out += [
        "impl FontWeightTokens {",
        "    /// These weights with each one replaced by what `resolve` makes of it:",
        "    /// how a theme swaps a weight its font family has no face for.",
        "    #[must_use]",
        "    pub fn map(self, resolve: impl Fn(FontWeight) -> FontWeight) -> Self {",
        "        Self {",
    ]
    for field, _ in FONT_WEIGHT.values():
        out.append(f"            {field}: resolve(self.{field}),")
    out += [
        "        }",
        "    }",
        "}",
        "",
    ]
    scale_struct(
        out,
        "StrokeWidthTokens",
        [
            "/// The Fluent 2 border and divider widths.",
            "///",
            "/// These are logical pixels, so a 1px border stays hairline-thin at any",
            "/// display scale rather than snapping to a device pixel.",
        ],
        "Pixels",
        [
            (field, doc, px(parse_px(light[token], token)))
            for token, (field, doc) in STROKE_WIDTH.items()
        ],
        "The Fluent 2 stroke widths.",
    )

    # SpacingScale: one ladder, instantiated once per axis.
    out += [
        "/// One axis of the Fluent 2 spacing ladder.",
        "///",
        "/// The `*_nudge` steps sit half a step below the step they are named after and",
        "/// exist for optical alignment, not as a general size.",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct SpacingScale {",
    ]
    for step, (field, doc) in SPACING_STEPS.items():
        out.append(f"    /// {doc}")
        out.append(f"    pub {field}: Pixels,")
    out.append("}")
    out.append("")
    out.append("impl SpacingScale {")
    for axis, ctor, label in (
        ("Horizontal", "horizontal", "between and inside controls along the inline axis"),
        ("Vertical", "vertical", "between and inside controls along the block axis"),
    ):
        if ctor == "vertical":
            out.append("")
        out.append(f"    /// Gaps {label}.")
        out.append(f"    pub fn {ctor}() -> Self {{")
        out.append("        Self {")
        for step, (field, _) in SPACING_STEPS.items():
            token = f"spacing{axis}{step}"
            out.append(f"            {field}: {px(parse_px(light[token], token))},")
        out.append("        }")
        out.append("    }")
    out.append("}")
    out.append("")
    out += [
        "impl Default for SpacingScale {",
        "    /// The horizontal scale. Fluent 2 gives both axes the same values, so this",
        "    /// is only a naming choice; prefer the axis you mean.",
        "    fn default() -> Self {",
        "        Self::horizontal()",
        "    }",
        "}",
        "",
        "/// The Fluent 2 spacing ladder, per axis.",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct SpacingTokens {",
        "    /// Gaps along the inline axis.",
        "    pub horizontal: SpacingScale,",
        "    /// Gaps along the block axis.",
        "    pub vertical: SpacingScale,",
        "}",
        "",
        "impl SpacingTokens {",
        "    /// The Fluent 2 spacing ladder.",
        "    pub fn new() -> Self {",
        "        Self {",
        "            horizontal: SpacingScale::horizontal(),",
        "            vertical: SpacingScale::vertical(),",
        "        }",
        "    }",
        "}",
        "",
        "impl Default for SpacingTokens {",
        "    fn default() -> Self {",
        "        Self::new()",
        "    }",
        "}",
        "",
    ]

    scale_struct(
        out,
        "DurationTokens",
        [
            "/// How long Fluent 2 transitions run.",
            "///",
            "/// Pair a duration with a [`CurveTokens`] curve: feedback on a control uses a",
            "/// short duration, a surface entering the screen a longer one.",
        ],
        "Duration",
        [
            (field, doc, f"Duration::from_millis({parse_ms(light[token], token)})")
            for token, (field, doc) in DURATION.items()
        ],
        "The Fluent 2 durations.",
    )
    curves = []
    for token, (field, doc) in CURVE.items():
        x1, y1, x2, y2 = parse_bezier(light[token], token)
        value = f"CubicBezier::new({f32(x1)}, {f32(y1)}, {f32(x2)}, {f32(y2)})"
        curves.append((field, doc, value))
    scale_struct(
        out,
        "CurveTokens",
        [
            "/// The Fluent 2 easing curves.",
            "///",
            "/// `accelerate_*` curves suit something leaving the screen, `decelerate_*`",
            "/// something arriving, and `easy_ease*` something that stays.",
        ],
        "CubicBezier",
        curves,
        "The Fluent 2 curves.",
    )


def emit_typography(out: list[str], data: dict, themes: dict) -> None:
    styles = data["typographyStyles"]
    resolved: dict[str, dict[str, tuple[float, float, int]]] = {}
    for theme_key, _, _ in THEMES:
        theme = themes[theme_key]
        per_theme = {}
        for style, properties in styles.items():
            size_token = var_name(properties["fontSize"], style)
            line_token = var_name(properties["lineHeight"], style)
            weight_token = var_name(properties["fontWeight"], style)
            per_theme[style] = (
                parse_px(theme[size_token], size_token),
                parse_px(theme[line_token], line_token),
                parse_weight(theme[weight_token], weight_token),
            )
        resolved[theme_key] = per_theme

    distinct = {json.dumps(value, sort_keys=True) for value in resolved.values()}
    if len(distinct) != 1:
        fail(
            "typographyStyles resolve differently per theme; TypographyRamp needs "
            "per-theme constructors"
        )
    ramp = resolved["webLight"]

    out += [
        "/// One step of the type ramp: the size, line height and weight to draw text at.",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct TextStyleToken {",
        "    /// Type size.",
        "    pub size: Pixels,",
        "    /// Line height, as an absolute height rather than a ratio.",
        "    pub line_height: Pixels,",
        "    /// Weight to draw the glyphs at.",
        "    pub weight: FontWeight,",
        "}",
        "",
        "impl TextStyleToken {",
        "    /// A ramp step with the given size, line height and weight.",
        "    pub const fn new(size: Pixels, line_height: Pixels, weight: FontWeight) -> Self {",
        "        Self {",
        "            size,",
        "            line_height,",
        "            weight,",
        "        }",
        "    }",
        "}",
        "",
        "/// The Fluent 2 type ramp: the named text styles the specification defines.",
        "///",
        "/// Every step resolves identically in the web light, web dark and Teams high",
        "/// contrast themes, because the ramp is built from the size, line height and",
        "/// weight scales, none of which a theme changes. Hence one constructor rather",
        "/// than one per theme. Font *family* does differ per theme and is deliberately",
        "/// not part of this ramp: this project ships its own faces.",
        "#[derive(Debug, Clone, Copy, PartialEq)]",
        "#[non_exhaustive]",
        "pub struct TypographyRamp {",
    ]
    rows = []
    for style in styles:
        field = snake(style)
        size, line_height, weight = ramp[style]
        doc = TYPOGRAPHY_DOCS.get(field)
        if doc is None:
            fail(f"typography style {style!r} -> {field!r} has no doc comment in the generator")
        rows.append((field, doc, size, line_height, weight))
    seen: dict[str, str] = {}
    for field, _, _, _, _ in rows:
        if field in seen:
            fail(f"typography field name collision on {field!r}")
        seen[field] = field
    for field, doc, size, line_height, weight in rows:
        out.append(f"    /// {doc} {px_text(size)}px/{px_text(line_height)}px.")
        out.append(f"    pub {field}: TextStyleToken,")
    out.append("}")
    out.append("")
    out += [
        "impl TypographyRamp {",
        "    /// The Fluent 2 type ramp.",
        "    pub fn new() -> Self {",
        "        Self {",
    ]
    for field, _, size, line_height, weight in rows:
        out.append(
            f"            {field}: TextStyleToken::new({px(size)}, {px(line_height)}, "
            f"FontWeight({f32(weight)})),"
        )
    out += [
        "        }",
        "    }",
        "",
        "    /// Scale all sizes and line heights together, preserving weights.",
        "    /// Pass a finite, positive multiplier (1.0 keeps the current sizes).",
        "    #[must_use]",
        "    pub fn scaled(mut self, factor: f32) -> Self {",
        "        for step in [",
    ]
    for field, *_ in rows:
        out.append(f"            &mut self.{field},")
    out += [
        "        ] {",
        "            step.size *= factor;",
        "            step.line_height *= factor;",
        "        }",
        "        self",
        "    }",
        "",
        "    /// This ramp with every step's weight replaced by what `resolve` makes",
        "    /// of it: how a theme swaps a weight its font family has no face for.",
        "    /// Sizes and line heights are untouched.",
        "    #[must_use]",
        "    pub fn map_weights(self, resolve: impl Fn(FontWeight) -> FontWeight) -> Self {",
        "        let step = |token: TextStyleToken| TextStyleToken {",
        "            weight: resolve(token.weight),",
        "            ..token",
        "        };",
        "        Self {",
    ]
    for field, _, _, _, _ in rows:
        out.append(f"            {field}: step(self.{field}),")
    out += [
        "        }",
        "    }",
        "",
        "    /// This ramp with every step's weight taken from the same step of",
        "    /// `source`: how a theme returns to the published weights when its",
        "    /// font family changes. Sizes and line heights are untouched.",
        "    #[must_use]",
        "    pub fn with_weights_of(self, source: &Self) -> Self {",
        "        let step = |token: TextStyleToken, source: TextStyleToken| TextStyleToken {",
        "            weight: source.weight,",
        "            ..token",
        "        };",
        "        Self {",
    ]
    for field, _, _, _, _ in rows:
        out.append(f"            {field}: step(self.{field}, source.{field}),")
    out += [
        "        }",
        "    }",
        "}",
        "",
        "impl Default for TypographyRamp {",
        "    fn default() -> Self {",
        "        Self::new()",
        "    }",
        "}",
    ]


def var_name(value: object, style: str) -> str:
    if not isinstance(value, str):
        fail(f"typographyStyles.{style}: expected a var() reference, found {value!r}")
    match = re.fullmatch(r"var\(--([A-Za-z0-9]+)\)", value.strip())
    if not match:
        fail(f"typographyStyles.{style}: cannot parse reference {value!r}")
    return match.group(1)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except TokenError as error:
        print(f"error: {error}", file=sys.stderr)
        sys.exit(1)
