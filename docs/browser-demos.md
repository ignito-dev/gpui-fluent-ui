# Run the browser demos

Build the site below, then open `markdown/` or `planner/` in a desktop
browser with WebGPU or WebGL 2. Both demos run locally as WebAssembly
and keep changes in memory. Reload to start again.

- In Markdown, change a heading and choose **Preview**. Choose **Edit** to
  return to the source. Copy any text you want to keep before leaving.
- In Planner, switch to **All tasks**, check off a task and open **Overview**
  to see the workload change.

Use the [desktop apps](../README.md#build-the-demo-apps) for local files, images and
persistent workspaces.

## Build the site

Install the Rust [build prerequisites](../CONTRIBUTING.md) and run these
commands from the repository root. The CLI version must match the
`wasm-bindgen` version in `Cargo.lock`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/build-web.sh
```

Serve `target/pages/` over HTTP on localhost or HTTPS on a host that
serves `.wasm` as `application/wasm`. If you set `CARGO_TARGET_DIR`, use
its `pages/` directory. The site uses relative links so it also works
under a repository path. The build uses GPUI's single-threaded web platform.

## Deploy to GitHub Pages

In **Settings → Pages**, choose **GitHub Actions** as the publishing source.
Under **Actions → Browser demos**, run the [workflow](../.github/workflows/pages.yml)
from the default branch. Leave **Publish Markdown and Planner** unchecked
to build an artifact for inspection. Check it to deploy the site. A normal
push or desktop release leaves Pages unchanged.

Open the site URL shown in the deployment summary to try both demos.
