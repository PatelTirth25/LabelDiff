use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use crate::proposal::prepare_proposal;

pub fn validate_lines(input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        let code = match serde_json::from_str::<Value>(&line) {
            Ok(raw) => prepare_proposal(raw).err(),
            Err(_) => Some("invalid_json"),
        };
        serde_json::to_writer(&mut output, &json!({ "code": code }))?;
        writeln!(&mut output)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_jsonl_without_storage_and_keeps_row_order() {
        let raw: Value = serde_json::from_str(include_str!(
            "../../../../contracts/fixtures/proposal-valid.json"
        ))
        .unwrap();
        let mut bad_code = raw.clone();
        bad_code["gtin"] = json!("01020305");
        let mut bad_quantity = raw.clone();
        bad_quantity["quantity_raw"] = json!("12 oz");
        let lines = format!("{raw}\n{bad_code}\n?\n{bad_quantity}\n");
        let mut output = Vec::new();
        validate_lines(lines.as_bytes(), &mut output).unwrap();
        let codes: Vec<_> = output
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| serde_json::from_slice::<Value>(line).unwrap())
            .collect();
        assert_eq!(
            codes,
            [
                json!({"code": null}),
                json!({"code": "invalid_gtin_check_digit"}),
                json!({"code": "invalid_json"}),
                json!({"code": "unsupported_unit"})
            ]
        );
    }
}
