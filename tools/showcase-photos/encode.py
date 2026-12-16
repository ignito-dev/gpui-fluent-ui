"""Re-encodes the chosen photographs for the repository.

usage: encode.py <crops.json> <raw-portraits> <raw-scenes> <out-dir> <sheet.png>

Every picture is decoded, turned to sRGB, cropped, resized and written as a
new baseline JPEG from the pixels alone, so nothing of the original file's
metadata (EXIF, ICC, XMP) is carried over.
"""
import io, json, os, sys
from PIL import Image, ImageCms, ImageDraw, ImageOps

Image.MAX_IMAGE_PIXELS = 300_000_000
crops, raw_portraits, raw_scenes, out_dir, sheet_path = sys.argv[1:6]
spec = json.load(open(crops))
SRGB = ImageCms.createProfile('sRGB')

def load(path):
    im = ImageOps.exif_transpose(Image.open(path))
    icc = im.info.get('icc_profile')
    im = im.convert('RGB')
    if icc:
        try:
            im = ImageCms.profileToProfile(im, ImageCms.ImageCmsProfile(io.BytesIO(icc)), SRGB, outputMode='RGB')
        except Exception as error:
            print('  profile not applied:', error)
    return im

def cut(im, cx, cy, scale, w, h):
    W, H = im.size
    cw = min(W, H * w / h) * scale
    ch = cw * h / w
    x0 = min(max(cx * W - cw / 2, 0), W - cw)
    y0 = min(max(cy * H - ch / 2, 0), H - ch)
    return im.crop((round(x0), round(y0), round(x0 + cw), round(y0 + ch)))

def crop(im, cx, cy, scale, w, h):
    return cut(im, cx, cy, scale, w, h).resize((w, h), Image.LANCZOS)

def clean(im):
    fresh = Image.new('RGB', im.size)
    fresh.frombytes(im.tobytes())
    return fresh

def write(im, path, quality, subsampling, limit):
    while True:
        buffer = io.BytesIO()
        clean(im).save(buffer, 'JPEG', quality=quality, subsampling=subsampling, optimize=True, progressive=False)
        if buffer.tell() <= limit or quality <= 70:
            break
        quality -= 2
    with open(path, 'wb') as f:
        f.write(buffer.getvalue())
    return buffer.tell(), quality

os.makedirs(os.path.join(out_dir, 'portraits'), exist_ok=True)
os.makedirs(os.path.join(out_dir, 'portraits-small'), exist_ok=True)
os.makedirs(os.path.join(out_dir, 'scenes'), exist_ok=True)
total = 0
portraits, scenes = [], []
for name, source, cx, cy, scale in spec['portraits']:
    square = cut(load(os.path.join(raw_portraits, source + '.jpg')), cx, cy, scale, 256, 256)
    im = square.resize((256, 256), Image.LANCZOS)
    size, q = write(im, os.path.join(out_dir, 'portraits', name + '.jpg'), 88, 0, 40_000)
    print(f'portraits/{name}.jpg {size} bytes q{q} from a {square.width} square'); total += size
    # The same crop again at 64, for the small avatars: see `Portrait::small`.
    small = square.resize((64, 64), Image.LANCZOS)
    size, q = write(small, os.path.join(out_dir, 'portraits-small', name + '.jpg'), 90, 0, 8_000)
    print(f'portraits-small/{name}.jpg {size} bytes q{q}'); total += size
    portraits.append((name, im, small))
for name, source, cx, cy, scale in spec['scenes']:
    im = crop(load(os.path.join(raw_scenes, source + '.jpg')), cx, cy, scale, 1280, 720)
    size, q = write(im, os.path.join(out_dir, 'scenes', name + '.jpg'), 82, 2, 200_000)
    print(f'scenes/{name}.jpg {size} bytes q{q}'); total += size; scenes.append((name, im))
print('total', total)

# The contact sheet: the portraits as avatars cut them, each with its small
# copy at 32 and at 24 beneath, then the scenes.
def disc(im, edge):
    mask = Image.new('L', (edge * 4, edge * 4), 0)
    ImageDraw.Draw(mask).ellipse((0, 0, edge * 4 - 1, edge * 4 - 1), fill=255)
    return im.resize((edge, edge), Image.LANCZOS), mask.resize((edge, edge), Image.LANCZOS)

P, G, T = 160, 12, 62
cols = 6
sw, sh = 320, 180
width = G + cols * (P + G)
prow = (len(portraits) + cols - 1) // cols
scols = 3
srow = (len(scenes) + scols - 1) // scols
width = max(width, G + scols * (sw + G))
height = G + prow * (P + T + G) + srow * (sh + 22 + G)
sheet = Image.new('RGB', (width, height), (250, 250, 250))
draw = ImageDraw.Draw(sheet)
for i, (name, im, small) in enumerate(portraits):
    x = G + (i % cols) * (P + G); y = G + (i // cols) * (P + T + G)
    sheet.paste(*((disc(im, P)[0], (x, y), disc(im, P)[1])))
    draw.text((x + 4, y + P + 4), f'portraits/{name}.jpg', fill=(40, 40, 40))
    for edge, dx in ((32, 4), (24, 44)):
        picture, mask = disc(small, edge)
        sheet.paste(picture, (x + dx, y + P + 22), mask)
top = G + prow * (P + T + G)
for i, (name, im) in enumerate(scenes):
    x = G + (i % scols) * (sw + G); y = top + (i // scols) * (sh + 22 + G)
    sheet.paste(im.resize((sw, sh), Image.LANCZOS), (x, y))
    draw.text((x + 4, y + sh + 4), f'scenes/{name}.jpg', fill=(40, 40, 40))
sheet.save(sheet_path)
