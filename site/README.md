# The GC COMplete Studio book

The user-facing documentation: tutorials and a guide to the editor, as an
[mdBook](https://rust-lang.github.io/mdBook/). The design documents for people working on the
studio itself are in `docs/`.

```text
cargo install mdbook
mdbook build site --open   # builds site/book and opens site/book/index.html in the browser
```

The built book is plain files: open `site/book/index.html` directly, no server needed (links,
pictures and search all work from disk). Run `mdbook build site` again after changing a page.
The pages in `src/` are ordinary Markdown with relative image links, so they also read fine in
an editor's Markdown preview without building anything.

## Checks

`crates/gc-editor/tests/site.rs` checks the book without mdBook: every page is in
`SUMMARY.md` and every entry has a page, links, images and `#anchors` resolve, no image is
unused, and `guide/events.md` names every event the editor offers.

## Screenshots

The tutorials' pictures are taken by `crates/gc-editor/tests/editor/tutorials.rs`, which does each
tutorial in the real editor window, click by click, and plays the result. To take them again,
with Play under the open BIOS (an empty folder in `GC_ROM_DIR` hides any BIOS dumps):

```text
mkdir -p /tmp/nobios
GC_ROM_DIR=/tmp/nobios GCS_SITE_SHOTS=1 cargo test --release -p gc-editor --test editor tutorials:: -- --test-threads=1
```

They're written to `src/images/`. When a tutorial changes, change its test to match: the test
is what keeps the steps true.
