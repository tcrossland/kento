# Changelog

All notable, user-facing changes. Format: Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Added

- `kento pixels <settings.json> <original> -o <dir> --stages`: decodes a JPEG or PNG original and crops its `region`, writing each stage as a netpbm file. A truncated JPEG, or an original over 16,384 pixels a side or 100 megapixels, is refused.
- `rectify` in the settings: a photograph's `corners` pulled square (bilinear sampling, edge pixels repeated), its `levelled` black and white points, as ImageMagick's `-level`, and its `saturation`, as `-modulate 100,S`. Levels and saturation are read to a hundredth of a percent; the corners must be convex and clockwise, and saturation at most 1,000%.
- The rectified picture resized to the `blocks` size, and to the `key` size when there is one, with a Lanczos3 filter in fixed point, written as the stages `3-blocks-sized.ppm` and `3-key-sized.ppm`. The `blocks` and `key` sizes are refused over 16,384 pixels a side or 100 megapixels.
