# ADR 0001 — kento owns the trace format

**Status:** accepted   **Date:** 2026-12-16

## Context

A **trace** is the file the curve stage writes: JSON holding a width, a height and layers from the bottom up, each
a name, a fill and SVG path data. Until now comic-spec's `scripts/trace_art.py` wrote it and comic-spec's renderer
read it, so the format lived in one repository's code and had no schema. comic-spec has JSON Schemas for its specs
and casts, and none for traces.

With `kento curves` the writer moves to kento, and the reader stays in comic-spec. A format with its writer in one
repository and its reader in another needs one place that says what a valid trace is, which both test against.
kento is also meant to stand alone as a tracer, and a tracer whose output is defined elsewhere doesn't.

## Decision

kento owns the trace format. Its JSON Schema will live in this repository at `schema/trace.schema.json`, kento's
tests will check every trace they make against it, and a change to the format is made here first. The schema
isn't written yet: it comes with the last stage of the [curve-fitting plan](../plans/archive/curve-fitting.md).
(Added 2026-12-21: written on 2026-12-16, and released in 0.2.0 as
[`schema/trace.schema.json`](../../schema/trace.schema.json).)

comic-spec reads traces. It will test its reader against a copy of the schema, taken from a named kento commit or
release.

The format starts as the one comic-spec's renderer reads today, unchanged: a file that names no `version` is
version 1, a frame and layers of filled paths.

## Consequences

- kento documents its output without pointing at another repository, and can be used without comic-spec.
- A change to the format takes two steps: the schema and the writer here, then the copy and the reader in
  comic-spec. The reader must keep reading the earlier version until every committed trace has moved.
- Version 2, a layer with a `grade` in place of a `fill`, exists in comic-spec's reader and in no trace kento
  writes. The schema describes it when kento first writes one.
- The copy in comic-spec can fall behind. Naming the commit it came from makes that visible.

## Alternatives considered

- comic-spec owns it — rejected because the writer would then test against a schema in a repository it doesn't
  otherwise depend on, and kento alone would have no definition of its own output.
- A third repository for the schema — rejected because two consumers don't justify one, and it adds a release to
  every format change.
- No schema, the code as the definition — rejected because the writer and the reader are now different programs
  in different languages, and nothing would catch them drifting apart.
- SVG as the format, a strict profile of it (added 2026-12-20): one `<path>` per layer, its `id` the ink's name and
  its `fill` an attribute, no groups, transforms or styles, the version and frame on the root element. Every viewer
  would open it, where a trace needs kento or a converter first. Rejected because every reader, kento's `draw`,
  `compare` and `score` included, would need an XML parser that refuses all SVG outside the profile: a larger
  surface for untrusted input than a small JSON shape, for little gain while `kento svg` already gives people an
  SVG. The trace stays the form for tools, with named layers in a fixed order that a reader can compose, reorder or
  recolour, and a schema to test a reader in another language against; SVG is the form for people.
