# kento

kento traces a scanned artwork into flat vector shapes: a few inks, each a layer of SVG paths. It gives the same
bytes on every machine, so a trace made on one computer can be checked against one made on another by its hash.

- **[The gallery](artworks/index.md)** shows paintings and prints in the public domain beside kento's traces of
  them, at four levels of detail, with each trace's size and scores.
- **[The tracing page](../)** traces a picture of your own in the browser, on your machine, and gives the SVG and
  the settings that made it.
- **[The README](https://github.com/tcrossland/kento#readme)** says how to install kento and run it from the
  command line.

The gallery is made by kento's [bench](https://github.com/tcrossland/kento/tree/main/bench), which traces the same
artworks to time kento and to check each trace against the one [comic-spec](https://github.com/tcrossland/comic-spec)
has committed.
