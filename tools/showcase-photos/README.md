# showcase-photos

Re-encodes the photographs in `apps/showcase-assets/photos/` from the
originals their sources publish. `apps/showcase-assets/PHOTOS.md` lists every
photograph with its source page, photographer and licence; read its first
section before adding one.

The originals are not in the repository. `crops.json` names each by the
identifier its source gives it (the code at the end of a StockSnap address)
and says how it was cut:

```json
["01", "FPQIEQBMPA", 0.50, 0.43, 0.60]
```

is the output name, the source's identifier, the centre of the crop as
fractions of the original's width and height, and the crop's size as a
fraction of the largest one of the right shape that fits. A crop that would
leave the picture is moved back inside it.

## Running it

Download each original from its source page, by hand or however the source
allows, as `<identifier>.jpg`: portraits into one folder and scenes into
another. Treat them as untrusted files and keep them out of the repository.
Then, with a Python that has Pillow:

```sh
python3 -I tools/showcase-photos/encode.py tools/showcase-photos/crops.json \
    <portrait originals> <scene originals> apps/showcase-assets/photos \
    <contact sheet>.png
```

It writes every portrait as a 256 by 256 JPEG, and again at 64 by 64 into
`portraits-small/` for the small avatars, and every scene as a 1280 by 720
one. It also writes a contact sheet of the set to look at: the portraits in
the circle an avatar cuts, each with its small copy at 32 and 24 pixels
beneath, then the scenes.

Each file is written from the decoded pixels alone, converted to sRGB, as a
baseline JPEG: nothing of the original's metadata (EXIF, colour profile, XMP)
is carried over, and `apps/showcase-assets/tests/photos.rs` fails on a file
that has any. A portrait is written at quality 88, its small copy at 90,
both with full-resolution colour; a scene starts at quality 82 and comes down, no further than 70,
until it is under 200 kB.

## Adding or replacing a photograph

1. Choose one whose licence, on the source's own page for that photograph,
   allows free use, modification and redistribution without asking. CC0 does.
   Read a stock site's own licence before relying on it: Pexels' terms, for
   one, forbid distributing a photograph as a file on its own, cropped and
   resized included, which is what a repository does (see `PHOTOS.md`). No
   brand, no lettering, and for a scene nobody's face.
2. Add its row to `crops.json` and run the script. Look at the contact sheet:
   a portrait's face belongs in the middle of its circle.
3. Add the name to `apps/showcase-assets/src/lib.rs` and its row to
   `apps/showcase-assets/PHOTOS.md`. The crate's tests fail if either is
   missing, or if the folder holds a file with no name.
