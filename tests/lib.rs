//! Tests using the public library interface.

use lib::{SymbolicateStacks, config::*};
use serde_json::{Value, json};

async fn test_symbolicate(input: String, expected_output: Value) {
    dbg!(&input);
    let symbolicator = SymbolicateStacks::new(Config::default()).unwrap();
    let output = symbolicator
        .symbolicate(input)
        .await
        .expect("failed to symbolicate");
    // Parse the output to do a JSON comparison (mainly so object key order doesn't matter)
    let output: Value = output.parse().expect("invalid JSON output");
    assert_eq!(output, expected_output);
}

fn stack_traces_output() -> Value {
    json!({
      "reason": "EXCEPTION_BREAKPOINT",
      "crashing_thread": 0,
      "threads": [
        {
          "frames": [
            {
              "offset": "0x000000001260a399",
              "module": "xul.dll",
              "module_offset": "0x0000000002d5a399"
            },
            {
              "offset": "0x0000000010f86cae",
              "module": "xul.dll",
              "module_offset": "0x00000000016d6cae"
            },
            {
              "offset": "0x00000000145679de",
              "module": "xul.dll",
              "module_offset": "0x0000000004cb79de"
            },
            {
              "offset": "0x0000000014565241",
              "module": "xul.dll",
              "module_offset": "0x0000000004cb5241"
            },
            {
              "offset": "0x0000000010683f5e",
              "module": "xul.dll",
              "module_offset": "0x0000000000dd3f5e"
            },
            {
              "offset": "0x00000000106840b6",
              "module": "xul.dll",
              "module_offset": "0x0000000000dd40b6"
            },
            {
              "offset": "0x00000000110ac88f",
              "module": "xul.dll",
              "module_offset": "0x00000000017fc88f"
            },
            {
              "offset": "0x0000000011a0512a",
              "module": "xul.dll",
              "module_offset": "0x000000000215512a"
            },
            {
              "offset": "0x00000000114daa51",
              "module": "xul.dll",
              "module_offset": "0x0000000001c2aa51"
            },
            {
              "offset": "0x00000000110d2dcc",
              "module": "xul.dll",
              "module_offset": "0x0000000001822dcc"
            },
            {
              "offset": "0x0000000010f455d9",
              "module": "xul.dll",
              "module_offset": "0x00000000016955d9"
            },
            {
              "offset": "0x0000000010f58ab3",
              "module": "xul.dll",
              "module_offset": "0x00000000016a8ab3"
            },
            {
              "offset": "0x000000000f8dd87e",
              "module": "xul.dll",
              "module_offset": "0x000000000002d87e"
            },
            {
              "offset": "0x000000000f8dd7ee",
              "module": "xul.dll",
              "module_offset": "0x000000000002d7ee"
            },
            {
              "offset": "0x000000000f93dd04",
              "module": "xul.dll",
              "module_offset": "0x000000000008dd04"
            },
            {
              "offset": "0x000000000f93db96",
              "module": "xul.dll",
              "module_offset": "0x000000000008db96"
            },
            {
              "offset": "0x0000000014b75e6c",
              "module": "xul.dll",
              "module_offset": "0x00000000052c5e6c"
            },
            {
              "offset": "0x0000000011ed2160",
              "module": "xul.dll",
              "module_offset": "0x0000000002622160"
            },
            {
              "offset": "0x0000000011e74d1c",
              "module": "xul.dll",
              "module_offset": "0x00000000025c4d1c"
            },
            {
              "offset": "0x0000000011e749bb",
              "module": "xul.dll",
              "module_offset": "0x00000000025c49bb"
            },
            {
              "offset": "0x0000000011e74940",
              "module": "xul.dll",
              "module_offset": "0x00000000025c4940"
            },
            {
              "offset": "0x0000000000ea5745",
              "module": "firefox.exe",
              "module_offset": "0x0000000000005745"
            },
            {
              "offset": "0x0000000000ed18fe",
              "module": "firefox.exe",
              "module_offset": "0x00000000000318fe"
            },
            {
              "offset": "0x00000000769cd828",
              "module": "kernel32.dll",
              "module_offset": "0x000000000001d828"
            },
            {
              "offset": "0x00000000772c254c",
              "module": "ntdll.dll",
              "module_offset": "0x000000000002254c"
            },
            {
              "offset": "0x00000000772c2520",
              "module": "ntdll.dll",
              "module_offset": "0x0000000000022520"
            }
          ]
        }
      ]
    })
}

