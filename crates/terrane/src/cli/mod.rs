//! Native CLI and MCP I/O glue invoking `plates/cli/.trn/bootstrap/cli.wasm`.

pub mod bootstrap_cmd;
pub mod cli_bridge;
pub mod cli_workspace;
pub mod command;
pub mod component_cmd;
pub mod init_cmd;
pub mod linked_cmd;
pub mod lint_cmd;
pub mod mcp;
pub mod mcp_bridge;
pub mod mcp_files;
pub mod oci_cmd;
pub mod openapi_cmd;
pub mod plate_cmd;
pub mod self_host_cmd;
pub mod serve_cmd;
pub mod spec_cmd;
pub mod test_cmd;
pub mod vm_report;
