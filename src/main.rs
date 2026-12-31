fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();

    // Handle agent/MCP subcommands when the `agent` feature is enabled.
    // These are checked before falling through to the regular CLI.
    let code = if let Some(cmd) = argv.first().map(String::as_str) {
        match cmd {
            "mcp" => {
                #[cfg(feature = "agent")]
                {
                    let rt = tokio::runtime::Runtime::new().unwrap_or_else(|e| {
                        eprintln!("pscaf: failed to create tokio runtime: {e}");
                        std::process::exit(1);
                    });
                    rt.block_on(pscaf_agent::mcp_server::serve_stdio())
                        .map(|()| 0)
                        .unwrap_or_else(|e| {
                            eprintln!("pscaf mcp serve: {e}");
                            1
                        })
                }
                #[cfg(not(feature = "agent"))]
                {
                    eprintln!(
                        "pscaf: agent/MCP support not enabled. Rebuild with --features agent."
                    );
                    1
                }
            }
            "agent" => {
                #[cfg(feature = "agent")]
                {
                    pscaf_agent::console::run_console(argv.get(2).map(|s| s.as_str()), None)
                }
                #[cfg(not(feature = "agent"))]
                {
                    eprintln!("pscaf: agent support not enabled. Rebuild with --features agent.");
                    1
                }
            }
            _ => pscaf_cli::run(),
        }
    } else {
        pscaf_cli::run()
    };

    std::process::exit(code);
}