#[tokio::test]
async fn test_stack_traces() {
    let input = json!({
      "crash_address": "0x1260a399",
      "crash_thread": 0,
      "crash_type": "EXCEPTION_BREAKPOINT",
      "main_module": 0,
      "modules": [
        {
          "base_address": "0xea0000",
          "code_id": "6a8ec3be137000",
          "debug_file": "firefox.pdb",
          "debug_id": "7BD6B2B30D0F89554C4C44205044422E1",
          "end_address": "0xfd7000",
          "filename": "firefox.exe",
          "version": "155.0.0.1229"
        },
        {
          "base_address": "0xf8b0000",
          "code_id": "6a8ec3ec98f4000",
          "end_address": "0x191a4000",
          "filename": "xul.dll",
          "version": "155.0.0.1229"
        },
        {
          "base_address": "0x769b0000",
          "code_id": "e50922789d000",
          "debug_file": "kernel32.pdb",
          "debug_id": "2036C2DF985F0B2A0EAED37F2E897EC41",
          "end_address": "0x76a4d000",
          "filename": "kernel32.dll",
          "version": "10.0.19041.5915"
        },
        {
          "base_address": "0x772a0000",
          "code_id": "5f1a1fa519f000",
          "debug_file": "ntdll.pdb",
          "debug_id": "EBAE1381C11394FF20DD5EFC34E32FD91",
          "end_address": "0x7743f000",
          "filename": "ntdll.dll",
          "version": "10.0.19041.6456"
        }
      ],
      "threads": [
        {
          "frames": [
            {
              "ip": "0x1260a399",
              "module_index": 1,
              "trust": "context"
            },
            {
              "ip": "0x10f86cae",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x145679de",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x14565241",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x10683f5e",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x106840b6",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x110ac88f",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11a0512a",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x114daa51",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x110d2dcc",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x10f455d9",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x10f58ab3",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf8dd87e",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf8dd7ee",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf93dd04",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf93db96",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x14b75e6c",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11ed2160",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11e74d1c",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11e749bb",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11e74940",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xea5745",
              "module_index": 0,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xed18fe",
              "module_index": 0,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x769cd828",
              "module_index": 2,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x772c254c",
              "module_index": 3,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x772c2520",
              "module_index": 3,
              "trust": "frame_pointer"
            }
          ]
        }
      ]
    });
    test_symbolicate(input.to_string(), stack_traces_output()).await;
}

