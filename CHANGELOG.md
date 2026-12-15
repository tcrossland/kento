# Changelog

All notable, user-facing changes. Format: Keep a Changelog; versions follow SemVer.

## [Unreleased]

### Added

- `kento pixels <settings.json> <original> -o <dir> --stages`: decodes a JPEG or PNG original and crops its `region`, writing each stage as a netpbm file. A truncated JPEG, or an original over 16,384 pixels a side or 100 megapixels, is refused.
