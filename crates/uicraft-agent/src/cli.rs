//! **CLI Dispatcher** siêu gọn (0 dependency ngoài) cho Pi Agent (`bash`) và CI/CD scripting.
//!
//! Các lệnh chuẩn hóa:
//! - `snapshot [--pretty]`
//! - `observe [--reset] [--pretty]`
//! - `query [--role <role>] [--text <substr>] [--enabled]`
//! - `act <ref> click|focus|increment|decrement [--confirm]`
//! - `act <ref> set-value <f64> [--confirm]`
//! - `act <ref> set-text <text> [--confirm]`
//! - `act-json '<ActStep JSON>'`

use crate::{
    ActStep, AgentAction, AgentObserver, AgentQuery, AgentTarget, act, parse_role_name, query,
    snapshot,
};

/// Phân tích & thực thi 1 lệnh CLI trên bất kỳ [`AgentTarget`] nào (stateless), trả về chuỗi JSON chuẩn.
pub fn dispatch_cli_args<T: AgentTarget>(target: &mut T, args: &[&str]) -> Result<String, String> {
    dispatch_cli_args_with_observer(target, None, args)
}

/// Phân tích & thực thi 1 lệnh CLI kèm [`AgentObserver`] để hỗ trợ `observe [--reset] [--pretty]` dạng delta.
pub fn dispatch_cli_args_with_observer<T: AgentTarget>(
    target: &mut T,
    observer: Option<&mut AgentObserver>,
    args: &[&str],
) -> Result<String, String> {
    let Some((&cmd, rest)) = args.split_first() else {
        return Err(
            "Usage: snapshot [--pretty] | observe [--reset] [--pretty] | query [--role R] [--text T] [--enabled] | act <ref> <op> [...] | act-json <json>"
                .to_string(),
        );
    };

    match cmd {
        "snapshot" => {
            let pretty = rest.contains(&"--pretty");
            let snap = snapshot(target).map_err(|e| e.to_string())?;
            Ok(if pretty {
                snap.to_json_pretty()
            } else {
                snap.to_json_compact()
            })
        }
        "observe" => {
            let pretty = rest.contains(&"--pretty");
            let reset = rest.contains(&"--reset");
            let mut ephemeral = AgentObserver::new();
            let obs = observer.unwrap_or(&mut ephemeral);
            if reset {
                obs.reset();
            }
            let delta = obs.observe(target).map_err(|e| e.to_string())?;
            Ok(if pretty {
                delta.to_json_pretty()
            } else {
                delta.to_json_compact()
            })
        }
        "query" => {
            let mut filter = AgentQuery::default();
            let mut i = 0;
            while i < rest.len() {
                match rest[i] {
                    "--role" => {
                        let val = rest
                            .get(i + 1)
                            .ok_or_else(|| "Thiếu giá trị sau `--role`".to_string())?;
                        filter.role = Some(
                            parse_role_name(val)
                                .ok_or_else(|| format!("Role không hợp lệ: `{val}`"))?,
                        );
                        i += 2;
                    }
                    "--text" => {
                        let val = rest
                            .get(i + 1)
                            .ok_or_else(|| "Thiếu giá trị sau `--text`".to_string())?;
                        filter.text = Some((*val).to_string());
                        i += 2;
                    }
                    "--enabled" => {
                        filter.only_enabled = true;
                        i += 1;
                    }
                    other => return Err(format!("Tham số query không hợp lệ: `{other}`")),
                }
            }
            let found = query(target, &filter).map_err(|e| e.to_string())?;
            serde_json::to_string(&found).map_err(|e| e.to_string())
        }
        "act-json" => {
            let raw = rest
                .first()
                .ok_or_else(|| "Thiếu chuỗi JSON sau `act-json`".to_string())?;
            let step: ActStep =
                serde_json::from_str(raw).map_err(|e| format!("JSON ActStep lỗi: {e}"))?;
            let outcome = act(target, step).map_err(|e| e.to_string())?;
            serde_json::to_string(&outcome).map_err(|e| e.to_string())
        }
        "act" => {
            let ref_id = *rest
                .first()
                .ok_or_else(|| "Thiếu `<ref>` cho lệnh `act`".to_string())?;
            let op = *rest.get(1).ok_or_else(|| {
                "Thiếu `<op>` (click|focus|increment|decrement|set-value|set-text)".to_string()
            })?;
            let tail = &rest[2..];
            let confirmed = tail.contains(&"--confirm");

            let action = match op {
                "click" => AgentAction::Click,
                "focus" => AgentAction::Focus,
                "increment" => AgentAction::Increment,
                "decrement" => AgentAction::Decrement,
                "set-value" | "set_value" => {
                    let raw = tail
                        .iter()
                        .copied()
                        .find(|s| *s != "--confirm")
                        .ok_or_else(|| "Thiếu `<f64>` cho `set-value`".to_string())?;
                    let value: f64 = raw
                        .parse()
                        .map_err(|_| format!("Số không hợp lệ cho `set-value`: `{raw}`"))?;
                    AgentAction::SetValue { value }
                }
                "set-text" | "set_text" => {
                    let text = tail
                        .iter()
                        .copied()
                        .find(|s| *s != "--confirm")
                        .ok_or_else(|| "Thiếu `<text>` cho `set-text`".to_string())?;
                    AgentAction::SetText {
                        text: text.to_string(),
                    }
                }
                other => return Err(format!("Hành động `act` không hợp lệ: `{other}`")),
            };

            let outcome = act(
                target,
                ActStep {
                    ref_id: ref_id.to_string(),
                    action,
                    confirmed,
                },
            )
            .map_err(|e| e.to_string())?;
            serde_json::to_string(&outcome).map_err(|e| e.to_string())
        }
        other => Err(format!("Lệnh không hỗ trợ: `{other}`")),
    }
}
