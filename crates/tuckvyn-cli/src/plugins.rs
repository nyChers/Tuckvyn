//! `tuckvyn plugins list|enable|disable|test` implementation.
//!
//! The command is a thin shell over the application-layer plugin facade
//! ([`tuckvyn_app::plugins`], [`tuckvyn_app::set_plugin_enabled`],
//! [`tuckvyn_app::test_plugin`]); the same functions back the desktop GUI.
//!
//! Exit codes: `list`, `enable` and `disable` return 0 on success; `test`
//! returns 0 when the plugin passed and 3 (`EXIT_PARTIAL`, like `tuckvyn test`)
//! when the plugin answered but the test failed. Errors carry a stable
//! `E_PLUGIN_*` code on stderr and exit with 1.

use std::path::PathBuf;

use clap::{Args, Subcommand};
use serde_json::{Value, json};
use tuckvyn_app::{
    PluginError, PluginInfo, PluginTestReport, plugins as list_plugins, set_plugin_enabled,
    test_plugin,
};

use crate::{CliFailure, EXIT_OK, EXIT_PARTIAL};

#[derive(Args, Debug)]
pub struct PluginsArgs {
    #[command(subcommand)]
    pub command: PluginsCommand,
}

#[derive(Subcommand, Debug)]
pub enum PluginsCommand {
    /// List built-in and discovered external plugins
    List(PluginsListArgs),
    /// Enable an external plugin and persist the choice
    Enable(PluginsToggleArgs),
    /// Disable an external plugin and persist the choice
    Disable(PluginsToggleArgs),
    /// Test a plugin (handshake for external plugins, format routing for built-in entries)
    Test(PluginsTestArgs),
}

#[derive(Args, Debug)]
pub struct PluginsListArgs {
    /// Print the plugin list as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct PluginsToggleArgs {
    /// Plugin id (for example `sample-tar-lister`)
    #[arg(value_name = "ID")]
    pub id: String,
    /// Print the result as JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Args, Debug)]
pub struct PluginsTestArgs {
    /// Plugin id (for example `sample-tar-lister` or `builtin.zip`)
    #[arg(value_name = "ID")]
    pub id: String,
    /// Archive to probe with the plugin (optional; built-in entries check routing)
    #[arg(long, value_name = "ARCHIVE")]
    pub archive: Option<PathBuf>,
    /// Print the result as JSON
    #[arg(long)]
    pub json: bool,
}

impl CliFailure {
    /// Map a plugin-layer error to a CLI failure carrying its stable
    /// `E_PLUGIN_*` code.
    pub fn from_plugin(error: &PluginError) -> Self {
        Self {
            code: Some(error.code().to_owned()),
            message: error.to_string(),
        }
    }
}

fn plugin_json(info: &PluginInfo) -> Value {
    json!({
        "id": info.id,
        "name": info.name,
        "version": info.version,
        "kind": info.kind,
        "capabilities": info.capabilities,
        "enabled": info.enabled,
        "source": info.source,
        "abi_ok": info.abi_ok,
    })
}

const HEADERS: [&str; 8] = [
    "ID",
    "NAME",
    "VERSION",
    "KIND",
    "ENABLED",
    "ABI",
    "SOURCE",
    "CAPABILITIES",
];

fn render_plugin_list(infos: &[PluginInfo], json_output: bool) -> String {
    if json_output {
        let plugins: Vec<Value> = infos.iter().map(plugin_json).collect();
        return serde_json::to_string_pretty(&json!({ "plugins": plugins }))
            .unwrap_or_else(|_| "{\"plugins\":[]}".to_owned());
    }

    let rows: Vec<[String; 8]> = infos
        .iter()
        .map(|info| {
            [
                info.id.clone(),
                info.name.clone(),
                info.version.clone(),
                info.kind.clone(),
                if info.enabled { "yes" } else { "no" }.to_owned(),
                if info.abi_ok { "ok" } else { "mismatch" }.to_owned(),
                info.source.clone(),
                info.capabilities.clone(),
            ]
        })
        .collect();
    let mut widths = [0usize; 8];
    for (index, header) in HEADERS.iter().enumerate() {
        widths[index] = header.len();
    }
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.chars().count());
        }
    }

    let mut out = String::new();
    let header_cells: [String; 8] = std::array::from_fn(|index| HEADERS[index].to_owned());
    push_row(&mut out, &header_cells, &widths);
    for row in &rows {
        push_row(&mut out, row, &widths);
    }
    out.trim_end_matches('\n').to_owned()
}

