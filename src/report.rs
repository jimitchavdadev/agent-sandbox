use crate::config::ExecutionResult;

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn to_json(res: &ExecutionResult) -> String {
    let sig = match res.signal {
        Some(s) => s.to_string(),
        None => "null".to_string(),
    };
    format!(
        "{{\n  \"exit_code\": {},\n  \"signal\": {},\n  \"timed_out\": {},\n  \"duration_ms\": {},\n  \"stdout_truncated\": {},\n  \"stderr_truncated\": {},\n  \"cgroup_applied\": {},\n  \"cgroup_note\": {},\n  \"stdout\": {},\n  \"stderr\": {}\n}}",
        res.exit_code,
        sig,
        res.timed_out,
        res.duration_ms,
        res.stdout_truncated,
        res.stderr_truncated,
        res.cgroup_applied,
        json_escape(&res.cgroup_note),
        json_escape(&res.stdout),
        json_escape(&res.stderr),
    )
}
