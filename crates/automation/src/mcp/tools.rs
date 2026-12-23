//! MCP tool definitions and input schemas returned by `tools/list`.

use serde_json::{Value, json};

/// The seven tools, with input schemas that follow the request spellings in [`crate::Request`]
/// and [`crate::SaveArgs`].
pub(super) fn tools() -> Value {
    let no_args = || json!({ "type": "object", "properties": {} });
    json!([
        {
            "name": "open",
            "description": "Open an audio file as the document.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string", "description": "The file to open." } },
                "required": ["path"],
            },
        },
        {
            "name": "select",
            "description": "Select a range of frames in the document.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "start": { "type": "integer", "minimum": 0, "description": "First frame." },
                    "end": { "type": "integer", "minimum": 0, "description": "End frame, exclusive." },
                },
                "required": ["start", "end"],
            },
        },
        {
            "name": "action",
            "description": "Run an action from the action table, such as edit.delete.",
            "inputSchema": {
                "type": "object",
                "properties": { "name": { "type": "string", "description": "The action's table name." } },
                "required": ["name"],
            },
        },
        {
            "name": "effect",
            "description": "Run an effect on the selection (or the whole document) with the settings given.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The effect's id, such as invert." },
                    "args": { "type": "string", "description": "Settings as key=value pairs separated by spaces." },
                },
                "required": ["name"],
            },
        },
        {
            "name": "state",
            "description": "Report the document: frames, channels, rate and selection.",
            "inputSchema": no_args(),
        },
        {
            "name": "save",
            "description": "Save the document. The format follows the path's extension; with no path, the opened file is written in place.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Where to save. Omit to save in place." },
                    "bits": { "type": "integer", "enum": [16, 24, 32], "description": "Integer sample size." },
                    "float": { "type": "boolean", "description": "Write 32-bit float samples (with bits 32 or none)." },
                    "aiff": { "type": "string", "enum": ["aiff", "aifc", "sowt"], "description": "AIFF kind for this save." },
                    "quality": { "type": "number", "minimum": -1, "maximum": 10, "description": "Ogg Vorbis quality." },
                    "meta": { "type": "boolean", "description": "Include markers and other metadata." },
                    "bitrate": { "type": "integer", "enum": [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320], "description": "MP3 bit rate in kbps." },
                },
            },
        },
        {
            "name": "list_effects",
            "description": "List the effects, with their ids and settings.",
            "inputSchema": no_args(),
        },
    ])
}
