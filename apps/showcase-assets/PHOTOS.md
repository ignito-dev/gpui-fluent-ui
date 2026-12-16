# The photographs

These are photographs of real people and real places, used as sample content
in the gallery and in Planner. The names the apps show beside the portraits
are invented: they are the sample data's, not the people's. Nobody pictured,
and no photographer, endorses this project or has anything to do with it.

Every photograph here is third-party work. None is under this repository's
licence (Apache-2.0); each was published under the licence named in its row,
and stays under it.

They are in this crate, which is not published (`publish = false`), so that
no published crate carries them: an application built on the library does
not get them. Only the two showcase apps depend on it.

If you are pictured here, or took one of these photographs, and want it
removed, please open an issue on the repository.

## The licence

All twenty are from [StockSnap](https://stocksnap.io), and each one's own
page there says, of that photograph: "This image is free for both personal
and commercial use. CC0 license. No attribution required." The page links
the licence, [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/),
whose text is at
<https://creativecommons.org/publicdomain/zero/1.0/legalcode>. StockSnap's
own account of it is at <https://stocksnap.io/license>: "every single image
on StockSnap [is] governed exclusively by the generous terms of the Creative
Commons CC0 license".

CC0 waives the photographer's copyright: anyone may copy, change and
redistribute the work, commercially too, without asking and without credit.
The credits below are given anyway. CC0 does not speak for the people in a
photograph, whose rights in their own likeness are theirs, and StockSnap
does not say whether a model release exists. That is why the portraits are
used only as neutral sample faces, why the names beside them are invented,
and why nothing here suggests they endorse anything.

## The set

Every file was made by `tools/showcase-photos/encode.py` from the original
the source page offers ("Free Download"), with the crop
`tools/showcase-photos/crops.json` records: decoded, converted to sRGB,
cropped, resized and written as a new baseline JPEG from the pixels alone.
No metadata of the original file is carried over. Nothing else was done to
them: no retouching, no colour change.

The photographer is the name the source page gives. Some are a studio or a
collection and not a person.

### Portraits

256 by 256 pixels. Each is a square cut from a wider photograph, around the
head and shoulders.

`portraits-small/` holds the same twelve again under the same file names: the
same square of the same original, resized to 64 by 64 pixels, for an avatar
of 32 pixels or less. A row below stands for both files.

| File | What it shows | Source page | Photographer | Licence | Fetched | From the original |
| --- | --- | --- | --- | --- | --- | --- |
| `portraits/01.jpg` | A woman with long brown hair in a red top | <https://stocksnap.io/photo/business-woman-FPQIEQBMPA> | Direct Media | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 6720×4480, cropped to a 2374 square, resized |
| `portraits/02.jpg` | A man with short dark hair in a navy polo shirt | <https://stocksnap.io/photo/black-portrait-T8VNJRQH7F> | Kristin Hardwick | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 5760×3840, cropped to a 2611 square, resized |
| `portraits/03.jpg` | An older woman with short white hair and glasses in a mustard roll-neck | <https://stocksnap.io/photo/business-woman-S81ZPXJZUU> | Direct Media | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 6720×4480, cropped to a 2151 square, resized |
| `portraits/04.jpg` | A young man with dark hair in a white shirt | <https://stocksnap.io/photo/confident-business-TMACJ6VLZH> | Matt Moloney | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 6000×4000, cropped to a 2320 square, resized |
| `portraits/05.jpg` | A woman with short dark hair in a peach top | <https://stocksnap.io/photo/smiling-woman-VTHPEAGBVR> | Matt Moloney | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 8256×5504, cropped to a 5504 square, resized |
| `portraits/06.jpg` | An older man with white hair and a white beard in a dark green jumper | <https://stocksnap.io/photo/senior-business-UTEZRDTKPP> | Direct Media | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 8688×5792, cropped to a 2548 square, resized |
| `portraits/07.jpg` | A woman with long dark hair in a grey dress | <https://stocksnap.io/photo/woman-smartphone-MLEPUKHYUU> | Icons8 team | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 3960×2640, cropped to a 1400 square, resized |
| `portraits/08.jpg` | A man with glasses in a grey jacket, his hand at his chin | <https://stocksnap.io/photo/businessman-thinking-TGG4JHNHB8> | Burst | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 4460×2973, cropped to a 1486 square, resized |
| `portraits/09.jpg` | A woman with long fair hair and glasses in a white blouse | <https://stocksnap.io/photo/woman-business-LERRJPTMHP> | Kristin Hardwick | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 5760×3840, cropped to a 1997 square, resized |
| `portraits/10.jpg` | A man with a dark beard in a pale green shirt | <https://stocksnap.io/photo/business-man-7BQNRHB6EX> | Direct Media | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 6720×4480, cropped to a 2554 square, resized |
| `portraits/11.jpg` | A woman with her dark hair tied back in a black jacket | <https://stocksnap.io/photo/woman-female-DNROL0GINM> | Matt Moloney | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 4128×2752, cropped to a 2147 square, resized |
| `portraits/12.jpg` | A man with a short beard in a red jumper | <https://stocksnap.io/photo/business-man-IVZBYWKEFM> | Direct Media | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-10 | 6720×4480, cropped to a 2464 square, resized |

### Scenes

1280 by 720 pixels. Each is the full width of the original, cut to 16:9
about its middle.

| File | What it shows | Source page | Photographer | Licence | Fetched | From the original |
| --- | --- | --- | --- | --- | --- | --- |
| `scenes/tool-wall.jpg` | Hand tools hung on a workshop wall | <https://stocksnap.io/photo/tools-workshop-KD30XPQR0A> | Barn Images | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 5000×3333, cropped to 5000×2812, resized |
| `scenes/pottery-shelves.jpg` | Shelves of pots in a pottery studio | <https://stocksnap.io/photo/ceramics-pottery-SWDR6XR7YS> | Barn Images | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 5000×3333, cropped to 5000×2812, resized |
| `scenes/raised-beds.jpg` | Raised beds of vegetables in a community garden | <https://stocksnap.io/photo/vegetable-garden-LGNABNUOFF> | Matt Bango | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 5314×3543, cropped to 5314×2989, resized |
| `scenes/glasshouse.jpg` | A glasshouse under a clear sky | <https://stocksnap.io/photo/greenhouse-plants-1PH92S4FT5> | Samuel Zeller | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 4878×3252, cropped to 4878×2744, resized |
| `scenes/spirit-level.jpg` | Two hands holding a spirit level to a floor | <https://stocksnap.io/photo/level-construction-ROG47AU0LS> | Michal Jarmoluk | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 4256×2832, cropped to 4256×2394, resized |
| `scenes/painters-table.jpg` | A palette, brushes and a watercolour on a wooden table | <https://stocksnap.io/photo/paint-supplies-TCHBOFXNQ1> | Burst | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 4460×2973, cropped to 4460×2509, resized |
| `scenes/seedlings.jpg` | Seedlings in a tray of soil | <https://stocksnap.io/photo/nature-plants-ZWH3M2EJAX> | Markus Spiske | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 5760×3840, cropped to 5760×3240, resized |
| `scenes/window-table.jpg` | A table and chairs in front of tall windows | <https://stocksnap.io/photo/office-work-JQLWMUC4GD> | Matt Hoffman | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/legalcode) | 2026-12-09 | 5184×3456, cropped to 5184×2916, resized |

## What was left out, and why

- **Pexels.** Its portraits were looked at and not used. Pexels' terms (as
  updated on 20 October 2026, section 5) make its licence conditional on not
  distributing a photograph "on a Standalone basis", and say that "resizing
  or cropping the Content remains Standalone use". A repository holds each
  photograph as a file of its own, cropped and resized, which is hard to
  tell from that. Showing a Pexels photograph inside an app is allowed;
  keeping its file in a public repository is not clearly so.
- **Unsplash** could not be read by an automated client at all, so nothing
  of its licence could be checked on a photograph's own page.
- **Nappy** calls its licence CC0 and then adds conditions of its own, so it
  is not plainly CC0.
- Two StockSnap photographs chosen at first (a greenhouse and a wall of
  bookshelves) were dropped: their source pages no longer exist, so their
  licence could not be confirmed there. A photograph of spanners was
  dropped for a maker's mark on a tool.
- Microsoft's own sample photographs, from the Fluent storybooks and
  website, are not licensed for reuse and were never candidates.
