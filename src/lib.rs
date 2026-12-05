use binaryninja::{
    binary_view::{BinaryView, BinaryViewBase, StringReference},
    command::{Command, register_command},
    interaction::{
        Form, FormInputField, MessageBoxButtonSet, MessageBoxIcon, run_progress_dialog,
        show_message_box,
    },
};
use parking_lot::Mutex;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
use tracing::{error, info};

struct FunctionStringAssociateCommand;

impl Command for FunctionStringAssociateCommand {
    fn action(&self, view: &BinaryView) {
        let mut form = Form::new_with_fields(
            "Function String Associate Settings",
            vec![
                FormInputField::Checkbox {
                    prompt: "Comment on function calls/references?".into(),
                    default: Some(false),
                    value: false,
                },
                FormInputField::Checkbox {
                    prompt: "Track indirect references (vtables)?".into(),
                    default: Some(true),
                    value: true,
                },
                FormInputField::Checkbox {
                    prompt: "Add summary comments to function starts?".into(),
                    default: Some(true),
                    value: true,
                },
            ],
        );

        if !form.prompt() {
            return;
        }

        let comment_on_refs = match &form.fields[0] {
            FormInputField::Checkbox { value, .. } => *value,
            _ => false,
        };

        let track_indirect = match &form.fields[1] {
            FormInputField::Checkbox { value, .. } => *value,
            _ => false,
        };

        let add_summary = match &form.fields[2] {
            FormInputField::Checkbox { value, .. } => *value,
            _ => false,
        };

        info!("Starting Function String Associate...");

        let functions = Arc::new(Mutex::new(HashMap::new()));
        let strings = view.strings().into_iter().collect::<Vec<StringReference>>();

        let closure_functions = functions.clone();

        let result = run_progress_dialog("Associating strings...", true, move |progress| {
            for (i, s) in strings.iter().enumerate() {
                if progress(i, strings.len()).is_err() {
                    return;
                }

                if let Some(segment) = view.segment_at(s.start) {
                    if segment.executable() && view.view_type() != "Raw" {
                        continue;
                    }
                }

                if !view.functions_at(s.start).is_empty() {
                    continue;
                }

                let mut buf = vec![0u8; s.length];

                if view.read(&mut buf, s.start) != s.length {
                    continue;
                }

                let content = String::from_utf8_lossy(&buf).trim_matches('\0').to_owned();

                if content.is_empty() {
                    continue;
                }

                // direct code references
                for code_ref in &view.code_refs_to_addr(s.start) {
                    if let Some(func) = &code_ref.func {
                        closure_functions
                            .lock()
                            .entry(func.start())
                            .or_insert_with(|| (func.clone(), HashSet::new()))
                            .1
                            .insert(content.clone());

                        if comment_on_refs {
                            let comment = format!("string: {content:?}");

                            if let Some(c) =
                                merge_comment(&func.comment_at(code_ref.address), &comment)
                            {
                                func.set_comment_at(code_ref.address, &c);
                            }
                        }
                    }
                }

                // indirect references
                if track_indirect {
                    for data_ref in &view.data_refs_to_addr(s.start) {
                        for code_ref in &view.code_refs_to_addr(data_ref.address) {
                            if let Some(func) = &code_ref.func {
                                closure_functions
                                    .lock()
                                    .entry(func.start())
                                    .or_insert_with(|| (func.clone(), HashSet::new()))
                                    .1
                                    .insert(content.clone());
                            }
                        }
                    }
                }
            }
        });

        if result.is_err() {
            info!("Cancelled by user.");
            return;
        }

        let function_map = functions.lock();

        if function_map.is_empty() {
            info!("No associations found.");

            show_message_box(
                "Function String Associate",
                "No associations found.",
                MessageBoxButtonSet::OKButtonSet,
                MessageBoxIcon::InformationIcon,
            );
            return;
        }

        info!("Applying comments to {} functions...", function_map.len());

        let mut total_string_count = 0;

        for (func_addr, (function, strings)) in function_map.iter() {
            let mut list = strings
                .iter()
                .map(|s| format!("{s:?}"))
                .collect::<Vec<String>>();

            list.sort();

            total_string_count += list.len();

            let comment = format!("strings: {}", list.join(", "));

            if add_summary {
                function.set_comment(&comment);

                // vtable / data-reference
                for data_ref in &view.data_refs_to_addr(*func_addr) {
                    let existing = view.comment_at(data_ref.address).unwrap_or_default();

                    if let Some(c) = merge_comment(&existing, &comment) {
                        view.set_comment_at(data_ref.address, &c);
                    }
                }
            }
        }

        let message = format!(
            "Found {total_string_count} string associations for {} functions.",
            function_map.len()
        );

        show_message_box(
            "Function String Associate",
            &message,
            MessageBoxButtonSet::OKButtonSet,
            MessageBoxIcon::InformationIcon,
        );

        info!("{message}");
        info!("Function String Associate complete.");
    }

    fn valid(&self, _view: &BinaryView) -> bool {
        true
    }
}

struct ClearFunctionStringAssociateCommand;

impl Command for ClearFunctionStringAssociateCommand {
    fn action(&self, view: &BinaryView) {
        info!("Clearing Function String Associate comments...");

        for func in &view.functions() {
            // function summary comment
            if let Some(stripped) = strip_plugin_comment(&func.comment()) {
                func.set_comment(&stripped);
            }

            // function code comments
            for c in func.comments().iter() {
                if let Some(stripped) = strip_plugin_comment(&c.comment) {
                    func.set_comment_at(c.addr, &stripped);
                }
            }
        }

        // data comments
        for (addr, comment) in view.comments() {
            if let Some(stripped) = strip_plugin_comment(&comment) {
                view.set_comment_at(addr, &stripped);
            }
        }

        info!("Clearing complete.");
    }

    fn valid(&self, _view: &BinaryView) -> bool {
        true
    }
}

pub fn merge_comment(existing: &str, new: &str) -> Option<String> {
    if existing.is_empty() {
        Some(new.to_owned())
    } else if existing.contains(new) {
        None
    } else {
        Some(format!("{existing}; {new}"))
    }
}

pub fn strip_plugin_comment(existing: &str) -> Option<String> {
    if existing.is_empty() {
        return None;
    }

    let mut parts: Vec<&str> = existing.split("; ").collect();
    let original_len = parts.len();

    parts.retain(|&p| !p.starts_with("string: ") && !p.starts_with("strings: "));

    if parts.len() == original_len {
        None
    } else {
        Some(parts.join("; "))
    }
}

#[must_use]
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "C" fn CorePluginInit() -> bool {
    binaryninja::tracing_init!("Function String Associate");

    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload();

        let message = if let Some(s) = payload.downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = payload.downcast_ref::<String>() {
            s.clone()
        } else {
            "Unknown panic".to_string()
        };

        let location = info
            .location()
            .map(|l| format!(" at {}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();

        let full_message = format!("Plugin panicked: {message}{location}");
        error!("{full_message}");

        show_message_box(
            "Function String Associate Panic",
            &full_message,
            MessageBoxButtonSet::OKButtonSet,
            MessageBoxIcon::ErrorIcon,
        );
    }));

    register_command(
        "Function String Associate\\Apply",
        "Associate strings with the functions that reference them",
        FunctionStringAssociateCommand,
    );

    register_command(
        "Function String Associate\\Clear",
        "Remove comments added by Function String Associate",
        ClearFunctionStringAssociateCommand,
    );
    true
}
