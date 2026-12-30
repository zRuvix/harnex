//! What new agents are called, and their colors.

/// Stars, stones, plants and animals. Short, easy to tell apart, and not names of people.
const NAMES: [&str; 40] = ["Nova", "Comet", "Onyx", "Falcon", "Ember", "Quartz", "Nimbus", "Lynx", "Cobalt", "Maple", "Vega", "Otter", "Saffron", "Titan", "Raven", "Topaz", "Cedar", "Quasar", "Puma", "Mango", "Zephyr", "Heron", "Coral", "Rigel", "Bison", "Juniper", "Marble", "Sirius", "Badger", "Pepper", "Glacier", "Koala", "Pulsar", "Velvet", "Panda", "Nebula", "Walrus", "Basil", "Canyon", "Orbit"];
/// A name nobody in the project has. Where it begins comes from the id.
pub fn name_for(id: &str, taken: &[String]) -> String {
    let at = id.bytes().fold(7u32, |at, byte| at.wrapping_mul(31).wrapping_add(byte.into())) as usize;
    let free = |name: &String| !taken.contains(name);
    let first = NAMES[at % NAMES.len()];
    (0..NAMES.len()).map(|i| NAMES[(at + i) % NAMES.len()].to_string()).find(free).or_else(|| (2..).map(|i| format!("{first} {i}")).find(free)).unwrap_or_default()
}

pub fn color_for(app: &str) -> &'static str {
    match app.split('-').next().unwrap_or_default() {
        "claude" => "#e8825f", "codex" => "#8fa8ff", "antigravity" => "#4c9bff", "cursor" => "#d9d9d9", "opencode" => "#c9c4b8", "gemini" => "#7f9bff", "grok" => "#e4e4e4",
        "copilot" => "#b48cff", "qwen" => "#6f7dff", "pi" => "#ffd52e", "command" => "#ff8fd0", "kilo" => "#f4e04d", "cline" => "#5fd6c4", "auggie" => "#7be08f", "droid" => "#ff9f2e",
        "kimi" => "#3f9bff", "kiro" => "#a668ff", "junie" => "#4be06a", "qoder" => "#38e07b", "vibe" => "#ff9a1f",
        _ => "#e8e8e8",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_gets_a_name_of_their_own() {
        let mut taken = vec![];
        for i in 0..90 { taken.push(name_for(&format!("a{i}"), &taken)) }
        let mut once = taken.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), taken.len());
    }
}
