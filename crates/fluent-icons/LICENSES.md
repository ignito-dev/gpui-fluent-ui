# Bundled icon licences

`data/chunks.bin` holds every SVG of Fluent System Icons, packed by
`tools/icon-subset/all_icons.py`; `data/rows.bin` and `src/generated.rs` are
the index the same run writes. They are third-party work. `fluent-icons`
embeds them in the binary, so an application built with it redistributes
them and inherits the obligation below. The licence is permissive and does
not require the application to be open source.

| File(s) | Upstream project | Version | Licence | URL |
| --- | --- | --- | --- | --- |
| `data/chunks.bin` (22,143 SVGs), and their names in `data/rows.bin` and `src/generated.rs` | Fluent System Icons, via the npm package `@fluentui/svg-icons` (sha512 `NbIPFqGAf8FhYumpsuuUw5/vEaFmZZ9mY9WcWw5/c/uOlzpHYObDhoHVibHBZ2ciF2fGOpnU5Sgp2soRLL5kTQ==`, sha1 `53ed8e5d553e0488b5efc483cc73f892e931e633`) | 1.1.348 | MIT | https://github.com/microsoft/fluentui-system-icons |

The SVGs are unmodified copies of the package's `icons/` files; packing
deflates them and inflating gives back the same bytes. The npm package does
not carry the licence file, so `LICENSE-FLUENT-SYSTEM-ICONS` is the
repository's `LICENSE` at the time of packing. It reads:

> MIT License
>
> Copyright (c) 2020 Microsoft Corporation
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

The rest of the crate, its code, is this project's (Apache-2.0, `LICENSE`).
