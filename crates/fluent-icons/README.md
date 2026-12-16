# fluent-icons

Every [Fluent System Icon](https://github.com/microsoft/fluentui-system-icons):
22,143 SVGs, every size (10 to 48), style (regular, filled, light, colour)
and language or direction variant Microsoft publishes, packed into the
binary and named by Rust constants.

```rust
use fluent_icons::{FluentIcon, IconSize, IconStyle};

let team = FluentIcon::PEOPLE_TEAM_20_REGULAR;
assert_eq!(team.with_style(IconStyle::Filled), Some(FluentIcon::PEOPLE_TEAM_20_FILLED));
assert_eq!(FluentIcon::find("people_team", IconSize::Size20, IconStyle::Regular), Some(team));
```

It is the opt-in full icon set of [`gpui-fluent-ui`](https://github.com/ignito-dev/gpui-fluent-ui),
enabled through its `all-icons` feature:
`gpui_fluent_ui::assets::Assets` serves every icon here, which `Icon` and
every control that takes an icon accept via `.icon(FluentIcon::PEOPLE_TEAM_20_REGULAR)`.
It is off by default and adds about 3 MB to a binary when enabled:

```toml
gpui-fluent-ui = { version = "=0.1.0-alpha.1", features = ["all-icons"] }
```

The crate has no GPUI dependency. The SVGs are those of the npm package
`@fluentui/svg-icons` 1.1.348, unmodified, deflated in runs of about 32 KiB:
13 MB of SVG in 2.6 MB of binary. A run is inflated the first time an icon in
it is drawn.

## Licence

The code is Apache-2.0 ([LICENSE](LICENSE)). The icons are Microsoft's,
under the MIT licence ([LICENSE-FLUENT-SYSTEM-ICONS](LICENSE-FLUENT-SYSTEM-ICONS)),
which requires its notice to travel with them: an application that ships
them carries that file. [LICENSES.md](LICENSES.md) says where they came
from and how to regenerate them.