fn push_row(out: &mut String, cells: &[String; 8], widths: &[usize; 8]) {
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            out.push_str("  ");
        }
        out.push_str(cell);
        if index + 1 < cells.len() {
            let padding = widths[index].saturating_sub(cell.chars().count());
            for _ in 0..padding {
                out.push(' ');
            }
        }
    }
    out.push('\n');
}

fn render_toggle(id: &str, enabled: bool, json_output: bool) -> String {
    if json_output {
        return json!({ "id": id, "enabled": enabled }).to_string();
    }
    format!(
        "plugin '{id}' {}",
        if enabled { "enabled" } else { "disabled" }
    )
}

fn render_test_report(report: &PluginTestReport, json_output: bool) -> String {
    if json_output {
        return json!({
            "id": report.id,
            "ok": report.ok,
            "message": report.message,
        })
        .to_string();
    }
    format!(
        "plugin '{}': {} - {}",
        report.id,
        if report.ok { "OK" } else { "FAILED" },
        report.message
    )
}

/// Execute `tuckvyn plugins ...`.
pub fn run_plugins(args: &PluginsArgs) -> Result<u8, CliFailure> {
    match &args.command {
        PluginsCommand::List(list) => {
            let infos = list_plugins().map_err(|error| CliFailure::from_plugin(&error))?;
            println!("{}", render_plugin_list(&infos, list.json));
            Ok(EXIT_OK)
        }
        PluginsCommand::Enable(toggle) => {
            set_plugin_enabled(&toggle.id, true)
                .map_err(|error| CliFailure::from_plugin(&error))?;
            println!("{}", render_toggle(&toggle.id, true, toggle.json));
            Ok(EXIT_OK)
        }
        PluginsCommand::Disable(toggle) => {
            set_plugin_enabled(&toggle.id, false)
                .map_err(|error| CliFailure::from_plugin(&error))?;
            println!("{}", render_toggle(&toggle.id, false, toggle.json));
            Ok(EXIT_OK)
        }
        PluginsCommand::Test(test) => {
            let report = test_plugin(&test.id, test.archive.as_deref())
                .map_err(|error| CliFailure::from_plugin(&error))?;
            println!("{}", render_test_report(&report, test.json));
            Ok(if report.ok { EXIT_OK } else { EXIT_PARTIAL })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Cli, Command};
    use clap::Parser;

    fn parse(argv: &[&str]) -> Cli {
        Cli::try_parse_from(argv).unwrap_or_else(|e| panic!("parse failed for {argv:?}: {e}"))
    }

    #[test]
    fn parses_plugins_subcommands() {
        let Command::Plugins(args) = parse(&["tuckvyn", "plugins", "list", "--json"]).command
        else {
            panic!("not plugins")
        };
        let PluginsCommand::List(list) = args.command else {
            panic!("not list")
        };
        assert!(list.json);

        let Command::Plugins(args) =
            parse(&["tuckvyn", "plugins", "enable", "sample-tar-lister"]).command
        else {
            panic!("not plugins")
        };
        let PluginsCommand::Enable(toggle) = args.command else {
            panic!("not enable")
        };
        assert_eq!(toggle.id, "sample-tar-lister");
        assert!(!toggle.json);

        let Command::Plugins(args) =
            parse(&["tuckvyn", "plugins", "disable", "ext", "--json"]).command
        else {
            panic!("not plugins")
        };
        let PluginsCommand::Disable(toggle) = args.command else {
            panic!("not disable")
        };
        assert_eq!(toggle.id, "ext");
        assert!(toggle.json);

        let Command::Plugins(args) = parse(&[
            "tuckvyn",
            "plugins",
            "test",
            "sample-tar-lister",
            "--archive",
            "a.tar",
        ])
        .command
        else {
            panic!("not plugins")
        };
        let PluginsCommand::Test(test) = args.command else {
            panic!("not test")
        };
        assert_eq!(test.id, "sample-tar-lister");
        assert_eq!(test.archive, Some(PathBuf::from("a.tar")));
        assert!(!test.json);
    }

    #[test]
    fn plugins_subcommands_require_an_id_and_a_known_action() {
        assert!(Cli::try_parse_from(["tuckvyn", "plugins"]).is_err());
        assert!(Cli::try_parse_from(["tuckvyn", "plugins", "enable"]).is_err());
        assert!(Cli::try_parse_from(["tuckvyn", "plugins", "disable"]).is_err());
        assert!(Cli::try_parse_from(["tuckvyn", "plugins", "test"]).is_err());
        assert!(Cli::try_parse_from(["tuckvyn", "plugins", "bogus"]).is_err());
        assert!(Cli::try_parse_from(["tuckvyn", "plugins", "list", "--bogus"]).is_err());
    }

    #[test]
    fn renders_text_and_json_consistently() {
        let infos = vec![
            PluginInfo {
                id: "builtin.zip".to_owned(),
                name: "ZIP".to_owned(),
                version: "0.1.0-alpha.1".to_owned(),
                kind: "archive".to_owned(),
                capabilities: "read,list,extract".to_owned(),
                enabled: true,
                source: "builtin".to_owned(),
                abi_ok: true,
            },
            PluginInfo {
                id: "ext".to_owned(),
                name: "External".to_owned(),
                version: "1.0.0".to_owned(),
                kind: "archive".to_owned(),
                capabilities: "read,list".to_owned(),
                enabled: false,
                source: "user:/tmp/plugins/ext".to_owned(),
                abi_ok: false,
            },
        ];

        let text = render_plugin_list(&infos, false);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].starts_with("ID"), "{text}");
        assert!(lines[1].contains("builtin.zip"), "{text}");
        assert!(lines[1].contains("yes"), "{text}");
        assert!(lines[1].contains("ok"), "{text}");
        assert!(lines[2].contains("ext"), "{text}");
        assert!(lines[2].contains("no"), "{text}");
        assert!(lines[2].contains("mismatch"), "{text}");
        assert!(lines.iter().all(|line| !line.ends_with(' ')), "{text:?}");

        let json_text = render_plugin_list(&infos, true);
        let value: Value = serde_json::from_str(&json_text).unwrap();
        assert_eq!(value["plugins"].as_array().unwrap().len(), 2);
        assert_eq!(value["plugins"][0]["id"], "builtin.zip");
        assert_eq!(value["plugins"][0]["enabled"], true);
        assert_eq!(value["plugins"][0]["abi_ok"], true);
        assert_eq!(value["plugins"][1]["enabled"], false);
        assert_eq!(value["plugins"][1]["abi_ok"], false);
        assert_eq!(value["plugins"][1]["source"], "user:/tmp/plugins/ext");

        assert_eq!(render_toggle("ext", true, false), "plugin 'ext' enabled");
        assert_eq!(render_toggle("ext", false, false), "plugin 'ext' disabled");
        let value: Value = serde_json::from_str(&render_toggle("ext", true, true)).unwrap();
        assert_eq!(value, json!({ "id": "ext", "enabled": true }));

        let ok = PluginTestReport {
            id: "ext".to_owned(),
            ok: true,
            message: "handshake succeeded".to_owned(),
        };
        assert_eq!(
            render_test_report(&ok, false),
            "plugin 'ext': OK - handshake succeeded"
        );
        let value: Value = serde_json::from_str(&render_test_report(&ok, true)).unwrap();
        assert_eq!(value["ok"], true);
        let failed = PluginTestReport {
            id: "ext".to_owned(),
            ok: false,
            message: "no".to_owned(),
        };
        assert!(render_test_report(&failed, false).contains("FAILED"));
    }

    #[test]
    fn plugin_errors_map_to_cli_failures_with_stable_codes() {
        let failure = CliFailure::from_plugin(&PluginError::BuiltinImmutable("builtin.zip".into()));
        assert_eq!(failure.code.as_deref(), Some("E_PLUGIN_BUILTIN"));
        assert!(
            failure.render().contains("E_PLUGIN_BUILTIN"),
            "{}",
            failure.render()
        );
        let failure = CliFailure::from_plugin(&PluginError::Disabled("ext".into()));
        assert_eq!(failure.code.as_deref(), Some("E_PLUGIN_DISABLED"));
        assert!(failure.render().contains("E_PLUGIN_DISABLED"));
    }
}