#[tokio::test]
async fn test_crash_annotations() {
    let stack_traces = json!({
      "crash_address": "0x1260a399",
      "crash_thread": 0,
      "crash_type": "EXCEPTION_BREAKPOINT",
      "main_module": 0,
      "modules": [
        {
          "base_address": "0xea0000",
          "code_id": "6a8ec3be137000",
          "debug_file": "firefox.pdb",
          "debug_id": "7BD6B2B30D0F89554C4C44205044422E1",
          "end_address": "0xfd7000",
          "filename": "firefox.exe",
          "version": "155.0.0.1229"
        },
        {
          "base_address": "0xf8b0000",
          "code_id": "6a8ec3ec98f4000",
          "end_address": "0x191a4000",
          "filename": "xul.dll",
          "version": "155.0.0.1229"
        },
        {
          "base_address": "0x769b0000",
          "code_id": "e50922789d000",
          "debug_file": "kernel32.pdb",
          "debug_id": "2036C2DF985F0B2A0EAED37F2E897EC41",
          "end_address": "0x76a4d000",
          "filename": "kernel32.dll",
          "version": "10.0.19041.5915"
        },
        {
          "base_address": "0x772a0000",
          "code_id": "5f1a1fa519f000",
          "debug_file": "ntdll.pdb",
          "debug_id": "EBAE1381C11394FF20DD5EFC34E32FD91",
          "end_address": "0x7743f000",
          "filename": "ntdll.dll",
          "version": "10.0.19041.6456"
        }
      ],
      "threads": [
        {
          "frames": [
            {
              "ip": "0x1260a399",
              "module_index": 1,
              "trust": "context"
            },
            {
              "ip": "0x10f86cae",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x145679de",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x14565241",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x10683f5e",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x106840b6",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x110ac88f",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11a0512a",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x114daa51",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x110d2dcc",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x10f455d9",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x10f58ab3",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf8dd87e",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf8dd7ee",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf93dd04",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xf93db96",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x14b75e6c",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11ed2160",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11e74d1c",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11e749bb",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x11e74940",
              "module_index": 1,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xea5745",
              "module_index": 0,
              "trust": "frame_pointer"
            },
            {
              "ip": "0xed18fe",
              "module_index": 0,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x769cd828",
              "module_index": 2,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x772c254c",
              "module_index": 3,
              "trust": "frame_pointer"
            },
            {
              "ip": "0x772c2520",
              "module_index": 3,
              "trust": "frame_pointer"
            }
          ]
        }
      ]
    });
    let input = json!({
      "StackTraces": stack_traces.to_string()
    });
    test_symbolicate(input.to_string(), stack_traces_output()).await;
}

#[tokio::test]
async fn test_minidump_stackwalk_output() {
    let input = json!({
      "crash_info": {
        "address": "0x1260a399",
        "crashing_thread": 0,
        "type": "EXCEPTION_BREAKPOINT",
      },
      "modules": [
        {
          "base_address": "0xea0000",
          "code_id": "6a8ec3be137000",
          "debug_file": "firefox.pdb",
          "debug_id": "7BD6B2B30D0F89554C4C44205044422E1",
          "end_address": "0xfd7000",
          "filename": "firefox.exe",
          "version": "155.0.0.1229"
        },
        {
          "base_address": "0xf8b0000",
          "code_id": "6a8ec3ec98f4000",
          "end_address": "0x191a4000",
          "filename": "xul.dll",
          "version": "155.0.0.1229"
        },
        {
          "base_address": "0x769b0000",
          "code_id": "e50922789d000",
          "debug_file": "kernel32.pdb",
          "debug_id": "2036C2DF985F0B2A0EAED37F2E897EC41",
          "end_address": "0x76a4d000",
          "filename": "kernel32.dll",
          "version": "10.0.19041.5915"
        },
        {
          "base_address": "0x772a0000",
          "code_id": "5f1a1fa519f000",
          "debug_file": "ntdll.pdb",
          "debug_id": "EBAE1381C11394FF20DD5EFC34E32FD91",
          "end_address": "0x7743f000",
          "filename": "ntdll.dll",
          "version": "10.0.19041.6456"
        }
      ],
      "threads": [
        {
          "frames": [
            {
              "offset": "0x1260a399",
              "module": "xul.dll",
              "trust": "context"
            },
            {
              "offset": "0x10f86cae",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x145679de",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x14565241",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x10683f5e",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x106840b6",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x110ac88f",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x11a0512a",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x114daa51",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x110d2dcc",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x10f455d9",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x10f58ab3",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0xf8dd87e",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0xf8dd7ee",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0xf93dd04",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0xf93db96",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x14b75e6c",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x11ed2160",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x11e74d1c",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x11e749bb",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x11e74940",
              "module": "xul.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0xea5745",
              "module": "firefox.exe",
              "trust": "frame_pointer"
            },
            {
              "offset": "0xed18fe",
              "module": "firefox.exe",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x769cd828",
              "module": "kernel32.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x772c254c",
              "module": "ntdll.dll",
              "trust": "frame_pointer"
            },
            {
              "offset": "0x772c2520",
              "module": "ntdll.dll",
              "trust": "frame_pointer"
            }
          ]
        }
      ]
    });
    test_symbolicate(input.to_string(), stack_traces_output()).await;
}
