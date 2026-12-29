## [Unreleased]

## [0.7.0] - 2026-12-29
- Add `frame_count` to each `threads` object with a count of the top-level frames.
- Add `frame` to each `frames` object, with the frame index.
- Add `missing_symbols` to each `frames` object if symbols were missing. This is redundant with
  `function`, however we add it to keep the format similar to that of `minidump-stackwalk`.
- Forward additional keys in both `threads` and `frames` objects.
- Change the `inlines` entries to only include `function`, `file`, and `line`. The other information
  was redundant with the original frame.
- Change the output pointer formatted width to match the architecture pointer size, when known.

## [0.6.0] - 2026-12-08
- If a symbol file fails to load, continue to process other frames. Previously, this would prevent
  any frames from being returned.
- Nest inline frames in the `inlines` field for top-level frames in the output. Previously, these
  inline frames would not be nested, and would instead appear before the top-level frame (where they
  would be in the call stack if they hadn't been inlined).
- Change the input/output format of the program. Now, the input may be the _content_ of the
  `StackTraces` annotation or, the output from `minidump-stackwalk` (which are very similar
  formats).  A crash annotations file (with the `StackTraces` key) is still supported.  The output
  now only contains the fields relevant to signature genration: `reason`, `crashing_thread`, and
  `threads`.

## [0.5.0] - 2026-12-02
- Add a `symbolicate.only_crashing_thread` configuration value, and default to always symbolicating
  all threads.
- Add a `symbolicate.frame_limit` configuration value for configuring the frame limits at runtime.
  These values were previously hard-coded. The default value matches the previous behavior.

## [0.4.0] - 2026-11-20
- Allow configuration to be passed on the command line.
- Update the locked rustls version to address vulnerabilities.
- Add a `--version` flag.

## [0.3.0] - 2026-11-16
- Output the full error chain details on failure.
- Make `OOMAllocationSize` parsing more permissive, allowing a number or a string.

## [0.2.0] - 2026-10-02
- Reorganize example code into a subdirectory.
- Change to a standalone execution mode.
- Change caching to a purely fs-based approach to simplify concurrent access of multiple standalone
  programs.
- Forward report-only annotations that are relevant for siggen.

## [0.1.0] - 2026-09-02
- Initial release.

[Unreleased]: https://github.com/mozilla/symbolicate-stacks/compare/0.7.0...HEAD
[0.7.0]: https://github.com/mozilla/symbolicate-stacks/compare/0.6.0...0.7.0
[0.6.0]: https://github.com/mozilla/symbolicate-stacks/compare/0.5.0...0.6.0
[0.5.0]: https://github.com/mozilla/symbolicate-stacks/compare/0.4.0...0.5.0
[0.4.0]: https://github.com/mozilla/symbolicate-stacks/compare/0.3.0...0.4.0
[0.3.0]: https://github.com/mozilla/symbolicate-stacks/compare/0.2.0...0.3.0
[0.2.0]: https://github.com/mozilla/symbolicate-stacks/compare/0.1.0...0.2.0
[0.1.0]: https://github.com/mozilla/symbolicate-stacks/tree/0.1.0
