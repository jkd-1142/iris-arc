use super::*;
pub fn modules(t: &V) -> Result<Vec<V>> {
    let imports = regex::Regex::new(
        r#"import\s*\{\s*([A-Za-z_]\w*)\s*\}\s*from\s*['"]([.][^'"]+\.mjs)['"]"#,
    )?;
    let checks = regex::Regex::new(
        r#"assert\.(?:equal|deepEqual|strictEqual|deepStrictEqual)\(\s*(\w+)\((.*)\)\s*,\s*(.+)\)"#,
    )?;
    let mut plan = vec![];
    for f in files()? {
        if !f.contains("test") || !f.ends_with(".mjs") {
            continue;
        }
        let suite = read(&f)?;
        for m in imports.captures_iter(&suite) {
            let mut path = safe(&f)?;
            path.pop();
            for part in m[2].split('/') {
                match part {
                    "." => {}
                    ".." => ensure!(path.pop(), "Ngoài repo"),
                    _ => path.push(part),
                }
            }
            let target = path.to_string_lossy().replace('\\', "/");
            if !local::permitted(t, &target) || safe(&target)?.exists() {
                continue;
            }
            if t["engine"] != "search"
                && !regex::Regex::new(&format!(r"\b{}\b", regex::escape(&m[1])))?
                    .is_match(s(&t["goal"]))
            {
                continue;
            }
            let mut goal = vec![];
            for line in suite.lines() {
                if let Some(case) = checks.captures(line) {
                    if case[1] == m[1] {
                        goal.push(format!("{}({}) => {}", &case[1], &case[2], &case[3]))
                    }
                }
            }
            if goal.len() >= 2 {
                let mut input = json!({"goal":goal.join("\n"),"target":target});
                let candidate = work::examples(&mut input)?;
                plan.push(candidate[0].clone());
            }
        }
    }
    Ok(plan)
}
