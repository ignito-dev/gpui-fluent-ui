# Shared test pictures

`test-picture.png` (320 by 240) is the one picture every reference section
and its gallery page use where a component shows an image: Image, an image
swatch, a Carousel card, a TeachingPopover's media. Each corner and the
centre differ, so a crop, a fit or a flip shows.

- In a section: `import picture from '../assets/test-picture.png';` and use
  it as the `src`.
- In the gallery: `include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),
  "/../../reference/src/assets/test-picture.png"))`.

Photographs for the showcase examples are not here: these are the fixed
pictures the comparison with Fluent is made on, and they do not change.
