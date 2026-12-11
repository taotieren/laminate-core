use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandEnvelope {
    pub schema_version: String,
    pub id: String,
    pub command: Command,
    pub params: Value,
    #[serde(default)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum Command {
    Health,
    ProjectInfo { path: String },
    NetlistExport { path: String },
    PcbNetlistExport { path: String },
    NetlistDiff { schematic: String, pcb: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    pub data: Value,
}
