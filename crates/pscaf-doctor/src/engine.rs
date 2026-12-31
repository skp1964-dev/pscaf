//! The `pscaf doctor` runner.

use std::path::PathBuf;

use crate::context::{DoctorArgs, DoctorContext, Issue, Severity};
use crate::detect::{build_context, detect_stack};
use crate::stacks;

fn print_issues(issues: &[Issue]) {
    for issue in issues {
        let location = issue
            .path
            .as_ref()
            .map(|path| format!(" ({path})"))
            .unwrap_or_default();
        let hint = if issue.fixable { " [fixable]" } else { "" };
        println!(
            "  {} [{}] {}{location}{hint}",
            issue.severity.label(),
            issue.code,
            issue.message
        );
    }
}

/// Run doctor and return the process exit code.
pub fn run_doctor(args: &DoctorArgs) -> i32 {
    let registry = pscaf_templates::stacks::registry();
    let path = if args.path.is_empty() {
        "."
    } else {
        args.path.as_str()
    };
    let mut root = PathBuf::from(path);
    if !root.is_absolute() {
        root = std::env::current_dir().unwrap_or_default().join(root);
    }
    if !root.exists() || !root.is_dir() {
        eprintln!("pscaf doctor: not a directory: {}", root.display());
        return 1;
    }
    root = root.canonicalize().unwrap_or(root);

    let requested = args.stack.as_deref();
    let detected = detect_stack(&registry, &root, requested);
    let Some(stack) = detected.stack else {
        if !detected.candidates.is_empty() {
            eprintln!(
                "pscaf doctor: ambiguous stack in {}: {} (use --stack <name>)",
                root.display(),
                detected.candidates.join(", ")
            );
        } else {
            eprintln!(
                "pscaf doctor: could not detect a project stack in {} (use --stack <name>)",
                root.display()
            );
        }
        return 1;
    };

    let mut ctx = build_context(&root, &stack.name, &detected.source, requested.is_some());
    let diagnose = |ctx: &DoctorContext| -> Vec<Issue> { stacks::diagnose(ctx) };
    let issues = diagnose(&ctx);

    let via = match ctx.source.as_str() {
        "metadata" => "from [_.pscaf] metadata",
        "detected" => "detected from files",
        "option" => "from --stack",
        other => other,
    };
    println!(
        "pscaf doctor: {} (stack: {}, {via})",
        root.display(),
        stack.name
    );

    if issues.is_empty() {
        println!("✅ No issues found");
        return 0;
    }

    if !args.fix {
        print_issues(&issues);
        let has_errors = issues.iter().any(|issue| issue.severity == Severity::Error);
        if issues.iter().any(|issue| issue.fixable) {
            println!("Run 'pscaf doctor --fix' to repair safe issues.");
        }
        return if has_errors { 1 } else { 0 };
    }

    let mut fixed = 0;
    let mut failed = 0;
    for issue in &issues {
        if issue.fixable && issue.fix() {
            fixed += 1;
            println!("  🔧 fixed [{}] {}", issue.code, issue.message);
        } else if issue.fixable {
            failed += 1;
            println!("  ⚠️  could not fix [{}] {}", issue.code, issue.message);
        }
    }
    println!("Fixed {fixed} issue(s)");

    // Re-run diagnostics to report what remains.
    ctx = build_context(&root, &stack.name, &detected.source, requested.is_some());
    let remaining = diagnose(&ctx);
    if remaining.is_empty() {
        println!("✅ No issues found");
    } else {
        println!("Remaining issues:");
        print_issues(&remaining);
    }
    let has_errors = remaining
        .iter()
        .any(|issue| issue.severity == Severity::Error);
    if has_errors || failed > 0 {
        1
    } else {
        0
    }
}
