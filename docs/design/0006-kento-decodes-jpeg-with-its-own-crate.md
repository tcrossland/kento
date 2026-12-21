# ADR 0006 — kento decodes JPEG with its own crate

**Status:** accepted   **Date:** 2026-12-21

## Context

kento writes every pixel operation itself, so that every platform gives the same bytes. Decoding was the exception:
JPEG went through zune-jpeg and PNG goes through `image`. PNG is lossless, so decoders agree on an 8-bit one. A JPEG
decoder rounds, and along the edge between two close inks its rounding decides which ink wins.

- Two patch releases of zune-jpeg, 0.5.15 and 0.5.17, give different pixels, so a new release could change every trace
  of a JPEG. kento held it to one exact version.
- Cargo allows one version of zune-jpeg 0.5 in a build, so that pin kept kento out of any project that needed another.
- zune-jpeg picks vector code at run time by the processor's features, and CI covers only the processors it runs on.

## Decision

kento decodes JPEG with [kento-jpeg](https://github.com/tcrossland/kento-jpeg), a crate of its own: scalar, in
integers, with no dependencies and no `unsafe`. It decodes a file to exactly libjpeg-turbo 3.2.2's pixels, or refuses it
and says why. CMYK and YCCK files, which libjpeg-turbo doesn't convert to RGB, follow zune-jpeg 0.5.17's arithmetic.

kento asks for any compatible version of it, not one exact version. To kento-jpeg a moved pixel is a bug, and
kento's lockfile and stage hashes would show one.

zune-jpeg 0.5.17 stays as a dev-dependency: a test holds every JPEG fixture kento reads to its pixels.

## Consequences

- Every trace of a JPEG changed once, in the release that took this up. On the bench's 19 artworks 0.8–20% of a
  trace's drawn pixels changed, mostly outlines moved by a pixel or two, and no colour score moved by more than 0.07.
- Some files kento read before are refused: chroma at 4:1:1 and other uncommon layouts, unfinished progressive files,
  and files that break the format's rules.
- A trace takes up to 2% longer, measured on Apple silicon, and no more memory.
- PNG is the only format decoded by code that isn't kento's.
- kento-jpeg's licence is `Apache-2.0 AND IJG`. The IJG's terms ask that documentation shipped with a program say it is
  based in part on their work, so the README, which the release archives carry, and the browser page say so. kento's
  own source stays Apache-2.0.
- A fault in JPEG decoding is now kento's to fix, and the parser of untrusted files kento's to fuzz.

## Alternatives considered

- **zune-jpeg, its pin moved to 0.5.17.** Rejected: it gives the same pixels as kento-jpeg today, but the next release
  may move them, and the pin would still keep kento out of other projects.
- **The decoder inside kento's own crate.** Rejected: apart, it has its own corpus, fuzz targets and licence notice, and
  other projects can use it.
- **libjpeg-turbo itself.** Rejected: it is C and assembly, which `forbid(unsafe_code)`, the static binaries and the
  Wasm builds would each have to give way to.
