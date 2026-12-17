# symbolicate-stacks

This program reads and symbolicates the content of the StackTraces annotation from crash pings and
reports. It provides output compatible with the [siggen schema][] so that, with additional keys
added, it may be fed directly into siggen to create a signature.

The program downloads symbol files to perform symbolication if they are missing, and caches them for
future use.

## Usage

`symbolicate-stacks` accepts the following arguments:

### `--config-file <FILE>`

Specify the config file to use. Defaults to `config.toml`.

### `--input-file <FILE>`

Specify the input file from which to read. Defaults to stdin.

### `--output-file <FILE>`

Specify the output file to which to write. Defaults to stdout.

### `--clean-cache [<BYTES>]`

Clean the cache, evicting entries to reduce usage to the given maximum size. If `<BYTES>` is
omitted, the size is read from the config file. On the command-line, the size may be suffixed by
`k`, `M`, `G`, or `T` to multiply the value.

### `[CONFIG]...`

Any additional arguments are treated as lines of TOML configuration. They are merged with the config
file (if any), taking precedence.

## Exit codes

- `0`: successful symbolication or cache cleanup
- `1`: failed symbolication (printing the error to stderr)
- `101`: fatal client error (printing panic details)

## Input

The input may be a JSON document matching the StackTraces crash annotation contents, or the output
of the minidump-stackwalk program. These formats are very similar, but do deviate slightly.

## Output

The output is a JSON document with keys compatible with the [siggen schema][]. Specifically, this
includes the `reason`, `crashing_thread`, and `threads` keys of the schema. The output also
includes:
- `frame_count` in `threads[]`, and forwards other keys;
- `frame` and `missing_symbols` in `threads[].frames[]`, and forwards other keys.

## Logging

Logs are sent to stderr. The log level can be changed by setting the `RUST_LOG` environment variable
to choose the log level and filtering (see the [env_logger docs][]).

## Configuration

Symbolication is configured with a TOML file, through the `--config-file` command-line argument, and
with additional non-flag command-line arguments. If no config file is specified, `config.toml` is
used if it exists.

See [example/config.toml](example/config.toml) for a commented file showing all configuration options.

[siggen schema]: https://github.com/mozilla-services/socorro-siggen#signature-generation-crash-data-schema
[env_logger docs]: https://docs.rs/env_logger/latest/env_logger/index.html#enabling-logging
